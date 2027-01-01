//! The lobby itself. It does everything in one place, one step after the other,
//! so it can also run inside of a game or the editor.

use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::io::ErrorKind;
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tungstenite::handshake::server::{Request, Response};
use tungstenite::handshake::MidHandshake;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{
    accept_hdr_with_config, Error, HandshakeError, Message, ServerHandshake, WebSocket,
};

use crate::link::Relay;

use super::{tidy_code, Ask, Say, CODE_LENGTH, LARGEST_TEXT, LETTERS};

/// How long everything rests when nobody says anything.
const REST: Duration = Duration::from_millis(5);
/// Who only opens a connection and says nothing useful has to leave.
const TIME_TO_SAY: Duration = Duration::from_secs(15);
/// A guest is connected to its host long before that.
const TIME_TO_JOIN: Duration = Duration::from_secs(60);
/// Asks hosts whether they are still there, also so that no proxy cuts them off.
const PING: Duration = Duration::from_secs(20);
/// Texts per second, and how many at once.
const USUAL_RATE: f32 = 20.0;
const MOST_AT_ONCE: f32 = 100.0;
const LONGEST_NAME: usize = 100;

/// How long a login for the relay is good. A match has to end before it.
const LOGIN_LASTS: Duration = Duration::from_secs(24 * 60 * 60);
/// A host that waits for long gets a new one with the next guest.
const LOGIN_GETS_OLD: Duration = Duration::from_secs(60 * 60);

/// A relay that knows the same secret, such as coturn with `use-auth-secret`.
#[derive(Clone)]
pub struct RelayServer {
    /// Such as `turn:turn.example.com:3478`.
    pub urls: Vec<String>,
    pub secret: String,
}

impl std::fmt::Debug for RelayServer {
    fn fmt(&self, to: &mut std::fmt::Formatter) -> std::fmt::Result {
        // Secrets do not belong into logs.
        write!(to, "RelayServer({:?})", self.urls)
    }
}

#[derive(Debug, Clone)]
pub struct LobbySettings {
    pub address: SocketAddr,
    /// Told to players: servers that say which address they have outside.
    pub servers: Vec<String>,
    /// For players who cannot reach each other directly, or do not want to.
    pub relay: Option<RelayServer>,
    /// Only these games, or all if empty.
    pub games: Vec<String>,
    pub most_connections: usize,
    pub most_from_one_address: usize,
    /// Behind a proxy, which says in `X-Forwarded-For` who really asks. Never
    /// without one: then anybody could claim to be somebody else.
    pub behind_proxy: bool,
}

impl LobbySettings {
    pub fn new(address: SocketAddr) -> Self {
        Self {
            address,
            servers: Vec::new(),
            relay: None,
            games: Vec::new(),
            most_connections: 2000,
            most_from_one_address: 40,
            behind_proxy: false,
        }
    }
}

