//! One game that several players play: who is host, who came and who left, and
//! what they send each other.
//!
//! Guests are only connected to the host. The host decides what happens, and
//! passes on what others should know.

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

use std::collections::VecDeque;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use web_time::Instant;

use crate::link::{ChannelKind, Link, LinkEvent, Relay, Trouble, Ways, LARGEST_MESSAGE, NO_RELAY};
use crate::lobby::{tidy_code, Ask, Note, Say};
use crate::socket::{Socket, SocketEvent};

/// Changes when players with different versions would not understand each other.
const VERSION: u32 = 1;
/// Always the newest, never in order: where things are.
const QUICK: &str = "state";
/// Everything arrives, in order: what happened.
const SURE: &str = "events";
const TIME_TO_JOIN: Duration = Duration::from_secs(30);
const PING: Duration = Duration::from_secs(1);
/// After the way to the lobby broke, for the host.
const TRY_AGAIN: Duration = Duration::from_secs(5);
/// What a guest may send. A game that sends every frame stays far below it.
const MOST_BYTES_PER_SECOND: f32 = 512.0 * 1024.0;
const MOST_MESSAGES_PER_SECOND: f32 = 600.0;
/// How many seconds of that at once.
const BURST: f32 = 3.0;
const LONGEST_NAME: usize = 32;

/// The first byte of a sure message says for whom it is.
const FOR_SESSION: u8 = 0;
const FOR_GAME: u8 = 1;

/// Players count from 1, which is the host.
pub type PlayerId = u8;
pub const HOST: PlayerId = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Player {
    pub id: PlayerId,
    pub name: String,
    /// Seconds to the host and back.
    pub ping: f32,
}

/// What it takes to host or to join.
#[derive(Debug, Clone, PartialEq)]
pub struct Joining {
    /// The address of the lobby, such as `wss://lobby.example.com`.
    pub lobby: String,
    /// Only players of the same game find each other.
    pub game: String,
    /// The name of this player.
    pub name: String,
    /// Nobody learns the address of this computer, because everything goes over
    /// a relay. Without one it does not work.
    pub relay_only: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// On the way to the lobby or to the host.
    Connecting,
    Hosting,
    Joined,
    Ended,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SessionEvent {
    /// Others can join now, with this code.
    Hosting(String),
    /// This player is in the game of somebody else.
    Joined(PlayerId),
    Arrived(PlayerId),
    Left(PlayerId, String),
    /// From another player. Guests only hear from the host.
    Message {
        from: PlayerId,
        sure: bool,
        data: Vec<u8>,
    },
    /// Nothing follows.
    Ended(String),
}

/// What the sessions tell each other, besides the messages of the game.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Word {
    Hello {
        version: u32,
        name: String,
    },
    Welcome {
        you: PlayerId,
        players: Vec<Player>,
    },
    Arrived(Player),
    Left {
        id: PlayerId,
        why: String,
    },
    Ping(f64),
    Pong(f64),
    Pings(Vec<(PlayerId, f32)>),
    /// The last word.
    Bye(String),
}

/// Somebody at the other end: a guest, or the host.
struct Other {
    link: Link,
    /// How the lobby calls a guest.
    guest: u32,
    /// Once it was welcomed.
    id: Option<PlayerId>,
    open: u8,
    since: Instant,
    /// How much it may still send now.
    bytes: f32,
    messages: f32,
    refilled: Instant,
}

impl Other {
    fn new(link: Link, guest: u32) -> Self {
        let now = Instant::now();
        Self {
            link,
            guest,
            id: None,
            open: 0,
            since: now,
            bytes: MOST_BYTES_PER_SECOND * BURST,
            messages: MOST_MESSAGES_PER_SECOND * BURST,
            refilled: now,
        }
    }

    fn say(&self, word: &Word) {
        let mut data = vec![FOR_SESSION];
        if serde_json::to_writer(&mut data, word).is_ok() {
            self.link.send(SURE, false, &data);
        }
    }

