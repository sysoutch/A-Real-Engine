use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use bevy_ecs::prelude::Resource;
use gilrs::{EventType, Gilrs};
use glam::Vec2;
use web_time::Instant;
use winit::application::ApplicationHandler;
use winit::error::EventLoopError;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::PhysicalKey;
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

use crate::app::App;
use crate::input::Input;
use crate::render::{Renderer, WindowSurface};

/// Window settings, read once when the window opens.
#[derive(Resource, Debug, Clone)]
pub struct WindowConfig {
    pub title: String,
    pub width: u32,
    pub height: u32,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: "Real Engine".into(),
            width: 1280,
            height: 720,
        }
    }
}

/// Live window state. Systems may change `fullscreen` and `cursor_locked`.
/// In a browser, lock the cursor right after a click; `cursor_locked` turns
/// false again when the browser refuses or the player presses Escape.
#[derive(Resource, Debug, Clone)]
pub struct WindowState {
    /// Drawable size in physical pixels. Zero while minimized.
    pub width: u32,
    pub height: u32,
    pub scale_factor: f32,
    pub focused: bool,
    pub fullscreen: bool,
    pub cursor_locked: bool,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            width: 1280,
            height: 720,
            scale_factor: 1.0,
            focused: true,
            fullscreen: false,
            cursor_locked: false,
        }
    }
}

type Graphics = (Renderer, WindowSurface);

struct Runner {
    app: App,
    window: Option<Arc<Window>>,
    graphics: Option<Graphics>,
    /// Filled once graphics have started, which takes a few frames in a browser.
    starting: Rc<RefCell<Option<Result<Graphics, String>>>>,
    gilrs: Option<Gilrs>,
    last_frame: Instant,
    applied_fullscreen: bool,
    applied_lock: bool,
    #[cfg(target_arch = "wasm32")]
    browser_lock: BrowserLock,
}

/// Browsers grant the mouse lock late or never, and take it back on Escape.
#[cfg(target_arch = "wasm32")]
struct BrowserLock {
    held: bool,
    requested: Instant,
}

pub(crate) fn run(app: App) -> Result<(), EventLoopError> {
    #[cfg(target_arch = "wasm32")]
    {
        console_error_panic_hook::set_once();
        console_log::init_with_level(log::Level::Info).ok();
    }
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let gilrs = Gilrs::new()
        .map_err(|error| log::warn!("gamepads are unavailable: {error}"))
        .ok();
    let runner = Runner {
        app,
        window: None,
        graphics: None,
        starting: Rc::default(),
        gilrs,
        last_frame: Instant::now(),
        applied_fullscreen: false,
        applied_lock: false,
        #[cfg(target_arch = "wasm32")]
        browser_lock: BrowserLock {
            held: false,
            requested: Instant::now(),
        },
    };
    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys;
        event_loop.spawn_app(runner);
        Ok(())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut runner = runner;
        event_loop.run_app(&mut runner)
    }
}

impl Runner {
    fn poll_gamepads(&mut self) {
        let Some(gilrs) = &mut self.gilrs else {
            return;
        };
        let mut input = self.app.world.resource_mut::<Input>();
        while let Some(event) = gilrs.next_event() {
            match event.event {
                EventType::ButtonPressed(button, _) => input.set_pad(button, true),
                EventType::ButtonReleased(button, _) => input.set_pad(button, false),
                EventType::AxisChanged(axis, value, _) => input.set_pad_axis(axis, value),
                _ => {}
            }
        }
    }

    /// Clears `cursor_locked` when the browser does not hold the mouse, so that
    /// the game can ask for it again.
    #[cfg(target_arch = "wasm32")]
    fn check_browser_lock(&mut self) {
        let held = web_sys::window()
            .and_then(|window| window.document())
            .is_some_and(|document| document.pointer_lock_element().is_some());
        let lock = &mut self.browser_lock;
        let refused = lock.requested.elapsed().as_secs_f32() > 1.0;
        if self.applied_lock && !held && (lock.held || refused) {
            self.app.world.resource_mut::<WindowState>().cursor_locked = false;
        }
        lock.held = held;
    }

