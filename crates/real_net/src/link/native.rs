//! Connections on computers. Each has a thread of its own, so that it goes on
//! while the game loads or draws a slow picture.

use std::collections::{HashMap, VecDeque};
use std::io::ErrorKind;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use str0m::change::{SdpAnswer, SdpOffer, SdpPendingOffer};
use str0m::channel::{ChannelConfig, ChannelId, Reliability};
use str0m::net::{Protocol, Receive};
use str0m::{Candidate, Event, IceConnectionState, Input, Output, Rtc, RtcError};

use super::turn::{Heard, Turn};
use super::{stun, ChannelKind, LinkEvent, Trouble, Ways, LARGEST_SENT, NO_RELAY};

/// The longest sleep of the thread. Whoever wants something wakes it up.
const LONGEST_WAIT: Duration = Duration::from_millis(100);
const LARGEST_PACKET: usize = 2000;
/// How long two players may look for a way to each other.
const TIME_TO_CONNECT: Duration = Duration::from_secs(20);
/// The answer of a server that tells the address outside may get lost.
const ASK_AGAIN: Duration = Duration::from_millis(500);
const MOST_QUESTIONS: u32 = 5;
/// Of servers that tell the address outside, and of relays.
const USUAL_PORT: u16 = 3478;
/// What waits in a sure channel, at most. Beyond it the other side is too slow.
const MOST_WAITING: usize = 16 << 20;
/// What the library holds itself until it arrived. A larger message would never
/// be sent.
const MOST_BUFFERED: usize = 2 * LARGEST_SENT;
const MOST_GOODBYES: u32 = 20;
const TIME_FOR_GOODBYE: Duration = Duration::from_millis(100);

enum Wish {
    Offer(Vec<ChannelKind>),
    Describe {
        is_offer: bool,
        sdp: String,
    },
    Candidate(String),
    Send {
        channel: String,
        is_text: bool,
        data: Vec<u8>,
    },
    Trouble(Trouble),
}

/// Bytes on their way, in all channels.
#[derive(Default)]
struct Load {
    /// Not given to the library yet.
    waiting: AtomicUsize,
    /// Those that it holds, until the other side got them.
    buffered: AtomicUsize,
}

/// A connection to one other player. Letting go of it ends it.
pub struct Link {
    wishes: Option<Sender<Wish>>,
    events: Receiver<LinkEvent>,
    load: Arc<Load>,
    /// Its own address, to wake it up.
    bell: Option<(UdpSocket, SocketAddr)>,
    is_closed: bool,
}

impl Link {
    pub fn new(ways: &Ways) -> Self {
        let (wishes, wished) = channel();
        let (sender, events) = channel();
        let load = Arc::new(Load::default());
        let mut link = Self {
            wishes: Some(wishes),
            events,
            load: load.clone(),
            bell: None,
            is_closed: false,
        };
        let socket = match UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) {
            Ok(socket) => socket,
            Err(problem) => {
                sender.send(LinkEvent::Closed(problem.to_string())).ok();
                return link;
            }
        };
        let port = socket.local_addr().map_or(0, |address| address.port());
        let home = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        link.bell = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))
            .ok()
            .map(|bell| (bell, home));
        let ways = ways.clone();
        std::thread::Builder::new()
            .name("link".into())
            .spawn(move || {
                let mut run = Run::new(socket, port, wished, sender, load);
                let end = run.go(&ways);
                run.leave_relays();
                run.events.send(LinkEvent::Closed(end)).ok();
            })
            .expect("no thread for a connection");
        link
    }

    fn wish(&self, wish: Wish) {
        if let Some(wishes) = &self.wishes {
            wishes.send(wish).ok();
        }
        self.ring();
    }

    fn ring(&self) {
        if let Some((bell, home)) = &self.bell {
            // An empty packet, which nobody else sends.
            bell.send_to(&[], home).ok();
        }
    }

    /// Starts the connection from this side, with these channels.
    pub fn offer(&self, channels: &[ChannelKind]) {
        self.wish(Wish::Offer(channels.to_vec()));
    }

    /// What the other side said in [`LinkEvent::Description`].
    pub fn describe(&self, is_offer: bool, sdp: &str) {
        self.wish(Wish::Describe {
            is_offer,
            sdp: sdp.into(),
        });
    }

    /// An address of the other side.
    pub fn candidate(&self, text: &str) {
        self.wish(Wish::Candidate(text.into()));
    }

    pub fn send(&self, channel: &str, is_text: bool, data: &[u8]) {
        if data.len() > LARGEST_SENT {
            log::error!("a message of {} bytes is too large to be sent", data.len());
            return;
        }
        self.load.waiting.fetch_add(data.len(), Ordering::Relaxed);
        self.wish(Wish::Send {
            channel: channel.into(),
            is_text,
            data: data.to_vec(),
        });
    }

    /// Bytes that were given to [`Link::send`] and have not arrived yet.
    pub fn waiting(&self) -> usize {
        let Load { waiting, buffered } = &*self.load;
        waiting.load(Ordering::Relaxed) + buffered.load(Ordering::Relaxed)
    }

    /// Makes the way to the other side worse, to try a game.
    pub fn trouble(&self, trouble: Trouble) {
        self.wish(Wish::Trouble(trouble));
    }

    /// The next thing that happened.
    pub fn poll(&mut self) -> Option<LinkEvent> {
        if self.is_closed {
            return None;
        }
        let event = match self.events.try_recv() {
            Ok(event) => event,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => LinkEvent::Closed("the connection crashed".into()),
        };
        self.is_closed = matches!(event, LinkEvent::Closed(_));
        Some(event)
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        // Its thread ends when nobody can wish for anything any more.
        self.wishes = None;
        self.ring();
        // The goodbye takes a moment, and a game that ends would cut it off.
        let began = Instant::now();
        while !self.is_closed && began.elapsed() < TIME_FOR_GOODBYE {
            match self.events.recv_timeout(TIME_FOR_GOODBYE) {
                Ok(LinkEvent::Closed(_)) | Err(_) => break,
                Ok(_) => {}
            }
        }
    }
}

