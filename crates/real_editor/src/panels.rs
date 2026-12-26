//! What the panels of an open project show.

use std::collections::HashMap;
use std::sync::Arc;

use egui::containers::menu::{MenuConfig, SubMenuButton};
use egui::{
    pos2, vec2, Align2, Color32, FontId, Key, KeyboardShortcut, Modifiers, PointerButton, Rect,
    RichText, Sense, Ui,
};
use real_engine::prelude::{
    Detail, Entity, FrameStats, GlobalTransform, Quality, QualityLevel, QualityPart, TextureSize,
    Vec2, Vec3,
};
use real_runtime::{AssetKind, ProjectSettings};

use crate::console;
use crate::document::{Document, Id};
use crate::gizmo::{Setup, Tool};
use crate::icons;
use crate::inspector::{self, readable, Fields};
use crate::library::{DraggedEntry, Place};
use crate::objects::TEMPLATES;
use crate::overlay;
use crate::parts::{DraggedPart, Shown};
use crate::scripts::choose_language;
use crate::templates;
use crate::theme::*;
use crate::widgets::{self, Tool as Button};
use crate::workspace::{file_label, Action, Dialog, Next, Tab, Workspace};

/// Entities dragged out of the hierarchy.
pub struct DraggedNodes(pub Vec<Id>);
/// A file dragged out of the asset list.
pub struct DraggedAsset(pub AssetKind, pub String);

impl egui_dock::TabViewer for Workspace {
    type Tab = Tab;

    fn id(&mut self, tab: &mut Tab) -> egui::Id {
        egui::Id::unique(*tab)
    }

    fn title(&mut self, tab: &mut Tab) -> egui::WidgetText {
        let (icon, color) = icons::of_tab(*tab);
        widgets::label(icon, color, &format!("{tab:?}")).into()
    }

    fn ui(&mut self, ui: &mut Ui, tab: &mut Tab) {
        match tab {
            Tab::Scene => self.scene_tab(ui),
            Tab::Game => self.game_tab(ui),
            Tab::Nodes => self.nodes_tab(ui),
            Tab::Hierarchy => self.hierarchy_tab(ui),
            Tab::Inspector => self.inspector_tab(ui),
            Tab::Assets => self.assets_tab(ui),
            Tab::Library => self.library_tab(ui),
            Tab::Interface => self.parts_tab(ui),
            Tab::Console => {
                if let Some((file, node)) = console::ui(ui, &mut self.spots) {
                    self.open_nodes(&file);
                    self.nodes.wanted = Some(node);
                }
            }
        }
    }

    fn is_closeable(&self, _: &Tab) -> bool {
        false
    }

    fn scroll_bars(&self, _: &Tab) -> [bool; 2] {
        [false, false]
    }
}

fn command(key: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::COMMAND, key)
}

/// The ready-made parts of interfaces, one menu for each group.
fn part_menus(ui: &mut Ui, parent: Option<Id>, actions: &mut Vec<Action>) {
    for group in crate::parts::groups() {
        let icon = icons::of_part_group(group);
        widgets::submenu(ui, icon, PINK, group, |ui| {
            let parts = real_runtime::parts().iter();
            for part in parts.filter(|part| part.group == group) {
                let icon = crate::parts::icon_of(part);
                if widgets::entry(ui, &icon, PINK, part.name) {
                    actions.push(Action::Part(part.name, parent));
                }
            }
        });
    }
}

pub fn create_menu(ui: &mut Ui, parent: Option<Id>, actions: &mut Vec<Action>) {
    ui.set_min_width(170.0);
    let mut groups: Vec<&str> = TEMPLATES.iter().map(|template| template.group).collect();
    groups.dedup();
    for group in groups {
        let mut items = |ui: &mut Ui| {
            if crate::kinds::has_pictures(group) {
                crate::kinds::gallery(ui, group, parent, actions);
                return;
            }
            ui.set_min_width(170.0);
            if group == "Interface" {
                part_menus(ui, parent, actions);
                ui.separator();
                let words = egui::RichText::new("Without a theme").size(12.0);
                ui.label(words.color(WEAK));
            }
            for template in TEMPLATES.iter().filter(|template| template.group == group) {
                let (icon, color) = icons::of_template(template.name);
                if widgets::entry(ui, icon, color, template.name) {
                    actions.push(Action::Create(template.name, parent));
                }
            }
        };
        if group.is_empty() {
            items(ui);
        } else {
            let (icon, color) = icons::of_template(group);
            widgets::submenu(ui, icon, color, group, items);
        }
    }
    widgets::submenu(ui, icons::SPARKLE, APRICOT, "Particles", |ui| {
        for (name, _) in real_particles::presets::ALL {
            if widgets::entry(ui, icons::SPARKLE, APRICOT, &readable(name)) {
                actions.push(Action::Effect(name, parent));
            }
        }
    });
}

impl Workspace {
    pub fn run_all(&mut self, actions: Vec<Action>) {
        for action in actions {
            self.run(action);
        }
    }

    pub fn shortcuts(&mut self, ui: &Ui) {
        if self.dialog.is_some() {
            return;
        }
        let context = ui.ctx();
        let pressed = |shortcut: &KeyboardShortcut| {
            context.input_mut(|input| input.consume_shortcut(shortcut))
        };
        if pressed(&command(Key::S)) {
            self.save();
        }
        if pressed(&command(Key::P)) {
            match self.play {
                Some(_) => self.stop(),
                None => self.start(),
            }
        }
        if self.play.is_some() && context.input(|input| input.key_pressed(Key::Escape)) {
            self.game_focus = false;
        }
        if context.text_edit_focused() || self.game_focus || self.rename.is_some() {
            return;
        }
        if self.nodes.takes_keys() {
            // The graph has its own history and its own keys.
            return;
        }
        let editing = self.play.is_none();
        let redo_too = KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
        // The longer shortcut first, because the shorter one would match as well.
        if pressed(&redo_too) || pressed(&command(Key::Y)) {
            if editing {
                self.redo();
            }
        } else if pressed(&command(Key::Z)) && editing {
            self.undo();
        }
        let mut actions = Vec::new();
        if pressed(&command(Key::D)) {
            actions.push(Action::Duplicate);
        }
        if pressed(&command(Key::A)) {
            actions.push(Action::SelectAll);
        }
        let events = context.input(|input| input.events.clone());
        for event in events {
            match event {
                egui::Event::Copy => {
                    if let Some(text) = self.copy() {
                        context.copy_text(text);
                    }
                }
                egui::Event::Cut if editing => {
                    if let Some(text) = self.copy() {
                        context.copy_text(text);
                        actions.push(Action::Delete);
                    }
                }
                egui::Event::Paste(text) if editing => self.paste(&text),
                _ => {}
            }
        }
        // While flying, the same keys move the camera.
        let (plain, flying) = context.input(|input| {
            let flying = input.pointer.button_down(PointerButton::Secondary);
            (input.modifiers.is_none(), flying)
        });
        if plain && !flying {
            let key = |key| context.input(|input| input.key_pressed(key));
            for (shortcut, tool) in [
                (Key::Q, Tool::Select),
                (Key::W, Tool::Move),
                (Key::E, Tool::Rotate),
                (Key::R, Tool::Scale),
                (Key::T, Tool::Shape),
            ] {
                if key(shortcut) {
                    self.tool = tool;
                }
            }
            self.brush_keys(key);
            if key(Key::F) {
                actions.push(Action::Focus);
            }
            if key(Key::Delete) && !self.selection.is_empty() && !self.delete_path_point() {
                actions.push(Action::Delete);
            }
            if let (true, Some(&id)) = (key(Key::F2), self.selection.last()) {
                actions.push(Action::Rename(id));
            }
        }
        self.run_all(actions);
    }

    // --------------------------------------------------------------- scene, game