    /// Whether it sends more than any game would.
    fn is_flood(&mut self, length: usize) -> bool {
        let now = Instant::now();
        let gained = (now - self.refilled).as_secs_f32();
        self.refilled = now;
        let fill = |have: f32, rate: f32| (have + gained * rate).min(rate * BURST);
        self.bytes = fill(self.bytes, MOST_BYTES_PER_SECOND) - length as f32;
        self.messages = fill(self.messages, MOST_MESSAGES_PER_SECOND) - 1.0;
        self.bytes < 0.0 || self.messages < 0.0
    }
}

pub struct Session {
    joining: Joining,
    is_host: bool,
    state: State,
    lobby: Option<Socket>,
    /// When to try the lobby again.
    again: Option<Instant>,
    code: String,
    ways: Ways,
    most: u8,
    is_open: bool,
    me: PlayerId,
    players: Vec<Player>,
    others: Vec<Other>,
    events: VecDeque<SessionEvent>,
    trouble: Trouble,
    began: Instant,
    pinged: Instant,
}

impl Session {
    /// Opens a game for others. `most` players can be in it, with the host.
    pub fn host(joining: Joining, most: u8) -> Self {
        let mut session = Self::new(joining, true, String::new());
        session.most = most.max(1);
        let id = HOST;
        let name = tidy_name(&session.joining.name, id);
        session.players = vec![Player {
            id,
            name,
            ping: 0.0,
        }];
        session
    }

    /// Joins the game with this code.
    pub fn join(joining: Joining, code: &str) -> Self {
        Self::new(joining, false, tidy_code(code))
    }

    fn new(joining: Joining, is_host: bool, code: String) -> Self {
        let now = Instant::now();
        let ways = Ways {
            relay_only: joining.relay_only,
            ..Default::default()
        };
        Self {
            lobby: Some(Socket::open(&joining.lobby)),
            joining,
            is_host,
            state: State::Connecting,
            again: None,
            code,
            ways,
            most: 0,
            is_open: true,
            me: if is_host { HOST } else { 0 },
            players: Vec::new(),
            others: Vec::new(),
            events: VecDeque::new(),
            trouble: Trouble::default(),
            began: now,
            pinged: now,
        }
    }

    pub fn state(&self) -> State {
        self.state
    }

    pub fn is_host(&self) -> bool {
        self.is_host
    }

    /// What others have to type to join.
    pub fn code(&self) -> &str {
        &self.code
    }

    /// The number of this player. 0 until it joined.
    pub fn me(&self) -> PlayerId {
        self.me
    }

    pub fn players(&self) -> &[Player] {
        &self.players
    }

    /// Whether others may join, for the host. Such as only before a round.
    pub fn set_open(&mut self, is_open: bool) {
        self.is_open = is_open;
        self.ask(&Ask::Open(is_open));
    }

    /// Makes the network worse, to try the game. It holds up what this side sends.
    pub fn set_trouble(&mut self, trouble: Trouble) {
        self.trouble = trouble;
        self.others
            .iter()
            .for_each(|other| other.link.trouble(trouble));
    }

    /// Bytes that wait because a connection is slow.
    pub fn waiting(&self, to: PlayerId) -> usize {
        let to = self.others.iter().filter(|other| other.id == Some(to));
        to.map(|other| other.link.waiting()).sum()
    }

    /// Sends something to a player, or to all. Guests always send to the host.
    pub fn send(&self, to: Option<PlayerId>, sure: bool, data: &[u8]) -> Result<(), String> {
        if data.len() >= LARGEST_MESSAGE {
            return Err(format!(
                "a message can have {} KB at most",
                LARGEST_MESSAGE >> 10
            ));
        }
        let mut marked = Vec::new();
        let (channel, data) = match sure {
            true => {
                marked.reserve(data.len() + 1);
                marked.push(FOR_GAME);
                marked.extend_from_slice(data);
                (SURE, &marked[..])
            }
            false => (QUICK, data),
        };
        for other in &self.others {
            let wanted = match (other.id, to) {
                (None, _) => false,
                (Some(id), Some(to)) if self.is_host => id == to,
                _ => true,
            };
            if wanted {
                other.link.send(channel, false, data);
            }
        }
        Ok(())
    }

