//! A way over a relay, for players who cannot reach each other directly, or who
//! shall not see each other's address. The relay gives this side an address of
//! its own and passes everything on, without being able to read it. (TURN, RFC 8656)
//!
//! This only makes and reads the packets. Who sends them is in `relays.rs`.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::{Duration, Instant};

use aws_lc_rs::rand;

use super::secrets::{login_key, sign, SIGNATURE};
use super::Relay;

const COOKIE: u32 = 0x2112_A442;
const HEADER: usize = 20;
const IPV4: u8 = 1;
/// The relay shall pass on UDP.
const UDP: u8 = 17;

const ALLOCATE: u16 = 0x0003;
const REFRESH: u16 = 0x0004;
const BIND: u16 = 0x0009;
const SEND: u16 = 0x0016;
const DATA_CAME: u16 = 0x0017;
const GOOD: u16 = 0x0100;
const BAD: u16 = 0x0110;

const USER: u16 = 0x0006;
const SIGNED: u16 = 0x0008;
const PROBLEM: u16 = 0x0009;
const CHANNEL: u16 = 0x000C;
const LIFETIME: u16 = 0x000D;
const PEER: u16 = 0x0012;
const DATA: u16 = 0x0013;
const REALM: u16 = 0x0014;
const NONCE: u16 = 0x0015;
const RELAYED: u16 = 0x0016;
const TRANSPORT: u16 = 0x0019;

const WHO_ARE_YOU: u16 = 401;
const OLD_NONCE: u16 = 438;
const TOO_MANY: u16 = 486;

/// Packets to a bound channel begin with its number, which is in this range.
const FIRST_CHANNEL: u16 = 0x4000;
const LAST_CHANNEL: u16 = 0x4FFF;
/// What a player has addresses for, at most. A browser has about ten.
const MOST_PEERS: usize = 64;
/// A relay lets somebody through for five minutes, unless it is asked again.
const BIND_AGAIN: Duration = Duration::from_secs(4 * 60);
/// How long the address stays if the relay does not say so.
const USUAL_LIFETIME: u32 = 600;
/// After a question without an answer. Each time it waits twice as long.
const ASK_AGAIN: Duration = Duration::from_millis(250);
const LONGEST_WAIT: Duration = Duration::from_secs(2);
const MOST_QUESTIONS: u32 = 7;
/// For the only question on a way on which nothing gets lost.
const TIME_TO_ANSWER: Duration = Duration::from_secs(8);
pub const SILENT: &str = "the relay does not answer";
/// How often a relay may say that the login needs a newer nonce, for one question.
const MOST_RENEWALS: u32 = 3;

type Ticket = [u8; 12];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Question {
    Allocate,
    Refresh,
    Bind(SocketAddr),
}

struct Asked {
    question: Question,
    ticket: Ticket,
    bytes: Vec<u8>,
    is_signed: bool,
    renewals: u32,
    next: Instant,
    wait: Duration,
    left: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Passage {
    /// The relay was asked.
    Asked,
    Open,
    /// The relay does not pass anything on to this address.
    Denied,
}

struct Peer {
    channel: u16,
    passage: Passage,
    again: Instant,
}

/// What a packet of the relay means.
#[derive(Debug, PartialEq, Eq)]
pub enum Heard<'a> {
    /// It is not for this.
    Other,
    Nothing,
    /// Others reach this side at this address now.
    Ready(SocketAddr),
    From(SocketAddr, &'a [u8]),
    /// There is no way over this relay, or none any more.
    Failed(String),
}

pub struct Turn {
    /// Over a connection (TCP), where nothing has to be asked twice.
    is_sure: bool,
    user: String,
    password: String,
    realm: String,
    nonce: Vec<u8>,
    key: Option<[u8; 16]>,
    /// The address that the relay gave this side.
    place: Option<SocketAddr>,
    refresh: Option<Instant>,
    asked: Vec<Asked>,
    peers: HashMap<SocketAddr, Peer>,
    next_channel: u16,
    out: Vec<Vec<u8>>,
}

fn new_ticket() -> Ticket {
    let mut ticket = Ticket::default();
    // It only fails if the whole system is broken. Then the relay cannot tell questions apart.
    rand::fill(&mut ticket).ok();
    ticket
}

/// A message with its attributes, which are filled up to whole words.
struct Writer(Vec<u8>);

impl Writer {
    fn new(kind: u16, ticket: Ticket) -> Self {
        let mut bytes = Vec::with_capacity(128);
        bytes.extend(kind.to_be_bytes());
        bytes.extend([0, 0]);
        bytes.extend(COOKIE.to_be_bytes());
        bytes.extend(ticket);
        Self(bytes)
    }

