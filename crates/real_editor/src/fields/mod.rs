//! What scripts offer in the inspector: values, other objects, and events with
//! what they call.

mod follow;
mod geometry;
#[cfg(test)]
mod tests;

use std::collections::HashMap;

use bevy_ecs::entity_disabling::Disabled;
use egui::{Color32, DragValue, Response, RichText, Sense, Ui};
use real_engine::prelude::*;
use real_scene::RawValue;
use real_script::links::{self, Tree};
use real_script::{
    engine_functions, Call, EngineFunction, Events, Field, Property, Script, ScriptApi, Scripts,
    MOMENTS,
};

pub use self::follow::follow;
pub(crate) use self::geometry::color_field;
use crate::document::{Document, Id};
use crate::icons;
use crate::inspector::{self, readable};
use crate::live::Live;
use crate::panels::DraggedNodes;
use crate::theme::*;
use crate::widgets::{self, Tool};
use crate::workspace::{file_label, Workspace};

/// What the scene shows, with the parts of prefabs, in the order of the list of
/// objects.
struct Shown<'a> {
    live: &'a mut Live,
    places: HashMap<Id, usize>,
}

impl<'a> Shown<'a> {
    fn new(live: &'a mut Live, document: &Document) -> Self {
        let ids = document.ids().iter().enumerate();
        let places = ids.map(|(place, id)| (*id, place)).collect();
        Self { live, places }
    }
}

impl Tree for Shown<'_> {
    type Id = Entity;

    fn all(&mut self) -> Vec<Entity> {
        let world = &mut self.live.app.world;
        let mut named = world.query_filtered::<Entity, (With<Name>, Allow<Disabled>)>();
        let named: Vec<Entity> = named.iter(world).collect();
        let is_shown = |entity: &Entity| self.live.id_of(*entity).is_some();
        named.into_iter().filter(is_shown).collect()
    }

    fn name(&self, id: Entity) -> &str {
        let name = self.live.app.world.get::<Name>(id);
        name.map_or("", |name| name.as_str())
    }

    fn parent(&self, id: Entity) -> Option<Entity> {
        self.live.app.world.get::<ChildOf>(id).map(ChildOf::parent)
    }

    fn place(&self, id: Entity) -> (u64, usize) {
        let own = self.live.id_of(id);
        let own = own.filter(|own| self.live.entity(*own) == Some(id));
        if let Some(place) = own.and_then(|own| self.places.get(&own)) {
            return (1, *place);
        }
        // Parts of a prefab come before what the scene adds to it.
        let siblings = self.parent(id);
        let siblings = siblings.and_then(|id| self.live.app.world.get::<Children>(id));
        let place = siblings.and_then(|all| all.iter().position(|one| one == id));
        (0, place.unwrap_or(0))
    }
}

/// One line of the menu with all objects.
struct Line {
    entity: Entity,
    name: String,
    depth: usize,
}

const MENU_WIDTH: f32 = 260.0;
const MENU_HEIGHT: f32 = 260.0;
const MENU_ROW: f32 = 26.0;
/// What an object is asked to do, when the values of the event are used.
const FROM_EVENT: &str = "What the event brings";

