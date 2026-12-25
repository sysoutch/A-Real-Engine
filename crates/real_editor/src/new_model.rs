//! The window for a new model. It offers what is built in first, then an
//! assistant that builds one from parts, and at last the AI model of URage Now.

mod request;
#[cfg(test)]
mod tests;

use egui::{vec2, DragValue, Rect, RichText, Sense, Stroke, Ui};
use real_runtime::AssetKind;

use crate::built::model_file;
use crate::icons;
use crate::kinds;
use crate::theme::*;
use crate::urage::{self, Phase};
use crate::widgets::{self, Tool};
use crate::workspace::{file_label, Action, Dialog, Workspace};

const LARGEST: egui::Vec2 = vec2(960.0, 720.0);
const AROUND: egui::Vec2 = vec2(72.0, 84.0);
/// Below this width, everything is in one column.
const SIDE_BY_SIDE: f32 = 640.0;
const SIDE: f32 = 300.0;
/// Triangles of things that are simple, usual or have many parts.
const DETAILS: [(&str, &str, u32); 3] = [
    ("Simple", "A crate, a stone, a coin", 1500),
    ("Usual", "A barrel, a lamp, furniture", 5000),
    ("Fine", "A house, a machine, a figure", 15000),
];
/// How high the picture is shown beside the finished model.
const ORIGINAL: f32 = 190.0;
const HIGHEST: f32 = 100.0;

/// The ways to a new model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Way {
    #[default]
    BuiltIn,
    Assistant,
    Urage,
}

/// What an assistant was asked for.
#[derive(Debug, Clone, PartialEq)]
pub struct Asked {
    /// The file that it will write.
    pub file: String,
    pub text: String,
    /// How often it was built since.
    pub rounds: u32,
    /// Whether somebody saw it.
    pub seen: bool,
}

/// What is chosen in the window. Words, picture and name are the same for all
/// ways, and are kept with those for URage Now.
#[derive(Debug, Clone, PartialEq)]
pub struct NewModel {
    pub way: Way,
    /// In meters. 0 if the assistant shall find out.
    pub height: f32,
    pub detail: usize,
    /// What a game shall move, such as a lid.
    pub moves: String,
    pub asked: Option<Asked>,
    /// URage Now paints a picture for the assistant.
    pub paints: bool,
    /// Whether the text that is copied shows.
    reads: bool,
}

impl Default for NewModel {
    fn default() -> Self {
        Self {
            way: Way::default(),
            height: 0.0,
            detail: 1,
            moves: String::new(),
            asked: None,
            paints: false,
            reads: false,
        }
    }
}

impl NewModel {
    /// An assistant wrote this model. Returns whether it is the one that was
    /// asked for.
    pub fn was_built(&mut self, file: &str) -> bool {
        let Some(asked) = self.asked.as_mut().filter(|asked| asked.file == file) else {
            return false;
        };
        asked.rounds += 1;
        asked.seen = false;
        true
    }

    pub fn is_ready(&self) -> bool {
        let asked = self.asked.as_ref();
        asked.is_some_and(|asked| asked.rounds > 0 && !asked.seen)
    }
}

impl Workspace {
    /// Opens the window where something is going on, or with what is built in.
    /// With a picture of the project, an assistant can build after it.
    pub fn open_new_model(&mut self, picture: Option<&str>) {
        let is_busy = self.urage.is_working() || self.urage.wants_a_look();
        if is_busy && picture.is_none() {
            return self.open_urage(None);
        }
        self.urage.look_again();
        let is_over = self.new_model.asked.as_ref();
        let is_over = is_over.is_some_and(|asked| asked.rounds > 0 && asked.seen);
        if is_over || picture.is_some() {
            self.forget_request();
        }
        self.new_model.way = match (picture, &self.new_model.asked) {
            (None, None) => Way::BuiltIn,
            _ => Way::Assistant,
        };
        if let Some(picture) = picture {
            self.urage.form.about.clear();
            self.urage.form.name.clear();
            self.choose_picture(picture);
        }
        self.dialog = Some(Dialog::NewModel);
    }