    /// The host sends a player away.
    pub fn kick(&mut self, player: PlayerId, why: &str) {
        let at = self
            .others
            .iter()
            .position(|other| other.id == Some(player));
        if let (true, Some(at)) = (self.is_host, at) {
            self.others[at].say(&Word::Bye(why.into()));
            self.lose(at, why);
        }
    }

    /// Ends it from this side. Letting go of a session does the same.
    pub fn leave(&mut self) {
        let why = match self.is_host {
            true => "the host ended the game",
            false => "left",
        };
        self.others
            .iter()
            .for_each(|other| other.say(&Word::Bye(why.into())));
        self.end("");
    }

    fn end(&mut self, why: &str) {
        if self.state != State::Ended {
            self.state = State::Ended;
            self.others.clear();
            self.lobby = None;
            self.events.push_back(SessionEvent::Ended(why.into()));
        }
    }

    /// The next thing that happened. Ask until nothing is left, every frame.
    pub fn poll(&mut self) -> Option<SessionEvent> {
        if self.events.is_empty() && self.state != State::Ended {
            self.hear_lobby();
            self.hear_others();
            self.watch_time();
        }
        self.events.pop_front()
    }

    fn ask(&self, ask: &Ask) {
        if let (Some(lobby), Ok(text)) = (&self.lobby, serde_json::to_string(ask)) {
            lobby.send_text(&text);
        }
    }

    fn hear_lobby(&mut self) {
        while let Some(event) = self.lobby.as_mut().and_then(Socket::poll) {
            match event {
                SocketEvent::Open => {
                    let game = self.joining.game.clone();
                    let code = self.code.clone();
                    self.ask(&match self.is_host {
                        true => Ask::Host {
                            game,
                            // Those who are connected do not count for the lobby.
                            guests: u16::from(self.most),
                            code: (!code.is_empty()).then_some(code),
                        },
                        false => Ask::Join { game, code },
                    });
                }
                SocketEvent::Text(text) => match serde_json::from_str(&text) {
                    Ok(say) => self.heard(say),
                    Err(_) => log::warn!("the lobby says something unknown"),
                },
                SocketEvent::Bytes(_) => {}
                SocketEvent::Closed { why, .. } => {
                    self.lobby = None;
                    match self.state {
                        // Who plays already goes on.
                        State::Hosting => self.again = Some(Instant::now() + TRY_AGAIN),
                        State::Joined | State::Ended => {}
                        // A guest who has the host's answer needs it no longer either.
                        State::Connecting if self.others.iter().any(|other| other.open > 0) => {}
                        State::Connecting => {
                            log::debug!("the lobby is gone: {why}");
                            self.end("the lobby cannot be reached");
                        }
                    }
                }
            }
            if self.state == State::Ended {
                return;
            }
        }
    }

    fn heard(&mut self, say: Say) {
        match say {
            Say::Hosting {
                code,
                servers,
                relays,
            } if self.is_host => {
                if !self.know_ways(servers, relays) {
                    return;
                }
                if !self.is_open {
                    self.ask(&Ask::Open(false));
                }
                if self.state == State::Hosting && self.code == code {
                    return;
                }
                self.code.clone_from(&code);
                self.state = State::Hosting;
                self.events.push_back(SessionEvent::Hosting(code));
            }
            Say::Joined { servers, relays } if !self.is_host => {
                if !self.know_ways(servers, relays) {
                    return;
                }
                let link = Link::new(&self.ways);
                link.trouble(self.trouble);
                self.others = vec![Other::new(link, 0)];
            }
            Say::Guest(guest) if self.is_host => {
                if self.players.len() >= usize::from(self.most) {
                    let why = Some("this game is full".into());
                    self.ask(&Ask::Forget { guest, why });
                    return;
                }
                let link = Link::new(&self.ways);
                link.trouble(self.trouble);
                link.offer(&[ChannelKind::quick(QUICK), ChannelKind::sure(SURE)]);
                self.others.push(Other::new(link, guest));
            }
            Say::From { guest, note } => {
                let Some(other) = self.others.iter().find(|other| other.guest == guest) else {
                    return;
                };
                match note {
                    Note::Offer(sdp) if !self.is_host => other.link.describe(true, &sdp),
                    Note::Answer(sdp) if self.is_host => other.link.describe(false, &sdp),
                    Note::Candidate(text) => other.link.candidate(&text),
                    _ => {}
                }
            }
            Say::Gone(guest) => {
                // Guests leave the lobby once they are connected.
                self.others
                    .retain(|other| other.guest != guest || other.open > 0);
            }
            Say::Refused(why) => match self.state {
                State::Hosting => log::warn!("the lobby: {why}"),
                _ => self.end(&why),
            },
            _ => {}
        }
    }

