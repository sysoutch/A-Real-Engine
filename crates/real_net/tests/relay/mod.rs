//! A small relay (TURN) to try connections with, on this computer only. It is
//! strict about logins and permissions, and counts what goes through it.
//! For real games there are coturn and the services of others.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use real_net::link::secrets::{login_key, sign};
use rustls::{ServerConfig, ServerConnection, StreamOwned};

const COOKIE: [u8; 4] = [0x21, 0x12, 0xA4, 0x42];
const REALM: &str = "test";
const SHORT: Duration = Duration::from_millis(200);
/// The nonce changes after this many questions, as relays do from time to time.
const NONCE_LASTS: usize = 5;

#[derive(Default)]
pub struct Counts {
    pub places: AtomicUsize,
    /// Packets that went from one player to another.
    pub passed: AtomicUsize,
    pub refused: AtomicUsize,
    pub given_back: AtomicUsize,
}

/// How something gets back to whoever asked.
type Back = Arc<dyn Fn(&[u8]) + Send + Sync>;

struct Place {
    socket: Arc<UdpSocket>,
    key: [u8; 16],
    allowed: Arc<Mutex<Vec<IpAddr>>>,
    channels: Arc<Mutex<HashMap<u16, SocketAddr>>>,
    is_over: Arc<AtomicBool>,
}

/// Closed when it is let go.
pub struct RelayHere {
    /// For packets (UDP) and connections (TCP), as far as they are open.
    pub address: SocketAddr,
    /// For encrypted connections (TLS).
    pub secure: Option<SocketAddr>,
    pub counts: Arc<Counts>,
    is_over: Arc<AtomicBool>,
}

impl Drop for RelayHere {
    fn drop(&mut self) {
        self.is_over.store(true, Ordering::Relaxed);
    }
}

fn hidden(address: SocketAddr) -> Vec<u8> {
    let IpAddr::V4(ip) = address.ip() else {
        panic!("only IPv4")
    };
    let port = address.port().to_be_bytes();
    let mut value = vec![0, 1, port[0] ^ COOKIE[0], port[1] ^ COOKIE[1]];
    value.extend(
        ip.octets()
            .iter()
            .zip(COOKIE)
            .map(|(byte, cookie)| byte ^ cookie),
    );
    value
}

fn shown(value: &[u8]) -> SocketAddr {
    let port = u16::from_be_bytes([value[2] ^ COOKIE[0], value[3] ^ COOKIE[1]]);
    let ip: Vec<u8> = value[4..8]
        .iter()
        .zip(COOKIE)
        .map(|(byte, cookie)| byte ^ cookie)
        .collect();
    (Ipv4Addr::new(ip[0], ip[1], ip[2], ip[3]), port).into()
}

fn message(kind: u16, ticket: &[u8], parts: &[(u16, Vec<u8>)], key: Option<&[u8]>) -> Vec<u8> {
    let mut body = Vec::new();
    for (kind, value) in parts {
        body.extend(kind.to_be_bytes());
        body.extend((value.len() as u16).to_be_bytes());
        body.extend(value);
        body.resize(body.len().next_multiple_of(4), 0);
    }
    let length = body.len() + if key.is_some() { 24 } else { 0 };
    let mut bytes = kind.to_be_bytes().to_vec();
    bytes.extend((length as u16).to_be_bytes());
    bytes.extend(COOKIE);
    bytes.extend(ticket);
    bytes.extend(body);
    if let Some(key) = key {
        let signature = sign(key, &[&bytes]);
        bytes.extend([0, 8, 0, 20]);
        bytes.extend(signature);
    }
    bytes
}

/// The attributes, and where the signature begins.
fn read(bytes: &[u8]) -> (HashMap<u16, Vec<u8>>, usize) {
    let (mut all, mut at, mut signed) = (HashMap::new(), 20, 0);
    while at + 4 <= bytes.len() {
        let kind = u16::from_be_bytes([bytes[at], bytes[at + 1]]);
        let length = usize::from(u16::from_be_bytes([bytes[at + 2], bytes[at + 3]]));
        if kind == 8 {
            signed = at;
        }
        all.entry(kind)
            .or_insert(bytes[at + 4..at + 4 + length].to_vec());
        at += 4 + length.next_multiple_of(4);
    }
    (all, signed)
}

