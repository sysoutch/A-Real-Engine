use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use bevy_ecs::prelude::Resource;
use gilrs::{EventType, Gilrs};
use glam::Vec2;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
use web_time::Instant;

use crate::graphics_choice::GraphicsChoice;
#[cfg(not(target_arch = "wasm32"))]
use crate::pace::wait_for_display;
#[cfg(target_arch = "wasm32")]
use crate::pace::Beat;
use crate::pace::{even_rate, FrameRate, Pacer, Steady};
#[cfg(not(target_os = "linux"))]
use winit::application::ApplicationHandler;
use winit::error::EventLoopError;
#[cfg(target_arch = "wasm32")]
use winit::event::TouchPhase;
use winit::event::{DeviceEvent, WindowEvent};
use winit::keyboard::KeyCode;
#[cfg(not(target_arch = "wasm32"))]
use winit::window::Fullscreen;
use winit::window::{CursorGrabMode, Window, WindowAttributes};
#[cfg(not(target_os = "linux"))]
use winit::{
    event::DeviceId,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::WindowId,
};

use crate::app::App;
use crate::comeback::{Comeback, Step};
use crate::drawing::{Drawing, Graphics};
use crate::input::Input;
use crate::render::WindowSurface;
use crate::time::Time;
use crate::writing::{Clipboard, Helper};

#[cfg(target_os = "linux")]
pub mod front;

/// Window settings, read once when the window opens.
#[derive(Resource, Debug, Clone)]
pub struct WindowConfig {
    pub title: String,
    pub width: u32,
    pub height: u32,
    /// Opens on the whole screen. Browsers only allow that after a click or a key.
    pub fullscreen: bool,
    /// F11 and Alt+Enter turn between the whole screen and a window, unless a
    /// system does it itself when it hears them.
    pub fullscreen_keys: bool,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: "A Real Engine".into(),
            width: 1280,
            height: 720,
            fullscreen: false,
            fullscreen_keys: true,
        }
    }
}

/// Live window state. Systems may change `fullscreen` and `cursor_locked`.
/// In a browser, lock the cursor right after a click; `cursor_locked` turns
/// false again when the browser refuses or the player presses Escape. The same
/// goes for `fullscreen`, which browsers allow after a click or a key too.
#[derive(Resource, Debug, Clone)]
pub struct WindowState {
    /// Drawable size in physical pixels. Zero while minimized.
    pub width: u32,
    pub height: u32,
    pub scale_factor: f32,
    pub focused: bool,
    pub fullscreen: bool,
    pub cursor_locked: bool,
    /// Whether the window really holds the cursor now. Not before a browser
    /// allows it, and not while another window is in front.
    pub cursor_held: bool,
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
            cursor_held: false,
        }
    }
}

/// A picture in a browser may come so much too early.
#[cfg(target_arch = "wasm32")]
/// As a part of a turn of the display.
const ALMOST: f32 = 0.5;
/// Turns a second, until it is known how fast a display is.
#[cfg(target_arch = "wasm32")]
const SLOWEST_DISPLAY: f32 = 60.0;

/// Connected gamepads.
pub struct Gamepads(Option<Gilrs>);

impl Default for Gamepads {
    fn default() -> Self {
        Self(
            Gilrs::new()
                .map_err(|error| log::warn!("gamepads are unavailable: {error}"))
                .ok(),
        )
    }
}

impl Gamepads {
    /// Writes everything that changed since the last call to `input`.
    pub fn poll(&mut self, input: &mut Input) {
        while let Some(event) = self.0.as_mut().and_then(Gilrs::next_event) {
            // 0 is for tests and tools, see `Input::set_pad`.
            let pad = usize::from(event.id) as u32 + 1;
            match event.event {
                EventType::Connected => {
                    let known = self.0.as_ref().map(|all| all.gamepad(event.id));
                    let name = known.map(|known| known.name().to_string());
                    input.add_pad(pad, &name.unwrap_or_default());
                }
                EventType::Disconnected => input.remove_pad(pad),
                EventType::ButtonPressed(button, _) => input.set_pad_of(pad, button, true),
                EventType::ButtonReleased(button, _) => input.set_pad_of(pad, button, false),
                EventType::ButtonChanged(button, amount, _) => {
                    input.set_pad_pressure(pad, button, amount);
                }
                EventType::AxisChanged(axis, value, _) => input.set_pad_axis_of(pad, axis, value),
                _ => {}
            }
        }
    }
}

/// Pictures a second that the display of a window shows, if it tells.
pub fn refresh_rate(window: &Window) -> Option<f32> {
    let thousandths = window.current_monitor()?.refresh_rate_millihertz()?;
    Some(thousandths as f32 / 1000.0)
}

