//! The editor's window.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use real_engine::app::App;
use real_engine::input::Input;
use real_engine::prelude::Vec2;
use real_engine::render::{Renderer, WindowSurface};
use real_engine::{set_cursor_lock, Gamepads};
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use crate::assistant::{self, Assistant};
use crate::editor::Editor;
use crate::screen::Screen;
use crate::theme::style;

struct Graphics {
    window: Arc<Window>,
    renderer: Renderer,
    surface: WindowSurface,
    screen: Screen,
    panels: egui_winit::State,
}

struct Shell {
    editor: Editor,
    /// Lets an assistant work in this editor. `None` if no door could be opened.
    assistant: Option<Assistant>,
    context: egui::Context,
    graphics: Option<Graphics>,
    gamepads: Gamepads,
    last_frame: Instant,
    title: String,
    /// The color of the window's icon.
    hue: u16,
    locked: bool,
    focused: bool,
    error: Option<String>,
}

pub fn run(setup: fn(&mut App), project: Option<&Path>) -> Result<(), String> {
    let context = egui::Context::default();
    style(&context);
    let mut editor = Editor::new(setup, false);
    if let Some(folder) = project {
        editor.open(folder);
    }
    let assistant = Assistant::open()
        .map_err(|problem| log::warn!("{problem}"))
        .ok();
    let mut shell = Shell {
        editor,
        assistant,
        context,
        graphics: None,
        gamepads: Gamepads::default(),
        last_frame: Instant::now(),
        title: String::new(),
        hue: crate::logo::GOLD,
        locked: false,
        focused: true,
        error: None,
    };
    let event_loop = EventLoop::new().map_err(|error| error.to_string())?;
    event_loop.set_control_flow(ControlFlow::Poll);
    event_loop
        .run_app(&mut shell)
        .map_err(|error| error.to_string())?;
    shell.error.map_or(Ok(()), Err)
}

fn icon(size: u32, hue: u16) -> Option<winit::window::Icon> {
    let mut picture = crate::hub::logo_picture(size);
    crate::logo::dye(&mut picture, hue);
    winit::window::Icon::from_rgba(picture.into_raw(), size, size).ok()
}

impl Shell {
    fn open(&self, event_loop: &ActiveEventLoop) -> Result<Graphics, String> {
        let attributes = Window::default_attributes()
            .with_title("A Real Engine")
            .with_inner_size(winit::dpi::LogicalSize::new(1440.0, 860.0))
            .with_maximized(true)
            .with_window_icon(icon(32, crate::logo::GOLD));
        // The bar of Windows shows a larger one.
        #[cfg(windows)]
        let attributes = {
            use winit::platform::windows::WindowAttributesExtWindows;
            attributes.with_taskbar_icon(icon(64, crate::logo::GOLD))
        };
        let window = event_loop
            .create_window(attributes)
            .map_err(|error| format!("could not open the window: {error}"))?;
        let window = Arc::new(window);
        let (renderer, surface) = pollster::block_on(WindowSurface::open(window.clone(), false))
            .map_err(|error| format!("could not start graphics: {error}"))?;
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
            screen: Screen::new(&renderer),
            renderer,
            surface,
            panels,
        })
    }

    /// Takes the picture for the hub as the scene was left.
    fn finish(&mut self) {
        let (Some(graphics), Some(workspace)) = (&mut self.graphics, &mut self.editor.workspace)
        else {
            return;
        };
        if workspace.wants_last_portrait() {
            let Graphics {
                renderer, screen, ..
            } = graphics;
            screen.take_portrait(renderer, &mut self.editor);
        }
    }

    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        let Some(graphics) = &mut self.graphics else {
            return;
        };
        let size = graphics.window.inner_size();
        let playing = self
            .editor
            .workspace
            .as_ref()
            .is_some_and(|workspace| workspace.play.is_some());
        let hidden = size.width == 0 || size.height == 0;
        // A window behind others is still looked at while an assistant works
        // in it: the user types to the assistant and watches the editor.
        let unwatched = !self.focused && !playing && !assistant::is_watched();
        if hidden || unwatched {
            // Nobody is looking, so save power.
            std::thread::sleep(Duration::from_millis(60));
        }
        if size.width == 0 || size.height == 0 {
            return;
        }
        let now = Instant::now();
        let delta = now.duration_since(self.last_frame).as_secs_f32();
        self.last_frame = now;

        if let Some(play) = self.editor.workspace.as_mut().and_then(|w| w.play.as_mut()) {
            self.gamepads
                .poll(&mut play.live.app.world.resource_mut::<Input>());
        }
        graphics.screen.connect(&mut self.editor);
        let input = graphics.panels.take_egui_input(&graphics.window);
        let editor = &mut self.editor;
        let output = self.context.run_ui(input, |ui| editor.ui(ui, delta));
        graphics
            .panels
            .handle_platform_output(&graphics.window, output.platform_output);
        let pixels = output.pixels_per_point;
        let shapes = self.context.tessellate(output.shapes, pixels);

        let Graphics {
            renderer,
            surface,
            screen,
            ..
        } = graphics;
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
        if self.editor.quit {
            self.finish();
            event_loop.exit();
        }
    }
}

impl ApplicationHandler for Shell {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.graphics.is_some() {
            return;
        }
        match self.open(event_loop) {
            Ok(graphics) => {
                // An editor that an assistant opened may start behind other
                // windows, and then never hears that it lost the focus.
                self.focused = graphics.window.has_focus();
                self.graphics = Some(graphics);
            }
            Err(error) => {
                self.error = Some(error);
                event_loop.exit();
            }
        }
        self.last_frame = Instant::now();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if matches!(event, WindowEvent::RedrawRequested) {
            self.frame(event_loop);
            return;
        }
        let Some(graphics) = &mut self.graphics else {
            return;
        };
        if let Some(workspace) = &mut self.editor.workspace {
            workspace.window_event(&event, self.context.pixels_per_point());
        }
        // While a game holds the mouse, the invisible cursor must not press
        // buttons of the editor. Releases still arrive, so nothing gets stuck.
        let for_game = match &event {
            WindowEvent::KeyboardInput { event, .. } => event.state == ElementState::Pressed,
            WindowEvent::MouseInput { state, .. } => *state == ElementState::Pressed,
            WindowEvent::CursorMoved { .. } | WindowEvent::MouseWheel { .. } => true,
            _ => false,
        };
        if !(self.locked && for_game) {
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
            WindowEvent::KeyboardInput { event, .. }
                if self.locked
                    && event.state == ElementState::Pressed
                    && event.physical_key == PhysicalKey::Code(KeyCode::Escape) =>
            {
                if let Some(workspace) = &mut self.editor.workspace {
                    workspace.game_focus = false;
                }
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        let DeviceEvent::MouseMotion { delta } = event else {
            return;
        };
        if let Some(workspace) = &mut self.editor.workspace {
            if let (true, Some(play)) = (workspace.game_focus, &mut workspace.play) {
                let mut input = play.live.app.world.resource_mut::<Input>();
                input.mouse_delta += Vec2::new(delta.0 as f32, delta.1 as f32);
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // Here and not in a frame, so that it also happens while the window
        // is minimized and nothing is drawn.
        if let Some(assistant) = &mut self.assistant {
            assistant.work(&mut self.editor);
        }
        // An assistant can close a minimized editor, which draws no frame
        // that would notice.
        if self.editor.quit {
            self.finish();
            event_loop.exit();
        }
        if let Some(graphics) = &self.graphics {
            graphics.window.request_redraw();
        }
    }
}
