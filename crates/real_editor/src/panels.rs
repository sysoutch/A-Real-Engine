//! What the panels of an open project show.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use egui::containers::menu::{MenuConfig, SubMenuButton};
use egui::{
    pos2, vec2, Align2, Color32, FontId, Key, KeyboardShortcut, Modifiers, PointerButton, Rect,
    RichText, Sense, Ui,
};
use real_engine::prelude::{
    Entity, GlobalTransform, Quality, QualityLevel, TextureSize, Vec2, Vec3,
};
use real_runtime::AssetKind;

use crate::console;
use crate::document::{Document, Id};
use crate::gizmo::{Setup, Tool};
use crate::icons;
use crate::inspector::{self, readable, Fields};
use crate::objects::TEMPLATES;
use crate::overlay;
use crate::scripts::choose_language;
use crate::templates;
use crate::workspace::{file_label, Action, Dialog, Next, Tab, Workspace};

const PLAYING: Color32 = Color32::from_rgb(90, 200, 120);
const ASSISTANT: Color32 = Color32::from_rgb(120, 180, 255);

/// Entities dragged out of the hierarchy.
struct DraggedNodes(Vec<Id>);
/// A file dragged out of the asset list.
struct DraggedAsset(AssetKind, String);

impl egui_dock::TabViewer for Workspace {
    type Tab = Tab;

    fn id(&mut self, tab: &mut Tab) -> egui::Id {
        egui::Id::unique(*tab)
    }

    fn title(&mut self, tab: &mut Tab) -> egui::WidgetText {
        format!("{tab:?}").into()
    }

