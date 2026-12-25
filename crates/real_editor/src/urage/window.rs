//! The window that makes models with URage Now.

use egui::{pos2, vec2, Align2, Color32, DragValue, Rect, RichText, Sense, Stroke, Ui};
use real_runtime::{low_poly_name, AssetKind};

use super::{Phase, Step, Urage, FACES};
use crate::icons;
use crate::theme::*;
use crate::widgets::{self, Tool};
use crate::workspace::{file_label, Dialog, Workspace};

const LARGEST: egui::Vec2 = vec2(880.0, 690.0);
const AROUND: egui::Vec2 = vec2(72.0, 84.0);
/// Below this width, everything is in one column.
const SIDE_BY_SIDE: f32 = 640.0;
const STEP: f32 = 58.0;
/// Faces of a model and its low-poly version, for things that are simple, usual
/// or have many parts.
const DETAILS: [(&str, &str, u32, u32); 3] = [
    ("Simple", "A crate, a stone, a coin", 3000, 400),
    ("Usual", "A barrel, a lamp, furniture", 6000, 600),
    ("Fine", "A house, a machine, a figure", 12000, 1200),
];
const HELP: &str = "For single things: a chest, a lamp, a tree, a figure. Larger things look best \
                    put together from parts, such as a door, a window and a roof.\n\nGround, hills, \
                    beaches and water are never made this way. They need collisions and textures \
                    that repeat, so use Worlds, or planes with a material.";

/// Said before anything is made, as it cannot be changed afterwards.
const LICENSE: &str = "The license of the AI model in URage Now decides. Hunyuan3D, for \
                       example, leaves out the European Union, the United Kingdom and South \
                       Korea, also for games that contain its models.";
const LICENSE_GUIDE: &str = "https://arealengine.com/docs/models.html#before-you-release-a-game";

#[derive(Default)]
struct Clicked {
    close: bool,
    make: bool,
    stop: bool,
    go_on: bool,
    another: bool,
    change: bool,
    sprite: bool,
    place: bool,
    new: bool,
    worlds: bool,
}

/// Returns whether to keep the window open.
pub fn show(ui: &mut Ui, workspace: &mut Workspace) -> bool {
    let room = ui.ctx().content_rect().size() - AROUND;
    let size = room.min(LARGEST).max(vec2(260.0, 200.0));
    ui.set_width(size.x);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let mut clicked = Clicked::default();
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.set_clip_rect(rect.expand(4.0));
        page(ui, workspace, &mut clicked);
    });
    if workspace.urage.is_looking() {
        ui.ctx().request_repaint();
    }
    follow(workspace, clicked)
}

fn follow(workspace: &mut Workspace, clicked: Clicked) -> bool {
    let done = match &workspace.urage.phase {
        Phase::Done(file) => Some(file.clone()),
        _ => None,
    };
    workspace.urage.seen |= done.is_some();
    let result = if clicked.make {
        workspace.make_model()
    } else if clicked.go_on {
        // A failed picture is still to be looked at.
        let look_first = !workspace.urage.has(Step::Picture) && workspace.urage.form.look_first;
        workspace.go_on(look_first)
    } else if clicked.another {
        workspace.another_picture()
    } else {
        Ok(())
    };
    if let Err(problem) = result {
        workspace.urage.problem = Some(problem);
    }
    if clicked.stop {
        workspace.urage.stop();
    }
    if clicked.change {
        workspace.urage.change();
    }
    if clicked.new {
        workspace.open_urage(None);
    }
    if clicked.worlds {
        workspace.worlds.look_again();
        workspace.dialog = Some(Dialog::Worlds);
        return false;
    }
    if let (Some(file), true) = (&done, clicked.sprite) {
        workspace.sprite_from(file);
        return false;
    }
    if let (Some(file), true) = (&done, clicked.place) {
        let at = workspace.camera.focus();
        workspace.drop_asset(AssetKind::Model, file, at, None);
        return false;
    }
    !clicked.close
}

