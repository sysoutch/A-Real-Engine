//! The settings of a sprite.

use super::{About, Clicked, Open};
use crate::icons;
use crate::inspector::{grid, name, number};
use crate::sprites::colors::{self, Palettes};
use crate::sprites::{copy_of, first_take, first_takes, is_own_movement};
use crate::theme::*;
use crate::widgets::{self, Tool};
use crate::workspace::file_label;
use egui::{Color32, DragValue, Rect, RichText, Ui};
use real_engine::prelude::Vec3;
use real_sprites::{
    Directions, Dither, Looks, Palette, PixelArt, Show, Take, Views, AHEAD, MOST_PICTURES, WAITING,
};

/// How far from above games look that look down at an angle, in degrees.
const ANGLE: f32 = 40.0;

/// A group of settings. Its place is remembered as open or closed.
pub(super) fn part(
    ui: &mut Ui,
    icon: &str,
    color: Color32,
    title: &str,
    content: impl FnOnce(&mut Ui),
) {
    let id = egui::Id::unique(("sprite", title));
    let (is_open, _) = widgets::section(ui, id, icon, color, title, false);
    if is_open {
        widgets::settings(ui, content);
    }
}

pub(super) fn shape(
    ui: &mut Ui,
    open: &mut Open,
    about: &About,
    clicked: &mut Clicked,
    spots: &mut Vec<(String, Rect)>,
) {
    let own = open.shown.as_ref().map(|made| made.pictures.own_height);
    let copy = copy_of(&open.file);
    let recipe = &mut open.recipe;
    part(ui, icons::CUBE, CYAN, "Object", |ui| {
        let is_copy = recipe.model == copy;
        if is_copy {
            let words = "The recipe keeps a copy of the object. After changes in the scene, copy \
                         it again.";
            ui.add(egui::Label::new(RichText::new(words).size(12.0).color(WEAK)).wrap());
            ui.add_space(4.0);
        }
        grid(ui, "sprite model", |ui| {
            name(ui, "Made from").on_hover_text(&recipe.model);
            let list = widgets::combo("model of the sprite").width(ui.available_width());
            let shown = match recipe.model.as_str() {
                "" => "Choose one".to_string(),
                _ if is_copy => "A scene object".to_string(),
                model => file_label(model),
            };
            list.selected_text(shown).truncate().show_ui(ui, |ui| {
                for (kind, model) in &about.sources {
                    let is_it = recipe.model == *model;
                    let (icon, color) = (icons::of_asset(*kind), icons::asset_color(*kind));
                    let label = widgets::label(icon, color, &file_label(model));
                    let entry = ui.selectable_label(is_it, label);
                    if entry.on_hover_text(model).clicked() {
                        recipe.model.clone_from(model);
                    }
                }
            });
            ui.end_row();
            if is_copy {
                name(ui, "Its copy").on_hover_text(
                    "The object is no prefab of its own, so the recipe has a copy of it. \
                     Changes in the scene show here when it is copied again. The pictures also \
                     follow the materials, models and prefabs that it is made of.",
                );
                let hint = match &about.object {
                    Some((_, name)) => format!("Take {name} as it is in the scene now"),
                    None => "Select the object in the scene first".into(),
                };
                let tool = Tool::new(icons::ARROWS_CLOCKWISE, &hint)
                    .text("Copy it again")
                    .enabled(about.object.is_some());
                let button = tool.raised().show(ui);
                spots.push(("copy again".into(), button.rect));
                if let (true, Some((id, _))) = (button.clicked(), &about.object) {
                    clicked.again = Some(*id);
                }
                ui.end_row();
            }

            name(ui, "Turned")
                .on_hover_text("Which side of it is seen. Dragging the picture turns it too.");
            ui.horizontal(|ui| {
                let field = DragValue::new(&mut recipe.turn).suffix("°").speed(1.0);
                number(ui, field.range(-360.0..=360.0).max_decimals(1));
                for (icon, hint, by) in [
                    (icons::ARROW_CLOCKWISE, "A quarter to the left", -90.0),
                    (
                        icons::ARROW_COUNTER_CLOCKWISE,
                        "A quarter to the right",
                        90.0,
                    ),
                ] {
                    let button = Tool::new(icon, hint).show(ui);
                    spots.push((format!("quarter {by}"), button.rect));
                    if button.clicked() {
                        recipe.turn = around(recipe.turn + by);
                    }
                }
            });
            ui.end_row();

            let all_around = recipe.views.is_some();
            if !all_around {
                seen_from(ui, &mut recipe.tilt, spots);
            }
            let above = match all_around {
                true => "Lowest view",
                false => "From above",
            };
            name(ui, above).on_hover_text(
                "0 is from the side, 90 straight from above, and 30 to 45 is usual for games \
                 that look down at an angle",
            );
            ui.add(
                egui::Slider::new(&mut recipe.tilt, 0.0..=90.0)
                    .suffix("°")
                    .max_decimals(0),
            );
            ui.end_row();

            name(ui, "Height").on_hover_text("How tall it is in the game");
            ui.horizontal(|ui| {
                let own = own.unwrap_or(1.0);
                let before = match recipe.height {
                    height if height > 0.0 => height,
                    _ => own,
                };
                let mut height = before;
                let field = DragValue::new(&mut height).suffix(" m").speed(0.02);
                let changed = number(ui, field.range(0.05..=200.0).max_decimals(2));
                // An object can be smaller than the field allows.
                if changed && before >= 0.05 {
                    recipe.height = height;
                }
                let back = icons::ARROW_COUNTER_CLOCKWISE;
                let hint = "As tall as it is in 3D";
                let tool = Tool::new(back, hint).enabled(recipe.height > 0.0);
                if tool.show(ui).clicked() {
                    recipe.height = 0.0;
                }
            });
            ui.end_row();

            name(ui, "Cut off").on_hover_text(
                "How much is missing at the bottom, such as a bush without its trunk",
            );
            let mut cut = recipe.cut * 100.0;
            let slider = egui::Slider::new(&mut cut, 0.0..=95.0).max_decimals(0);
            if ui.add(slider.suffix("%")).changed() {
                recipe.cut = cut / 100.0;
            }
            ui.end_row();
        });
    });
}

