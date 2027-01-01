//! The page that makes a new project from presets.

use std::path::PathBuf;

use egui::{vec2, ScrollArea, Ui, UiBuilder};

use super::widgets::{self, Mark, Weight};
use super::{previews, Chosen, Hub, Outcome};
use crate::choosing::What;
use crate::icons;
use crate::scripts::ScriptLanguage;
use crate::templates::{
    self, starters, Angle, Camera, Finished, Game, Kind, Language, Platform, Recipe, PLATFORMS,
};
use crate::theme::*;

/// Width of the sidebar: this part of the page, within these limits. From this page
/// width on it is beside the choices instead of below them.
const SIDEBAR_PART: f32 = 0.3;
const SIDEBAR_LEAST: f32 = 320.0;
const SIDEBAR_MOST: f32 = 404.0;
const INSET: f32 = 20.0;
/// The picture of the preset is not stretched beyond this width, where the
/// summary is below the choices and as wide as the page.
const PREVIEW_MOST: f32 = 480.0;
const BESIDE_FROM: f32 = 900.0;
const CARD_MIN: f32 = 196.0;
const CARD_MAX: f32 = 280.0;
const MOST_COLUMNS: usize = 4;
const SECTION_GAP: f32 = 22.0;
const SIDEBAR_GAP: f32 = 14.0;
const GRID_GAP: f32 = 6.0;
/// The picture in the sidebar takes no more than this part of its height, and then shows
/// only its middle.
const PREVIEW_PART: f32 = 0.17;
const PREVIEW_LEAST: f32 = 96.0;
/// From this width on, camera and angle are beside each other.
const TWO_ROWS_FROM: f32 = 820.0;
const FIRST_NAME: &str = "My game";
/// Room for the scroll bar next to what scrolls.
const SCROLL_BAR: f32 = 14.0;
const FORBIDDEN: &str = r#"\/:*?"<>|"#;

/// What the sidebar says. Worked out again only when a choice
/// changed, because it looks at the disk.
pub struct Summary {
    recipe: Recipe,
    place: String,
    scripts: Vec<String>,
    /// Bytes to download first, and whether that was done before.
    download: Option<(u64, bool)>,
    /// Why the project cannot be made as it is.
    problem: Option<String>,
}

impl Summary {
    fn of(recipe: &Recipe, place: &str) -> Self {
        let files = templates::scripts(recipe);
        let scripts = files.iter().filter_map(|name| {
            let name = name.strip_prefix("scripts/")?;
            let name = name.strip_suffix(ScriptLanguage::of(name).end())?;
            Some(name.to_string())
        });
        Self {
            recipe: recipe.clone(),
            place: place.into(),
            scripts: scripts.collect(),
            download: starters::of(recipe).map(|starter| (starter.bytes(), starter.is_here())),
            problem: problem(recipe, place),
        }
    }
}

const NO_DOTNET: &str =
    "C# needs the .NET SDK 10 or newer. Install it, then start the editor again.";
/// Rust cannot be a choice, because the installed editor has no compiler for it.
const RUST: &str = "Rust is not a script. It is compiled into a program of its own:";
const RUST_GUIDE: &str = "https://arealengine.com/docs/rust.html";

fn is_used(folder: &std::path::Path) -> bool {
    std::fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_some())
}

/// A name that no folder in `place` has yet.
pub fn free_name(place: &str) -> String {
    let free = |name: &String| !is_used(&PathBuf::from(place.trim()).join(name));
    let numbered = (2..100).map(|number| format!("{FIRST_NAME} {number}"));
    let mut names = std::iter::once(FIRST_NAME.to_string()).chain(numbered);
    names.find(free).unwrap_or_else(|| FIRST_NAME.into())
}

fn target(recipe: &Recipe, place: &str) -> PathBuf {
    PathBuf::from(place.trim()).join(recipe.name.trim())
}