fn page(ui: &mut Ui, workspace: &mut Workspace, clicked: &mut Clicked) {
    head(ui, &workspace.urage, clicked);
    ui.add_space(8.0);
    let whole = ui.available_rect_before_wrap();
    let narrow = whole.width() < SIDE_BY_SIDE;
    let foot = if narrow { 84.0 } else { 46.0 };
    let (above, below) = whole.split_top_bottom_at_y(whole.bottom() - foot);
    ui.scope_builder(egui::UiBuilder::new().max_rect(above), |ui| {
        if !workspace.urage.answers && !workspace.urage.is_working() {
            missing(ui, workspace);
            ui.add_space(8.0);
        }
        let room = ui.available_rect_before_wrap();
        match workspace.urage.phase {
            Phase::Form => choices(ui, workspace, room, narrow, clicked),
            _ => work(ui, workspace, room, narrow),
        }
    });
    let below = below.with_min_y(below.top() + 12.0);
    ui.scope_builder(egui::UiBuilder::new().max_rect(below), |ui| {
        bottom(ui, workspace, narrow, clicked);
    });
}

fn head(ui: &mut Ui, urage: &Urage, clicked: &mut Clicked) {
    ui.horizontal(|ui| {
        widgets::badge(ui, icons::MAGIC_WAND, PURPLE, 34.0);
        let width = ui.available_width() - 40.0;
        ui.vertical(|ui| {
            ui.set_max_width(width);
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(widgets::line(ui, "New model", medium(18.0), width));
            let answers = urage.answers || urage.is_working();
            let (color, words) = match (answers, urage.is_looking()) {
                (true, _) => (GOOD, "URage Now is ready on this computer"),
                (_, true) => (WEAK, "Looking for URage Now…"),
                _ => (WARN, "URage Now does not answer"),
            };
            let words = widgets::line(ui, words, font(11.5), width - 14.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let (dot, _) = ui.allocate_exact_size(vec2(8.0, 12.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 3.5, color);
                ui.label(RichText::new(words.text()).size(11.5).color(WEAK));
            });
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let close = Tool::new(icons::X, "Close").color(WEAK).show(ui);
            clicked.close = close.clicked();
        });
    });
}

/// The program is not there: what to do, and where it was looked for.
fn missing(ui: &mut Ui, workspace: &mut Workspace) {
    let frame = egui::Frame::new()
        .fill(mix(BACKGROUND, WARN, 0.10))
        .stroke(Stroke::new(1.0, mix(BACKGROUND, WARN, 0.45)))
        .corner_radius(RADIUS)
        .inner_margin(12);
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        let words = "Start URage Now on this computer. What you chose here stays. If it listens \
                     at another address, change it:";
        ui.add(egui::Label::new(words).wrap());
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let mut address = workspace.urage.address.clone();
            let width = (ui.available_width() - 120.0).clamp(100.0, 260.0);
            let field = egui::TextEdit::singleline(&mut address)
                .margin(egui::Margin::symmetric(10, 6))
                .desired_width(width);
            let field = ui.add(field);
            if field.changed() {
                workspace.urage.address.clone_from(&address);
            }
            let icon = icons::ARROWS_CLOCKWISE;
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if widgets::secondary(ui, icon, "Look again").clicked() || entered {
                let silent = workspace.silent;
                workspace.urage.problem = workspace.urage.set_address(&address, silent).err();
            }
        });
    });
}

// ------------------------------------------------------------------- the choices

fn choices(
    ui: &mut Ui,
    workspace: &mut Workspace,
    room: Rect,
    narrow: bool,
    clicked: &mut Clicked,
) {
    if narrow {
        egui::ScrollArea::vertical()
            .id_salt("choices")
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.set_width(ui.available_width() - 8.0);
                license(ui);
                ui.add_space(10.0);
                form(ui, workspace, clicked);
                ui.add_space(14.0);
                help(ui);
            });
        return;
    }
    let (left, right) = room.split_left_right_at_x(room.right() - 300.0);
    let left = left.with_max_x(left.right() - 22.0);
    ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| {
        egui::ScrollArea::vertical()
            .id_salt("choices")
            .auto_shrink(false)
            .show(ui, |ui| form(ui, workspace, clicked));
    });
    ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
        egui::ScrollArea::vertical()
            .id_salt("help")
            .auto_shrink(false)
            .show(ui, |ui| {
                license(ui);
                ui.add_space(10.0);
                steps(ui, &workspace.urage);
                ui.add_space(10.0);
                help(ui);
            });
    });
}

