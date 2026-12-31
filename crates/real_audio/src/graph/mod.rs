//! Sound that is calculated while it plays, as pages know it from browsers
//! ("Web Audio"): oscillators, recorded sound, filters, echoes and more, which
//! are connected with each other. The audio thread calculates it in small
//! blocks, so a slow frame of the game does not disturb it.
//!
//! In browsers, pages use what the browser has.

mod compressor;
mod echo;
mod fft;
mod filter;
mod node;
mod param;
mod shaper;
mod source;
mod space;
#[cfg(test)]
mod tests;
mod wave;
mod wires;

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use kira::info::Info;
use kira::sound::static_sound::StaticSoundData;
use kira::sound::{Sound, SoundData};
use kira::{interpolate_frame, Frame};

use fft::Fft;
use node::{Edge, Heard, Node};
use param::Change;

/// Samples that are calculated at once.
const BLOCK: usize = 128;
/// Samples per second, if the page does not ask for another number.
pub const USUAL_RATE: f64 = 48000.0;
/// It gets silent within this many samples when the page closes it.
const FADE: f32 = 480.0;
/// Numbers per command, see [`Context::run`].
pub const COMMAND: usize = 7;

/// Recorded sound, one list per channel.
pub struct Samples {
    pub rate: f64,
    pub channels: Vec<Vec<f32>>,
}

impl Samples {
    /// `None` if there is nothing in it.
    pub fn new(rate: f64, channels: Vec<Vec<f32>>) -> Option<Self> {
        let length = channels.first()?.len();
        let fits = channels.iter().all(|channel| channel.len() == length);
        (length > 0 && fits && rate > 0.0).then_some(Self { rate, channels })
    }

    /// Reads wav, ogg, mp3 and flac.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, String> {
        let data = StaticSoundData::from_cursor(Cursor::new(bytes));
        let data = data.map_err(|error| error.to_string())?;
        let left = data.frames.iter().map(|frame| frame.left).collect();
        let right = data.frames.iter().map(|frame| frame.right).collect();
        let channels = match data.frames.iter().all(|frame| frame.left == frame.right) {
            true => vec![left],
            false => vec![left, right],
        };
        Self::new(data.sample_rate.into(), channels).ok_or("it contains no sound".into())
    }
}

/// A piece of sound between two nodes.
#[derive(Clone)]
struct Block {
    /// 0 is silence, 1 is the same on both sides, and 2 is stereo.
    channels: usize,
    sides: [[f32; BLOCK]; 2],
}

static SILENCE: [f32; BLOCK] = [0.0; BLOCK];

impl Block {
    const SILENT: Self = Self {
        channels: 0,
        sides: [[0.0; BLOCK]; 2],
    };

    fn side(&self, side: usize) -> &[f32; BLOCK] {
        match self.channels {
            0 => &SILENCE,
            1 => &self.sides[0],
            _ => &self.sides[side],
        }
    }

    /// Makes room for new sound, which is silent at first.
    fn start(&mut self, channels: usize) -> &mut [[f32; BLOCK]] {
        self.channels = channels;
        let sides = &mut self.sides[..channels];
        sides.iter_mut().for_each(|side| side.fill(0.0));
        sides
    }

    fn add(&mut self, other: &Self) {
        if other.channels == 0 {
            return;
        }
        if self.channels == 0 {
            self.start(other.channels);
        } else if self.channels < other.channels {
            self.sides[1] = self.sides[0];
            self.channels = 2;
        }
        for (index, side) in self.sides[..self.channels].iter_mut().enumerate() {
            let more = other.side(index);
            side.iter_mut()
                .zip(more)
                .for_each(|(value, more)| *value += more);
        }
    }

    fn mono(&self, k: usize) -> f32 {
        (self.side(0)[k] + self.side(1)[k]) / 2.0
    }
}

/// The time of the block that is calculated.
struct Moment {
    /// In seconds.
    time: f64,
    /// Samples per second.
    rate: f64,
}