    fn forget_request(&mut self) {
        self.new_model.asked = None;
        let form = &mut self.urage.form;
        (form.replace, form.picture) = (false, None);
        form.about.clear();
        form.name.clear();
        self.new_model.moves.clear();
        self.urage.renew_picture();
    }
}

/// Returns whether to keep the window open.
pub fn show(ui: &mut Ui, workspace: &mut Workspace) -> bool {
    let room = ui.ctx().content_rect().size() - AROUND;
    let size = room.min(LARGEST).max(vec2(260.0, 200.0));
    ui.set_width(size.x);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let mut stays = true;
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.set_clip_rect(rect.expand(4.0));
        let narrow = rect.width() < SIDE_BY_SIDE;
        stays &= head(ui);
        ui.add_space(10.0);
        ways(ui, workspace, narrow);
        ui.add_space(10.0);
        stays &= match workspace.new_model.way {
            Way::BuiltIn => built_in(ui, workspace, narrow),
            Way::Assistant => assistant(ui, workspace, narrow),
            Way::Urage => urage::content(ui, workspace, narrow),
        };
    });
    if workspace.urage.is_looking() {
        ui.ctx().request_repaint();
    }
    stays
}

fn head(ui: &mut Ui) -> bool {
    let mut stays = true;
    ui.horizontal(|ui| {
        widgets::badge(ui, icons::CUBE, PURPLE, 34.0);
        let width = ui.available_width() - 40.0;
        ui.label(widgets::line(ui, "New model", medium(18.0), width));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let close = Tool::new(icons::X, "Close").color(WEAK).show(ui);
            stays = !close.clicked();
        });
    });
    stays
}

fn ways(ui: &mut Ui, workspace: &mut Workspace, narrow: bool) {
    let third = (ui.available_width() - 8.0) / 3.0;
    let icons_too = !narrow || third > 130.0;
    widgets::group(ui, |ui| {
        for (way, icon, long, short, hint) in [
            (
                Way::BuiltIn,
                icons::SQUARES_FOUR,
                "Built in",
                "Built in",
                "Things that the engine makes from numbers. They are there at once",
            ),
            (
                Way::Assistant,
                icons::ROBOT,
                "Built by your assistant",
                "Assistant",
                "Your AI assistant builds it from parts, after your words or a picture",
            ),
            (
                Way::Urage,
                icons::MAGIC_WAND,
                "AI model in URage Now",
                "URage Now",
                "An AI model on this computer makes it from a picture",
            ),
        ] {
            let text = if narrow { short } else { long };
            let icon = if icons_too { icon } else { "" };
            let tool = Tool::new(icon, hint).text(text).wide(third);
            let button = tool.on(workspace.new_model.way == way).show(ui);
            workspace
                .spots
                .push((format!("way {}", short.to_lowercase()), button.rect));
            if button.clicked() {
                workspace.new_model.way = way;
                workspace.urage.problem = None;
            }
        }
    });
}

/// The room above the buttons, and that for them.
fn split(ui: &Ui, narrow: bool) -> (Rect, Rect) {
    let whole = ui.available_rect_before_wrap();
    let foot = if narrow { 84.0 } else { 46.0 };
    let (above, below) = whole.split_top_bottom_at_y(whole.bottom() - foot);
    (above, below.with_min_y(below.top() + 12.0))
}

