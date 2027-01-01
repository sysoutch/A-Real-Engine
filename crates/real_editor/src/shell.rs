//! The editor's window.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use real_engine::app::App;
#[cfg(target_os = "linux")]
use real_engine::front;
use real_engine::input::Input;
use real_engine::pace::{even_rate, wait_for_display, Pacer, Steady};
use real_engine::prelude::{FrameRate, Time, Vec2};
use real_engine::render::{Renderer, WindowSurface};
use real_engine::{refresh_rate, set_cursor_lock, Comeback, Gamepads, Step};
use winit::event::{DeviceEvent, ElementState, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowAttributes};
#[cfg(not(target_os = "linux"))]
use winit::{
    application::ApplicationHandler,
    event::DeviceId,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::WindowId,
};

use crate::alone::Room;
use crate::assistant::{self, Assistant};
use crate::editor::Editor;
use crate::screen::{Images, Screen};
use crate::splash::{self, Splash};
use crate::theme::style;
use crate::workspace::Tab;

/// Frames that are drawn before the window shows: a picture is on the screen
/// some time after it was drawn.
const UNSEEN: u32 = 3;
/// So long after the last touch of mouse or keyboard, the editor draws as
/// often as the display shows pictures.
const AWAKE: Duration = Duration::from_millis(700);
/// Pictures a second while nobody touches anything, in a scene where something
/// moves, such as water, and in one where nothing does.
const MOVING: f32 = 30.0;
const STILL: f32 = 5.0;
/// While an assistant works in it.
const ASSISTED: f32 = 60.0;
/// While another window is in front.
const BEHIND: f32 = 4.0;
/// How often it looks whether an assistant asks for something.
const LISTEN: Duration = Duration::from_millis(25);
/// The longest step of time for what moves in a scene, after a rest.
const LONGEST_STEP: f32 = 0.1;

struct Graphics {
    window: Arc<Window>,
    card: Card,
    panels: egui_winit::State,
}

/// The graphics card, or what is left while it is away.
enum Card {
    Here(Box<Drawing>),
    Away(Images),
}

/// All that lives on the graphics card.
struct Drawing {
    renderer: Renderer,
    surface: WindowSurface,
    screen: Screen,
}

impl Drawing {
    fn open(window: &Arc<Window>) -> Result<(Renderer, WindowSurface), String> {
        pollster::block_on(WindowSurface::open(window.clone(), false))
    }
}

struct Shell {
    editor: Editor,
    /// Lets an assistant work in this editor. `None` if no door could be opened.
    assistant: Option<Assistant>,
    context: egui::Context,
    graphics: Option<Graphics>,
    comeback: Comeback,
    gamepads: Gamepads,
    last_frame: Instant,
    title: String,
    /// The color of the window's icon.
    hue: u16,
    locked: bool,
    /// The window covers the whole screen.
    full: bool,
    focused: bool,
    error: Option<String>,
    pacer: Pacer,
    steady: Steady,
    /// The cursor is held because the mouse turns the camera of the scene, which began here.
    turning: Option<winit::dpi::PhysicalPosition<f64>>,
    cursor: winit::dpi::PhysicalPosition<f64>,
    /// When mouse or keyboard were touched last.
    touched: Instant,
    /// When the interface wants to be drawn again by itself.
    wanted: Option<Instant>,
    /// Whether something in the scene moves.
    moves: bool,
    display: Option<f32>,
    /// The window is gone, but threads are still at work for the graphics card.
    closing: Option<Box<Drawing>>,
    /// The program ends.
    done: bool,
    /// Shows for so many more frames, until the window shows something.
    splash: Option<(Splash, u32)>,
}