/// Buttons for where most games look from.
fn seen_from(ui: &mut Ui, angle: &mut f32, spots: &mut Vec<(String, Rect)>) {
    name(ui, "Seen from").on_hover_text("Where the camera of the game is");
    let views = [
        (0.0, "Side", "For games that are seen from the side"),
        (
            ANGLE,
            "Angle",
            "For games that look down at an angle, such as most adventures",
        ),
        (90.0, "Above", "For games that look straight down"),
    ];
    let width = (ui.available_width() - 4.0) / 3.0 - 2.0;
    widgets::group(ui, |ui| {
        for (tilt, text, hint) in views {
            let tool = Tool::new("", hint).text(text).wide(width);
            let button = tool.on(*angle == tilt).show(ui);
            spots.push((format!("seen {text}"), button.rect));
            if button.clicked() {
                *angle = tilt;
            }
        }
    });
    ui.end_row();
}

/// The same angle between -180 and 180 degrees.
pub(super) fn around(degrees: f32) -> f32 {
    180.0 - (180.0 - degrees).rem_euclid(360.0)
}

/// Buttons for one of a few choices, over the whole width.
fn segments<T: PartialEq + Copy>(
    ui: &mut Ui,
    chosen: &mut T,
    spots: &mut Vec<(String, Rect)>,
    all: &[(T, &str, &str, &str)],
) -> bool {
    let mut changed = false;
    let width = (ui.available_width() - 4.0) / all.len() as f32 - 2.0;
    widgets::group(ui, |ui| {
        for (value, icon, text, hint) in all {
            let on = chosen == value;
            let icon = if width > 92.0 { icon } else { "" };
            let button = Tool::new(icon, hint).text(text).wide(width).on(on).show(ui);
            spots.push((format!("choice {text}"), button.rect));
            if button.clicked() && !on {
                *chosen = *value;
                changed = true;
            }
        }
    });
    changed
}