/// Where a game with such a model may be released.
fn license(ui: &mut Ui) {
    let frame = egui::Frame::new()
        .fill(mix(BACKGROUND, WARN, 0.10))
        .corner_radius(RADIUS)
        .inner_margin(12);
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        let title = "Will you release your game?";
        ui.label(widgets::label(icons::WARNING, WARN, title));
        ui.add_space(4.0);
        ui.add(egui::Label::new(RichText::new(LICENSE).size(SMALL)).wrap());
        ui.add_space(4.0);
        let more = RichText::new("What to look for").size(SMALL);
        ui.hyperlink_to(more, LICENSE_GUIDE);
    });
}

fn help(ui: &mut Ui) {
    let frame = egui::Frame::new()
        .fill(SIDEBAR)
        .corner_radius(RADIUS)
        .inner_margin(12);
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(widgets::label(icons::INFO, ACCENT, "What it is good for"));
        ui.add_space(4.0);
        let words = RichText::new(HELP).size(SMALL).color(WEAK);
        ui.add(egui::Label::new(words).wrap());
    });
}

/// The name of a field, above it.
fn above(ui: &mut Ui, text: &str) {
    ui.add_space(12.0);
    ui.label(RichText::new(text).font(medium(BODY)));
    ui.add_space(3.0);
}

fn form(ui: &mut Ui, workspace: &mut Workspace, clicked: &mut Clicked) {
    ui.spacing_mut().item_spacing.y = 3.0;
    let mut from_words = workspace.urage.form.from_words;
    let half = (ui.available_width() - 4.0) * 0.5 - 2.0;
    widgets::group(ui, |ui| {
        for (value, icon, text, hint) in [
            (true, icons::TEXT_AA, "From words", "Describe the thing"),
            (
                false,
                icons::IMAGE,
                "From a picture",
                "Choose a picture of it",
            ),
        ] {
            let tool = Tool::new(icon, hint).text(text).wide(half);
            let button = tool.on(from_words == value).show(ui);
            workspace.spots.push((text.to_lowercase(), button.rect));
            if button.clicked() {
                from_words = value;
            }
        }
    });
    if from_words != workspace.urage.form.from_words {
        workspace.urage.form.from_words = from_words;
        workspace.urage.problem = None;
    }
    if from_words {
        above(ui, "What is it?");
        let field = egui::TextEdit::multiline(&mut workspace.urage.form.about)
            .hint_text("A wooden treasure chest with iron bands, painted by hand")
            .margin(egui::Margin::symmetric(10, 8))
            .desired_rows(5)
            .desired_width(f32::INFINITY);
        let field = ui.add(field);
        workspace.spots.push(("about".into(), field.rect));
        if field.changed() {
            workspace.urage.problem = None;
        }
        if workspace.urage.form.is_terrain() {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(icons::WARNING).font(solid(15.0)).color(WARN));
                ui.label("Ground and landscapes do not become good models.");
                if ui.link("Open Worlds").clicked() {
                    clicked.worlds = true;
                }
            });
        }
    } else {
        above(ui, "Picture of one thing, on a plain background");
        picture_field(ui, workspace);
    }

    above(ui, "Name");
    let suggested = workspace.urage.form.chosen_name();
    let field = egui::TextEdit::singleline(&mut workspace.urage.form.name)
        .hint_text(suggested)
        .margin(egui::Margin::symmetric(10, 7))
        .desired_width(f32::INFINITY);
    if ui.add(field).changed() {
        workspace.urage.problem = None;
    }
    let name = workspace.urage.form.chosen_name();
    let file = format!("models/{name}.glb");
    if workspace.project.path(&file).exists() {
        ui.horizontal(|ui| {
            widgets::check(ui, &mut workspace.urage.form.replace);
            ui.label(format!("Replace the {name} that is there"));
        });
    }

    above(ui, "How much detail?");
    let form = &mut workspace.urage.form;
    let third = (ui.available_width() - 4.0) / 3.0 - 2.0;
    widgets::group(ui, |ui| {
        for (text, hint, faces, low) in DETAILS {
            let on = (form.faces, form.low_faces) == (faces, low);
            let tool = Tool::new("", hint).text(text).wide(third).on(on);
            if tool.show(ui).clicked() {
                (form.faces, form.low_faces) = (faces, low);
            }
        }
    });
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        for (value, text) in [
            (&mut form.faces, "faces, and"),
            (&mut form.low_faces, "in the low-poly version"),
        ] {
            let field = DragValue::new(value).range(FACES).speed(20.0);
            ui.add_sized([62.0, 24.0], field);
            ui.label(RichText::new(text).color(WEAK));
        }
    });
    if from_words {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            widgets::check(ui, &mut form.look_first);
            ui.label("Show me the picture before the model is made");
        });
    }
}

