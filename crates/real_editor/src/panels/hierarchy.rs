//! The list of all objects, and its menus.

use super::{create_menu, DraggedNodes};
use crate::alone::Room;
use crate::console::{self, About};
use crate::document::Id;
use crate::icons;
use crate::theme::*;
use crate::widgets::{self, Tool as Button};
use crate::workspace::{file_label, Action, Tab, Workspace};
use egui::containers::menu::{MenuConfig, SubMenuButton};
use egui::{pos2, vec2, Align2, Color32, Key, Rect, RichText, Sense, Ui};
use real_runtime::AssetKind;
use real_script::Scripts;
use std::collections::HashMap;

impl Workspace {
    pub(super) fn hierarchy_tab(&mut self, ui: &mut Ui) {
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
        let now = ui.input(|input| input.time);
        let pinged = match &mut self.listed.ping {
            Some((id, since @ None)) => {
                *since = Some(now);
                Some(*id)
            }
            _ => None,
        };
        let reveal = pinged.or(newest.filter(|_| newest != self.listed.selection));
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

    /// Selects the object that a message in the console is about, and shows where it is.
    pub(super) fn find_object_of(&mut self, text: &str, about: Option<About>, look: bool) {
        let open = self.open_name();
        let named = about.filter(|about| about.file == open);
        let named = named.and_then(|about| about.id);
        // Such as a mistake that was found before the script ran.
        let uses = |id: &Id| {
            let file = console::script_of(text)?;
            let scripts = self.document.get(*id)?.components.get("Scripts")?;
            let scripts = scripts.clone().into_rust::<Scripts>().ok()?;
            scripts
                .0
                .iter()
                .any(|script| script.file == file)
                .then_some(())
        };
        let ids = || self.document.ids().iter().copied();
        let found = named.or_else(|| ids().find(|id| uses(id).is_some()));
        let Some(id) = found.filter(|id| self.document.get(*id).is_some()) else {
            return;
        };
        self.select(id, false);
        // What is searched for there may hide it.
        self.filter.clear();
        self.listed.ping = Some((id, None));
        if self.alone.room == Room::Panel {
            self.show = Some(Tab::Hierarchy);
        }
        if look {
            self.run(Action::Focus);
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

        if let Some((_, Some(since))) = self.listed.ping.filter(|ping| ping.0 == id) {
            let age = (ui.input(|input| input.time) - since) as f32 / PING;
            if age < 1.0 {
                // Twice bright, and weaker towards the end.
                let light = (age * std::f32::consts::TAU).cos() * 0.5 + 0.5;
                let color = WARN.gamma_multiply(light * (1.0 - age * 0.5));
                painter.rect_filled(rect, 3.0, color.gamma_multiply(0.45));
                let line = egui::Stroke::new(2.0, color);
                painter.rect_stroke(rect, 3.0, line, egui::StrokeKind::Inside);
                ui.ctx().request_repaint();
            } else {
                self.listed.ping = None;
            }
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
    pub(super) fn object_menu(&mut self, ui: &mut Ui, id: Id, actions: &mut Vec<Action>) {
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
                let is_replaceable = crate::workspace::can_be_replaced(&node);
                if is_replaceable || node.components.contains_key("GeometryNodes") {
                    let save = Action::SaveModel(id);
                    item(ui, icons::FLOPPY_DISK, "Save as model (.glb)", "", save);
                }
                if is_replaceable {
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
                "" => format!("{count} {objects} with the same settings"),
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
}

/// How high a row of the hierarchy is.
const ROW: f32 = 26.0;

/// How many seconds a row lights up that was looked for.
const PING: f32 = 1.4;

/// How wide the eye at the end of a row is.
const EYE: f32 = 28.0;

pub(super) fn eye_of(off: bool) -> &'static str {
    match off {
        true => icons::EYE_SLASH,
        false => icons::EYE,
    }
}

pub(super) fn eye_hint(off: bool) -> &'static str {
    match off {
        true => "Switched off: neither seen, heard nor touched. Click to switch it on",
        false => "Switch it off, with everything inside. Scripts can switch it on in the game",
    }
}

/// How wide and how high the list of a "Replace with…" menu gets.
const REPLACE_WIDTH: f32 = 240.0;

const REPLACE_HEIGHT: f32 = 300.0;

/// From how many choices on such a menu has a search field.
const SEARCH_FROM: usize = 8;
