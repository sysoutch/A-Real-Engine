//! The same script as Lua, JavaScript or Markdown, beside the graph. It shows how
//! what was connected would be written.

use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, Rect, Ui};
use real_script::nodes::{to_text, TextLanguage};

use super::language::Catalogue;
use super::sheet::{Language, Sheet};
use super::Nodes;
use crate::icons;
use crate::theme::*;
use crate::widgets::{self, Tool};
use crate::workspace::{file_label, Workspace};

/// What the script is shown as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Code(TextLanguage),
    /// Can be changed, and turned into nodes again.
    Markdown,
}

impl View {
    const ALL: [Self; 3] = [
        Self::Code(TextLanguage::Lua),
        Self::Code(TextLanguage::JavaScript),
        Self::Markdown,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Code(language) => language.name(),
            Self::Markdown => "Markdown",
        }
    }
}

/// The last text, which is written anew only when the graph changes.
#[derive(Default)]
pub struct Written {
    of: Option<(Sheet, View, String)>,
    pub text: String,
}

const WORDS: &[&str] = &[
    "and",
    "break",
    "case",
    "class",
    "const",
    "continue",
    "do",
    "else",
    "elseif",
    "end",
    "export",
    "default",
    "extends",
    "false",
    "for",
    "function",
    "function*",
    "if",
    "in",
    "let",
    "local",
    "new",
    "nil",
    "not",
    "null",
    "of",
    "or",
    "repeat",
    "return",
    "switch",
    "then",
    "this",
    "true",
    "undefined",
    "until",
    "while",
    "yield",
];

fn is_part(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

/// Colors for the words of both languages.
pub fn colored(text: &str) -> LayoutJob {
    let mut job = LayoutJob::default();
    let mono = FontId::monospace(12.5);
    let mut add = |part: &str, color: Color32| {
        job.append(part, 0.0, TextFormat::simple(mono.clone(), color));
    };
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let until = |found: Option<usize>| found.unwrap_or(rest.len());
        let (end, color) = if rest.starts_with("# ") || rest.starts_with("## ") {
            // Headings, which only Markdown has.
            (until(rest.find('\n')), YELLOW)
        } else if ["--", "//", "<!--"].iter().any(|one| rest.starts_with(one)) {
            (until(rest.find('\n')), FAINT)
        } else if first == '"' || first == '`' {
            let mut end = rest.len();
            let mut is_escaped = false;
            for (at, letter) in rest.char_indices().skip(1) {
                if letter == first && !is_escaped {
                    end = at + 1;
                    break;
                }
                is_escaped = letter == '\\' && !is_escaped;
            }
            (end, APRICOT)
        } else if first.is_ascii_digit() {
            let ends = |letter: char| !(letter.is_ascii_alphanumeric() || letter == '.');
            (until(rest.find(ends)), GREEN)
        } else if is_part(first) {
            let end = until(rest.find(|letter: char| !is_part(letter)));
            let word = &rest[..end];
            let color = match () {
                _ if WORDS.contains(&word) => PINK,
                _ if rest[end..].starts_with('(') => BLUE,
                _ => TEXT,
            };
            (end, color)
        } else {
            let plain = |letter: char| is_part(letter) || "\"`-/#<".contains(letter);
            let end = rest
                .char_indices()
                .skip(1)
                .find(|(_, letter)| plain(*letter));
            (end.map_or(rest.len(), |(at, _)| at), WEAK)
        };
        let end = end.max(first.len_utf8());
        add(&rest[..end], color);
        rest = &rest[end..];
    }
    job
}

impl Nodes {
    pub(super) fn text_ui(
        &mut self,
        workspace: &mut Workspace,
        ui: &mut Ui,
        rect: Rect,
        file: &str,
        catalogue: &Catalogue,
        view: View,
    ) {
        let graph = &self.pages[file].graph;
        let is_same = self
            .written
            .of
            .as_ref()
            .is_some_and(|(old, words, name)| (old, *words, &**name) == (graph, view, file));
        if !is_same {
            let name = file_label(file);
            self.written.text = match view {
                View::Code(language) => catalogue.script().map_or(String::new(), |script| {
                    to_text(graph.script(), script, &name, language)
                }),
                View::Markdown => super::markdown::write(graph, catalogue, file),
            };
            self.written.of = Some((graph.clone(), view, file.into()));
        }
        ui.painter().rect_filled(rect, 0.0, INPUT);
        let builder = egui::UiBuilder::new().max_rect(rect).id_salt("nodes text");
        let mut panel = ui.new_child(builder);
        panel.set_clip_rect(rect.intersect(ui.clip_rect()));
        let ui = &mut panel;
        let head = rect.with_max_y(rect.top() + 34.0);
        ui.painter().rect_filled(head, 0.0, BACKGROUND);
        let row = egui::Layout::left_to_right(egui::Align::Center);
        let builder = egui::UiBuilder::new().max_rect(head.shrink2(egui::vec2(6.0, 2.0)));
        ui.scope_builder(builder.layout(row), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let is_model = Language::of(file) == Language::Model;
            if is_model {
                // There is no other language for them.
                ui.add_space(6.0);
                ui.label(egui::RichText::new(View::Markdown.name()).font(medium(BODY)));
                ui.add_space(6.0);
            }
            for one in View::ALL.into_iter().filter(|_| !is_model) {
                let button = Tool::new("", "").text(one.name()).on(one == view).show(ui);
                workspace
                    .spots
                    .push((format!("text {}", one.name()), button.rect));
                if button.clicked() {
                    self.text = Some(one);
                }
            }
            widgets::divider(ui, widgets::SMALLER);
            if Tool::new(icons::COPY, "Copy the text").show(ui).clicked() {
                ui.ctx().copy_text(self.written.text.clone());
                workspace.say("Copied");
            }
            let hint = "Save it as a script of its own, which goes on without the nodes";
            let language = match view {
                View::Code(language) => Some(language),
                View::Markdown => None,
            };
            let language = language.filter(|_| {
                let save = Tool::new(icons::FLOPPY_DISK, hint).show(ui);
                workspace.spots.push(("save as text".into(), save.rect));
                save.clicked()
            });
            if let Some(language) = language {
                let name = file_label(file);
                let new = workspace.free_name("scripts", &name, language.end());
                match workspace.project.write(&new, &self.written.text) {
                    Ok(()) => {
                        workspace.refresh();
                        workspace.say(format!("Saved as {new}"));
                    }
                    Err(problem) => workspace.say(problem),
                }
            }
            if Tool::new(icons::X, "Close").show(ui).clicked() {
                self.text = None;
            }
        });
        let body = rect.with_min_y(head.bottom());
        if view == View::Markdown {
            return self.markdown_ui(workspace, ui, body, file, catalogue);
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
            egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
                let frame = egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 8));
                frame.show(ui, |ui| {
                    let text = colored(&self.written.text);
                    ui.add(egui::Label::new(text).extend().selectable(true));
                });
            });
        });
    }
}