struct Channel {
    label: String,
    /// Lost messages are not sent again, so there is no use in keeping them.
    is_quick: bool,
    is_open: bool,
    waiting: VecDeque<(bool, Vec<u8>)>,
}

/// Where a packet goes.
#[derive(Clone, Copy)]
enum Way {
    Direct(SocketAddr),
    /// Over the relay where this side has this place.
    Relay {
        place: SocketAddr,
        to: SocketAddr,
    },
}

/// Packets that a bad network holds up.
#[derive(Default)]
struct Slow {
    trouble: Trouble,
    packets: Vec<(Instant, Way, Vec<u8>)>,
    chance: u32,
}

impl Slow {
    /// From 0 to 1. Good enough to lose packets by.
    fn chance(&mut self) -> f32 {
        self.chance = self
            .chance
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.chance >> 8) as f32 / (1 << 24) as f32
    }
}

struct Question {
    server: SocketAddr,
    ticket: stun::Ticket,
    next: Instant,
    left: u32,
}

/// What the thread has.
struct Run {
    rtc: Rtc,
    socket: UdpSocket,
    /// The addresses of this computer under which the socket was announced.
    homes: Vec<SocketAddr>,
    port: u16,
    wishes: Receiver<Wish>,
    events: Sender<LinkEvent>,
    load: Arc<Load>,
    channels: HashMap<ChannelId, Channel>,
    pending: Option<SdpPendingOffer>,
    questions: Vec<Question>,
    relays: Vec<Turn>,
    relay_only: bool,
    slow: Slow,
    began: Option<Instant>,
}

/// Why a connection ended.
type End = String;

impl Run {
    fn new(
        socket: UdpSocket,
        port: u16,
        wishes: Receiver<Wish>,
        events: Sender<LinkEvent>,
        load: Arc<Load>,
    ) -> Self {
        Self {
            // With SNAP the channels are agreed on within the descriptions. Browsers that
            // do not know it do that later, as ever.
            rtc: Rtc::builder()
                .clear_codecs()
                .set_snap_enabled(true)
                .set_sctp_max_buffered_amount(MOST_BUFFERED)
                .build(Instant::now()),
            socket,
            homes: Vec::new(),
            port,
            wishes,
            events,
            load,
            channels: HashMap::new(),
            pending: None,
            questions: Vec::new(),
            relays: Vec::new(),
            relay_only: false,
            slow: Slow {
                chance: u32::from(port),
                ..Default::default()
            },
            began: None,
        }
    }

    fn go(&mut self, ways: &Ways) -> End {
        self.relay_only = ways.relay_only;
        if !self.relay_only {
            self.look_around(&ways.servers);
        }
        self.ask_relays(ways);
        if self.relay_only && self.relays.is_empty() {
            return NO_RELAY.into();
        }
        self.run()
    }

