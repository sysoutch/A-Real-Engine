//! The tab with the scene, and the tools above it.

use super::{create_menu, DraggedAsset};
use crate::document::Id;
use crate::gizmo::{Setup, Tool};
use crate::icons;
use crate::inspector;
use crate::library::{DraggedEntry, Place};
use crate::overlay;
use crate::parts::DraggedPart;
use crate::theme::*;
use crate::widgets::{self, Tool as Button};
use crate::workspace::Workspace;
use egui::{vec2, Align2, Color32, PointerButton, Rect, RichText, Sense, Ui};
use real_engine::prelude::{Entity, GlobalTransform, Vec3};

impl Workspace {
    /// The buttons that float over the scene. Only icons, so that they cover
    /// little of it.
    fn scene_toolbar(&mut self, ui: &mut Ui, view: Rect) {
        const EDGE: f32 = 8.0;
        // The numbers of the steps are left out in a narrow view.
        let numbers = view.width() >= 620.0;
        let row = Rect::from_min_size(
            view.min + vec2(EDGE, EDGE),
            vec2((view.width() - EDGE * 2.0).max(0.0), widgets::SMALLER + 6.0),
        );
        let left = egui::Layout::left_to_right(egui::Align::Center);
        let left = egui::UiBuilder::new().max_rect(row).layout(left);
        let used = ui.scope_builder(left, |ui| {
            ui.set_clip_rect(view);
            widgets::floating(ui, "tools", |ui| {
                let tools = [
                    (Tool::Select, "Select (Q)"),
                    (Tool::Move, "Move (W)"),
                    (Tool::Rotate, "Rotate (E)"),
                    (Tool::Scale, "Scale (R)"),
                    (
                        Tool::Shape,
                        match self.camera.two_d {
                            true => "Paint tiles (T)",
                            false => "Shape ground: add, dig, smooth, flatten and paint (T)",
                        },
                    ),
                ];
                for (tool, hint) in tools {
                    let icon = match tool == Tool::Shape && self.camera.two_d {
                        true => icons::PAINT_BRUSH,
                        false => icons::of_tool(tool),
                    };
                    let button = Button::new(icon, hint);
                    let button = button.on(self.tool == tool).show(ui);
                    self.spots.push((format!("tool {tool:?}"), button.rect));
                    if button.clicked() {
                        self.tool = tool;
                    }
                }
            });
            let (icon, hint) = match self.local {
                true => (icons::CUBE_FOCUS, "Handles turn with the object"),
                false => (icons::GLOBE, "Handles point along the world"),
            };
            widgets::floating(ui, "space", |ui| {
                if Button::new(icon, hint).color(BLUE).show(ui).clicked() {
                    self.local = !self.local;
                }
            });
            ui.min_rect().right()
        });
        // Next to each other there is no room for all of them in a narrow view.
        let row = match self.has_low_tools(view) {
            true => row.translate(vec2(0.0, row.height() + 6.0)),
            false => row.with_min_x(used.inner + EDGE),
        };
        widgets::at_right(ui, "right tools", row, |ui| {
            ui.set_clip_rect(view);
            widgets::floating(ui, "snap", |ui| {
                let hint = "Move in steps. Holding Ctrl does the same.";
                let button = Button::new(icons::MAGNET, hint);
                self.snap.on ^= button.on(self.snap.on).show(ui).clicked();
                let text = match self.tool {
                    Tool::Rotate => format!("{}°", self.snap.degrees),
                    Tool::Scale => format!("{}", self.snap.scale),
                    _ => format!("{} m", self.snap.distance),
                };
                let button = Button::new("", "How large the steps are");
                let button = button.text(if numbers { &text } else { "" });
                button.menu(ui, |ui| self.snap_menu(ui));
            });
            widgets::floating(ui, "shown", |ui| {
                let button = Button::new(icons::GRID_FOUR, "Show the grid");
                self.grid ^= button.on(self.grid).show(ui).clicked();
                let hint = match self.walking.ground {
                    Some((ground, figure)) => format!(
                        "Where figures can walk: {ground:.0} m² for one that is {:.1} m wide",
                        figure.radius * 2.0
                    ),
                    None => "Show where figures with a NavAgent can walk".into(),
                };
                let button = Button::new(icons::PERSON_SIMPLE_HIKE, &hint);
                let button = button.on(self.walking.shown).show(ui);
                self.spots.push(("walkable".into(), button.rect));
                self.walking.shown ^= button.clicked();
                let hint = "Show how models move while editing";
                let button = Button::new(icons::PERSON_SIMPLE_RUN, hint);
                self.animate ^= button.on(self.animate).show(ui).clicked();
                if self.has_fakes() {
                    let shown = self.shows_fake_3d();
                    let hint = "Show the scene as fake 3D";
                    let button = Button::new(icons::CARDS, hint).on(shown).show(ui);
                    self.spots.push(("fake 3D".into(), button.rect));
                    if button.clicked() {
                        self.show_fake_3d(!shown);
                    }
                }
                if self.has_interface() {
                    let shown = self.shows_interface();
                    let hint = "Show the interface of the game";
                    let button = Button::new(icons::LAYOUT, hint).on(shown).show(ui);
                    self.spots.push(("interface".into(), button.rect));
                    if button.clicked() {
                        self.interface_shown = Some(!shown);
                    }
                }
                let button = Button::new("", "Look at a flat world from the front");
                let two_d = &mut self.camera.two_d;
                *two_d ^= button.text("2D").on(*two_d).show(ui).clicked();
            });
        });
    }