/// A field that opens a menu: an icon, words that are cut off, and an arrow.
fn slot(ui: &mut Ui, icon: &str, color: Color32, words: &str, bright: bool) -> Response {
    let size = egui::vec2(ui.available_width().max(60.0), ui.spacing().interact_size.y);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter();
    let fill = if response.hovered() { LINE } else { INPUT };
    painter.rect_filled(rect, CORNER, fill);
    let left = rect.left_center() + egui::vec2(15.0, 0.0);
    painter.text(left, egui::Align2::CENTER_CENTER, icon, solid(15.0), color);
    let arrow = rect.right_center() - egui::vec2(12.0, 0.0);
    painter.text(
        arrow,
        egui::Align2::CENTER_CENTER,
        icons::CARET_DOWN,
        font(11.0),
        WEAK,
    );
    let text = widgets::line(ui, words, font(BODY), (size.x - 50.0).max(10.0));
    let at = rect.left_center() + egui::vec2(28.0, -text.size().y * 0.5);
    let color = if bright { TEXT } else { WEAK };
    ui.painter()
        .galley_with_override_text_color(at, text, color);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A line of a menu, over its whole width.
fn row(ui: &mut Ui, icon: &str, color: Color32, words: &str, depth: usize, on: bool) -> Response {
    let size = egui::vec2(ui.available_width(), MENU_ROW);
    let (rect, row) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter();
    if on {
        painter.rect_filled(rect, CORNER, ACCENT_FILL);
    } else if row.hovered() {
        painter.rect_filled(rect, CORNER, LINE);
    }
    let left = 14.0 + depth as f32 * 12.0;
    let at = rect.left_center() + egui::vec2(left, 0.0);
    painter.text(at, egui::Align2::CENTER_CENTER, icon, solid(15.0), color);
    let text = widgets::line(ui, words, font(BODY), size.x - left - 20.0);
    let at = at + egui::vec2(13.0, -text.size().y * 0.5);
    ui.painter().galley_with_override_text_color(at, text, TEXT);
    row.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A menu with a search field. `content` gets the words to look for.
fn search_menu(ui: &mut Ui, id: egui::Id, hint: &str, content: impl FnOnce(&mut Ui, &[String])) {
    ui.set_width(MENU_WIDTH);
    let mut search: String = ui.data(|data| data.get_temp(id)).unwrap_or_default();
    let field = widgets::search(ui, &mut search, hint, MENU_WIDTH);
    let seen = id.with("seen");
    let pass = ui.ctx().cumulative_pass_nr();
    let last: u64 = ui.data(|data| data.get_temp(seen)).unwrap_or(0);
    if last + 1 < pass {
        // Just opened: an old search would only hide things.
        search.clear();
        field.request_focus();
    }
    ui.data_mut(|data| {
        data.insert_temp(seen, pass);
        data.insert_temp(id, search.clone());
    });
    ui.add_space(4.0);
    ui.spacing_mut().item_spacing.y = 0.0;
    let search = search.to_lowercase();
    let words: Vec<String> = search.split_whitespace().map(String::from).collect();
    content(ui, &words);
}

fn has_words(text: &str, words: &[String]) -> bool {
    let text = text.to_lowercase();
    words.iter().all(|word| text.contains(&**word))
}

/// The kinds of value that somebody can type in for a call.
fn value_kinds() -> [(&'static str, &'static str, Color32, Property); 5] {
    [
        ("Number", icons::HASH, GREEN, Property::Number(1.0)),
        ("Text", icons::TEXT_T, PINK, Property::Text(String::new())),
        (
            "Yes or no",
            icons::TOGGLE_RIGHT,
            APRICOT,
            Property::Bool(true),
        ),
        (
            "Place",
            icons::MAP_PIN,
            YELLOW,
            Property::Vector(Vec3::ZERO),
        ),
        ("Object", icons::CUBE, BLUE, Property::Object(String::new())),
    ]
}

fn number_field(ui: &mut Ui, value: &mut f64) {
    inspector::number(ui, DragValue::new(value).speed(0.05).max_decimals(3));
}

fn text_field(ui: &mut Ui, value: &mut String) {
    let width = ui.available_width().min(150.0);
    ui.add(egui::TextEdit::singleline(value).desired_width(width));
}

fn place_field(ui: &mut Ui, value: &mut Vec3) {
    let parts = value.as_mut();
    let count = parts.len();
    for (index, part) in parts.iter_mut().enumerate() {
        let field = DragValue::new(part).speed(0.05).max_decimals(3);
        inspector::axis_field(ui, index, count, field);
    }
}

/// The name of a function as people read it.
fn function_label(function: &str) -> String {
    match function.strip_prefix("object.") {
        Some(own) => readable(own),
        None => readable(function),
    }
}

impl Workspace {
    /// What a field of `owner` leads to in the scene.
    fn linked(&mut self, owner: Id, link: &str) -> Option<Entity> {
        let from = self.live.entity(owner)?;
        links::find(&mut Shown::new(&mut self.live, &self.document), from, link)
    }

    /// How a field of `owner` names another object of the scene.
    pub fn link_between(&mut self, owner: Id, target: Id) -> Option<String> {
        let (from, to) = (self.live.entity(owner)?, self.live.entity(target)?);
        links::link_to(&mut Shown::new(&mut self.live, &self.document), from, to)
    }

    /// Whether a field of `owner` leads to an object that exists.
    pub fn is_linked(&mut self, owner: Id, link: &str) -> bool {
        self.linked(owner, link).is_some()
    }

    fn all_lines(&mut self) -> Vec<Line> {
        let mut shown = Shown::new(&mut self.live, &self.document);
        let all = shown.all();
        let mut lines: Vec<_> = all
            .into_iter()
            .map(|entity| {
                let above = std::iter::successors(Some(entity), |id| shown.parent(*id));
                let mut places: Vec<_> = above.map(|id| shown.place(id)).collect();
                places.reverse();
                let line = Line {
                    entity,
                    name: shown.name(entity).to_string(),
                    depth: places.len() - 1,
                };
                (places, line)
            })
            .collect();
        lines.sort_by(|a, b| a.0.cmp(&b.0));
        lines.into_iter().map(|(_, line)| line).collect()
    }

    /// The icon of an object, or of a part of a prefab.
    fn look_of(&self, entity: Entity) -> (&'static str, Color32) {
        let id = self.live.id_of(entity);
        let id = id.filter(|id| self.live.entity(*id) == Some(entity));
        let node = id.and_then(|id| self.document.get(id));
        node.map_or((icons::CUBE, WEAK), |node| icons::of_node(node))
    }

    /// A field for another object: it opens a list of all objects, and takes
    /// those that are dragged there. `nothing` is what an empty one says.
    fn object_slot(
        &mut self,
        ui: &mut Ui,
        owner: Id,
        spot: &str,
        link: &mut String,
        nothing: &str,
    ) {
        let target = self.linked(owner, link);
        let (icon, color, words) = match (target, link.is_empty()) {
            (_, true) => (icons::CUBE, FAINT, nothing.to_string()),
            (Some(target), _) => {
                let (icon, color) = self.look_of(target);
                (icon, color, link.clone())
            }
            (None, _) => (icons::WARNING, ERROR, format!("{link} is missing")),
        };
        let slot = slot(ui, icon, color, &words, !link.is_empty());
        self.spots.push((spot.to_string(), slot.rect));
        if slot.dnd_hover_payload::<DraggedNodes>().is_some() {
            let line = egui::Stroke::new(2.0, YELLOW);
            let rect = slot.rect;
            ui.painter()
                .rect_stroke(rect, CORNER, line, egui::StrokeKind::Inside);
        }
        if let Some(nodes) = widgets::dropped::<DraggedNodes>(&slot) {
            let new = nodes.0.first().copied();
            if let Some(new) = new.and_then(|id| self.link_between(owner, id)) {
                *link = new;
            } else {
                self.say("Give this object a name first");
            }
        }
        let id = slot.id.with("objects");
        let slot = slot.on_hover_text(match (target, link.is_empty()) {
            (None, false) => "There is no object with this name. Choose another one.",
            _ => "Click to choose, or drag an object from the list of objects here",
        });
        egui::Popup::from_toggle_button_response(&slot)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                search_menu(ui, id, "Search objects", |ui, words| {
                    if words.is_empty() {
                        if row(ui, icons::X, WEAK, nothing, 0, link.is_empty()).clicked() {
                            link.clear();
                            ui.close();
                        }
                        let shown = target.and_then(|target| self.live.id_of(target));
                        if let Some(shown) = shown.filter(|_| !link.is_empty()) {
                            let icon = icons::ARROW_SQUARE_OUT;
                            if row(ui, icon, BLUE, "Go to this object", 0, false).clicked() {
                                self.select(shown, false);
                                ui.close();
                            }
                        }
                        ui.separator();
                    }
                    let mut lines = self.all_lines();
                    lines.retain(|line| has_words(&line.name, words));
                    if lines.is_empty() {
                        ui.weak("There is no such object.");
                    }
                    if let Some(chosen) = self.object_rows(ui, &lines, target, words.is_empty()) {
                        let from = self.live.entity(owner);
                        let mut shown = Shown::new(&mut self.live, &self.document);
                        let new = from.and_then(|from| links::link_to(&mut shown, from, chosen));
                        match new {
                            Some(new) => *link = new,
                            None => self.say("Give this object a name first"),
                        }
                        ui.close();
                    }
                });
            });
    }

    /// Returns the object whose row was clicked.
    fn object_rows(
        &mut self,
        ui: &mut Ui,
        lines: &[Line],
        target: Option<Entity>,
        indent: bool,
    ) -> Option<Entity> {
        let mut chosen = None;
        egui::ScrollArea::vertical()
            .max_height(MENU_HEIGHT)
            .auto_shrink([false, true])
            .show_rows(ui, MENU_ROW, lines.len(), |ui, range| {
                for line in &lines[range] {
                    let depth = if indent { line.depth.min(6) } else { 0 };
                    let (icon, color) = self.look_of(line.entity);
                    let is_this = target == Some(line.entity);
                    let row = row(ui, icon, color, &line.name, depth, is_this);
                    self.spots.push((format!("choose {}", line.name), row.rect));
                    if row.clicked() {
                        chosen = Some(line.entity);
                    }
                }
            });
        chosen
    }

    /// The fields of one script of an object.
    pub fn script_fields(&mut self, ui: &mut Ui, id: Id, script: &mut Script, fields: &[Field]) {
        let is_event = |field: &Field| matches!(field.usual, Property::Event(_));
        let kinds = fields.chunk_by(|a, b| is_event(a) == is_event(b));
        for (index, fields) in kinds.enumerate() {
            if is_event(&fields[0]) {
                for field in fields {
                    self.event_field(ui, id, script, field);
                }
                continue;
            }
            let grid = format!("script {id} {} {index}", script.file);
            inspector::grid(ui, &grid, |ui| {
                for field in fields {
                    self.field(ui, id, script, field);
                    ui.end_row();
                }
            });
        }
    }

    /// One field. Only values that differ from the script's own are stored, so
    /// changing the script still reaches all other objects.
    fn field(&mut self, ui: &mut Ui, id: Id, script: &mut Script, field: &Field) {
        let Field { name, usual, about } = field;
        // The script may offer something else under this name by now.
        let own = script.values.get(name);
        let own = own.filter(|own| own.is_same_kind(usual)).cloned();
        let mut value = own.as_ref().unwrap_or(usual).clone();
        self.field_label(ui, name, about, own.is_some());
        let mut reset = false;
        ui.horizontal(|ui| {
            if matches!(value, Property::Object(_)) {
                // It takes all the room that the button leaves.
                let row = egui::Layout::right_to_left(egui::Align::Center);
                ui.with_layout(row, |ui| {
                    reset = own.is_some() && self.reset_button(ui, name);
                    self.value_field(ui, id, name, &mut value);
                });
            } else {
                self.value_field(ui, id, name, &mut value);
                reset = own.is_some() && self.reset_button(ui, name);
            }
        });
        if reset {
            value = usual.clone();
        }
        if value == *usual {
            if own.is_some() {
                script.values.remove(name);
            }
        } else if own != Some(value.clone()) {
            script.values.insert(name.clone(), value);
        }
    }

    /// The name of a field, in blue if the object has a value of its own.
    fn field_label(&mut self, ui: &mut Ui, name: &str, about: &str, is_own: bool) {
        let mut label = RichText::new(readable(name));
        if is_own {
            label = label.color(BLUE);
        }
        let label = inspector::name(ui, label);
        self.spots.push((format!("field {name}"), label.rect));
        if !about.is_empty() {
            label.on_hover_text(about);
        }
    }

    /// Goes back to what the file says. Returns whether it was clicked.
    fn reset_button(&mut self, ui: &mut Ui, name: &str) -> bool {
        let icon = icons::ARROW_COUNTER_CLOCKWISE;
        let button = Tool::new(icon, "Use the value from the file").slim();
        let button = button.color(WEAK).show(ui);
        self.spots.push((format!("reset {name}"), button.rect));
        button.clicked()
    }

    fn value_field(&mut self, ui: &mut Ui, owner: Id, spot: &str, value: &mut Property) {
        match value {
            Property::Bool(value) => {
                widgets::check(ui, value);
            }
            Property::Number(value) => number_field(ui, value),
            Property::Text(value) => text_field(ui, value),
            Property::Vector(value) => place_field(ui, value),
            Property::Object(link) => {
                self.object_slot(ui, owner, &format!("object {spot}"), link, "None");
            }
            Property::Event(_) => {}
        }
    }

    fn event_field(&mut self, ui: &mut Ui, id: Id, script: &mut Script, field: &Field) {
        let mut calls = match script.values.get(&field.name) {
            Some(Property::Event(calls)) => calls.clone(),
            _ => Vec::new(),
        };
        let about = match field.about.is_empty() {
            true => "What happens when the script fires this event",
            false => &field.about,
        };
        let label = readable(&field.name);
        self.event(ui, id, &field.name, &label, about, &mut calls, false);
        if calls.is_empty() {
            if matches!(script.values.get(&field.name), Some(Property::Event(_))) {
                script.values.remove(&field.name);
            }
        } else {
            script
                .values
                .insert(field.name.clone(), Property::Event(calls));
        }
    }

    /// An event with everything that it calls. Returns whether it shall go.
    #[allow(clippy::too_many_arguments)]
    fn event(
        &mut self,
        ui: &mut Ui,
        id: Id,
        name: &str,
        label: &str,
        about: &str,
        calls: &mut Vec<Call>,
        can_go: bool,
    ) -> bool {
        let mut gone = false;
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if can_go {
                    let button = Tool::new(icons::TRASH, "Remove this event").color(WEAK);
                    gone = button.show(ui).clicked();
                }
                let add = Tool::new(icons::PLUS, "Call something")
                    .color(GOOD)
                    .show(ui);
                self.spots.push((format!("add to {name}"), add.rect));
                if add.clicked() {
                    calls.push(Call::default());
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let words = widgets::label(icons::LIGHTNING, APRICOT, label);
                    let title = ui.add(egui::Label::new(words).truncate());
                    self.spots.push((format!("field {name}"), title.rect));
                    title.on_hover_text(about);
                });
            });
        });
        if calls.is_empty() {
            let words = RichText::new("Nothing happens yet. Add something with +");
            ui.label(words.size(12.0).color(WEAK));
        }
        let mut remove = None;
        for (index, call) in calls.iter_mut().enumerate() {
            ui.push_id((name, index), |ui| {
                let frame = egui::Frame::new().fill(CARD_HOVER).corner_radius(CORNER);
                frame.inner_margin(6).show(ui, |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 5.0);
                    if self.call(ui, id, &format!("{name} {index}"), call) {
                        remove = Some(index);
                    }
                });
            });
        }
        if let Some(index) = remove {
            calls.remove(index);
        }
        ui.add_space(3.0);
        gone
    }

    /// One call: the object, its function, and what the function gets. Returns
    /// whether it shall go.
    fn call(&mut self, ui: &mut Ui, id: Id, spot: &str, call: &mut Call) -> bool {
        let mut gone = false;
        let button = |ui: &mut Ui, content: &mut dyn FnMut(&mut Ui)| {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    content(ui);
                });
            });
        };
        button(ui, &mut |ui| {
            let button = Tool::new(icons::TRASH, "Do not call this any more");
            gone = button.color(WEAK).slim().show(ui).clicked();
            let link = &mut call.object;
            self.object_slot(ui, id, &format!("object {spot}"), link, "This object");
        });
        self.function_slot(ui, id, spot, call);
        let wants_nothing = {
            let own = call.function.strip_prefix("object.");
            let own = own.map(|_| self.engine_function(&call.function));
            matches!(own, Some(Some(EngineFunction { takes: None, .. })))
        };
        if call.function.is_empty() || wants_nothing {
            return gone;
        }
        ui.horizontal(|ui| {
            let kinds = value_kinds();
            let kind = call.value.as_ref().and_then(|value| {
                let mut kinds = kinds.iter();
                kinds.find(|kind| kind.3.is_same_kind(value))
            });
            let (words, icon, color) = match kind {
                Some((words, icon, color, _)) => (*words, *icon, *color),
                None => (FROM_EVENT, icons::LIGHTNING, APRICOT),
            };
            let size = match kind {
                Some(_) => 34.0,
                None => ui.available_width(),
            };
            let combo = widgets::combo((id, spot, "kind")).width(size);
            let text = match kind {
                Some(_) => widgets::label(icon, color, ""),
                None => widgets::label(icon, color, words),
            };
            let shown = combo.selected_text(text).show_ui(ui, |ui| {
                let label = widgets::label(icons::LIGHTNING, APRICOT, FROM_EVENT);
                if ui.selectable_label(kind.is_none(), label).clicked() {
                    call.value = None;
                }
                for (name, icon, color, usual) in &kinds {
                    let is_this = kind.is_some_and(|kind| kind.0 == *name);
                    let label = widgets::label(icon, *color, name);
                    if ui.selectable_label(is_this, label).clicked() && !is_this {
                        call.value = Some(Box::new(usual.clone()));
                    }
                }
            });
            self.spots
                .push((format!("value kind {spot}"), shown.response.rect));
            shown.response.on_hover_text("What the function gets");
            if let Some(value) = &mut call.value {
                self.value_field(ui, id, &format!("value {spot}"), value);
            }
        });
        gone
    }

    /// Functions of the engine that an event can call, by their names there.
    pub fn engine_functions(&self) -> Vec<EngineFunction> {
        engine_functions(self.live.app.world.resource::<ScriptApi>())
    }

    fn engine_function(&self, name: &str) -> Option<EngineFunction> {
        let mut all = self.engine_functions().into_iter();
        all.find(|function| function.name == name)
    }

    /// The functions of the scripts of an object, with the script's file.
    pub fn script_functions(&mut self, owner: Id, link: &str) -> Vec<(String, String)> {
        let target = match link.is_empty() {
            true => self.live.entity(owner),
            false => self.linked(owner, link),
        };
        let world = &mut self.live.app.world;
        let scripts = target.and_then(|target| world.get::<Scripts>(target).cloned());
        let mut found = Vec::new();
        for script in scripts.unwrap_or_default().0 {
            if let Ok(offer) = real_script::offer(world, &script.file) {
                let functions = offer.functions.into_iter();
                found.extend(functions.map(|function| (script.file.clone(), function)));
            }
        }
        found
    }

    fn function_slot(&mut self, ui: &mut Ui, id: Id, spot: &str, call: &mut Call) {
        let is_own = call.function.starts_with("object.");
        let functions = self.script_functions(id, &call.object);
        let plain = |name: &str| name.replace([' ', '_'], "").to_lowercase();
        let has_object = call.object.is_empty() || self.is_linked(id, &call.object);
        let exists = match is_own {
            // The object that is missing says so already.
            _ if !has_object => true,
            true => self.engine_function(&call.function).is_some(),
            false => functions
                .iter()
                .any(|(_, name)| plain(name) == plain(&call.function)),
        };
        let label = function_label(&call.function);
        let (icon, color, words) = match (call.function.is_empty(), exists) {
            (true, _) => (icons::FUNCTION, FAINT, "Choose what it does".to_string()),
            (_, false) => (icons::WARNING, ERROR, format!("{label} is missing")),
            (_, true) if is_own => (icons::CUBE, BLUE, label),
            (_, true) => (icons::CODE, YELLOW, label),
        };
        let slot = slot(ui, icon, color, &words, !call.function.is_empty());
        self.spots.push((format!("function {spot}"), slot.rect));
        let menu = slot.id.with("functions");
        egui::Popup::from_toggle_button_response(&slot)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                search_menu(ui, menu, "Search functions", |ui, words| {
                    let mut chosen = None;
                    egui::ScrollArea::vertical()
                        .max_height(MENU_HEIGHT)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            let head = |ui: &mut Ui, text: &str| {
                                ui.add_space(5.0);
                                ui.label(RichText::new(text).size(12.0).color(WEAK));
                                ui.add_space(2.0);
                            };
                            let mut last = "";
                            for (file, name) in &functions {
                                let shown = readable(name);
                                if !has_words(&format!("{shown} {name}"), words) {
                                    continue;
                                }
                                if last != file {
                                    head(ui, &file_label(file));
                                    last = file;
                                }
                                let icon = icons::of_script(file);
                                let is_this = plain(name) == plain(&call.function);
                                let row = row(ui, icon, YELLOW, &shown, 0, is_this);
                                self.spots.push((format!("call {name}"), row.rect));
                                if row.clicked() {
                                    chosen = Some((name.clone(), None));
                                }
                            }
                            if functions.is_empty() && words.is_empty() {
                                head(ui, "No script of this object has functions to call.");
                            }
                            head(ui, "The object itself");
                            for one in self.engine_functions() {
                                let shown = function_label(&one.name);
                                if !has_words(&format!("{shown} {}", one.name), words) {
                                    continue;
                                }
                                let (icon, color) = match one.sets {
                                    true => (icons::PENCIL_SIMPLE, BLUE),
                                    false => (icons::PLAY, GOOD),
                                };
                                let is_this = one.name == call.function;
                                let row = row(ui, icon, color, &shown, 0, is_this);
                                self.spots.push((format!("call {}", one.name), row.rect));
                                if row.on_hover_text(&*one.help).clicked() {
                                    chosen = Some((one.name, one.takes));
                                }
                            }
                        });
                    if let Some((name, takes)) = chosen {
                        call.function = name;
                        call.value = takes.map(Box::new);
                        ui.close();
                    }
                });
            });
    }

    /// The component `Events`: what happens to this object, and what that calls.
    pub fn events_inspector(&mut self, ui: &mut Ui, id: Id, text: &RawValue) {
        let before: Events = match text.into_rust() {
            Ok(events) => events,
            Err(problem) => {
                ui.colored_label(ui.visuals().warn_fg_color, problem.to_string());
                return;
            }
        };
        let mut events = before.clone();
        if events.0.is_empty() {
            let words = "Choose when something shall happen, then what. No script is needed.";
            ui.add(egui::Label::new(RichText::new(words).size(12.0).color(WEAK)).wrap());
        }
        for moment in MOMENTS {
            let Some(calls) = events.0.get_mut(moment.name) else {
                continue;
            };
            if self.event(ui, id, moment.name, moment.label, moment.about, calls, true) {
                events.0.remove(moment.name);
            }
        }
        let known = |name: &String| MOMENTS.iter().any(|moment| moment.name == *name);
        let unknown: Vec<String> = events
            .0
            .keys()
            .filter(|name| !known(name))
            .cloned()
            .collect();
        for name in unknown {
            ui.colored_label(
                ERROR,
                format!("Nothing is called {name}, so it never happens."),
            );
            if ui.button("Remove").clicked() {
                events.0.remove(&name);
            }
        }
        let label = widgets::label(icons::LIGHTNING, APRICOT, "Add event");
        let menu = ui.menu_button(label, |ui| {
            ui.set_min_width(210.0);
            for moment in MOMENTS {
                if events.0.contains_key(moment.name) {
                    continue;
                }
                let row =
                    widgets::entry_with(ui, icons::LIGHTNING, APRICOT, moment.label, "", true);
                self.spots
                    .push((format!("event {}", moment.name), row.rect));
                if row.on_hover_text(moment.about).clicked() {
                    events.0.insert(moment.name.into(), vec![Call::default()]);
                    ui.close();
                }
            }
        });
        self.spots.push(("add event".into(), menu.response.rect));
        if events != before {
            match RawValue::from_rust(&events) {
                Ok(text) => self.document.edit(id, |node| {
                    node.components.insert("Events".into(), text);
                }),
                Err(error) => log::error!("`Events`: {error}"),
            }
        }
    }
}