/// Hides the cursor and keeps it in the window, or gives it back.
pub fn set_cursor_lock(window: &Window, lock: bool) {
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

struct Runner {
    app: App,
    /// The program ends.
    done: bool,
    window: Option<Arc<Window>>,
    graphics: Drawing,
    /// Filled once graphics have started, which takes a few frames in a browser.
    starting: Rc<RefCell<Option<Result<Graphics, String>>>>,
    /// Graphics were asked for, and there is no answer yet.
    asked: bool,
    comeback: Comeback,
    #[cfg(target_arch = "wasm32")]
    webgl: Option<crate::comeback::WebGl>,
    gamepads: Gamepads,
    last_frame: Instant,
    pacer: Pacer,
    steady: Steady,
    #[cfg(target_arch = "wasm32")]
    beat: Beat,
    /// Of the display that the window is on.
    #[cfg(not(target_arch = "wasm32"))]
    refresh_rate: Option<f32>,
    writing: Helper,
    applied_fullscreen: bool,
    screen_keys: ScreenKeys,
    #[cfg(target_arch = "wasm32")]
    browser_screen: BrowserScreen,
    applied_lock: bool,
    #[cfg(target_arch = "wasm32")]
    browser_lock: BrowserLock,
    #[cfg(target_arch = "wasm32")]
    page_style: Option<crate::render::ArtStyle>,
    #[cfg(target_arch = "wasm32")]
    page_quality: Option<String>,
    #[cfg(target_arch = "wasm32")]
    page_parts: Option<String>,
    #[cfg(target_arch = "wasm32")]
    page_shown: Option<crate::render::Quality>,
    /// Whether a picture was sent to the graphics card.
    #[cfg(target_arch = "wasm32")]
    drew: bool,
    #[cfg(target_arch = "wasm32")]
    stats_shared: Instant,
    #[cfg(target_arch = "wasm32")]
    page_view: Option<String>,
    #[cfg(target_arch = "wasm32")]
    mood: crate::render::Mood,
}

/// Browsers grant the mouse lock late or never, and take it back on Escape.
#[cfg(target_arch = "wasm32")]
struct BrowserLock {
    held: bool,
    requested: Instant,
}

/// How long a browser may take to show the whole screen, before it counts as refused.
#[cfg(target_arch = "wasm32")]
const SCREEN_PATIENCE: f32 = 1.0;

/// The whole page on the whole screen, which browsers grant late or never, and
/// which the player and the page can change too. It is the page and not only the
/// game, so that what lies over the game still shows.
#[cfg(target_arch = "wasm32")]
#[derive(Default)]
struct BrowserScreen {
    is_full: bool,
    /// What the game wants, until the browser did it or let it wait for too long.
    wanted: bool,
    asked: Option<Instant>,
}

#[cfg(target_arch = "wasm32")]
impl BrowserScreen {
    /// What became of it since the last time, if that is news.
    fn news(&mut self) -> Option<bool> {
        let is_full = web_sys::window()
            .and_then(|window| window.document())
            .is_some_and(|document| document.fullscreen_element().is_some());
        if std::mem::replace(&mut self.is_full, is_full) != is_full {
            self.asked = None;
            return Some(is_full);
        }
        let waited = self.asked?.elapsed().as_secs_f32();
        if waited < SCREEN_PATIENCE {
            return None;
        }
        self.asked = None;
        Some(is_full)
    }

    /// Asks once more. Browsers allow nothing when a finger comes down, which is
    /// when most scripts hear of it, but they do when it is lifted.
    fn hear(&mut self, event: &WindowEvent) {
        let lifted = match event {
            WindowEvent::Touch(touch) => touch.phase == TouchPhase::Ended,
            WindowEvent::MouseInput { state, .. } => !state.is_pressed(),
            _ => false,
        };
        if lifted && self.wanted && !self.is_full && self.asked.is_some() {
            self.set(true);
        }
    }

    fn set(&mut self, full: bool) {
        self.wanted = full;
        // The page fills the screen of a phone again with the next touch, but
        // not when the game wants a window.
        tell_page("data-full-screen", if full { "yes" } else { "no" });
        self.asked = Some(Instant::now());
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return;
        };
        if !full {
            if document.fullscreen_element().is_some() {
                document.exit_fullscreen();
            }
            return;
        }
        // Through its name, because it gives a promise, and a refusal that nobody
        // listens to ends up as an error of the page.
        let Some(page) = document.document_element() else {
            return;
        };
        let ask = js_sys::Reflect::get(&page, &"requestFullscreen".into()).ok();
        let Some(ask) = ask.and_then(|ask| ask.dyn_into::<js_sys::Function>().ok()) else {
            return;
        };
        if let Ok(answer) = ask.call0(&page) {
            if let Ok(promise) = answer.dyn_into::<js_sys::Promise>() {
                wasm_bindgen_futures::spawn_local(async {
                    if wasm_bindgen_futures::JsFuture::from(promise).await.is_err() {
                        log::warn!("the browser allows full screen only after a click or a key");
                    }
                });
            }
        }
    }
}