pub(super) fn movement(
    ui: &mut Ui,
    open: &mut Open,
    animations: &[(String, f32)],
    spots: &mut Vec<(String, Rect)>,
) {
    let count = open.recipe.count();
    let title = match count {
        1 => "Movement: 1 picture".to_string(),
        count => format!("Movement: {count} pictures"),
    };
    let id = egui::Id::unique(("sprite", "movement"));
    let color = if count > MOST_PICTURES { ERROR } else { PINK };
    let icon = icons::PERSON_SIMPLE_RUN;
    if !widgets::section(ui, id, icon, color, &title, false).0 {
        return;
    }
    widgets::settings(ui, |ui| {
        let mut kind = match open.recipe.show {
            Show::Still => 0,
            Show::Turn { .. } => 1,
            Show::Animations(_) => 2,
        };
        let changed = segments(
            ui,
            &mut kind,
            spots,
            &[
                (0, icons::CUBE, "Still", "One picture"),
                (
                    1,
                    icons::ARROWS_CLOCKWISE,
                    "Turning",
                    "It turns around once, such as a coin",
                ),
                (
                    2,
                    icons::PERSON_SIMPLE_RUN,
                    "Animated",
                    "With its animations",
                ),
            ],
        );
        if changed {
            if kind == 1 {
                open.recipe.set_views(None);
            }
            open.recipe.show = match kind {
                0 => Show::Still,
                1 => Show::Turn {
                    pictures: 8,
                    pictures_per_second: 10.0,
                },
                _ => {
                    let mut takes = first_takes(animations);
                    if let (true, Some((name, seconds))) = (takes.is_empty(), animations.first()) {
                        takes.push(first_take(name, *seconds));
                    }
                    Show::Animations(takes)
                }
            };
            (open.clip, open.held, open.detailed) = (0, None, None);
        }
        ui.add_space(6.0);
        if kind != 1 {
            sides(ui, open, spots);
        }
        match &mut open.recipe.show {
            Show::Still => {
                if animations.iter().any(|(name, _)| !is_own_movement(name)) {
                    let hint = "It stands as it does in a scene. For a moment of an \
                                animation, choose Animated with one picture.";
                    ui.add(egui::Label::new(RichText::new(hint).color(WEAK)).wrap());
                }
            }
            Show::Turn {
                pictures,
                pictures_per_second,
            } => grid(ui, "sprite turn", |ui| {
                name(ui, "Pictures");
                number(ui, DragValue::new(pictures).range(2..=64).speed(0.1));
                ui.end_row();
                name(ui, "Each second");
                let field = DragValue::new(pictures_per_second).range(0.5..=60.0);
                number(ui, field.speed(0.1).max_decimals(1));
                ui.end_row();
            }),
            Show::Animations(takes) => {
                let detailed = &mut open.detailed;
                let mut remove = None;
                ui.spacing_mut().item_spacing.y = 5.0;
                for (index, take) in takes.iter_mut().enumerate() {
                    ui.push_id(index, |ui| {
                        if take_row(ui, index, take, animations, detailed, spots) {
                            remove = Some(index);
                        }
                    });
                }
                if let Some(index) = remove {
                    takes.remove(index);
                    *detailed = None;
                }
                if animations.is_empty() {
                    let hint = "It has no animations. Choose Still or Turning.";
                    ui.add(egui::Label::new(RichText::new(hint).color(WARN)).wrap());
                    return;
                }
                ui.add_space(4.0);
                let add = Tool::new(icons::PLUS, "Another animation, or how it moves by itself")
                    .text("Add animation")
                    .color(GOOD)
                    .raised();
                add.menu(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(260.0)
                        .show(ui, |ui| {
                            for (animation, seconds) in animations {
                                let text = format!("{animation} ({seconds:.1} s)");
                                let icon = match is_own_movement(animation) {
                                    true => icons::WIND,
                                    false => icons::FILM_STRIP,
                                };
                                let entry = widgets::entry_with(ui, icon, PINK, &text, "", true);
                                if entry.on_hover_text(hint_of(animation)).clicked() {
                                    let mut take = first_take(animation, *seconds);
                                    let taken =
                                        |name: &str| takes.iter().any(|take| take.label() == name);
                                    if taken(animation) {
                                        let names = (2..).map(|n| format!("{animation} {n}"));
                                        take.name = names
                                            .into_iter()
                                            .find(|name| !taken(name))
                                            .unwrap_or_default();
                                    }
                                    takes.push(take);
                                }
                            }
                        });
                });
            }
        }
    });
}

