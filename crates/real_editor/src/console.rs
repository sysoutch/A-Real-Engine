//! Shows log messages from the editor and the game.

use std::sync::Mutex;

use egui::{Color32, RichText, Ui};
use log::Level;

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
        eprintln!("{}: {text}", record.level());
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

pub fn ui(ui: &mut Ui) {
    let mut messages = MESSAGES.lock().unwrap_or_else(|error| error.into_inner());
    ui.horizontal(|ui| {
        if ui.button("Clear").clicked() {
            messages.clear();
        }
        ui.weak(format!("{} messages", messages.len()));
    });
    ui.separator();
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .stick_to_bottom(true)
        .show(ui, |ui| {
            for message in messages.iter() {
                let color = match message.level {
                    Level::Error => Color32::from_rgb(255, 110, 100),
                    Level::Warn => Color32::from_rgb(240, 195, 90),
                    _ => ui.visuals().text_color(),
                };
                let mut text = message.text.clone();
                if message.count > 1 {
                    text += &format!("  (×{})", message.count);
                }
                ui.add(egui::Label::new(RichText::new(text).color(color)).wrap());
            }
        });
}