    /// Finds the addresses under which others reach this side directly.
    fn look_around(&mut self, servers: &[String]) {
        for ip in own_addresses() {
            let home = SocketAddr::from((ip, self.port));
            self.homes.push(home);
            if let Ok(candidate) = Candidate::host(home, "udp") {
                self.found(candidate);
            }
        }
        self.ask(servers);
    }

    fn run(&mut self) -> End {
        let mut packet = vec![0; LARGEST_PACKET];
        loop {
            // Everything that goes into it is followed by all that comes out.
            let next = match self.drain() {
                Ok(next) if self.rtc.is_alive() => next,
                Ok(_) => return "the other player left".into(),
                Err(end) => return end,
            };
            match self.wishes.try_recv() {
                Ok(wish) => {
                    if let Err(problem) = self.fulfil(wish) {
                        return problem;
                    }
                    continue;
                }
                Err(TryRecvError::Disconnected) => {
                    self.say_goodbye().ok();
                    return "closed".into();
                }
                Err(TryRecvError::Empty) => {}
            }
            self.ask_again();
            if let Err(problem) = self.tend_relays() {
                return problem;
            }
            let next = self.send_slow().map_or(next, |slow| next.min(slow));
            if let Some(began) = self.began {
                if !self.rtc.is_connected() && began.elapsed() > TIME_TO_CONNECT {
                    return "no way to the other player was found".into();
                }
            }
            if let Err(problem) = self.listen(&mut packet, next) {
                return problem;
            }
        }
    }

    /// The other side then knows at once, and need not wait for silence.
    fn say_goodbye(&mut self) -> Result<(), End> {
        self.rtc.close().map_err(told)?;
        for _ in 0..MOST_GOODBYES {
            self.drain()?;
            if !self.rtc.is_alive() {
                break;
            }
            self.rtc
                .handle_input(Input::Timeout(Instant::now()))
                .map_err(told)?;
        }
        Ok(())
    }

    /// Waits for a packet until `next`, and hands it over.
    fn listen(&mut self, packet: &mut [u8], next: Instant) -> Result<(), End> {
        let wait = next.saturating_duration_since(Instant::now());
        let wait = wait.clamp(Duration::from_millis(1), LONGEST_WAIT);
        self.socket
            .set_read_timeout(Some(wait))
            .map_err(|problem| problem.to_string())?;
        let input = match self.socket.recv_from(packet) {
            // The bell.
            Ok((0, _)) => return Ok(()),
            Ok((length, source)) => {
                let bytes = &packet[..length];
                let relay = self.relays.iter().position(|relay| relay.server == source);
                let heard = relay.map_or(Heard::Other, |at| {
                    self.relays[at].hear(bytes, Instant::now())
                });
                let (source, destination, bytes) = match (heard, relay) {
                    (Heard::From(from, bytes), Some(at)) => {
                        let Some(place) = self.relays[at].place() else {
                            return Ok(());
                        };
                        (from, place, bytes)
                    }
                    (Heard::Ready(place), _) => {
                        let home = own_addresses()[0];
                        if let Ok(candidate) =
                            Candidate::relayed(place, (home, self.port).into(), "udp")
                        {
                            self.found(candidate);
                        }
                        return Ok(());
                    }
                    (Heard::Failed(why), Some(at)) => return self.lose_relay(at, why),
                    (Heard::Other, _) => {
                        // Nobody but the relay has to know this address.
                        if self.relay_only || self.is_answer(bytes, source) {
                            return Ok(());
                        }
                        (source, self.home_for(source), bytes)
                    }
                    _ => return Ok(()),
                };
                match Receive::new(Protocol::Udp, source, destination, bytes) {
                    Ok(receive) => Input::Receive(Instant::now(), receive),
                    // Anyone can send anything to an open port.
                    Err(_) => return Ok(()),
                }
            }
            Err(problem) => match problem.kind() {
                ErrorKind::WouldBlock | ErrorKind::TimedOut => Input::Timeout(Instant::now()),
                // Windows says so when nobody listened at an address that was tried.
                ErrorKind::ConnectionReset | ErrorKind::Interrupted => return Ok(()),
                _ => return Err(problem.to_string()),
            },
        };
        self.rtc.handle_input(input).map_err(told)
    }

