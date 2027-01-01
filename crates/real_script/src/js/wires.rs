//! What pages reach over the network: servers, and other players directly.
//! The names of browsers for it are in `three/wires.js`.
//!
//! Nothing here needs the world, so it also works after an `await`.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

#[cfg(not(target_arch = "wasm32"))]
use real_net::fetch::{Fetch, Request};
use real_net::{ChannelKind, Link, LinkEvent, Relay, Socket, SocketEvent, Ways};

use super::three::Numbers;
#[cfg(not(target_arch = "wasm32"))]
use super::worker::{News, Outbox, Worker};
use crate::data::Data;

/// The number for bytes that a command uses next. Data has none itself.
pub(super) const PARCEL: i32 = 19;
/// More at once are a mistake of the page.
const MOST: usize = 256;
/// Bytes of random numbers in one go, as in browsers.
const MOST_RANDOM: usize = 65536;

enum Wire {
    Link(Link),
    Socket(Socket),
    #[cfg(not(target_arch = "wasm32"))]
    Fetch(Fetch),
    #[cfg(not(target_arch = "wasm32"))]
    Worker(Worker),
}

#[derive(Default)]
pub(super) struct Wires {
    last: u32,
    all: BTreeMap<u32, Wire>,
    /// What the page wants to send with its next command.
    parcel: Vec<u8>,
    /// Bytes that came with the latest news.
    parcels: Vec<Vec<u8>>,
    /// Only a worker has one, for its page.
    #[cfg(not(target_arch = "wasm32"))]
    outbox: Option<Outbox>,
    /// A worker that ended itself.
    #[cfg(not(target_arch = "wasm32"))]
    is_closed: bool,
}

/// Those of one world. All end when the scripts do.
#[derive(Default)]
pub(super) struct Own(Rc<RefCell<Wires>>);

#[cfg(not(target_arch = "wasm32"))]
impl Own {
    pub fn of_worker(outbox: Outbox) -> Self {
        Self(Rc::new(RefCell::new(Wires {
            outbox: Some(outbox),
            ..Wires::default()
        })))
    }
}

impl Drop for Own {
    fn drop(&mut self) {
        self.0.take();
    }
}

thread_local! {
    /// The ones of the scripts that ran last.
    static WIRES: RefCell<Rc<RefCell<Wires>>> = RefCell::default();
}

pub(super) fn enter(own: &Own) {
    WIRES.with_borrow_mut(|current| {
        if !Rc::ptr_eq(current, &own.0) {
            *current = own.0.clone();
        }
    });
}

fn with<T>(run: impl FnOnce(&mut Wires) -> T) -> T {
    let wires = WIRES.with_borrow(Rc::clone);
    let mut wires = wires.borrow_mut();
    run(&mut wires)
}