enum Command {
    Add(u32, Box<Node>),
    Connect {
        from: u32,
        to: u32,
        edge: Edge,
    },
    Disconnect {
        from: u32,
        to: Option<u32>,
        param: Option<usize>,
    },
    Change {
        id: u32,
        param: usize,
        time: f64,
        change: Change,
    },
    SetParam {
        id: u32,
        param: usize,
        value: f32,
    },
    Cancel {
        id: u32,
        param: usize,
        time: f64,
        holds: bool,
    },
    Set {
        id: u32,
        name: u32,
        value: f64,
    },
    Give {
        id: u32,
        samples: Option<Arc<Samples>>,
    },
    Shape {
        id: u32,
        shape: wave::Shape,
    },
    Room {
        id: u32,
        echo: Option<Box<echo::Echo>>,
    },
    Start {
        id: u32,
        when: f64,
        offset: f64,
        duration: Option<f64>,
    },
    Stop {
        id: u32,
        when: f64,
    },
    /// The page cannot reach it any more.
    Forget(u32),
}

/// Calculates the sound.
struct Renderer {
    rate: f64,
    /// Samples since the start.
    done: u64,
    nodes: Vec<Option<Box<Node>>>,
    free: Vec<usize>,
    places: HashMap<u32, usize>,
    /// Those that are awake, each after those it hears.
    order: Vec<usize>,
    /// Will be thrown away.
    gone: Vec<usize>,
    is_changed: bool,
    commands: Vec<Command>,
    fade: f32,
}

/// The number of the node that is heard, and the one of the listener.
pub const DESTINATION: u32 = 0;
pub const LISTENER: u32 = 1;

impl Renderer {
    fn new(rate: f64) -> Self {
        let mut renderer = Self {
            rate,
            done: 0,
            nodes: Vec::new(),
            free: Vec::new(),
            places: HashMap::new(),
            order: Vec::new(),
            gone: Vec::new(),
            is_changed: true,
            commands: Vec::new(),
            fade: 1.0,
        };
        for id in [DESTINATION, LISTENER] {
            let node = Node::new(id, node::GAIN + id, 0.0, None, rate, None);
            renderer.apply(Command::Add(id, Box::new(node)));
        }
        renderer
    }

    fn node(&mut self, id: u32) -> Option<&mut Node> {
        let place = *self.places.get(&id)?;
        self.nodes[place].as_deref_mut()
    }

    fn apply(&mut self, command: Command) {
        let now = self.done as f64 / self.rate;
        match command {
            Command::Add(id, node) => {
                let place = self.free.pop().unwrap_or_else(|| {
                    self.nodes.push(None);
                    self.nodes.len() - 1
                });
                let begins_awake = !node.can_sleep();
                self.nodes[place] = Some(node);
                self.places.insert(id, place);
                if begins_awake {
                    self.wake(place);
                }
            }
            Command::Connect { from, to, mut edge } => {
                let places = (self.places.get(&from), self.places.get(&to));
                if let (Some(&from), Some(&to)) = places {
                    edge.from = from;
                    self.connect(from, to, edge);
                }
            }
            Command::Disconnect { from, to, param } => {
                let Some(&from) = self.places.get(&from) else {
                    return;
                };
                let place = to.and_then(|to| self.places.get(&to).copied());
                if to.is_none() || place.is_some() {
                    self.disconnect(from, place, param);
                }
            }
            Command::Forget(id) => {
                if let Some(&place) = self.places.get(&id) {
                    self.forget(place);
                }
            }
            Command::SetParam { id, param, value } => {
                let param = self.node(id).and_then(|node| node.params.get_mut(param));
                param.into_iter().for_each(|param| param.set(now, value));
            }
            Command::Change {
                id,
                param,
                time,
                change,
            } => {
                let param = self.node(id).and_then(|node| node.params.get_mut(param));
                if let Some(param) = param {
                    param.change(time.max(now), change);
                }
            }
            Command::Cancel {
                id,
                param,
                time,
                holds,
            } => {
                let param = self.node(id).and_then(|node| node.params.get_mut(param));
                match (param, holds) {
                    (Some(param), true) => param.cancel_and_hold(now, time.max(now)),
                    (Some(param), false) => param.cancel(time),
                    _ => {}
                }
            }
            Command::Set { id, name, value } => {
                let node = self.node(id);
                node.into_iter().for_each(|node| node.set(name, value));
            }
            Command::Give { id, samples } => {
                let node = self.node(id);
                node.into_iter().for_each(|node| node.give(samples.clone()));
            }
            Command::Shape { id, shape } => {
                let node = self.node(id);
                node.into_iter().for_each(|node| node.shape(shape.clone()));
            }
            Command::Room { id, echo } => {
                if let Some(node) = self.node(id) {
                    node.room(echo);
                }
            }
            Command::Start {
                id,
                when,
                offset,
                duration,
            } => {
                let node = self.node(id);
                node.into_iter()
                    .for_each(|node| node.start(when.max(now), offset, duration));
                if let Some(&place) = self.places.get(&id) {
                    self.wake(place);
                }
            }
            Command::Stop { id, when } => {
                let node = self.node(id);
                node.into_iter().for_each(|node| node.stop(when.max(now)));
            }
        }
    }