fn problem(recipe: &Recipe, place: &str) -> Option<String> {
    let name = recipe.name.trim();
    if name.is_empty() {
        return Some("Give the project a name.".into());
    }
    if name.contains(|sign: char| sign.is_control() || FORBIDDEN.contains(sign)) {
        return Some(format!("A name cannot have any of {FORBIDDEN} in it."));
    }
    if place.trim().is_empty() {
        return Some("Choose a folder to put the project in.".into());
    }
    if is_used(&target(recipe, place)) {
        return Some(format!(
            "There already is a folder “{name}” with files in it."
        ));
    }
    let problem = recipe.problem();
    problem.map(|problem| format!("Not possible: {problem}."))
}

pub fn show(hub: &mut Hub, ui: &mut Ui) -> Option<Outcome> {
    widgets::text(ui, "New project", TITLE, TEXT);
    ui.add_space(2.0);
    let about = "Choose what to start from. All of it can be changed later in the editor.";
    widgets::text(ui, about, BODY, WEAK);
    ui.add_space(20.0);

    let fresh = hub
        .summary
        .as_ref()
        .is_some_and(|summary| summary.recipe == hub.recipe && summary.place == hub.place);
    if !fresh {
        hub.summary = Some(Summary::of(&hub.recipe, &hub.place));
    }

    let area = ui.available_rect_before_wrap();
    if area.width() >= BESIDE_FROM {
        let width = (area.width() * SIDEBAR_PART).clamp(SIDEBAR_LEAST, SIDEBAR_MOST);
        let (left, right) = area.split_left_right_at_x(area.right() - width);
        let left = left.with_max_x(left.right() - 28.0 + SCROLL_BAR);
        ui.scope_builder(UiBuilder::new().max_rect(left), |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.set_width(ui.available_width() - SCROLL_BAR);
                choices(hub, ui, false);
                ui.add_space(28.0);
            });
        });
        let right = right.with_max_y(right.bottom() - INSET);
        ui.scope_builder(UiBuilder::new().max_rect(right), |ui| sidebar(hub, ui))
            .inner
    } else {
        let mut outcome = None;
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.set_width(ui.available_width() - SCROLL_BAR);
            choices(hub, ui, true);
            ui.add_space(SECTION_GAP);
            outcome = below(hub, ui);
            ui.add_space(28.0);
        });
        outcome
    }
}

/// As many cards beside each other as fit, all of the same width.
fn card_width(ui: &Ui) -> f32 {
    let room = ui.available_width();
    let columns = ((room + GAP) / (CARD_MIN + GAP)).floor() as usize;
    let columns = columns.clamp(1, MOST_COLUMNS) as f32;
    let width = (room - GAP * (columns - 1.0)) / columns;
    width.min(CARD_MAX).floor()
}

fn cards(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        content(ui);
    });
}

/// `all` of them, also those that are in the sidebar if there is one.
fn choices(hub: &mut Hub, ui: &mut Ui, all: bool) {
    let width = card_width(ui);
    settling(hub, |hub| {
        starts(hub, ui, width);
        ui.add_space(SECTION_GAP);
        if hub.recipe.finished.is_some() {
            finished_games(hub, ui, width);
            ui.add_space(SECTION_GAP);
            platforms(hub, ui, width);
        } else {
            preset(hub, ui, width);
            if all {
                ui.add_space(SECTION_GAP);
                details(hub, ui, false);
            }
        }
    });
}

/// Lets the player choose, and then makes the other choices fit.
fn settling(hub: &mut Hub, choose: impl FnOnce(&mut Hub)) {
    let before = hub.recipe.clone();
    choose(hub);
    if hub.recipe != before {
        hub.recipe.settle();
        hub.problem = None;
        hub.refused = None;
    }
}