/// What a relay lets in.
#[derive(Clone, Default)]
pub struct Doors {
    pub packets: bool,
    pub streams: bool,
    pub secure: Option<Arc<ServerConfig>>,
}

fn nonce(asked: usize) -> Vec<u8> {
    format!("nonce {}", asked / NONCE_LASTS).into_bytes()
}

struct Desk {
    ip: IpAddr,
    secret: String,
    places: HashMap<SocketAddr, Place>,
    counts: Arc<Counts>,
    asked: usize,
}

impl Desk {
    fn nonce(&self) -> Vec<u8> {
        nonce(self.asked)
    }

    /// The key of whoever asks, or which problem there is.
    fn check(
        &self,
        bytes: &[u8],
        parts: &HashMap<u16, Vec<u8>>,
        signed: usize,
    ) -> Result<[u8; 16], u8> {
        if signed == 0 {
            return Err(1);
        }
        let user = String::from_utf8(parts.get(&6).cloned().unwrap_or_default()).map_err(|_| 1)?;
        let ends: u64 = user
            .split(':')
            .next()
            .and_then(|end| end.parse().ok())
            .ok_or(1)?;
        let now = SystemTime::UNIX_EPOCH.elapsed().unwrap().as_secs();
        let password = base64::encode(sign(self.secret.as_bytes(), &[user.as_bytes()]));
        let key = login_key(&user, REALM, &password);
        // The length counts to the end of the signature, whatever follows it.
        let mut before = bytes[..signed].to_vec();
        before[2..4].copy_from_slice(&((signed - 20 + 24) as u16).to_be_bytes());
        let is_right = parts[&8] == sign(&key, &[&before]);
        if ends < now || !is_right {
            return Err(1);
        }
        // Browsers do not ask for a place again when the nonce changed meanwhile.
        let is_first = bytes[..2] == [0, 3];
        let before = nonce(self.asked.saturating_sub(NONCE_LASTS));
        let used = parts.get(&0x15);
        match used == Some(&self.nonce()) || is_first && used == Some(&before) {
            true => Ok(key),
            false => Err(38),
        }
    }