    fn add(&mut self, kind: u16, value: &[u8]) {
        self.0.extend(kind.to_be_bytes());
        self.0.extend((value.len() as u16).to_be_bytes());
        self.0.extend(value);
        self.0.resize(self.0.len().next_multiple_of(4), 0);
        self.measure(0);
    }

    fn add_address(&mut self, kind: u16, address: SocketAddr) {
        let IpAddr::V4(ip) = address.ip() else { return };
        let mut value = vec![0, IPV4];
        value.extend((address.port() ^ (COOKIE >> 16) as u16).to_be_bytes());
        value.extend((u32::from(ip) ^ COOKIE).to_be_bytes());
        self.add(kind, &value);
    }

    fn measure(&mut self, more: usize) {
        let length = (self.0.len() - HEADER + more) as u16;
        self.0[2..4].copy_from_slice(&length.to_be_bytes());
    }

    fn sign(&mut self, key: &[u8]) {
        // The length already counts the signature, which is over all before it.
        self.measure(4 + SIGNATURE);
        let signature = sign(key, &[&self.0]);
        self.add(SIGNED, &signature);
    }
}

struct Reader<'a> {
    kind: u16,
    ticket: &'a [u8],
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Option<Self> {
        let kind = u16::from_be_bytes([*bytes.first()?, *bytes.get(1)?]);
        let length = usize::from(u16::from_be_bytes([*bytes.get(2)?, *bytes.get(3)?]));
        let is_one = kind >> 14 == 0 && bytes.get(4..8)? == COOKIE.to_be_bytes();
        let ticket = bytes.get(8..HEADER)?;
        let bytes = bytes.get(..HEADER + length)?;
        is_one.then_some(Self {
            kind,
            ticket,
            bytes,
        })
    }

    /// Where the value of an attribute is.
    fn find(&self, wanted: u16) -> Option<(usize, &'a [u8])> {
        let mut at = HEADER;
        loop {
            let head = self.bytes.get(at..at + 4)?;
            let length = usize::from(u16::from_be_bytes([head[2], head[3]]));
            let value = self.bytes.get(at + 4..at + 4 + length)?;
            if u16::from_be_bytes([head[0], head[1]]) == wanted {
                return Some((at, value));
            }
            at += 4 + length.next_multiple_of(4);
        }
    }

    fn get(&self, wanted: u16) -> Option<&'a [u8]> {
        self.find(wanted).map(|(_, value)| value)
    }

    fn number(&self, wanted: u16) -> Option<u32> {
        let bytes = self.get(wanted)?.get(..4)?;
        Some(u32::from_be_bytes(bytes.try_into().ok()?))
    }

    fn address(&self, wanted: u16) -> Option<SocketAddr> {
        let value = self.get(wanted)?;
        let (2.., Some(&IPV4)) = (value.len(), value.get(1)) else {
            return None;
        };
        let port = u16::from_be_bytes(value.get(2..4)?.try_into().ok()?);
        let ip = u32::from_be_bytes(value.get(4..8)?.try_into().ok()?);
        let ip = Ipv4Addr::from(ip ^ COOKIE);
        Some((ip, port ^ (COOKIE >> 16) as u16).into())
    }

    /// Such as 401, or 0 if the relay does not say.
    fn problem(&self) -> u16 {
        let value = self.get(PROBLEM).unwrap_or_default();
        match value {
            [_, _, class, number, ..] => u16::from(class & 7) * 100 + u16::from(*number),
            _ => 0,
        }
    }

    /// Whether the signature is right, if there is one.
    fn is_honest(&self, key: &[u8]) -> bool {
        let Some((at, signature)) = self.find(SIGNED) else {
            return true;
        };
        let length = (at - HEADER + 4 + SIGNATURE) as u16;
        let parts = [&self.bytes[..2], &length.to_be_bytes(), &self.bytes[4..at]];
        sign(key, &parts) == signature
    }
}