/// Whether the project starts from a preset or from a finished game.
fn starts(hub: &mut Hub, ui: &mut Ui, width: f32) {
    widgets::section(ui, "Start from");
    let is_finished = hub.recipe.finished.is_some();
    cards(ui, |ui| {
        for (label, about, icon, tint, chosen) in [
            (
                "Preset",
                "Choose a game type, a camera and a script language",
                icons::SHAPES,
                APRICOT,
                !is_finished,
            ),
            (
                "Finished game",
                "A complete game of ours to look into and change",
                icons::GAME_CONTROLLER,
                GREEN,
                is_finished,
            ),
        ] {
            let card = widgets::card(
                ui,
                width,
                None,
                (icon, tint),
                label,
                about,
                chosen,
                true,
                Mark::None,
            );
            hub.spots.push((format!("start {label}"), card.rect));
            if card.clicked() && !chosen {
                let other = match is_finished {
                    true => Recipe::new(&hub.recipe.name, Kind::ThreeD, Game::Platformer),
                    false => Recipe::of_finished(&hub.recipe.name, Finished::ALL[0]),
                };
                hub.recipe = other;
            }
        }
    });
}

fn download_mark(recipe: &Recipe) -> Mark {
    starters::of(recipe).map_or(Mark::None, |starter| Mark::Download(starter.bytes()))
}

fn finished_games(hub: &mut Hub, ui: &mut Ui, width: f32) {
    widgets::section(ui, "Finished game");
    cards(ui, |ui| {
        for finished in Finished::ALL {
            let chosen = hub.recipe.finished == Some(finished);
            let recipe = Recipe::of_finished(&hub.recipe.name, finished);
            let picture = hub.previews.of(ui.ctx(), &recipe);
            let label = finished.label();
            let card = widgets::card(
                ui,
                width,
                picture,
                icons::of_finished(finished),
                label,
                finished.about(),
                chosen,
                true,
                download_mark(&recipe),
            );
            hub.spots.push((format!("finished {label}"), card.rect));
            if card.clicked() && !chosen {
                let platforms = std::mem::take(&mut hub.recipe.platforms);
                hub.recipe = Recipe {
                    platforms,
                    ..recipe
                };
            }
        }
    });
    ui.add_space(8.0);
    let words = "You get a copy with all its scenes, models and scripts. It comes with its own camera and script language.";
    widgets::note(ui, icons::INFO, words, WEAK);
}

/// What a preset can be made of.
fn preset(hub: &mut Hub, ui: &mut Ui, width: f32) {
    widgets::section(ui, "Kind");
    cards(ui, |ui| {
        for kind in Kind::ALL {
            let chosen = hub.recipe.kind == kind;
            let (icon, tint) = icons::of_kind(kind);
            let (label, about) = (kind.label(), kind.about());
            let card = widgets::card(
                ui,
                width,
                None,
                (icon, tint),
                label,
                about,
                chosen,
                true,
                Mark::None,
            );
            hub.spots.push((format!("kind {label}"), card.rect));
            if card.clicked() && !chosen {
                hub.recipe.kind = kind;
                hub.recipe.reset_view();
            }
        }
    });
    ui.add_space(SECTION_GAP);
    platforms(hub, ui, width);
    ui.add_space(SECTION_GAP);
    widgets::section(ui, "Game type");
    cards(ui, |ui| {
        for game in Game::ALL {
            let chosen = hub.recipe.game == game;
            let (icon, label, about) = (icons::of_game(game), game.label(), game.about());
            let tint = icons::color_of_game(game);
            // How it looks with the choices it starts with.
            let problem = game.problem(hub.recipe.kind);
            let kind = match problem {
                Some(_) => Kind::ThreeD,
                None => hub.recipe.kind,
            };
            let mut usual = Recipe::new("", kind, game);
            if chosen {
                usual = hub.recipe.clone();
            }
            let picture = hub.previews.of(ui.ctx(), &usual);
            let sign = (icon, tint);
            let card = widgets::card(
                ui,
                width,
                picture,
                sign,
                label,
                about,
                chosen,
                problem.is_none(),
                download_mark(&usual),
            );
            hub.spots.push((format!("game {label}"), card.rect));
            if let (true, Some(problem)) = (card.clicked(), problem) {
                hub.refused = Some(("games", problem));
            } else if card.clicked() && !chosen {
                hub.recipe.game = game;
                hub.recipe.reset_view();
            }
        }
    });
    if let Some(("games", reason)) = hub.refused {
        ui.add_space(8.0);
        widgets::note(ui, icons::WARNING, reason, WARN);
    }
}

