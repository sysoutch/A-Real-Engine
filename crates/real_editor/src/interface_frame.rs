//! The interface of the game in the scene view. It lies where players see it: in a frame as
//! large as what the game's camera shows, or for 3D scenes in one over the whole view.

use egui::{pos2, vec2, Align2, Pos2, Rect, Response, Stroke, StrokeKind, Ui};
use real_engine::prelude::*;
use real_engine::render::OverlayQuad;
use real_ui::UiElement;

use crate::camera::Screen;
use crate::document::Id;
use crate::interface::On;
use crate::theme::*;
use crate::workspace::Workspace;

/// How wide a game is for its height, before one was shown.
const USUAL: f32 = 16.0 / 9.0;
/// What a scene without a camera shows, in meters.
const HEIGHT: f32 = 10.0;
/// Room around the frame over a 3D scene, and above it for the tools.
const EDGE: f32 = 16.0;
const ABOVE: f32 = 52.0;
/// The interface is laid out for a screen about as large as its frame, so that letters are
/// sharp. Only for some sizes, or every step of zooming would need letters of its own.
const SIZES: [f32; 4] = [360.0, 720.0, 1080.0, 1440.0];
/// What an object can have and still show nothing in the world.
const UNSEEN: [&str; 9] = [
    "Transform",
    "Scripts",
    "Camera",
    "AudioListener",
    "AudioSource",
    "DirectionalLight",
    "PointLight",
    "Light2d",
    "HearsActions",
];

impl Workspace {
    /// Whether the scene view shows the interface. Without a choice of the user, it does in
    /// 2D, and where there is nothing else to see.
    pub fn shows_interface(&self) -> bool {
        self.interface_shown
            .unwrap_or_else(|| self.camera.two_d || self.is_only_interface())
    }

    pub fn has_interface(&self) -> bool {
        let mut ids = self.document.ids().iter();
        ids.any(|&id| self.is_interface(id))
    }

    fn is_only_interface(&self) -> bool {
        let is_unseen = |id: &Id| {
            self.document.get(*id).is_some_and(|node| {
                let mut names = node.components.keys();
                self.is_interface(*id)
                    || node.prefab.is_none() && names.all(|name| UNSEEN.contains(&name.as_str()))
            })
        };
        self.has_interface() && self.document.ids().iter().all(is_unseen)
    }

    /// Width by height of the window that the game has, or had last.
    pub fn game_aspect(&self) -> f32 {
        let size = self.game_rect.size();
        match size.min_elem() > 1.0 {
            true => size.x / size.y,
            false => USUAL,
        }
    }

    /// Where the interface is in a view of the scene. `None` if it does not show it.
    pub fn interface_frame(&mut self, view: Rect) -> Option<Rect> {
        if !self.has_interface() || !self.shows_interface() {
            return None;
        }
        let aspect = self.game_aspect();
        if !self.camera.two_d {
            let above = match self.has_low_tools(view) {
                true => ABOVE * 1.8,
                false => ABOVE,
            };
            let room = Rect::from_min_max(
                view.min + vec2(EDGE, above.min(view.height() * 0.4)),
                view.max - vec2(EDGE, EDGE).min(view.size() * 0.1),
            );
            let height = room.height().min(room.width() / aspect).max(1.0);
            let size = vec2(height * aspect, height);
            return Some(Rect::from_center_size(room.center(), size));
        }
        let screen = self.camera.screen(view);
        let world = &mut self.shown().app.world;
        let mut cameras = world.query::<(&Camera, &GlobalTransform)>();
        let first = cameras.iter(world).min_by_key(|(camera, _)| camera.order);
        let (middle, height) = first.map_or((Vec2::ZERO, HEIGHT), |(camera, place)| {
            let place = place.translation();
            let height = match camera.projection {
                Projection::Orthographic { height, .. } => height,
                // What it sees of the flat world.
                Projection::Perspective { fov_y, .. } => {
                    2.0 * place.z.abs().max(0.1) * (fov_y * 0.5).tan()
                }
            };
            (place.truncate(), height)
        });
        let half = Vec2::new(height * aspect, height) * 0.5;
        let corner = |way: Vec2| screen.project((middle + half * way).extend(0.0));
        let (low, high) = (corner(Vec2::new(-1.0, 1.0))?, corner(Vec2::new(1.0, -1.0))?);
        Some(Rect::from_min_max(low, high))
    }

    /// How large the screen is that the interface is laid out for, in pixels.
    pub fn interface_size(&mut self, pixels: f32) -> (u32, u32) {
        let game = self.game_rect.size() * pixels;
        let is_game_shown = self.play.is_some() || self.views[1].size.0 > 0;
        if is_game_shown && game.min_elem() >= 1.0 {
            return (game.x.round() as u32, game.y.round() as u32);
        }
        let aspect = self.game_aspect();
        let frame = self.interface_frame(self.view_rect);
        let wanted = frame.map_or(0.0, |frame| frame.size().min_elem() * pixels);
        let fits = SIZES.into_iter().find(|size| *size >= wanted);
        let least = fits.unwrap_or(SIZES[SIZES.len() - 1]);
        let height = least / aspect.min(1.0);
        ((height * aspect).round() as u32, height.round() as u32)
    }