    fn hear(&mut self, from: SocketAddr, bytes: &[u8], back: &Back) {
        let kind = u16::from_be_bytes([bytes[0], bytes[1]]);
        if (0x4000..0x8000).contains(&kind) {
            let length = usize::from(u16::from_be_bytes([bytes[2], bytes[3]]));
            if let Some(place) = self.places.get(&from) {
                let to = place.channels.lock().unwrap().get(&kind).copied();
                if let Some(to) = to {
                    place.socket.send_to(&bytes[4..4 + length], to).ok();
                    self.counts.passed.fetch_add(1, Ordering::Relaxed);
                }
            }
            return;
        }
        if bytes.len() < 20 || bytes[4..8] != COOKIE {
            return;
        }
        let ticket = bytes[8..20].to_vec();
        let (parts, signed) = read(bytes);
        let answer = |kind: u16, parts: &[(u16, Vec<u8>)], key: Option<&[u8]>| {
            back(&message(kind, &ticket, parts, key));
        };
        match kind {
            // Which address somebody has.
            0x0001 => return answer(0x0101, &[(0x20, hidden(from))], None),
            // Something for a player who has no channel yet.
            0x0016 => {
                let Some(place) = self.places.get(&from) else {
                    return;
                };
                let to = shown(&parts[&0x12]);
                if place.allowed.lock().unwrap().contains(&to.ip()) {
                    place.socket.send_to(&parts[&0x13], to).ok();
                    self.counts.passed.fetch_add(1, Ordering::Relaxed);
                }
                return;
            }
            0x0003 | 0x0004 | 0x0008 | 0x0009 => {}
            _ => return,
        }
        self.asked += 1;
        let key = match self.check(bytes, &parts, signed) {
            Ok(key) => key,
            Err(number) => {
                self.counts.refused.fetch_add(1, Ordering::Relaxed);
                let parts = [
                    (0x09, vec![0, 0, 4, number]),
                    (0x14, REALM.into()),
                    (0x15, self.nonce()),
                ];
                back(&message(kind | 0x0110, &ticket, &parts, None));
                return;
            }
        };
        let good = kind | 0x0100;
        let mut tell = Vec::new();
        match kind {
            0x0003 => {
                let place = self.places.entry(from).or_insert_with(|| {
                    self.counts.places.fetch_add(1, Ordering::Relaxed);
                    open(self.ip, back.clone(), key)
                });
                tell.push((0x16, hidden(place.socket.local_addr().unwrap())));
                tell.push((0x20, hidden(from)));
                tell.push((0x0D, 600u32.to_be_bytes().to_vec()));
            }
            0x0004 => {
                let time = parts
                    .get(&0x0D)
                    .cloned()
                    .unwrap_or(600u32.to_be_bytes().to_vec());
                if time == [0; 4] {
                    if let Some(place) = self.places.remove(&from) {
                        place.is_over.store(true, Ordering::Relaxed);
                        self.counts.given_back.fetch_add(1, Ordering::Relaxed);
                    }
                }
                tell.push((0x0D, time));
            }
            _ => {
                let Some(place) = self.places.get(&from) else {
                    return;
                };
                assert_eq!(place.key, key, "another login");
                let peer = shown(&parts[&0x12]);
                place.allowed.lock().unwrap().push(peer.ip());
                if kind == 0x0009 {
                    let channel = u16::from_be_bytes([parts[&0x0C][0], parts[&0x0C][1]]);
                    place.channels.lock().unwrap().insert(channel, peer);
                }
            }
        }
        back(&message(good, &ticket, &tell, Some(&key)));
    }

    fn leave(&mut self, from: SocketAddr) {
        if let Some(place) = self.places.remove(&from) {
            place.is_over.store(true, Ordering::Relaxed);
        }
    }
}

/// An address for somebody. What comes there goes to them.
fn open(ip: IpAddr, back: Back, key: [u8; 16]) -> Place {
    let place = Place {
        socket: Arc::new(UdpSocket::bind((ip, 0)).unwrap()),
        key,
        allowed: Arc::default(),
        channels: Arc::default(),
        is_over: Arc::default(),
    };
    let (socket, allowed) = (place.socket.clone(), place.allowed.clone());
    let (channels, is_over) = (place.channels.clone(), place.is_over.clone());
    socket
        .set_read_timeout(Some(Duration::from_millis(200)))
        .unwrap();
    std::thread::spawn(move || {
        let mut packet = [0; 2000];
        while !is_over.load(Ordering::Relaxed) {
            let Ok((length, from)) = socket.recv_from(&mut packet) else {
                continue;
            };
            if !allowed.lock().unwrap().contains(&from.ip()) {
                continue;
            }
            let data = &packet[..length];
            let known = channels
                .lock()
                .unwrap()
                .iter()
                .find(|(_, peer)| **peer == from)
                .map(|(channel, _)| *channel);
            let bytes = match known {
                Some(channel) => {
                    let mut bytes = channel.to_be_bytes().to_vec();
                    bytes.extend((length as u16).to_be_bytes());
                    bytes.extend(data);
                    bytes
                }
                None => message(
                    0x0017,
                    &[7; 12],
                    &[(0x12, hidden(from)), (0x13, data.to_vec())],
                    None,
                ),
            };
            back(&bytes);
        }
    });
    place
}

/// Streams that can be encrypted.
trait Stream: Read + Write + Send {}
impl<T: Read + Write + Send> Stream for T {}