    fn show_view(&mut self, ui: &Ui, index: usize, rect: Rect) {
        let pixels = ui.pixels_per_point();
        let size = |points: f32| (points * pixels).round().max(1.0) as u32;
        let view = &mut self.views[index];
        view.size = (size(rect.width()), size(rect.height()));
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter()
            .image(view.texture, rect, whole, Color32::WHITE);
    }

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
        let row = row.with_min_x(used.inner + EDGE);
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
                let button = Button::new("", "Look at a flat world from the front");
                let two_d = &mut self.camera.two_d;
                *two_d ^= button.text("2D").on(*two_d).show(ui).clicked();
            });
        });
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

    fn scene_tab(&mut self, ui: &mut Ui) {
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
        // Interfaces are arranged in the game view.
        let selection = self.selection.iter().copied();
        let selection: Vec<Id> = selection.filter(|&id| !self.is_interface(id)).collect();
        let live = match &mut self.play {
            Some(play) => &mut play.live,
            None => &mut self.live,
        };
        let aspect = match self.views[1].size {
            (width, height) if width > 0 && height > 0 => width as f32 / height as f32,
            _ => 16.0 / 9.0,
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
        };
        let hover = response.hover_pos();
        let brushing = editing && self.brush_ground(ui, &response, &screen, navigating);
        let brushing =
            brushing || self.edit_path_points(ui, &response, &screen, &painter, navigating);
        if editing && !brushing {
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
            let on_handle = editing && self.gizmo.is_over(&setup, &self.document, at);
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
            self.scene_menu(ui, &response, &screen);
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
        if !self.camera.two_d {
            compass(&painter, rect, self.camera.transform());
        }
        self.scene_toolbar(ui, rect);
        self.brush_panel(ui, rect, rect.top() + 8.0 + widgets::SMALLER + 6.0);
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
    fn scene_menu(&mut self, ui: &Ui, response: &egui::Response, screen: &crate::camera::Screen) {
        let key = egui::Id::unique("object of the scene menu");
        if let (true, Some(at)) = (
            response.secondary_clicked(),
            response.interact_pointer_pos(),
        ) {
            let under = self.picker.pick(&mut self.live, screen, at);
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

    /// Shows the scene as a weaker or stronger computer would.
    fn game_toolbar(&mut self, ui: &mut Ui) {
        let shown = self.quality_shown();
        let mut wanted = shown;
        let bar = egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 5));
        bar.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(widgets::SMALLER + 4.0);
                let roomy = ui.available_width() >= 615.0;
                let word = if roomy { "Quality" } else { "" };
                ui.label(widgets::label(icons::GAUGE, BLUE, word))
                    .on_hover_text(
                        "How much the picture may cost. Every player sets this for their own \
                         computer, so it is not saved with the scene.",
                    );
                if ui.available_width() >= 475.0 {
                    widgets::group(ui, |ui| {
                        for level in QualityLevel::ALL {
                            let (name, hint) = quality_words(level);
                            let button = Button::new("", hint).text(name);
                            let button = button.on(wanted.level == level).show(ui);
                            self.spots.push((format!("quality {name}"), button.rect));
                            if button.clicked() {
                                wanted.level = level;
                            }
                        }
                    });
                } else {
                    let (name, _) = quality_words(wanted.level);
                    let list = widgets::combo("quality").selected_text(name).width(84.0);
                    list.show_ui(ui, |ui| {
                        for level in QualityLevel::ALL {
                            let (name, hint) = quality_words(level);
                            ui.selectable_value(&mut wanted.level, level, name)
                                .on_hover_text(hint);
                        }
                    });
                }
                let hint = format!(
                    "While the game plays and stays below {} pictures a second, a 3D picture \
                     gets smaller, and larger again when there is room. If that is not \
                     enough, the quality steps down one level. It never steps up by itself.",
                    Quality::SLOWEST
                );
                let auto = Button::new(icons::MAGIC_WAND, &hint).text("Auto");
                let auto = auto.raised().on(wanted.auto_tune).show(ui);
                self.spots.push(("quality Auto".into(), auto.rect));
                wanted.auto_tune ^= auto.clicked();
                let hint = "Shadows, water, snow, antialiasing and more, each on its own";
                let own = QualityPart::ALL
                    .iter()
                    .any(|part| wanted.own_part(*part).is_some());
                let details = Button::new(icons::SLIDERS_HORIZONTAL, hint)
                    .text("Details")
                    .raised()
                    .on(own)
                    .show(ui);
                self.spots.push(("quality details".into(), details.rect));
                egui::Popup::from_toggle_button_response(&details)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .show(|ui| quality_details(ui, &mut wanted, &mut self.spots));
                widgets::divider(ui, widgets::SMALLER);
                let word = if roomy { "Images" } else { "" };
                ui.label(widgets::label(icons::IMAGE, GREEN, word))
                    .on_hover_text(
                        "How large the images on models are. Smaller ones need less memory of \
                         the graphics card. Auto goes with the quality: a quarter on Low and Lowest, half \
                         on Medium.",
                    );
                widgets::combo("texture size")
                    .selected_text(texture_words(wanted.textures))
                    .width(84.0)
                    .show_ui(ui, |ui| {
                        for size in TextureSize::ALL {
                            ui.selectable_value(&mut wanted.textures, size, texture_words(size));
                        }
                    });
            });
        });
        if wanted != shown {
            self.set_quality(wanted);
        }
    }

    fn game_tab(&mut self, ui: &mut Ui) {
        self.game_toolbar(ui);
        let rect = ui.available_rect_before_wrap();
        if rect.width() < 2.0 || rect.height() < 2.0 {
            return;
        }
        let response = ui.allocate_rect(rect, Sense::click_and_drag());
        self.game_rect = rect;
        self.show_view(ui, 1, rect);
        if self.play.is_some() {
            if response.is_pointer_button_down_on() {
                self.game_focus = true;
            }
            if self.game_focus {
                let line = egui::Stroke::new(2.0, GOOD);
                ui.painter()
                    .rect_stroke(rect, 0.0, line, egui::StrokeKind::Inside);
            }
        } else {
            let pointer = ui.input(|input| input.pointer.latest_pos());
            let dropped = crate::widgets::dropped::<DraggedAsset>(&response);
            if let (Some(asset), Some(at)) = (dropped, response.hover_pos().or(pointer)) {
                let place = (at - rect.min) * ui.pixels_per_point();
                let onto = self.element_at(Vec2::new(place.x, place.y));
                let at = self.dropped_at(rect, at);
                self.drop_on_interface(asset.0, &asset.1, at, onto);
            }
            let dropped = crate::widgets::dropped::<DraggedPart>(&response);
            if let (Some(part), Some(at)) = (dropped, response.hover_pos().or(pointer)) {
                let place = (at - rect.min) * ui.pixels_per_point();
                let onto = self.element_at(Vec2::new(place.x, place.y));
                let at = self.dropped_at(rect, at);
                self.drop_part(part.0, at, onto);
            }
            self.edit_interface(ui, &response, rect);
        }
        let world = &mut self.shown().app.world;
        let cameras = world
            .query::<&real_engine::render::Camera>()
            .iter(world)
            .count();
        // A prefab gets its camera from the scene. Only its interface shows here.
        let nothing = match self.prefab() {
            Some(_) => {
                let mut ids = self.document.ids().iter();
                let interface = ids.any(|&id| self.is_interface(id));
                (!interface).then_some("This prefab has no interface. See it in the Scene view.")
            }
            None => Some("The scene has no camera. Add one with Create > Camera."),
        };
        self.prefab_frame(ui, rect);
        if let (0, Some(words)) = (cameras, nothing) {
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                words,
                FontId::proportional(15.0),
                Color32::GRAY,
            );
        }
    }

    // ---------------------------------------------------------------- hierarchy

    fn hierarchy_tab(&mut self, ui: &mut Ui) {
        let mut actions = Vec::new();
        let bar = egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 6));
        bar.show(ui, |ui| {
            ui.horizontal(|ui| {
                let add = Button::new(icons::PLUS, "Create an object").color(GOOD);
                let add = add.raised().enabled(self.play.is_none());
                add.menu(ui, |ui| create_menu(ui, None, &mut actions));
                let width = ui.available_width();
                widgets::search(ui, &mut self.filter, "Search objects", width);
            });
        });
        // How many there are, below the list.
        let room = ui.available_rect_before_wrap();
        let (list, foot) = room.split_top_bottom_at_y((room.bottom() - 26.0).max(room.top()));
        let many = |count: usize| if count == 1 { "object" } else { "objects" };
        let count = self.document.ids().len();
        let words = match self.selection.len() {
            0 => format!("{count} {}", many(count)),
            chosen => format!("{count} {}, {chosen} selected", many(count)),
        };
        let painter = ui.painter();
        painter.rect_filled(foot, 0.0, mix(BACKGROUND, HEADER, 0.6));
        let at = foot.left_center() + vec2(12.0, 0.0);
        painter.text(at, Align2::LEFT_CENTER, words, font(12.0), WEAK);
        ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
            self.hierarchy_list(ui, &mut actions);
        });
        self.run_all(actions);
    }

    fn hierarchy_list(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        ui.spacing_mut().item_spacing.y = 0.0;

        let newest = self.selection.last().copied();
        let reveal = newest.filter(|_| newest != self.listed.selection);
        self.listed.selection = newest;
        if let Some(id) = reveal {
            self.open_down_to(id);
        }
        let tree = self.document.tree();
        let rows = self.visible_rows(&tree);
        let height = ROW;
        let mut drop: Option<(Vec<Id>, Option<Id>, Option<Id>)> = None;
        let mut area = egui::ScrollArea::vertical().auto_shrink(false);
        let row = reveal.and_then(|id| rows.iter().position(|&(other, _)| other == id));
        if let Some(row) = row {
            let top = row as f32 * (height + ui.spacing().item_spacing.y);
            // Rows already in sight stay where they are. The first and last of
            // those drawn may be cut off.
            let inside = self.listed.rows.start + 1..self.listed.rows.end.saturating_sub(1);
            if !inside.contains(&row) {
                area = area.vertical_scroll_offset((top - ui.available_height() * 0.5).max(0.0));
            }
        }
        area.show_rows(ui, height, rows.len(), |ui, range| {
            self.listed.rows = range.clone();
            let first = range.start;
            for (index, &(id, depth)) in rows[range].iter().enumerate() {
                if (first + index) % 2 == 1 {
                    let place =
                        Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), height));
                    let color = ui.visuals().faint_bg_color;
                    ui.painter().rect_filled(place, 0.0, color);
                }
                let has_children = tree.contains_key(&Some(id)) && self.filter.is_empty();
                self.row(ui, id, depth, height, has_children, actions, &mut drop);
            }
            // The empty space below the rows.
            let rest = ui.available_size().max(vec2(0.0, 24.0));
            let (_, empty) = ui.allocate_exact_size(rest, Sense::click());
            if empty.clicked() {
                self.selection.clear();
                self.material = None;
            }
            if let Some(nodes) = crate::widgets::dropped::<DraggedNodes>(&empty) {
                drop = Some((nodes.0.clone(), None, None));
            }
            empty.context_menu(|ui| create_menu(ui, None, actions));
        });
        if let (Some((ids, parent, before)), None) = (drop, &self.play) {
            self.document.reparent(&ids, parent, before);
        }
    }

    /// Opens everything an object is inside of, so that its row exists.
    fn open_down_to(&mut self, id: Id) {
        let mut inside = self.document.get(id).and_then(|node| node.parent);
        while let Some(parent) = inside {
            self.collapsed.remove(&parent);
            inside = self.document.get(parent).and_then(|node| node.parent);
        }
    }

    fn visible_rows(&self, tree: &HashMap<Option<Id>, Vec<Id>>) -> Vec<(Id, usize)> {
        if !self.filter.is_empty() {
            let wanted = self.filter.to_lowercase();
            let matches = |id: &Id| {
                let node = self.document.get(*id);
                node.is_some_and(|node| node.name.to_lowercase().contains(&wanted))
            };
            let ids = self.document.ids().iter().copied();
            return ids.filter(matches).map(|id| (id, 0)).collect();
        }
        let mut rows = Vec::new();
        let mut waiting: Vec<(Id, usize)> = Vec::new();
        let children = |parent: Option<Id>, depth: usize| {
            let children = tree.get(&parent).into_iter().flatten().rev();
            children.map(move |&id| (id, depth))
        };
        waiting.extend(children(None, 0));
        while let Some((id, depth)) = waiting.pop() {
            rows.push((id, depth));
            if !self.collapsed.contains(&id) {
                waiting.extend(children(Some(id), depth + 1));
            }
        }
        rows
    }

    #[allow(clippy::too_many_arguments)]
    fn row(
        &mut self,
        ui: &mut Ui,
        id: Id,
        depth: usize,
        height: f32,
        has_children: bool,
        actions: &mut Vec<Action>,
        drop: &mut Option<(Vec<Id>, Option<Id>, Option<Id>)>,
    ) {
        let Some(node) = self.document.get(id).cloned() else {
            return;
        };
        let size = vec2(ui.available_width(), height);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let response = ui.interact(rect, egui::Id::unique(("row", id)), Sense::click_and_drag());
        self.spots.push((format!("row {}", node.name), rect));
        let left = rect.left() + 6.0 + depth as f32 * 16.0;
        let painter = ui.painter().clone();
        let selected = self.selection.contains(&id);
        if selected {
            painter.rect_filled(rect, 0.0, SELECTED);
        } else if response.hovered() {
            painter.rect_filled(rect, 0.0, CARD_HOVER);
        }

        let arrow = Rect::from_min_size(pos2(left, rect.top()), vec2(14.0, height));
        if has_children {
            let open = !self.collapsed.contains(&id);
            let toggle = ui.interact(arrow, egui::Id::unique(("arrow", id)), Sense::click());
            painter.text(
                arrow.center(),
                Align2::CENTER_CENTER,
                if open {
                    icons::CARET_DOWN
                } else {
                    icons::CARET_RIGHT
                },
                solid(12.0),
                WEAK,
            );
            if toggle.clicked() && !self.collapsed.remove(&id) {
                self.collapsed.insert(id);
            }
        }

        let text = Rect::from_min_max(pos2(left + 16.0, rect.top()), rect.max);
        if self.rename.as_ref().is_some_and(|(other, _)| *other == id) {
            self.rename_field(ui, id, text);
            return;
        }
        let (name, color) = match (node.name.as_str(), &node.prefab) {
            ("", _) => ("(no name)", FAINT),
            (name, _) if selected => (name, Color32::WHITE),
            (name, Some(_)) => (name, mix(BLUE, TEXT, 0.35)),
            (name, None) => (name, TEXT),
        };
        let (icon, tint) = icons::of_node(&node);
        let place = text.left_center();
        let middle = place + vec2(9.0, 0.0);
        let width = text.width() - 32.0 - EYE;
        let name = widgets::line(ui, name, font(BODY), width);
        let (tint, color) = match self.document.takes_part(id) {
            true => (tint, color),
            false => (
                mix(BACKGROUND, tint, 0.4),
                if selected { color } else { FAINT },
            ),
        };
        painter.text(middle, Align2::CENTER_CENTER, icon, solid(18.0), tint);
        let at = place + vec2(25.0, -name.size().y * 0.5);
        painter.galley(at, name, color);
        if self.play.is_none() && (node.is_off() || ui.rect_contains_pointer(rect)) {
            let place = rect.with_min_x(rect.right() - EYE);
            let eye = ui.interact(place, egui::Id::unique(("eye", id)), Sense::click());
            let color = if eye.hovered() { TEXT } else { WEAK };
            painter.text(
                place.center(),
                Align2::CENTER_CENTER,
                eye_of(node.is_off()),
                font(16.0),
                color,
            );
            self.spots.push((format!("eye {}", node.name), place));
            if eye.on_hover_text(eye_hint(node.is_off())).clicked() {
                self.switch(id);
                return;
            }
        }

        if response.double_clicked() {
            actions.push(Action::Focus);
        } else if response.clicked() {
            let add = ui.input(|input| input.modifiers.command);
            self.select(id, add);
        }
        if response.secondary_clicked() && !selected {
            self.select(id, false);
        }
        response.context_menu(|ui| self.object_menu(ui, id, actions));

        if response.drag_started() {
            let ids = if selected {
                self.selection.clone()
            } else {
                vec![id]
            };
            response.dnd_set_drag_payload(DraggedNodes(ids));
        }
        // The top of a row means "in front of it", the rest "into it".
        let pointer = ui.input(|input| input.pointer.latest_pos());
        let above = pointer.is_some_and(|at| at.y < rect.top() + height * 0.3);
        if response.dnd_hover_payload::<DraggedNodes>().is_some() {
            let line = egui::Stroke::new(2.0, Color32::from_rgb(255, 200, 80));
            if above {
                painter.hline(rect.x_range(), rect.top(), line);
            } else {
                painter.rect_stroke(rect, 3.0, line, egui::StrokeKind::Inside);
            }
        }
        if let Some(nodes) = crate::widgets::dropped::<DraggedNodes>(&response) {
            let ids = nodes.0.clone();
            if !ids.contains(&id) {
                *drop = Some(if above {
                    (ids, node.parent, Some(id))
                } else {
                    (ids, Some(id), None)
                });
            }
        }
    }

    /// What the right mouse button offers for an object, in the hierarchy and
    /// in the scene.
    fn object_menu(&mut self, ui: &mut Ui, id: Id, actions: &mut Vec<Action>) {
        ui.set_min_width(200.0);
        let Some(node) = self.document.get(id).cloned() else {
            return;
        };
        let can_be_flat = self.can_be_flat(id);
        let mut item = |ui: &mut Ui, icon, name: &str, keys: &str, action: Action| {
            if widgets::entry_with(ui, icon, GRAY, name, keys, true).clicked() {
                actions.push(action);
            }
        };
        item(ui, icons::CROSSHAIR, "Focus", "F", Action::Focus);
        item(ui, icons::PENCIL_SIMPLE, "Rename", "F2", Action::Rename(id));
        item(ui, icons::COPY, "Duplicate", "Ctrl+D", Action::Duplicate);
        item(ui, icons::TRASH, "Delete", "Del", Action::Delete);
        let (icon, words) = match node.is_off() {
            true => (icons::EYE, "Switch on"),
            false => (icons::EYE_SLASH, "Switch off"),
        };
        item(ui, icon, words, "", Action::Switch(id));
        ui.separator();
        match &node.prefab {
            Some(prefab) => {
                if AssetKind::of(prefab) == Some(AssetKind::Prefab) {
                    let edit = Action::EditPrefab(prefab.clone());
                    item(ui, icons::PENCIL_SIMPLE, "Edit prefab", "", edit);
                }
                let unpack = Action::Unpack(id);
                item(ui, icons::PACKAGE, "Unpack into parts", "", unpack);
                self.replace_menu(ui, id, prefab, actions);
            }
            None => {
                let save = Action::MakePrefab(id);
                item(ui, icons::PACKAGE, "Save as prefab", "", save);
                if crate::workspace::can_be_replaced(&node) {
                    let save = Action::SaveModel(id);
                    item(ui, icons::FLOPPY_DISK, "Save as model (.glb)", "", save);
                    self.replace_menu(ui, id, "", actions);
                }
            }
        }
        if widgets::entry(ui, icons::BROOM, GRAY, "Clean up…") {
            actions.push(Action::CleanUp);
        }
        if can_be_flat {
            let icon = icons::of_asset(AssetKind::Sprite);
            let flat = widgets::entry_with(ui, icon, LIME, "Turn into 2D…", "", true);
            self.spots.push(("turn into 2D".into(), flat.rect));
            let hint = "Makes a sprite of it, smooth or as pixel art";
            if flat.on_hover_text(hint).clicked() {
                actions.push(Action::MakeFlat(id));
            }
        }
        if let Some(file) = self.sprite_shown_by(id) {
            let icon = icons::of_asset(AssetKind::Sprite);
            if widgets::entry(ui, icon, LIME, "Change its sprite…") {
                actions.push(Action::EditSprite(file));
            }
        }
        ui.separator();
        widgets::submenu(ui, icons::PLUS_CIRCLE, GOOD, "Create inside", |ui| {
            create_menu(ui, Some(id), actions);
        });
    }

    /// The entries of an object's menu that make it use another prefab or
    /// model.
    fn replace_menu(&mut self, ui: &mut Ui, id: Id, prefab: &str, actions: &mut Vec<Action>) {
        let partner = self.partner(prefab);
        if let Some((name, low)) = &partner {
            let label = match low {
                true => "Replace with low-poly version",
                false => "Replace with full version",
            };
            let button = ui.button(widgets::label(icons::ARROWS_LEFT_RIGHT, GRAY, label));
            self.spots.push((label.into(), button.rect));
            if button.on_hover_text(name).clicked() {
                actions.push(Action::Replace(id, name.clone(), false));
                ui.close();
            }
        }
        // A click into the search field must not close the menu.
        let stays_open =
            || MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        for (title, all) in [("Replace with…", false), ("Replace all like this…", true)] {
            let label = widgets::label(icons::SWAP, GRAY, title);
            let arrow = RichText::new(icons::CARET_RIGHT).size(11.0).color(WEAK);
            let button = egui::Button::new(label)
                .min_size(vec2(0.0, 28.0))
                .right_text(arrow);
            let button = SubMenuButton::from_button(button).config(stays_open());
            let (button, _) = button.ui(ui, |ui| {
                self.replace_choices(ui, id, prefab, all, &partner, actions);
            });
            self.spots
                .push((title.trim_end_matches('…').into(), button.rect));
        }
    }

    /// Every prefab and model that could take the place of `prefab`, for this
    /// object or for `all` that are made from the same.
    fn replace_choices(
        &mut self,
        ui: &mut Ui,
        id: Id,
        prefab: &str,
        all: bool,
        partner: &Option<(String, bool)>,
        actions: &mut Vec<Action>,
    ) {
        ui.set_min_width(REPLACE_WIDTH);
        ui.set_max_width(REPLACE_WIDTH);
        if self.replace_search.0 != Some((id, all)) {
            self.replace_search = (Some((id, all)), String::new());
        }
        let mut chosen = None;
        if all {
            let count = self.alike(id).len();
            let objects = if count == 1 { "object" } else { "objects" };
            let text = match prefab {
                "" => format!("{count} {objects} with the same numbers"),
                _ => format!("{count} {objects} made from {}", file_label(prefab)),
            };
            ui.add(egui::Label::new(RichText::new(text).weak()).truncate());
        }
        // For a single object, the same is one step up in the menu.
        if let (true, Some((name, low))) = (all, partner) {
            let label = match low {
                true => "Low-poly version",
                false => "Full version",
            };
            let label = widgets::label(icons::ARROWS_LEFT_RIGHT, GRAY, label);
            if ui.button(label).on_hover_text(name).clicked() {
                chosen = Some(name.clone());
            }
        }
        let choices = self.replacements(prefab);
        if all {
            ui.separator();
        }
        if choices.is_empty() {
            ui.weak("The project has no other prefab or model.");
        }
        let search = choices.len() > SEARCH_FROM;
        if search {
            let width = ui.available_width();
            let field = widgets::search(ui, &mut self.replace_search.1, "Search", width);
            // Typing works right away.
            if ui.memory(|memory| memory.focused().is_none()) {
                field.request_focus();
            }
        }
        let wanted = self.replace_search.1.trim().to_lowercase();
        let fits = |name: &str| !search || file_label(name).to_lowercase().contains(&wanted);
        let mut any = false;
        egui::ScrollArea::vertical()
            .max_height(REPLACE_HEIGHT)
            .show(ui, |ui| {
                for (kind, name) in choices.iter().filter(|choice| fits(&choice.1)) {
                    any = true;
                    let (icon, color) = (icons::of_asset(*kind), icons::asset_color(*kind));
                    let label = widgets::label(icon, color, &file_label(name));
                    let button = ui.add(egui::Button::new(label).truncate());
                    if button.on_hover_text(name).clicked() {
                        chosen = Some(name.clone());
                    }
                }
            });
        if !any && !choices.is_empty() {
            ui.weak("Nothing has this in its name.");
        }
        if let Some(name) = chosen {
            actions.push(Action::Replace(id, name, all));
            self.replace_search = (None, String::new());
            ui.close();
        }
    }

    fn rename_field(&mut self, ui: &mut Ui, id: Id, rect: Rect) {
        let Some((_, name)) = &mut self.rename else {
            return;
        };
        let field_id = egui::Id::unique(("rename", id));
        let field = ui.put(rect, egui::TextEdit::singleline(name).id(field_id));
        if field.lost_focus() {
            let cancelled = ui.input(|input| input.key_pressed(Key::Escape));
            if let (Some((_, name)), false) = (self.rename.take(), cancelled) {
                self.document.edit(id, |node| node.name = name);
            }
        } else if !field.has_focus() {
            field.request_focus();
        }
    }

    // ---------------------------------------------------------------- inspector

    fn inspector_tab(&mut self, ui: &mut Ui) {
        self.collect_names();
        ui.spacing_mut().item_spacing.y = 0.0;
        if self.play.is_some() {
            let note = egui::Frame::new()
                .fill(mix(BACKGROUND, GOOD, 0.16))
                .inner_margin(egui::Margin::symmetric(12, 7));
            note.show(ui, |ui| {
                ui.set_width(ui.available_width());
                let words = "The game is running. Stop it to edit.";
                ui.label(widgets::label(icons::PLAY_CIRCLE, GOOD, words));
            });
        }
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                if self.play.is_some() {
                    ui.disable();
                }
                if let Some(name) = self.material.clone() {
                    self.material_inspector(ui, &name);
                } else if let Some(&id) = self.selection.last() {
                    self.entity_inspector(ui, id);
                } else {
                    self.scene_inspector(ui);
                }
                ui.add_space(12.0);
            });
    }

    fn material_inspector(&mut self, ui: &mut Ui, name: &str) {
        let picture = self.thumb(ui.ctx(), AssetKind::Material, name);
        let icon = (icons::of_asset(AssetKind::Material), PINK);
        head(ui, icon, picture, |ui| {
            ui.label(RichText::new(file_label(name)).font(medium(HEADING)));
            let below = RichText::new(name).size(11.5).color(WEAK);
            ui.add(egui::Label::new(below).truncate());
        });
        let Some(file) = self.document.materials.get(name) else {
            widgets::settings(ui, |ui| {
                ui.label(match name.split_once('#') {
                    Some((model, _)) => format!("This material belongs to {model}."),
                    None => "This material comes with the engine.".into(),
                });
                ui.add_space(8.0);
                if widgets::primary(ui, icons::COPY, "Make a copy to change", true).clicked() {
                    self.new_material(Some(name));
                }
            });
            return;
        };
        let mut changed = (**file).clone();
        let id = egui::Id::unique("material section");
        let (open, _) = widgets::section(ui, id, icon.0, icon.1, "Surface", false);
        if open {
            widgets::settings(ui, |ui| {
                inspector::material(ui, &mut changed, &self.names.images);
            });
        }
        let before = file.clone();
        if changed.surface.takes_shader() {
            self.shader_section(ui, name, &mut changed);
        }
        if changed != *before {
            self.document
                .materials
                .insert(name.into(), Arc::new(changed));
        }
    }

    /// What stands for the scene's settings while a prefab is edited, which
    /// has no sky of its own.
    fn prefab_inspector(&mut self, ui: &mut Ui) {
        let name = self.open_name().to_string();
        let picture = self.thumb(ui.ctx(), AssetKind::Prefab, &name);
        head(ui, (icons::PACKAGE, BLUE), picture, |ui| {
            ui.label(RichText::new(file_label(&name)).font(medium(HEADING)));
            let words = "Select an object to see its settings.";
            let words = RichText::new(words).size(11.5).color(WEAK);
            ui.add(egui::Label::new(words).truncate());
        });
        widgets::settings(ui, |ui| {
            ui.label(
                "You are editing this prefab. Its copies change when you save it, in every \
                 scene, and keep what was changed on them alone.",
            );
            ui.add_space(4.0);
            ui.weak("The light and the sky here are only for editing.");
        });
    }

    fn scene_inspector(&mut self, ui: &mut Ui) {
        match self.prefab() {
            Some(_) => self.prefab_inspector(ui),
            None => self.sky_inspector(ui),
        }
        let id = egui::Id::unique("project section");
        let (open, _) = widgets::section(ui, id, icons::GEAR_SIX, GRAY, "Project", false);
        if open {
            widgets::settings(ui, |ui| self.project_settings(ui));
        }
        let id = egui::Id::unique("engine section");
        let name = "A Real Engine";
        let (open, _) = widgets::section(ui, id, icons::DIAMOND, YELLOW, name, false);
        if open {
            let updates = self.updates.clone();
            widgets::settings(ui, |ui| {
                crate::updates::section(ui, &mut updates.borrow_mut(), &mut self.spots);
            });
        }
    }

    fn sky_inspector(&mut self, ui: &mut Ui) {
        head(ui, (icons::FILM_SLATE, APRICOT), None, |ui| {
            ui.label(RichText::new(file_label(&self.scene_name)).font(medium(HEADING)));
            let words = "Select an object to see its settings.";
            let words = RichText::new(words).size(11.5).color(WEAK);
            ui.add(egui::Label::new(words).truncate());
        });
        let mut environment = (*self.document.environment).clone();
        let sky = inspector::environment(ui, &mut environment, &self.names.images);
        if environment != *self.document.environment {
            self.document.environment = Arc::new(environment);
        }
        if let Some(sky) = sky {
            self.document.set_sky(sky);
        }
    }

    fn project_settings(&mut self, ui: &mut Ui) {
        let mut settings = self.project.settings.clone();
        inspector::grid(ui, "project", |ui| {
            inspector::name(ui, "Name");
            let field = egui::TextEdit::singleline(&mut settings.name);
            ui.add(field.desired_width(f32::INFINITY));
            ui.end_row();
            inspector::name(ui, "Icon");
            let label = |icon: &str| match icon {
                "" => "The engine's gem".to_string(),
                icon => file_label(icon).to_string(),
            };
            widgets::combo("icon of the game")
                .selected_text(label(&settings.icon))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut settings.icon, String::new(), label(""));
                    for (_, name) in self.assets.iter().filter(|a| a.0 == AssetKind::Image) {
                        ui.selectable_value(&mut settings.icon, name.clone(), label(name));
                    }
                })
                .response
                .on_hover_text(
                    "What Windows shows for the exported game: on its file, its window and in the taskbar. Best is a square image of 256 pixels or more.",
                );
            ui.end_row();
            inspector::name(ui, "First scene");
            widgets::combo("first scene")
                .selected_text(file_label(&settings.main_scene))
                .show_ui(ui, |ui| {
                    for (_, name) in self.assets.iter().filter(|a| a.0 == AssetKind::Scene) {
                        let label = file_label(name);
                        ui.selectable_value(&mut settings.main_scene, name.clone(), label);
                    }
                });
            ui.end_row();
            inspector::name(ui, "Interface theme");
            let theme = settings.theme.name().unwrap_or("Your own");
            let hint = "Colors, corners and fonts of all ready-made interface parts";
            let button = Button::new(icons::PALETTE, hint).text(theme).color(PINK);
            if button.raised().show(ui).clicked() {
                self.parts.shown = Shown::Theme;
                self.show = Some(Tab::Interface);
            }
            ui.end_row();
            inspector::name(ui, "2D game");
            widgets::check(ui, &mut settings.two_d);
            ui.end_row();
            inspector::name(ui, "Platforms");
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                for platform in templates::PLATFORMS {
                    let wanted = settings.platforms.contains(&platform);
                    let only_one = wanted && settings.platforms.len() == 1;
                    let name = templates::platform_label(platform);
                    let hint = match only_one {
                        true => format!("{name}. A game needs at least one platform."),
                        false => name.to_string(),
                    };
                    let button = Button::new(icons::of_platform(platform), &hint);
                    let button = button.on(wanted).raised().show(ui);
                    if button.clicked() && !only_one {
                        settings.platforms.retain(|other| *other != platform);
                        if !wanted {
                            settings.platforms.push(platform);
                        }
                    }
                }
            });
            ui.end_row();
            inspector::name(ui, "Pixel art");
            widgets::check(ui, &mut settings.pixel_art)
                .on_hover_text("Keep hard pixel edges. Applies when the project is opened again.");
            ui.end_row();
            inspector::name(ui, "Compress images");
            self.compression(ui, &mut settings);
            ui.end_row();
            if settings.compress_images && !settings.exact_images.is_empty() {
                inspector::name(ui, "Exact images");
                self.exact_images(ui, &mut settings);
                ui.end_row();
            }
            inspector::name(ui, "Frame limit");
            let hint = "The game draws at most so many pictures a second. Without a limit, a fast screen keeps the graphics card busy and loud for little. A script can change it with quality.set_frame_limit, for a menu.";
            let limits = [30, 60, 90, 120, 144, 240, 0];
            frames(ui, "frame limit", &mut settings.most_frames, &limits, hint);
            ui.end_row();
            inspector::name(ui, "In the background");
            let hint = "The same while another window is in front of the game. It goes on, but leaves the computer to the other program.";
            let limits = [5, 15, 30, 60, 0];
            let slow = &mut settings.most_frames_in_background;
            frames(ui, "frames behind", slow, &limits, hint);
            ui.end_row();
            inspector::name(ui, "Automatic quality");
            widgets::check(ui, &mut settings.auto_quality).on_hover_text(
                "The exported game gets a smaller and then a simpler picture by itself where a computer or phone cannot keep up. A script can change it with quality.auto.",
            );
            ui.end_row();
            inspector::name(ui, "Fix mouse jumps");
            widgets::check(ui, &mut settings.fix_mouse_jumps).on_hover_text(
                "Browsers sometimes report a mouse movement that never happened, and the view snaps around. This leaves such jumps out. Only matters for games in a browser.",
            );
            ui.end_row();
            inspector::name(ui, "Phone full screen");
            widgets::check(ui, &mut settings.full_screen_on_phones).on_hover_text(
                "Hides the address bar of a phone's browser: the exported game fills the screen from the first touch on. iPhones only do that for games on the home screen.",
            );
            ui.end_row();
        });
        if settings != self.project.settings {
            self.project.settings = settings;
            self.show_image_settings();
            if let Err(error) = self.project.save() {
                log::error!("{error}");
            }
        }
    }

    /// Whether images are compressed on the graphics card, and what that saves.
    fn compression(&mut self, ui: &mut Ui, settings: &mut ProjectSettings) {
        let stats = self.live.app.world.get_resource::<FrameStats>().copied();
        ui.horizontal(|ui| {
            let check = widgets::check(ui, &mut settings.compress_images).on_hover_text(
                "Images on models take a quarter of the memory of the graphics card. Files stay as they are. Pixel art, sprites, the interface and small images are never compressed. To leave out one image or model, click it in the content with the right mouse button.",
            );
            self.spots.push(("compress images".into(), check.rect));
            let Some(stats) = stats.filter(|stats| stats.image_memory > 0) else {
                return;
            };
            let megabytes = |bytes: u64| format!("{:.1} MB", bytes as f64 / 1e6);
            let now = megabytes(stats.image_memory);
            let exact = stats.image_memory + stats.image_memory_saved;
            let words = match 100 * stats.image_memory_saved / exact {
                less if less > 0 && settings.compress_images => format!("{now}, {less}% less"),
                _ => now.clone(),
            };
            let hint = format!(
                "The images in the view take {now} on the graphics card. As they are, it would be {}.",
                megabytes(exact)
            );
            let words = RichText::new(words).size(12.0).color(WEAK);
            ui.add(egui::Label::new(words).truncate()).on_hover_text(hint);
        });
    }

    /// The files that are left out, each with a button to compress it again.
    fn exact_images(&mut self, ui: &mut Ui, settings: &mut ProjectSettings) {
        let mut freed = None;
        ui.vertical(|ui| {
            for name in &settings.exact_images {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let hint = format!("Compress {} again", file_label(name));
                    let button = Button::new(icons::X, &hint).show(ui);
                    self.spots.push((format!("compress {name}"), button.rect));
                    if button.clicked() {
                        freed = Some(name.clone());
                    }
                    let words = RichText::new(file_label(name)).size(12.0);
                    ui.add(egui::Label::new(words).truncate())
                        .on_hover_text(name);
                });
            }
        });
        if let Some(name) = freed {
            settings.exact_images.retain(|file| *file != name);
        }
    }

    fn entity_inspector(&mut self, ui: &mut Ui, id: Id) {
        let Some(node) = self.document.get(id).cloned() else {
            return;
        };
        let picture = node.prefab.as_deref().and_then(|prefab| {
            let kind = AssetKind::of(prefab)?;
            self.thumb(ui.ctx(), kind, prefab)
        });
        let mut name = node.name.clone();
        let changed = head(ui, icons::of_node(&node), picture, |ui| {
            wells(ui);
            let field = egui::TextEdit::singleline(&mut name)
                .hint_text("Name")
                .font(medium(14.0))
                .margin(egui::Margin::symmetric(8, 4))
                .desired_width(ui.available_width() - 34.0);
            let mut changed = false;
            ui.horizontal(|ui| {
                changed = ui.add(field).changed();
                let eye = Button::new(eye_of(node.is_off()), eye_hint(node.is_off())).show(ui);
                self.spots.push(("eye".into(), eye.rect));
                if eye.clicked() {
                    self.switch(id);
                }
            });
            ui.add_space(4.0);
            let chosen = self.selection.len();
            let (words, color) = match &node.prefab {
                _ if chosen > 1 => (
                    format!("{chosen} objects selected, this is the last one"),
                    YELLOW,
                ),
                _ if node.is_off() => ("Switched off when the game starts".into(), YELLOW),
                Some(prefab) => (format!("From {}", file_label(prefab)), BLUE),
                None => match node.components.len() {
                    1 => ("1 component".into(), WEAK),
                    count => (format!("{count} components"), WEAK),
                },
            };
            let words = RichText::new(words).size(12.0).color(color);
            let line = ui.add(egui::Label::new(words).truncate());
            if let Some(prefab) = &node.prefab {
                line.on_hover_text(format!(
                    "{prefab}\nComponents listed here replace the prefab's own."
                ));
            }
            changed
        });
        if changed {
            self.document.edit(id, |node| node.name = name);
        }

        if let Some(prefab) = &node.prefab {
            self.prefab_note(ui, prefab);
        }

        let registry = self.registry();
        // The eye next to the name is for this one.
        let mut names: Vec<&String> = node.components.keys().collect();
        names.retain(|name| *name != real_scene::OFF);
        names.sort_by_key(|name| {
            let first = ["Transform", "UiElement", "Scripts"];
            let place = first.iter().position(|first| first == name);
            (place.unwrap_or(first.len()), *name)
        });
        for name in names {
            let text = &node.components[name];
            let (icon, color) = icons::of_component(name);
            let section = egui::Id::unique(("component", name));
            let removable = name != "Transform";
            let (open, remove) =
                widgets::section(ui, section, icon, color, &readable(name), removable);
            if open {
                widgets::settings(ui, |ui| {
                    ui.push_id(name, |ui| {
                        self.component_body(ui, id, &registry, name, text)
                    });
                });
            } else {
                ui.add_space(1.0);
            }
            if remove {
                self.document.edit(id, |node| {
                    node.components.remove(name);
                });
            }
        }

        ui.add_space(12.0);
        ui.vertical_centered(|ui| {
            let button = Button::new(icons::PLUS, "Give this object something new")
                .text("Add component")
                .color(GOOD)
                .raised();
            button.menu(ui, |ui| self.component_menu(ui, id, &node, &registry));
        });
    }

    /// Says what changes here do, and leads to the prefab itself.
    fn prefab_note(&mut self, ui: &mut Ui, prefab: &str) {
        if AssetKind::of(prefab) != Some(AssetKind::Prefab) {
            return;
        }
        widgets::settings(ui, |ui| {
            ui.horizontal(|ui| {
                let edit =
                    Button::new(icons::PENCIL_SIMPLE, "Change the prefab and all its copies");
                let edit = edit.text("Edit prefab").color(BLUE).raised().show(ui);
                self.spots.push(("edit prefab".into(), edit.rect));
                if edit.clicked() {
                    self.run(Action::EditPrefab(prefab.into()));
                }
                let words = RichText::new("Changes below are only for this copy.");
                ui.add(egui::Label::new(words.size(12.0).color(WEAK)).wrap());
            });
        });
    }

    fn component_body(
        &mut self,
        ui: &mut Ui,
        id: Id,
        registry: &real_scene::Registry,
        name: &str,
        text: &real_scene::RawValue,
    ) {
        ui.spacing_mut().item_spacing.y = 5.0;
        if name == "Scripts" {
            self.script_inspector(ui, id, text);
            return;
        }
        if name == "ShaderValues" {
            self.shader_values_inspector(ui, id, text);
            return;
        }
        let (mut value, choices) = match registry.open(name, text) {
            Ok(opened) => opened,
            Err(problem) => {
                ui.colored_label(ui.visuals().warn_fg_color, problem);
                return;
            }
        };
        let mut fields = Fields {
            registry,
            names: &self.names,
            angles: &mut self.angles,
            owner: id,
        };
        if fields.component(ui, name, &mut value, &choices) {
            match registry.close(name, &value) {
                Ok(new) => {
                    let new = inspector::of_new_kind(name, text, &new).unwrap_or(new);
                    self.document.edit(id, |node| {
                        node.components.insert(name.into(), new);
                    });
                }
                Err(problem) => log::error!("`{name}`: {problem}"),
            }
        }
        match name {
            "MeshRenderer" => self.material_link(ui, id, name),
            "Terrain" => self.ground_links(ui, id),
            "Prop" | "Figure" => self.made_links(ui, id),
            "Tilemap" => self.tilemap_links(ui, id),
            _ => {}
        }
    }

    /// Everything the object does not have yet, with scripts at the top.
    fn component_menu(
        &mut self,
        ui: &mut Ui,
        id: Id,
        node: &crate::document::Node,
        registry: &real_scene::Registry,
    ) {
        ui.set_min_width(230.0);
        self.script_menu(ui, id);
        ui.separator();
        let area = egui::ScrollArea::vertical().max_height(420.0);
        area.show(ui, |ui| {
            for name in registry.names().filter(|name| *name != real_scene::OFF) {
                let (icon, color) = icons::of_component(name);
                let missing = !node.components.contains_key(name);
                if missing && widgets::entry(ui, icon, color, &readable(name)) {
                    self.add_component(id, name);
                }
            }
        });
    }

    /// Leads to the material that a component of an object uses.
    pub fn material_link(&mut self, ui: &mut Ui, id: Id, component: &str) {
        let renderer = self.document.get(id).and_then(|node| {
            let text = node.components.get(component)?;
            self.registry().open(component, text).ok()
        });
        let Some((real_scene::Value::Struct(_, fields), _)) = renderer else {
            return;
        };
        let material = fields.into_iter().find(|(name, _)| *name == "material");
        if let Some((_, real_scene::Value::Text(name))) = material {
            let label = widgets::label(icons::PALETTE, PINK, "Edit material");
            if ui.button(label).clicked() {
                self.material = Some(name);
            }
        }
    }

    // ------------------------------------------------------------------ dialogs

    pub fn dialogs(&mut self, context: &egui::Context) {
        self.follow_worlds();
        self.follow_sprites();
        self.follow_urage(Some(context));
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let mut recover = None;
        let mut export = None;
        // Each button returns whether to keep the dialog open.
        let frame = egui::Frame::popup(&context.global_style()).inner_margin(20);
        let modal = egui::Modal::new(egui::Id::unique("dialog")).frame(frame);
        let modal = modal.show(context, |ui| {
            ui.set_width(360.0);
            match &mut dialog {
                Dialog::Unsaved(next) => {
                    widgets::title(ui, icons::FLOPPY_DISK, BLUE, "Save your changes?");
                    let name = file_label(self.open_name());
                    ui.label(match self.prefab() {
                        Some(_) => format!(
                            "The prefab {name} has unsaved changes. Saving changes all of its \
                             copies."
                        ),
                        None => format!("{name} has unsaved changes."),
                    });
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if widgets::primary(ui, icons::FLOPPY_DISK, "Save", true).clicked() {
                            if self.save() {
                                self.go(next.clone());
                            }
                            return false;
                        }
                        if widgets::secondary(ui, "", "Don't save").clicked() {
                            self.go_without_saving(next.clone());
                            return false;
                        }
                        !widgets::secondary(ui, "", "Cancel").clicked()
                    })
                    .inner
                }
                Dialog::NewScene(name) => {
                    match ask_name(ui, (icons::FILM_SLATE, APRICOT, "New scene"), name, |_| {}) {
                        Answer::Waiting => true,
                        Answer::Cancelled => false,
                        Answer::Name(name) => {
                            self.go(Next::NewScene(name));
                            false
                        }
                    }
                }
                Dialog::NewScript(name, owner, language) => {
                    let choose = |ui: &mut Ui| choose_language(ui, language);
                    match ask_name(ui, (icons::CODE, YELLOW, "New script"), name, choose) {
                        Answer::Waiting => true,
                        Answer::Cancelled => false,
                        Answer::Name(name) => {
                            self.new_script(&name, *owner, *language);
                            false
                        }
                    }
                }
                Dialog::NewShader(name, material) => {
                    let icon = icons::of_asset(AssetKind::Shader);
                    match ask_name(ui, (icon, CYAN, "New shader"), name, |_| {}) {
                        Answer::Waiting => true,
                        Answer::Cancelled => false,
                        Answer::Name(name) => {
                            self.new_shader(&name, material.as_deref());
                            false
                        }
                    }
                }
                Dialog::Worlds => crate::via::show(ui, self),
                Dialog::Sprite => crate::sprites::show(ui, self),
                Dialog::NewModel => crate::new_model::show(ui, self),
                Dialog::CleanUp(cleaning) => crate::clean::show(ui, self, cleaning),
                Dialog::Tileset(window) => window.show(ui, self),
                Dialog::Export => {
                    let (open, target) = crate::export::choose(ui);
                    export = target;
                    open
                }
                Dialog::Exported(result) => crate::export::show(ui, result, self.silent),
                Dialog::Recover(_) => {
                    let title = "Recover unsaved work?";
                    widgets::title(ui, icons::CLOCK_COUNTER_CLOCKWISE, YELLOW, title);
                    ui.label("The editor was closed without saving, but it kept a copy.");
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        let icon = icons::CLOCK_COUNTER_CLOCKWISE;
                        if widgets::primary(ui, icon, "Recover", true).clicked() {
                            recover = Some(true);
                        }
                        if widgets::secondary(ui, "", "Discard").clicked() {
                            recover = Some(false);
                        }
                    });
                    recover.is_none()
                }
            }
        });
        let cancelled = modal.should_close() && !matches!(dialog, Dialog::Recover(_));
        if let Some(target) = export {
            self.export_asking(target);
        }
        if let Some(yes) = recover {
            if let (true, Dialog::Recover(recovery)) = (yes, dialog) {
                self.recover(*recovery);
            } else {
                self.forget_recovery();
            }
        } else if modal.inner && !cancelled && self.dialog.is_none() {
            self.dialog = Some(dialog);
        } else if matches!(dialog, Dialog::Sprite) {
            self.close_sprite();
        }
    }
}