    /// The interface as the scene view draws it into a picture of this size.
    pub(crate) fn interface_quads(&mut self, size: (u32, u32)) -> Vec<OverlayQuad> {
        let view = Rect::from_min_size(Pos2::ZERO, vec2(size.0 as f32, size.1 as f32));
        let Some(frame) = self.interface_frame(view) else {
            return Vec::new();
        };
        let world = &self.shown().app.world;
        let window = world.resource::<WindowState>();
        let scale = frame.width() / (window.width as f32).max(1.0);
        let corner = Vec2::new(frame.min.x, frame.min.y);
        let least = Vec4::new(corner.x, corner.y, f32::MIN, f32::MIN);
        let most = Vec4::new(f32::MAX, f32::MAX, frame.max.x, frame.max.y);
        let quads = world.resource::<Overlay>().0.iter();
        let moved = quads.map(|quad| OverlayQuad {
            min: corner + quad.min * scale,
            size: quad.size * scale,
            corner: quad.corner * scale,
            border: quad.border * scale,
            soft: quad.soft * scale,
            clip: {
                // Players see nothing beyond their screen.
                let own = quad.clip * scale + corner.extend(corner.x).extend(corner.y);
                own.max(least).min(most)
            },
            ..*quad
        });
        moved.collect()
    }

    /// Lets the user select and move the interface in the scene view. Returns whether the
    /// mouse is busy with it, so that it does nothing to the world behind.
    pub(crate) fn interface_in_scene(
        &mut self,
        ui: &Ui,
        response: &Response,
        frame: Rect,
        screen: &Screen,
        on_handle: impl Fn(&Self, Pos2) -> bool,
    ) -> bool {
        let on = self.on_frame(frame, screen.rect);
        let from = match response.clicked() {
            true => response.interact_pointer_pos(),
            false => ui.input(|input| input.pointer.press_origin()),
        };
        let begins = response.clicked() || response.drag_started_by(egui::PointerButton::Primary);
        let begins = begins && from.is_some_and(|at| !on_handle(self, at));
        let found = from.filter(|_| begins);
        let found = found.and_then(|at| self.element_before(&on, at, screen));
        let busy = found.is_some() || self.element_drag.is_some();
        if busy {
            self.edit_interface(ui, response, &on);
        }
        busy
    }

    /// The part of the interface at a point of the scene view. One that fills the whole
    /// screen lets through to what is behind it in the world.
    pub(crate) fn element_before(&mut self, on: &On, at: Pos2, screen: &Screen) -> Option<Id> {
        let id = self.element_at(on.place(at))?;
        let element = self.element(id).unwrap_or_default();
        let fills = |element: &UiElement| element.fill == Vec2::ONE;
        let live = match &mut self.play {
            Some(play) => &mut play.live,
            None => &mut self.live,
        };
        let is_behind = fills(&element) && self.picker.pick(live, screen, at).is_some();
        (!is_behind).then_some(id)
    }

    /// How the interface lies in a frame of a view.
    pub(crate) fn on_frame(&mut self, frame: Rect, clip: Rect) -> On {
        let window = self.shown().app.world.resource::<WindowState>();
        let pixels = window.width as f32 / frame.width().max(0.01);
        On {
            rect: frame,
            clip,
            pixels,
        }
    }

    /// The edge of the players' screen, and what is selected on it.
    pub(crate) fn draw_interface_frame(&mut self, ui: &Ui, frame: Rect, view: Rect) {
        let painter = ui.painter_at(view);
        let color = if self.camera.two_d { WEAK } else { TEXT };
        let line = Stroke::new(1.0, color.gamma_multiply(0.7));
        painter.rect_stroke(frame, 0.0, line, StrokeKind::Outside);
        let name = pos2(frame.left() + 2.0, frame.bottom() + 5.0);
        // Over a 3D scene it could not be read.
        if self.camera.two_d && frame.width() > 120.0 {
            let words = "Interface, as players see it";
            painter.text(name, Align2::LEFT_TOP, words, medium(11.0), WEAK);
        }
        let on = self.on_frame(frame, view);
        self.outline_interface(ui, &on);
    }

    /// Where a part of the interface is in the world, for the camera to look at in 2D.
    pub(crate) fn element_in_world(&mut self, id: Id) -> Option<(Vec3, f32)> {
        if !self.camera.two_d || self.view_rect.height() < 1.0 {
            return None;
        }
        let view = self.view_rect;
        let frame = self.interface_frame(view)?;
        let on = self.on_frame(frame, view);
        let area = self.element_area(id)?;
        let shown = on.shown(&area);
        let ray = self.camera.screen(view).ray(shown.center());
        let middle = ray.plane(Vec3::ZERO, Vec3::Z)?;
        let meters = self.camera.camera_height() / view.height();
        Some((middle, shown.size().max_elem() * 0.5 * meters))
    }
}