/// The chosen picture, and where to take another one from.
fn picture_field(ui: &mut Ui, workspace: &mut Workspace) {
    let images: Vec<String> = workspace
        .assets
        .iter()
        .filter(|(kind, name)| *kind == AssetKind::Image && !name.contains("_normal."))
        .map(|(_, name)| name.clone())
        .collect();
    ui.add_space(3.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let (place, _) = ui.allocate_exact_size(vec2(108.0, 108.0), Sense::hover());
        ui.painter().rect_filled(place, RADIUS, INPUT);
        let bytes = workspace.urage.form.picture.as_ref();
        let bytes = bytes.map(|(_, bytes)| bytes.clone());
        match bytes {
            Some(bytes) => paint_picture(ui, &mut workspace.urage, &bytes, place.shrink(4.0)),
            None => {
                let painter = ui.painter();
                let middle = place.center();
                painter.text(
                    middle,
                    Align2::CENTER_CENTER,
                    icons::IMAGE,
                    solid(36.0),
                    LINE,
                );
            }
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.add_space(4.0);
            let chosen = workspace.urage.form.picture.as_ref();
            let chosen = chosen.map_or("No picture yet".into(), |(name, _)| file_label(name));
            ui.add(egui::Label::new(RichText::new(chosen).font(medium(BODY))).truncate());
            let open = widgets::secondary(ui, icons::FOLDER_OPEN, "From this computer…");
            if open.clicked() && !workspace.silent {
                let picked = rfd::FileDialog::new()
                    .add_filter("Pictures", &["png", "jpg", "jpeg"])
                    .pick_file();
                if let Some(file) = picked {
                    workspace.choose_picture_file(&file);
                }
            }
            if !images.is_empty() {
                let mut picked = None;
                let list = widgets::combo("picture of the project").width(170.0);
                list.selected_text("From the project").show_ui(ui, |ui| {
                    for name in &images {
                        let entry = ui.selectable_label(false, file_label(name));
                        if entry.on_hover_text(name).clicked() {
                            picked = Some(name.clone());
                        }
                    }
                });
                if let Some(name) = picked {
                    workspace.choose_picture(&name);
                }
            }
        });
    });
}

fn paint_picture(ui: &Ui, urage: &mut Urage, bytes: &[u8], room: Rect) {
    if urage.picture.is_none() {
        let picture = image::load_from_memory(bytes).unwrap_or_default();
        let picture = picture.thumbnail(768, 768).into_rgba8();
        let size = [picture.width() as usize, picture.height() as usize];
        let pixels = egui::ColorImage::from_rgba_unmultiplied(size, &picture);
        let options = egui::TextureOptions::LINEAR;
        let texture = ui
            .ctx()
            .load_texture("picture for a model", pixels, options);
        urage.picture = Some(texture);
    }
    if let Some(texture) = &urage.picture {
        let shape = texture.resolution_vec2();
        let size = shape * (room.width() / shape.x).min(room.height() / shape.y);
        let place = Rect::from_center_size(room.center(), size);
        egui::Image::new(egui::load::SizedTexture::new(texture.id(), size))
            .corner_radius(RADIUS)
            .paint_at(ui, place);
    }
}