    fn apply_window_state(&mut self) {
        #[cfg(target_arch = "wasm32")]
        self.check_browser_lock();
        let Some(window) = &self.window else {
            return;
        };
        let state = self.app.world.resource::<WindowState>();
        if state.fullscreen != self.applied_fullscreen {
            self.applied_fullscreen = state.fullscreen;
            window.set_fullscreen(state.fullscreen.then_some(Fullscreen::Borderless(None)));
        }
        let lock = state.cursor_locked && state.focused;
        if lock != self.applied_lock {
            self.applied_lock = lock;
            #[cfg(target_arch = "wasm32")]
            if lock {
                self.browser_lock.requested = Instant::now();
            }
            let result = if lock {
                // Windows supports confining the cursor, macOS locking it.
                window
                    .set_cursor_grab(CursorGrabMode::Locked)
                    .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined))
            } else {
                window.set_cursor_grab(CursorGrabMode::None)
            };
            if let Err(error) = result {
                log::warn!("could not change the cursor lock: {error}");
            }
            window.set_cursor_visible(!lock);
        }
    }

    fn draw(&mut self) {
        let state = self.app.world.resource::<WindowState>();
        let (width, height) = (state.width, state.height);
        if width == 0 || height == 0 {
            // Minimized: nothing waits for the display, so avoid a busy loop.
            #[cfg(not(target_arch = "wasm32"))]
            std::thread::sleep(std::time::Duration::from_millis(10));
            return;
        }
        if let Some((renderer, surface)) = &mut self.graphics {
            surface.draw(renderer, &mut self.app.world, width, height);
        }
    }

    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        match self.starting.take() {
            Some(Ok(graphics)) => {
                self.graphics = Some(graphics);
                self.last_frame = Instant::now();
            }
            Some(Err(error)) => {
                log::error!("could not start graphics: {error}");
                event_loop.exit();
            }
            None => {}
        }
        if self.graphics.is_none() {
            return;
        }
        self.poll_gamepads();
        let now = Instant::now();
        let delta = now.duration_since(self.last_frame).as_secs_f32();
        self.last_frame = now;
        self.app.tick(delta);
        self.draw();
        self.apply_window_state();
        if self.app.should_exit() {
            event_loop.exit();
        }
    }
}

impl ApplicationHandler for Runner {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let config = self.app.world.resource::<WindowConfig>();
        let attributes = Window::default_attributes().with_title(config.title.clone());
        // In a browser, the page decides the size.
        #[cfg(target_arch = "wasm32")]
        let attributes = {
            use winit::platform::web::WindowAttributesExtWebSys;
            attributes.with_append(true)
        };
        #[cfg(not(target_arch = "wasm32"))]
        let attributes =
            attributes.with_inner_size(winit::dpi::LogicalSize::new(config.width, config.height));
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                log::error!("could not open the window: {error}");
                event_loop.exit();
                return;
            }
        };
        let size = window.inner_size();
        let mut state = self.app.world.resource_mut::<WindowState>();
        state.width = size.width;
        state.height = size.height;
        state.scale_factor = window.scale_factor() as f32;
        let starting = self.starting.clone();
        let opening = WindowSurface::open(window.clone());
        let start = async move {
            let result = opening.await;
            *starting.borrow_mut() = Some(result);
        };
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(start);
        #[cfg(not(target_arch = "wasm32"))]
        pollster::block_on(start);
        self.window = Some(window);
        self.last_frame = Instant::now();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let world = &mut self.app.world;
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => self.frame(event_loop),
            WindowEvent::Resized(size) => {
                let mut state = world.resource_mut::<WindowState>();
                state.width = size.width;
                state.height = size.height;
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                world.resource_mut::<WindowState>().scale_factor = scale_factor as f32;
            }
            WindowEvent::Focused(focused) => {
                world.resource_mut::<WindowState>().focused = focused;
                if !focused {
                    world.resource_mut::<Input>().release_all();
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(key) = event.physical_key {
                    let down = event.state == ElementState::Pressed;
                    world.resource_mut::<Input>().set_key(key, down);
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let down = state == ElementState::Pressed;
                world.resource_mut::<Input>().set_mouse(button, down);
            }
            WindowEvent::CursorMoved { position, .. } => {
                world.resource_mut::<Input>().cursor =
                    Vec2::new(position.x as f32, position.y as f32);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(x, y) => Vec2::new(x, y),
                    MouseScrollDelta::PixelDelta(p) => Vec2::new(p.x as f32, p.y as f32) / 40.0,
                };
                world.resource_mut::<Input>().scroll += lines;
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = event {
            self.app.world.resource_mut::<Input>().mouse_delta +=
                Vec2::new(delta.0 as f32, delta.1 as f32);
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}