    /// Under which of the own addresses somebody was heard.
    fn home_for(&self, source: SocketAddr) -> SocketAddr {
        let is_near = |home: &&SocketAddr| home.ip().is_loopback() == source.ip().is_loopback();
        let home = self.homes.iter().find(is_near).or(self.homes.first());
        home.copied()
            .unwrap_or_else(|| (Ipv4Addr::LOCALHOST, self.port).into())
    }

    /// Takes everything out. Returns when it wants to be asked again.
    fn drain(&mut self) -> Result<Instant, End> {
        loop {
            match self.rtc.poll_output().map_err(told)? {
                Output::Timeout(next) => {
                    if !self.pour()? {
                        return Ok(next);
                    }
                }
                Output::Transmit(packet) => {
                    let (from, to) = (packet.source, packet.destination);
                    let is_relayed = |relay: &Turn| relay.place() == Some(from);
                    if self.relays.iter().any(is_relayed) {
                        self.transmit(Way::Relay { place: from, to }, &packet.contents);
                    } else if !self.relay_only {
                        self.transmit(Way::Direct(to), &packet.contents);
                    }
                }
                Output::Event(event) => self.happened(event)?,
            }
        }
    }

    fn transmit(&mut self, way: Way, bytes: &[u8]) {
        let Trouble {
            delay,
            jitter,
            loss,
        } = self.slow.trouble;
        if loss > 0.0 && self.slow.chance() < loss {
            return;
        }
        let delay = delay + jitter.mul_f32(self.slow.chance());
        match delay.is_zero() {
            // What does not arrive is sent again where that matters.
            true => self.send_by(way, bytes),
            false => self
                .slow
                .packets
                .push((Instant::now() + delay, way, bytes.to_vec())),
        }
    }

    fn send_by(&mut self, way: Way, bytes: &[u8]) {
        match way {
            Way::Direct(to) => drop(self.socket.send_to(bytes, to)),
            Way::Relay { place, to } => {
                let relays = self.relays.iter_mut();
                for relay in relays.filter(|relay| relay.place() == Some(place)) {
                    relay.send(to, bytes, Instant::now());
                    Self::empty(&self.socket, relay);
                }
            }
        }
    }

    /// Sends what is there for a relay.
    fn empty(socket: &UdpSocket, relay: &mut Turn) {
        while let Some(packet) = relay.next() {
            socket.send_to(&packet, relay.server).ok();
        }
    }

    /// Asks every relay that takes packets like these (UDP) for a place.
    fn ask_relays(&mut self, ways: &Ways) {
        for relay in &ways.relays {
            let place = relay.urls.iter().find_map(|url| {
                let place = url.strip_prefix("turn:")?;
                (!place.contains("transport=tcp")).then_some(place)
            });
            let Some(server) = place.and_then(|place| address_of(place)) else {
                log::warn!("a relay cannot be used here: {:?}", relay.urls);
                continue;
            };
            self.relays.push(Turn::new(server, relay, Instant::now()));
        }
    }

    fn tend_relays(&mut self) -> Result<(), End> {
        let mut at = 0;
        while at < self.relays.len() {
            let relay = &mut self.relays[at];
            let end = relay.go_on(Instant::now());
            Self::empty(&self.socket, relay);
            match end {
                Some(why) => self.lose_relay(at, why)?,
                None => at += 1,
            }
        }
        Ok(())
    }

    /// A direct way may still be there.
    fn lose_relay(&mut self, at: usize, why: String) -> Result<(), End> {
        log::warn!("{why}");
        self.relays.remove(at);
        match self.relay_only && self.relays.is_empty() {
            true => Err(why),
            false => Ok(()),
        }
    }

    fn leave_relays(&mut self) {
        for relay in &mut self.relays {
            relay.close();
            Self::empty(&self.socket, relay);
        }
    }

    /// Sends what was held up long enough. Returns when the next one is due.
    fn send_slow(&mut self) -> Option<Instant> {
        let now = Instant::now();
        let mut packets = std::mem::take(&mut self.slow.packets);
        packets.sort_by_key(|(at, ..)| *at);
        let due = packets.partition_point(|(at, ..)| *at <= now);
        for (_, way, bytes) in packets.drain(..due) {
            self.send_by(way, &bytes);
        }
        self.slow.packets = packets;
        self.slow.packets.first().map(|(at, ..)| *at)
    }