/// F11 and Alt+Enter. A game may listen to F11 itself, and then its word counts.
#[derive(Default)]
struct ScreenKeys {
    /// What the window was when the key came.
    was: Option<bool>,
}

impl ScreenKeys {
    /// What the window should be now that the game has heard the key too.
    fn turn(&mut self, now: bool) -> bool {
        match self.was.take() {
            Some(was) if was == now => !now,
            _ => now,
        }
    }
}

/// Writes an attribute of the page around the game.
#[cfg(target_arch = "wasm32")]
pub(crate) fn tell_page(name: &str, value: &str) {
    let page = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.document_element());
    if let Some(page) = page {
        let _ = page.set_attribute(name, value);
    }
}

/// Reads an attribute of the page around the game.
#[cfg(target_arch = "wasm32")]
pub(crate) fn page_says(name: &str) -> Option<String> {
    let document = web_sys::window()?.document()?;
    document.document_element()?.get_attribute(name)
}

/// Whether the browser runs on a phone or a tablet, where fingers are the
/// usual way to point.
#[cfg(target_arch = "wasm32")]
fn is_touch_device() -> bool {
    web_sys::window()
        .and_then(|window| {
            window
                .match_media("(hover: none) and (pointer: coarse)")
                .ok()
        })
        .flatten()
        .is_some_and(|query| query.matches())
}

pub(crate) fn run(mut app: App) -> Result<(), EventLoopError> {
    #[cfg(target_arch = "wasm32")]
    if is_touch_device() {
        use crate::render::{Quality, QualityLevel};
        app.world.resource_mut::<Input>().touch_device = true;
        let mut quality = app.world.resource_mut::<Quality>();
        // A game that chose something for itself keeps it.
        let asked = Quality {
            auto_tune: false,
            ..*quality
        };
        if asked == Quality::default() {
            (quality.level, quality.auto_tune) = (QualityLevel::Low, true);
        }
        quality.starts_low = true;
    }
    #[cfg(target_arch = "wasm32")]
    std::panic::set_hook(Box::new(|panic| {
        // The browser itself only knows that something "unreachable" ran.
        let text = panic.payload_as_str().unwrap_or("no reason given");
        let place = panic.location().map(|place| {
            let file = place.file().rsplit(['/', '\\']).next().unwrap_or_default();
            format!(" ({file}:{})", place.line())
        });
        tell_page(
            "data-failed",
            &format!("{text}{}", place.unwrap_or_default()),
        );
        console_error_panic_hook::hook(panic);
    }));
    crate::show_log();
    app.world.resource_mut::<Clipboard>().shared = true;
    app.world.init_resource::<crate::render::Uploads>();
    let runner = Runner {
        app,
        done: false,
        window: None,
        graphics: Drawing::default(),
        starting: Rc::default(),
        asked: false,
        comeback: Comeback::default(),
        #[cfg(target_arch = "wasm32")]
        webgl: None,
        gamepads: Gamepads::default(),
        last_frame: Instant::now(),
        pacer: Pacer::default(),
        steady: Steady::default(),
        #[cfg(target_arch = "wasm32")]
        beat: Beat::default(),
        #[cfg(not(target_arch = "wasm32"))]
        refresh_rate: None,
        writing: Helper::default(),
        applied_fullscreen: false,
        screen_keys: ScreenKeys::default(),
        #[cfg(target_arch = "wasm32")]
        browser_screen: BrowserScreen::default(),
        applied_lock: false,
        #[cfg(target_arch = "wasm32")]
        browser_lock: BrowserLock {
            held: false,
            requested: Instant::now(),
        },
        #[cfg(target_arch = "wasm32")]
        page_style: None,
        #[cfg(target_arch = "wasm32")]
        page_quality: None,
        #[cfg(target_arch = "wasm32")]
        page_parts: None,
        #[cfg(target_arch = "wasm32")]
        page_shown: None,
        #[cfg(target_arch = "wasm32")]
        drew: false,
        #[cfg(target_arch = "wasm32")]
        stats_shared: Instant::now(),
        #[cfg(target_arch = "wasm32")]
        page_view: None,
        #[cfg(target_arch = "wasm32")]
        mood: Default::default(),
    };
    #[cfg(target_os = "linux")]
    {
        let mut runner = runner;
        let attributes = attributes(runner.app.world.resource());
        front::show(attributes, &mut runner)
    }
    #[cfg(not(target_os = "linux"))]
    listen(runner)
}