/// How high a row of the hierarchy is.
const ROW: f32 = 26.0;
/// How wide the eye at the end of a row is.
const EYE: f32 = 28.0;

fn eye_of(off: bool) -> &'static str {
    match off {
        true => icons::EYE_SLASH,
        false => icons::EYE,
    }
}

fn eye_hint(off: bool) -> &'static str {
    match off {
        true => "Switched off: neither seen, heard nor touched. Click to switch it on",
        false => "Switch it off, with everything inside. Scripts can switch it on in the game",
    }
}

/// The top of the inspector: a picture or an icon, and beside it what is
/// shown.
fn head<R>(
    ui: &mut Ui,
    (icon, color): (&str, Color32),
    picture: Option<egui::TextureId>,
    content: impl FnOnce(&mut Ui) -> R,
) -> R {
    let frame = egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 10));
    let shown = frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let place = widgets::badge(ui, icon, color, 50.0);
            if let Some(picture) = picture {
                let source = egui::load::SizedTexture::new(picture, place.size());
                egui::Image::new(source)
                    .corner_radius(7.0)
                    .paint_at(ui, place);
            }
            ui.vertical(|ui| {
                ui.add_space(3.0);
                content(ui)
            })
            .inner
        })
        .inner
    });
    shown.inner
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