    fn happened(&mut self, event: Event) -> Result<(), End> {
        match event {
            Event::Connected => self.tell(LinkEvent::Connected),
            Event::IceConnectionStateChange(IceConnectionState::Disconnected) => {
                return Err("the connection broke".into());
            }
            Event::ChannelOpen(id, label) => {
                let is_quick = self.is_quick(id);
                let channel = self.channels.entry(id).or_insert_with(|| Channel {
                    label: label.clone(),
                    is_quick,
                    is_open: true,
                    waiting: VecDeque::new(),
                });
                channel.is_open = true;
                self.tell(LinkEvent::Open(label));
            }
            Event::ChannelData(message) => {
                if let Some(channel) = self.channels.get(&message.id) {
                    self.tell(LinkEvent::Message {
                        channel: channel.label.clone(),
                        is_text: !message.binary,
                        data: message.data,
                    });
                }
            }
            Event::ChannelClose(_) | Event::Closed => return Err("the other player left".into()),
            _ => {}
        }
        Ok(())
    }

    fn is_quick(&mut self, id: ChannelId) -> bool {
        let channel = self.rtc.channel(id);
        let reliability = channel.and_then(|channel| Some(channel.config()?.reliability));
        matches!(
            reliability,
            Some(Reliability::MaxRetransmits { retransmits: 0 })
        )
    }

    /// Gives waiting messages to the open channels. Returns whether one went.
    fn pour(&mut self) -> Result<bool, End> {
        let mut total = 0;
        for (id, channel) in &mut self.channels {
            total += channel
                .waiting
                .iter()
                .map(|(_, data)| data.len())
                .sum::<usize>();
            if !channel.is_open || channel.waiting.is_empty() {
                continue;
            }
            let Some(mut open) = self.rtc.channel(*id) else {
                continue;
            };
            let (is_text, data) = &channel.waiting[0];
            let fits = open.write(!is_text, data).map_err(told)?;
            if fits || channel.is_quick {
                let (_, data) = channel.waiting.pop_front().unwrap_or_default();
                self.load.waiting.fetch_sub(data.len(), Ordering::Relaxed);
            }
            if fits {
                return Ok(true);
            }
        }
        let mut buffered = 0;
        for id in self.channels.keys() {
            buffered += self
                .rtc
                .channel(*id)
                .map_or(0, |mut open| open.buffered_amount());
        }
        self.load.buffered.store(buffered, Ordering::Relaxed);
        match total > MOST_WAITING {
            true => Err("the other player's connection is too slow".into()),
            false => Ok(false),
        }
    }

    fn tell(&self, event: LinkEvent) {
        self.events.send(event).ok();
    }

    /// An address of this side.
    fn found(&mut self, candidate: Candidate) {
        if let Some(candidate) = self.rtc.add_local_candidate(candidate) {
            let text = candidate.to_sdp_string();
            self.tell(LinkEvent::Candidate(text));
        }
    }

    fn fulfil(&mut self, wish: Wish) -> Result<(), End> {
        match wish {
            Wish::Offer(kinds) => {
                let mut change = self.rtc.sdp_api();
                for kind in kinds {
                    let reliability = match kind.retries {
                        Some(retransmits) => Reliability::MaxRetransmits { retransmits },
                        None => Reliability::Reliable,
                    };
                    let id = change.add_channel_with_config(ChannelConfig {
                        label: kind.label.clone(),
                        ordered: kind.ordered,
                        reliability,
                        ..Default::default()
                    });
                    let channel = Channel {
                        label: kind.label,
                        is_quick: kind.retries == Some(0),
                        is_open: false,
                        waiting: VecDeque::new(),
                    };
                    self.channels.insert(id, channel);
                }
                let (offer, pending) = change.apply().ok_or("an offer needs a channel")?;
                self.pending = Some(pending);
                self.began = Some(Instant::now());
                let sdp = offer.to_sdp_string();
                self.tell(LinkEvent::Description {
                    is_offer: true,
                    sdp,
                });
            }
            Wish::Describe {
                is_offer: true,
                sdp,
            } => {
                let offer =
                    SdpOffer::from_sdp_string(&sdp).map_err(|problem| problem.to_string())?;
                let answer = self.rtc.sdp_api().accept_offer(offer).map_err(told)?;
                self.began = Some(Instant::now());
                let sdp = answer.to_sdp_string();
                self.tell(LinkEvent::Description {
                    is_offer: false,
                    sdp,
                });
            }
            Wish::Describe {
                is_offer: false,
                sdp,
            } => {
                let answer =
                    SdpAnswer::from_sdp_string(&sdp).map_err(|problem| problem.to_string())?;
                let pending = self.pending.take().ok_or("an answer without an offer")?;
                self.rtc
                    .sdp_api()
                    .accept_answer(pending, answer)
                    .map_err(told)?;
            }
            // Browsers hide addresses at home behind names that only they know.
            // They still reach this side, which then knows theirs.
            Wish::Candidate(text) => match Candidate::from_sdp_string(&text) {
                Ok(candidate) if candidate.addr().is_ipv4() => {
                    self.rtc.add_remote_candidate(candidate);
                }
                _ => log::debug!("an address of the other player is of no use here"),
            },
            Wish::Send {
                channel,
                is_text,
                data,
            } => {
                let length = data.len();
                let found = self.channels.values_mut().find(|one| one.label == channel);
                match found {
                    Some(channel) => channel.waiting.push_back((is_text, data)),
                    None => {
                        self.load.waiting.fetch_sub(length, Ordering::Relaxed);
                        log::warn!("there is no channel named {channel}");
                    }
                }
            }
            Wish::Trouble(trouble) => self.slow.trouble = trouble,
        }
        Ok(())
    }