impl Turn {
    /// Asks a relay for a place.
    pub fn new(relay: &Relay, is_sure: bool, now: Instant) -> Self {
        let mut turn = Self {
            is_sure,
            user: relay.username.clone(),
            password: relay.credential.clone(),
            realm: String::new(),
            nonce: Vec::new(),
            key: None,
            place: None,
            refresh: None,
            asked: Vec::new(),
            peers: HashMap::new(),
            next_channel: FIRST_CHANNEL,
            out: Vec::new(),
        };
        turn.ask(Question::Allocate, 0, now);
        turn
    }

    /// Where others reach this side.
    pub fn place(&self) -> Option<SocketAddr> {
        self.place
    }

    /// The next packet for the relay.
    pub fn next(&mut self) -> Option<Vec<u8>> {
        (!self.out.is_empty()).then(|| self.out.remove(0))
    }

    fn ask(&mut self, question: Question, renewals: u32, now: Instant) {
        let ticket = new_ticket();
        let kind = match question {
            Question::Allocate => ALLOCATE,
            Question::Refresh => REFRESH,
            Question::Bind(_) => BIND,
        };
        let mut writer = Writer::new(kind, ticket);
        match question {
            Question::Allocate => writer.add(TRANSPORT, &[UDP, 0, 0, 0]),
            Question::Refresh => {}
            Question::Bind(peer) => {
                let channel = self.peers.get(&peer).map_or(0, |peer| peer.channel);
                let [high, low] = channel.to_be_bytes();
                writer.add(CHANNEL, &[high, low, 0, 0]);
                writer.add_address(PEER, peer);
            }
        }
        let is_signed = self.sign(&mut writer);
        self.out.push(writer.0.clone());
        let (wait, left) = match self.is_sure {
            true => (TIME_TO_ANSWER, 0),
            false => (ASK_AGAIN, MOST_QUESTIONS),
        };
        self.asked.push(Asked {
            question,
            ticket,
            bytes: writer.0,
            is_signed,
            renewals,
            next: now + wait,
            wait,
            left,
        });
    }

    /// The first question goes without a login: the relay says then what it wants.
    fn sign(&self, writer: &mut Writer) -> bool {
        let Some(key) = &self.key else { return false };
        writer.add(USER, self.user.as_bytes());
        writer.add(REALM, self.realm.as_bytes());
        writer.add(NONCE, &self.nonce);
        writer.sign(key);
        true
    }

    /// Asks again what was not answered, and keeps the address and its
    /// passages alive. Returns why it is over, if it is.
    pub fn go_on(&mut self, now: Instant) -> Option<String> {
        let mut silent = None;
        let out = &mut self.out;
        self.asked.retain_mut(|asked| {
            if asked.next > now {
                return true;
            }
            if asked.left == 0 {
                silent = Some(asked.question);
                return false;
            }
            out.push(asked.bytes.clone());
            asked.left -= 1;
            asked.wait = (asked.wait * 2).min(LONGEST_WAIT);
            asked.next = now + asked.wait;
            true
        });
        match silent {
            Some(Question::Bind(peer)) => drop(self.peers.remove(&peer)),
            Some(_) => return Some(SILENT.into()),
            None => {}
        }
        if self.refresh.is_some_and(|refresh| refresh <= now) {
            self.refresh = None;
            self.ask(Question::Refresh, 0, now);
        }
        let old: Vec<SocketAddr> = self
            .peers
            .iter_mut()
            .filter(|(_, peer)| peer.passage == Passage::Open && peer.again <= now)
            .map(|(address, peer)| {
                peer.again = now + BIND_AGAIN;
                *address
            })
            .collect();
        for peer in old {
            self.ask(Question::Bind(peer), 0, now);
        }
        None
    }

