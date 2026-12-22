//! Runs the editor without a window, driven by made-up input. Used to look at
//! it and to test it.

use std::path::Path;

use egui::{vec2, Event, Pos2, RawInput, Rect};
use real_engine::app::App;
use real_engine::render::Renderer;

use crate::editor::{style, Editor};
use crate::gizmo::Tool;
use crate::panels::find_by_name;
use crate::screen::Screen;
use crate::workspace::{Action, Workspace};

const SIZE: (u32, u32) = (1600, 900);
const STEP: f32 = 1.0 / 60.0;

pub struct Robot {
    pub editor: Editor,
    context: egui::Context,
    screen: Option<(Renderer, Screen)>,
    time: f64,
    pointer: Pos2,
}

impl Robot {
    pub fn new(setup: fn(&mut App), renderer: Option<Renderer>) -> Self {
        let context = egui::Context::default();
        style(&context);
        Self {
            editor: Editor::new(setup, true),
            context,
            screen: renderer.map(|renderer| {
                let screen = Screen::new(&renderer);
                (renderer, screen)
            }),
            time: 0.0,
            pointer: Pos2::ZERO,
        }
    }

    pub fn workspace(&mut self) -> &mut Workspace {
        self.editor.workspace.as_mut().expect("a project is open")
    }

    /// Runs one frame. Returns the picture if `target` is given.
    fn frame(&mut self, events: Vec<Event>, target: Option<&wgpu::TextureView>) {
        self.time += STEP as f64;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                vec2(SIZE.0 as f32, SIZE.1 as f32),
            )),
            time: Some(self.time),
            events,
            focused: true,
            ..Default::default()
        };
        if let Some((_, screen)) = &self.screen {
            screen.connect(&mut self.editor);
        }
        let editor = &mut self.editor;
        let mut output = self.context.run_ui(input, |ui| editor.ui(ui, STEP));
        let Some((renderer, screen)) = &mut self.screen else {
            output.textures_delta.clear();
            return;
        };
        screen.update(renderer, &output.textures_delta);
        if let Some(target) = target {
            let shapes = self
                .context
                .tessellate(output.shapes, output.pixels_per_point);
            let editor = &mut self.editor;
            screen.draw(
                renderer,
                editor,
                &shapes,
                output.pixels_per_point,
                target,
                SIZE,
            );
        }
        screen.free(output.textures_delta);
    }

    pub fn wait(&mut self, frames: u32) {
        for _ in 0..frames {
            self.frame(Vec::new(), None);
        }
    }
}

impl Robot {
    pub fn point(&mut self, at: Pos2) {
        self.pointer = at;
        self.frame(vec![Event::PointerMoved(at)], None);
    }

    pub fn button(&mut self, pressed: bool) {
        let event = Event::PointerButton {
            pos: self.pointer,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame(vec![event], None);
    }

    pub fn click(&mut self, at: Pos2) {
        self.point(at);
        self.button(true);
        self.button(false);
        self.wait(1);
    }

    #[cfg(test)]
    pub fn drag(&mut self, from: Pos2, to: Pos2) {
        self.point(from);
        self.button(true);
        for step in 1..=8 {
            self.point(from + (to - from) * (step as f32 / 8.0));
        }
        self.button(false);
        self.wait(1);
    }
}

impl Robot {
    fn save_picture(&mut self, path: &Path) -> Result<(), String> {
        let (renderer, _) = self.screen.as_ref().ok_or("no graphics")?;
        let texture = renderer.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size: wgpu::Extent3d {
                width: SIZE.0,
                height: SIZE.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: renderer.format(),
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        self.frame(Vec::new(), Some(&texture.create_view(&Default::default())));
        let (renderer, _) = self.screen.as_ref().ok_or("no graphics")?;
        let picture = renderer.read(&texture)?;
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        }
        image::save_buffer(
            path,
            &picture.rgba,
            picture.width,
            picture.height,
            image::ColorType::Rgba8,
        )
        .map_err(|error| error.to_string())?;
        println!("saved {}", path.display());
        Ok(())
    }
}

/// Saves pictures of a small tour through the editor. Creates its projects
/// inside `folder`.
pub fn save(folder: &Path, setup: fn(&mut App)) -> Result<(), String> {
    let number = std::process::id();
    let renderer = pollster::block_on(Renderer::headless(false))?;
    let mut robot = Robot::new(setup, Some(renderer));
    robot.wait(3);
    robot.save_picture(&folder.join("1-start.png"))?;

    let project = folder.join(format!("project-{number}-3d"));
    robot.editor.create(&project, "Boxes", false);
    robot.wait(3);
    let ball = find_by_name(&robot.workspace().document, "Ball").ok_or("no ball")?;
    robot.workspace().select(ball, false);
    robot.wait(2);
    robot.save_picture(&folder.join("2-select.png"))?;

    robot.workspace().run(Action::Effect("fire", None));
    robot.workspace().tool = Tool::Rotate;
    robot.wait(90);
    robot.save_picture(&folder.join("3-fire.png"))?;

    let ground = find_by_name(&robot.workspace().document, "Ground").ok_or("no ground")?;
    robot.workspace().select(ground, false);
    robot.workspace().tool = Tool::Scale;
    robot.workspace().new_material(Some("snow and ice"));
    robot.wait(2);
    robot.save_picture(&folder.join("4-material.png"))?;

    let script = robot.workspace().new_script("jumper", Some(ball), false);
    let script = script.ok_or("no script")?;
    let text = "local Jumper = {\n\theight = 5, -- meters per second\n\tevery_seconds = 1.5,\n\tsound = \"jump\",\n}\n\
        function Jumper:start()\n\tself:every(self.every_seconds, function()\n\
        \t\tself.entity.velocity = vec(0, self.height, 0)\n\t\taudio.play(self.sound)\n\tend)\nend\n\
        return Jumper\n";
    robot.workspace().project.write(&script, text)?;
    robot.workspace().refresh();
    robot.workspace().select(ball, false);
    robot.wait(2);
    robot.save_picture(&folder.join("7-script.png"))?;

    robot.workspace().start();
    robot.wait(100);
    robot.save_picture(&folder.join("5-play.png"))?;

    robot.workspace().stop();
    robot.wait(2);
    robot.workspace().run(Action::Create("List", None));
    let list = robot.workspace().selection[0];
    for part in ["Text", "Icon", "Button", "Slider", "Bar"] {
        robot.workspace().run(Action::Create(part, Some(list)));
    }
    let button = find_by_name(&robot.workspace().document, "Button").ok_or("no button")?;
    robot.workspace().select(button, false);
    robot.wait(5);
    robot.save_picture(&folder.join("8-interface.png"))?;
    let icon = find_by_name(&robot.workspace().document, "Icon").ok_or("no icon")?;
    robot.workspace().select(icon, false);
    robot.wait(2);
    // Where the inspector shows the icon's name.
    robot.click(Pos2::new(1400.0, 387.0));
    robot.wait(5);
    robot.save_picture(&folder.join("9-icons.png"))?;

    let project = folder.join(format!("project-{number}-2d"));
    robot.editor.create(&project, "Flat", true);
    robot.wait(3);
    let camera = find_by_name(&robot.workspace().document, "Camera").ok_or("no camera")?;
    robot.workspace().select(camera, false);
    robot.wait(2);
    robot.save_picture(&folder.join("6-2d.png"))
}
