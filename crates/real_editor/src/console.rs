//! Shows log messages from the editor and the game.

use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use egui::{Color32, Key, RichText, Ui};
use log::Level;
use real_engine::prelude::Entity;

use crate::document::Id;
use crate::icons;
use crate::theme::*;
use crate::widgets::{self, Tool};

const MAX_MESSAGES: usize = 1000;

/// The object that a message is about.
#[derive(Debug, Clone, PartialEq)]
pub struct About {
    pub name: String,
    /// Where it is in the scene or prefab `file`. None for what was made while playing.
    pub id: Option<Id>,
    pub file: String,
}

struct Message {
    /// Stays the same while others come and go.
    number: u64,
    level: Level,
    text: String,
    /// How many times in a row it was logged.
    count: u32,
    /// From the engine or the game, not from a library below them.
    own: bool,
    /// The object of the running game whose script wrote it, until `find_objects` looked for it.
    speaker: Option<Entity>,
    about: Option<About>,
}

static MESSAGES: Mutex<Vec<Message>> = Mutex::new(Vec::new());

struct Logger;

impl log::Log for Logger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        // Graphics libraries report every detail at lower levels.
        let own = metadata.target().starts_with("real_");
        metadata.level() <= if own { Level::Info } else { Level::Warn }
    }

    fn log(&self, record: &log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let text = record.args().to_string();
        // Whoever started this may not listen any more, which `eprintln` takes badly.
        writeln!(std::io::stderr(), "{}: {text}", record.level()).ok();
        let mut messages = MESSAGES.lock().unwrap_or_else(|error| error.into_inner());
        match messages.last_mut() {
            // The newest object that says the same counts, so that a crowd does not fill the console.
            Some(last) if last.text == text && last.level == record.level() => {
                last.count += 1;
                last.speaker = real_script::speaker().or(last.speaker);
            }
            _ => {
                static NEXT: AtomicU64 = AtomicU64::new(0);
                messages.push(Message {
                    number: NEXT.fetch_add(1, Ordering::Relaxed),
                    level: record.level(),
                    text,
                    count: 1,
                    own: record.target().starts_with("real_"),
                    speaker: real_script::speaker(),
                    about: None,
                });
            }
        }
        if messages.len() > MAX_MESSAGES {
            messages.remove(0);
        }
    }

    fn flush(&self) {}
}

pub fn install() {
    static LOGGER: Logger = Logger;
    if log::set_logger(&LOGGER).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
}

/// Looks up the objects of new messages, while the game that they are in still runs.
pub fn find_objects(find: impl Fn(Entity) -> Option<About>) {
    let mut messages = MESSAGES.lock().unwrap_or_else(|error| error.into_inner());
    for message in messages.iter_mut() {
        if let Some(entity) = message.speaker.take() {
            message.about = find(entity).or(message.about.take());
        }
    }
}

/// The newest messages, oldest first: level, text, and how often in a row.
/// Without `libraries`, warnings of graphics and sound libraries are left
/// out: drivers write many that say nothing about the game.
pub fn recent(count: usize, libraries: bool) -> Vec<(Level, String, u32)> {
    let all = recent_about(count, libraries).into_iter();
    all.map(|(level, text, count, _)| (level, text, count))
        .collect()
}

/// The same with the name of the object that wrote each.
pub fn recent_about(count: usize, libraries: bool) -> Vec<(Level, String, u32, Option<String>)> {
    let messages = MESSAGES.lock().unwrap_or_else(|error| error.into_inner());
    let wanted: Vec<&Message> = messages
        .iter()
        .filter(|message| libraries || message.own || message.level == Level::Error)
        .collect();
    let from = wanted.len().saturating_sub(count);
    wanted[from..]
        .iter()
        .map(|message| {
            let name = message.about.as_ref().map(|about| about.name.clone());
            (message.level, message.text.clone(), message.count, name)
        })
        .collect()
}

