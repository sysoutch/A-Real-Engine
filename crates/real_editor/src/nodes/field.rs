//! What can be typed right into the sockets of a node.

use egui::{vec2, Align2, Color32, DragValue, Rect, Response, Sense, Stroke, StrokeKind, Ui};
use real_particles::presets;
use real_runtime::AssetKind;
use real_script::nodes::{Input, Names, Node};

use super::language::{Kind, Socket, Usual};
use super::{color_of, icon_of_kind};
use crate::icons;
use crate::inspector::{name_axis, readable, AXES};
use crate::theme::*;
use crate::widgets;
use crate::workspace::{file_label, Workspace};

/// What the user did with a field.
#[derive(Debug, PartialEq)]
pub enum Answer {
    Nothing,
    Changed,
    /// An object of the scene was chosen, by its name.
    Find(String),
}

/// The names that a field offers.
fn offered(workspace: &Workspace, names: &Names) -> Vec<String> {
    let assets = |kind| {
        let all = workspace.assets.iter();
        let some = all.filter(move |(one, _)| *one == kind);
        some.map(|(_, name)| file_label(name)).collect()
    };
    match names {
        Names::None | Names::Icon => Vec::new(),
        Names::Choices(all) => all.clone(),
        Names::Sound => assets(AssetKind::Sound),
        Names::Prefab => assets(AssetKind::Prefab),
        Names::Scene => assets(AssetKind::Scene),
        Names::Material => {
            let names = workspace.names.materials.iter();
            names.map(|name| file_label(name)).collect()
        }
        Names::Component => {
            let mut names: Vec<String> = workspace.registry().names().map(String::from).collect();
            names.sort();
            names
        }
        Names::Object => {
            let document = &workspace.document;
            let nodes = document.ids().iter().filter_map(|id| document.get(*id));
            let mut names: Vec<String> = nodes.map(|node| node.name.clone()).collect();
            names.sort();
            names.dedup();
            names
        }
        Names::Animation => {
            let names = workspace.names.animations.iter().skip(1);
            let mut names: Vec<String> = names.map(|name| file_label(name)).collect();
            names.dedup();
            names
        }
        Names::Effect => presets::ALL
            .iter()
            .map(|(name, _)| name.to_string())
            .collect(),
    }
}

/// A dark box that looks the same for all kinds of values.
fn well(ui: &Ui, rect: Rect, response: &Response, zoom: f32) {
    let line = match (response.has_focus(), response.hovered()) {
        (true, _) => ACCENT,
        (false, true) => mix(LINE, WEAK, 0.4),
        (false, false) => LINE,
    };
    let stroke = Stroke::new(1.0, line);
    ui.painter()
        .rect(rect, 4.0 * zoom, INPUT, stroke, StrokeKind::Inside);
}