/// The line about how things are, and the buttons to its right.
fn foot(
    ui: &mut Ui,
    room: Rect,
    narrow: bool,
    (icon, color, words): (&str, egui::Color32, &str),
    buttons: impl FnOnce(&mut Ui),
) {
    ui.scope_builder(egui::UiBuilder::new().max_rect(room), |ui| {
        let right = egui::Layout::right_to_left(egui::Align::Center);
        let row = vec2(ui.available_width(), 34.0);
        if narrow {
            widgets::status(ui, icon, color, words, words);
            ui.add_space(4.0);
            ui.allocate_ui_with_layout(row, right, buttons);
        } else {
            ui.allocate_ui_with_layout(row, right, |ui| {
                buttons(ui);
                widgets::status(ui, icon, color, words, words);
            });
        }
    });
}

/// Says that ground is made in another way, if the words sound like it.
/// Returns whether to go there.
fn terrain(ui: &mut Ui, workspace: &Workspace) -> bool {
    let mut opens = false;
    if workspace.urage.form.is_about_terrain() {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(icons::MOUNTAINS)
                    .font(solid(15.0))
                    .color(GREEN),
            );
            ui.label("Ground and landscapes are made in Worlds.");
            opens = ui.link("Open Worlds").clicked();
        });
    }
    opens
}

fn open_worlds(workspace: &mut Workspace) -> bool {
    workspace.worlds.look_again();
    workspace.dialog = Some(Dialog::Worlds);
    false
}

// --------------------------------------------------------------------- built in

fn built_in(ui: &mut Ui, workspace: &mut Workspace, narrow: bool) -> bool {
    let (above, below) = split(ui, narrow);
    let mut chosen = None;
    let mut to_worlds = false;
    let found = kinds::like(&workspace.urage.form.about);
    let is_ground = found.is_empty() && workspace.urage.form.is_about_terrain();
    ui.scope_builder(egui::UiBuilder::new().max_rect(above), |ui| {
        let width = ui.available_width();
        let hint = "What do you need? A chest, a door, a tree…";
        let field = widgets::search(ui, &mut workspace.urage.form.about, hint, width);
        workspace.spots.push(("what".into(), field.rect));
        if !is_ground {
            to_worlds = terrain(ui, workspace);
        }
        ui.add_space(8.0);
        if is_ground {
            let words = "Worlds builds whole landscapes from words: ground, water and forests.";
            return widgets::nothing(ui, icons::MOUNTAINS, words);
        }
        if found.is_empty() {
            let words = format!(
                "There is no “{}” yet. Your assistant can build one.",
                workspace.urage.form.about.trim()
            );
            widgets::nothing(ui, icons::CUBE, &words);
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt("built in")
            .auto_shrink(false)
            .show(ui, |ui| {
                chosen = kinds::shelves(ui, &found, &mut workspace.spots)
            });
    });
    let words = match found.is_empty() {
        true if is_ground => "Ground is not made as a model.",
        true => "Nothing built in fits.",
        false => "A click puts it into the scene.",
    };
    let mut asks = false;
    foot(ui, below, narrow, (icons::INFO, WEAK, words), |ui| {
        let icon = icons::ROBOT;
        if is_ground {
            let button = widgets::primary(ui, icons::MOUNTAINS, "Open Worlds", true);
            workspace.spots.push(("open worlds".into(), button.rect));
            to_worlds = button.clicked();
            return;
        }
        let button = match found.is_empty() {
            true => widgets::primary(ui, icon, "Have it built", true),
            false => widgets::secondary(ui, icon, "Something else"),
        };
        workspace.spots.push(("have it built".into(), button.rect));
        asks = button.clicked();
    });
    if asks {
        workspace.new_model.way = Way::Assistant;
    }
    if to_worlds {
        return open_worlds(workspace);
    }
    if let Some(name) = chosen {
        if workspace.play.is_some() {
            workspace.say("Stop the game to change the scene");
            return true;
        }
        workspace.run(Action::Create(name, None));
        return false;
    }
    true
}

// -------------------------------------------------------------------- assistant

fn assistant(ui: &mut Ui, workspace: &mut Workspace, narrow: bool) -> bool {
    match workspace.new_model.asked.clone() {
        Some(asked) => waiting(ui, workspace, narrow, &asked),
        None => asking(ui, workspace, narrow),
    }
}

fn asking(ui: &mut Ui, workspace: &mut Workspace, narrow: bool) -> bool {
    let (above, below) = split(ui, narrow);
    let mut to_worlds = false;
    let mut paints = false;
    let mut both = |ui: &mut Ui, workspace: &mut Workspace| {
        to_worlds |= form(ui, workspace, &mut paints);
    };
    if narrow {
        ui.scope_builder(egui::UiBuilder::new().max_rect(above), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("request")
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width() - 8.0);
                    both(ui, workspace);
                    ui.add_space(14.0);
                    about(ui, workspace);
                });
        });
    } else {
        let (left, right) = above.split_left_right_at_x(above.right() - SIDE);
        let left = left.with_max_x(left.right() - 22.0);
        ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("request")
                .auto_shrink(false)
                .show(ui, |ui| both(ui, workspace));
        });
        ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("about assistants")
                .auto_shrink(false)
                .show(ui, |ui| about(ui, workspace));
        });
    }
    let check = workspace.check_request();
    let status = match (&workspace.urage.problem, &check) {
        (Some(problem), _) => (icons::WARNING_CIRCLE, ERROR, problem.clone()),
        (_, Err(problem)) => (icons::INFO, WEAK, problem.clone()),
        _ => {
            let words = "Copies what to build, for the AI that you work with.";
            (icons::INFO, WEAK, words.into())
        }
    };
    let mut copies = false;
    let line = (status.0, status.1, status.2.as_str());
    foot(ui, below, narrow, line, |ui| {
        let ready = check.is_ok();
        let button = widgets::primary(ui, icons::COPY, "Copy the request", ready);
        workspace.spots.push(("copy request".into(), button.rect));
        copies = button.clicked();
    });
    if copies {
        match workspace.ask_assistant() {
            Ok(text) => ui.ctx().copy_text(text),
            Err(problem) => workspace.urage.problem = Some(problem),
        }
    }
    if paints {
        workspace.paint_for_assistant();
    }
    match to_worlds {
        true => open_worlds(workspace),
        false => true,
    }
}