pub fn clear() {
    let mut messages = MESSAGES.lock().unwrap_or_else(|error| error.into_inner());
    messages.clear();
}

/// How many different errors and warnings there are.
pub fn problems() -> (usize, usize) {
    let messages = MESSAGES.lock().unwrap_or_else(|error| error.into_inner());
    // Drivers warn about many things that say nothing about the game.
    let counts = |known: &&Message| known.own || known.level == Level::Error;
    let own: Vec<_> = messages.iter().filter(counts).collect();
    let count = |level| own.iter().filter(|known| known.level == level).count();
    (count(Level::Error), count(Level::Warn))
}

/// What the console shows. Kept while the editor is open.
#[derive(Clone)]
struct Shown {
    errors: bool,
    warnings: bool,
    notes: bool,
    search: String,
    /// The number of the message that was clicked.
    selected: Option<u64>,
    /// The size of the list, which moves its messages when it changes.
    size: egui::Vec2,
}

/// What a click in the console asks for.
pub enum Wanted {
    /// A script and one of its nodes.
    Node(String, u32),
    /// The object of a message, and whether the scene shall also look at it.
    Object {
        text: String,
        about: Option<About>,
        look: bool,
    },
}

impl Default for Shown {
    fn default() -> Self {
        Self {
            errors: true,
            warnings: true,
            notes: true,
            search: String::new(),
            selected: None,
            size: egui::Vec2::ZERO,
        }
    }
}

fn look(level: Level) -> (&'static str, Color32) {
    match level {
        Level::Error => (icons::X_CIRCLE, ERROR),
        Level::Warn => (icons::WARNING, WARN),
        _ => (icons::INFO, BLUE),
    }
}

/// The script or model and the node that a message is about, as in
/// `scripts/door.nodes.ron: Position (node 3): there is no object`.
fn node_of(text: &str) -> Option<(String, u32)> {
    let (file, rest) = text.split_once(": ")?;
    let (_, rest) = rest.split_once(" (node ")?;
    let (node, _) = rest.split_once(')')?;
    let has_nodes = [real_runtime::NODES_END, real_runtime::GEOMETRY_END];
    let has_nodes = has_nodes.iter().any(|end| file.ends_with(end));
    has_nodes.then_some((file.into(), node.parse().ok()?))
}

/// The script that a message begins with, as in `scripts/door.lua:12: attempt to call nil`.
pub fn script_of(text: &str) -> Option<&str> {
    let endings = [".lua", ".js", ".ts", ".cs", real_runtime::NODES_END];
    let ends = endings.iter().filter_map(|ending| {
        let at = text.find(&format!("{ending}:"))?;
        Some(at + ending.len())
    });
    let file = &text[..ends.min()?];
    (!file.contains('\n')).then_some(file)
}

/// The name of the object at the end of a message.
fn name_tag(ui: &mut Ui, about: &About, selected: bool) -> egui::Response {
    let color = match (about.id, selected) {
        (_, true) => Color32::WHITE,
        (Some(_), _) => mix(BLUE, TEXT, 0.35),
        (None, _) => FAINT,
    };
    let name = widgets::line(ui, &about.name, font(12.0), TAG);
    let text = RichText::new(format!("{} ", icons::CUBE)).font(solid(14.0));
    let icon = egui::Label::new(text.color(color)).selectable(false);
    let hint = match about.id {
        Some(_) => "Click to find it in the hierarchy, twice to look at it",
        None => "Made while the game runs, so it is not in the hierarchy",
    };
    // From the right to the left.
    let (rect, words) = ui.allocate_exact_size(name.size(), egui::Sense::click());
    ui.painter().galley(rect.min, name, color);
    words.union(ui.add(icon)).on_hover_text(hint)
}