    /// Puts each node that is awake after those it hears. Where they go in circles, one
    /// hears the block before.
    fn sort(&mut self) {
        #[derive(Clone, Copy, PartialEq)]
        enum Seen {
            Not,
            Waits,
            Done,
        }
        let mut seen = vec![Seen::Not; self.nodes.len()];
        let mut awake = std::mem::take(&mut self.order);
        awake.sort_unstable();
        let mut stack = Vec::new();
        for first in awake {
            stack.push(first);
            while let Some(&place) = stack.last() {
                let Some(node) = self.nodes[place].as_ref() else {
                    stack.pop();
                    continue;
                };
                match seen[place] {
                    Seen::Not => {
                        seen[place] = Seen::Waits;
                        let from = node.hears.iter().map(|edge| edge.from);
                        stack.extend(from.filter(|&from| seen[from] == Seen::Not));
                    }
                    Seen::Waits => {
                        seen[place] = Seen::Done;
                        self.order.push(place);
                        stack.pop();
                    }
                    Seen::Done => {
                        stack.pop();
                    }
                }
            }
        }
        self.is_changed = false;
    }

    fn block(&mut self, shared: &Shared) -> Block {
        std::mem::swap(&mut *lock(&shared.commands), &mut self.commands);
        let mut commands = std::mem::take(&mut self.commands);
        commands.drain(..).for_each(|command| self.apply(command));
        self.commands = commands;
        if self.is_changed {
            self.sort();
        }

        let moment = Moment {
            time: self.done as f64 / self.rate,
            rate: self.rate,
        };
        let listener = self.places[&LISTENER];
        let listener = self.nodes[listener]
            .as_mut()
            .map(|node| space::listener(&mut node.params, moment.time))
            .unwrap_or_default();
        let mut any_sleeps = false;
        for index in 0..self.order.len() {
            let place = self.order[index];
            // Out of the list for a moment, as it looks at the others there.
            let Some(mut node) = self.nodes[place].take() else {
                continue;
            };
            let heard = Heard::new(&mut node, &self.nodes);
            node.process(&moment, listener, &heard);
            if node.take_end() {
                lock(&shared.ended).push(node.id);
            }
            let sleeps = node.can_sleep();
            self.nodes[place] = Some(node);
            if sleeps {
                self.sleep(place);
                any_sleeps = true;
            }
        }
        if any_sleeps {
            let nodes = &self.nodes;
            let is_awake = |place: &usize| nodes[*place].as_ref().is_some_and(|node| node.is_awake);
            self.order.retain(is_awake);
        }
        self.throw_away();
        self.done += BLOCK as u64;
        shared.done.store(self.done, Ordering::Release);
        let heard = self.nodes[self.places[&DESTINATION]].as_ref();
        heard.map_or(Block::SILENT, |node| node.out.clone())
    }
}

