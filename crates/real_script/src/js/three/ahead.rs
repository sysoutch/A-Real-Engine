//! Translates the shaders of a page on threads. A match of a large game brings dozens of them at once, and
//! one after the other they kept its loading picture waiting for a second.

use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};

use real_engine::prelude::*;

use super::super::glsl::{self, Picture, Translated};
use super::{cores, reads_slowly, source, Fields};

/// What a shader is made from.
pub(super) struct Source {
    pub corners: String,
    pub pixels: String,
    pub pictures: Vec<Picture>,
    pub copies: bool,
    /// Shaders that were read already.
    pub known: ShadersAhead,
}

/// What the page has to bring for it, and the shader itself. Else what is wrong.
type Made = Result<(Translated, Shader), String>;

impl Source {
    fn translate(self) -> Made {
        let mut made = glsl::translate(&self.corners, &self.pixels, self.pictures)?;
        made.program.copies = self.copies;
        let mut shader = self.known.shader(std::mem::take(&mut made.program));
        match shader.problem.take() {
            Some(problem) => Err(problem.to_string()),
            None => Ok((made, shader)),
        }
    }
}

const MOST_THREADS: usize = 8;

/// The threads, and what they are at. They end with it.
#[derive(Resource)]
struct Ahead {
    jobs: Sender<(Source, Sender<Made>)>,
    coming: Mutex<HashMap<u32, Receiver<Made>>>,
}

impl Ahead {
    fn new() -> Self {
        let (jobs, open) = channel::<(Source, Sender<Made>)>();
        let open = Arc::new(Mutex::new(open));
        for _ in 0..(cores() / 2).clamp(1, MOST_THREADS) {
            let open = open.clone();
            // Without any, what waits for them hears that nobody is there, and does it itself.
            let work = move || {
                while let Some((source, to)) = next(&open) {
                    to.send(source.translate()).ok();
                }
            };
            std::thread::Builder::new().spawn(work).ok();
        }
        Self {
            jobs,
            coming: Mutex::default(),
        }
    }
}

fn next<T>(open: &Mutex<Receiver<T>>) -> Option<T> {
    let open = open.lock().unwrap_or_else(PoisonError::into_inner);
    open.recv().ok()
}

/// Lets a thread begin with a shader. False where there are none, as in browsers.
pub(super) fn begin(world: &mut World, fields: &Fields) -> bool {
    if reads_slowly(world) {
        return false;
    }
    if !world.contains_resource::<Ahead>() {
        world.insert_resource(Ahead::new());
    }
    let source = source(world, fields);
    let mut ahead = world.resource_mut::<Ahead>();
    let (to, from) = channel();
    let is_begun = ahead.jobs.send((source, to)).is_ok();
    if is_begun {
        let coming = ahead.coming.get_mut();
        coming
            .unwrap_or_else(PoisonError::into_inner)
            .insert(fields.id("id").unwrap_or(0), from);
    }
    is_begun
}

/// A translated shader. Waits for the thread that is at it, else it is done here.
pub(super) fn take(world: &mut World, fields: &Fields) -> Made {
    let coming = world.get_resource_mut::<Ahead>().and_then(|mut ahead| {
        let coming = ahead.coming.get_mut();
        coming
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&fields.id("id").unwrap_or(0))
    });
    let made = coming.and_then(|coming| coming.recv().ok());
    made.unwrap_or_else(|| source(world, fields).translate())
}
