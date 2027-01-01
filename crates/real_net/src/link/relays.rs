//! The relays of a connection, and the ways to reach them: packets (UDP) are the
//! fastest, but some networks only let connections (TCP) out, or only encrypted ones
//! (TLS). So the next way is tried when one does not answer soon, and the first one on
//! which the relay gives a place is kept.

use std::collections::VecDeque;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use super::native::address_of;
use super::pipe::{Bell, Came, Pipe};
use super::turn::{Heard, Turn, SILENT};
use super::{Relay, Ways};

/// How long a way may take before the next one is tried beside it.
const HEAD_START: Duration = Duration::from_millis(500);
const USUAL_PORT: u16 = 3478;
const USUAL_SECURE_PORT: u16 = 5349;
/// Hardly any network closes it, because all websites need it.
const WEB_PORT: u16 = 443;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Packets,
    Stream,
    Secure,
}

/// Where a relay can be asked.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Door {
    kind: Kind,
    host: String,
    port: u16,
}

impl Door {
    /// Reads an address such as `turn:turn.example.com:3478?transport=udp`.
    fn new(url: &str) -> Option<Self> {
        let (scheme, place) = url.split_once(':')?;
        let (place, transport) = match place.split_once("?transport=") {
            Some((place, transport)) => (place, Some(transport)),
            None => (place, None),
        };
        let kind = match (scheme, transport) {
            ("turn", None | Some("udp")) => Kind::Packets,
            ("turn", Some("tcp")) => Kind::Stream,
            ("turns", None | Some("tcp")) => Kind::Secure,
            _ => return None,
        };
        let usual = match kind {
            Kind::Secure => USUAL_SECURE_PORT,
            _ => USUAL_PORT,
        };
        let (host, port) = match place.split_once(':') {
            Some((host, port)) => (host, port.parse().ok()?),
            None => (place, usual),
        };
        (!host.is_empty()).then(|| Self {
            kind,
            host: host.into(),
            port,
        })
    }
}

/// The doors of a relay in the order in which they are tried: one of each kind first.
fn doors(urls: &[String]) -> VecDeque<Door> {
    let mut all: Vec<Door> = urls.iter().filter_map(|url| Door::new(url)).collect();
    all.sort_by_key(|door| {
        (
            door.kind,
            door.kind == Kind::Secure && door.port != WEB_PORT,
        )
    });
    let mut ranked: Vec<(usize, Door)> = Vec::new();
    for door in all {
        let earlier = ranked.iter().filter(|(_, one)| one.kind == door.kind);
        ranked.push((earlier.count(), door));
    }
    ranked.sort_by_key(|(rank, door)| (*rank, door.kind));
    ranked.into_iter().map(|(_, door)| door).collect()
}

enum Line {
    Packets(SocketAddr),
    Pipe(Pipe),
}

/// A way that is tried or used.
struct Try {
    line: Line,
    /// Not there before the connection is.
    turn: Option<Turn>,
}

impl Try {
    fn empty(&mut self, socket: &UdpSocket) {
        let Some(turn) = &mut self.turn else { return };
        while let Some(packet) = turn.next() {
            match &self.line {
                Line::Packets(server) => drop(socket.send_to(&packet, server)),
                Line::Pipe(pipe) => pipe.send(packet),
            }
        }
    }

    fn place(&self) -> Option<SocketAddr> {
        self.turn.as_ref()?.place()
    }
}

struct Reach {
    relay: Relay,
    doors: VecDeque<Door>,
    /// Only one is left once it has a place.
    tries: Vec<Try>,
    next: Instant,
    /// Why there is no way, as far as that is known.
    why: String,
}

impl Reach {
    fn has_place(&self) -> bool {
        self.tries.iter().any(|one| one.place().is_some())
    }

    /// A way that did not work. The next one need not wait any longer.
    fn give_up(&mut self, at: usize, why: String, now: Instant) {
        if self.has_place() {
            // It was the one in use, and the other player only knows this place.
            self.doors.clear();
        }
        self.tries.remove(at);
        self.next = now;
        // Silence says the least.
        if self.why == SILENT {
            self.why = why;
        }
    }

    fn knock(&mut self, home: SocketAddr, now: Instant) {
        let Some(door) = self.doors.pop_front() else {
            return;
        };
        self.next = now + HEAD_START;
        let Door { kind, host, port } = &door;
        let one = match kind {
            Kind::Packets => address_of(host, *port).map(|server| Try {
                line: Line::Packets(server),
                turn: Some(Turn::new(&self.relay, false, now)),
            }),
            _ => UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))
                .ok()
                .map(|socket| Try {
                    line: Line::Pipe(Pipe::open(
                        host,
                        *port,
                        *kind == Kind::Secure,
                        Bell { socket, home },
                    )),
                    turn: None,
                }),
        };
        match one {
            Some(one) => self.tries.push(one),
            None => {
                log::warn!("{host} is not known here");
                self.next = now;
            }
        }
    }
}

/// What came over a relay.
#[derive(Debug, PartialEq, Eq)]
pub enum News {
    Nothing,
    /// Others reach this side at this address now.
    Ready(SocketAddr),
    Data {
        from: SocketAddr,
        place: SocketAddr,
        bytes: Vec<u8>,
    },
}

pub struct Relays {
    all: Vec<Reach>,
    /// Where an empty packet wakes the connection up.
    home: SocketAddr,
}