struct Shared {
    rate: f64,
    commands: Mutex<Vec<Command>>,
    /// Samples that were calculated.
    done: AtomicU64,
    /// Sources that ended, and the page does not know yet.
    ended: Mutex<Vec<u32>>,
    is_paused: AtomicBool,
    is_closed: AtomicBool,
    /// Only the audio thread uses it, or the game if there is no device.
    renderer: Mutex<Renderer>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The latest sound that went through a node, for those who look at it.
struct Listening {
    samples: Vec<f32>,
    at: usize,
}

/// The most that can be looked at.
const MOST_LISTENED: usize = 32768;

type Ear = Arc<Mutex<Listening>>;

/// Everything of one page that makes sound. Copies are the same one.
#[derive(Clone)]
pub struct Context {
    shared: Arc<Shared>,
    samples: Arc<Mutex<HashMap<u32, Arc<Samples>>>>,
    ears: Arc<Mutex<HashMap<u32, Ear>>>,
    /// By the number of the compressor, how much quieter it makes the sound.
    reductions: Arc<Mutex<HashMap<u32, Arc<Mutex<f32>>>>>,
}

impl Context {
    pub fn new(rate: f64) -> Self {
        let rate = if rate.is_finite() { rate } else { USUAL_RATE };
        let rate = rate.clamp(8000.0, 96000.0);
        Self {
            shared: Arc::new(Shared {
                rate,
                commands: Mutex::default(),
                done: AtomicU64::new(0),
                ended: Mutex::default(),
                is_paused: AtomicBool::new(false),
                is_closed: AtomicBool::new(false),
                renderer: Mutex::new(Renderer::new(rate)),
            }),
            samples: Arc::default(),
            ears: Arc::default(),
            reductions: Arc::default(),
        }
    }

    pub fn rate(&self) -> f64 {
        self.shared.rate
    }

    /// In seconds. What is asked for now starts at this time.
    pub fn time(&self) -> f64 {
        self.shared.done.load(Ordering::Acquire) as f64 / self.shared.rate
    }

    pub fn set_paused(&self, paused: bool) {
        self.shared.is_paused.store(paused, Ordering::Relaxed);
    }

    /// Ends all sound for good.
    pub fn close(&self) {
        self.shared.is_closed.store(true, Ordering::Relaxed);
    }

    pub fn is_closed(&self) -> bool {
        self.shared.is_closed.load(Ordering::Relaxed)
    }

    /// Keeps recorded sound, or other lists of numbers, under a number for the
    /// commands. `None` forgets them.
    pub fn keep(&self, id: u32, samples: Option<Samples>) {
        let mut all = lock(&self.samples);
        match samples {
            Some(samples) => all.insert(id, Arc::new(samples)),
            None => all.remove(&id),
        };
    }

    /// Which sources have ended since the last time.
    pub fn take_ended(&self) -> Vec<u32> {
        std::mem::take(&mut lock(&self.shared.ended))
    }

    /// How much quieter a compressor makes the sound now, in decibels.
    pub fn reduction(&self, id: u32) -> f32 {
        let all = lock(&self.reductions);
        all.get(&id).map_or(0.0, |reduction| *lock(reduction))
    }

    /// The latest samples that went through a node that listens.
    pub fn heard(&self, id: u32, count: usize) -> Vec<f32> {
        let count = count.min(MOST_LISTENED);
        let ears = lock(&self.ears);
        let Some(ear) = ears.get(&id) else {
            return vec![0.0; count];
        };
        let ear = lock(ear);
        let first = ear.at + MOST_LISTENED - count;
        (first..first + count)
            .map(|at| ear.samples[at % MOST_LISTENED])
            .collect()
    }