    fn ui(&mut self, ui: &mut Ui, tab: &mut Tab) {
        match tab {
            Tab::Scene => self.scene_tab(ui),
            Tab::Game => self.game_tab(ui),
            Tab::Hierarchy => self.hierarchy_tab(ui),
            Tab::Inspector => self.inspector_tab(ui),
            Tab::Assets => self.assets_tab(ui),
            Tab::Console => console::ui(ui),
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

fn create_menu(ui: &mut Ui, parent: Option<Id>, actions: &mut Vec<Action>) {
    let mut groups: Vec<&str> = TEMPLATES.iter().map(|template| template.group).collect();
    groups.dedup();
    for group in groups {
        let mut items = |ui: &mut Ui| {
            for template in TEMPLATES.iter().filter(|template| template.group == group) {
                if ui.button(template.name).clicked() {
                    actions.push(Action::Create(template.name, parent));
                    ui.close();
                }
            }
        };
        if group.is_empty() {
            items(ui);
        } else {
            ui.menu_button(group, items);
        }
    }
    ui.menu_button("Particles", |ui| {
        for (name, _) in real_particles::presets::ALL {
            if ui.button(readable(name)).clicked() {
                actions.push(Action::Effect(name, parent));
                ui.close();
            }
        }
    });
}

impl Workspace {
    fn run_all(&mut self, actions: Vec<Action>) {
        for action in actions {
            self.run(action);
        }
    }

    // ------------------------------------------------------------------ top bar

    pub fn top_bar(&mut self, ui: &mut Ui) {
        self.spots.clear();
        let mut actions = Vec::new();
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui.button("New scene…").clicked() {
                    self.dialog = Some(Dialog::NewScene("scene".into()));
                    ui.close();
                }
                ui.menu_button("Open scene", |ui| {
                    for (_, name) in self.assets.clone() {
                        let is_scene = AssetKind::of(&name) == Some(AssetKind::Scene);
                        if is_scene && ui.button(file_label(&name)).clicked() {
                            self.go(Next::Scene(name));
                            ui.close();
                        }
                    }
                });
                let save = egui::Button::new("Save").shortcut_text("Ctrl+S");
                if ui.add(save).clicked() {
                    self.save();
                    ui.close();
                }
                ui.separator();
                if ui.button("Worlds…").clicked() {
                    self.worlds.look_again();
                    self.dialog = Some(Dialog::Worlds);
                    ui.close();
                }
                if ui.button("Export for Windows…").clicked() {
                    ui.close();
                    self.export_asking();
                }
                ui.separator();
                if ui.button("Close project").clicked() {
                    self.go(Next::CloseProject);
                    ui.close();
                }
                if ui.button("Quit").clicked() {
                    self.go(Next::Quit);
                    ui.close();
                }
            });
            ui.menu_button("Edit", |ui| {
                let editing = self.play.is_none();
                let item = |ui: &mut Ui, on: bool, name: &str, keys: &str| {
                    let button = egui::Button::new(name).shortcut_text(keys);
                    let clicked = ui.add_enabled(on, button).clicked();
                    if clicked {
                        ui.close();
                    }
                    clicked
                };
                if item(ui, editing && self.can_undo(), "Undo", "Ctrl+Z") {
                    self.undo();
                }
                if item(ui, editing && self.can_redo(), "Redo", "Ctrl+Y") {
                    self.redo();
                }
                ui.separator();
                let some = editing && !self.selection.is_empty();
                if item(ui, some, "Duplicate", "Ctrl+D") {
                    actions.push(Action::Duplicate);
                }
                if item(ui, some, "Delete", "Del") {
                    actions.push(Action::Delete);
                }
                if item(ui, true, "Select all", "Ctrl+A") {
                    actions.push(Action::SelectAll);
                }
            });
            ui.add_enabled_ui(self.play.is_none(), |ui| {
                ui.menu_button("Create", |ui| create_menu(ui, None, &mut actions));
            });

            ui.menu_button("Assistant", |ui| self.assistant_menu(ui));

            ui.separator();
            self.play_buttons(ui);

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let star = if self.is_changed() { " •" } else { "" };
                ui.weak(format!(
                    "{} – {}{star}",
                    self.project.settings.name,
                    file_label(&self.scene_name)
                ));
                if let Some((text, since)) = &self.message {
                    if since.elapsed() < Duration::from_secs(5) {
                        ui.label(RichText::new(text).color(Color32::from_rgb(240, 200, 100)));
                    }
                }
                if let Some((true, did)) = crate::assistant::activity() {
                    let text = did.unwrap_or_else(|| "Assistant".into());
                    ui.label(RichText::new(icons::with(icons::ROBOT, &text)).color(ASSISTANT))
                        .on_hover_text("An assistant is working in this editor");
                }
            });
        });
        self.run_all(actions);
    }

    fn assistant_menu(&mut self, ui: &mut Ui) {
        ui.set_max_width(320.0);
        ui.label(
            "An assistant such as Claude can work in this editor while you watch: build \
             scenes, write scripts and play the game.",
        );
        ui.weak("It needs three small files in the project. New projects have them.");
        ui.separator();
        let button = ui.button(icons::with(icons::ROBOT, "Set up for this project"));
        let hint = "Writes .mcp.json, the real-engine skill and AGENTS.md, and renews the \
                    skill. Your own notes are never changed.";
        if button.on_hover_text(hint).clicked() {
            match crate::assistant::set_up(&self.project.folder) {
                Ok(written) => self.say(written.summary()),
                Err(problem) => {
                    log::error!("{problem}");
                    self.say("Could not set up the assistant, see the console");
                }
            }
            ui.close();
        }
    }

    fn play_buttons(&mut self, ui: &mut Ui) {
        let Some(play) = &mut self.play else {
            let button = ui.button(RichText::new(icons::with(icons::PLAY, "Play")).color(PLAYING));
            if button.on_hover_text("Ctrl+P").clicked() {
                self.start();
            }
            return;
        };
        let mut stop = false;
        let button = ui.button(
            RichText::new(icons::with(icons::STOP, "Stop")).color(Color32::from_rgb(240, 110, 100)),
        );
        if button
            .on_hover_text("Ctrl+P. The scene goes back to how it was.")
            .clicked()
        {
            stop = true;
        }
        ui.toggle_value(&mut play.paused, icons::with(icons::PAUSE, "Pause"));
        if ui
            .add_enabled(
                play.paused,
                egui::Button::new(icons::with(icons::SKIP_FORWARD, "Step")),
            )
            .on_hover_text("Go on by one sixtieth of a second")
            .clicked()
        {
            play.step = true;
        }
        if stop {
            self.stop();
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
            ] {
                if key(shortcut) {
                    self.tool = tool;
                }
            }
            if key(Key::F) {
                actions.push(Action::Focus);
            }
            if key(Key::Delete) && !self.selection.is_empty() {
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

    fn scene_toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            for (tool, name, hint) in [
                (Tool::Select, "Select", "Q"),
                (Tool::Move, "Move", "W"),
                (Tool::Rotate, "Rotate", "E"),
                (Tool::Scale, "Scale", "R"),
            ] {
                ui.selectable_value(
                    &mut self.tool,
                    tool,
                    icons::with(icons::of_tool(tool), name),
                )
                .on_hover_text(hint);
            }
            ui.separator();
            let space = match self.local {
                true => icons::with(icons::CUBE_FOCUS, "Local"),
                false => icons::with(icons::GLOBE, "World"),
            };
            if ui
                .button(space)
                .on_hover_text("Whether handles follow the object or the world")
                .clicked()
            {
                self.local = !self.local;
            }
            ui.toggle_value(&mut self.snap.on, icons::with(icons::MAGNET, "Snap"))
                .on_hover_text("Move in steps. Holding Ctrl does the same.");
            ui.menu_button("Steps", |ui| {
                let snap = &mut self.snap;
                for (name, value, end) in [
                    ("Move", &mut snap.distance, " m"),
                    ("Rotate", &mut snap.degrees, "°"),
                    ("Scale", &mut snap.scale, ""),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(name);
                        ui.add(
                            egui::DragValue::new(value)
                                .range(0.01..=180.0)
                                .speed(0.05)
                                .suffix(end),
                        );
                    });
                }
            });
            ui.separator();
            ui.toggle_value(&mut self.camera.two_d, "2D");
            ui.toggle_value(&mut self.grid, icons::with(icons::GRID_FOUR, "Grid"));
            ui.toggle_value(
                &mut self.animate,
                icons::with(icons::PERSON_SIMPLE_RUN, "Animate"),
            )
            .on_hover_text("Show how models move while editing");
        });
    }

    fn scene_tab(&mut self, ui: &mut Ui) {
        self.scene_toolbar(ui);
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
        if self.grid {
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
        overlay::selection(
            &mut self.picker,
            live,
            &self.selection,
            aspect,
            &mut self.lines,
        );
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
            painter.circle_filled(at, 13.0, Color32::from_black_alpha(110));
            painter.text(
                at,
                Align2::CENTER_CENTER,
                icon,
                FontId::proportional(17.0),
                Color32::from_rgb(250, 225, 140),
            );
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
        if editing {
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

        if let (true, Some(at)) = (response.clicked(), response.interact_pointer_pos()) {
            let on_handle = editing && self.gizmo.is_over(&setup, &self.document, at);
            if !on_handle {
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
        if let (Some(asset), Some(at)) = (
            response.dnd_release_payload::<DraggedAsset>(),
            response.hover_pos().or(pointer),
        ) {
            if editing {
                let onto = self.picker.pick(&mut self.live, &screen, at);
                let ray = screen.ray(at);
                let normal = if self.camera.two_d { Vec3::Z } else { Vec3::Y };
                let place = ray
                    .plane(Vec3::ZERO, normal)
                    .filter(|place| place.distance(screen.eye) < 200.0 || self.camera.two_d)
                    .unwrap_or_else(|| self.camera.focus());
                self.drop_asset(asset.0, &asset.1, place, onto);
            }
        }
    }

    /// Shows the scene as a weaker or stronger computer would.
    fn game_toolbar(&mut self, ui: &mut Ui) {
        let shown = self.quality_shown();
        let mut wanted = shown;
        ui.horizontal(|ui| {
            ui.label(icons::with(icons::GAUGE, "Quality"))
                .on_hover_text(
                    "How much the picture may cost. Every player sets this for their own \
                 computer, so it is not saved with the scene.",
                );
            for level in QualityLevel::ALL {
                let (name, hint) = quality_words(level);
                let button = ui.selectable_value(&mut wanted.level, level, name);
                self.spots.push((format!("quality {name}"), button.rect));
                button.on_hover_text(hint);
            }
            ui.separator();
            let auto = ui.toggle_value(
                &mut wanted.auto_tune,
                icons::with(icons::MAGIC_WAND, "Auto"),
            );
            self.spots.push(("quality Auto".into(), auto.rect));
            auto.on_hover_text(format!(
                "While the game plays, the quality steps down one level when the picture \
                 stays below {} pictures a second. It never steps up by itself.",
                Quality::SLOWEST
            ));
            ui.separator();
            ui.label("Images").on_hover_text(
                "How large the images on models are. Smaller ones need less memory of the \
                 graphics card. Auto goes with the quality: a quarter on Low, half on Medium.",
            );
            egui::ComboBox::from_id_salt("texture size")
                .selected_text(texture_words(wanted.textures))
                .width(80.0)
                .show_ui(ui, |ui| {
                    for size in TextureSize::ALL {
                        ui.selectable_value(&mut wanted.textures, size, texture_words(size));
                    }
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
                let line = egui::Stroke::new(2.0, PLAYING);
                ui.painter()
                    .rect_stroke(rect, 0.0, line, egui::StrokeKind::Inside);
            }
        } else {
            let pointer = ui.input(|input| input.pointer.latest_pos());
            let dropped = response.dnd_release_payload::<DraggedAsset>();
            if let (Some(asset), Some(at)) = (dropped, response.hover_pos().or(pointer)) {
                let place = (at - rect.min) * ui.pixels_per_point();
                let onto = self.element_at(Vec2::new(place.x, place.y));
                let at = self.dropped_at(rect, at);
                self.drop_on_interface(asset.0, &asset.1, at, onto);
            }
            self.edit_interface(ui, &response, rect);
        }
        let world = &mut self.shown().app.world;
        let cameras = world
            .query::<&real_engine::render::Camera>()
            .iter(world)
            .count();
        if cameras == 0 {
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                "The scene has no camera. Add one with Create > Camera.",
                FontId::proportional(15.0),
                Color32::GRAY,
            );
        }
    }

    // ---------------------------------------------------------------- hierarchy

    fn hierarchy_tab(&mut self, ui: &mut Ui) {
        let mut actions = Vec::new();
        ui.horizontal(|ui| {
            ui.add_enabled_ui(self.play.is_none(), |ui| {
                ui.menu_button(icons::PLUS, |ui| create_menu(ui, None, &mut actions))
                    .response
                    .on_hover_text("Create an object");
            });
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text("Search")
                    .desired_width(f32::INFINITY),
            );
        });
        ui.separator();

        let newest = self.selection.last().copied();
        let reveal = newest.filter(|_| newest != self.listed.selection);
        self.listed.selection = newest;
        if let Some(id) = reveal {
            self.open_down_to(id);
        }
        let tree = self.document.tree();
        let rows = self.visible_rows(&tree);
        let height = ui.spacing().interact_size.y.max(20.0);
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
            self.listed.rows = range.clone();
            for &(id, depth) in &rows[range] {
                let has_children = tree.contains_key(&Some(id)) && self.filter.is_empty();
                self.row(ui, id, depth, height, has_children, &mut actions, &mut drop);
            }
            // The empty space below the rows.
            let rest = ui.available_size().max(vec2(0.0, 24.0));
            let (_, empty) = ui.allocate_exact_size(rest, Sense::click());
            if empty.clicked() {
                self.selection.clear();
                self.material = None;
            }
            if let Some(nodes) = empty.dnd_release_payload::<DraggedNodes>() {
                drop = Some((nodes.0.clone(), None, None));
            }
            empty.context_menu(|ui| create_menu(ui, None, &mut actions));
        });
        if let (Some((ids, parent, before)), None) = (drop, &self.play) {
            self.document.reparent(&ids, parent, before);
        }
        self.run_all(actions);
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
        let left = rect.left() + 4.0 + depth as f32 * 14.0;
        let painter = ui.painter().clone();
        let selected = self.selection.contains(&id);
        if selected {
            painter.rect_filled(rect, 3.0, ui.visuals().selection.bg_fill);
        } else if response.hovered() {
            painter.rect_filled(rect, 3.0, ui.visuals().widgets.hovered.weak_bg_fill);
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
                FontId::proportional(12.0),
                ui.visuals().weak_text_color(),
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
            ("", _) => ("(no name)", ui.visuals().weak_text_color()),
            (name, Some(_)) => (name, Color32::from_rgb(125, 180, 255)),
            (name, None) if selected => (name, Color32::WHITE),
            (name, None) => (name, ui.visuals().text_color()),
        };
        let font = egui::TextStyle::Body.resolve(ui.style());
        let icon = icons::of_node(&node);
        let pale = ui.visuals().weak_text_color();
        let place = text.left_center();
        painter.text(place, Align2::LEFT_CENTER, icon, font, pale);
        painter.with_clip_rect(text).text(
            place + vec2(20.0, 0.0),
            Align2::LEFT_CENTER,
            name,
            egui::TextStyle::Body.resolve(ui.style()),
            color,
        );

        if response.double_clicked() {
            actions.push(Action::Focus);
        } else if response.clicked() {
            let add = ui.input(|input| input.modifiers.command);
            self.select(id, add);
        }
        if response.secondary_clicked() && !selected {
            self.select(id, false);
        }
        response.context_menu(|ui| {
            let mut item = |ui: &mut Ui, name: &str, action: Action| {
                if ui.button(name).clicked() {
                    actions.push(action);
                    ui.close();
                }
            };
            item(ui, "Focus", Action::Focus);
            item(ui, "Rename", Action::Rename(id));
            item(ui, "Duplicate", Action::Duplicate);
            item(ui, "Delete", Action::Delete);
            match &node.prefab {
                Some(prefab) => {
                    item(ui, "Unpack into parts", Action::Unpack(id));
                    ui.separator();
                    self.replace_menu(ui, id, prefab, actions);
                }
                None => item(ui, "Save as prefab", Action::MakePrefab(id)),
            }
            ui.separator();
            ui.menu_button("Create inside", |ui| create_menu(ui, Some(id), actions));
        });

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
        if let Some(nodes) = response.dnd_release_payload::<DraggedNodes>() {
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

    /// The entries of an object's menu that make it use another prefab or
    /// model.
    fn replace_menu(&mut self, ui: &mut Ui, id: Id, prefab: &str, actions: &mut Vec<Action>) {
        let partner = self.partner(prefab);
        if let Some((name, low)) = &partner {
            let label = match low {
                true => "Replace with low-poly version",
                false => "Replace with full version",
            };
            let button = ui.button(label);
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
            let button = SubMenuButton::new(title).config(stays_open());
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
            let from = file_label(prefab);
            ui.add(
                egui::Label::new(
                    RichText::new(format!("{count} {objects} made from {from}")).weak(),
                )
                .truncate(),
            );
        }
        // For a single object, the same is one step up in the menu.
        if let (true, Some((name, low))) = (all, partner) {
            let label = match low {
                true => "Low-poly version",
                false => "Full version",
            };
            let label = icons::with(icons::ARROWS_LEFT_RIGHT, label);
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
            let field = egui::TextEdit::singleline(&mut self.replace_search.1)
                .hint_text(icons::with(icons::MAGNIFYING_GLASS, "Search"))
                .margin(egui::Margin::symmetric(6, 4))
                .desired_width(f32::INFINITY);
            let field = ui.add(field);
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
                    let label = icons::with(icons::of_asset(*kind), &file_label(name));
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
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                if self.play.is_some() {
                    ui.colored_label(PLAYING, "The game is running. Stop it to edit.");
                    ui.disable();
                }
                if let Some(name) = self.material.clone() {
                    self.material_inspector(ui, &name);
                } else if let Some(&id) = self.selection.last() {
                    self.entity_inspector(ui, id);
                } else {
                    self.scene_inspector(ui);
                }
            });
    }

    fn material_inspector(&mut self, ui: &mut Ui, name: &str) {
        ui.heading(file_label(name));
        let Some(file) = self.document.materials.get(name) else {
            ui.label(match name.split_once('#') {
                Some((model, _)) => format!("This material belongs to {model}."),
                None => "This material comes with the engine.".into(),
            });
            if ui.button("Make a copy to change").clicked() {
                self.new_material(Some(name));
            }
            return;
        };
        ui.weak(name);
        let mut changed = (**file).clone();
        inspector::material(ui, &mut changed, &self.names.images);
        if changed != **file {
            self.document
                .materials
                .insert(name.into(), Arc::new(changed));
        }
    }

    fn scene_inspector(&mut self, ui: &mut Ui) {
        ui.heading("Scene");
        let mut environment = (*self.document.environment).clone();
        let sky = inspector::environment(ui, &mut environment, &self.names.images);
        if environment != *self.document.environment {
            self.document.environment = Arc::new(environment);
        }
        if let Some(sky) = sky {
            self.document.set_sky(sky);
        }
        ui.add_space(12.0);
        ui.heading("Project");
        let mut settings = self.project.settings.clone();
        egui::Grid::new("project").num_columns(2).show(ui, |ui| {
            ui.label("Name");
            ui.text_edit_singleline(&mut settings.name);
            ui.end_row();
            ui.label("First scene");
            egui::ComboBox::from_id_salt("first scene")
                .selected_text(file_label(&settings.main_scene))
                .show_ui(ui, |ui| {
                    for (_, name) in self.assets.iter().filter(|a| a.0 == AssetKind::Scene) {
                        let label = file_label(name);
                        ui.selectable_value(&mut settings.main_scene, name.clone(), label);
                    }
                });
            ui.end_row();
            ui.label("2D game");
            ui.checkbox(&mut settings.two_d, "");
            ui.end_row();
            ui.label("Platforms");
            ui.horizontal(|ui| {
                for platform in templates::PLATFORMS {
                    let mut wanted = settings.platforms.contains(&platform);
                    let icon = icons::of_platform(platform);
                    let label = icons::with(icon, templates::platform_label(platform));
                    let only_one = wanted && settings.platforms.len() == 1;
                    let toggle = ui.add_enabled(!only_one, egui::Button::selectable(wanted, label));
                    if toggle
                        .on_disabled_hover_text("A game needs at least one platform.")
                        .clicked()
                    {
                        wanted = !wanted;
                        settings.platforms.retain(|other| *other != platform);
                        if wanted {
                            settings.platforms.push(platform);
                        }
                    }
                }
            });
            ui.end_row();
            ui.label("Pixel art");
            ui.checkbox(&mut settings.pixel_art, "")
                .on_hover_text("Keep hard pixel edges. Applies when the project is opened again.");
            ui.end_row();
            ui.label("Fix mouse jumps");
            ui.checkbox(&mut settings.fix_mouse_jumps, "").on_hover_text(
                "Browsers sometimes report a mouse movement that never happened, and the view snaps around. This leaves such jumps out. Only matters for games in a browser.",
            );
            ui.end_row();
        });
        if settings != self.project.settings {
            self.project.settings = settings;
            if let Err(error) = self.project.save() {
                log::error!("{error}");
            }
        }
        ui.add_space(12.0);
        ui.weak("Select an object to see its settings.");
    }

    fn entity_inspector(&mut self, ui: &mut Ui, id: Id) {
        let Some(node) = self.document.get(id).cloned() else {
            return;
        };
        let mut name = node.name.clone();
        let field = egui::TextEdit::singleline(&mut name)
            .hint_text("Name")
            .desired_width(f32::INFINITY);
        if ui.add(field).changed() {
            self.document.edit(id, |node| node.name = name);
        }
        if self.selection.len() > 1 {
            ui.weak(format!(
                "{} objects selected. This shows the last one.",
                self.selection.len()
            ));
        }
        if let Some(prefab) = &node.prefab {
            ui.colored_label(
                Color32::from_rgb(125, 180, 255),
                format!("From prefab {}", file_label(prefab)),
            );
            ui.weak("Components listed here replace the prefab's own.");
        }
        ui.separator();

        let registry = self.registry();
        let mut names: Vec<&String> = node.components.keys().collect();
        names.sort_by_key(|name| {
            let first = ["Transform", "UiElement", "Scripts"];
            let place = first.iter().position(|first| first == name);
            (place.unwrap_or(first.len()), *name)
        });
        for name in names {
            let text = &node.components[name];
            let state = egui::collapsing_header::CollapsingState::load_with_default_open(
                ui.ctx(),
                egui::Id::unique(("component", name)),
                true,
            );
            let mut remove = false;
            state
                .show_header(ui, |ui| {
                    ui.strong(readable(name));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if name != "Transform" {
                            remove = ui.small_button(icons::X).on_hover_text("Remove").clicked();
                        }
                    });
                })
                .body(|ui| {
                    if name == "Scripts" {
                        self.script_inspector(ui, id, text);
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
                        registry: &registry,
                        names: &self.names,
                        angles: &mut self.angles,
                        owner: id,
                    };
                    if fields.component(ui, name, &mut value, &choices) {
                        match registry.close(name, &value) {
                            Ok(text) => self.document.edit(id, |node| {
                                node.components.insert(name.clone(), text);
                            }),
                            Err(problem) => log::error!("`{name}`: {problem}"),
                        }
                    }
                    if name == "MeshRenderer" {
                        self.material_link(ui, id);
                    }
                });
            if remove {
                self.document.edit(id, |node| {
                    node.components.remove(name);
                });
            }
            ui.separator();
        }

        ui.horizontal(|ui| {
            ui.menu_button(icons::with(icons::PLUS, "Add component"), |ui| {
                egui::ScrollArea::vertical()
                    .max_height(400.0)
                    .show(ui, |ui| {
                        for name in registry.names() {
                            if !node.components.contains_key(name)
                                && ui.button(readable(name)).clicked()
                            {
                                self.add_component(id, name);
                                ui.close();
                            }
                        }
                    });
            });
            if !node.components.contains_key("Scripts") {
                self.script_menu(ui, id);
            }
        });
    }

    fn material_link(&mut self, ui: &mut Ui, id: Id) {
        let renderer = self.document.get(id).and_then(|node| {
            let text = node.components.get("MeshRenderer")?;
            self.registry().open("MeshRenderer", text).ok()
        });
        let Some((real_scene::Value::Struct(_, fields), _)) = renderer else {
            return;
        };
        let material = fields.into_iter().find(|(name, _)| *name == "material");
        if let Some((_, real_scene::Value::Text(name))) = material {
            if ui.button("Edit material").clicked() {
                self.material = Some(name);
            }
        }
    }

    // ------------------------------------------------------------------- assets

    fn assets_tab(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui
                .button(icons::with(icons::DOWNLOAD_SIMPLE, "Import…"))
                .clicked()
            {
                let picked = rfd::FileDialog::new()
                    .add_filter(
                        "Models, images, sounds, fonts and scripts",
                        &[
                            "glb", "gltf", "png", "jpg", "jpeg", "wav", "ogg", "mp3", "flac",
                            "ttf", "otf", "lua", "cs",
                        ],
                    )
                    .pick_files();
                self.import(picked.unwrap_or_default());
            }
            if ui
                .button(icons::with(icons::PALETTE, "New material"))
                .clicked()
            {
                self.new_material(None);
            }
            if ui.button(icons::with(icons::CODE, "New script")).clicked() {
                self.dialog = Some(Dialog::NewScript(
                    "new script".into(),
                    None,
                    self.uses_csharp(),
                ));
            }
            ui.weak(
                "Drag things into the scene. Drop files from your computer here to import them.",
            );
        });
        ui.separator();
        let dropped = ui.input(|input| {
            let files = input.raw.dropped_files.iter();
            files
                .map(|file| file.path().to_path_buf())
                .collect::<Vec<_>>()
        });
        if !dropped.is_empty() {
            self.import(dropped);
        }

        let mut assets = self.assets.clone();
        // Including new ones that are not saved yet.
        assets.retain(|(kind, _)| *kind != AssetKind::Material);
        let materials = self.document.materials.keys().cloned();
        assets.extend(materials.map(|name| (AssetKind::Material, name)));
        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                for (kind, title) in [
                    (AssetKind::Scene, "Scenes"),
                    (AssetKind::Prefab, "Prefabs"),
                    (AssetKind::Model, "Models"),
                    (AssetKind::Material, "Materials"),
                    (AssetKind::Image, "Images"),
                    (AssetKind::Sound, "Sounds"),
                    (AssetKind::Script, "Scripts"),
                    (AssetKind::Font, "Fonts"),
                ] {
                    ui.vertical(|ui| {
                        ui.set_min_width(150.0);
                        ui.strong(title);
                        let mut any = false;
                        for (_, name) in assets.iter().filter(|asset| asset.0 == kind) {
                            any = true;
                            self.asset(ui, kind, name);
                        }
                        if !any {
                            ui.weak("none");
                        }
                    });
                    ui.separator();
                }
            });
        });
    }

    fn asset(&mut self, ui: &mut Ui, kind: AssetKind, name: &str) {
        let selected = match kind {
            AssetKind::Material => self.material.as_deref() == Some(name),
            AssetKind::Scene => self.scene_name == name,
            _ => false,
        };
        let text = icons::with(icons::of_asset(kind), &file_label(name));
        let response = ui
            .add(egui::Button::selectable(selected, text).sense(Sense::click_and_drag()))
            .on_hover_text(name);
        if response.drag_started() {
            response.dnd_set_drag_payload(DraggedAsset(kind, name.into()));
        }
        match kind {
            AssetKind::Material if response.clicked() => self.material = Some(name.into()),
            AssetKind::Scene if response.double_clicked() => self.go(Next::Scene(name.into())),
            AssetKind::Script if response.double_clicked() => self.open_script(name),
            _ => {}
        }
    }

    // ------------------------------------------------------------------ dialogs

    pub fn dialogs(&mut self, context: &egui::Context) {
        self.follow_worlds();
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let mut recover = None;
        // Each button returns whether to keep the dialog open.
        let modal = egui::Modal::new(egui::Id::unique("dialog")).show(context, |ui| {
            ui.set_width(340.0);
            match &mut dialog {
                Dialog::Unsaved(next) => {
                    ui.heading("Save your changes?");
                    ui.label(format!(
                        "{} has unsaved changes.",
                        file_label(&self.scene_name)
                    ));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() {
                            if self.save() {
                                self.go_now(next.clone());
                            }
                            return false;
                        }
                        if ui.button("Don't save").clicked() {
                            self.go_now(next.clone());
                            return false;
                        }
                        !ui.button("Cancel").clicked()
                    })
                    .inner
                }
                Dialog::NewScene(name) => match ask_name(ui, "New scene", name, |_| {}) {
                    Answer::Waiting => true,
                    Answer::Cancelled => false,
                    Answer::Name(name) => {
                        self.go(Next::NewScene(name));
                        false
                    }
                },
                Dialog::NewScript(name, owner, csharp) => {
                    let language = |ui: &mut Ui| choose_language(ui, csharp);
                    match ask_name(ui, "New script", name, language) {
                        Answer::Waiting => true,
                        Answer::Cancelled => false,
                        Answer::Name(name) => {
                            self.new_script(&name, *owner, *csharp);
                            false
                        }
                    }
                }
                Dialog::Worlds => crate::via::show(ui, self),
                Dialog::Exported(result) => crate::export::show(ui, result, self.silent),
                Dialog::Recover(_) => {
                    ui.heading("Recover unsaved work?");
                    ui.label("The editor was closed without saving, but it kept a copy.");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Recover").clicked() {
                            recover = Some(true);
                        }
                        if ui.button("Discard").clicked() {
                            recover = Some(false);
                        }
                    });
                    recover.is_none()
                }
            }
        });
        let cancelled = modal.should_close() && !matches!(dialog, Dialog::Recover(_));
        if let Some(yes) = recover {
            if let (true, Dialog::Recover(recovery)) = (yes, dialog) {
                self.recover(*recovery);
            } else {
                self.forget_recovery();
            }
        } else if modal.inner && !cancelled && self.dialog.is_none() {
            self.dialog = Some(dialog);
        }
    }
}

