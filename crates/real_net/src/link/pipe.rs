//! A way to a relay over TCP, which can be encrypted (TLS). Some networks let nothing
//! else out. One thread connects and reads, another one writes, so that the connection
//! between the players never waits for them.

use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

use rustls::pki_types::ServerName;
use rustls::ClientConnection;

use crate::socket::{encryption, reach};

const UNREACHABLE: &str = "the relay cannot be reached";
const UNTRUSTED: &str = "the certificate of the relay is not valid";
const ENDED: &str = "the relay ended the connection";
const TIME_TO_GREET: Duration = Duration::from_secs(8);
const TIME_TO_WRITE: Duration = Duration::from_secs(10);
/// What waits to be sent, at most. More gets lost, as it would on a slow way over UDP,
/// and the players then send less.
const MOST_WAITING: usize = 512 << 10;
const READ_AT_ONCE: usize = 16 << 10;
const STUN_HEADER: usize = 20;
const CHANNEL_HEADER: usize = 4;

#[derive(Debug, PartialEq, Eq)]
pub enum Came {
    /// The relay can be asked now.
    Open,
    Packet(Vec<u8>),
    Closed(String),
}

/// Wakes the connection up when something came. An empty packet does it.
pub struct Bell {
    pub socket: UdpSocket,
    pub home: SocketAddr,
}

/// Letting go of it closes it, after everything was sent.
pub struct Pipe {
    out: Arc<Sender<Vec<u8>>>,
    came: Receiver<Came>,
    waiting: Arc<AtomicUsize>,
}

type Secure = Option<Arc<Mutex<ClientConnection>>>;

impl Pipe {
    pub fn open(host: &str, port: u16, is_secure: bool, bell: Bell) -> Self {
        let (out, wanted) = channel();
        let (sender, came) = channel();
        let out = Arc::new(out);
        let waiting = Arc::new(AtomicUsize::new(0));
        let (host, nudge, left) = (host.to_string(), Arc::downgrade(&out), waiting.clone());
        std::thread::Builder::new()
            .name("relay".into())
            .spawn(move || {
                let tell = |came: Came| {
                    let is_heard = sender.send(came).is_ok();
                    bell.socket.send_to(&[], bell.home).ok();
                    is_heard
                };
                let why = match greet(&host, port, is_secure) {
                    Ok((stream, secure)) => {
                        // Somebody else may have been faster meanwhile.
                        if !tell(Came::Open) {
                            return;
                        }
                        listen(stream, secure, wanted, left, &nudge, &tell)
                    }
                    Err(why) => why,
                };
                tell(Came::Closed(why));
            })
            .expect("no thread for a connection");
        Self { out, came, waiting }
    }

    pub fn send(&self, mut packet: Vec<u8>) {
        // So that the relay finds where the next one begins.
        packet.resize(packet.len().next_multiple_of(4), 0);
        if self.waiting.load(Ordering::Relaxed) + packet.len() > MOST_WAITING {
            return;
        }
        self.waiting.fetch_add(packet.len(), Ordering::Relaxed);
        self.out.send(packet).ok();
    }

    pub fn hear(&self) -> Option<Came> {
        self.came.try_recv().ok()
    }
}

fn greet(host: &str, port: u16, is_secure: bool) -> Result<(TcpStream, Secure), String> {
    let failed = |problem: String| {
        log::debug!("{host}:{port}: {problem}");
        UNREACHABLE.to_string()
    };
    let mut stream = reach(host, port).map_err(failed)?;
    stream.set_write_timeout(Some(TIME_TO_WRITE)).ok();
    if !is_secure {
        return Ok((stream, None));
    }
    let name = ServerName::try_from(host.to_string()).map_err(|why| failed(why.to_string()))?;
    let made = ClientConnection::new(encryption()?, name);
    let mut secure = made.map_err(|why| failed(why.to_string()))?;
    stream.set_read_timeout(Some(TIME_TO_GREET)).ok();
    while secure.is_handshaking() {
        if let Err(problem) = secure.complete_io(&mut stream) {
            let inner = problem.get_ref().and_then(|why| why.downcast_ref());
            if let Some(rustls::Error::InvalidCertificate(why)) = inner {
                log::warn!("{host}:{port}: {UNTRUSTED}: {why:?}");
                return Err(UNTRUSTED.into());
            }
            return Err(failed(problem.to_string()));
        }
    }
    stream.set_read_timeout(None).ok();
    Ok((stream, Some(Arc::new(Mutex::new(secure)))))
}