    /// How loud each tone is in them, from 0 to 1.
    pub fn tones(&self, id: u32, count: usize) -> Vec<f32> {
        let count = count.clamp(32, MOST_LISTENED).next_power_of_two();
        let mut re = self.heard(id, count);
        let mut im = vec![0.0; count];
        for (k, value) in re.iter_mut().enumerate() {
            let turn = std::f32::consts::TAU * k as f32 / count as f32;
            *value *= 0.42 - 0.5 * turn.cos() + 0.08 * (2.0 * turn).cos();
        }
        Fft::new(count).run(&mut re, &mut im);
        let tones = re.iter().zip(&im).take(count / 2);
        tones.map(|(re, im)| re.hypot(*im) / count as f32).collect()
    }

    /// Does what a page wants: rows of [`COMMAND`] numbers. The first says what
    /// to do and the second is the number of a node. `three/sounds.js` writes
    /// them.
    pub fn run(&self, rows: &[f64]) {
        let samples = lock(&self.samples);
        let find = |id: f64| samples.get(&(id as u32)).cloned();
        let rate = self.shared.rate;
        let commands = rows.chunks_exact(COMMAND).filter_map(|row| {
            let &[what, id, a, b, c, d, e] = row else {
                return None;
            };
            let id = id as u32;
            let known = |value: f64| (value >= 0.0).then_some(value);
            Some(match what as u32 {
                1 => {
                    let kind = a as u32;
                    let ear = (kind == node::ANALYSER).then(|| {
                        let ear = Ear::new(Mutex::new(Listening {
                            samples: vec![0.0; MOST_LISTENED],
                            at: 0,
                        }));
                        lock(&self.ears).insert(id, ear.clone());
                        ear
                    });
                    let mut node = Node::new(id, kind, b, find(c), rate, ear);
                    if kind == node::COMPRESSOR {
                        let reduction = Arc::new(Mutex::new(0.0));
                        lock(&self.reductions).insert(id, reduction.clone());
                        node.reduction = Some(reduction);
                    }
                    Command::Add(id, Box::new(node))
                }
                2 => Command::Connect {
                    from: id,
                    to: a as u32,
                    edge: Edge {
                        from: 0,
                        output: b as usize,
                        input: c as usize,
                        param: known(d).map(|param| param as usize),
                    },
                },
                3 => Command::Disconnect {
                    from: id,
                    to: known(a).map(|to| to as u32),
                    param: known(b).map(|param| param as usize),
                },
                4 => Command::SetParam {
                    id,
                    param: a as usize,
                    value: b as f32,
                },
                5 => Command::Change {
                    id,
                    param: a as usize,
                    time: d,
                    change: match b as u32 {
                        0 => Change::Set(c as f32),
                        1 => Change::Linear(c as f32),
                        2 => Change::Exponential(c as f32),
                        3 => Change::Target {
                            goal: c as f32,
                            seconds: e,
                        },
                        _ => Change::Curve {
                            values: find(c)?,
                            seconds: e,
                        },
                    },
                },
                6 => Command::Cancel {
                    id,
                    param: a as usize,
                    time: b,
                    holds: c != 0.0,
                },
                7 => Command::Set {
                    id,
                    name: a as u32,
                    value: b,
                },
                8 => Command::Give {
                    id,
                    samples: find(a),
                },
                9 => Command::Shape {
                    id,
                    shape: match known(b).and_then(find) {
                        Some(tones) => wave::Shape::Table(Arc::new(wave::Wave::new(
                            &tones.channels[0],
                            &tones.channels[1],
                            c != 0.0,
                        ))),
                        None => wave::Shape::of(a as u32),
                    },
                },
                10 => Command::Room {
                    id,
                    echo: find(a).map(|answer| Box::new(echo::Echo::new(&answer, b != 0.0, rate))),
                },
                11 => Command::Start {
                    id,
                    when: a,
                    offset: b,
                    duration: known(c),
                },
                12 => Command::Stop { id, when: a },
                13 => {
                    lock(&self.ears).remove(&id);
                    lock(&self.reductions).remove(&id);
                    Command::Forget(id)
                }
                _ => return None,
            })
        });
        let commands: Vec<Command> = commands.collect();
        drop(samples);
        lock(&self.shared.commands).extend(commands);
    }