/// Hears what the system says on the thread of the game.
#[cfg(not(target_os = "linux"))]
fn listen(runner: Runner) -> Result<(), EventLoopError> {
    let event_loop = EventLoop::new()?;
    // A program of its own asks again right away, and the display holds each
    // frame until it is shown. In a browser that asking is a stream of small
    // tasks, which leaves the browser too little room to draw: it showed
    // every fifth frame of a fast screen. There the browser's own frame
    // clock leads instead, and each frame asks for the next one.
    #[cfg(not(target_arch = "wasm32"))]
    event_loop.set_control_flow(ControlFlow::Poll);
    #[cfg(target_arch = "wasm32")]
    event_loop.set_control_flow(ControlFlow::Wait);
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
    /// The page around the game and the game share the art style through the
    /// attribute `data-style` of the page. Whoever changes it, the other
    /// follows.
    #[cfg(target_arch = "wasm32")]
    fn share_style(&mut self) {
        use crate::render::ArtStyle;
        let page = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.document_element());
        let Some(page) = page else {
            return;
        };
        let mut style = self.app.world.resource_mut::<ArtStyle>();
        let wanted = page
            .get_attribute("data-style")
            .and_then(|name| ArtStyle::from_name(&name));
        if wanted != self.page_style {
            if let Some(wanted) = wanted {
                *style = wanted;
            }
        }
        if wanted != Some(*style) {
            let _ = page.set_attribute("data-style", style.name());
        }
        self.page_style = Some(*style);
    }

    /// The page around the game chooses the quality through its attribute
    /// `data-quality`: `low`, `medium`, `high`, `ultra`, or `auto`, which
    /// starts high and steps down by itself on a slow computer, and on phones
    /// starts low and goes up. A game that
    /// changes it writes its choice there. The page's attribute
    /// `data-quality-parts` sets parts of the picture on their own, such as
    /// `shadows=low;glow=off;textures=half`. What is in use is written to
    /// `data-quality-now` in the same way, with the level first.
    #[cfg(target_arch = "wasm32")]
    fn follow_page_quality(&mut self) {
        use crate::render::{Detail, Quality, QualityLevel, QualityPart, TextureSize};
        let page = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.document_element());
        let Some(page) = page else {
            return;
        };
        let mut quality = self.app.world.resource_mut::<Quality>();
        let wanted = page.get_attribute("data-quality");
        if wanted != self.page_quality {
            let level = match wanted.as_deref() {
                Some("auto") if quality.starts_low => Some((QualityLevel::Low, true)),
                Some("auto") => Some((QualityLevel::High, true)),
                Some(name) => QualityLevel::from_name(name).map(|level| (level, false)),
                None => None,
            };
            if let Some((level, auto_tune)) = level {
                (quality.level, quality.auto_tune) = (level, auto_tune);
            }
            self.page_quality = wanted;
        }
        let parts = page.get_attribute("data-quality-parts");
        if parts != self.page_parts {
            let find = |name: &str| {
                let mut parts = parts.as_deref().unwrap_or_default().split(';');
                parts.find_map(|part| part.split_once('=').filter(|(part, _)| *part == name))
            };
            for part in QualityPart::ALL {
                let detail = find(part.name()).and_then(|(_, value)| Detail::from_name(value));
                quality.set_part(part, detail);
            }
            let textures = find("textures").and_then(|(_, value)| TextureSize::from_name(value));
            quality.textures = textures.unwrap_or_default();
            self.page_parts = parts;
        }
        // A choice in the game's own menu shows on the page, too.
        let chosen = match quality.auto_tune {
            true => "auto",
            false => quality.level.name(),
        };
        if self.page_quality.as_deref() != Some(chosen) {
            let _ = page.set_attribute("data-quality", chosen);
            self.page_quality = Some(chosen.into());
        }
        if self.page_shown != Some(*quality) {
            self.page_shown = Some(*quality);
            let mut now = format!("level={}", quality.level.name());
            // A picture that got smaller by itself counts as the choice that is
            // closest.
            let resolution = match quality.resolution() {
                share if share > 0.87 => Detail::High,
                share if share > 0.62 => Detail::Medium,
                _ => Detail::Low,
            };
            for part in QualityPart::ALL {
                let detail = match part {
                    QualityPart::Resolution => resolution,
                    _ => quality.part(part),
                };
                now += &format!(";{}={}", part.name(), detail.name());
            }
            now += &format!(";scale={:.0}", quality.resolution() * 100.0);
            let textures = ["full", "half", "quarter"][quality.texture_steps() as usize];
            now += &format!(";textures={textures}");
            let _ = page.set_attribute("data-quality-now", &now);
        }
    }

    /// The page around the game chooses how things are drawn through its
    /// attribute `data-view`: `material`, `solid` or `wire`. Its attribute
    /// `data-mouse-fix` turns the fix for mouse jumps `on` or `off`.
    /// `data-mood` names a look and `data-sky` a ready-made sky. Any other
    /// name leaves the game its own.
    #[cfg(target_arch = "wasm32")]
    fn follow_page_view(&mut self) {
        use crate::render::{LookPreset, SkyPreset, ViewMode};
        let page = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.document_element());
        let fix = page
            .as_ref()
            .and_then(|page| page.get_attribute("data-mouse-fix"));
        if let Some(fix) = fix {
            self.app.world.resource_mut::<Input>().fix_mouse_jumps = fix != "off";
        }
        let read = |name: &str| page.as_ref().and_then(|page| page.get_attribute(name));
        let look = read("data-mood").and_then(|name| LookPreset::from_name(&name));
        let sky = read("data-sky").and_then(|name| SkyPreset::from_name(&name));
        self.mood.follow(&mut self.app.world, look, sky);
        let wanted = page.and_then(|page| page.get_attribute("data-view"));
        if wanted == self.page_view {
            return;
        }
        if let Some(mode) = wanted.as_deref().and_then(ViewMode::from_name) {
            self.app.world.insert_resource(mode);
        }
        self.page_view = wanted;
    }

    /// Tells the page around the game what a picture takes to draw, in its
    /// attribute `data-stats`: draw calls, triangles of what is in view, and
    /// triangles of everything in the scene, in view or not. Twice a second, so that a page that shows it costs the game
    /// nothing worth naming.
    #[cfg(target_arch = "wasm32")]
    fn share_stats(&mut self) {
        use crate::render::{all_triangles, FrameStats};
        if self.stats_shared.elapsed().as_secs_f32() < 0.5 {
            return;
        }
        self.stats_shared = Instant::now();
        let page = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.document_element());
        let Some(page) = page else {
            return;
        };
        let world = &mut self.app.world;
        // Nothing was drawn yet while the page has no size.
        let Some(stats) = world.get_resource::<FrameStats>().copied() else {
            return;
        };
        let text = format!("{} {} {}", stats.draws, stats.in_view, all_triangles(world));
        let _ = page.set_attribute("data-stats", &text);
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
        {
            self.check_browser_lock();
            self.follow_page_view();
            self.share_stats();
        }
        let Some(window) = &self.window else {
            return;
        };
        #[cfg(not(target_arch = "wasm32"))]
        self.writing.follow(window, self.app.world.resource());
        #[cfg(target_arch = "wasm32")]
        self.app
            .world
            .resource_scope(|world, mut input: bevy_ecs::prelude::Mut<Input>| {
                let writing = world.resource::<crate::writing::Writing>();
                self.writing.follow(window, writing, &mut input);
            });
        let state = &mut *self.app.world.resource_mut::<WindowState>();
        // The player leaves it with Escape in a browser, and its page can fill the
        // screen itself.
        #[cfg(target_arch = "wasm32")]
        if let Some(full) = self.browser_screen.news() {
            (state.fullscreen, self.applied_fullscreen) = (full, full);
        }
        state.fullscreen = self.screen_keys.turn(state.fullscreen);
        if state.fullscreen != self.applied_fullscreen {
            self.applied_fullscreen = state.fullscreen;
            #[cfg(target_arch = "wasm32")]
            self.browser_screen.set(state.fullscreen);
            #[cfg(not(target_arch = "wasm32"))]
            window.set_fullscreen(state.fullscreen.then_some(Fullscreen::Borderless(None)));
        }
        let lock = state.cursor_locked && state.focused;
        if lock != self.applied_lock {
            self.applied_lock = lock;
            #[cfg(target_arch = "wasm32")]
            if lock {
                self.browser_lock.requested = Instant::now();
            }
            set_cursor_lock(window, lock);
        }
        #[cfg(target_arch = "wasm32")]
        let lock = lock && self.browser_lock.held;
        self.app.world.resource_mut::<WindowState>().cursor_held = lock;
    }

    /// How many pictures a second the game wants now. 0 is no limit.
    fn rate(&self) -> f32 {
        let state = self.app.world.resource::<WindowState>();
        let in_front = state.focused || cfg!(target_arch = "wasm32");
        let time = self.app.world.resource::<Time>();
        let most = self.app.world.resource::<FrameRate>().now(in_front, time) as f32;
        even_rate(most, self.display())
    }

    /// How many pictures a second the display shows, if that is known and pictures wait for it.
    fn display(&self) -> Option<f32> {
        #[cfg(target_arch = "wasm32")]
        return self.beat.rate();
        #[cfg(not(target_arch = "wasm32"))]
        self.refresh_rate
            .filter(|_| !self.app.world.resource::<FrameRate>().free)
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
        // The last picture has to be done by now.
        if let Some((renderer, surface)) = self.graphics.get() {
            let world = &mut self.app.world;
            surface.set_free(world.resource::<FrameRate>().free);
            let ready = surface.begin(renderer, world, (width, height));
            if self.comeback.is_away() && !renderer.is_waiting() && !renderer.is_lost() {
                self.comeback.is_back();
                log::info!("the graphics card is back");
                #[cfg(target_arch = "wasm32")]
                tell_page("data-lost", "no");
            }
            #[cfg(target_arch = "wasm32")]
            let waits = renderer.is_waiting();
            if let Some(ready) = ready {
                self.graphics.finish(ready);
            }
            // The page takes its loading picture away when the graphics card is
            // done with the first one.
            #[cfg(target_arch = "wasm32")]
            if !waits && !std::mem::replace(&mut self.drew, true) {
                let done = || tell_page("data-drawn", "yes");
                if let Some((renderer, _)) = self.graphics.get() {
                    renderer.queue().on_submitted_work_done(done);
                }
            }
        }
    }

    /// Asks for the graphics card. The answer comes to `starting`.
    fn open(&mut self, window: Arc<Window>) {
        self.asked = true;
        let starting = self.starting.clone();
        let opening = WindowSurface::open(window, false);
        let start = async move {
            let result = opening.await;
            *starting.borrow_mut() = Some(result);
        };
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(start);
        #[cfg(not(target_arch = "wasm32"))]
        pollster::block_on(start);
    }

    /// Whether there is nothing to draw with. If the graphics card was taken away,
    /// this asks for it again, and the game stands still until it is back.
    fn is_without_graphics(&mut self) -> bool {
        #[cfg(target_arch = "wasm32")]
        let (is_out, went) = match &self.webgl {
            Some(webgl) => (webgl.is_lost(), webgl.went()),
            None => (false, false),
        };
        #[cfg(not(target_arch = "wasm32"))]
        let (is_out, went) = (false, false);
        if let Some(is_lost) = self.graphics.is_lost() {
            if !is_out && !went && !is_lost {
                return false;
            }
            // A window can only have one surface at a time.
            self.graphics.clear();
            self.comeback.lost(Instant::now());
            #[cfg(target_arch = "wasm32")]
            tell_page("data-lost", "back");
        }
        if self.asked || !self.comeback.is_away() {
            return true;
        }
        match self.comeback.step(Instant::now()) {
            // The browser gives it back when it wants to.
            Step::Try if is_out => {}
            Step::Try => {
                if let Some(window) = self.window.clone() {
                    self.open(window);
                }
            }
            Step::Wait => {
                // Nothing waits for the display now.
                #[cfg(not(target_arch = "wasm32"))]
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Step::GiveUp => {
                log::error!("the graphics card does not come back");
                #[cfg(target_arch = "wasm32")]
                tell_page("data-lost", "yes");
                #[cfg(not(target_arch = "wasm32"))]
                {
                    crate::starting::failed(
                        "The graphics card stopped and did not come back. A newer driver may help.",
                    );
                    self.done = true;
                }
            }
        }
        true
    }

    fn frame(&mut self) {
        let answer = self.starting.take();
        self.asked &= answer.is_none();
        match answer {
            #[cfg_attr(not(target_arch = "wasm32"), allow(unused_mut))]
            Some(Ok(mut graphics)) => {
                #[cfg(target_arch = "wasm32")]
                if let Some(canvas) = self.window.as_ref().and_then(|window| {
                    use winit::platform::web::WindowExtWebSys;
                    window.canvas()
                }) {
                    if self.webgl.is_none() {
                        self.webgl = crate::comeback::WebGl::of(&canvas);
                    }
                    graphics.0.make_programs_aside(&canvas);
                }
                #[cfg(target_arch = "wasm32")]
                tell_page("data-graphics", &graphics.0.device().adapter_info().name);
                let backend = graphics.0.device().adapter_info().backend;
                let mut choice = self.app.world.resource_mut::<GraphicsChoice>();
                choice.opened(backend);
                self.graphics.set(graphics);
                self.last_frame = Instant::now();
            }
            Some(Err(error)) if self.comeback.is_away() => {
                log::warn!("the graphics card is not back yet: {error}");
            }
            Some(Err(error)) => {
                log::error!("could not start graphics: {error}");
                #[cfg(not(target_arch = "wasm32"))]
                crate::starting::failed(&format!("could not start graphics: {error}"));
                #[cfg(target_arch = "wasm32")]
                tell_page("data-failed", &format!("no graphics: {error}"));
                self.done = true;
            }
            None => {}
        }
        if self.is_without_graphics() {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        self.beat.turn(Instant::now());
        let rate = self.rate();
        #[cfg(target_arch = "wasm32")]
        if let Some(left) = self.pacer.wait(Instant::now(), rate, None) {
            // The browser comes by as often as its display shows pictures, and
            // never exactly on time.
            let turn = 1.0
                / self
                    .display()
                    .unwrap_or(SLOWEST_DISPLAY)
                    .max(SLOWEST_DISPLAY);
            if left.as_secs_f32() > ALMOST * turn {
                return;
            }
        }
        #[cfg(target_arch = "wasm32")]
        self.pacer.drawn(Instant::now(), rate);
        #[cfg(not(target_arch = "wasm32"))]
        match self.display().is_some_and(|display| display > rate + 1.0) {
            true => self.pacer.drawn_with_display(Instant::now()),
            false => self.pacer.drawn(Instant::now(), rate),
        }
        self.gamepads
            .poll(&mut self.app.world.resource_mut::<Input>());
        let now = Instant::now();
        let delta = now.duration_since(self.last_frame).as_secs_f32();
        self.last_frame = now;
        let shown = if rate > 0.0 {
            Some(rate)
        } else {
            self.display()
        };
        let delta = self.steady.step(delta, shown);
        // Before the game runs, so that what it reads from a saved game when it
        // starts comes after what the page starts with.
        #[cfg(target_arch = "wasm32")]
        {
            self.share_style();
            self.follow_page_quality();
        }
        // The game waits for the browser too, or things would happen in it before
        // anyone sees them.
        #[cfg(not(target_arch = "wasm32"))]
        let waits = false;
        #[cfg(target_arch = "wasm32")]
        let waits = (!self.drew || self.comeback.is_away())
            && self
                .graphics
                .get()
                .is_some_and(|(renderer, _)| renderer.is_waiting());
        if !waits {
            self.app.tick(delta);
        }
        self.draw();
        self.apply_window_state();
        self.done |= self.app.should_exit();
        self.keep_graphics_choice();
    }

    /// A game may ask for another graphics library, and to start again with it.
    fn keep_graphics_choice(&mut self) {
        let mut choice = self.app.world.resource_mut::<GraphicsChoice>();
        choice.keep();
        if !std::mem::take(&mut choice.restart) {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(window) = web_sys::window() {
            let _ = window.location().reload();
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            crate::starting::start_again_after_this();
            self.done = true;
        }
    }

    /// How long there is until the next picture. `None` once it is time for it, which is
    /// when the display begins a turn.
    #[cfg(not(target_arch = "wasm32"))]
    fn wait_for_turn(&self) -> Option<std::time::Duration> {
        let now = Instant::now();
        let rate = self.rate();
        let left = match self.display() {
            Some(display) => self.pacer.wait_before_turn(now, rate, display),
            None => self.pacer.wait(now, rate, None),
        };
        // Without a limit, drawing itself waits for the display.
        let waits = |display: f32| rate > 0.0 && display > rate + 1.0;
        if left.is_none() && self.display().is_some_and(waits) {
            wait_for_display();
        }
        left
    }

    /// The window is there.
    fn opened(&mut self, window: Arc<Window>) {
        let size = window.inner_size();
        let mut state = self.app.world.resource_mut::<WindowState>();
        state.width = size.width;
        state.height = size.height;
        state.scale_factor = window.scale_factor() as f32;
        // It opened that way. A browser waits for a click or a key first.
        #[cfg(not(target_arch = "wasm32"))]
        if self.app.world.resource::<WindowConfig>().fullscreen {
            self.app.world.resource_mut::<WindowState>().fullscreen = true;
            self.applied_fullscreen = true;
        }
        self.open(window.clone());
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.refresh_rate = refresh_rate(&window);
            // One that starts behind others never hears that it is not in front.
            let state = &mut self.app.world.resource_mut::<WindowState>();
            state.focused = window.has_focus();
        }
        self.window = Some(window);
        self.last_frame = Instant::now();
    }

    /// Whether a key was only for the window. The game hears F11 as well, because
    /// it may have its own way with it, but its menu should not hear Alt+Enter.
    fn is_screen_key(&mut self, event: &WindowEvent) -> bool {
        let world = &self.app.world;
        let WindowEvent::KeyboardInput { event, .. } = event else {
            return false;
        };
        if !event.state.is_pressed() || !world.resource::<WindowConfig>().fullscreen_keys {
            return false;
        }
        let input = world.resource::<Input>();
        let alt = input.key(KeyCode::AltLeft) || input.key(KeyCode::AltRight);
        let with_alt = alt && event.physical_key == KeyCode::Enter;
        if (with_alt || event.physical_key == KeyCode::F11) && !event.repeat {
            self.screen_keys.was = Some(world.resource::<WindowState>().fullscreen);
        }
        with_alt
    }

    fn window_said(&mut self, event: WindowEvent) {
        #[cfg(target_arch = "wasm32")]
        self.browser_screen.hear(&event);
        if self.is_screen_key(&event) {
            return;
        }
        let world = &mut self.app.world;
        world.resource_mut::<Input>().window_event(&event);
        match event {
            WindowEvent::CloseRequested => self.done = true,
            WindowEvent::RedrawRequested => self.frame(),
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
            }
            #[cfg(not(target_arch = "wasm32"))]
            WindowEvent::Moved(_) => {
                self.refresh_rate = self.window.as_deref().and_then(refresh_rate);
            }
            _ => {}
        }
    }

    fn device_said(&mut self, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = event {
            let moved = Vec2::new(delta.0 as f32, delta.1 as f32);
            if cfg!(target_arch = "wasm32") {
                let scale = self.app.world.resource::<WindowState>().scale_factor;
                let mut input = self.app.world.resource_mut::<Input>();
                input.move_in_browser(moved, scale);
            } else {
                self.app.world.resource_mut::<Input>().mouse_delta += moved;
            }
        }
    }
}

