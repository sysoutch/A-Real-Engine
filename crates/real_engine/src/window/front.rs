//! On Linux, a window has a thread of its own that hears what the system says.
//!
//! Desktops ask every window now and then whether it is still there. If the answer
//! takes a few seconds, they offer to end the program. A game can be busy for longer
//! than that, with a large scene or with the programs of the graphics card, and the
//! editor with a project. Scripts belong to one thread, so the window moves out and
//! not the game.

use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

use winit::application::ApplicationHandler;
use winit::error::EventLoopError;
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::platform::wayland::EventLoopBuilderExtWayland;
use winit::window::{Window, WindowAttributes, WindowId};

/// What comes after a step of a [`Front`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    AtOnce,
    /// After this time, or when the window hears something.
    After(Duration),
    End,
}

/// What stands behind a window. All of it runs on the thread that calls [`show`].
pub trait Front {
    /// The window is there, or this is why not.
    fn opened(&mut self, window: Result<Arc<Window>, String>);
    fn window_said(&mut self, event: WindowEvent);
    fn device_said(&mut self, event: DeviceEvent);
    /// Goes on for one frame, if it is time for one.
    fn step(&mut self) -> Next;
    /// Drops all that belongs to the window. Its connection to the system closes
    /// right after it.
    fn close(&mut self);
}

enum Heard {
    Opened(Result<Arc<Window>, String>),
    Window(WindowEvent),
    Device(DeviceEvent),
}

impl Heard {
    fn tell(self, front: &mut impl Front) {
        match self {
            Self::Opened(window) => front.opened(window),
            Self::Window(event) => front.window_said(event),
            Self::Device(event) => front.device_said(event),
        }
    }
}

struct Listener {
    /// Taken when the window opens.
    attributes: Option<WindowAttributes>,
    to: Sender<Heard>,
}

impl Listener {
    fn send(&self, heard: Heard) {
        // Nobody hears it any more at the end.
        self.to.send(heard).ok();
    }
}

impl ApplicationHandler for Listener {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(attributes) = self.attributes.take() {
            let window = event_loop.create_window(attributes);
            let window = window.map(Arc::new).map_err(|error| error.to_string());
            self.send(Heard::Opened(window));
        }
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        self.send(Heard::Window(event));
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        self.send(Heard::Device(event));
    }

    /// The other thread has ended.
    fn user_event(&mut self, event_loop: &ActiveEventLoop, _: ()) {
        event_loop.exit();
    }
}

fn listen(mut listener: Listener, ready: Sender<EventLoopProxy<()>>) -> Result<(), EventLoopError> {
    let mut builder = EventLoop::builder();
    // Counts for X11 too.
    builder.with_any_thread(true);
    let event_loop = builder.build()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    ready.send(event_loop.create_proxy()).ok();
    event_loop.run_app(&mut listener)
}

/// Opens a window and runs what stands behind it on this thread until it ends.
pub fn show(attributes: WindowAttributes, front: &mut impl Front) -> Result<(), EventLoopError> {
    let (to, from) = channel();
    let (tell_ready, ready) = channel();
    let listener = Listener {
        attributes: Some(attributes),
        to,
    };
    let thread = std::thread::Builder::new()
        .name("window".into())
        .spawn(move || listen(listener, tell_ready))
        .expect("the system has room for one more thread");
    // Without an answer, the thread ended and says why.
    if let Ok(ended) = ready.recv() {
        run(front, &from);
        front.close();
        ended.send_event(()).ok();
    }
    match thread.join() {
        Ok(result) => result,
        Err(panic) => std::panic::resume_unwind(panic),
    }
}

/// Returns at the end, or when the desktop is gone.
fn run(front: &mut impl Front, from: &Receiver<Heard>) {
    // First of all comes the window.
    let Ok(first) = from.recv() else {
        return;
    };
    first.tell(front);
    loop {
        match from.try_recv() {
            Ok(heard) => {
                heard.tell(front);
                continue;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => return,
        }
        match front.step() {
            Next::AtOnce => {}
            Next::After(time) => match from.recv_timeout(time) {
                Ok(heard) => heard.tell(front),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            },
            Next::End => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Counter {
        steps: u32,
        heard: u32,
        open: bool,
    }

    impl Front for Counter {
        fn opened(&mut self, window: Result<Arc<Window>, String>) {
            self.open = window.is_ok();
        }

        fn window_said(&mut self, _: WindowEvent) {
            self.heard += 1;
        }

        fn device_said(&mut self, _: DeviceEvent) {}

        fn step(&mut self) -> Next {
            self.steps += 1;
            match self.steps {
                1 => Next::AtOnce,
                2 => Next::After(Duration::from_secs(60)),
                _ => Next::End,
            }
        }

        fn close(&mut self) {}
    }

    #[test]
    fn what_the_window_hears_comes_before_the_next_step_and_ends_a_rest() {
        let (to, from) = channel();
        to.send(Heard::Opened(Err("no window".into()))).unwrap();
        to.send(Heard::Window(WindowEvent::Focused(true))).unwrap();
        let mut counter = Counter::default();
        let later = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            to.send(Heard::Window(WindowEvent::Focused(false))).unwrap();
            to
        });
        let begin = std::time::Instant::now();
        run(&mut counter, &from);
        assert!(begin.elapsed() < Duration::from_secs(30), "it kept resting");
        assert_eq!((counter.steps, counter.heard), (3, 2));
        assert!(!counter.open);
        drop(later.join());

        // Without a desktop, there is nothing to wait for.
        let (to, from) = channel();
        to.send(Heard::Opened(Err("no window".into()))).unwrap();
        drop(to);
        let mut counter = Counter::default();
        run(&mut counter, &from);
        assert_eq!(counter.steps, 0);
    }
}