/// What it shall be. Returns whether to make a landscape instead.
fn form(ui: &mut Ui, workspace: &mut Workspace, paints: &mut bool) -> bool {
    ui.spacing_mut().item_spacing.y = 3.0;
    ui.label(RichText::new("What is it?").font(medium(BODY)));
    ui.add_space(3.0);
    let field = egui::TextEdit::multiline(&mut workspace.urage.form.about)
        .hint_text("An old street lamp of cast iron, with a warm light and a small roof")
        .margin(egui::Margin::symmetric(10, 8))
        .desired_rows(3)
        .desired_width(f32::INFINITY);
    let field = ui.add(field);
    workspace.spots.push(("about".into(), field.rect));
    if field.changed() {
        workspace.urage.problem = None;
    }
    let to_worlds = terrain(ui, workspace);

    urage::above(ui, "A picture helps a lot");
    urage::picture_field(ui, workspace, |ui, workspace| {
        if !workspace.urage.answers {
            return;
        }
        let ready = !workspace.urage.form.about.trim().is_empty() && !workspace.urage.is_working();
        ui.add_enabled_ui(ready, |ui| {
            let button = widgets::secondary(ui, icons::PAINT_BRUSH, "Paint one from the words");
            workspace.spots.push(("paint one".into(), button.rect));
            *paints = button
                .on_hover_text("URage Now paints it with Qwen-Image, on this computer")
                .on_disabled_hover_text("Say what it is first")
                .clicked();
        });
    });

    urage::above(ui, "Name");
    urage::name_field(ui, workspace, true);

    urage::above(ui, "How much detail?");
    let third = (ui.available_width() - 8.0) / 3.0;
    let detail = &mut workspace.new_model.detail;
    widgets::group(ui, |ui| {
        for (index, (text, hint, _)) in DETAILS.iter().enumerate() {
            let tool = Tool::new("", hint).text(text).wide(third);
            if tool.on(*detail == index).show(ui).clicked() {
                *detail = index;
            }
        }
    });

    urage::above(ui, "How tall?");
    let height = &mut workspace.new_model.height;
    let half = (ui.available_width() - 6.0) * 0.5;
    widgets::group(ui, |ui| {
        let is_own = *height > 0.0;
        for (own, text) in [(false, "Like the real one"), (true, "My own height")] {
            let tool = Tool::new("", "In meters").text(text).wide(half);
            let button = tool.on(is_own == own).show(ui);
            workspace.spots.push((text.to_lowercase(), button.rect));
            if button.clicked() && is_own != own {
                *height = if own { 1.0 } else { 0.0 };
            }
        }
    });
    if *height > 0.0 {
        ui.add_space(4.0);
        let field = DragValue::new(height).range(0.01..=HIGHEST).speed(0.02);
        ui.add_sized([90.0, 26.0], field.max_decimals(2).suffix(" m"));
    }

    urage::above(ui, "What shall move by itself?");
    let field = egui::TextEdit::singleline(&mut workspace.new_model.moves)
        .hint_text("Nothing. Or a lid, a door, the wheels…")
        .margin(egui::Margin::symmetric(10, 7))
        .desired_width(f32::INFINITY);
    ui.add(field);
    ui.add_space(4.0);
    to_worlds
}