fn hint_of(animation: &str) -> &'static str {
    match animation {
        AHEAD => "It moves to where it looks, so wheels roll and propellers turn",
        WAITING => "What moves by itself, such as leaves in the wind or a ship on the waves",
        _ => "An animation of its model",
    }
}

/// From where it is shown.
#[derive(Clone, Copy, PartialEq)]
enum Around {
    Some(Directions),
    /// Fake 3D.
    All,
}

/// From the side, twice between, and from straight above. With fewer, a car that is seen
/// from above would show its front, as if it stood upright.
const HEIGHTS: u32 = 4;
const STRAIGHT_ABOVE: f32 = 90.0;

/// In a 3D world, a few sides are fake 3D too: the camera chooses the picture, and no
/// script has to.
fn few_views(directions: Directions) -> Views {
    Views {
        sides: directions.count(),
        heights: HEIGHTS,
        highest: STRAIGHT_ABOVE,
        ..Default::default()
    }
}

/// From how many sides it is shown.
pub(super) fn sides(ui: &mut Ui, open: &mut Open, spots: &mut Vec<(String, Rect)>) {
    let recipe = &mut open.recipe;
    let in_3d = open.in_3d;
    let few = [Directions::Four, Directions::Eight].into_iter();
    // Mirrored or not, it is the same choice.
    let mirrored = recipe.views.is_some_and(|views| views.mirrored);
    let of_few = |few| Views {
        mirrored,
        ..few_views(few)
    };
    let mut few = few.filter(|few| in_3d && recipe.views == Some(of_few(*few)));
    let before = match recipe.views {
        Some(_) => few.next().map_or(Around::All, Around::Some),
        None => Around::Some(recipe.directions),
    };
    let mut chosen = before;
    let changed = segments(
        ui,
        &mut chosen,
        spots,
        &[
            (
                Around::Some(Directions::One),
                "",
                "1 side",
                "Only the side that is seen",
            ),
            (
                Around::Some(Directions::Four),
                "",
                "4 sides",
                match in_3d {
                    true => {
                        "Front, back, left and right, also from above. The game shows the one that its camera sees"
                    }
                    false => "Down, right, up and left, for games that are seen from above",
                },
            ),
            (
                Around::Some(Directions::Eight),
                "",
                "8 sides",
                "Also those between",
            ),
            (
                Around::All,
                "",
                "Fake 3D",
                "From all around. The game shows the picture that fits to where its camera is",
            ),
        ],
    );
    if changed {
        match chosen {
            Around::All => recipe.set_views(Some(Views::default())),
            Around::Some(directions) if in_3d && directions != Directions::One => {
                recipe.set_views(Some(of_few(directions)));
            }
            Around::Some(directions) => {
                recipe.set_views(None);
                recipe.directions = directions;
                if before == Around::Some(Directions::One) && recipe.tilt == 0.0 {
                    recipe.tilt = ANGLE;
                }
            }
        }
        (open.way, open.held) = (0, None);
    }
    let hint = match chosen {
        Around::Some(Directions::One) => "",
        Around::Some(_) if in_3d && recipe.views.is_some() => {
            "It turns to the camera and shows the side that is seen from there, also from above."
        }
        Around::Some(_) => {
            "Down is how it stands now, so it should look at you. Scripts choose one with \
             play_toward."
        }
        Around::All => {
            "Also called directional sprites or an impostor. More sides and heights turn more \
             smoothly, and need more memory."
        }
    };
    if !hint.is_empty() {
        ui.add_space(3.0);
        ui.add(egui::Label::new(RichText::new(hint).size(12.0).color(WEAK)).wrap());
    }
    ui.add_space(6.0);
    let lowest = recipe.tilt;
    if let Some(views) = &mut recipe.views {
        all_around(ui, views, lowest, spots);
        ui.add_space(6.0);
    } else if recipe.sides() != Directions::One {
        grid(ui, "sprite sides", |ui| {
            mirrored_box(ui, &mut recipe.mirrored, spots)
        });
        ui.add_space(6.0);
    }
}