// ---------------------------------------------------------------------- the work

fn work(ui: &mut Ui, workspace: &mut Workspace, room: Rect, narrow: bool) {
    let list = STEP * Step::ALL.len() as f32;
    let (stage, side) = match narrow {
        true => {
            let high = (room.height() - list - 10.0).max(0.0);
            let (stage, side) = room.split_top_bottom_at_y(room.top() + high);
            (stage, side.with_min_y(side.top() + 10.0))
        }
        false => {
            let (stage, side) = room.split_left_right_at_x(room.right() - 300.0);
            (stage.with_max_x(stage.right() - 22.0), side)
        }
    };
    if stage.height() > 60.0 {
        show_stage(ui, workspace, stage);
    }
    ui.scope_builder(egui::UiBuilder::new().max_rect(side), |ui| {
        egui::ScrollArea::vertical()
            .id_salt("steps")
            .auto_shrink(false)
            .show(ui, |ui| {
                steps(ui, &workspace.urage);
                if workspace.urage.is_working() && !narrow {
                    ui.add_space(10.0);
                    let words = "You can close this window and go on working. The editor says \
                                 when the model is there.";
                    let words = RichText::new(words).size(SMALL).color(WEAK);
                    ui.add(egui::Label::new(words).wrap());
                }
            });
    });
}

fn show_stage(ui: &mut Ui, workspace: &mut Workspace, stage: Rect) {
    ui.painter().rect_filled(stage, RADIUS, INPUT);
    if let Phase::Done(file) = workspace.urage.phase.clone() {
        let models = [
            (Some(file.clone()), "The model"),
            (low_poly_name(&file), "Low-poly version"),
        ];
        let width = stage.width() * 0.5;
        for (place, (file, words)) in models.into_iter().enumerate() {
            let left = stage.left() + width * place as f32;
            let half = Rect::from_min_size(pos2(left, stage.top()), vec2(width, stage.height()));
            let side = (width - 24.0).min(stage.height() - 56.0).max(20.0);
            let middle = half.center() - vec2(0.0, 12.0);
            let picture = Rect::from_center_size(middle, vec2(side, side));
            let Some(file) = file else { continue };
            if let Some(texture) = workspace.thumb(ui.ctx(), AssetKind::Model, &file) {
                let source = egui::load::SizedTexture::new(texture, picture.size());
                egui::Image::new(source).paint_at(ui, picture);
            }
            let at = pos2(half.center().x, picture.bottom() + 6.0);
            let painter = ui.painter();
            painter.text(at, Align2::CENTER_TOP, words, font(SMALL), WEAK);
        }
        return;
    }
    let bytes = workspace.urage.picture().map(<[u8]>::to_vec);
    match bytes {
        Some(bytes) => paint_picture(ui, &mut workspace.urage, &bytes, stage.shrink(12.0)),
        None => {
            let inside = egui::UiBuilder::new().max_rect(stage.shrink(12.0));
            ui.scope_builder(inside, |ui| {
                let words = match (&workspace.urage.phase, workspace.urage.waiting) {
                    (Phase::Failed(..), _) => "There is no picture yet.",
                    (_, true) => "URage Now still works on something else.",
                    _ => "The picture shows here as soon as it is painted.",
                };
                widgets::nothing(ui, icons::IMAGE, words);
            });
        }
    }
}

