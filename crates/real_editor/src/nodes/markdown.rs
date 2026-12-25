//! A script made of nodes as Markdown: what an assistant wrote becomes nodes,
//! and nodes become something that an assistant can read and change.

use egui::text::CCursor;
use egui::{Rect, Ui};
use real_script::nodes::{
    from_markdown, instructions, to_markdown, Catalogue, Frame, FromMarkdown, Graph, Problem,
    Section, EXAMPLE,
};

use super::*;

/// What was typed or pasted and is not in the graph yet.
pub struct Draft {
    file: String,
    text: String,
    problems: Vec<Problem>,
}

/// The nodes inside of each frame.
fn sections(graph: &Graph, catalogue: &Catalogue) -> Vec<Section> {
    let known = definitions(graph, catalogue);
    let shapes = shapes(graph, &known, &BTreeSet::new(), &shape::Measure::about());
    let frames = graph.frames.iter().map(|frame| {
        let rect = Rect::from_min_size(frame.at.into(), frame.size.into());
        let nodes = graph.nodes.iter().filter(|(id, node)| {
            let size = shapes.get(id).map_or(Vec2::ZERO, |shape| shape.size);
            rect.contains(Rect::from_min_size(node.at.into(), size).center())
        });
        Section {
            title: frame.text.clone(),
            color: frame.color,
            nodes: nodes.map(|(id, _)| *id).collect(),
        }
    });
    frames.collect()
}

pub fn write_markdown(graph: &Graph, catalogue: &Catalogue, file: &str) -> String {
    let sections = sections(graph, catalogue);
    to_markdown(graph, catalogue, &file_label(file), &sections)
}

/// The graph that Markdown describes, with places for all nodes and with its
/// frames.
pub fn read_markdown(text: &str, catalogue: &Catalogue) -> Result<FromMarkdown, Vec<Problem>> {
    let mut made = from_markdown(text, catalogue)?;
    tidy_graph(&mut made.graph, catalogue, None);
    for section in &made.sections {
        made.graph.frames.push(Frame {
            text: section.title.clone(),
            at: (0.0, 0.0),
            size: (0.0, 0.0),
            color: section.color,
        });
        let index = made.graph.frames.len() - 1;
        let ids = section.nodes.iter().copied().collect();
        frame_around(&mut made.graph, catalogue, index, &ids);
    }
    Ok(made)
}

/// The place in a text where a line begins, in letters.
fn start_of_line(text: &str, line: usize) -> usize {
    let before = text.split_inclusive('\n').take(line.saturating_sub(1));
    before.map(|line| line.chars().count()).sum()
}

const HINT: &str = "1.  Press \"Copy for an AI\" above. It copies how such a script is written.\n\
2.  Paste that into the AI of your choice, and say what the script should do.\n\
3.  Paste its answer here, and press \"Make nodes\".";

