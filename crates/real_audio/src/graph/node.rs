//! The parts that a page puts together, and how they are connected.

use std::sync::{Arc, Mutex};

use real_engine::prelude::Vec3;

use super::compressor::Compressor;
use super::echo::Echo;
use super::filter::{Filter, Shared};
use super::param::Param;
use super::shaper::Shaper;
use super::source::{Player, Span};
use super::space::{self, Place};
use super::wave::{Oscillator, Shape};
use super::wires::Send;
use super::{lock, Block, Ear, Moment, Samples, BLOCK, MOST_LISTENED};

// The numbers in `three/sounds.js`.
pub(super) const GAIN: u32 = 0;
const LISTENER: u32 = 1;
const OSCILLATOR: u32 = 2;
const PLAYER: u32 = 3;
const CONSTANT: u32 = 4;
const FILTER: u32 = 5;
const PAN: u32 = 6;
const PLACE: u32 = 7;
const SHAPER: u32 = 8;
const ECHO: u32 = 9;
pub(super) const COMPRESSOR: u32 = 10;
const DELAY: u32 = 11;
pub(super) const ANALYSER: u32 = 12;
const SPLITTER: u32 = 13;
const MERGER: u32 = 14;
const SHARED: u32 = 15;

/// Where a node, or one of its values, gets sound from.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Edge {
    /// Its place in the list.
    pub from: usize,
    pub output: usize,
    pub input: usize,
    pub param: Option<usize>,
}

enum Kind {
    Gain,
    Listener,
    Oscillator(Oscillator),
    Player(Player),
    Constant(Span),
    Filter(Filter),
    Pan,
    Place(Place),
    Shaper(Shaper),
    Echo(Option<Box<Echo>>),
    Compressor(Box<Compressor>),
    Delay(Delay),
    Analyser(Ear),
    Splitter,
    Merger,
    Shared(Shared),
}

struct Delay {
    sides: [Vec<f32>; 2],
    at: usize,
    /// Samples since something came in.
    silent: usize,
}

impl Delay {
    fn new(seconds: f64, rate: f64) -> Self {
        let length = (seconds.clamp(0.0, 180.0) * rate) as usize + BLOCK + 2;
        Self {
            sides: [vec![0.0; length], vec![0.0; length]],
            at: 0,
            silent: usize::MAX,
        }
    }

    fn process(&mut self, moment: &Moment, params: &mut [Param], input: &Block, out: &mut Block) {
        let length = self.sides[0].len();
        self.silent = match input.channels {
            0 => self.silent.saturating_add(BLOCK),
            _ => 0,
        };
        if self.silent > length + BLOCK {
            return;
        }
        let mut seconds = [0.0; BLOCK];
        if let Some(steady) = params[0].fill(moment.time, moment.rate, &mut seconds) {
            seconds.fill(steady);
        }
        let samples = out.start(2);
        for k in 0..BLOCK {
            let back = (seconds[k] as f64 * moment.rate).clamp(0.0, (length - 2) as f64);
            let whole = back as usize;
            let share = (back - whole as f64) as f32;
            for (channel, side) in self.sides.iter_mut().enumerate() {
                side[self.at] = input.side(channel)[k];
                let near = side[(self.at + length - whole) % length];
                let far = side[(self.at + length - whole - 1) % length];
                samples[channel][k] = near + (far - near) * share;
            }
            self.at = (self.at + 1) % length;
        }
    }
}

/// What comes into a node in this block.
pub(super) struct Heard(Block);

impl Heard {
    pub fn new(node: &mut Node, all: &[Option<Box<Node>>]) -> Self {
        let mut block = Block::SILENT;
        let is_merger = matches!(node.kind, Kind::Merger);
        for param in &mut node.params {
            param.added = None;
        }
        for edge in &node.hears {
            // One that hears itself gets what it made last time.
            let from = all[edge.from].as_deref();
            let (out, is_splitter) = match from {
                Some(from) => (&from.out, matches!(from.kind, Kind::Splitter)),
                None => (&node.out, false),
            };
            if let Some(param) = edge.param {
                if let (Some(param), true) = (node.params.get_mut(param), out.channels > 0) {
                    let added = param.added.get_or_insert_with(|| Box::new([0.0; BLOCK]));
                    for (k, added) in added.iter_mut().enumerate() {
                        *added += out.mono(k);
                    }
                }
                continue;
            }
            if out.channels == 0 {
                continue;
            }
            if !is_splitter && !is_merger {
                block.add(out);
                continue;
            }
            // One side only.
            let is_missing = edge.output > 1 || (edge.output == 1 && out.channels < 2);
            if (is_splitter && is_missing) || edge.input > 1 {
                continue;
            }
            let mut one = Block::SILENT;
            let side = if is_splitter { edge.output } else { 0 };
            let to = if is_merger { edge.input } else { 0 };
            let channels = if is_merger { 2 } else { 1 };
            one.start(channels)[to] = match is_splitter {
                true => *out.side(side),
                false => std::array::from_fn(|k| out.mono(k)),
            };
            block.add(&one);
        }
        Self(block)
    }
}

