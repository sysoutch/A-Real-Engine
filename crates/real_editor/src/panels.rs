//! What the panels of an open project show.

mod dialogs;
mod game;
mod hierarchy;
mod made_with;
mod project;
mod scene;
mod selected;

use egui::{pos2, Color32, Key, KeyboardShortcut, Modifiers, PointerButton, Rect, Ui};
use real_runtime::AssetKind;

use crate::alone::Room;
use crate::console;
use crate::document::{Document, Id};
use crate::gizmo::Tool;
use crate::icons;
use crate::inspector::readable;
use crate::objects::TEMPLATES;
use crate::theme::*;
use crate::widgets;
use crate::workspace::{Action, Tab, Workspace};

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
            Tab::Input => self.input_tab(ui),
            Tab::Hierarchy => self.hierarchy_tab(ui),
            Tab::Inspector => self.inspector_tab(ui),
            Tab::Assets => self.assets_tab(ui),
            Tab::Library => self.library_tab(ui),
            Tab::Interface => self.parts_tab(ui),
            Tab::Console => match console::ui(ui, &mut self.spots) {
                Some(console::Wanted::Node(file, node)) => {
                    self.open_nodes(&file);
                    self.nodes.wanted = Some(node);
                }
                Some(console::Wanted::Object { text, about, look }) => {
                    self.find_object_of(&text, about, look);
                }
                None => {}
            },
        }
    }

    fn on_tab_button(&mut self, tab: &mut Tab, response: &egui::Response) {
        self.spots.push((format!("tab {tab:?}"), response.rect));
        if response.double_clicked() {
            self.toggle_window(Some(*tab));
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
        if self.dialog.is_some() || self.choosing.is_open() || self.exporting.is_some() {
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
        let playing = self.play.is_some().then_some(Tab::Game);
        if pressed(&KeyboardShortcut::new(Modifiers::SHIFT, Key::F11)) {
            self.toggle_window(playing);
        } else if pressed(&KeyboardShortcut::new(Modifiers::NONE, Key::F11)) {
            self.toggle_screen(playing);
        }
        let escape = context.input(|input| input.key_pressed(Key::Escape));
        if escape && self.play.is_some() && self.game_focus {
            self.game_focus = false;
        } else if escape && !self.uses_escape(context) && self.let_go_of_point() {
            // The next Escape is for the window.
        } else if escape && self.alone.room == Room::Screen && !self.uses_escape(context) {
            self.toggle_screen(None);
        }
        if context.text_edit_focused() || self.game_focus || self.rename.is_some() {
            return;
        }
        if self.input.takes_keys() {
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

    /// Whether the key closes something else first.
    fn uses_escape(&self, context: &egui::Context) -> bool {
        context.text_edit_focused()
            || self.rename.is_some()
            || self.input.takes_keys()
            || self.nodes.takes_keys()
            || self.camera.two_d && self.tool == Tool::Shape
            || egui::Popup::is_any_open(context)
    }

    fn show_view(&mut self, ui: &Ui, index: usize, rect: Rect) {
        let pixels = ui.pixels_per_point();
        let size = |points: f32| (points * pixels).round().max(1.0) as u32;
        let view = &mut self.views[index];
        view.size = (size(rect.width()), size(rect.height()));
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter()
            .image(view.texture, rect, whole, Color32::WHITE);
    }
}

/// Used by tests and pictures to find an object by name.
pub fn find_by_name(document: &Document, name: &str) -> Option<Id> {
    let is_it = |id: &&Id| document.get(**id).is_some_and(|node| node.name == name);
    document.ids().iter().find(is_it).copied()
}