impl Nodes {
    pub(super) fn markdown_ui(
        &mut self,
        workspace: &mut Workspace,
        ui: &mut Ui,
        rect: Rect,
        file: &str,
        catalogue: &Catalogue,
    ) {
        self.draft = self.draft.take().filter(|draft| draft.file == file);
        let is_empty = self.pages[file].graph == Graph::default();
        let mut text = match &self.draft {
            Some(draft) => draft.text.clone(),
            None if is_empty => String::new(),
            None => self.written.text.clone(),
        };
        let id = egui::Id::unique("nodes as markdown");
        let bar = rect.with_max_y(rect.top() + 40.0);
        let mut goes_to = None;
        let mut makes = false;
        let row = egui::Layout::left_to_right(egui::Align::Center);
        let builder = egui::UiBuilder::new()
            .max_rect(bar.shrink2(egui::vec2(8.0, 4.0)))
            .id_salt("markdown bar");
        ui.scope_builder(builder.layout(row), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let hint = "Copy how such a script is written, with all nodes, for an AI of your \
                        choice. What this script does now is in it as well";
            let button = Tool::new(icons::ROBOT, hint)
                .color(BLUE)
                .text("Copy for an AI");
            let button = button.raised().show(ui);
            workspace.spots.push(("copy for an ai".into(), button.rect));
            if button.clicked() {
                let example = if is_empty { EXAMPLE } else { &*text };
                ui.ctx().copy_text(instructions(catalogue, example));
                workspace.say("Copied. Give it to an AI, and say what the script should do");
            }
            let Some(draft) = &self.draft else {
                return;
            };
            let is_right = draft.problems.is_empty();
            let button = Tool::new(
                icons::GRAPH,
                "Make nodes of this text. Undo brings the old ones back",
            );
            let button = button.color(GOOD).text("Make nodes").raised();
            let button = button.enabled(is_right).show(ui);
            workspace.spots.push(("make nodes".into(), button.rect));
            makes = button.clicked();
            let button = Tool::new(icons::ARROW_U_UP_LEFT, "Forget the changes to this text");
            if button.show(ui).clicked() {
                self.draft = None;
            }
        });
        if makes {
            if let Ok(made) = read_markdown(&text, catalogue) {
                let count = made.graph.nodes.len();
                let done = self.change(workspace, file, |graph| {
                    *graph = made.graph;
                    Ok(())
                });
                match done {
                    Ok(()) => {
                        self.draft = None;
                        if let Some(page) = self.pages.get_mut(file) {
                            page.selection.clear();
                            // From its beginning, as large as it can be read.
                            page.fit = Fit::Begin;
                        }
                        workspace.say(format!("Made {count} nodes"));
                    }
                    Err(problem) => workspace.say(problem),
                }
            }
            return;
        }
        let problems = match &self.draft {
            Some(draft) => &*draft.problems,
            None => &[],
        };
        let mut body = rect.with_min_y(bar.bottom());
        if !problems.is_empty() {
            let height = (34.0 + problems.len() as f32 * 38.0).min(body.height() * 0.45);
            let below = body.with_min_y(body.bottom() - height);
            body.max.y = below.top();
            ui.painter().rect_filled(below, 0.0, BACKGROUND);
            let builder = egui::UiBuilder::new()
                .max_rect(below.shrink2(egui::vec2(10.0, 6.0)))
                .id_salt("markdown problems");
            ui.scope_builder(builder, |ui| {
                let words = match problems.len() {
                    1 => "One line has to be corrected".to_string(),
                    count => format!("{count} lines have to be corrected"),
                };
                ui.label(widgets::label(icons::WARNING, WARN, &words));
                egui::ScrollArea::vertical()
                    .id_salt("wrong lines")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        for problem in problems {
                            let words = format!("Line {}: {}", problem.line, problem.text);
                            let words = egui::RichText::new(words).size(SMALL);
                            let line = egui::Label::new(words).wrap().sense(egui::Sense::click());
                            let line = ui.add(line).on_hover_cursor(egui::CursorIcon::PointingHand);
                            workspace.spots.push(("wrong line".into(), line.rect));
                            if line.clicked() {
                                goes_to = Some(problem.line);
                            }
                        }
                    });
            });
        }
        let builder = egui::UiBuilder::new()
            .max_rect(body)
            .id_salt("markdown body");
        ui.scope_builder(builder, |ui| {
            let scroll = egui::ScrollArea::both().id_salt("markdown text");
            scroll.auto_shrink(false).show(ui, |ui| {
                let mut layout = |ui: &Ui, text: &dyn egui::TextBuffer, _: f32| {
                    let job = text::colored(text.as_str());
                    ui.fonts_mut(|fonts| fonts.layout_job(job))
                };
                let edit = egui::TextEdit::multiline(&mut text)
                    .id(id)
                    .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(12, 8)))
                    .hint_text(egui::RichText::new(HINT).color(WEAK))
                    .lock_focus(true)
                    .desired_width(f32::INFINITY)
                    .min_size(body.size() - egui::vec2(4.0, 4.0))
                    .layouter(&mut layout);
                let mut output = edit.show(ui);
                workspace
                    .spots
                    .push(("markdown".into(), output.response.rect.intersect(body)));
                if output.response.changed() {
                    let problems = from_markdown(&text, catalogue).err();
                    self.draft = Some(Draft {
                        file: file.into(),
                        problems: problems.unwrap_or_default(),
                        text: text.clone(),
                    });
                }
                if let Some(line) = goes_to {
                    let first = start_of_line(&text, line);
                    let last = start_of_line(&text, line + 1).saturating_sub(1);
                    let at = CCursor::new(first);
                    let range = egui::text::CCursorRange::two(at, CCursor::new(last.max(first)));
                    output.state.cursor.set_char_range(Some(range));
                    output.state.store(ui.ctx(), id);
                    ui.memory_mut(|memory| memory.request_focus(id));
                    let place = output.galley.pos_from_cursor(at);
                    let place = place.translate(output.galley_pos.to_vec2());
                    ui.scroll_to_rect(place, Some(egui::Align::Center));
                }
            });
        });
    }
}