/// Camera, angle and scripts of a preset, in a grid for the sidebar.
fn details(hub: &mut Hub, ui: &mut Ui, grid: bool) {
    let gap = if grid { SIDEBAR_GAP } else { SECTION_GAP };
    let recipe = hub.recipe.clone();
    let cameras = Camera::ALL.map(|camera| Choice {
        icon: icons::of_camera(camera),
        label: camera.label(),
        about: camera.about(),
        chosen: recipe.camera == Some(camera),
        problem: camera.problem(recipe.kind, recipe.game),
    });
    let angles = Angle::ALL.map(|angle| Choice {
        icon: icons::of_angle(angle),
        label: angle.label(),
        about: angle.about(),
        chosen: recipe.angle == Some(angle),
        problem: angle.problem(recipe.kind, recipe.game, recipe.camera),
    });
    let defaults = Camera::ONES.map(|camera| Choice {
        icon: icons::of_camera(camera),
        label: camera.label(),
        about: match camera {
            Camera::FirstPerson => "The game starts through the eyes of the player",
            _ => "The game starts with the player in the picture",
        },
        chosen: recipe.default_camera == Some(camera),
        problem: None,
    });
    let camera = |hub: &mut Hub, ui: &mut Ui| {
        widgets::section(ui, "Camera");
        if let Some(index) = chips(hub, ui, "camera", &cameras, grid) {
            hub.recipe.camera = Some(Camera::ALL[index]);
        }
        if recipe.camera == Some(Camera::Both) {
            ui.add_space(gap);
            widgets::section(ui, "Default camera");
            if let Some(index) = chips(hub, ui, "default", &defaults, grid) {
                hub.recipe.default_camera = Some(Camera::ONES[index]);
            }
        }
    };
    let angle = |hub: &mut Hub, ui: &mut Ui| {
        widgets::section(ui, "Angle");
        if let Some(index) = chips(hub, ui, "angle", &angles, grid) {
            hub.recipe.angle = Some(Angle::ALL[index]);
        }
    };
    if ui.available_width() >= TWO_ROWS_FROM {
        ui.columns(2, |columns| {
            camera(hub, &mut columns[0]);
            angle(hub, &mut columns[1]);
        });
    } else {
        camera(hub, ui);
        ui.add_space(gap);
        angle(hub, ui);
    }
    ui.add_space(gap);

    let languages = Language::ALL.map(|language| Choice {
        icon: icons::of_language(language),
        label: language.label(),
        about: language.about(),
        chosen: recipe.language == language && recipe.game != Game::Empty,
        problem: recipe.language_problem(language),
    });
    widgets::section(ui, "Scripts");
    if let Some(index) = chips(hub, ui, "scripts", &languages, grid) {
        hub.recipe.language = Language::ALL[index];
    }
    if hub.recipe.language == Language::CSharp && !real_script::dotnet::can_compile() {
        widgets::note(ui, icons::WARNING, NO_DOTNET, WARN);
    }
    if hub.recipe.game != Game::Empty {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            widgets::text(ui, RUST, SMALL, WEAK);
            ui.hyperlink_to(egui::RichText::new("Games in Rust").size(SMALL), RUST_GUIDE);
        });
    }
}