pub fn ui(ui: &mut Ui, spots: &mut Vec<(String, egui::Rect)>) -> Option<Wanted> {
    let mut asks = None;
    let id = egui::Id::unique("console");
    let mut shown: Shown = ui.data(|data| data.get_temp(id)).unwrap_or_default();
    let mut messages = MESSAGES.lock().unwrap_or_else(|error| error.into_inner());
    let bar = egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 6));
    bar.show(ui, |ui| {
        ui.horizontal(|ui| {
            let clear = Tool::new(icons::BROOM, "Empty the console").text("Clear");
            if clear.raised().show(ui).clicked() {
                messages.clear();
            }
            let count = |level: Level| {
                let is_it = |known: &&Message| known.level.min(Level::Info) == level;
                messages.iter().filter(is_it).count().to_string()
            };
            widgets::group(ui, |ui| {
                for (level, on, hint) in [
                    (Level::Error, &mut shown.errors, "Show errors"),
                    (Level::Warn, &mut shown.warnings, "Show warnings"),
                    (Level::Info, &mut shown.notes, "Show other messages"),
                ] {
                    let (icon, color) = look(level);
                    let count = count(level);
                    let color = if *on { color } else { FAINT };
                    let tool = Tool::new(icon, hint).text(&count).color(color);
                    let tool = if *on { tool.raised() } else { tool };
                    *on ^= tool.show(ui).clicked();
                }
            });
            let width = ui.available_width().min(260.0);
            widgets::search(ui, &mut shown.search, "Search messages", width);
        });
    });
    let wanted = shown.search.to_lowercase();
    let fits = |message: &&Message| {
        let level = match message.level {
            Level::Error => shown.errors,
            Level::Warn => shown.warnings,
            _ => shown.notes,
        };
        level && (wanted.is_empty() || message.text.to_lowercase().contains(&wanted))
    };
    let lines: Vec<&Message> = messages.iter().filter(fits).collect();
    if lines.is_empty() {
        let words = match messages.is_empty() {
            true => "Messages from the editor and the game appear here.",
            false => "No message fits.",
        };
        widgets::nothing(ui, icons::TERMINAL_WINDOW, words);
    }
    // Up and down go through the messages, once one was clicked.
    let room = ui.available_rect_before_wrap();
    let list = ui.interact(
        room,
        id.with("list"),
        egui::Sense::focusable_noninteractive(),
    );
    let mut moved = false;
    let resized = std::mem::replace(&mut shown.size, room.size()) != room.size();
    if list.has_focus() {
        let filter = egui::EventFilter {
            vertical_arrows: true,
            ..Default::default()
        };
        ui.memory_mut(|memory| memory.set_focus_lock_filter(list.id, filter));
        let pressed = |key| ui.input(|input| input.key_pressed(key));
        let step = i32::from(pressed(Key::ArrowDown)) - i32::from(pressed(Key::ArrowUp));
        let now = lines
            .iter()
            .position(|line| Some(line.number) == shown.selected);
        if let (Some(now), true) = (now, step != 0) {
            let next = now
                .saturating_add_signed(step as isize)
                .min(lines.len() - 1);
            moved = next != now;
            shown.selected = Some(lines[next].number);
        }
        if pressed(Key::Escape) {
            shown.selected = None;
        }
        let copies = ui.input(|input| input.events.contains(&egui::Event::Copy));
        // Words that are marked in a message are copied by themselves.
        let marked = ui
            .ctx()
            .plugin::<egui::text_selection::LabelSelectionState>();
        let marked = marked.lock().has_selection();
        if let (Some(now), true, false) = (now, copies, marked) {
            ui.ctx().copy_text(lines[now].text.clone());
        }
    }
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        // New messages do not push the chosen one away.
        .stick_to_bottom(shown.selected.is_none())
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (index, message) in lines.iter().enumerate() {
                let selected = shown.selected == Some(message.number);
                let row = egui::UiBuilder::new()
                    .id_salt(("message", message.number))
                    .sense(egui::Sense::click());
                let row = ui.scope_builder(row, |ui| {
                    let fill = match index % 2 {
                        _ if selected => SELECTED,
                        _ if ui.response().contains_pointer() => CARD_HOVER,
                        0 => ui.visuals().faint_bg_color,
                        _ => Color32::TRANSPARENT,
                    };
                    let frame = egui::Frame::new()
                        .fill(fill)
                        .inner_margin(egui::Margin::symmetric(10, 5));
                    let line = frame.show(ui, |ui| line(ui, message, selected, spots, &mut asks));
                    line.inner
                });
                let place = row.response.rect;
                spots.push((format!("message {}", message.text), place));
                let all = row.response.union(row.inner);
                all.context_menu(|ui| {
                    if widgets::entry(ui, icons::COPY, GRAY, "Copy message") {
                        ui.ctx().copy_text(message.text.clone());
                    }
                });
                if all.clicked() {
                    list.request_focus();
                }
                if all.clicked() || moved && selected {
                    shown.selected = Some(message.number);
                    asks = asks.take().or(Some(Wanted::Object {
                        text: message.text.clone(),
                        about: message.about.clone(),
                        look: all.double_clicked(),
                    }));
                }
                if (moved || resized) && selected {
                    ui.scroll_to_rect(place, None);
                }
            }
        });
    ui.data_mut(|data| data.insert_temp(id, shown));
    asks
}