fn time(seconds: f32) -> String {
    let seconds = seconds.max(0.0) as u32;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// All steps, with what is done and how long the one now takes.
fn steps(ui: &mut Ui, urage: &Urage) {
    ui.spacing_mut().item_spacing.y = 0.0;
    let is_form = urage.phase == Phase::Form;
    let painted = urage.form.from_words;
    let failed = match &urage.phase {
        Phase::Failed(step, _) => Some(*step),
        _ => None,
    };
    for step in Step::ALL {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), STEP), Sense::hover());
        let painter = ui.painter();
        let middle = pos2(rect.left() + 15.0, rect.top() + 18.0);
        if step != Step::LowPoly {
            let line = [middle + vec2(0.0, 16.0), middle + vec2(0.0, STEP - 16.0)];
            painter.line_segment(line, Stroke::new(1.5, LINE));
        }
        let is_done = !is_form && urage.has(step);
        let is_now = urage.is_working() && urage.step == step && !is_done;
        let (icon, color) = match (is_done, failed == Some(step), is_now) {
            (true, ..) => (icons::CHECK_CIRCLE, GOOD),
            (_, true, _) => (icons::WARNING_CIRCLE, ERROR),
            (.., true) => ("", ACCENT),
            _ => (icon_of(step), FAINT),
        };
        if icon.is_empty() {
            let place = Rect::from_center_size(middle, vec2(20.0, 20.0));
            egui::Spinner::new()
                .size(20.0)
                .color(ACCENT)
                .paint_at(ui, place);
        } else {
            painter.text(middle, Align2::CENTER_CENTER, icon, solid(21.0), color);
        }
        let own_picture = step == Step::Picture && !painted;
        let label = if own_picture {
            "Your picture"
        } else {
            step.label()
        };
        let strong = if is_form || is_done || is_now {
            TEXT
        } else {
            WEAK
        };
        let left = rect.left() + 38.0;
        let painter = ui.painter();
        let at = pos2(left, rect.top() + 8.0);
        painter.text(at, Align2::LEFT_TOP, label, medium(BODY), strong);
        let usual = urage.usual[step as usize];
        let words = match (is_now, urage.waiting) {
            (true, true) => "Waits until URage Now is free".into(),
            (true, _) => {
                let gone = time(urage.since.elapsed().as_secs_f32());
                match usual {
                    Some(usual) => format!("{gone}, usually about {}", time(usual)),
                    None => gone,
                }
            }
            _ if own_picture => "Everything in it becomes part of the model".into(),
            _ => step.about().into(),
        };
        let words = widgets::line(ui, &words, font(SMALL), rect.right() - left);
        ui.painter()
            .galley(pos2(left, rect.top() + 27.0), words, WEAK);
        if let (true, false, Some(usual)) = (is_now, urage.waiting, usual) {
            let part = urage.since.elapsed().as_secs_f32() / usual.max(1.0);
            let bar = Rect::from_min_size(
                pos2(left, rect.top() + 47.0),
                vec2(rect.right() - left - 8.0, 3.0),
            );
            let painter = ui.painter();
            painter.rect_filled(bar, 1.5, LINE);
            // It is not finished before it says so.
            let done = bar.with_max_x(bar.left() + bar.width() * part.min(0.97));
            painter.rect_filled(done, 1.5, ACCENT);
        }
    }
}

fn icon_of(step: Step) -> &'static str {
    match step {
        Step::Picture => icons::IMAGE,
        Step::Model => icons::CUBE,
        Step::Mesh => icons::GRID_NINE,
        Step::LowPoly => icons::DIAMOND,
    }
}

// -------------------------------------------------------------------- the bottom