    /// What the lobby says about servers. Returns whether it is enough to begin.
    fn know_ways(&mut self, servers: Vec<String>, relays: Vec<Relay>) -> bool {
        self.ways.servers = servers;
        self.ways.relays = relays;
        let is_missing = self.ways.relay_only && self.ways.relays.is_empty();
        if is_missing && self.state == State::Connecting {
            self.end(NO_RELAY);
            return false;
        }
        true
    }

    fn hear_others(&mut self) {
        let mut at = 0;
        while at < self.others.len() {
            let Some(event) = self.others[at].link.poll() else {
                at += 1;
                continue;
            };
            let to = self.others[at].guest;
            match event {
                LinkEvent::Description { is_offer, sdp } => {
                    let note = if is_offer {
                        Note::Offer(sdp)
                    } else {
                        Note::Answer(sdp)
                    };
                    self.ask(&Ask::Pass { to, note });
                }
                LinkEvent::Candidate(text) => {
                    self.ask(&Ask::Pass {
                        to,
                        note: Note::Candidate(text),
                    });
                }
                LinkEvent::Connected => {}
                LinkEvent::Open(_) => {
                    let other = &mut self.others[at];
                    other.open += 1;
                    if other.open == 2 && !self.is_host {
                        let name = self.joining.name.clone();
                        other.say(&Word::Hello {
                            version: VERSION,
                            name,
                        });
                    }
                }
                LinkEvent::Message { channel, data, .. } => {
                    if self.is_host && self.others[at].is_flood(data.len()) {
                        self.others[at].say(&Word::Bye("sent too much".into()));
                        self.lose(at, "sent too much");
                        continue;
                    }
                    let from = self.others[at].id;
                    match (channel == SURE, data.split_first()) {
                        (true, Some((&FOR_SESSION, word))) => {
                            let Ok(word) = serde_json::from_slice(word) else {
                                self.lose(at, "says something unknown");
                                continue;
                            };
                            if self.word(at, word) {
                                continue;
                            }
                        }
                        (true, Some((&FOR_GAME, data))) => {
                            if let Some(from) = from {
                                let data = data.to_vec();
                                let sure = true;
                                self.events
                                    .push_back(SessionEvent::Message { from, sure, data });
                            }
                        }
                        (true, _) => {}
                        (false, _) => {
                            if let Some(from) = from {
                                let sure = false;
                                self.events
                                    .push_back(SessionEvent::Message { from, sure, data });
                            }
                        }
                    }
                }
                LinkEvent::Closed(why) => {
                    self.lose(at, &why);
                    if self.state == State::Ended {
                        return;
                    }
                }
            }
        }
    }