fn card(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    let frame = egui::Frame::new()
        .fill(SIDEBAR)
        .corner_radius(RADIUS)
        .inner_margin(12);
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        content(ui);
    });
}

fn small(ui: &mut Ui, words: &str) {
    let words = RichText::new(words).size(SMALL).color(WEAK);
    ui.add(egui::Label::new(words).wrap());
}

/// How it goes, and whether an assistant is there.
fn about(ui: &mut Ui, workspace: &mut Workspace) {
    connection(ui, workspace);
    ui.add_space(10.0);
    card(ui, |ui| {
        ui.label(RichText::new("How it goes").font(medium(BODY)));
        ui.add_space(6.0);
        for (icon, title, words) in [
            (
                icons::COPY,
                "Copy the request",
                "It says what to build and how.",
            ),
            (
                icons::CHAT_TEXT,
                "Paste it to your assistant",
                "Such as Claude Code, opened in the folder of this project.",
            ),
            (
                icons::CUBE,
                "Watch it grow here",
                "It builds with parts and compares with your picture.",
            ),
        ] {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.label(RichText::new(icon).font(solid(20.0)).color(PURPLE));
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(title);
                    small(ui, words);
                });
            });
            ui.add_space(6.0);
        }
    });
    ui.add_space(10.0);
    card(ui, |ui| {
        ui.label(widgets::label(icons::CHECK_CIRCLE, GOOD, "It is yours"));
        ui.add_space(4.0);
        small(
            ui,
            "A model from parts and measurements is small, comes with a low-poly version, and can \
             be changed later. No AI model for 3D is used, so none of their licenses apply. Only \
             do not have somebody else's design copied.",
        );
    });
}

fn connection(ui: &mut Ui, workspace: &mut Workspace) {
    let activity = crate::assistant::activity();
    let is_set_up = crate::assistant::is_set_up(&workspace.project.folder);
    let (color, title, words) = match (&activity, is_set_up) {
        (Some((true, _)), _) => (
            GOOD,
            "Your assistant is at work",
            "It uses this editor now.",
        ),
        (Some(_), _) => (
            GOOD,
            "Your assistant is connected",
            "It used this editor before.",
        ),
        (None, true) => (
            ACCENT,
            "Ready for an assistant",
            "This project tells it how to use the editor. None did since the editor was opened.",
        ),
        (None, false) => (
            WARN,
            "Not set up for an assistant",
            "It needs four small files in the project to work in this editor.",
        ),
    };
    let frame = egui::Frame::new()
        .fill(mix(BACKGROUND, color, 0.10))
        .stroke(Stroke::new(1.0, mix(BACKGROUND, color, 0.4)))
        .corner_radius(RADIUS)
        .inner_margin(12);
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(widgets::label(icons::ROBOT, color, title));
        ui.add_space(3.0);
        small(ui, words);
        if activity.is_none() && !is_set_up {
            ui.add_space(6.0);
            let button = widgets::secondary(ui, icons::CHECK, "Set it up");
            workspace.spots.push(("set up".into(), button.rect));
            if button.clicked() {
                workspace.set_up_assistant();
            }
        }
    });
}