/// How wide and how high the list of a "Replace with…" menu gets.
const REPLACE_WIDTH: f32 = 240.0;
const REPLACE_HEIGHT: f32 = 300.0;
/// From how many choices on such a menu has a search field.
const SEARCH_FROM: usize = 8;

/// A row for each part of the picture. What was set on its own can go with the
/// quality again.
fn quality_details(ui: &mut Ui, quality: &mut Quality, spots: &mut Vec<(String, Rect)>) {
    ui.spacing_mut().item_spacing.y = 4.0;
    egui::Grid::new("quality details")
        .num_columns(3)
        .min_row_height(32.0)
        .show(ui, |ui| {
            for part in QualityPart::ALL {
                let (icon, color, name, hint) = part_words(part);
                ui.label(widgets::label(icon, color, name))
                    .on_hover_text(hint);
                ui.horizontal(|ui| {
                    widgets::group(ui, |ui| {
                        for detail in part.choices() {
                            let name = detail_words(part, *detail);
                            let button = Button::new("", hint).text(name);
                            let button = button.on(quality.part(part) == *detail).show(ui);
                            spots.push((format!("{} {name}", part.name()), button.rect));
                            if button.clicked() {
                                quality.set_part(part, Some(*detail));
                            }
                        }
                    });
                    let smaller = part == QualityPart::Resolution && quality.auto_resolution < 1.0;
                    if smaller && quality.auto_tune && quality.own_part(part).is_none() {
                        let now = format!("Now {:.0} %", quality.resolution() * 100.0);
                        let label = ui.label(widgets::label(icons::MAGIC_WAND, BLUE, &now));
                        let hint = "Auto made the picture smaller, because the game was slow. \
                                Choose a size to keep that one.";
                        spots.push(("resolution now".into(), label.on_hover_text(hint).rect));
                    }
                });
                if quality.own_part(part).is_some() {
                    let back = Button::new(icons::ARROW_COUNTER_CLOCKWISE, "As the quality has it");
                    if back.show(ui).clicked() {
                        quality.set_part(part, None);
                    }
                }
                ui.end_row();
            }
        });
}