/// Takes the questions of one connection, until it ends.
fn serve(stream: impl Stream + 'static, from: SocketAddr, desk: &Mutex<Desk>, ends: &AtomicBool) {
    let stream: Arc<Mutex<Box<dyn Stream>>> = Arc::new(Mutex::new(Box::new(stream)));
    let writer = stream.clone();
    let back: Back = Arc::new(move |bytes| {
        let mut bytes = bytes.to_vec();
        bytes.resize(bytes.len().next_multiple_of(4), 0);
        writer.lock().unwrap().write_all(&bytes).ok();
    });
    let (mut waiting, mut part) = (Vec::new(), [0; 4096]);
    while !ends.load(Ordering::Relaxed) {
        let read = stream.lock().unwrap().read(&mut part);
        match read {
            Ok(0) => break,
            Ok(read) => waiting.extend(&part[..read]),
            Err(problem) => match problem.kind() {
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut => {}
                _ => break,
            },
        }
        while waiting.len() >= 4 {
            let length = usize::from(u16::from_be_bytes([waiting[2], waiting[3]]));
            let length = match waiting[0] >> 6 {
                0 => 20 + length,
                _ => (4 + length).next_multiple_of(4),
            };
            if waiting.len() < length {
                break;
            }
            let packet: Vec<u8> = waiting.drain(..length).collect();
            desk.lock().unwrap().hear(from, &packet, &back);
        }
        // Lets others write.
        std::thread::sleep(Duration::from_micros(200));
    }
    desk.lock().unwrap().leave(from);
}

fn accept(
    address: SocketAddr,
    secure: Option<Arc<ServerConfig>>,
    desk: Arc<Mutex<Desk>>,
    ends: Arc<AtomicBool>,
) -> SocketAddr {
    let listener = TcpListener::bind(address).unwrap();
    let address = listener.local_addr().unwrap();
    listener.set_nonblocking(true).unwrap();
    std::thread::spawn(move || {
        while !ends.load(Ordering::Relaxed) {
            let Ok((stream, from)) = listener.accept() else {
                std::thread::sleep(Duration::from_millis(5));
                continue;
            };
            stream.set_nonblocking(false).unwrap();
            stream.set_nodelay(true).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_millis(1)))
                .unwrap();
            let (secure, desk, ends) = (secure.clone(), desk.clone(), ends.clone());
            std::thread::spawn(move || match secure {
                Some(config) => {
                    let secure = ServerConnection::new(config).unwrap();
                    serve(StreamOwned::new(secure, stream), from, &desk, &ends);
                }
                None => serve(stream, from, &desk, &ends),
            });
        }
    });
    address
}

/// A relay for logins that end by themselves, made with this secret.
pub fn start(address: SocketAddr, secret: &str) -> RelayHere {
    let doors = Doors {
        packets: true,
        ..Default::default()
    };
    start_with(address, secret, doors)
}

pub fn start_with(address: SocketAddr, secret: &str, doors: Doors) -> RelayHere {
    // Without packets it still holds the number of the port, and stays silent.
    let socket = Arc::new(UdpSocket::bind(address).unwrap());
    socket.set_read_timeout(Some(SHORT)).unwrap();
    let address = socket.local_addr().unwrap();
    let counts = Arc::<Counts>::default();
    let is_over = Arc::<AtomicBool>::default();
    let desk = Arc::new(Mutex::new(Desk {
        ip: address.ip(),
        secret: secret.into(),
        places: HashMap::new(),
        counts: counts.clone(),
        asked: 0,
    }));
    if doors.streams {
        accept(address, None, desk.clone(), is_over.clone());
    }
    let secure = doors.secure.map(|config| {
        let any = (address.ip(), 0).into();
        accept(any, Some(config), desk.clone(), is_over.clone())
    });
    let (ends, packets) = (is_over.clone(), doors.packets);
    std::thread::spawn(move || {
        let mut packet = [0; 2000];
        while !ends.load(Ordering::Relaxed) {
            if let (Ok((length @ 4.., from)), true) = (socket.recv_from(&mut packet), packets) {
                let socket = socket.clone();
                let back: Back = Arc::new(move |bytes| drop(socket.send_to(bytes, from)));
                desk.lock().unwrap().hear(from, &packet[..length], &back);
            }
        }
        let desk = desk.lock().unwrap();
        desk.places
            .values()
            .for_each(|place| place.is_over.store(true, Ordering::Relaxed));
    });
    RelayHere {
        address,
        secure,
        counts,
        is_over,
    }
}