/// From how many sides and heights fake 3D has pictures.
fn all_around(ui: &mut Ui, views: &mut Views, lowest: f32, spots: &mut Vec<(String, Rect)>) {
    grid(ui, "sprite views", |ui| {
        name(ui, "Sides").on_hover_text("How many pictures there are of a full turn");
        let mut half = views.sides / 2;
        let field = DragValue::new(&mut half).range(2..=Views::MOST_SIDES / 2);
        // Only even numbers have a picture from the front and one from the back.
        let field = field
            .speed(0.1)
            .custom_formatter(|half, _| format!("{}", half * 2.0));
        let field = field.custom_parser(|text| Some(text.trim().parse::<f64>().ok()? / 2.0));
        if number(ui, field) {
            views.sides = half * 2;
        }
        ui.end_row();
        name(ui, "Heights").on_hover_text(
            "From how many heights it is seen, from the lowest view up to the highest. 1 is \
             enough for a camera that always looks at the same angle.",
        );
        number(
            ui,
            DragValue::new(&mut views.heights)
                .range(1..=Views::MOST_HEIGHTS)
                .speed(0.05),
        );
        ui.end_row();
        if views.heights > 1 {
            name(ui, "Highest view").on_hover_text("90 is straight from above");
            let least = (lowest + 1.0).min(90.0);
            views.highest = views.highest.clamp(least, 90.0);
            let slider = egui::Slider::new(&mut views.highest, least..=90.0);
            ui.add(slider.suffix("°").max_decimals(0));
            ui.end_row();
        }
        mirrored_box(ui, &mut views.mirrored, spots);
    });
}

fn mirrored_box(ui: &mut Ui, on: &mut bool, spots: &mut Vec<(String, Rect)>) {
    name(ui, "Mirrored").on_hover_text(
        "Takes pictures of one side only and mirrors them for the other one, which needs about \
         half of the memory. For things whose left and right are the same: writing, a sword in \
         one hand and painted light change sides too.",
    );
    let button = ui.checkbox(on, "");
    spots.push(("mirrored views".into(), button.rect));
    ui.end_row();
}