/// How wide and how high the list of a "Replace with…" menu gets.
const REPLACE_WIDTH: f32 = 240.0;
const REPLACE_HEIGHT: f32 = 300.0;
/// From how many choices on such a menu has a search field.
const SEARCH_FROM: usize = 8;

fn texture_words(size: TextureSize) -> &'static str {
    match size {
        TextureSize::Auto => "Auto",
        TextureSize::Full => "Full size",
        TextureSize::Half => "Half",
        TextureSize::Quarter => "Quarter",
    }
}

/// The name of a quality, and what it leaves out.
fn quality_words(level: QualityLevel) -> (&'static str, &'static str) {
    match level {
        QualityLevel::Low => (
            "Low",
            "For old laptops and phones: a smaller picture that is stretched, small shadows, \
             no corner shade, mirror images or glow, and low-poly models everywhere.",
        ),
        QualityLevel::Medium => (
            "Medium",
            "Corner shade and glow, but no mirror images, smaller shadows, and low-poly \
             models from nearer on.",
        ),
        QualityLevel::High => ("High", "Everything the scene asks for."),
        QualityLevel::Ultra => (
            "Ultra",
            "Everything, with the largest shadows, and full models from further away.",
        ),
    }
}

enum Answer {
    Waiting,
    Cancelled,
    Name(String),
}

/// Asks for a name that can be used for a file.
fn ask_name(ui: &mut Ui, title: &str, name: &mut String, more: impl FnOnce(&mut Ui)) -> Answer {
    ui.heading(title);
    let field = ui.text_edit_singleline(name);
    let entered = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    more(ui);
    ui.add_space(8.0);
    let forbidden = |c: char| c.is_control() || r#"\/:*?"<>|."#.contains(c);
    let usable = !name.trim().is_empty() && !name.contains(forbidden);
    ui.horizontal(|ui| {
        let create = ui.add_enabled(usable, egui::Button::new("Create"));
        if create.clicked() || (entered && usable) {
            return Answer::Name(name.trim().into());
        }
        if ui.button("Cancel").clicked() {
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