pub fn run(setup: fn(&mut App), project: Option<&Path>, link: Option<&str>) -> Result<(), String> {
    let context = egui::Context::default();
    style(&context);
    let mut editor = Editor::new(setup, false);
    let splash = Splash::show(editor.hub.look_of_logo.hue);
    if let Some(folder) = project {
        editor.begin(folder, None);
    }
    if let Some(link) = link {
        editor.follow(link);
    }
    crate::hub::leave_address();
    let assistant = Assistant::open()
        .map_err(|problem| log::warn!("{problem}"))
        .ok();
    let mut shell = Shell {
        editor,
        assistant,
        context,
        graphics: None,
        comeback: Comeback::default(),
        gamepads: Gamepads::default(),
        last_frame: Instant::now(),
        title: String::new(),
        hue: crate::logo::GOLD,
        locked: false,
        full: false,
        focused: true,
        error: None,
        pacer: Pacer::default(),
        steady: Steady::default(),
        turning: None,
        cursor: Default::default(),
        touched: Instant::now(),
        wanted: None,
        moves: false,
        display: None,
        closing: None,
        done: false,
        splash: Some((splash, UNSEEN)),
    };
    #[cfg(target_os = "linux")]
    let ended = front::show(attributes(), &mut shell);
    #[cfg(not(target_os = "linux"))]
    let ended = EventLoop::new().and_then(|event_loop| {
        event_loop.set_control_flow(ControlFlow::Poll);
        event_loop.run_app(&mut shell)
    });
    ended.map_err(|error| error.to_string())?;
    shell.error.map_or(Ok(()), Err)
}

fn icon(size: u32, hue: u16) -> Option<winit::window::Icon> {
    let mut picture = crate::hub::logo_picture(size);
    crate::logo::dye(&mut picture, hue);
    winit::window::Icon::from_rgba(picture.into_raw(), size, size).ok()
}

/// The window as it opens.
fn attributes() -> WindowAttributes {
    let attributes = Window::default_attributes()
        .with_title("A Real Engine")
        .with_inner_size(winit::dpi::LogicalSize::new(1440.0, 860.0))
        .with_maximized(true)
        // Until there is something to see in it.
        .with_visible(false)
        .with_window_icon(icon(32, crate::logo::GOLD));
    // The bar of Windows shows a larger one.
    #[cfg(windows)]
    let attributes = {
        use winit::platform::windows::WindowAttributesExtWindows;
        attributes.with_taskbar_icon(icon(64, crate::logo::GOLD))
    };
    attributes
}

impl Shell {
    fn open(&self, window: Arc<Window>) -> Result<Graphics, String> {
        // It has to be on the screen to be drawn into, but not to be seen.
        splash::cloak(&window, true);
        window.set_visible(true);
        let (renderer, surface) =
            Drawing::open(&window).map_err(|error| format!("could not start graphics: {error}"))?;
        let panels = egui_winit::State::new(
            self.context.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            Some(renderer.device().limits().max_texture_dimension_2d as usize),
        );
        Ok(Graphics {
            window,
            card: Card::Here(Box::new(Drawing {
                screen: Screen::new(&renderer),
                renderer,
                surface,
            })),
            panels,
        })
    }

    /// Takes the picture for the hub as the scene was left.
    fn finish(&mut self) {
        let (Some(graphics), Some(workspace)) = (&mut self.graphics, &mut self.editor.workspace)
        else {
            return;
        };
        let Card::Here(drawing) = &mut graphics.card else {
            return;
        };
        // It would take long now, and the picture from before is still there.
        if drawing.screen.is_waiting {
            return;
        }
        if workspace.wants_last_portrait() {
            let Drawing {
                renderer, screen, ..
            } = &mut **drawing;
            screen.take_portrait(renderer, &mut self.editor);
        }
    }

    /// Ends the editor. The window goes first, because what threads make for the
    /// graphics card has to be finished before.
    fn leave(&mut self) {
        if self.done || self.closing.is_some() {
            return;
        }
        self.finish();
        if let Some(Graphics {
            card: Card::Here(drawing),
            ..
        }) = &mut self.graphics
        {
            if drawing.renderer.is_making() {
                let graphics = self.graphics.take();
                if let Some(Card::Here(drawing)) = graphics.map(|graphics| graphics.card) {
                    self.closing = Some(drawing);
                }
                return;
            }
        }
        self.done = true;
    }