/// The window as the game wants it.
fn attributes(config: &WindowConfig) -> WindowAttributes {
    let attributes = Window::default_attributes().with_title(config.title.clone());
    // In a browser, the page decides the size.
    #[cfg(target_arch = "wasm32")]
    let attributes = {
        use winit::platform::web::WindowAttributesExtWebSys;
        attributes.with_append(true)
    };
    #[cfg(not(target_arch = "wasm32"))]
    let attributes = attributes
        .with_inner_size(winit::dpi::LogicalSize::new(config.width, config.height))
        .with_fullscreen(config.fullscreen.then_some(Fullscreen::Borderless(None)));
    // The icon of the program's file, if it has one.
    #[cfg(windows)]
    let attributes = {
        use winit::platform::windows::{IconExtWindows, WindowAttributesExtWindows};
        let icon = |size: u32| {
            let size = winit::dpi::PhysicalSize::new(size, size);
            winit::window::Icon::from_resource(1, Some(size)).ok()
        };
        attributes
            .with_window_icon(icon(32))
            .with_taskbar_icon(icon(64))
    };
    attributes
}

#[cfg(target_os = "linux")]
impl front::Front for Runner {
    fn opened(&mut self, window: Result<Arc<Window>, String>) {
        match window {
            Ok(window) => self.opened(window),
            Err(error) => {
                log::error!("could not open the window: {error}");
                self.done = true;
            }
        }
    }