    /// Lets time pass without a device, so that pages go on in the same way.
    pub(crate) fn pass(&self, seconds: f32) {
        /// More is not caught up with after the game stood still.
        const MOST: f32 = 0.25;
        if self.shared.is_paused.load(Ordering::Relaxed) {
            return;
        }
        let blocks = seconds.clamp(0.0, MOST) as f64 * self.shared.rate / BLOCK as f64;
        let mut renderer = lock(&self.shared.renderer);
        for _ in 0..blocks.round() as usize {
            renderer.block(&self.shared);
        }
    }

    /// Calculates all of it at once, as fast as it goes.
    pub fn render(&self, channels: usize, frames: usize) -> Vec<Vec<f32>> {
        let mut sides = vec![Vec::with_capacity(frames + BLOCK); channels.clamp(1, 2)];
        let mut renderer = lock(&self.shared.renderer);
        while sides[0].len() < frames {
            let block = renderer.block(&self.shared);
            match &mut sides[..] {
                [one] => one.extend((0..BLOCK).map(|k| block.mono(k))),
                both => {
                    for (index, side) in both.iter_mut().enumerate() {
                        side.extend(block.side(index));
                    }
                }
            }
        }
        sides.iter_mut().for_each(|side| side.truncate(frames));
        sides
    }
}

/// Hands the sound of a context to the device.
struct Playing {
    shared: Arc<Shared>,
    block: Block,
    at: usize,
    /// The samples around the place that is heard, which is after the second.
    near: [Frame; 4],
    between: f64,
}

impl Playing {
    fn next(&mut self) -> Frame {
        if self.at >= BLOCK {
            self.block = lock(&self.shared.renderer).block(&self.shared);
            self.at = 0;
        }
        let at = self.at;
        self.at += 1;
        Frame {
            left: self.block.side(0)[at],
            right: self.block.side(1)[at],
        }
    }
}

impl Sound for Playing {
    fn process(&mut self, out: &mut [Frame], dt: f64, _: &Info) {
        out.fill(Frame::ZERO);
        if self.shared.is_paused.load(Ordering::Relaxed) || self.finished() {
            return;
        }
        let step = self.shared.rate * dt;
        let is_same = (step - 1.0).abs() < 1e-6;
        let is_closed = self.shared.is_closed.load(Ordering::Relaxed);
        for out in out {
            *out = if is_same {
                self.next()
            } else {
                self.between += step;
                while self.between >= 1.0 {
                    self.between -= 1.0;
                    self.near.rotate_left(1);
                    self.near[3] = self.next();
                }
                let [a, b, c, d] = self.near;
                interpolate_frame(a, b, c, d, self.between as f32)
            };
            if is_closed {
                let mut renderer = lock(&self.shared.renderer);
                renderer.fade = (renderer.fade - 1.0 / FADE).max(0.0);
                *out *= renderer.fade;
            }
        }
    }

    fn finished(&self) -> bool {
        let is_closed = self.shared.is_closed.load(Ordering::Relaxed);
        is_closed && lock(&self.shared.renderer).fade <= 0.0
    }
}

impl SoundData for Context {
    type Error = String;
    type Handle = ();

    fn into_sound(self) -> Result<(Box<dyn Sound>, ()), String> {
        let playing = Playing {
            shared: self.shared,
            block: Block::SILENT,
            at: BLOCK,
            near: [Frame::ZERO; 4],
            between: 0.0,
        };
        Ok((Box::new(playing), ()))
    }
}