fn platforms(hub: &mut Hub, ui: &mut Ui, width: f32) {
    widgets::section(ui, "Platforms");
    cards(ui, |ui| {
        for platform in PLATFORMS {
            let chosen = hub.recipe.has(platform);
            let label = templates::platform_label(platform);
            let about = match (hub.recipe.finished, platform) {
                // The buttons are there already.
                (Some(_), Platform::Mobile) => "Runs in the browser of phones and tablets",
                _ => templates::platform_about(platform),
            };
            let icon = icons::of_platform(platform);
            let card = widgets::card(
                ui,
                width,
                None,
                (icon, BLUE),
                label,
                about,
                chosen,
                true,
                Mark::Check,
            );
            hub.spots.push((format!("platform {label}"), card.rect));
            if card.clicked() {
                toggle_platform(hub, platform);
            }
        }
    });
    ui.add_space(8.0);
    match hub.refused {
        Some(("platforms", reason)) => widgets::note(ui, icons::WARNING, reason, WARN),
        _ => {
            let words = match hub.recipe.finished {
                Some(_) => "What the game is meant for. It can be exported for Windows, Linux and browsers.",
                None => "This sets up the controls. Games can be exported for Windows, Linux and browsers.",
            };
            widgets::note(ui, icons::INFO, words, WEAK);
        }
    }
}

fn toggle_platform(hub: &mut Hub, platform: Platform) {
    hub.refused = None;
    if !hub.recipe.has(platform) {
        hub.recipe.platforms.push(platform);
        // Always in the same order, whatever was clicked first.
        let chosen = PLATFORMS.into_iter().filter(|known| hub.recipe.has(*known));
        hub.recipe.platforms = chosen.collect();
    } else if hub.recipe.platforms.len() > 1 {
        hub.recipe.platforms.retain(|other| *other != platform);
    } else {
        hub.refused = Some(("platforms", "A game needs at least one platform."));
    }
}

struct Choice {
    icon: &'static str,
    label: &'static str,
    about: &'static str,
    chosen: bool,
    /// Why it cannot be chosen, if so.
    problem: Option<&'static str>,
}

/// As many columns as fit, but none that leaves one alone in the last row if that can be.
fn columns_of(ui: &Ui, choices: &[Choice]) -> usize {
    let widths = choices
        .iter()
        .map(|choice| widgets::chip_width(ui, choice.label, true));
    let widest = widths.fold(1.0, f32::max);
    let fit = ((ui.available_width() + GRID_GAP) / (widest + GRID_GAP)) as usize;
    let fit = fit.clamp(1, choices.len());
    match choices.len() % fit {
        1 if fit > 2 => fit - 1,
        _ => fit,
    }
}

/// If nothing can be chosen, all have the same reason.
fn why_nothing(choices: &[Choice]) -> Option<&'static str> {
    let nothing = choices.iter().all(|choice| choice.problem.is_some());
    nothing.then(|| choices[0].problem).flatten()
}

/// A row of small choices with a line below that explains the chosen one, or
/// why one cannot be chosen. Returns the position of a new choice.
fn chips(
    hub: &mut Hub,
    ui: &mut Ui,
    row: &'static str,
    choices: &[Choice],
    grid: bool,
) -> Option<usize> {
    let gap = if grid { GRID_GAP } else { 8.0 };
    let columns = grid.then(|| columns_of(ui, choices));
    let mut clicked = None;
    let mut pointed_at = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(gap, gap);
        let room = ui.available_width();
        for (index, choice) in choices.iter().enumerate() {
            let enabled = choice.problem.is_none();
            // The last row fills the width too.
            let width = columns.map(|columns| {
                let in_row = columns.min(choices.len() - index / columns * columns) as f32;
                ((room - gap * (in_row - 1.0)) / in_row).floor()
            });
            let chip = widgets::chip(ui, choice.icon, choice.label, choice.chosen, enabled, width);
            hub.spots
                .push((format!("{row} {}", choice.label), chip.rect));
            if let (true, Some(problem)) = (chip.hovered(), choice.problem) {
                pointed_at = Some(problem);
            }
            match (chip.clicked(), choice.problem) {
                (true, None) => {
                    clicked = Some(index);
                    hub.refused = None;
                }
                // Stays below the row after the mouse has left.
                (true, Some(problem)) => hub.refused = Some((row, problem)),
                _ => {}
            }
        }
    });
    ui.add_space(8.0);
    let refused = hub.refused.filter(|(known, _)| *known == row);
    let refused = refused.map(|(_, why)| why);
    let chosen = choices.iter().find(|choice| choice.chosen);
    let nothing = why_nothing(choices);
    match (nothing, pointed_at.or(refused), chosen) {
        (Some(reason), _, _) => widgets::note(ui, icons::INFO, reason, WEAK),
        (None, Some(reason), _) => widgets::note(ui, icons::WARNING, reason, WARN),
        (None, None, Some(choice)) => widgets::note(ui, icons::INFO, choice.about, WEAK),
        (None, None, None) => {}
    }
    clicked
}