    /// Whether the graphics card is away. Asks for it again then, and nothing in the
    /// editor moves until it is back.
    fn is_without_card(&mut self) -> bool {
        let Some(graphics) = &mut self.graphics else {
            return true;
        };
        if let Card::Here(drawing) = &graphics.card {
            if !drawing.renderer.is_lost() {
                return false;
            }
            if let Some(workspace) = &mut self.editor.workspace {
                workspace.lose_graphics();
            }
            let empty = Card::Away(Images::default());
            // Dropped here, because a window can only have one surface at a time.
            if let Card::Here(drawing) = std::mem::replace(&mut graphics.card, empty) {
                graphics.card = Card::Away(drawing.screen.into_images());
            }
            self.comeback.lost(Instant::now());
        }
        match self.comeback.step(Instant::now()) {
            Step::Wait => {}
            Step::Try => match Drawing::open(&graphics.window) {
                Ok((renderer, surface)) => {
                    if let Card::Away(images) = &mut graphics.card {
                        let images = std::mem::take(images);
                        graphics.card = Card::Here(Box::new(Drawing {
                            screen: Screen::again(&renderer, images),
                            renderer,
                            surface,
                        }));
                    }
                    self.comeback.is_back();
                    self.last_frame = Instant::now();
                    log::info!("the graphics card is back");
                    if let Some(workspace) = &mut self.editor.workspace {
                        workspace.say("The graphics card was gone for a moment. All is back.");
                    }
                    return false;
                }
                Err(error) => log::warn!("the graphics card is not back yet: {error}"),
            },
            Step::GiveUp => {
                log::error!("the graphics card does not come back");
                self.offer_restart();
                self.done = true;
            }
        }
        true
    }

    /// The editor cannot draw any more, so the system asks.
    fn offer_restart(&self) {
        let project = self.editor.workspace.as_ref();
        let project = project.map(|workspace| workspace.project.folder.clone());
        let kept = match &project {
            Some(_) => " What you did not save is kept: the project offers it when it opens.",
            None => "",
        };
        let question = format!(
            "The graphics card stopped and did not come back.{kept}\n\nStart the editor again?"
        );
        if !real_engine::ask("A Real Engine", &question) {
            return;
        }
        let started = std::env::current_exe()
            .and_then(|editor| std::process::Command::new(editor).args(project).spawn());
        if let Err(error) = started {
            log::error!("could not start the editor again: {error}");
        }
    }

    fn look_at_display(&mut self) {
        let window = self.graphics.as_ref().map(|graphics| &*graphics.window);
        self.display = window.and_then(refresh_rate);
    }

    /// How many pictures a second are worth drawing now. 0 is as many as the
    /// display shows.
    fn rate(&self) -> f32 {
        let now = Instant::now();
        let play = self.editor.workspace.as_ref();
        let play = play.and_then(|workspace| workspace.play.as_ref());
        if let Some(play) = play.filter(|play| !play.paused) {
            // As often as the finished game would.
            let limit = play.live.app.world.resource::<FrameRate>();
            let time = play.live.app.world.resource::<Time>();
            let most = limit.now(self.focused || assistant::is_watched(), time) as f32;
            return even_rate(most, self.display);
        }
        // A window behind others is still looked at while an assistant works
        // in it: the user types to the assistant and watches the editor.
        if assistant::is_watched() {
            return ASSISTED;
        }
        if self.editor.opening.is_some() {
            return ASSISTED;
        }
        if !self.focused {
            return BEHIND;
        }
        if now.duration_since(self.touched) < AWAKE {
            return 0.0;
        }
        match self.moves {
            true => MOVING,
            false => STILL,
        }
    }

    /// Whether a game plays that draws fewer pictures than the display shows. Each begins
    /// with a turn of the display then.
    fn waits_for_display(&self) -> bool {
        let playing = self.editor.workspace.as_ref();
        let playing = playing.is_some_and(|w| w.play.as_ref().is_some_and(|play| !play.paused));
        let rate = self.rate();
        playing && rate > 0.0 && self.display.is_some_and(|display| display > rate + 1.0)
    }

