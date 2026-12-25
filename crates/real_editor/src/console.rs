//! Shows log messages from the editor and the game.

use std::io::Write;
use std::sync::Mutex;

use egui::{Color32, RichText, Ui};
use log::Level;

use crate::icons;
use crate::theme::*;
use crate::widgets::{self, Tool};

const MAX_MESSAGES: usize = 1000;

#[derive(Clone)]
struct Message {
    level: Level,
    text: String,
    /// How many times in a row it was logged.
    count: u32,
    /// From the engine or the game, not from a library below them.
    own: bool,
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
            Some(last) if last.text == text && last.level == record.level() => last.count += 1,
            _ => messages.push(Message {
                level: record.level(),
                text,
                count: 1,
                own: record.target().starts_with("real_"),
            }),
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

/// The newest messages, oldest first: level, text, and how often in a row.
/// Without `libraries`, warnings of graphics and sound libraries are left
/// out: drivers write many that say nothing about the game.
pub fn recent(count: usize, libraries: bool) -> Vec<(Level, String, u32)> {
    let messages = MESSAGES.lock().unwrap_or_else(|error| error.into_inner());
    let wanted: Vec<&Message> = messages
        .iter()
        .filter(|message| libraries || message.own || message.level == Level::Error)
        .collect();
    let from = wanted.len().saturating_sub(count);
    wanted[from..]
        .iter()
        .map(|message| (message.level, message.text.clone(), message.count))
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
}

impl Default for Shown {
    fn default() -> Self {
        Self {
            errors: true,
            warnings: true,
            notes: true,
            search: String::new(),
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

/// The script and the node that a message is about, as in
/// `scripts/door.nodes.ron: Position (node 3): there is no object`.
fn node_of(text: &str) -> Option<(String, u32)> {
    let (file, rest) = text.split_once(": ")?;
    let (_, rest) = rest.split_once(" (node ")?;
    let (node, _) = rest.split_once(')')?;
    let is_script = file.ends_with(real_runtime::NODES_END);
    is_script.then_some((file.into(), node.parse().ok()?))
}

/// Returns the script and the node that shall be shown.
pub fn ui(ui: &mut Ui, spots: &mut Vec<(String, egui::Rect)>) -> Option<(String, u32)> {
    let mut wanted_node = None;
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
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .stick_to_bottom(true)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (index, message) in lines.iter().enumerate() {
                let (icon, color) = look(message.level);
                let fill = match index % 2 {
                    0 => ui.visuals().faint_bg_color,
                    _ => Color32::TRANSPARENT,
                };
                let row = egui::Frame::new()
                    .fill(fill)
                    .inner_margin(egui::Margin::symmetric(10, 5));
                row.show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_top(|ui| {
                        let icon = RichText::new(icon).font(solid(16.0)).color(color);
                        ui.label(icon);
                        if message.count > 1 {
                            let count = format!("×{}", message.count);
                            ui.label(RichText::new(count).color(WEAK));
                        }
                        if let Some(node) = node_of(&message.text) {
                            let icon = RichText::new(icons::GRAPH).font(solid(16.0));
                            let icon = egui::Label::new(icon.color(ACCENT));
                            let button = ui
                                .add(icon.sense(egui::Sense::click()))
                                .on_hover_text("Show the node")
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            spots.push(("node of message".into(), button.rect));
                            if button.clicked() {
                                wanted_node = Some(node);
                            }
                        }
                        let color = match message.level {
                            Level::Error => mix(ERROR, TEXT, 0.35),
                            _ => TEXT,
                        };
                        let text = RichText::new(&message.text).color(color);
                        ui.add(egui::Label::new(text).wrap());
                    });
                });
            }
        });
    ui.data_mut(|data| data.insert_temp(id, shown));
    wanted_node
}
