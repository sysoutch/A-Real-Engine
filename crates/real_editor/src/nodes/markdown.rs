//! A script made of nodes as Markdown: what an assistant wrote becomes nodes,
//! and nodes become something that an assistant can read and change.

use egui::text::CCursor;
use egui::{Rect, Ui};
use real_script::nodes::{
    from_markdown, instructions, to_markdown, Catalogue, Frame, FromMarkdown, Graph, Problem,
    Section, EXAMPLE,
};

use super::language::Catalogue as All;
use super::*;

/// What was typed or pasted and is not in the graph yet.
pub struct Draft {
    file: String,
    text: String,
    problems: Vec<Problem>,
}

/// The nodes inside of each frame.
fn sections(graph: &Graph, catalogue: &Catalogue) -> Vec<Section> {
    let known = known_of(graph, catalogue);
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

/// A script or a model as Markdown.
pub(super) fn write(sheet: &Sheet, all: &All, file: &str) -> String {
    if let Some(script) = all.script() {
        return write_markdown(sheet, script, file);
    }
    real_geometry::to_markdown(&sheet.model(), &file_label(file)).unwrap_or_else(|circle| {
        let circle = circle.iter().filter_map(|id| sheet.nodes.get(id));
        let circle: Vec<&str> = circle.map(|node| &*node.kind).collect();
        format!(
            "<!-- These nodes need each other, so they have no order: {} -->\n",
            circle.join(", ")
        )
    })
}

/// The problems of a text, or what it describes.
fn read(text: &str, all: &All) -> Result<Sheet, Vec<Problem>> {
    if let Some(script) = all.script() {
        return read_markdown(text, script).map(|made| made.graph.into());
    }
    match real_geometry::from_markdown(text) {
        Ok(made) => Ok(tidy_model(made.graph).into()),
        Err(problems) => {
            let problems = problems.into_iter();
            let problems = problems.map(|one| Problem {
                line: one.line,
                text: one.text,
            });
            Err(problems.collect())
        }
    }
}

/// What an AI has to know, with the nodes as they are now.
fn for_an_ai(all: &All, now: Option<&str>) -> String {
    if let Some(script) = all.script() {
        return instructions(script, now.unwrap_or(EXAMPLE));
    }
    let mut text = real_geometry::instructions("");
    if let Some(now) = now {
        text += &format!("\n# The model as it is now\n\n```markdown\n{now}\n```\n");
    }
    text
}

/// The place in a text where a line begins, in letters.
fn start_of_line(text: &str, line: usize) -> usize {
    let before = text.split_inclusive('\n').take(line.saturating_sub(1));
    before.map(|line| line.chars().count()).sum()
}

const MODEL_HINT: &str =
    "1.  Press \"Copy for an AI\" above. It copies how such a model is written.\n\
2.  Paste that into the AI of your choice, and say what the model should look like.\n\
3.  Paste its answer here, and press \"Make nodes\".";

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
        catalogue: &All,
    ) {
        let is_model = Language::of(file) == Language::Model;
        self.draft = self.draft.take().filter(|draft| draft.file == file);
        let is_empty = self.pages[file].graph.is_empty();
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
            let hint = match is_model {
                true => {
                    "Copy how such a model is written, with all nodes, for an AI of your choice. \
                     This model as it is now is in it as well"
                }
                false => {
                    "Copy how such a script is written, with all nodes, for an AI of your choice. \
                     What this script does now is in it as well"
                }
            };
            let button = Tool::new(icons::ROBOT, hint)
                .color(BLUE)
                .text("Copy for an AI");
            let button = button.raised().show(ui);
            workspace.spots.push(("copy for an ai".into(), button.rect));
            if button.clicked() {
                let now = (!is_empty).then_some(&*text);
                ui.ctx().copy_text(for_an_ai(catalogue, now));
                workspace.say(match is_model {
                    true => "Copied. Give it to an AI, and say what the model should look like",
                    false => "Copied. Give it to an AI, and say what the script should do",
                });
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
            if let Ok(made) = read(&text, catalogue) {
                let count = made.nodes.len();
                let done = self.change_sheet(workspace, file, |sheet| {
                    *sheet = made;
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
                    .hint_text(
                        egui::RichText::new(if is_model { MODEL_HINT } else { HINT }).color(WEAK),
                    )
                    .lock_focus(true)
                    .desired_width(f32::INFINITY)
                    .min_size(body.size() - egui::vec2(4.0, 4.0))
                    .layouter(&mut layout);
                let mut output = edit.show(ui);
                workspace
                    .spots
                    .push(("markdown".into(), output.response.rect.intersect(body)));
                if output.response.changed() {
                    let problems = read(&text, catalogue).err();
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