/// One animation: what it is, how many pictures it has, and whether it repeats.
/// Its other settings are below when it is open. Returns whether to remove it.
fn take_row(
    ui: &mut Ui,
    index: usize,
    take: &mut Take,
    animations: &[(String, f32)],
    detailed: &mut Option<usize>,
    spots: &mut Vec<(String, Rect)>,
) -> bool {
    let is_open = *detailed == Some(index);
    let mut remove = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let caret = match is_open {
            true => icons::CARET_DOWN,
            false => icons::CARET_RIGHT,
        };
        let more = Tool::new(caret, "Name, part and speed").slim().color(WEAK);
        let more = more.show(ui);
        spots.push((format!("more {index}"), more.rect));
        if more.clicked() {
            *detailed = (!is_open).then_some(index);
        }
        let known = animations.iter().any(|(name, _)| *name == take.animation);
        let list = widgets::combo("animation").width(ui.available_width() - 118.0);
        let color = if known { TEXT } else { ERROR };
        let shown = RichText::new(take.animation.as_str()).color(color);
        list.selected_text(shown).truncate().show_ui(ui, |ui| {
            for (name, _) in animations {
                ui.selectable_value(&mut take.animation, name.clone(), name);
            }
        });
        let field = DragValue::new(&mut take.pictures).range(1..=64).speed(0.1);
        let size = [38.0, ui.spacing().interact_size.y];
        ui.add_sized(size, field)
            .on_hover_text("How many pictures it has");
        let hint = match take.looping {
            true => "Begins again at its end",
            false => "Stays at its last picture",
        };
        let icon = icons::REPEAT;
        let repeat = Tool::new(icon, hint).slim().on(take.looping);
        if repeat.show(ui).clicked() {
            take.looping = !take.looping;
        }
        let bin = Tool::new(icons::TRASH, "Remove this animation")
            .slim()
            .color(GRAY);
        remove = bin.show(ui).clicked();
    });
    if is_open {
        ui.indent("details", |ui| {
            grid(ui, "details", |ui| {
                name(ui, "Name").on_hover_text("What scripts call it");
                let field = egui::TextEdit::singleline(&mut take.name).hint_text(&*take.animation);
                ui.add(field.desired_width(ui.available_width() - 8.0));
                ui.end_row();
                name(ui, "Part").on_hover_text(
                    "Which part of the animation is shown. One picture shows the first moment.",
                );
                ui.horizontal(|ui| {
                    let mut ends = [take.from * 100.0, take.to * 100.0];
                    let mut changed = false;
                    for (end, value) in ends.iter_mut().enumerate() {
                        if end == 1 {
                            ui.label(RichText::new("to").color(WEAK));
                        }
                        let field = DragValue::new(value).range(0.0..=100.0).suffix("%");
                        let field = field.max_decimals(0).speed(0.5);
                        changed |= ui.add_sized([50.0, 22.0], field).changed();
                    }
                    if changed {
                        take.from = ends[0].min(ends[1]) / 100.0;
                        take.to = ends[1].max(ends[0]) / 100.0;
                    }
                });
                ui.end_row();
                name(ui, "Speed").on_hover_text("1 is as fast as it moves in 3D");
                let field = DragValue::new(&mut take.speed)
                    .range(0.05..=10.0)
                    .prefix("×");
                number(ui, field.speed(0.01).max_decimals(2));
                ui.end_row();
            });
        });
    }
    remove
}