    /// Asks the servers for the address outside. The answers come like all packets.
    fn ask(&mut self, servers: &[String]) {
        for (index, server) in servers.iter().enumerate() {
            let Some(place) = server.strip_prefix("stun:") else {
                continue;
            };
            let Some(server) = address_of(place) else {
                log::warn!("{server} is not known here");
                continue;
            };
            let mut ticket = stun::Ticket::default();
            let time = std::time::SystemTime::UNIX_EPOCH
                .elapsed()
                .unwrap_or_default();
            ticket[..8].copy_from_slice(&(time.as_nanos() as u64).to_be_bytes());
            ticket[8..10].copy_from_slice(&self.port.to_be_bytes());
            ticket[11] = index as u8;
            self.questions.push(Question {
                server,
                ticket,
                next: Instant::now(),
                left: MOST_QUESTIONS,
            });
        }
        self.ask_again();
    }

    fn ask_again(&mut self) {
        let now = Instant::now();
        for question in &mut self.questions {
            if question.next <= now && question.left > 0 {
                self.socket
                    .send_to(&stun::question(question.ticket), question.server)
                    .ok();
                question.left -= 1;
                question.next = now + ASK_AGAIN;
            }
        }
        self.questions
            .retain(|question| question.left > 0 || question.next > now);
    }

    /// Whether a packet was for `ask` and not from the other player.
    fn is_answer(&mut self, bytes: &[u8], source: SocketAddr) -> bool {
        let Some(at) = self
            .questions
            .iter()
            .position(|question| question.server == source)
        else {
            return false;
        };
        if let Some(outside) = stun::answer(bytes, self.questions[at].ticket) {
            self.questions.remove(at);
            let home = self
                .homes
                .iter()
                .find(|home| !home.ip().is_loopback())
                .copied();
            let home = home.filter(|home| *home != outside);
            let made = home.map(|home| Candidate::server_reflexive(outside, home, "udp"));
            if let Some(Ok(candidate)) = made {
                self.found(candidate);
            }
        }
        true
    }
}

/// Where a server is, such as `turn.example.com:3478?transport=udp`.
fn address_of(place: &str) -> Option<SocketAddr> {
    let place = place.split('?').next().unwrap_or(place);
    let known = match place.contains(':') {
        true => place.to_socket_addrs(),
        false => (place, USUAL_PORT).to_socket_addrs(),
    };
    known.ok()?.find(SocketAddr::is_ipv4)
}

fn told(problem: RtcError) -> End {
    problem.to_string()
}

/// The addresses of this computer that others may reach: the one it uses to go
/// out, and the one for programs on the same computer.
pub fn own_addresses() -> Vec<Ipv4Addr> {
    // Choosing a way sends nothing. This address belongs to nobody.
    let nobody = SocketAddrV4::new(Ipv4Addr::new(192, 0, 2, 1), 9);
    let out = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .and_then(|socket| socket.connect(nobody).and_then(|()| socket.local_addr()));
    let mut all = Vec::new();
    if let Ok(SocketAddr::V4(address)) = out {
        if !address.ip().is_unspecified() && !address.ip().is_loopback() {
            all.push(*address.ip());
        }
    }
    all.push(Ipv4Addr::LOCALHOST);
    all
}