fn bottom(ui: &mut Ui, workspace: &mut Workspace, narrow: bool, clicked: &mut Clicked) {
    let check = workspace.check_form().err();
    let urage = &workspace.urage;
    let good = |words: String| (icons::CHECK_CIRCLE, GOOD, words);
    let (icon, color, words): (&str, Color32, String) = match &urage.phase {
        _ if urage.problem.is_some() => {
            let problem = urage.problem.clone().unwrap_or_default();
            (icons::WARNING_CIRCLE, ERROR, problem)
        }
        Phase::Working if urage.is_stopping() => {
            let words = "Stopping. A step that has begun may come to its end first.";
            (icons::CLOCK, WEAK, words.into())
        }
        Phase::Working if urage.waiting => {
            let words = "Only one thing is made at a time.";
            (icons::CLOCK, WEAK, words.into())
        }
        Phase::Working => {
            let words = format!("Step {} of 4", urage.step as usize + 1);
            (icons::MAGIC_WAND, PURPLE, words)
        }
        Phase::Look => good("Is this what you had in mind?".into()),
        Phase::Done(file) => good(format!("{} is in the project.", file_label(file))),
        Phase::Failed(_, problem) => (icons::WARNING_CIRCLE, ERROR, problem.clone()),
        Phase::Form => match &check {
            Some(problem) => (icons::INFO, WEAK, problem.clone()),
            None if !urage.answers => {
                let words = "URage Now has to run for this.";
                (icons::INFO, WEAK, words.into())
            }
            None => {
                let words = "Takes a few minutes of your graphics card.";
                (icons::CLOCK, WEAK, words.into())
            }
        },
    };
    let mut spots = Vec::new();
    let mut buttons = |ui: &mut Ui| {
        let mut button = |name: &str, button: egui::Response| {
            spots.push((name.to_string(), button.rect));
            button.clicked()
        };
        let on = urage.answers;
        match &urage.phase {
            Phase::Form => {
                let paints = urage.form.from_words && urage.form.look_first;
                let text = if paints {
                    "Paint the picture"
                } else {
                    "Make the model"
                };
                let ready = on && check.is_none();
                let make = widgets::primary(ui, icons::MAGIC_WAND, text, ready);
                clicked.make = button("make model", make);
            }
            Phase::Working => {
                ui.add_enabled_ui(!urage.is_stopping(), |ui| {
                    let stop = widgets::secondary(ui, icons::X, "Cancel");
                    clicked.stop = button("stop model", stop);
                });
            }
            Phase::Look => {
                let go_on = widgets::primary(ui, icons::CUBE, "Make the model", on);
                clicked.go_on = button("go on", go_on);
                let another = widgets::secondary(ui, icons::ARROWS_CLOCKWISE, "Another picture");
                clicked.another = button("another picture", another);
                clicked.change = button("change", widgets::secondary(ui, "", "Change"));
            }
            Phase::Done(_) => {
                let icon = icons::of_asset(AssetKind::Sprite);
                let sprite = widgets::primary(ui, icon, "Make a sprite", true);
                clicked.sprite = button("sprite of model", sprite);
                let place = widgets::secondary(ui, icons::PLUS_CIRCLE, "Put into the scene");
                clicked.place = button("place model", place);
                clicked.new = button("new model", widgets::secondary(ui, "", "Another model"));
            }
            Phase::Failed(..) => {
                let again = widgets::primary(ui, icons::ARROWS_CLOCKWISE, "Try again", on);
                let again = again.on_hover_text("Goes on where it stopped");
                clicked.go_on = button("try again", again);
                clicked.change = button("change", widgets::secondary(ui, "", "Change"));
            }
        }
    };
    let right = egui::Layout::right_to_left(egui::Align::Center);
    let row = vec2(ui.available_width(), 34.0);
    if narrow {
        widgets::status(ui, icon, color, &words, &words);
        ui.add_space(4.0);
        ui.allocate_ui_with_layout(row, right, buttons);
    } else {
        ui.allocate_ui_with_layout(row, right, |ui| {
            buttons(ui);
            widgets::status(ui, icon, color, &words, &words);
        });
    }
    workspace.spots.extend(spots);
}

/// The button in the bar at the top, which also says how the work goes.
pub fn bar_button(ui: &mut Ui, workspace: &mut Workspace, roomy: bool) {
    let urage = &workspace.urage;
    if !urage.answered && !urage.is_working() {
        return;
    }
    let text = match (&urage.phase, roomy) {
        (Phase::Working, _) => format!("{} of 4", urage.step as usize + 1),
        (_, true) => "New model".into(),
        _ => String::new(),
    };
    let hint = match urage.phase {
        Phase::Working => "A model is being made with URage Now",
        Phase::Look => "The picture for a model is ready",
        Phase::Failed(..) => "The model could not be made",
        Phase::Done(_) if !urage.seen => "The new model is ready",
        _ => "Make a 3D model from words or a picture with URage Now",
    };
    let tool = Tool::new(icons::MAGIC_WAND, hint).text(&text).large();
    let dot = match urage.phase {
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
        workspace.open_urage(None);
    }
}