    /// Sends something to another player.
    pub fn send(&mut self, to: SocketAddr, bytes: &[u8], now: Instant) {
        if self.place.is_none() || !to.is_ipv4() {
            return;
        }
        if !self.peers.contains_key(&to) {
            if self.peers.len() >= MOST_PEERS || self.next_channel > LAST_CHANNEL {
                return;
            }
            let peer = Peer {
                channel: self.next_channel,
                passage: Passage::Asked,
                again: now + BIND_AGAIN,
            };
            self.next_channel += 1;
            self.peers.insert(to, peer);
            self.ask(Question::Bind(to), 0, now);
        }
        let peer = &self.peers[&to];
        match peer.passage {
            Passage::Open => {
                let mut packet = Vec::with_capacity(4 + bytes.len());
                packet.extend(peer.channel.to_be_bytes());
                packet.extend((bytes.len() as u16).to_be_bytes());
                packet.extend(bytes);
                self.out.push(packet);
            }
            Passage::Asked => {
                let mut writer = Writer::new(SEND, new_ticket());
                writer.add_address(PEER, to);
                writer.add(DATA, bytes);
                self.out.push(writer.0);
            }
            Passage::Denied => {}
        }
    }

    /// Gives the address back.
    pub fn close(&mut self) {
        if self.place.take().is_some() {
            let mut writer = Writer::new(REFRESH, new_ticket());
            writer.add(LIFETIME, &0u32.to_be_bytes());
            self.sign(&mut writer);
            self.out.push(writer.0);
        }
    }