#[cfg(not(target_arch = "wasm32"))]
/// Whether this is the thread of a worker, where no world is.
pub(super) fn is_worker() -> bool {
    with(|wires| wires.outbox.is_some())
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn is_closed() -> bool {
    with(|wires| wires.is_closed)
}

#[cfg(not(target_arch = "wasm32"))]
/// Tells the page of a worker about a mistake.
pub(super) fn fail(why: &str) {
    with(|wires| {
        if let Some(outbox) = &wires.outbox {
            outbox.fail(why);
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
/// The bytes of a message for a worker.
pub(super) fn arrived(bytes: Vec<u8>) {
    with(|wires| wires.parcels = vec![bytes]);
}

pub(super) fn pour(lists: &[Numbers]) -> Result<Data, String> {
    let [Numbers::Bytes(bytes)] = lists else {
        return Err("only bytes can be sent".into());
    };
    with(|wires| wires.parcel.clone_from(bytes));
    Ok(Data::Nil)
}

/// Bytes of the latest news, or random ones.
pub(super) fn pull(name: &str, part: usize) -> Result<Numbers, String> {
    #[cfg(not(target_arch = "wasm32"))]
    if name == "random" {
        return Ok(Numbers::Bytes(real_net::fetch::random(
            part.min(MOST_RANDOM),
        )));
    }
    let _ = (name, MOST_RANDOM);
    with(|wires| {
        let parcel = wires.parcels.get_mut(part).map(std::mem::take);
        parcel
            .map(Numbers::Bytes)
            .ok_or_else(|| "these bytes are gone".into())
    })
}

pub(super) fn command(data: &[Data]) -> Result<Data, String> {
    let text = |index: usize| match data.get(index) {
        Some(Data::Text(text)) => text.as_str(),
        _ => "",
    };
    let id = match data.get(1) {
        Some(Data::Number(id)) => *id as u32,
        _ => 0,
    };
    with(|wires| match text(0) {
        "link" => {
            let servers = list(data.get(1)).filter_map(as_text).map(str::to_string);
            let relays = list(data.get(2)).filter_map(|relay| {
                let mut words = list(Some(relay)).filter_map(as_text).map(str::to_string);
                Some(Relay {
                    username: words.next()?,
                    credential: words.next()?,
                    urls: words.collect(),
                })
            });
            let ways = Ways {
                servers: servers.collect(),
                relays: relays.collect(),
                relay_only: matches!(data.get(3), Some(Data::Bool(true))),
            };
            wires.add(|| Wire::Link(Link::new(&ways)))
        }
        "socket" => wires.add(|| Wire::Socket(Socket::open(text(1)))),
        #[cfg(not(target_arch = "wasm32"))]
        "fetch" => {
            let headers = list(data.get(3)).filter_map(|pair| {
                let mut pair = list(Some(pair)).filter_map(as_text).map(str::to_string);
                Some((pair.next()?, pair.next()?))
            });
            let request = Request {
                method: text(1).into(),
                address: text(2).into(),
                headers: headers.collect(),
                body: std::mem::take(&mut wires.parcel),
            };
            wires.add(|| Wire::Fetch(Fetch::new(request)))
        }
        #[cfg(not(target_arch = "wasm32"))]
        "worker" => {
            let worker = Worker::new(data[1..].to_vec())?;
            wires.add(|| Wire::Worker(worker))
        }
        #[cfg(not(target_arch = "wasm32"))]
        "post" | "fail" | "leave" => {
            let bytes = std::mem::take(&mut wires.parcel);
            let outbox = wires.outbox.as_ref().ok_or("this is not a worker")?;
            match text(0) {
                "post" => outbox.post((text(1).into(), bytes)),
                "fail" => outbox.fail(text(1)),
                _ => {
                    outbox.close();
                    wires.is_closed = true;
                }
            }
            Ok(Data::Nil)
        }
        "news" => Ok(wires.news()),
        "drop" => {
            wires.all.remove(&id);
            Ok(Data::Nil)
        }
        name => {
            let parcel = std::mem::take(&mut wires.parcel);
            match wires.all.get(&id) {
                Some(Wire::Link(link)) => on_link(link, name, data, &parcel),
                Some(Wire::Socket(socket)) => on_socket(socket, name, data, &parcel),
                #[cfg(not(target_arch = "wasm32"))]
                Some(Wire::Worker(worker)) => {
                    worker.send((text(2).into(), parcel));
                    Ok(Data::Nil)
                }
                // It ended meanwhile.
                _ => Ok(Data::Nil),
            }
        }
    })
}

fn list(data: Option<&Data>) -> impl Iterator<Item = &Data> {
    let list = match data {
        Some(Data::List(list)) => list.as_slice(),
        _ => &[],
    };
    list.iter()
}

fn as_text(data: &Data) -> Option<&str> {
    match data {
        Data::Text(text) => Some(text),
        _ => None,
    }
}

fn on_link(link: &Link, name: &str, data: &[Data], parcel: &[u8]) -> Result<Data, String> {
    match (name, &data[2..]) {
        ("offer", [Data::List(channels)]) => {
            let channels = channels.iter().map(|channel| {
                let mut parts = list(Some(channel));
                let label = parts.next().and_then(as_text).unwrap_or_default();
                ChannelKind {
                    label: label.into(),
                    ordered: parts.next() != Some(&Data::Bool(false)),
                    retries: match parts.next() {
                        Some(Data::Number(retries)) => Some(*retries as u16),
                        _ => None,
                    },
                }
            });
            link.offer(&channels.collect::<Vec<_>>());
        }
        ("describe", [Data::Bool(is_offer), Data::Text(sdp)]) => link.describe(*is_offer, sdp),
        ("candidate", [Data::Text(candidate)]) => link.candidate(candidate),
        ("send", [Data::Text(channel), Data::Text(text)]) => {
            link.send(channel, true, text.as_bytes());
        }
        ("send", [Data::Text(channel), ..]) => link.send(channel, false, parcel),
        ("waiting", _) => return Ok((link.waiting() as f64).into()),
        _ => return Err(format!("a connection cannot do `{name}` like this")),
    }
    Ok(Data::Nil)
}

fn on_socket(socket: &Socket, name: &str, data: &[Data], parcel: &[u8]) -> Result<Data, String> {
    match (name, &data[2..]) {
        ("send", [Data::Text(text)]) => socket.send_text(text),
        ("send", _) => socket.send_bytes(parcel),
        ("close", [Data::Number(code), Data::Text(why)]) => socket.close(*code as u16, why),
        _ => return Err(format!("a WebSocket cannot do `{name}` like this")),
    }
    Ok(Data::Nil)
}

impl Wires {
    fn add(&mut self, make: impl FnOnce() -> Wire) -> Result<Data, String> {
        if self.all.len() >= MOST {
            return Err("this page has too many connections".into());
        }
        self.last += 1;
        self.all.insert(self.last, make());
        Ok(f64::from(self.last).into())
    }

    /// Everything that happened since the last time.
    fn news(&mut self) -> Data {
        self.parcels.clear();
        let mut news = Vec::new();
        let mut ended = Vec::new();
        for (&id, wire) in &mut self.all {
            let mut tell = |kind: &str, more: Vec<(&'static str, Data)>| {
                let all = [("id", f64::from(id).into()), ("kind", kind.into())];
                let all = all.into_iter().chain(more);
                news.push(Data::Map(
                    all.map(|(name, data)| (name.into(), data)).collect(),
                ));
            };
            let mut pack = |bytes: Vec<u8>| {
                self.parcels.push(bytes);
                Data::from((self.parcels.len() - 1) as f64)
            };
            match wire {
                Wire::Link(link) => {
                    while let Some(event) = link.poll() {
                        match event {
                            LinkEvent::Description { is_offer, sdp } => tell(
                                "description",
                                vec![("is_offer", is_offer.into()), ("sdp", sdp.into())],
                            ),
                            LinkEvent::Candidate(text) => {
                                tell("candidate", vec![("text", text.into())]);
                            }
                            LinkEvent::Connected => tell("connected", Vec::new()),
                            LinkEvent::Open(label) => tell("open", vec![("label", label.into())]),
                            LinkEvent::Message {
                                channel,
                                is_text,
                                data,
                            } => {
                                let data = match is_text {
                                    true => {
                                        let text = String::from_utf8_lossy(&data).into_owned();
                                        ("text", text.into())
                                    }
                                    false => ("bytes", pack(data)),
                                };
                                tell("message", vec![("label", channel.into()), data]);
                            }
                            LinkEvent::Closed(why) => {
                                ended.push(id);
                                tell("closed", vec![("why", why.into())]);
                            }
                        }
                    }
                }
                Wire::Socket(socket) => {
                    while let Some(event) = socket.poll() {
                        match event {
                            SocketEvent::Open => tell("open", Vec::new()),
                            SocketEvent::Text(text) => tell("message", vec![("text", text.into())]),
                            SocketEvent::Bytes(bytes) => {
                                tell("message", vec![("bytes", pack(bytes))]);
                            }
                            SocketEvent::Closed { code, why } => {
                                ended.push(id);
                                let code = f64::from(code).into();
                                tell("closed", vec![("code", code), ("why", why.into())]);
                            }
                        }
                    }
                }
                #[cfg(not(target_arch = "wasm32"))]
                Wire::Fetch(fetch) => {
                    let Some(answer) = fetch.poll() else { continue };
                    ended.push(id);
                    match answer {
                        Ok(answer) => {
                            let headers = answer.headers.into_iter();
                            let headers = headers
                                .map(|(name, value)| Data::List(vec![name.into(), value.into()]));
                            let more = vec![
                                ("status", f64::from(answer.status).into()),
                                ("reason", answer.reason.into()),
                                ("address", answer.address.into()),
                                ("headers", Data::List(headers.collect())),
                                ("bytes", pack(answer.body)),
                            ];
                            tell("answer", more);
                        }
                        Err(why) => tell("closed", vec![("why", why.into())]),
                    }
                }
                #[cfg(not(target_arch = "wasm32"))]
                Wire::Worker(worker) => {
                    while let Some(event) = worker.poll() {
                        match event {
                            News::Message((text, bytes)) => {
                                let more = vec![("text", text.into()), ("bytes", pack(bytes))];
                                tell("message", more);
                            }
                            News::Failed(why) => tell("error", vec![("why", why.into())]),
                            News::Closed => {
                                ended.push(id);
                                tell("closed", Vec::new());
                            }
                        }
                    }
                }
            }
        }
        for id in ended {
            self.all.remove(&id);
        }
        Data::List(news)
    }
}