pub(super) struct Node {
    pub id: u32,
    kind: Kind,
    pub params: Vec<Param>,
    /// Only from those that are awake, see `wires.rs`.
    pub hears: Vec<Edge>,
    /// How many connections come from those that sleep.
    pub sleeping: usize,
    pub sends: Vec<Send>,
    pub out: Block,
    /// The page cannot reach it any more. It goes when nothing is heard of it.
    pub is_forgotten: bool,
    pub is_awake: bool,
    told_end: bool,
    /// Where a compressor tells what it does.
    pub reduction: Option<Arc<Mutex<f32>>>,
}

impl Node {
    /// `seconds` is how long a delay can be, and `samples` are the shares of a
    /// filter.
    pub fn new(
        id: u32,
        kind: u32,
        seconds: f64,
        samples: Option<Arc<Samples>>,
        rate: f64,
        ear: Option<Ear>,
    ) -> Self {
        let any = |value| Param::new(value, f32::MIN, f32::MAX);
        let highest = rate as f32 / 2.0;
        let (kind, params) = match (kind, samples, ear) {
            (LISTENER, ..) => {
                let values = [0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0];
                (Kind::Listener, values.map(any).into())
            }
            (OSCILLATOR, ..) => {
                let frequency = Param::new(440.0, -highest, highest);
                (
                    Kind::Oscillator(Oscillator::new()),
                    vec![frequency, any(0.0)],
                )
            }
            (PLAYER, ..) => (Kind::Player(Player::default()), vec![any(1.0), any(0.0)]),
            (CONSTANT, ..) => (Kind::Constant(Span::default()), vec![any(1.0)]),
            (FILTER, ..) => {
                let params = vec![
                    Param::new(350.0, 0.0, highest),
                    any(0.0),
                    any(1.0),
                    Param::new(0.0, f32::MIN, 1541.0),
                ];
                (Kind::Filter(Filter::new()), params)
            }
            (PAN, ..) => (Kind::Pan, vec![Param::new(0.0, -1.0, 1.0)]),
            (PLACE, ..) => {
                let values = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0];
                (Kind::Place(Place::new()), values.map(any).into())
            }
            (SHAPER, ..) => (Kind::Shaper(Shaper::default()), Vec::new()),
            (ECHO, ..) => (Kind::Echo(None), Vec::new()),
            (COMPRESSOR, ..) => {
                let params = vec![
                    Param::new(-24.0, -100.0, 0.0),
                    Param::new(30.0, 0.0, 40.0),
                    Param::new(12.0, 1.0, 20.0),
                    Param::new(0.003, 0.0, 1.0),
                    Param::new(0.25, 0.0, 1.0),
                ];
                (Kind::Compressor(Box::new(Compressor::new(rate))), params)
            }
            (DELAY, ..) => {
                let param = Param::new(0.0, 0.0, seconds as f32);
                (Kind::Delay(Delay::new(seconds, rate)), vec![param])
            }
            (ANALYSER, _, Some(ear)) => (Kind::Analyser(ear), Vec::new()),
            (SPLITTER, ..) => (Kind::Splitter, Vec::new()),
            (MERGER, ..) => (Kind::Merger, Vec::new()),
            (SHARED, Some(shares), _) => (Kind::Shared(Shared::new(&shares)), Vec::new()),
            _ => (Kind::Gain, vec![any(1.0)]),
        };
        Self {
            id,
            kind,
            params,
            hears: Vec::new(),
            sleeping: 0,
            sends: Vec::new(),
            out: Block::SILENT,
            is_forgotten: false,
            is_awake: false,
            told_end: false,
            reduction: None,
        }
    }

    pub fn set(&mut self, name: u32, value: f64) {
        match (&mut self.kind, name) {
            (Kind::Filter(filter), _) => filter.choose(value as u32),
            (Kind::Shaper(shaper), _) => shaper.oversample(value as u32),
            (Kind::Place(place), _) => place.set(name, value as f32),
            (Kind::Player(player), 0) => player.looping = value != 0.0,
            (Kind::Player(player), 1) => player.loop_from = value,
            (Kind::Player(player), _) => player.loop_to = value,
            _ => {}
        }
    }

    pub fn give(&mut self, samples: Option<Arc<Samples>>) {
        match &mut self.kind {
            Kind::Player(player) => player.samples = samples,
            Kind::Shaper(shaper) => shaper.curve = samples,
            _ => {}
        }
    }

    pub fn shape(&mut self, shape: Shape) {
        if let Kind::Oscillator(oscillator) = &mut self.kind {
            oscillator.shape = shape;
        }
    }

    pub fn room(&mut self, echo: Option<Box<Echo>>) {
        if let Kind::Echo(room) = &mut self.kind {
            *room = echo;
        }
    }

    fn span(&self) -> Option<&Span> {
        match &self.kind {
            Kind::Oscillator(oscillator) => Some(&oscillator.span),
            Kind::Player(player) => Some(&player.span),
            Kind::Constant(span) => Some(span),
            _ => None,
        }
    }

    fn span_mut(&mut self) -> Option<&mut Span> {
        match &mut self.kind {
            Kind::Oscillator(oscillator) => Some(&mut oscillator.span),
            Kind::Player(player) => Some(&mut player.span),
            Kind::Constant(span) => Some(span),
            _ => None,
        }
    }

    pub fn start(&mut self, when: f64, offset: f64, duration: Option<f64>) {
        if let Kind::Player(player) = &mut self.kind {
            player.start(when, offset, duration);
        } else if let Some(span) = self.span_mut() {
            span.start(when);
        }
    }

    pub fn stop(&mut self, when: f64) {
        self.span_mut().into_iter().for_each(|span| span.stop(when));
    }

    /// A source that has ended. It cannot start again.
    pub fn is_over(&self) -> bool {
        self.span().is_some_and(|span| span.is_over)
    }

    /// True once, after a source has ended.
    pub fn take_end(&mut self) -> bool {
        self.is_over() && !std::mem::replace(&mut self.told_end, true)
    }

    /// Nothing will be heard of it until something new is connected to it or it starts.
    pub fn can_sleep(&self) -> bool {
        if self.out.channels > 0 {
            return false;
        }
        match (self.span(), &self.kind) {
            (Some(span), _) => span.is_over || !span.has_start(),
            // Whoever looks at it wants to see the silence too.
            (None, Kind::Analyser(_)) if !self.is_forgotten => false,
            (None, _) => self.hears.is_empty(),
        }
    }

    /// Neither the page nor another node can make it sound again.
    pub fn is_done(&self) -> bool {
        let is_heard = self.is_awake || self.sleeping > 0;
        self.is_forgotten && !is_heard && (self.is_over() || self.hears.is_empty())
    }

    pub fn process(&mut self, moment: &Moment, listener: [Vec3; 3], heard: &Heard) {
        let input = &heard.0;
        let (params, out) = (&mut self.params[..], &mut self.out);
        out.channels = 0;
        match &mut self.kind {
            Kind::Gain => {
                if input.channels == 0 {
                    return;
                }
                let mut gains = [0.0; BLOCK];
                match params[0].fill(moment.time, moment.rate, &mut gains) {
                    Some(0.0) => return,
                    Some(1.0) => {
                        out.clone_from(input);
                        return;
                    }
                    Some(gain) => gains.fill(gain),
                    None => {}
                }
                for (channel, side) in out.start(input.channels).iter_mut().enumerate() {
                    for ((out, value), gain) in side.iter_mut().zip(input.side(channel)).zip(&gains)
                    {
                        *out = value * gain;
                    }
                }
            }
            Kind::Listener => {}
            Kind::Oscillator(oscillator) => oscillator.process(moment, params, out),
            Kind::Player(player) => player.process(moment, params, out),
            Kind::Constant(span) => {
                if let Some(part) = span.part(moment) {
                    let mut values = [0.0; BLOCK];
                    if let Some(value) = params[0].fill(moment.time, moment.rate, &mut values) {
                        values.fill(value);
                    }
                    out.start(1)[0][part.clone()].copy_from_slice(&values[part]);
                }
            }
            Kind::Filter(filter) => filter.process(moment, params, input, out),
            Kind::Pan => space::pan(moment, params, input, out),
            Kind::Place(place) => place.process(moment, params, listener, input, out),
            Kind::Shaper(shaper) => shaper.process(input, out),
            Kind::Echo(Some(echo)) => echo.process(input, out),
            Kind::Echo(None) => {}
            Kind::Compressor(compressor) => {
                compressor.process(moment, params, input, out);
                if let Some(reduction) = &self.reduction {
                    *lock(reduction) = compressor.reduction;
                }
            }
            Kind::Delay(delay) => delay.process(moment, params, input, out),
            Kind::Analyser(ear) => {
                let mut ear = lock(ear);
                for k in 0..BLOCK {
                    let at = ear.at;
                    ear.samples[at] = input.mono(k);
                    ear.at = (at + 1) % MOST_LISTENED;
                }
                out.clone_from(input);
            }
            Kind::Splitter | Kind::Merger => out.clone_from(input),
            Kind::Shared(filter) => filter.process(input, out),
        }
    }
}