    /// Reads a packet that came from the address of the relay.
    pub fn hear<'a>(&mut self, bytes: &'a [u8], now: Instant) -> Heard<'a> {
        if let Some(channel @ FIRST_CHANNEL..=LAST_CHANNEL) = bytes
            .get(..2)
            .map(|bytes| u16::from_be_bytes([bytes[0], bytes[1]]))
        {
            let peer = self.peers.iter().find(|(_, peer)| peer.channel == channel);
            let length = bytes
                .get(2..4)
                .map(|bytes| usize::from(u16::from_be_bytes([bytes[0], bytes[1]])));
            let data = length.and_then(|length| bytes.get(4..4 + length));
            return match (peer, data) {
                (Some((from, _)), Some(data)) => Heard::From(*from, data),
                _ => Heard::Nothing,
            };
        }
        let Some(reader) = Reader::new(bytes) else {
            return Heard::Other;
        };
        if reader.kind == DATA_CAME {
            return match (reader.address(PEER), reader.get(DATA)) {
                (Some(from), Some(data)) => Heard::From(from, data),
                _ => Heard::Nothing,
            };
        }
        let asked = |asked: &Asked| asked.ticket == reader.ticket;
        let Some(at) = self.asked.iter().position(asked) else {
            return Heard::Other;
        };
        if self.key.is_some_and(|key| !reader.is_honest(&key)) {
            return Heard::Nothing;
        }
        let asked = self.asked.swap_remove(at);
        match reader.kind & BAD {
            GOOD => self.agreed(asked.question, &reader, now),
            BAD => self.refused(&asked, &reader, now),
            _ => Heard::Nothing,
        }
    }

    fn agreed<'a>(&mut self, question: Question, reader: &Reader, now: Instant) -> Heard<'a> {
        if let Question::Bind(address) = question {
            if let Some(peer) = self.peers.get_mut(&address) {
                peer.passage = Passage::Open;
                peer.again = now + BIND_AGAIN;
            }
            return Heard::Nothing;
        }
        let lifetime = reader.number(LIFETIME).unwrap_or(USUAL_LIFETIME);
        self.refresh = Some(now + Duration::from_secs(u64::from(lifetime / 2).max(1)));
        if question == Question::Refresh {
            return Heard::Nothing;
        }
        match reader.address(RELAYED) {
            Some(place) => {
                self.place = Some(place);
                Heard::Ready(place)
            }
            None => Heard::Failed("the relay gave no address".into()),
        }
    }

    fn refused<'a>(&mut self, asked: &Asked, reader: &Reader, now: Instant) -> Heard<'a> {
        let problem = reader.problem();
        let wants_login = problem == WHO_ARE_YOU && !asked.is_signed;
        let wants_newer = problem == OLD_NONCE && asked.renewals < MOST_RENEWALS;
        if let (true, Some(nonce)) = (wants_login || wants_newer, reader.get(NONCE)) {
            self.nonce = nonce.to_vec();
            if let Some(realm) = reader.get(REALM) {
                self.realm = String::from_utf8_lossy(realm).into_owned();
            }
            self.key = Some(login_key(&self.user, &self.realm, &self.password));
            self.ask(asked.question, asked.renewals + 1, now);
            return Heard::Nothing;
        }
        if let Question::Bind(address) = asked.question {
            log::debug!("the relay passes nothing on to an address: {problem}");
            if let Some(peer) = self.peers.get_mut(&address) {
                peer.passage = Passage::Denied;
            }
            return Heard::Nothing;
        }
        Heard::Failed(match problem {
            WHO_ARE_YOU => "the relay does not accept the login".into(),
            TOO_MANY => "the relay has no place left".into(),
            _ => format!("the relay refused: {problem}"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The example of RFC 5769, 2.4: a question with a login.
    #[test]
    fn a_signature_is_the_one_of_others() {
        let mut ticket = Ticket::default();
        ticket.copy_from_slice(&[
            0x78, 0xad, 0x34, 0x33, 0xc6, 0xad, 0x72, 0xc0, 0x29, 0xda, 0x41, 0x2e,
        ]);
        let user = "\u{30DE}\u{30C8}\u{30EA}\u{30C3}\u{30AF}\u{30B9}";
        let mut writer = Writer::new(1, ticket);
        writer.add(USER, user.as_bytes());
        writer.add(NONCE, b"f//499k954d6OL34oL9FSTvy64sA");
        writer.add(REALM, b"example.org");
        let key = login_key(user, "example.org", "TheMatrIX");
        writer.sign(&key);
        let should = [
            0xf6, 0x70, 0x24, 0x65, 0x6d, 0xd6, 0x4a, 0x3e, 0x02, 0xb8, 0xe0, 0x71, 0x2e, 0x85,
            0xc9, 0xa2, 0x8c, 0xa8, 0x96, 0x66,
        ];
        let reader = Reader::new(&writer.0).unwrap();
        assert_eq!(reader.get(SIGNED).unwrap(), should);
        assert!(reader.is_honest(&key));
        assert!(!reader.is_honest(b"another key"));
    }

    #[test]
    fn broken_packets_do_no_harm() {
        let now = Instant::now();
        let relay = Relay::default();
        let mut turn = Turn::new(&relay, false, now);
        let mut answer = turn.next().unwrap();
        answer[0] = 1;
        for length in 0..answer.len() {
            assert_eq!(turn.hear(&answer[..length], now), Heard::Other);
        }
        assert_eq!(turn.hear(&[0x40, 0, 0xFF, 0xFF, 1], now), Heard::Nothing);
        assert!(matches!(turn.hear(&answer, now), Heard::Failed(_)));
    }

    #[test]
    fn a_silent_relay_is_given_up() {
        let mut now = Instant::now();
        let began = now;
        let relay = Relay::default();
        let mut turn = Turn::new(&relay, false, now);
        while turn.go_on(now).is_none() {
            now += Duration::from_millis(100);
            assert!(now - began < Duration::from_secs(15));
        }
        assert!(now - began > Duration::from_secs(5));
    }
}