fn lower_first(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters
        .next()
        .map(|letter| letter.to_lowercase().to_string());
    first.unwrap_or_default() + letters.as_str()
}

/// The lines of "You get".
fn promises(summary: &Summary) -> Vec<(&'static str, String)> {
    let recipe = &summary.recipe;
    if let Some(finished) = recipe.finished {
        return promises_of_finished(finished, summary);
    }
    let game = recipe.game;
    let mut lines = vec![(
        icons::of_game(game),
        format!("{}: {}.", game.label(), lower_first(game.about())),
    )];
    match (recipe.camera, recipe.angle) {
        _ if game == Game::Hybrid => {
            let look = match recipe.kind {
                Kind::TwoD => "2D",
                Kind::ThreeD => "3D",
            };
            let start = match (recipe.default_camera, recipe.angle) {
                (Some(Camera::FirstPerson), _) => "in first person",
                (_, Some(Angle::Side)) => "from the side",
                (_, Some(Angle::TopDown)) => "from above",
                (_, Some(Angle::Isometric)) => "isometric",
                _ => "in third person",
            };
            let words = format!(
                "All cameras: first person, third person, from the side, from above and isometric. While playing, L changes the look, T shows it in ASCII, and V changes the camera. It starts in {look}, {start}."
            );
            lines.push((icons::SWAP, words));
        }
        (Some(Camera::FirstPerson), _) => {
            lines.push((icons::EYE, "A camera in the eyes of the player.".into()));
        }
        (Some(Camera::Both), Some(angle)) => {
            let angle = lower_first(angle.about());
            let start = recipe.default_camera.map_or("", Camera::label);
            let words = format!(
                "Two cameras: first person, and {angle}. V changes between them, and the game starts in {}.",
                lower_first(start)
            );
            lines.push((icons::SWAP, words));
        }
        (_, Some(angle)) if game != Game::Puzzle => {
            let words = format!(
                "A camera that follows the player: {}.",
                lower_first(angle.about())
            );
            lines.push((icons::of_angle(angle), words));
        }
        _ => lines.push((icons::VIDEO_CAMERA, "A camera that stands still.".into())),
    }
    if recipe.has(Platform::Mobile) {
        let words = match game {
            Game::Empty => "Nothing extra for phones: an empty project has no controls.",
            _ => "Buttons on the screen for fingers, and dragging a finger turns the view.",
        };
        lines.push((icons::HAND_TAP, words.into()));
    }
    let scripts = match summary.scripts.len() {
        0 => "No scripts.".to_string(),
        count => {
            let made = match recipe.language {
                Language::Nodes => "scripts made of nodes to look at and change",
                code => &format!("short {} scripts to read and change", code.label()),
            };
            format!("{count} {made}: {}.", summary.scripts.join(", "))
        }
    };
    lines.push((icons::of_language(recipe.language), scripts));
    lines
}