    /// What another session says. Returns whether the other one is gone now.
    fn word(&mut self, at: usize, word: Word) -> bool {
        let is_known = self.others[at].id.is_some();
        match word {
            Word::Hello { version, name } if self.is_host && !is_known => {
                let is_full = self.players.len() >= usize::from(self.most);
                let refused = match () {
                    () if version != VERSION => Some("the host has another version of the game"),
                    () if is_full => Some("this game is full"),
                    () if !self.is_open => Some("this game lets nobody in now"),
                    () => None,
                };
                let free = (HOST + 1..=PlayerId::MAX)
                    .find(|id| self.players.iter().all(|player| player.id != *id));
                let (None, Some(id)) = (refused, free) else {
                    self.others[at].say(&Word::Bye(refused.unwrap_or("full").into()));
                    self.lose(at, "refused");
                    return true;
                };
                let player = Player {
                    id,
                    name: tidy_name(&name, id),
                    ping: 0.0,
                };
                self.tell_all(&Word::Arrived(player.clone()));
                self.players.push(player);
                let other = &mut self.others[at];
                other.id = Some(id);
                other.say(&Word::Welcome {
                    you: id,
                    players: self.players.clone(),
                });
                let guest = other.guest;
                self.ask(&Ask::Forget { guest, why: None });
                self.events.push_back(SessionEvent::Arrived(id));
            }
            Word::Welcome { you, players } if !self.is_host && !is_known => {
                self.others[at].id = Some(HOST);
                self.me = you;
                self.players = players;
                self.state = State::Joined;
                self.lobby = None;
                self.events.push_back(SessionEvent::Joined(you));
            }
            Word::Arrived(player) if !self.is_host && is_known => {
                let id = player.id;
                self.players.push(player);
                self.events.push_back(SessionEvent::Arrived(id));
            }
            Word::Left { id, why } if !self.is_host && is_known => {
                self.players.retain(|player| player.id != id);
                self.events.push_back(SessionEvent::Left(id, why));
            }
            Word::Ping(time) => self.others[at].say(&Word::Pong(time)),
            Word::Pong(time) if self.is_host => {
                let ping = (self.began.elapsed().as_secs_f64() - time) as f32;
                let id = self.others[at].id;
                let player = self.players.iter_mut().find(|player| Some(player.id) == id);
                if let (Some(player), true) = (player, ping.is_finite()) {
                    player.ping = ping.max(0.0);
                }
            }
            Word::Pings(pings) if !self.is_host => {
                for (id, ping) in pings {
                    let player = self.players.iter_mut().find(|player| player.id == id);
                    player.into_iter().for_each(|player| player.ping = ping);
                }
            }
            Word::Bye(why) => {
                self.lose(at, &why);
                return true;
            }
            _ => {}
        }
        false
    }

    fn tell_all(&self, word: &Word) {
        let known = self.others.iter().filter(|other| other.id.is_some());
        known.for_each(|other| other.say(word));
    }

    /// Somebody is gone.
    fn lose(&mut self, at: usize, why: &str) {
        let other = self.others.remove(at);
        if !self.is_host {
            self.end(why);
            return;
        }
        match other.id {
            Some(id) => {
                self.players.retain(|player| player.id != id);
                self.tell_all(&Word::Left {
                    id,
                    why: why.into(),
                });
                self.events.push_back(SessionEvent::Left(id, why.into()));
            }
            None => {
                self.ask(&Ask::Forget {
                    guest: other.guest,
                    why: Some(why.into()),
                });
                log::info!("somebody could not join: {why}");
            }
        }
    }

    fn watch_time(&mut self) {
        let now = Instant::now();
        if self.state == State::Connecting && now - self.began > TIME_TO_JOIN {
            self.end("it took too long");
            return;
        }
        if self.again.is_some_and(|again| again <= now) {
            self.again = None;
            self.lobby = Some(Socket::open(&self.joining.lobby));
        }
        if !self.is_host {
            return;
        }
        let late = |other: &Other| other.id.is_none() && now - other.since > TIME_TO_JOIN;
        while let Some(at) = self.others.iter().position(late) {
            self.lose(at, "it took too long");
        }
        if now - self.pinged > PING {
            self.pinged = now;
            self.tell_all(&Word::Ping(self.began.elapsed().as_secs_f64()));
            let pings = self.players.iter().map(|player| (player.id, player.ping));
            self.tell_all(&Word::Pings(pings.collect()));
        }
    }
}

/// A name that fits on the screen, whatever somebody typed.
fn tidy_name(name: &str, id: PlayerId) -> String {
    let name: String = name.chars().filter(|letter| !letter.is_control()).collect();
    let name: String = name.trim().chars().take(LONGEST_NAME).collect();
    match name.is_empty() {
        true => format!("Player {id}"),
        false => name,
    }
}