/// A line at the bottom of a picture.
fn caption(ui: &Ui, room: Rect, words: &str) {
    let at = room.center_bottom();
    ui.painter()
        .text(at, egui::Align2::CENTER_BOTTOM, words, font(SMALL), WEAK);
}

/// After the request was copied: the model as far as it is.
fn waiting(ui: &mut Ui, workspace: &mut Workspace, narrow: bool, asked: &Asked) -> bool {
    let (above, below) = split(ui, narrow);
    let is_there = asked.rounds > 0;
    if let Some(own) = workspace.new_model.asked.as_mut() {
        own.seen = is_there;
    }
    let (stage, side) = match narrow {
        true => {
            let high = (above.height() - 190.0).max(above.height() * 0.45);
            let (stage, side) = above.split_top_bottom_at_y(above.top() + high);
            (stage, side.with_min_y(side.top() + 10.0))
        }
        false => {
            let (stage, side) = above.split_left_right_at_x(above.right() - SIDE);
            (stage.with_max_x(stage.right() - 22.0), side)
        }
    };
    match is_there {
        true => urage::show_models(ui, workspace, stage, &asked.file),
        false => {
            ui.painter().rect_filled(stage, RADIUS, INPUT);
            let picture = workspace.urage.form.picture.clone();
            let inside = stage.shrink(12.0);
            match picture {
                Some((_, bytes)) => {
                    let place = inside.with_max_y(inside.bottom() - 22.0);
                    urage::paint_picture(ui, &mut workspace.urage, &bytes, place);
                    caption(ui, inside, "What it is built after");
                }
                None => {
                    ui.scope_builder(egui::UiBuilder::new().max_rect(inside), |ui| {
                        let words = "The model shows here as soon as your assistant built it.";
                        widgets::nothing(ui, icons::CUBE, words);
                    });
                }
            }
        }
    }
    ui.scope_builder(egui::UiBuilder::new().max_rect(side), |ui| {
        egui::ScrollArea::vertical()
            .id_salt("waiting")
            .auto_shrink(false)
            .show(ui, |ui| {
                connection(ui, workspace);
                ui.add_space(10.0);
                let words = match asked.rounds {
                    0 => "Paste the request to your assistant now. You can close this window and \
                          go on working: the editor says when the model is there."
                        .to_string(),
                    1 => "Built once so far. Tell your assistant what you would like to be \
                          different."
                        .to_string(),
                    count => format!(
                        "Built {count} times so far. Tell your assistant what you would like to \
                         be different."
                    ),
                };
                ui.add(egui::Label::new(words).wrap());
                ui.add_space(8.0);
                if let (true, Some((_, png))) = (is_there, workspace.urage.form.picture.clone()) {
                    let size = vec2(ui.available_width(), ORIGINAL);
                    let (place, _) = ui.allocate_exact_size(size, Sense::hover());
                    ui.painter().rect_filled(place, RADIUS, INPUT);
                    let inside = place.shrink(6.0);
                    let picture = inside.with_max_y(inside.bottom() - 20.0);
                    urage::paint_picture(ui, &mut workspace.urage, &png, picture);
                    caption(ui, inside, "What it is built after");
                    ui.add_space(8.0);
                }
                let title = if workspace.new_model.reads {
                    "Hide the request"
                } else {
                    "Read the request"
                };
                if ui.link(title).clicked() {
                    workspace.new_model.reads = !workspace.new_model.reads;
                }
                if workspace.new_model.reads {
                    ui.add_space(6.0);
                    card(ui, |ui| {
                        let text = RichText::new(&asked.text).size(SMALL).color(WEAK);
                        ui.add(egui::Label::new(text).wrap().selectable(true));
                    });
                }
            });
    });

    let name = file_label(&asked.file);
    let words = match is_there {
        true => format!("{name} is in the project."),
        false => "Copied. Paste it to your assistant.".into(),
    };
    let mut spots = Vec::new();
    let [mut copies, mut changes, mut places, mut flat, mut new] = [false; 5];
    foot(
        ui,
        below,
        narrow,
        (icons::CHECK_CIRCLE, GOOD, &words),
        |ui| {
            let mut add = |name: &str, button: egui::Response| {
                spots.push((name.to_string(), button.rect));
                button.clicked()
            };
            if is_there {
                let button = widgets::primary(ui, icons::PLUS_CIRCLE, "Put into the scene", true);
                places = add("place model", button);
                let icon = icons::of_asset(AssetKind::Sprite);
                let button = widgets::side_button(ui, icon, "Turn into 2D", narrow);
                flat = add("sprite of model", button);
                let button = widgets::side_button(ui, icons::PLUS, "Another model", narrow);
                new = add("new model", button);
            } else {
                copies = add(
                    "copy again",
                    widgets::primary(ui, icons::COPY, "Copy again", true),
                );
                changes = add("change", widgets::secondary(ui, "", "Change the request"));
            }
        },
    );
    workspace.spots.extend(spots);
    if copies {
        ui.ctx().copy_text(asked.text.clone());
        workspace.say("Copied. Paste it to your assistant");
    }
    if changes {
        workspace.new_model.asked = None;
    }
    if new {
        workspace.forget_request();
    }
    if places {
        workspace.put_model(&asked.file);
        return false;
    }
    if flat {
        workspace.sprite_from(&asked.file);
        return false;
    }
    true
}

