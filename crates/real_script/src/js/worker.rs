//! Workers of pages on computers: a script on a thread of its own, with its
//! own JavaScript. Browsers have workers themselves. The part of the page is in
//! `three/workers.js`, and what a worker finds in `three/worker.js`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

use super::host::Host;
use super::{introduction, wires, PRELUDE};
use crate::data::Data;

/// Room for functions that call each other, as much as pages get.
const STACK: usize = 6 << 20;

/// A message with the bytes of all lists in it.
pub(super) type Packet = (String, Vec<u8>);

/// What a worker tells its page.
pub(super) enum News {
    Message(Packet),
    /// A mistake that nobody caught.
    Failed(String),
    Closed,
}

/// The way of a worker back to its page.
pub(super) struct Outbox {
    page: Sender<News>,
    stop: Arc<AtomicBool>,
}

impl Outbox {
    pub fn post(&self, packet: Packet) {
        self.tell(News::Message(packet));
    }

    pub fn fail(&self, why: &str) {
        self.tell(News::Failed(why.into()));
    }

    /// The worker goes on until the end of what it does right now.
    pub fn close(&self) {
        self.tell(News::Closed);
    }

    fn tell(&self, news: News) {
        // Without a page there is nobody left to hear it.
        if !self.stop.load(Ordering::Relaxed) {
            let _ = self.page.send(news);
        }
    }
}

/// A worker as its page has it. It ends when this goes.
pub(super) struct Worker {
    inbox: Sender<Packet>,
    news: Receiver<News>,
    stop: Arc<AtomicBool>,
    is_closed: bool,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Worker {
    /// `about` is what `begin` in `three/worker.js` takes.
    pub fn new(about: Vec<Data>) -> Result<Self, String> {
        let (inbox, messages) = channel();
        let (page, news) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let outbox = Outbox {
            page,
            stop: stop.clone(),
        };
        let thread = std::thread::Builder::new().name("worker of a page".into());
        let ends = stop.clone();
        thread
            .stack_size(STACK)
            .spawn(move || work(about, outbox, &messages, &ends))
            .map_err(|problem| format!("a worker could not begin: {problem}"))?;
        Ok(Self {
            inbox,
            news,
            stop,
            is_closed: false,
        })
    }

    pub fn send(&self, packet: Packet) {
        // One that ended does not hear it, as in browsers.
        let _ = self.inbox.send(packet);
    }

    pub fn poll(&mut self) -> Option<News> {
        if self.is_closed {
            return None;
        }
        let news = match self.news.try_recv() {
            Ok(news) => news,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => News::Closed,
        };
        self.is_closed = matches!(news, News::Closed);
        Some(news)
    }
}

/// The whole life of a worker, on its thread.
fn work(about: Vec<Data>, outbox: Outbox, messages: &Receiver<Packet>, stop: &Arc<AtomicBool>) {
    let own = wires::Own::of_worker(outbox);
    wires::enter(&own);
    let mut host = match Host::new(PRELUDE, &introduction(&[])) {
        Ok(host) => host,
        Err(problem) => return wires::fail(&problem),
    };
    // It may work as long as it wants: nobody waits for it.
    host.wait_for(Duration::MAX);
    host.ends_with(stop.clone());
    let mut step = |name: &str, more: Vec<Data>| {
        let mut data = vec![Data::from(name)];
        data.extend(more);
        let answer = host.call("worker", &data);
        if let Err(problem) = &answer {
            wires::fail(problem);
        }
        answer
    };
    let _ = step("begin", about);
    while !stop.load(Ordering::Relaxed) && !wires::is_closed() {
        // Asked for on its own, as promises go on after each step.
        let message = match step("next", Vec::new()) {
            Ok(Data::Number(wait)) => {
                messages.recv_timeout(Duration::from_secs_f64(wait.max(0.0) / 1000.0))
            }
            _ => messages.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let _ = match message {
            Ok((text, bytes)) => {
                wires::arrived(bytes);
                step("hear", vec![text.into()])
            }
            Err(RecvTimeoutError::Timeout) => step("turn", Vec::new()),
            Err(RecvTimeoutError::Disconnected) => break,
        };
    }
}