pub(super) fn look(
    ui: &mut Ui,
    open: &mut Open,
    palettes: &Palettes,
    clicked: &mut Clicked,
    spots: &mut Vec<(String, Rect)>,
) {
    let shown = open.shown.as_ref();
    let can_keep = shown.is_some_and(|shown| shown.pictures.pixel_art.is_some());
    let recipe = &mut open.recipe;
    part(ui, icons::PALETTE, GREEN, "Look", |ui| {
        segments(
            ui,
            &mut recipe.looks,
            spots,
            &[
                (
                    Looks::Both,
                    icons::IMAGES,
                    "Both",
                    "A smooth picture, and one in pixel art",
                ),
                (
                    Looks::Smooth,
                    icons::IMAGE,
                    "Smooth",
                    "Only the smooth picture",
                ),
                (
                    Looks::PixelArt,
                    icons::GRID_NINE,
                    "Pixel art",
                    "Only pixel art",
                ),
            ],
        );
        ui.add_space(6.0);
        grid(ui, "sprite look", |ui| {
            if recipe.looks != Looks::PixelArt {
                name(ui, "Pixels per meter").on_hover_text("How sharp the smooth picture is");
                number(
                    ui,
                    DragValue::new(&mut recipe.pixels_per_meter).range(8..=512),
                );
                ui.end_row();
            }
            name(ui, "Tint").on_hover_text("Colors everything");
            ui.horizontal(|ui| {
                let byte = |part: f32| (part * 255.0).round().clamp(0.0, 255.0) as u8;
                let mut color = recipe.tint.to_array().map(byte);
                if ui.color_edit_button_srgb(&mut color).changed() {
                    recipe.tint = Vec3::from(color.map(|part| part as f32 / 255.0));
                }
                let back = icons::ARROW_COUNTER_CLOCKWISE;
                let tool = Tool::new(back, "No tint").enabled(recipe.tint != Vec3::ONE);
                if tool.show(ui).clicked() {
                    recipe.tint = Vec3::ONE;
                }
            });
            ui.end_row();
            name(ui, "Painted light").on_hover_text(
                "How much light and shadow is part of the picture. With 0, only the 2D lights of \
                 the game give it shape.",
            );
            let mut shade = recipe.shade * 100.0;
            let slider = egui::Slider::new(&mut shade, 0.0..=100.0).max_decimals(0);
            if ui.add(slider.suffix("%")).changed() {
                recipe.shade = shade / 100.0;
            }
            ui.end_row();
        });
    });
    if recipe.looks == Looks::Smooth {
        return;
    }
    let art = &mut recipe.pixel_art;
    part(ui, icons::GRID_NINE, PURPLE, "Pixel art", |ui| {
        grid(ui, "sprite pixels", |ui| {
            name(ui, "Pixels per meter").on_hover_text(
                "All sprites of a game should have the same, or their pixels differ in size",
            );
            number(
                ui,
                DragValue::new(&mut art.pixels_per_meter)
                    .range(4..=128)
                    .speed(0.1),
            );
            ui.end_row();
            name(ui, "Palette").on_hover_text(
                "The colors that it may have. With the same palette, all sprites of a game fit \
                 together.",
            );
            let list = ui.scope(|ui| colors::choose(ui, art, palettes, can_keep, spots));
            spots.push(("palette".into(), list.response.rect));
            if list.inner.is_some() {
                clicked.wish = list.inner;
            }
            ui.end_row();
            if art.palette == Palette::Automatic {
                name(ui, "Colors").on_hover_text("How many all its pictures have together");
                ui.add(egui::Slider::new(&mut art.colors, 2..=64));
            } else {
                name(ui, "");
                ui.vertical(|ui| colors::swatches(ui, art, palettes));
            }
            ui.end_row();
            name(ui, "Mix colors").on_hover_text(
                "Dithering: two colors take turns where the palette has none between them. Use \
                 it with few colors.",
            );
            let ways = [
                (Dither::Off, "Off", "Every pixel gets the closest color"),
                (
                    Dither::Checks,
                    "Chess board",
                    "Every second pixel, as old games did",
                ),
                (
                    Dither::Pattern,
                    "Pattern",
                    "A regular pattern with many steps",
                ),
                (
                    Dither::Scattered,
                    "Scattered",
                    "Softest for a single picture. In animations it flickers",
                ),
            ];
            let now = ways.iter().find(|(way, ..)| *way == art.dither);
            let list = widgets::combo("dither").width(ui.available_width());
            let list = list.selected_text(now.map_or("", |(_, text, _)| text));
            let list = list.show_ui(ui, |ui| {
                for (way, text, hint) in ways {
                    let entry = ui.selectable_value(&mut art.dither, way, text);
                    spots.push((format!("mix {text}"), entry.rect));
                    entry.on_hover_text(hint);
                }
            });
            spots.push(("mix colors".into(), list.response.rect));
            ui.end_row();
            if art.dither != Dither::Off {
                name(ui, "How much");
                let mut much = art.dithering * 100.0;
                let slider = egui::Slider::new(&mut much, 0.0..=100.0).max_decimals(0);
                if ui.add(slider.suffix("%")).changed() {
                    art.dithering = much / 100.0;
                }
                ui.end_row();
            }
            name(ui, "Brighter");
            ui.add(egui::Slider::new(&mut art.brightness, -0.3..=0.3).max_decimals(2));
            ui.end_row();
            name(ui, "Calm").on_hover_text(
                "Takes away single pixels that hardly differ from those around them, or that \
                 float alone",
            );
            let calm = widgets::check(ui, &mut art.calm);
            spots.push(("calm".into(), calm.rect));
            ui.end_row();
            name(ui, "Dark line around");
            ui.horizontal(|ui| {
                widgets::check(ui, &mut art.outline);
                let back = icons::ARROW_COUNTER_CLOCKWISE;
                let changed = *art != PixelArt::default();
                let tool = Tool::new(back, "All of these as at first").enabled(changed);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if tool.show(ui).clicked() {
                        *art = PixelArt::default();
                    }
                });
            });
            ui.end_row();
        });
    });
}