/// The button in the bar at the top, which also says how the work goes.
pub fn bar_button(ui: &mut Ui, workspace: &mut Workspace, roomy: bool) {
    let urage = &workspace.urage;
    let is_built = workspace.new_model.is_ready();
    let text = match (&urage.phase, roomy) {
        (Phase::Working, _) => format!("{} of 4", urage.step as usize + 1),
        (_, true) => "New model".into(),
        _ => String::new(),
    };
    let hint = match urage.phase {
        _ if is_built => "Your assistant built the new model",
        Phase::Working => "A model is being made with URage Now",
        Phase::Look => "The picture for a model is ready",
        Phase::Failed(..) => "The model could not be made",
        Phase::Done(_) if !urage.seen => "The new model is ready",
        _ => "A new model: built in, or built after your words or a picture",
    };
    let tool = Tool::new(icons::CUBE, hint).text(&text).large();
    let dot = match urage.phase {
        _ if is_built => Some(GOOD),
        Phase::Look | Phase::Failed(..) => Some(WARN),
        Phase::Done(_) if !urage.seen => Some(GOOD),
        _ => None,
    };
    let button = tool.color(PURPLE).show(ui);
    workspace.spots.push(("urage".into(), button.rect));
    if let Some(color) = dot {
        let at = button.rect.left_top() + vec2(24.0, 9.0);
        ui.painter().circle_filled(at, 4.0, color);
        let ring = Stroke::new(1.5, BAR);
        ui.painter().circle_stroke(at, 4.5, ring);
    }
    if button.clicked() {
        workspace.open_new_model(None);
    }
}

/// The file of the model that is asked for.
fn target(workspace: &Workspace) -> String {
    model_file(&workspace.urage.form.name_for_all())
}