/// The same for the copy of a finished game.
fn promises_of_finished(finished: Finished, summary: &Summary) -> Vec<(&'static str, String)> {
    let (icon, _) = icons::of_finished(finished);
    let (kind, _) = icons::of_kind(finished.kind());
    let language = finished.language();
    let about = lower_first(finished.about());
    vec![
        (icon, format!("{}: {about}.", finished.label())),
        (
            kind,
            format!(
                "The whole {} project: scenes, models, materials, sounds and the menus it has.",
                finished.kind().label()
            ),
        ),
        (
            icons::of_language(language),
            format!(
                "Its scripts in {} to read and change: {}.",
                language.label(),
                summary.scripts.join(", ")
            ),
        ),
    ]
}

fn field_label(ui: &mut Ui, label: &str) {
    widgets::text(ui, label, SMALL, WEAK);
    ui.add_space(4.0);
}

fn field(text: &mut String) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text)
        .font(font(BODY))
        .margin(egui::Margin::symmetric(10, 8))
}

/// How it looks when it plays, its name and its folder.
fn fields(hub: &mut Hub, ui: &mut Ui, highest: f32) {
    let width = ui.available_width();
    // What the choices make, as it looks when it plays.
    if let Some(picture) = hub.previews.of(ui.ctx(), &hub.recipe) {
        let wide = width.min(PREVIEW_MOST);
        let whole = wide / previews::SHAPE;
        let size = vec2(wide, whole.min(highest));
        let out = (1.0 - size.y / whole) * 0.5;
        let middle = egui::Rect::from_min_max(egui::pos2(0.0, out), egui::pos2(1.0, 1.0 - out));
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let source = egui::load::SizedTexture::new(picture, size);
        egui::Image::new(source)
            .uv(middle)
            .corner_radius(RADIUS)
            .alt_text("How a project made from these choices starts")
            .paint_at(ui, rect);
        let edge = egui::Stroke::new(1.0, LINE);
        ui.painter()
            .rect_stroke(rect, RADIUS, edge, egui::StrokeKind::Inside);
        hub.spots.push(("preview".into(), rect));
        ui.add_space(16.0);
    }

    field_label(ui, "Name");
    ui.add(field(&mut hub.recipe.name).desired_width(width));
    ui.add_space(14.0);

    field_label(ui, "Folder");
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let browse = widgets::BUTTON_HEIGHT;
        ui.add(field(&mut hub.place).desired_width(width - browse - 8.0));
        let (rect, _) = ui.allocate_exact_size(vec2(browse, browse), egui::Sense::hover());
        ui.painter().rect_filled(rect, 6.0, CARD_HOVER);
        let id = ui.scope_id().with("browse");
        let hint = "Choose a folder…";
        if widgets::icon_button(ui, rect, id, icons::FOLDER_OPEN, hint).clicked() {
            let window =
                rfd::AsyncFileDialog::new().set_title("Where should the project's folder go?");
            hub.choosing.ask(Chosen::Place, What::Folder, window);
        }
    });
    ui.add_space(6.0);
    let summary = hub.summary.as_ref().expect("made before the page is shown");
    if summary.problem.is_none() {
        let target = target(&hub.recipe, &hub.place).display().to_string();
        let words = egui::RichText::new(format!("Makes the folder {target}"));
        let words = words.size(SMALL).color(WEAK);
        ui.add(egui::Label::new(words).selectable(false).wrap());
    }
}