fn part_words(part: QualityPart) -> (&'static str, Color32, &'static str, &'static str) {
    match part {
        QualityPart::Resolution => (
            icons::FRAME_CORNERS,
            BLUE,
            "Resolution",
            "How much of the window's width and height is drawn. The rest is stretched. Auto \
             makes it smaller when a 3D game is slow. Texts and buttons stay sharp.",
        ),
        QualityPart::Antialiasing => (
            icons::LINE_SEGMENTS,
            BLUE,
            "Antialiasing",
            "Edges without stairs. Fast smooths the finished picture, 4x takes four samples \
             along edges, and Best does both on a picture that is drawn larger.",
        ),
        QualityPart::Shadows => (
            icons::CIRCLE_HALF,
            YELLOW,
            "Shadows",
            "How sharp shadows are.",
        ),
        QualityPart::Water => (
            icons::WAVES,
            CYAN,
            "Water",
            "Ripples, the lace of the foam, and the light that waves throw on the ground.",
        ),
        QualityPart::Snow => (
            icons::SNOWFLAKE,
            CYAN,
            "Snow",
            "Bumps, cracks deep in the ice, and glitter.",
        ),
        QualityPart::Plants => (
            icons::PLANT,
            GREEN,
            "Plants",
            "How much grass is drawn, and how far away it thins out.",
        ),
        QualityPart::Ground => (
            icons::MOUNTAINS,
            GREEN,
            "Ground",
            "Stones that stand out of the ground from High on, and from farther away with Ultra.",
        ),
        QualityPart::SoftEdges => (
            icons::INTERSECT,
            GREEN,
            "Soft edges",
            "Colors run into each other where things touch: sand climbs up a rock. High and \
             Ultra cost a lot, so every quality but Lowest has it on Low.",
        ),
        QualityPart::CornerShade => (
            icons::CUBE_FOCUS,
            GRAY,
            "Corner shade",
            "Darker corners, where little light gets in.",
        ),
        QualityPart::Glow => (
            icons::SPARKLE,
            YELLOW,
            "Glow",
            "What is bright shines over its edges.",
        ),
        QualityPart::Reflections => (
            icons::FLIP_VERTICAL,
            CYAN,
            "Reflections",
            "Mirror images on water and polished things. Medium shows what is on the \
             screen, High also what is around the camera, and Ultra shows that finer.",
        ),
        QualityPart::Clouds => (icons::CLOUD, BLUE, "Clouds", "How fine clouds are."),
        QualityPart::Models => (
            icons::POLYGON,
            APRICOT,
            "Models",
            "How far away models keep all their triangles.",
        ),
    }
}