impl Relays {
    pub fn new(ways: &Ways, home: SocketAddr) -> Self {
        let now = Instant::now();
        let mut all = Vec::new();
        for relay in &ways.relays {
            let doors = doors(&relay.urls);
            if doors.is_empty() {
                log::warn!("a relay cannot be used here: {:?}", relay.urls);
                continue;
            }
            all.push(Reach {
                relay: relay.clone(),
                doors,
                tries: Vec::new(),
                next: now,
                why: SILENT.into(),
            });
        }
        Self { all, home }
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn has(&self, place: SocketAddr) -> bool {
        let mut tries = self.all.iter().flat_map(|reach| &reach.tries);
        tries.any(|one| one.place() == Some(place))
    }

    pub fn send(&mut self, place: SocketAddr, to: SocketAddr, bytes: &[u8], socket: &UdpSocket) {
        for one in self.all.iter_mut().flat_map(|reach| &mut reach.tries) {
            if one.place() == Some(place) {
                if let Some(turn) = &mut one.turn {
                    turn.send(to, bytes, Instant::now());
                }
                one.empty(socket);
            }
        }
    }

    /// Asks again, tries the next ways, and lets go of relays that cannot be reached.
    /// Returns why the last one was lost.
    pub fn tend(&mut self, socket: &UdpSocket, now: Instant) -> Option<String> {
        let mut lost = None;
        let home = self.home;
        self.all.retain_mut(|reach| {
            let mut at = 0;
            while at < reach.tries.len() {
                let one = &mut reach.tries[at];
                let end = one.turn.as_mut().and_then(|turn| turn.go_on(now));
                one.empty(socket);
                match end {
                    Some(why) => reach.give_up(at, why, now),
                    None => at += 1,
                }
            }
            while !reach.has_place() && reach.next <= now && !reach.doors.is_empty() {
                reach.knock(home, now);
                reach.tries.iter_mut().for_each(|one| one.empty(socket));
            }
            let is_there = !reach.tries.is_empty() || !reach.doors.is_empty();
            if !is_there {
                log::warn!("{}", reach.why);
                lost = Some(reach.why.clone());
            }
            is_there
        });
        lost.filter(|_| self.all.is_empty())
    }

    /// Reads a packet that came directly. `None` if it is not from a relay.
    pub fn hear(&mut self, from: SocketAddr, bytes: &[u8], now: Instant) -> Option<News> {
        for reach in &mut self.all {
            let is_it = |one: &Try| matches!(one.line, Line::Packets(server) if server == from);
            if let Some(at) = reach.tries.iter().position(is_it) {
                if let Some(news) = take(reach, at, bytes, now) {
                    return Some(news);
                }
            }
        }
        None
    }

    /// The next thing that came over a connection to a relay.
    pub fn next(&mut self, now: Instant) -> Option<News> {
        for reach in &mut self.all {
            for at in 0..reach.tries.len() {
                let Line::Pipe(pipe) = &reach.tries[at].line else {
                    continue;
                };
                return Some(match pipe.hear() {
                    None => continue,
                    Some(Came::Open) => {
                        // Nothing gets lost there, so it asks only once.
                        reach.tries[at].turn = Some(Turn::new(&reach.relay, true, now));
                        News::Nothing
                    }
                    Some(Came::Packet(bytes)) => {
                        take(reach, at, &bytes, now).unwrap_or(News::Nothing)
                    }
                    Some(Came::Closed(why)) => {
                        reach.give_up(at, why, now);
                        News::Nothing
                    }
                });
            }
        }
        None
    }

    pub fn leave(&mut self, socket: &UdpSocket) {
        for one in self.all.iter_mut().flat_map(|reach| &mut reach.tries) {
            if let Some(turn) = &mut one.turn {
                turn.close();
            }
            one.empty(socket);
        }
    }
}

fn take(reach: &mut Reach, at: usize, bytes: &[u8], now: Instant) -> Option<News> {
    let turn = reach.tries[at].turn.as_mut()?;
    match turn.hear(bytes, now) {
        Heard::Other => None,
        Heard::Nothing => Some(News::Nothing),
        Heard::From(from, bytes) => Some(match turn.place() {
            Some(place) => News::Data {
                from,
                place,
                bytes: bytes.to_vec(),
            },
            None => News::Nothing,
        }),
        Heard::Ready(place) => {
            // This way works, so the others are not needed.
            let one = reach.tries.swap_remove(at);
            reach.tries = vec![one];
            reach.doors.clear();
            Some(News::Ready(place))
        }
        Heard::Failed(why) => {
            // The relay answered, and would say the same on every other way.
            reach.tries.clear();
            reach.doors.clear();
            reach.why = why;
            Some(News::Nothing)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ways_to_a_relay_are_tried_in_a_useful_order() {
        // As Cloudflare tells them.
        let urls = [
            "turn:turn.example.com:3478?transport=udp",
            "turn:turn.example.com:3478?transport=tcp",
            "turns:turn.example.com:5349?transport=tcp",
            "turn:turn.example.com:53?transport=udp",
            "turn:turn.example.com:80?transport=tcp",
            "turns:turn.example.com:443?transport=tcp",
        ];
        let ports: Vec<u16> = doors(&urls.map(String::from))
            .iter()
            .map(|door| door.port)
            .collect();
        assert_eq!(ports, [3478, 3478, 443, 53, 80, 5349]);
    }

    #[test]
    fn addresses_of_relays_are_read() {
        let door = |url| Door::new(url).map(|door| (door.kind, door.host, door.port));
        let host = || "a.example".to_string();
        assert_eq!(door("turn:a.example"), Some((Kind::Packets, host(), 3478)));
        assert_eq!(door("turns:a.example"), Some((Kind::Secure, host(), 5349)));
        for wrong in [
            "stun:a.example",
            "turns:a?transport=udp",
            "turn:a:b",
            "turn:",
            "a",
        ] {
            assert_eq!(door(wrong), None, "{wrong}");
        }
    }
}
