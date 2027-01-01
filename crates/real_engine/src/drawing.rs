//! Draws the pictures of a game on a thread of its own.
//!
//! What a picture shows is collected from the world. After that, only the renderer is busy
//! with it, for a good part of the time. The game can take its next step meanwhile, so the
//! renderer goes to another thread with each picture, and comes back before the next one.
//!
//! The game still waits for the window before each step, and only then reads the keys and the
//! mouse, so that it does not answer any later.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;

use crate::render::{Ready, Renderer, WindowSurface};

pub(crate) type Graphics = (Renderer, WindowSurface);

/// Turns it off with `0`, to compare.
const SETTING: &str = "REAL_DRAW_ASIDE";
/// With fewer processors, the threads would only take turns.
const LEAST_PROCESSORS: usize = 4;

struct Aside {
    there: Sender<(Box<Graphics>, Ready)>,
    back: Receiver<Box<Graphics>>,
    thread: JoinHandle<()>,
}

impl Aside {
    /// Browsers keep the renderer where it is.
    #[cfg(target_arch = "wasm32")]
    fn new() -> Option<Self> {
        None
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn new() -> Option<Self> {
        use std::sync::mpsc::channel;
        let (there, pictures) = channel::<(Box<Graphics>, Ready)>();
        let (done, back) = channel();
        let draw = move || {
            for (mut graphics, ready) in pictures {
                let (renderer, surface) = &mut *graphics;
                surface.finish(renderer, ready);
                if done.send(graphics).is_err() {
                    return;
                }
            }
        };
        let thread = std::thread::Builder::new().name("drawing".into());
        let thread = thread.spawn(draw).ok()?;
        Some(Self {
            there,
            back,
            thread,
        })
    }
}

/// The renderer and the window's surface, here or on the other thread.
#[derive(Default)]
pub(crate) struct Drawing {
    here: Option<Box<Graphics>>,
    aside: Option<Aside>,
    /// Of the renderer that is on the other thread.
    lost: Option<Arc<AtomicBool>>,
    /// This graphics library may be used from several threads.
    may_go: bool,
}

impl Drawing {
    pub fn set(&mut self, graphics: Graphics) {
        use wgpu::Backend::{Dx12, Vulkan};
        // Drivers for OpenGL do not like to change threads, and browsers have only one.
        let backend = graphics.0.device().adapter_info().backend;
        let processors = std::thread::available_parallelism().map_or(1, |count| count.get());
        self.may_go = matches!(backend, Dx12 | Vulkan)
            && processors >= LEAST_PROCESSORS
            && std::env::var(SETTING).as_deref() != Ok("0");
        self.here = Some(Box::new(graphics));
    }

    /// Waits for the picture that is being drawn, if there is one.
    pub fn get(&mut self) -> Option<&mut Graphics> {
        if self.lost.take().is_some() {
            let aside = self.aside.take().expect("it has the renderer");
            match aside.back.recv() {
                Ok(graphics) => {
                    self.here = Some(graphics);
                    self.aside = Some(aside);
                }
                // As if the mistake had happened here.
                Err(_) => match aside.thread.join() {
                    Err(reason) => std::panic::resume_unwind(reason),
                    Ok(()) => unreachable!("it goes on as long as it gets pictures"),
                },
            }
        }
        self.here.as_deref_mut()
    }

    /// Whether the graphics card was taken away, or nothing if there is no renderer. Does not
    /// wait.
    pub fn is_lost(&self) -> Option<bool> {
        match (&self.lost, &self.here) {
            (Some(lost), _) => Some(lost.load(Ordering::Relaxed)),
            (None, here) => here.as_ref().map(|graphics| graphics.0.is_lost()),
        }
    }

    /// Draws a picture that was begun, on the other thread if that is possible.
    pub fn finish(&mut self, ready: Ready) {
        let Some(mut graphics) = self.here.take() else {
            return;
        };
        if self.may_go && self.aside.is_none() {
            self.aside = Aside::new();
            self.may_go = self.aside.is_some();
        }
        let Some(aside) = self.aside.as_ref().filter(|_| self.may_go) else {
            let (renderer, surface) = &mut *graphics;
            surface.finish(renderer, ready);
            self.here = Some(graphics);
            return;
        };
        self.lost = Some(graphics.0.loss());
        if aside.there.send((graphics, ready)).is_err() {
            // It has ended with a mistake, which `get` passes on.
        }
    }

    pub fn clear(&mut self) {
        self.get();
        self.here = None;
    }
}

impl Drop for Drawing {
    /// The window and the graphics card are given back where they were opened, and not in the
    /// middle of a picture.
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.clear();
        }
    }
}