fn detail_words(part: QualityPart, detail: Detail) -> &'static str {
    match (part, detail) {
        (_, Detail::Off) => "Off",
        (QualityPart::CornerShade | QualityPart::Glow, _) => "On",
        (QualityPart::Resolution, Detail::Low) => "50 %",
        (QualityPart::Resolution, Detail::Medium) => "75 %",
        (QualityPart::Resolution, _) => "100 %",
        (QualityPart::Antialiasing, Detail::Low) => "Fast",
        (QualityPart::Antialiasing, Detail::High) => "4x",
        (QualityPart::Antialiasing, _) => "Best",
        (_, Detail::Low) => "Low",
        (_, Detail::Medium) => "Medium",
        (_, Detail::High) => "High",
        (_, Detail::Ultra) => "Ultra",
    }
}

fn texture_words(size: TextureSize) -> &'static str {
    match size {
        TextureSize::Auto => "Auto",
        TextureSize::Full => "Full size",
        TextureSize::Half => "Half",
        TextureSize::Quarter => "Quarter",
    }
}

/// A choice of how many pictures a second there are at most. 0 is no limit.
fn frames(ui: &mut Ui, id: &str, most: &mut u32, choices: &[u32], hint: &str) {
    let words = |most: u32| match most {
        0 => "No limit".to_string(),
        most => format!("{most} a second"),
    };
    let list = widgets::combo(id).selected_text(words(*most));
    let shown = list.show_ui(ui, |ui| {
        for &choice in choices {
            ui.selectable_value(most, choice, words(choice));
        }
    });
    shown.response.on_hover_text(hint);
}