    /// Whether the tools at the right are in a row of their own.
    pub(crate) fn has_low_tools(&self, view: Rect) -> bool {
        const NARROW: f32 = 480.0;
        view.width() < NARROW
    }

    fn snap_menu(&mut self, ui: &mut Ui) {
        let snap = &mut self.snap;
        egui::Grid::new("steps").num_columns(3).show(ui, |ui| {
            for (tool, name, value, end) in [
                (Tool::Move, "Move", &mut snap.distance, " m"),
                (Tool::Rotate, "Rotate", &mut snap.degrees, "°"),
                (Tool::Scale, "Scale", &mut snap.scale, ""),
            ] {
                let icon = RichText::new(icons::of_tool(tool)).font(solid(16.0));
                ui.label(icon.color(WEAK));
                ui.label(name);
                let field = egui::DragValue::new(value).range(0.01..=180.0);
                ui.add(field.speed(0.05).suffix(end));
                ui.end_row();
            }
        });
    }

    pub(super) fn scene_tab(&mut self, ui: &mut Ui) {
        let rect = ui.available_rect_before_wrap();
        if rect.width() < 2.0 || rect.height() < 2.0 {
            return;
        }
        let response = ui.allocate_rect(rect, Sense::click_and_drag());
        if response.clicked() || response.drag_started() {
            self.game_focus = false;
        }
        let navigating = self.camera.navigate(ui, &response);
        let screen = self.camera.screen(rect);
        self.view_rect = rect;
        self.show_view(ui, 0, rect);
        let painter = ui.painter_at(rect);

        let editing = self.play.is_none();
        // The world is only updated after the panels, so use its last state.
        self.lines.clear();
        // Tiles have a grid of their own.
        let paints = editing && self.tool == Tool::Shape && self.camera.two_d;
        if self.grid && !(paints && !self.tilemaps().is_empty()) {
            self.lines = overlay::grid(&self.camera, &screen);
        }
        // Interfaces have no handles: they are pulled at any place.
        let selection = self.selection.iter().copied();
        let selection: Vec<Id> = selection.filter(|&id| !self.is_interface(id)).collect();
        let aspect = self.game_aspect();
        let live = match &mut self.play {
            Some(play) => &mut play.live,
            None => &mut self.live,
        };
        // The box around a level would be in the way of painting it.
        let boxed = match paints {
            true => &[],
            false => &self.selection[..],
        };
        overlay::selection(&mut self.picker, live, boxed, aspect, &mut self.lines);
        let chosen = selection.iter().filter_map(|&id| live.entity(id));
        let chosen: Vec<Entity> = chosen.collect();
        self.walking.lines(live, &chosen, editing, &mut self.lines);
        let icons: Vec<(Entity, Vec3)> = live
            .app
            .world
            .query::<(Entity, &GlobalTransform)>()
            .iter(&live.app.world)
            .map(|(entity, transform)| (entity, transform.translation()))
            .collect();
        for (entity, place) in icons {
            let Some(icon) = overlay::icon(&live.app.world, entity) else {
                continue;
            };
            let Some(at) = screen.project(place) else {
                continue;
            };
            painter.circle_filled(at, 16.0, Color32::from_black_alpha(135));
            painter.text(at, Align2::CENTER_CENTER, icon, solid(20.0), YELLOW);
        }

        let (pointer, origin, control, add) = ui.input(|input| {
            (
                input.pointer.latest_pos(),
                input.pointer.press_origin(),
                input.modifiers.command,
                input.modifiers.command || input.modifiers.shift,
            )
        });
        let mut snap = self.snap;
        snap.on ^= control;
        let setup = Setup {
            tool: self.tool,
            local: self.local,
            two_d: self.camera.two_d,
            snap,
            screen: &screen,
            selection: &selection,
            point: None,
        };
        let hover = response.hover_pos();
        let brushing = editing && self.brush_ground(ui, &response, &screen, navigating);
        let brushing =
            brushing || self.edit_path_points(ui, &response, &screen, &painter, navigating);
        let frame = self.interface_frame(rect);
        let brushing = brushing
            || frame.is_some_and(|frame| {
                let on_handle = |this: &Self, at| this.gizmo.is_over(&setup, &this.document, at);
                editing
                    && !navigating
                    && self.interface_in_scene(ui, &response, frame, &screen, on_handle)
            });
        // The arrows of a chosen point take the place of those of its object.
        let has_handles = editing && !self.path_points.has_arrows();
        if has_handles && !brushing {
            if response.drag_started_by(PointerButton::Primary) && !navigating {
                if let Some(origin) = origin {
                    self.gizmo.grab(&setup, &self.document, origin);
                }
            }
            if let (true, Some(pointer)) = (self.gizmo.is_active(), pointer) {
                self.gizmo.update(&setup, &mut self.document, pointer);
            }
            self.gizmo.draw(&setup, &self.document, &painter, hover);
            if !response.dragged_by(PointerButton::Primary) {
                self.gizmo.release();
            }
        }

        let clicked = response.clicked() && !brushing;
        if let (true, Some(at)) = (clicked, response.interact_pointer_pos()) {
            let on_handle = has_handles && self.gizmo.is_over(&setup, &self.document, at);
            if !on_handle {
                let live = match &mut self.play {
                    Some(play) => &mut play.live,
                    None => &mut self.live,
                };
                match self.picker.pick(live, &screen, at) {
                    Some(id) => self.select(id, add),
                    None if !add => {
                        self.selection.clear();
                        self.material = None;
                    }
                    None => {}
                }
            }
        }
        if editing {
            self.scene_menu(ui, &response, &screen, frame);
        }
        if let (Some(asset), Some(at)) = (
            crate::widgets::dropped::<DraggedAsset>(&response),
            response.hover_pos().or(pointer),
        ) {
            if editing {
                let (place, onto) = self.place_under(&screen, at);
                self.drop_asset(asset.0, &asset.1, place, onto);
            }
        }
        if let (Some(entry), Some(at)) = (
            crate::widgets::dropped::<DraggedEntry>(&response),
            response.hover_pos().or(pointer),
        ) {
            if editing {
                let (place, onto) = self.place_under(&screen, at);
                self.start_adding(&entry.0, Place::At(place, onto));
            }
        }
        if let (Some(part), Some(at), Some(frame)) = (
            crate::widgets::dropped::<DraggedPart>(&response),
            response.hover_pos().or(pointer),
            frame,
        ) {
            if editing {
                let on = self.on_frame(frame, rect);
                let onto = self.element_at(on.place(at));
                let at = self.dropped_at(frame, at);
                self.drop_part(part.0, at, onto);
            }
        }
        if let Some(frame) = frame {
            self.draw_interface_frame(ui, frame, rect);
        }
        if !self.camera.two_d {
            compass(&painter, rect, self.camera.transform());
        }
        self.scene_toolbar(ui, rect);
        let row = widgets::SMALLER + 6.0;
        let rows = if self.has_low_tools(rect) { 2.0 } else { 1.0 };
        self.brush_panel(ui, rect, rect.top() + 2.0 + (row + 6.0) * rows);
        self.prefab_frame(ui, rect);
    }