/// A button with a value that opens a list of names. Other names can be typed
/// unless there is a fixed choice.
fn chooser(
    ui: &mut Ui,
    rect: Rect,
    zoom: f32,
    value: &str,
    empty: &str,
    is_fixed: bool,
    names: impl FnOnce() -> Vec<String>,
) -> Option<String> {
    let id = ui.scope_id().with("chooser");
    let response = ui.interact(rect, id, Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    well(ui, rect, &response, zoom);
    let (words, color) = match value {
        "" => (empty, FAINT),
        value => (value, TEXT),
    };
    let room = rect.width() - 24.0 * zoom;
    let words = widgets::line(ui, words, font(12.5 * zoom), room);
    let at = rect.left_center() + vec2(7.0 * zoom, -words.size().y * 0.5);
    ui.painter().galley(at, words, color);
    ui.painter().text(
        rect.right_center() - vec2(6.0 * zoom, 0.0),
        Align2::RIGHT_CENTER,
        icons::CARET_DOWN,
        font(10.0 * zoom),
        WEAK,
    );
    let search_id = id.with("search");
    if response.clicked() {
        ui.data_mut(|data| data.insert_temp(search_id, String::new()));
    }
    let mut chosen = None;
    let popup = egui::Popup::menu(&response)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .style(egui::style::StyleModifier::default());
    popup.show(|ui| {
        // The graph's own style has its size.
        ui.set_style(ui.ctx().global_style());
        ui.set_width(210.0);
        let names = names();
        let mut search: String = ui.data(|data| data.get_temp(search_id)).unwrap_or_default();
        if !is_fixed || names.len() > 8 {
            let hint = if is_fixed {
                "Search"
            } else {
                "Search or type a name"
            };
            let field = widgets::search(ui, &mut search, hint, 210.0);
            if !field.has_focus() && !field.lost_focus() {
                field.request_focus();
            }
            ui.data_mut(|data| data.insert_temp(search_id, search.clone()));
            ui.add_space(4.0);
            let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
            if enter && !search.trim().is_empty() {
                let found = names.iter().find(|name| fits(name, &search));
                chosen = match is_fixed {
                    true => found.cloned(),
                    false => Some(search.trim().to_string()),
                };
            }
        }
        egui::ScrollArea::vertical()
            .max_height(260.0)
            .show(ui, |ui| {
                ui.set_width(210.0);
                let mut any = false;
                for name in names.iter().filter(|name| fits(name, &search)) {
                    any = true;
                    let button = egui::Button::selectable(name == value, name);
                    if ui.add(button.min_size(vec2(200.0, 26.0))).clicked() {
                        chosen = Some(name.clone());
                    }
                }
                if !any {
                    ui.weak(match (search.is_empty(), is_fixed) {
                        (true, _) => "The project has none yet",
                        (false, true) => "Nothing has this name",
                        (false, false) => "Press Enter to use this name",
                    });
                }
            });
        if chosen.is_some() {
            ui.close();
        }
    });
    chosen
}

/// What someone means who types this into a socket that takes everything.
/// `like` is the kind of what it is compared with, if that is known.
fn meant(words: &str, like: Option<Kind>) -> Input {
    let words = words.trim();
    let number = words.replace(',', ".").parse::<f64>().ok();
    match (number.filter(|number| number.is_finite()), like) {
        (_, Some(Kind::Text)) => Input::Text(words.into()),
        (Some(number), _) => Input::Number(number),
        (None, Some(Kind::Flag)) => Input::Flag(matches!(words, "yes" | "true" | "on")),
        (None, _) => Input::Text(words.into()),
    }
}

/// A field that waits until typing is over, because what is typed decides
/// about its kind.
fn anything(ui: &mut Ui, rect: Rect, hint: &str, like: Option<Kind>, zoom: f32) -> Option<Input> {
    let id = ui.scope_id().with("anything");
    let mut words: String = ui.data(|data| data.get_temp(id)).unwrap_or_default();
    text(ui, rect, &mut words, hint, zoom);
    let field = ui.scope_id().with("text");
    if ui.memory(|memory| memory.has_focus(field)) {
        ui.data_mut(|data| data.insert_temp(id, words));
        return None;
    }
    ui.data_mut(|data| data.remove::<String>(id));
    (!words.trim().is_empty()).then(|| meant(&words, like))
}

fn fits(name: &str, search: &str) -> bool {
    let name = name.to_lowercase();
    let mut words = search.split_whitespace();
    words.all(|word| name.contains(&word.to_lowercase()))
}

fn number(ui: &mut Ui, rect: Rect, value: &mut f64, zoom: f32) -> bool {
    let field = DragValue::new(value).speed(0.05).max_decimals(3);
    let response = ui.put(rect, field);
    let line = Stroke::new(
        1.0,
        if response.hovered() {
            mix(LINE, WEAK, 0.4)
        } else {
            LINE
        },
    );
    ui.painter()
        .rect_stroke(rect, 4.0 * zoom, line, StrokeKind::Inside);
    response.changed()
}

fn text(ui: &mut Ui, rect: Rect, value: &mut String, hint: &str, zoom: f32) -> bool {
    let id = ui.scope_id().with("text");
    let field = egui::TextEdit::singleline(value)
        .id(id)
        .hint_text(hint)
        .font(font(12.5 * zoom))
        .align(Align2::LEFT_CENTER)
        .desired_width(rect.width() - 12.0 * zoom);
    let response = ui.put(
        rect,
        field.frame(
            egui::Frame::NONE
                .fill(INPUT)
                .inner_margin(egui::Margin::symmetric((6.0 * zoom) as i8, 0))
                .corner_radius(4.0 * zoom),
        ),
    );
    let line = match (response.has_focus(), response.hovered()) {
        (true, _) => ACCENT,
        (false, true) => mix(LINE, WEAK, 0.4),
        (false, false) => LINE,
    };
    let stroke = Stroke::new(1.0, line);
    ui.painter()
        .rect_stroke(rect, 4.0 * zoom, stroke, StrokeKind::Inside);
    response.changed()
}

fn of_hex(text: &str) -> Color32 {
    Color32::from_hex(text).unwrap_or(Color32::WHITE)
}

/// A field for a socket without a wire. `ui` already has the size of the graph
/// and an id of its own.
pub fn show(
    workspace: &Workspace,
    ui: &mut Ui,
    rect: Rect,
    socket: &Socket,
    node: &mut Node,
    like: Option<Kind>,
    zoom: f32,
) -> Answer {
    let before = socket.typed(node);
    let mut value = before.clone();
    let hint = match &socket.usual {
        Usual::Missing => "missing",
        // What each place has of its own, as long as nothing else is given.
        Usual::Here(own) => own,
        _ => "",
    };
    match (&socket.names, socket.kind) {
        (Names::None | Names::Icon, Kind::Text) if socket.is_color => {
            let mut color = match &value {
                Some(Input::Text(text)) => of_hex(text),
                _ => Color32::WHITE,
            };
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                ui.spacing_mut().interact_size = rect.size();
                if ui.color_edit_button_srgba(&mut color).changed() {
                    let [red, green, blue, _] = color.to_array();
                    value = Some(Input::Text(format!("#{red:02x}{green:02x}{blue:02x}")));
                }
            });
        }
        (Names::None | Names::Icon, Kind::Text) => {
            let mut words = match &value {
                Some(Input::Text(text)) => text.clone(),
                _ => String::new(),
            };
            if text(ui, rect, &mut words, hint, zoom) {
                value = Some(Input::Text(words));
            }
        }
        (names, Kind::Text) => {
            let words = match &value {
                Some(Input::Text(text)) => text.clone(),
                _ => String::new(),
            };
            let is_fixed = matches!(names, Names::Choices(_) | Names::Component);
            let empty = if hint.is_empty() { "none" } else { "choose…" };
            let all = || offered(workspace, names);
            let shown = match socket.has_whole_names {
                true => file_label(&words),
                false => words,
            };
            if let Some(mut chosen) = chooser(ui, rect, zoom, &shown, empty, is_fixed, all) {
                if socket.has_whole_names {
                    let mut all = workspace.names.materials.iter();
                    let whole = all.find(|name| file_label(name) == chosen);
                    chosen = whole.cloned().unwrap_or(chosen);
                }
                value = Some(Input::Text(chosen));
            }
        }
        (_, Kind::Number) => {
            let mut now = match value {
                Some(Input::Number(now)) => now,
                _ => 0.0,
            };
            if before.is_none() {
                // Left out until someone uses it.
                let id = ui.scope_id().with("none");
                let response = ui.interact(rect, id, Sense::click());
                well(ui, rect, &response, zoom);
                let middle = rect.center();
                let words = if hint.is_empty() { "–" } else { hint };
                let painter = ui.painter();
                painter.text(
                    middle,
                    Align2::CENTER_CENTER,
                    words,
                    font(12.5 * zoom),
                    FAINT,
                );
                if response.on_hover_text("Click to give it a value").clicked() {
                    value = Some(Input::Number(first_number(&socket.name)));
                }
            } else if number(ui, rect, &mut now, zoom) {
                value = Some(Input::Number(now));
            }
        }
        (_, Kind::Flag) => {
            let mut on = matches!(value, Some(Input::Flag(true)));
            let id = ui.scope_id().with("flag");
            let response = ui.interact(rect, id, Sense::click());
            if response.clicked() {
                on = !on;
                value = Some(Input::Flag(on));
            }
            check(ui, rect, on, before.is_none(), &response, zoom);
        }
        (_, Kind::Place) => {
            let mut parts = match value {
                Some(Input::Place(x, y, z)) => [x, y, z],
                _ => [0.0; 3],
            };
            if before.is_none() {
                let id = ui.scope_id().with("none");
                let response = ui.interact(rect, id, Sense::click());
                well(ui, rect, &response, zoom);
                let words = if hint.is_empty() { "–" } else { hint };
                let font = font(12.5 * zoom);
                ui.painter()
                    .text(rect.center(), Align2::CENTER_CENTER, words, font, FAINT);
                if response.on_hover_text("Click to give it a value").clicked() {
                    value = Some(Input::Place(0.0, 0.0, 0.0));
                }
            } else {
                let gap = 3.0 * zoom;
                let width = (rect.width() - gap * 2.0) / 3.0;
                let mut changed = false;
                for (index, part) in parts.iter_mut().enumerate() {
                    let left = rect.left() + index as f32 * (width + gap);
                    let place = Rect::from_min_size(
                        egui::pos2(left, rect.top()),
                        vec2(width, rect.height()),
                    );
                    let mut now = f64::from(*part);
                    if number(ui, place, &mut now, zoom) {
                        *part = now as f32;
                        changed = true;
                    }
                    let (name, color) = AXES[index];
                    name_axis(ui, place, name, color, zoom);
                }
                if changed {
                    value = Some(Input::Place(parts[0], parts[1], parts[2]));
                }
            }
        }
        (_, Kind::Any) => {
            let button = 22.0 * zoom;
            let place = rect.with_min_x(rect.right() - button);
            let id = ui.scope_id().with("kind");
            let response = ui.interact(place, id, Sense::click());
            let kind = value.as_ref().map_or(Kind::Any, kind_of);
            ui.painter().text(
                place.center(),
                Align2::CENTER_CENTER,
                if kind == Kind::Any {
                    icons::CARET_DOWN
                } else {
                    icon_of_kind(kind)
                },
                font(13.0 * zoom),
                if response.hovered() {
                    TEXT
                } else {
                    color_of(kind)
                },
            );
            let response = response
                .on_hover_text("What kind of value this is")
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            egui::Popup::menu(&response).show(|ui| {
                ui.set_style(ui.ctx().global_style());
                ui.set_min_width(150.0);
                for kind in [Kind::Number, Kind::Text, Kind::Flag, Kind::Place] {
                    let name = readable(kind.name());
                    if widgets::entry(ui, icon_of_kind(kind), color_of(kind), &name) {
                        value = Some(match kind {
                            Kind::Number => Input::Number(0.0),
                            Kind::Text => Input::Text(String::new()),
                            Kind::Flag => Input::Flag(true),
                            _ => Input::Place(0.0, 0.0, 0.0),
                        });
                    }
                }
                if widgets::entry(ui, icons::PROHIBIT, GRAY, "Nothing") {
                    value = None;
                }
            });
            let place = rect.with_max_x(rect.right() - button - 2.0 * zoom);
            match &mut value {
                Some(Input::Number(now)) => {
                    number(ui, place, now, zoom);
                }
                Some(Input::Text(words)) => {
                    text(ui, place, words, "", zoom);
                }
                Some(Input::Flag(on)) => {
                    let id = ui.scope_id().with("flag");
                    let place = place.with_max_x(place.left() + place.height());
                    let response = ui.interact(place, id, Sense::click());
                    *on ^= response.clicked();
                    check(ui, place, *on, false, &response, zoom);
                }
                Some(Input::Place(x, y, z)) => {
                    let words = format!("{x}, {y}, {z}");
                    let hint = "To change it, connect Make a place";
                    let label = egui::Label::new(words).truncate();
                    ui.put(place, label).on_hover_text(hint);
                }
                _ => {
                    let words = if hint.is_empty() {
                        "nothing"
                    } else {
                        "type a value"
                    };
                    if let Some(typed) = anything(ui, place, words, like, zoom) {
                        value = Some(typed);
                    }
                }
            }
        }
        (_, Kind::Object) => {
            let words = match socket.usual {
                Usual::This => "this object",
                Usual::Missing => "missing",
                _ => "none",
            };
            let names = || offered(workspace, &Names::Object);
            if let Some(name) = chooser(ui, rect, zoom, "", words, false, names) {
                return Answer::Find(name);
            }
        }
        (_, Kind::Event | Kind::List | Kind::Table) => {}
        (_, Kind::Shape | Kind::Curve | Kind::Points) => {}
    }
    if value == before {
        return Answer::Nothing;
    }
    let is_usual = matches!(&socket.usual, Usual::Value(usual) if Some(usual) == value.as_ref());
    match value {
        Some(value) if !is_usual => {
            node.inputs.insert(socket.name.clone(), value);
        }
        _ => {
            node.inputs.remove(&socket.name);
        }
    }
    Answer::Changed
}

