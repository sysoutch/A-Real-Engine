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

/// Width of the box on the right, and the page width from which it is beside
/// the choices instead of below them.
const SUMMARY: f32 = 320.0;
/// The picture of the preset is not stretched beyond this width, where the
/// summary is below the choices and as wide as the page.
const PREVIEW_MOST: f32 = 480.0;
const BESIDE_FROM: f32 = 900.0;
const CARD_MIN: f32 = 196.0;
const CARD_MAX: f32 = 280.0;
const MOST_COLUMNS: usize = 4;
const SECTION_GAP: f32 = 22.0;
/// From this width on, camera and angle are beside each other.
const TWO_ROWS_FROM: f32 = 820.0;
const FIRST_NAME: &str = "My game";
/// Room for the scroll bar next to what scrolls.
const SCROLL_BAR: f32 = 14.0;
const FORBIDDEN: &str = r#"\/:*?"<>|"#;

/// What the box on the right says. Worked out again only when a choice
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
    let mut outcome = None;
    if area.width() >= BESIDE_FROM {
        // The summary keeps its width next to the bar it scrolls with.
        let split = area.right() - SUMMARY - SCROLL_BAR;
        let (left, right) = area.split_left_right_at_x(split);
        let left = left.with_max_x(left.right() - 28.0 + SCROLL_BAR * 2.0);
        ui.scope_builder(UiBuilder::new().max_rect(left), |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.set_width(ui.available_width() - SCROLL_BAR);
                choices(hub, ui);
                ui.add_space(28.0);
            });
        });
        ui.scope_builder(UiBuilder::new().max_rect(right), |ui| {
            // In a low window the list at its end is reached by scrolling.
            ScrollArea::vertical()
                .id_salt("summary")
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width() - SCROLL_BAR);
                    outcome = summary(hub, ui);
                    ui.add_space(28.0);
                });
        });
    } else {
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.set_width(ui.available_width() - SCROLL_BAR);
            choices(hub, ui);
            ui.add_space(SECTION_GAP);
            outcome = summary(hub, ui);
            ui.add_space(28.0);
        });
    }
    outcome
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

fn choices(hub: &mut Hub, ui: &mut Ui) {
    let width = card_width(ui);
    let before = hub.recipe.clone();

    starts(hub, ui, width);
    ui.add_space(SECTION_GAP);
    if hub.recipe.finished.is_some() {
        finished_games(hub, ui, width);
        ui.add_space(SECTION_GAP);
        platforms(hub, ui, width);
    } else {
        preset(hub, ui, width);
    }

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
    ui.add_space(SECTION_GAP);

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
        if let Some(index) = chips(hub, ui, "camera", &cameras) {
            hub.recipe.camera = Some(Camera::ALL[index]);
        }
        if recipe.camera == Some(Camera::Both) {
            ui.add_space(SECTION_GAP);
            widgets::section(ui, "Default camera");
            if let Some(index) = chips(hub, ui, "default", &defaults) {
                hub.recipe.default_camera = Some(Camera::ONES[index]);
            }
        }
    };
    let angle = |hub: &mut Hub, ui: &mut Ui| {
        widgets::section(ui, "Angle");
        if let Some(index) = chips(hub, ui, "angle", &angles) {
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
        ui.add_space(SECTION_GAP);
        angle(hub, ui);
    }
    ui.add_space(SECTION_GAP);

    let languages = Language::ALL.map(|language| Choice {
        icon: icons::of_language(language),
        label: language.label(),
        about: language.about(),
        chosen: recipe.language == language && recipe.game != Game::Empty,
        problem: recipe.language_problem(language),
    });
    widgets::section(ui, "Scripts");
    if let Some(index) = chips(hub, ui, "scripts", &languages) {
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

/// A row of small choices with a line below that explains the chosen one, or
/// why one cannot be chosen. Returns the position of a new choice.
fn chips(hub: &mut Hub, ui: &mut Ui, row: &'static str, choices: &[Choice]) -> Option<usize> {
    let mut clicked = None;
    let mut pointed_at = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (index, choice) in choices.iter().enumerate() {
            let enabled = choice.problem.is_none();
            let chip = widgets::chip(ui, choice.icon, choice.label, choice.chosen, enabled);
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
    // If nothing can be chosen, all have the same reason.
    let nothing = choices.iter().all(|choice| choice.problem.is_some());
    let nothing = nothing.then(|| choices[0].problem).flatten();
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

fn summary(hub: &mut Hub, ui: &mut Ui) -> Option<Outcome> {
    let mut outcome = None;
    let frame = egui::Frame::new()
        .fill(CARD)
        .corner_radius(RADIUS + 2.0)
        .inner_margin(egui::Margin::same(20));
    let shown = frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        let width = ui.available_width();

        // What the choices on the left make, as it looks when it plays.
        if let Some(picture) = hub.previews.of(ui.ctx(), &hub.recipe) {
            let size = vec2(
                width.min(PREVIEW_MOST),
                width.min(PREVIEW_MOST) / previews::SHAPE,
            );
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            let source = egui::load::SizedTexture::new(picture, size);
            egui::Image::new(source)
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

        // The button comes before the list of what the project brings, so
        // that it is in view also in a low window.
        ui.add_space(14.0);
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
            outcome = Some(Outcome::Create(folder, hub.recipe.clone()));
        }

        ui.add_space(18.0);
        let line = ui.available_rect_before_wrap();
        ui.painter()
            .hline(line.x_range(), line.top(), egui::Stroke::new(1.0, LINE));
        ui.add_space(16.0);
        widgets::text(ui, "You get", BODY, WEAK);
        ui.add_space(8.0);
        let summary = hub.summary.as_ref().expect("made before the page is shown");
        for (icon, words) in promises(summary) {
            widgets::note(ui, icon, &words, TEXT);
            ui.add_space(6.0);
        }
    });
    hub.spots.push(("summary".into(), shown.response.rect));
    outcome
}