    /// How long nothing has to be drawn. `None` is no time at all.
    fn rest(&self) -> Option<Duration> {
        let now = Instant::now();
        let left = match self.display.filter(|_| self.waits_for_display()) {
            Some(display) => self.pacer.wait_before_turn(now, self.rate(), display)?,
            None => self.pacer.wait(now, self.rate(), self.display)?,
        };
        // Something in the interface moves, or a cursor blinks.
        let playing = self.editor.workspace.as_ref();
        let playing = playing.is_some_and(|w| w.play.as_ref().is_some_and(|play| !play.paused));
        let wanted = match (self.wanted, self.focused && !playing) {
            (Some(wanted), true) => wanted.saturating_duration_since(now),
            _ => left,
        };
        Some(left.min(wanted)).filter(|left| !left.is_zero())
    }

    /// Holds the cursor where it is while the mouse turns the camera of the scene, and
    /// gives it back at the same place.
    fn hold_cursor(&mut self) {
        let camera = self.editor.workspace.as_mut().map(|open| &mut open.camera);
        let camera = camera.map(|camera| {
            camera.settle();
            &*camera
        });
        if camera.is_some_and(|camera| camera.is_used()) {
            // Holding a key sends nothing after a while, but every picture counts.
            self.touched = Instant::now();
        }
        let turns = self.focused && !self.locked && camera.is_some_and(|camera| camera.turns());
        let Some(graphics) = &self.graphics else {
            return;
        };
        match (turns, self.turning) {
            (true, None) => {
                self.turning = Some(self.cursor);
                set_cursor_lock(&graphics.window, true);
            }
            (false, Some(place)) => {
                self.turning = None;
                if !self.locked {
                    set_cursor_lock(&graphics.window, false);
                }
                let _ = graphics.window.set_cursor_position(place);
            }
            _ => {}
        }
    }

    fn frame(&mut self) {
        if self.is_without_card() {
            return;
        }
        let rate = Some(self.rate())
            .filter(|rate| *rate > 0.0)
            .or(self.display);
        let Some(graphics) = &mut self.graphics else {
            return;
        };
        let Card::Here(drawing) = &mut graphics.card else {
            return;
        };
        let size = graphics.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        let now = Instant::now();
        let delta = now.duration_since(self.last_frame).as_secs_f32();
        self.last_frame = now;
        let delta = self.steady.step(delta, rate);
        let playing = self.editor.workspace.as_ref();
        let delta = match playing.is_some_and(|workspace| workspace.play.is_some()) {
            true => delta,
            false => delta.min(LONGEST_STEP),
        };

        if let Some(workspace) = &mut self.editor.workspace {
            if let Some(input) = workspace.input.listening() {
                self.gamepads.poll(input);
            } else if let Some(play) = &mut workspace.play {
                self.gamepads
                    .poll(&mut play.live.app.world.resource_mut::<Input>());
            }
        }
        drawing.screen.connect(&mut self.editor);
        let input = graphics.panels.take_egui_input(&graphics.window);
        let editor = &mut self.editor;
        let output = self.context.run_ui(input, |ui| editor.ui(ui, delta));
        graphics
            .panels
            .handle_platform_output(&graphics.window, output.platform_output);
        let again = output.viewport_output.get(&egui::ViewportId::ROOT);
        self.wanted = again.and_then(|output| now.checked_add(output.repaint_delay));
        let pixels = output.pixels_per_point;
        let shapes = self.context.tessellate(output.shapes, pixels);

        let Drawing {
            renderer,
            surface,
            screen,
        } = &mut **drawing;
        screen.update(renderer, &output.textures_delta);
        let size = (size.width, size.height);
        surface.draw(renderer, size, |renderer, target| {
            screen.draw(renderer, &mut self.editor, &shapes, pixels, target, size);
        });
        if let Some(assistant) = &mut self.assistant {
            assistant.take_pictures(renderer, screen, &mut self.editor, &shapes, pixels, size);
        }
        screen.take_portrait(renderer, &mut self.editor);
        screen.free(output.textures_delta);
        assistant::frame_drawn();
        if let Some((splash, frames)) = self.splash.take() {
            if frames == 0 {
                splash::cloak(&graphics.window, false);
            } else {
                self.splash = Some((splash, frames - 1));
            }
        }
        self.moves = self.editor.workspace.as_mut().is_some_and(|w| w.moves());
        self.moves |= screen.is_waiting;
        if let Some(opening) = &mut self.editor.opening {
            opening.waits = screen.is_waiting;
        }

        let title = self.editor.title();
        if title != self.title {
            graphics.window.set_title(&title);
            self.title = title;
        }
        // The window's icon has the color that the user gave the logo.
        let hue = self.editor.hub.look_of_logo.hue;
        if hue != self.hue {
            graphics.window.set_window_icon(icon(32, hue));
            #[cfg(windows)]
            {
                use winit::platform::windows::WindowExtWindows;
                graphics.window.set_taskbar_icon(icon(64, hue));
            }
            self.hue = hue;
        }
        let room = self.editor.workspace.as_ref().map(|open| open.alone.room);
        let full = room == Some(Room::Screen);
        if full != self.full {
            self.full = full;
            let whole = full.then_some(Fullscreen::Borderless(None));
            graphics.window.set_fullscreen(whole);
        }
        let lock = self.focused
            && self
                .editor
                .workspace
                .as_ref()
                .is_some_and(|workspace| workspace.holds_mouse());
        if lock != self.locked {
            self.locked = lock;
            set_cursor_lock(&graphics.window, lock);
        }
        self.hold_cursor();
        if self.editor.quit {
            self.leave();
        }
    }