pub fn kind_of(input: &Input) -> Kind {
    let kind = |data| real_script::nodes::Kind::of(&data).into();
    input.data().map_or(Kind::Any, kind)
}

/// Most settings that can be left out are 1 as long as they are.
fn first_number(name: &str) -> f64 {
    match name {
        "volume" | "pitch" | "speed" | "scale" | "power" | "distance" => 1.0,
        _ => 0.0,
    }
}

fn check(ui: &Ui, rect: Rect, on: bool, is_unset: bool, response: &Response, zoom: f32) {
    let side = 17.0 * zoom;
    let square = Rect::from_center_size(rect.center(), vec2(side, side));
    let square = square.translate(vec2(rect.left() - square.left(), 0.0));
    let painter = ui.painter();
    if on {
        let fill = if response.hovered() {
            ACCENT_FILL_HOVER
        } else {
            ACCENT_FILL
        };
        painter.rect_filled(square, 4.0 * zoom, fill);
        let at = |x: f32, y: f32| square.min + vec2(x, y) * (side / 18.0);
        let line = Stroke::new(2.0 * zoom, Color32::WHITE);
        painter.line(vec![at(4.5, 9.3), at(7.8, 12.6), at(13.6, 5.9)], line);
    } else {
        let part = if response.hovered() { 0.9 } else { 0.4 };
        let line = Stroke::new(1.0, mix(LINE, WEAK, part));
        painter.rect(square, 4.0 * zoom, INPUT, line, StrokeKind::Inside);
        if is_unset {
            let line = Stroke::new(1.5 * zoom, FAINT);
            painter.hline(square.shrink(5.0 * zoom).x_range(), square.center().y, line);
        }
    }
}

/// A value that cannot be changed because there is no room to, for a graph
/// that is far away.
pub fn as_words(socket: &Socket, node: &Node) -> String {
    match socket.typed(node) {
        Some(Input::Number(value)) => format!("{value}"),
        Some(Input::Text(text)) => text,
        Some(Input::Flag(true)) => "yes".into(),
        Some(Input::Flag(false)) => "no".into(),
        Some(Input::Place(x, y, z)) => format!("{x}, {y}, {z}"),
        _ => String::new(),
    }
}