    fn window_said(&mut self, event: WindowEvent) {
        // The game draws by its own clock.
        if event != WindowEvent::RedrawRequested {
            self.window_said(event);
        }
    }

    fn device_said(&mut self, event: DeviceEvent) {
        self.device_said(event);
    }

    fn step(&mut self) -> front::Next {
        if self.done {
            return front::Next::End;
        }
        if let Some(left) = self.wait_for_turn() {
            return front::Next::After(left);
        }
        self.frame();
        front::Next::AtOnce
    }

    fn close(&mut self) {
        self.graphics.clear();
        self.window = None;
    }
}

#[cfg(not(target_os = "linux"))]
impl ApplicationHandler for Runner {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        match event_loop.create_window(attributes(self.app.world.resource())) {
            Ok(window) => self.opened(Arc::new(window)),
            Err(error) => {
                log::error!("could not open the window: {error}");
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        self.window_said(event);
        if self.done {
            event_loop.exit();
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        self.device_said(event);
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(left) = self.wait_for_turn() {
                _event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + left));
                return;
            }
            _event_loop.set_control_flow(ControlFlow::Poll);
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_turns_the_screen_once_even_if_the_game_does_it_too() {
        let mut keys = ScreenKeys::default();
        assert!(!keys.turn(false));
        keys.was = Some(false);
        assert!(keys.turn(false));
        assert!(keys.turn(true));
        // The game heard the key and did it already.
        keys.was = Some(true);
        assert!(!keys.turn(false));
        assert!(!keys.turn(false));
    }
}