/// The button, and what there is to know before it is clicked.
fn create(hub: &mut Hub, ui: &mut Ui) -> Option<Outcome> {
    let width = ui.available_width();
    let summary = hub.summary.as_ref().expect("made before the page is shown");
    let ready = summary.problem.is_none();
    if let Some(problem) = summary.problem.clone().or(hub.problem.clone()) {
        widgets::note(ui, icons::WARNING, &problem, ERROR);
        ui.add_space(10.0);
    }
    let (icon, label) = match summary.download {
        Some((_, false)) => (icons::DOWNLOAD_SIMPLE, "Download and create"),
        _ => (icons::ROCKET_LAUNCH, "Create project"),
    };
    if let Some((bytes, is_here)) = summary.download {
        let size = starters::size(bytes);
        let (icon, words) = match is_here {
            true => (
                icons::CHECK_CIRCLE,
                format!("{size}, already on this computer."),
            ),
            false => (
                icons::DOWNLOAD_SIMPLE,
                format!("Downloads {size} once. After that it works without internet."),
            ),
        };
        widgets::note(ui, icon, &words, WEAK);
        ui.add_space(10.0);
    }
    let create = widgets::button(ui, icon, label, Weight::Primary, ready, Some(width));
    hub.spots.push(("create".into(), create.rect));
    if ready && create.clicked() {
        let folder = target(&hub.recipe, &hub.place);
        return Some(Outcome::Create(folder, hub.recipe.clone()));
    }
    None
}

fn what_you_get(hub: &Hub, ui: &mut Ui) {
    widgets::text(ui, "You get", BODY, WEAK);
    ui.add_space(8.0);
    let summary = hub.summary.as_ref().expect("made before the page is shown");
    for (icon, words) in promises(summary) {
        widgets::note(ui, icon, &words, TEXT);
        ui.add_space(6.0);
    }
}

fn divider(ui: &mut Ui) {
    let line = ui.available_rect_before_wrap();
    let stroke = egui::Stroke::new(1.0, LINE);
    ui.painter().hline(line.x_range(), line.top(), stroke);
}

fn panel() -> egui::Frame {
    egui::Frame::new().fill(CARD).corner_radius(RADIUS + 2.0)
}

/// Everything about the project at the right edge. Only what is above the button
/// scrolls, so that it is in view also in a low window.
fn sidebar(hub: &mut Hub, ui: &mut Ui) -> Option<Outcome> {
    let id = ui.scope_id().with("height of the button");
    let room = ui.available_height();
    let shown = panel().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let spacing = std::mem::take(&mut ui.spacing_mut().item_spacing.y);
        let foot: f32 = ui.data(|data| data.get_temp(id)).unwrap_or(80.0);
        ScrollArea::vertical()
            .id_salt("sidebar")
            .max_height(room - foot)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let inside = egui::Frame::new().inner_margin(INSET);
                inside.show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = spacing;
                    ui.set_width(ui.available_width());
                    fields(hub, ui, (room * PREVIEW_PART).max(PREVIEW_LEAST));
                    ui.add_space(SIDEBAR_GAP);
                    if hub.recipe.finished.is_none() {
                        settling(hub, |hub| details(hub, ui, true));
                        ui.add_space(SIDEBAR_GAP);
                    }
                    divider(ui);
                    ui.add_space(SIDEBAR_GAP);
                    what_you_get(hub, ui);
                });
            });
        divider(ui);
        let shown = egui::Frame::new().inner_margin(INSET).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = spacing;
            ui.set_width(ui.available_width());
            create(hub, ui)
        });
        let height = shown.response.rect.height();
        if (height - foot).abs() > 0.5 {
            ui.data_mut(|data| data.insert_temp(id, height));
            ui.request_repaint();
        }
        shown.inner
    });
    hub.spots.push(("summary".into(), shown.response.rect));
    shown.inner
}

/// The same at the end of a narrow page, which scrolls as a whole.
fn below(hub: &mut Hub, ui: &mut Ui) -> Option<Outcome> {
    let shown = panel().inner_margin(INSET).show(ui, |ui| {
        ui.set_width(ui.available_width());
        fields(hub, ui, f32::INFINITY);
        ui.add_space(14.0);
        let outcome = create(hub, ui);
        ui.add_space(18.0);
        divider(ui);
        ui.add_space(SIDEBAR_GAP);
        what_you_get(hub, ui);
        outcome
    });
    hub.spots.push(("summary".into(), shown.response.rect));
    shown.inner
}