/// The name of a quality, and what it leaves out.
fn quality_words(level: QualityLevel) -> (&'static str, &'static str) {
    match level {
        QualityLevel::Lowest => (
            "Lowest",
            "For computers on which Low is still slow: half the width and height, no shadows \
             and no soft edges.",
        ),
        QualityLevel::Low => (
            "Low",
            "For old laptops and phones: a smaller picture that is stretched, small shadows, \
             plain water and snow, less grass, and no corner shade, mirror images or glow.",
        ),
        QualityLevel::Medium => (
            "Medium",
            "Corner shade and glow, but no mirror images, smaller shadows, and models with \
             fewer triangles from nearer on.",
        ),
        QualityLevel::High => ("High", "Everything the scene asks for."),
        QualityLevel::Ultra => (
            "Ultra",
            "Everything, with the largest shadows, and models with all their triangles from further away.",
        ),
    }
}

enum Answer {
    Waiting,
    Cancelled,
    Name(String),
}

/// Asks for a name that can be used for a file.
fn ask_name(
    ui: &mut Ui,
    (icon, color, title): (&str, Color32, &str),
    name: &mut String,
    more: impl FnOnce(&mut Ui),
) -> Answer {
    widgets::title(ui, icon, color, title);
    let field = egui::TextEdit::singleline(name)
        .margin(egui::Margin::symmetric(10, 7))
        .desired_width(f32::INFINITY);
    let field = ui.add(field);
    let entered = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    ui.add_space(4.0);
    more(ui);
    ui.add_space(12.0);
    let forbidden = |c: char| c.is_control() || r#"\/:*?"<>|."#.contains(c);
    let usable = !name.trim().is_empty() && !name.contains(forbidden);
    ui.horizontal(|ui| {
        let create = widgets::primary(ui, icons::CHECK_CIRCLE, "Create", usable);
        if create.clicked() || (entered && usable) {
            return Answer::Name(name.trim().into());
        }
        if widgets::secondary(ui, "", "Cancel").clicked() {
            return Answer::Cancelled;
        }
        Answer::Waiting
    })
    .inner
}

/// Used by tests and pictures to find an object by name.
pub fn find_by_name(document: &Document, name: &str) -> Option<Id> {
    let is_it = |id: &&Id| document.get(**id).is_some_and(|node| node.name == name);
    document.ids().iter().find(is_it).copied()
}