/// A lobby that runs in the background until one lets go of it.
pub struct Lobby {
    address: SocketAddr,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Lobby {
    pub fn start(settings: LobbySettings) -> std::io::Result<Self> {
        let listener = TcpListener::bind(settings.address)?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let thread = std::thread::Builder::new()
            .name("lobby".into())
            .spawn(move || {
                let mut hall = Hall::new(listener, settings);
                while !stopped.load(Ordering::Relaxed) {
                    if !hall.step() {
                        std::thread::sleep(REST);
                    }
                }
            })?;
        Ok(Self {
            address,
            stop,
            thread: Some(thread),
        })
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Goes on until the program is stopped.
    pub fn wait(mut self) {
        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}

impl Drop for Lobby {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}

type Forwarded = Arc<Mutex<Option<IpAddr>>>;

/// Reads who really asks out of the first request.
struct Reader(Forwarded);

impl tungstenite::handshake::server::Callback for Reader {
    fn on_request(
        self,
        request: &Request,
        response: Response,
    ) -> Result<Response, tungstenite::handshake::server::ErrorResponse> {
        let header = request.headers().get("x-forwarded-for");
        let text = header
            .and_then(|header| header.to_str().ok())
            .unwrap_or_default();
        // The last one is what the own proxy saw. The others are only claimed.
        let address = text
            .rsplit(',')
            .next()
            .and_then(|last| last.trim().parse().ok());
        if let Ok(mut place) = self.0.lock() {
            *place = address;
        }
        Ok(response)
    }
}

enum Way {
    Greeting(Box<MidHandshake<ServerHandshake<TcpStream, Reader>>>),
    Open(Box<WebSocket<TcpStream>>),
}

enum Role {
    Nobody,
    Host { code: String },
    Guest { code: String },
}

struct Visitor {
    way: Option<Way>,
    forwarded: Forwarded,
    address: IpAddr,
    role: Role,
    since: Instant,
    /// When it got a login for the relay.
    login: Instant,
    pinged: Instant,
    heard: Instant,
    /// How many texts it may still send now.
    may: f32,
    refilled: Instant,
}

struct Room {
    game: String,
    host: u32,
    guests: Vec<u32>,
    most: u16,
    is_open: bool,
}

struct Hall {
    listener: TcpListener,
    settings: LobbySettings,
    visitors: HashMap<u32, Visitor>,
    rooms: HashMap<String, Room>,
    next: u32,
    chance: RandomState,
}

impl Hall {
    fn new(listener: TcpListener, settings: LobbySettings) -> Self {
        Self {
            listener,
            settings,
            visitors: HashMap::new(),
            rooms: HashMap::new(),
            next: 1,
            chance: RandomState::new(),
        }
    }

    /// Does what there is to do. Returns whether anything was.
    fn step(&mut self) -> bool {
        let mut busy = false;
        while let Ok((stream, address)) = self.listener.accept() {
            busy = true;
            self.welcome(stream, address.ip());
        }
        let ids: Vec<u32> = self.visitors.keys().copied().collect();
        for id in ids {
            busy |= self.hear(id);
        }
        busy
    }

    fn welcome(&mut self, stream: TcpStream, address: IpAddr) {
        let from_there = self
            .visitors
            .values()
            .filter(|one| one.address == address)
            .count();
        let too_many =
            !self.settings.behind_proxy && from_there >= self.settings.most_from_one_address;
        if self.visitors.len() >= self.settings.most_connections || too_many {
            return;
        }
        if stream.set_nonblocking(true).is_err() {
            return;
        }
        stream.set_nodelay(true).ok();
        let forwarded = Forwarded::default();
        let rules = WebSocketConfig::default()
            .max_message_size(Some(LARGEST_TEXT))
            .max_frame_size(Some(LARGEST_TEXT))
            // Who does not listen does not fill the memory.
            .max_write_buffer_size(1 << 20);
        let reader = Reader(forwarded.clone());
        let way = match accept_hdr_with_config(stream, reader, Some(rules)) {
            Ok(socket) => Way::Open(Box::new(socket)),
            Err(HandshakeError::Interrupted(middle)) => Way::Greeting(Box::new(middle)),
            Err(HandshakeError::Failure(_)) => return,
        };
        let now = Instant::now();
        let visitor = Visitor {
            way: Some(way),
            forwarded,
            address,
            role: Role::Nobody,
            since: now,
            login: now,
            pinged: now,
            heard: now,
            may: MOST_AT_ONCE,
            refilled: now,
        };
        self.visitors.insert(self.next, visitor);
        self.next = self.next.wrapping_add(1).max(1);
    }

    fn hear(&mut self, id: u32) -> bool {
        let Some(visitor) = self.visitors.get_mut(&id) else {
            return false;
        };
        let now = Instant::now();
        let limit = match visitor.role {
            Role::Nobody => TIME_TO_SAY,
            Role::Guest { .. } => TIME_TO_JOIN,
            Role::Host { .. } => Duration::MAX,
        };
        if now - visitor.since > limit || now - visitor.heard > PING * 3 {
            self.leave(id);
            return true;
        }
        let read = match visitor.way.take() {
            Some(Way::Greeting(middle)) => {
                match middle.handshake() {
                    Ok(socket) => visitor.way = Some(Way::Open(Box::new(socket))),
                    Err(HandshakeError::Interrupted(middle)) => {
                        visitor.way = Some(Way::Greeting(Box::new(middle)));
                        return false;
                    }
                    Err(HandshakeError::Failure(_)) => {
                        self.leave(id);
                        return true;
                    }
                }
                self.check_address(id);
                return true;
            }
            Some(Way::Open(mut socket)) => {
                if now - visitor.pinged > PING {
                    visitor.pinged = now;
                    socket.send(Message::Ping(Vec::new().into())).ok();
                }
                // What did not fit last time.
                socket.flush().ok();
                let read = socket.read();
                visitor.way = Some(Way::Open(socket));
                read
            }
            None => {
                self.leave(id);
                return true;
            }
        };
        match read {
            Ok(message) => {
                visitor.heard = now;
                let gained = (now - visitor.refilled).as_secs_f32() * USUAL_RATE;
                visitor.may = (visitor.may + gained).min(MOST_AT_ONCE) - 1.0;
                visitor.refilled = now;
                if visitor.may < 0.0 {
                    self.refuse(id, "too many messages");
                } else if let Message::Text(text) = message {
                    match serde_json::from_str(&text) {
                        Ok(ask) => self.answer(id, ask),
                        Err(_) => self.refuse(
                            id,
                            "this was not understood. Is the game newer than the lobby?",
                        ),
                    }
                }
                true
            }
            Err(Error::Io(problem)) if problem.kind() == ErrorKind::WouldBlock => false,
            Err(_) => {
                self.leave(id);
                true
            }
        }
    }

    /// Behind a proxy, the address is only known after the first request.
    fn check_address(&mut self, id: u32) {
        if !self.settings.behind_proxy {
            return;
        }
        let Some(visitor) = self.visitors.get_mut(&id) else {
            return;
        };
        let forwarded = visitor.forwarded.lock().ok().and_then(|address| *address);
        let Some(address) = forwarded else { return };
        visitor.address = address;
        let same = self
            .visitors
            .values()
            .filter(|one| one.address == address)
            .count();
        if same > self.settings.most_from_one_address {
            self.leave(id);
        }
    }

    fn say(&mut self, id: u32, say: &Say) {
        let Some(visitor) = self.visitors.get_mut(&id) else {
            return;
        };
        if let (Some(Way::Open(socket)), Ok(text)) = (&mut visitor.way, serde_json::to_string(say))
        {
            // Whoever is gone is noticed when it is listened to.
            socket.send(Message::text(text)).ok();
        }
    }

    fn refuse(&mut self, id: u32, why: &str) {
        self.say(id, &Say::Refused(why.into()));
        if let Some(Visitor {
            way: Some(Way::Open(socket)),
            ..
        }) = self.visitors.get_mut(&id)
        {
            socket.close(None).ok();
            socket.flush().ok();
        }
        self.leave(id);
    }

    fn leave(&mut self, id: u32) {
        let Some(visitor) = self.visitors.remove(&id) else {
            return;
        };
        match visitor.role {
            Role::Nobody => {}
            Role::Host { code } => {
                let Some(room) = self.rooms.remove(&code) else {
                    return;
                };
                for guest in room.guests {
                    self.refuse(guest, "the host left");
                }
            }
            Role::Guest { code } => {
                let Some(room) = self.rooms.get_mut(&code) else {
                    return;
                };
                let before = room.guests.len();
                room.guests.retain(|guest| *guest != id);
                let host = room.host;
                if room.guests.len() < before {
                    self.say(host, &Say::Gone(id));
                }
            }
        }
    }

    fn new_code(&self) -> String {
        loop {
            let mut number = {
                let mut chance = self.chance.build_hasher();
                chance.write_u128(
                    std::time::SystemTime::UNIX_EPOCH
                        .elapsed()
                        .unwrap_or_default()
                        .as_nanos(),
                );
                chance.write_u32(self.next);
                chance.finish()
            };
            let code: String = std::iter::repeat_with(|| {
                let letter = LETTERS[(number % LETTERS.len() as u64) as usize];
                number /= LETTERS.len() as u64;
                char::from(letter)
            })
            .take(CODE_LENGTH)
            .collect();
            if !self.rooms.contains_key(&code) {
                return code;
            }
        }
    }

    fn answer(&mut self, id: u32, ask: Ask) {
        let Some(visitor) = self.visitors.get(&id) else {
            return;
        };
        match (ask, &visitor.role) {
            (Ask::Host { game, guests, code }, Role::Nobody) => {
                let is_allowed =
                    self.settings.games.is_empty() || self.settings.games.contains(&game);
                if !is_allowed || game.len() > LONGEST_NAME {
                    return self.refuse(id, "this lobby is for other games");
                }
                let free = |code: &String| {
                    code.len() == CODE_LENGTH
                        && code.bytes().all(|letter| LETTERS.contains(&letter))
                        && !self.rooms.contains_key(code)
                };
                let code = code.filter(free).unwrap_or_else(|| self.new_code());
                let room = Room {
                    game,
                    host: id,
                    guests: Vec::new(),
                    most: guests,
                    is_open: true,
                };
                self.rooms.insert(code.clone(), room);
                self.take_role(id, Role::Host { code: code.clone() });
                self.say_hosting(id, code);
            }
            (Ask::Join { game, code }, Role::Nobody) => {
                let code = match tidy_code(&code) {
                    code if code.is_empty() => self.nearby(&game, visitor.address),
                    code => code,
                };
                let refused = match self.rooms.get(&code) {
                    None if code.is_empty() => Some("there is no open game nearby"),
                    None => Some("there is no game with this code"),
                    Some(room) if room.game != game => Some("this code belongs to another game"),
                    Some(room) if !room.is_open => Some("this game lets nobody in now"),
                    Some(room) if room.guests.len() >= usize::from(room.most) => {
                        Some("this game is full")
                    }
                    Some(_) => None,
                };
                if let Some(why) = refused {
                    return self.refuse(id, why);
                }
                let Some(room) = self.rooms.get_mut(&code) else {
                    return;
                };
                room.guests.push(id);
                let host = room.host;
                let role = Role::Guest { code: code.clone() };
                self.take_role(id, role);
                let servers = self.settings.servers.clone();
                let relays = self.relays(id);
                self.say(id, &Say::Joined { servers, relays });
                let is_old = |host: &Visitor| host.login.elapsed() > LOGIN_GETS_OLD;
                if self.settings.relay.is_some() && self.visitors.get(&host).is_some_and(is_old) {
                    self.say_hosting(host, code);
                }
                self.say(host, &Say::Guest(id));
            }
            (Ask::Pass { to, note }, Role::Host { code }) => {
                if self
                    .rooms
                    .get(code)
                    .is_some_and(|room| room.guests.contains(&to))
                {
                    self.say(to, &Say::From { guest: 0, note });
                }
            }
            (Ask::Pass { note, .. }, Role::Guest { code }) => {
                if let Some(host) = self.rooms.get(code).map(|room| room.host) {
                    self.say(host, &Say::From { guest: id, note });
                }
            }
            (Ask::Forget { guest, why }, Role::Host { code }) => {
                let Some(room) = self.rooms.get_mut(code) else {
                    return;
                };
                if room.guests.contains(&guest) {
                    room.guests.retain(|other| *other != guest);
                    match why {
                        Some(why) => self.refuse(guest, &why),
                        None => self.leave(guest),
                    }
                }
            }
            (Ask::Open(is_open), Role::Host { code }) => {
                if let Some(room) = self.rooms.get_mut(code) {
                    room.is_open = is_open;
                }
            }
            _ => self.refuse(id, "this makes no sense here"),
        }
    }

    /// The newest open game of somebody in the same home, or of the computer on
    /// which the lobby runs.
    fn nearby(&self, game: &str, address: IpAddr) -> String {
        let is_near = |room: &Room| {
            let host = self.visitors.get(&room.host).map(|host| host.address);
            host.is_some_and(|host| host == address || host.is_loopback())
        };
        let open = self.rooms.iter().filter(|(_, room)| {
            let has_place = room.guests.len() < usize::from(room.most);
            room.game == game && room.is_open && has_place && is_near(room)
        });
        let newest = open.max_by_key(|(_, room)| room.host);
        newest.map(|(code, _)| code.clone()).unwrap_or_default()
    }

    /// A login for somebody, if there is a relay.
    fn relays(&self, id: u32) -> Vec<Relay> {
        let relay = self.settings.relay.iter();
        relay
            .map(|relay| {
                Relay::for_a_while(&relay.urls, &relay.secret, &id.to_string(), LOGIN_LASTS)
            })
            .collect()
    }

    fn say_hosting(&mut self, id: u32, code: String) {
        if let Some(visitor) = self.visitors.get_mut(&id) {
            visitor.login = Instant::now();
        }
        let servers = self.settings.servers.clone();
        let relays = self.relays(id);
        self.say(
            id,
            &Say::Hosting {
                code,
                servers,
                relays,
            },
        );
    }

    fn take_role(&mut self, id: u32, role: Role) {
        if let Some(visitor) = self.visitors.get_mut(&id) {
            visitor.role = role;
            visitor.since = Instant::now();
        }
    }
}