    /// Where something dropped at a point of the view lands, and on which object.
    fn place_under(
        &mut self,
        screen: &crate::camera::Screen,
        at: egui::Pos2,
    ) -> (Vec3, Option<Id>) {
        let onto = self.picker.pick(&mut self.live, screen, at);
        let ray = screen.ray(at);
        let normal = if self.camera.two_d { Vec3::Z } else { Vec3::Y };
        let ground = self.ground_at(&ray).map(|(_, place, _)| place);
        let plane = || ray.plane(Vec3::ZERO, normal);
        let place = ground
            .or_else(plane)
            .filter(|place| place.distance(screen.eye) < 200.0 || self.camera.two_d)
            .unwrap_or_else(|| self.camera.focus());
        (place, onto)
    }

    /// A click with the right button opens the menu of the object under the
    /// mouse. Pulling with it looks around instead.
    fn scene_menu(
        &mut self,
        ui: &Ui,
        response: &egui::Response,
        screen: &crate::camera::Screen,
        frame: Option<Rect>,
    ) {
        let key = egui::Id::unique("object of the scene menu");
        if let (true, Some(at)) = (
            response.secondary_clicked(),
            response.interact_pointer_pos(),
        ) {
            let on = frame.map(|frame| self.on_frame(frame, screen.rect));
            let element = on.and_then(|on| self.element_before(&on, at, screen));
            let under = element.or_else(|| self.picker.pick(&mut self.live, screen, at));
            if let Some(id) = under.filter(|id| !self.selection.contains(id)) {
                self.select(id, false);
            }
            ui.data_mut(|data| data.insert_temp(key, under));
        }
        let mut actions = Vec::new();
        response.context_menu(|ui| {
            let under: Option<Id> = ui.data(|data| data.get_temp(key)).flatten();
            match under.filter(|id| self.document.get(*id).is_some()) {
                Some(id) => self.object_menu(ui, id, &mut actions),
                None => create_menu(ui, None, &mut actions),
            }
        });
        for action in actions {
            self.run(action);
        }
    }
}

/// Which way X, Y and Z go, in the lower left corner.
fn compass(painter: &egui::Painter, view: Rect, camera: real_engine::prelude::Mat4) {
    const LENGTH: f32 = 26.0;
    if view.width() < 200.0 || view.height() < 160.0 {
        return;
    }
    let middle = view.left_bottom() + vec2(46.0, -46.0);
    let turned = camera.inverse();
    let mut axes = [(Vec3::X, 0), (Vec3::Y, 1), (Vec3::Z, 2)].map(|(axis, index)| {
        let seen = turned.transform_vector3(axis);
        (seen, index)
    });
    // The nearest one is drawn last.
    axes.sort_by(|a, b| a.0.z.total_cmp(&b.0.z));
    for (seen, index) in axes {
        let (name, color) = inspector::AXES[index];
        let end = middle + vec2(seen.x, -seen.y) * LENGTH;
        painter.line_segment([middle, end], egui::Stroke::new(2.5, color));
        painter.circle_filled(end, 8.0, color);
        painter.text(end, Align2::CENTER_CENTER, name, medium(11.0), INPUT);
    }
}