/// One message. Returns what can be clicked of it besides the row itself.
fn line(
    ui: &mut Ui,
    message: &Message,
    selected: bool,
    spots: &mut Vec<(String, egui::Rect)>,
    asks: &mut Option<Wanted>,
) -> egui::Response {
    ui.set_width(ui.available_width());
    let (icon, color) = look(message.level);
    ui.horizontal_top(|ui| {
        let color = if selected { Color32::WHITE } else { color };
        let icon = RichText::new(icon).font(solid(16.0)).color(color);
        ui.add(egui::Label::new(icon).selectable(false));
        if message.count > 1 {
            let color = if selected { Color32::WHITE } else { WEAK };
            let count = RichText::new(format!("×{}", message.count)).color(color);
            ui.add(egui::Label::new(count).selectable(false));
        }
        if let Some((file, node)) = node_of(&message.text) {
            let icon = RichText::new(icons::GRAPH).font(solid(16.0));
            let icon = egui::Label::new(icon.color(if selected { Color32::WHITE } else { ACCENT }));
            let button = ui
                .add(icon.sense(egui::Sense::click()))
                .on_hover_text("Show the node")
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            spots.push(("node of message".into(), button.rect));
            if button.clicked() {
                *asks = Some(Wanted::Node(file, node));
            }
        }
        let color = match message.level {
            _ if selected => Color32::WHITE,
            Level::Error => mix(ERROR, TEXT, 0.35),
            _ => TEXT,
        };
        // The object stands at the right end, and the text takes the rest.
        let end = egui::Layout::right_to_left(egui::Align::Min);
        ui.with_layout(end, |ui| {
            let tag = message
                .about
                .as_ref()
                .map(|about| name_tag(ui, about, selected));
            let start = egui::Layout::left_to_right(egui::Align::Min);
            let text = ui.with_layout(start, |ui| {
                let text = RichText::new(&message.text).color(color);
                ui.add(egui::Label::new(text).wrap())
            });
            match tag {
                Some(tag) => tag.union(text.inner),
                None => text.inner,
            }
        })
        .inner
    })
    .inner
}

/// How wide the name of an object gets at most.
const TAG: f32 = 160.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_names_its_script() {
        let of = |text| script_of(text).unwrap_or("");
        assert_eq!(
            of("scripts/door.lua:12: attempt to call nil"),
            "scripts/door.lua"
        );
        assert_eq!(of("scripts/a b.ts:3: oh\ncalled from:"), "scripts/a b.ts");
        assert_eq!(
            of("scripts/x.nodes.ron: Position (node 3): no"),
            "scripts/x.nodes.ron"
        );
        assert_eq!(of("opened door.lua"), "");
        assert_eq!(of("oh\nscripts/door.lua:12"), "");
    }
}