/// Reads until it is over, and returns why.
fn listen(
    mut stream: TcpStream,
    secure: Secure,
    wanted: Receiver<Vec<u8>>,
    waiting: Arc<AtomicUsize>,
    nudge: &Weak<Sender<Vec<u8>>>,
    tell: &impl Fn(Came) -> bool,
) -> String {
    let writes = stream.try_clone().and_then(|stream| {
        let secure = secure.clone();
        std::thread::Builder::new()
            .name("relay out".into())
            .spawn(move || {
                write(&stream, &secure, &wanted, &waiting).ok();
                stream.shutdown(Shutdown::Both).ok();
            })
    });
    if let Err(problem) = writes {
        return problem.to_string();
    }
    let mut bytes = vec![0; READ_AT_ONCE];
    let mut frames = Frames::default();
    loop {
        let read = match stream.read(&mut bytes) {
            Ok(0) => break,
            Ok(read) => &bytes[..read],
            Err(problem) if problem.kind() == ErrorKind::Interrupted => continue,
            Err(_) => break,
        };
        match &secure {
            None => frames.0.extend(read),
            Some(secure) => match open(secure, read, &mut frames.0) {
                Ok(false) => {}
                // Only one thread writes, so that nothing gets out of order.
                Ok(true) => drop(nudge.upgrade().map(|out| out.send(Vec::new()))),
                Err(_) => break,
            },
        }
        loop {
            let is_heard = match frames.next() {
                Ok(Some(packet)) => tell(Came::Packet(packet)),
                Ok(None) => break,
                Err(()) => false,
            };
            if !is_heard {
                stream.shutdown(Shutdown::Both).ok();
                return ENDED.into();
            }
        }
    }
    stream.shutdown(Shutdown::Both).ok();
    ENDED.into()
}

/// Decrypts what came. Returns whether the encryption itself has something to say.
fn open(
    secure: &Mutex<ClientConnection>,
    mut read: &[u8],
    to: &mut Vec<u8>,
) -> Result<bool, String> {
    let mut secure = secure.lock().unwrap_or_else(PoisonError::into_inner);
    while !read.is_empty() {
        let failed = |problem: std::io::Error| problem.to_string();
        if secure.read_tls(&mut read).map_err(failed)? == 0 {
            break;
        }
        let state = secure.process_new_packets();
        let length = state
            .map_err(|problem| problem.to_string())?
            .plaintext_bytes_to_read();
        let start = to.len();
        to.resize(start + length, 0);
        secure
            .reader()
            .read_exact(&mut to[start..])
            .map_err(failed)?;
    }
    Ok(secure.wants_write())
}

fn write(
    mut stream: &TcpStream,
    secure: &Secure,
    wanted: &Receiver<Vec<u8>>,
    waiting: &AtomicUsize,
) -> std::io::Result<()> {
    let seal = |packet: &[u8], is_last: bool| {
        let Some(secure) = secure else {
            return Ok(packet.to_vec());
        };
        let mut secure = secure.lock().unwrap_or_else(PoisonError::into_inner);
        secure.writer().write_all(packet)?;
        if is_last {
            secure.send_close_notify();
        }
        let mut sealed = Vec::with_capacity(packet.len() + 64);
        while secure.wants_write() {
            secure.write_tls(&mut sealed)?;
        }
        std::io::Result::Ok(sealed)
    };
    for packet in wanted {
        stream.write_all(&seal(&packet, false)?)?;
        waiting.fetch_sub(packet.len(), Ordering::Relaxed);
    }
    stream.write_all(&seal(&[], true)?)
}

/// Bytes without borders, out of which packets are taken again.
#[derive(Default)]
struct Frames(Vec<u8>);

impl Frames {
    /// The next whole packet. An error if these are none.
    fn next(&mut self) -> Result<Option<Vec<u8>>, ()> {
        let [first, _, high, low, ..] = self.0[..] else {
            return Ok(None);
        };
        let length = usize::from(u16::from_be_bytes([high, low]));
        let length = match first >> 6 {
            0 => STUN_HEADER + length,
            1 => (CHANNEL_HEADER + length).next_multiple_of(4),
            _ => return Err(()),
        };
        if self.0.len() < length {
            return Ok(None);
        }
        let rest = self.0.split_off(length);
        Ok(Some(std::mem::replace(&mut self.0, rest)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packets_are_found_however_they_arrive() {
        let question = [vec![0, 1, 0, 4], vec![9; 16 + 4]].concat();
        let data = vec![0x40, 0, 0, 5, 1, 2, 3, 4, 5, 0, 0, 0];
        let all = [question.clone(), data.clone(), question.clone()].concat();
        for step in [1, 3, 7, all.len()] {
            let (mut frames, mut found) = (Frames::default(), Vec::new());
            for part in all.chunks(step) {
                frames.0.extend(part);
                while let Some(packet) = frames.next().unwrap() {
                    found.push(packet);
                }
            }
            assert_eq!(found, [&question[..], &data[..], &question[..]]);
        }
        // Such as the page of a hotel that wants a login first.
        assert_eq!(Frames(b"\xFFHTTP".to_vec()).next(), Err(()));
    }
}