    fn draw(&mut self) {
        match self.waits_for_display() {
            true => {
                wait_for_display();
                self.pacer.drawn_with_display(Instant::now());
            }
            false => self.pacer.drawn(Instant::now(), self.rate()),
        }
        self.frame();
    }

    fn opened(&mut self, window: Result<Arc<Window>, String>) {
        let graphics = window
            .map_err(|error| format!("could not open the window: {error}"))
            .and_then(|window| self.open(window));
        match graphics {
            Ok(graphics) => {
                // An editor that an assistant opened may start behind other
                // windows, and then never hears that it lost the focus.
                self.focused = graphics.window.has_focus();
                self.graphics = Some(graphics);
            }
            Err(error) => {
                self.error = Some(error);
                self.done = true;
            }
        }
        self.look_at_display();
        self.last_frame = Instant::now();
    }

    fn window_said(&mut self, event: WindowEvent) {
        if matches!(event, WindowEvent::RedrawRequested) {
            self.draw();
            return;
        }
        self.touched = Instant::now();
        // The camera reads the mouse itself, and the held cursor must not wander.
        if let WindowEvent::CursorMoved { position, .. } = &event {
            if self.turning.is_some() {
                return;
            }
            self.cursor = *position;
        }
        let Some(graphics) = &mut self.graphics else {
            return;
        };
        if let Some(workspace) = &mut self.editor.workspace {
            workspace.window_event(&event, self.context.pixels_per_point());
        }
        // While a game holds the mouse, the invisible cursor must not press
        // buttons of the editor. Releases still arrive, so nothing gets stuck.
        // The key that somebody chooses for an action must not do anything else.
        let is_key = matches!(event, WindowEvent::KeyboardInput { .. });
        let chooses = self.editor.workspace.as_mut();
        let chooses = is_key && chooses.is_some_and(|open| open.input.listening().is_some());
        let for_game = match &event {
            WindowEvent::KeyboardInput { event, .. } => event.state == ElementState::Pressed,
            WindowEvent::MouseInput { state, .. } => *state == ElementState::Pressed,
            WindowEvent::CursorMoved { .. } | WindowEvent::MouseWheel { .. } => true,
            _ => false,
        };
        if !(self.locked && for_game || chooses) {
            let _ = graphics.panels.on_window_event(&graphics.window, &event);
        }
        match event {
            WindowEvent::CloseRequested => self.editor.close(),
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                if let (true, Some(workspace)) = (focused, &mut self.editor.workspace) {
                    workspace.refresh();
                }
            }
            WindowEvent::Moved(_) => self.look_at_display(),
            // The panels do not hear keys while the game holds the mouse.
            WindowEvent::KeyboardInput { event, .. }
                if self.locked && event.state == ElementState::Pressed && !event.repeat =>
            {
                match (event.physical_key, &mut self.editor.workspace) {
                    (PhysicalKey::Code(KeyCode::Escape), Some(workspace)) => {
                        workspace.game_focus = false;
                    }
                    (PhysicalKey::Code(KeyCode::F11), Some(workspace)) => {
                        workspace.toggle_screen(Some(Tab::Game));
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn device_said(&mut self, event: DeviceEvent) {
        let DeviceEvent::MouseMotion { delta } = event else {
            return;
        };
        if let Some(workspace) = &mut self.editor.workspace {
            if self.turning.is_some() {
                let moved = Vec2::new(delta.0 as f32, delta.1 as f32);
                workspace.camera.mouse_moved(moved);
                self.touched = Instant::now();
            }
            if let (true, Some(play)) = (workspace.game_focus, &mut workspace.play) {
                let mut input = play.live.app.world.resource_mut::<Input>();
                input.mouse_delta += Vec2::new(delta.0 as f32, delta.1 as f32);
            }
        }
    }

    /// How long nothing has to be drawn. `None` is not at all.
    fn pause(&mut self) -> Option<Duration> {
        if let Some(drawing) = &mut self.closing {
            self.done = !drawing.renderer.is_making();
            return Some(Duration::from_millis(20));
        }
        // Here and not in a frame, so that it also happens while the window
        // is minimized and nothing is drawn.
        if let Some(assistant) = &mut self.assistant {
            assistant.work(&mut self.editor);
            let wanted = std::mem::take(&mut assistant.wants_front);
            if let (true, Some(graphics)) = (wanted, &self.graphics) {
                graphics.window.set_minimized(false);
                graphics.window.focus_window();
                self.touched = Instant::now();
            }
        }
        // An assistant can close a minimized editor, which draws no frame
        // that would notice.
        if self.editor.quit {
            self.leave();
            return None;
        }
        let Some(graphics) = &self.graphics else {
            return Some(LISTEN);
        };
        let size = graphics.window.inner_size();
        let hidden = size.width == 0 || size.height == 0;
        let rest = match hidden {
            true => Some(LISTEN),
            false => self.rest(),
        };
        rest.map(|rest| rest.min(LISTEN))
    }

    /// The clipboard uses the connection to Wayland, which closes with the
    /// event loop. Left until after that, it would crash.
    fn close(&mut self) {
        self.closing = None;
        self.graphics = None;
    }
}

#[cfg(target_os = "linux")]
impl front::Front for Shell {
    fn opened(&mut self, window: Result<Arc<Window>, String>) {
        self.opened(window);
    }

    fn window_said(&mut self, event: WindowEvent) {
        self.window_said(event);
    }

    fn device_said(&mut self, event: DeviceEvent) {
        self.device_said(event);
    }

    fn step(&mut self) -> front::Next {
        let pause = self.pause();
        if self.done {
            return front::Next::End;
        }
        if let Some(pause) = pause {
            return front::Next::After(pause);
        }
        self.draw();
        front::Next::AtOnce
    }

    fn close(&mut self) {
        self.close();
    }
}

#[cfg(not(target_os = "linux"))]
impl ApplicationHandler for Shell {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.graphics.is_none() {
            let window = event_loop.create_window(attributes());
            self.opened(window.map(Arc::new).map_err(|error| error.to_string()));
        }
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        self.window_said(event);
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        self.device_said(event);
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.close();
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let pause = self.pause();
        if self.done {
            event_loop.exit();
            return;
        }
        event_loop.set_control_flow(match pause {
            Some(pause) => ControlFlow::WaitUntil(Instant::now() + pause),
            None => ControlFlow::Poll,
        });
        if let (None, Some(graphics)) = (pause, &self.graphics) {
            graphics.window.request_redraw();
        }
    }
}
