//! The picture of the sprite, its sides and its frames.

use super::settings::around;
use super::{Ground, Open, Textures, View, REST};
use crate::icons;
use crate::theme::*;
use crate::widgets::{self, Tool};
use egui::{
    pos2, vec2, Align2, Color32, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Ui,
};
use real_engine::prelude::Vec2;
use real_runtime::AssetKind;
use real_sprites::{Directions, Looks, Pictures};

/// Of the screen, around the window.
pub(super) const AROUND: egui::Vec2 = vec2(72.0, 84.0);

/// The strip with all pictures of an animation.
const STRIP: f32 = 58.0;

/// From this height on, there is room for the strip.
const WITH_STRIP: f32 = 250.0;

pub(super) fn textures(ui: &Ui, pictures: &Pictures) -> Textures {
    let largest = ui.input(|input| input.max_texture_side) as u32;
    let load = |name: &str, picture: &image::RgbaImage, mask: &image::RgbaImage, options| {
        let (width, height) = picture.dimensions();
        let step = width.max(height).div_ceil(largest);
        // Too large for this graphics card: the preview leaves pixels out.
        let size = [(width / step) as usize, (height / step) as usize];
        let pixels = (0..size[1] as u32).flat_map(|y| {
            (0..size[0] as u32).map(move |x| {
                let [red, green, blue, _] = picture.get_pixel(x * step, y * step).0;
                // Normal maps have no holes, and can have half of the size.
                let at = (
                    x * step * mask.width() / width,
                    y * step * mask.height() / height,
                );
                let alpha = mask.get_pixel(at.0, at.1).0[3];
                Color32::from_rgba_unmultiplied(red, green, blue, alpha)
            })
        });
        let pixels = egui::ColorImage::new(size, pixels.collect());
        ui.ctx().load_texture(name, pixels, options)
    };
    let (soft, hard) = (TextureOptions::LINEAR, TextureOptions::NEAREST);
    let smooth = pictures.smooth.as_ref();
    let pixels = pictures.pixel_art.as_ref();
    let normals = match (smooth, pixels) {
        (Some(look), _) => Some(load("sprite normals", &look.normals, &look.colors, soft)),
        (None, Some(look)) => Some(load("sprite normals", &look.normals, &look.colors, hard)),
        (None, None) => None,
    };
    Textures {
        colors: smooth.map(|look| load("sprite colors", &look.colors, &look.colors, soft)),
        normals,
        pixels: pixels.map(|look| load("sprite pixels", &look.colors, &look.colors, hard)),
    }
}

/// Which picture shows a pose from where one looks, and whether it is mirrored. Without
/// views from all around, each pose is one picture.
fn seen(pictures: &Pictures, pose: u32, from: egui::Vec2) -> (u32, bool) {
    let Some(views) = &pictures.views else {
        return (pose, false);
    };
    let stored = match views.mirrored {
        true => views.sides / 2 + 1,
        false => views.sides,
    };
    let part = (from.x / 360.0).rem_euclid(1.0) * views.sides as f32;
    let side = part.round() as u32 % views.sides;
    let span = views.highest - views.lowest;
    let up = match span > 0.0 {
        true => ((from.y - views.lowest) / span).clamp(0.0, 1.0),
        false => 0.0,
    };
    let height = (up * (views.heights - 1) as f32).round() as u32;
    let mirrored = side >= stored;
    let side = if mirrored { views.sides - side } else { side };
    ((pose * views.heights + height) * stored + side, mirrored)
}

/// Where a picture is in its sheet.
/// `flipped` is whether its clip is shown mirrored.
fn part_of(pictures: &Pictures, pose: u32, flipped: bool, from: egui::Vec2) -> Rect {
    let (index, mirrored) = seen(pictures, pose, from);
    let (columns, rows) = (pictures.columns as f32, pictures.rows as f32);
    let at = vec2(
        (index % pictures.columns) as f32 / columns,
        (index / pictures.columns) as f32 / rows,
    );
    let part = Rect::from_min_size(at.to_pos2(), vec2(1.0 / columns, 1.0 / rows));
    match mirrored != flipped {
        true => Rect::from_min_max(part.right_top(), part.left_bottom()),
        false => part,
    }
}

pub(super) fn preview(
    ui: &mut Ui,
    open: &mut Open,
    progress: Option<(u32, u32)>,
    is_new: bool,
    spots: &mut Vec<(String, Rect)>,
) {
    if open.textures.is_none() {
        open.textures = open.shown.as_ref().map(|made| textures(ui, &made.pictures));
    }
    let views: &[(View, &str, &str)] = match open.recipe.looks {
        Looks::Both => &[
            (View::All, icons::SQUARES_FOUR, "All"),
            (View::Smooth, icons::IMAGE, "Smooth"),
            (View::Normals, icons::LIGHTBULB, "Normal map"),
            (View::PixelArt, icons::GRID_NINE, "Pixel art"),
        ],
        Looks::Smooth => &[
            (View::All, icons::SQUARES_FOUR, "All"),
            (View::Smooth, icons::IMAGE, "Smooth"),
            (View::Normals, icons::LIGHTBULB, "Normal map"),
        ],
        Looks::PixelArt => &[
            (View::All, icons::SQUARES_FOUR, "All"),
            (View::PixelArt, icons::GRID_NINE, "Pixel art"),
            (View::Normals, icons::LIGHTBULB, "Normal map"),
        ],
    };
    if !views.iter().any(|(view, ..)| *view == open.view) {
        open.view = View::All;
    }
    let roomy = ui.available_width() > 470.0;
    ui.horizontal(|ui| {
        widgets::group(ui, |ui| {
            for (view, icon, text) in views {
                let hint = match view {
                    View::All => "All pictures beside each other",
                    View::Smooth => "The picture with all its colors",
                    View::Normals => "Where everything faces, for 2D lights",
                    View::PixelArt => "The picture for games in pixel art",
                };
                let tool = Tool::new(icon, hint).on(open.view == *view);
                let tool = if roomy { tool.text(text) } else { tool };
                let button = tool.show(ui);
                spots.push((format!("view {text}"), button.rect));
                if button.clicked() {
                    open.view = *view;
                }
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            for (ground, icon, hint) in [
                (Ground::Squares, icons::CHECKERBOARD, "In front of squares"),
                (Ground::Sky, icons::SUN, "In front of a bright sky"),
                (Ground::Dark, icons::MOON, "In front of something dark"),
            ] {
                let tool = Tool::new(icon, hint).on(open.ground == ground);
                if tool.show(ui).clicked() {
                    open.ground = ground;
                }
            }
        });
    });
    ui.add_space(4.0);

    let room = ui.available_rect_before_wrap();
    let made = open.shown.as_ref().map(|made| &made.pictures);
    let clips = made.map_or(0, |made| made.clips.len());
    // The clips of an animation follow each other, one for each direction.
    let ways = made.map_or(1, |made| ways_of(made).len().max(1));
    open.clip = open.clip.min((clips / ways).saturating_sub(1));
    open.way = open.way.min(ways - 1);
    let facts = 20.0;
    let strip = match clips > 0 && room.height() > WITH_STRIP {
        true => STRIP + 34.0,
        false if clips > 0 => 34.0,
        false => 0.0,
    };
    let stage = room.with_max_y(room.bottom() - strip - facts);
    let painter = ui.painter().with_clip_rect(stage);
    ground_of(&painter, stage, open.ground);
    if made.is_some() {
        let id = ui.scope_id().with("stage");
        let stage = ui.interact(stage, id, Sense::drag());
        let views = made.and_then(|made| made.views);
        let cursor = match views {
            Some(_) => egui::CursorIcon::Move,
            None => egui::CursorIcon::ResizeHorizontal,
        };
        let stage = stage.on_hover_and_drag_cursor(cursor);
        if let (Some(views), true) = (views, stage.dragged()) {
            open.from.x = around(open.from.x + stage.drag_delta().x * 0.7);
            let up = open.from.y + stage.drag_delta().y * 0.4;
            open.from.y = up.clamp(views.lowest, views.highest);
        } else if stage.dragged() {
            open.recipe.turn = around(open.recipe.turn + stage.drag_delta().x * 0.5);
        }
    }
    let Some(made) = made else {
        let place = egui::UiBuilder::new().max_rect(stage.shrink(12.0));
        ui.scope_builder(place, |ui| match &open.problem {
            Some(problem) => widgets::nothing(ui, icons::WARNING_CIRCLE, problem),
            None => {
                let words = "Taking the pictures… The first ones need a moment.";
                widgets::nothing(ui, icons::of_asset(AssetKind::Sprite), words);
            }
        });
        working(ui, stage, progress);
        return;
    };

    // Which picture it is now.
    let now = ui.input(|input| input.time);
    let clip = made.clips.get(open.clip * ways + open.way);
    let step = clip.map_or(0, |clip| {
        if let Some(held) = open.held {
            return held.min(clip.count - 1);
        }
        let speed = clip.pictures_per_second.max(0.1) as f64;
        let length = clip.count as f64 / speed;
        let gone = (now - open.begun).max(0.0);
        let gone = match clip.looping {
            true => gone % length,
            false => (gone % (length + REST)).min(length - 1e-6),
        };
        if clip.count > 1 {
            let wait = std::time::Duration::from_secs_f64((1.0 / speed).min(0.1));
            ui.ctx().request_repaint_after(wait);
        }
        ((gone * speed) as u32).min(clip.count - 1)
    });
    let index = clip.map_or(0, |clip| clip.first) + step;
    let flipped = clip.is_some_and(|clip| clip.mirrored);
    let part = part_of(made, index, flipped, open.from);
    let textures = open.textures.as_ref().expect("they were just loaded");
    let of = |view| match view {
        View::Smooth => (textures.colors.as_ref(), "Smooth"),
        View::Normals => (textures.normals.as_ref(), "Normal map"),
        _ => (textures.pixels.as_ref(), "Pixel art"),
    };
    let panes: Vec<(&TextureHandle, &str)> = match open.view {
        View::All => {
            let all = [View::Smooth, View::Normals, View::PixelArt].map(of);
            all.into_iter()
                .filter_map(|(texture, name)| Some((texture?, name)))
                .collect()
        }
        view => of(view)
            .0
            .map(|texture| (texture, ""))
            .into_iter()
            .collect(),
    };
    let shape = vec2(made.size.x, made.size.y);
    // Old pictures are paler until the new ones are there.
    let light = if is_new { 1.0 } else { 0.45 };
    let across = panes.len().max(1) as f32;
    for (place, (texture, name)) in panes.into_iter().enumerate() {
        let width = stage.width() / across;
        let left = stage.left() + width * place as f32;
        let pane = Rect::from_min_size(pos2(left, stage.top()), vec2(width, stage.height()));
        let label = if name.is_empty() { 0.0 } else { 22.0 };
        let inside = pane.shrink2(vec2(10.0, 10.0));
        let inside = inside.with_max_y(inside.bottom() - label);
        let mut size = shape * (inside.width() / shape.x).min(inside.height() / shape.y);
        // Whole pixels look as they do in a game.
        let own = texture.resolution_vec2() * part.size().abs() / ui.pixels_per_point();
        if texture.name() == "sprite pixels" && size.x > own.x {
            size = own * (size.x / own.x + 0.01).floor();
        }
        let foot = inside.center() + vec2(0.0, size.y * 0.5);
        let place = Rect::from_min_size(foot - vec2(size.x * 0.5, size.y), size);
        painter.image(
            texture.id(),
            place,
            part,
            Color32::WHITE.gamma_multiply(light),
        );
        if !name.is_empty() {
            let at = pos2(pane.center().x, pane.bottom() - 9.0);
            let words = painter.layout_no_wrap(name.into(), font(11.5), Color32::WHITE);
            let back = Rect::from_center_size(
                at - vec2(0.0, words.size().y * 0.5),
                words.size() + vec2(14.0, 4.0),
            );
            painter.rect_filled(back, 8.0, Color32::from_black_alpha(150));
            painter.galley(back.min + vec2(7.0, 2.0), words, Color32::WHITE);
        }
    }
    if made.views.is_some() {
        let words = "Drag to look at it from all around";
        let at = stage.center_top() + vec2(0.0, 8.0);
        painter.text(at, Align2::CENTER_TOP, words, font(11.5), WEAK);
    }
    working(ui, stage, progress);
    if let Some(problem) = &open.problem {
        let words = ui.painter().layout(
            problem.clone(),
            font(BODY),
            TEXT,
            (stage.width() - 70.0).max(60.0),
        );
        let size = words.size() + vec2(46.0, 18.0);
        let back = Rect::from_center_size(stage.center(), size);
        ui.painter().rect_filled(back, RADIUS, BAR);
        let line = Stroke::new(1.0, ERROR);
        ui.painter()
            .rect_stroke(back, RADIUS, line, StrokeKind::Inside);
        let icon = pos2(back.left() + 20.0, back.center().y);
        let warning = icons::WARNING_CIRCLE;
        ui.painter()
            .text(icon, Align2::CENTER_CENTER, warning, solid(18.0), ERROR);
        ui.painter().galley(back.min + vec2(36.0, 9.0), words, TEXT);
    }

    // Below the stage: the animations, and what is in the files.
    if let Some(clip) = clip.cloned() {
        let row = Rect::from_min_size(
            stage.left_bottom() + vec2(0.0, 6.0),
            vec2(stage.width(), widgets::SMALLER),
        );
        let sides = ways_of(made);
        let names: Vec<String> = made
            .clips
            .iter()
            .step_by(ways)
            .map(|clip| match sides.first() {
                Some(first) => clip.name.trim_end_matches(first).trim_end().to_string(),
                None => clip.name.clone(),
            })
            .collect();
        let layout = egui::Layout::left_to_right(egui::Align::Center);
        ui.scope_builder(egui::UiBuilder::new().max_rect(row).layout(layout), |ui| {
            let held = open.held.is_some();
            let (icon, hint) = match held {
                true => (icons::PLAY, "Play"),
                false => (icons::PAUSE, "Hold this picture"),
            };
            let play = Tool::new(icon, hint).raised().show(ui);
            spots.push(("play sprite".into(), play.rect));
            if play.clicked() {
                open.held = (!held).then_some(step);
                open.begun = now - step as f64 / clip.pictures_per_second.max(0.1) as f64;
            }
            for (name, hint, by) in [
                (icons::CARET_LEFT, "The picture before", clip.count - 1),
                (icons::CARET_RIGHT, "The next picture", 1),
            ] {
                if Tool::new(name, hint).show(ui).clicked() {
                    open.held = Some((step + by) % clip.count);
                }
            }
            if names.len() > 1 {
                let list = widgets::combo("clip of the preview").width(130.0);
                list.selected_text(&names[open.clip]).show_ui(ui, |ui| {
                    for (index, name) in names.iter().enumerate() {
                        if ui.selectable_label(open.clip == index, name).clicked() {
                            (open.clip, open.held, open.begun) = (index, None, now);
                        }
                    }
                });
            }
            // On narrow windows, the direction needs the place.
            if clip.count > 1 && (sides.is_empty() || ui.available_width() > 170.0) {
                let words = format!("{} of {}", step + 1, clip.count);
                ui.label(RichText::new(words).size(12.0).color(WEAK));
            }
            directions(ui, &mut open.way, &sides, spots);
        });
        if room.height() > WITH_STRIP {
            let top = row.bottom() + 4.0;
            let place = Rect::from_min_size(pos2(stage.left(), top), vec2(stage.width(), STRIP));
            let texture = textures.colors.as_ref().or(textures.pixels.as_ref());
            if let Some(chosen) = strip_of(ui, place, made, &clip, texture, step, open.from) {
                open.held = Some(chosen);
            }
        }
    }
    let at = pos2(room.left() + 2.0, room.bottom());
    let words = widgets::line(ui, &facts_of(made), font(11.5), room.width());
    let words_at = at - vec2(0.0, words.size().y);
    ui.painter().galley(words_at, words, WEAK);
}

/// The names of the directions that the pictures show, or none for just one.
fn ways_of(made: &Pictures) -> Vec<&'static str> {
    let sides = [Directions::Eight, Directions::Four].into_iter();
    let mut fits = sides.filter(|sides| {
        let count = sides.count() as usize;
        let ways: Vec<&str> = sides.ways().map(|(way, _)| way).collect();
        let mut clips = made.clips.iter().zip(ways.into_iter().cycle());
        !made.clips.is_empty()
            && made.clips.len().is_multiple_of(count)
            && clips.all(|(clip, way)| {
                clip.name
                    .strip_suffix(way)
                    .is_some_and(|name| name.is_empty() || name.ends_with(' '))
            })
    });
    let sides = fits.next().into_iter();
    sides
        .flat_map(|sides| sides.ways())
        .map(|(way, _)| way)
        .collect()
}

fn arrow_of(way: &str) -> &'static str {
    match way {
        "down" => icons::ARROW_DOWN,
        "down right" => icons::ARROW_DOWN_RIGHT,
        "right" => icons::ARROW_RIGHT,
        "up right" => icons::ARROW_UP_RIGHT,
        "up" => icons::ARROW_UP,
        "up left" => icons::ARROW_UP_LEFT,
        "left" => icons::ARROW_LEFT,
        _ => icons::ARROW_DOWN_LEFT,
    }
}

/// Buttons with arrows for the direction that is shown, or a list if there is
/// no room for them.
pub(super) fn directions(
    ui: &mut Ui,
    way: &mut usize,
    sides: &[&str],
    spots: &mut Vec<(String, Rect)>,
) {
    if sides.is_empty() {
        return;
    }
    let row = egui::Layout::right_to_left(egui::Align::Center);
    ui.with_layout(row, |ui| {
        if ui.available_width() < sides.len() as f32 * 31.0 + 8.0 {
            let list = widgets::combo("direction of the preview").width(96.0);
            list.selected_text(sides[*way]).show_ui(ui, |ui| {
                for (index, name) in sides.iter().enumerate() {
                    ui.selectable_value(way, index, *name);
                }
            });
            return;
        }
        ui.spacing_mut().item_spacing.x = 1.0;
        for (index, name) in sides.iter().enumerate().rev() {
            let hint = format!("It looks {name}");
            let tool = Tool::new(arrow_of(name), &hint).slim().on(*way == index);
            let button = tool.show(ui);
            spots.push((format!("way {name}"), button.rect));
            if button.clicked() {
                *way = index;
            }
        }
    });
}

/// The size of a picture in numbers.
fn facts_of(made: &Pictures) -> String {
    let Vec2 { x, y } = made.size;
    let mut text = format!("{x:.2} × {y:.2} m");
    let one = |look: &real_sprites::Look| {
        let (width, height) = look.colors.dimensions();
        format!("{} × {} pixels", width / made.columns, height / made.rows)
    };
    if let Some(look) = &made.smooth {
        text += &format!("  ·  {}", one(look));
    }
    if let Some(look) = &made.pixel_art {
        text += &format!("  ·  {} in pixel art", one(look));
    }
    if made.count > 1 {
        text += &format!("  ·  {} pictures", made.count);
    }
    text
}

/// All pictures of a clip beside each other. Returns the one that was clicked.
fn strip_of(
    ui: &mut Ui,
    place: Rect,
    made: &Pictures,
    clip: &real_animation::SpriteClip,
    texture: Option<&TextureHandle>,
    now: u32,
    from: egui::Vec2,
) -> Option<u32> {
    let mut chosen = None;
    let height = place.height() - 10.0;
    let width = (height * made.size.x / made.size.y).clamp(18.0, 120.0);
    ui.scope_builder(egui::UiBuilder::new().max_rect(place), |ui| {
        egui::ScrollArea::horizontal()
            .id_salt("strip")
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                ui.horizontal(|ui| {
                    for step in 0..clip.count {
                        let size = vec2(width, height);
                        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                        let fill = match (step == now, response.hovered()) {
                            (true, _) => CHOSEN,
                            (_, true) => CARD_HOVER,
                            _ => INPUT,
                        };
                        ui.painter().rect_filled(rect, 4.0, fill);
                        if let Some(texture) = texture {
                            let part = part_of(made, clip.first + step, clip.mirrored, from);
                            let shape = vec2(made.size.x, made.size.y);
                            let room = rect.shrink(3.0).size();
                            let size = shape * (room.x / shape.x).min(room.y / shape.y);
                            let at = Rect::from_center_size(rect.center(), size);
                            ui.painter().image(texture.id(), at, part, Color32::WHITE);
                        }
                        if step == now {
                            let line = Stroke::new(1.5, ACCENT);
                            ui.painter()
                                .rect_stroke(rect, 4.0, line, StrokeKind::Inside);
                        }
                        if response.clicked() {
                            chosen = Some(step);
                        }
                    }
                });
            });
    });
    chosen
}

fn ground_of(painter: &egui::Painter, stage: Rect, ground: Ground) {
    let back = match ground {
        Ground::Dark => INPUT,
        Ground::Sky => Color32::from_rgb(150, 196, 226),
        Ground::Squares => Color32::from_rgb(92, 92, 98),
    };
    painter.rect_filled(stage, RADIUS, back);
    if ground != Ground::Squares {
        return;
    }
    let size = 14.0;
    let light = Color32::from_rgb(122, 122, 128);
    let (columns, rows) = (stage.width() / size, stage.height() / size);
    for y in 0..rows.ceil() as u32 {
        for x in (y % 2..columns.ceil() as u32).step_by(2) {
            let at = stage.min + vec2(x as f32, y as f32) * size;
            let square = Rect::from_min_size(at, vec2(size, size));
            painter.rect_filled(square.intersect(stage), 0.0, light);
        }
    }
}

/// A thin line at the bottom of the stage that grows.
fn working(ui: &Ui, stage: Rect, progress: Option<(u32, u32)>) {
    let Some((done, all)) = progress else {
        return;
    };
    let line = stage.with_min_y(stage.bottom() - 3.0);
    let part = match all {
        0 => 0.04,
        all => done as f32 / all as f32,
    };
    let painter = ui.painter();
    painter.rect_filled(line, 1.5, LINE);
    let done = line.with_max_x(line.left() + line.width() * part);
    painter.rect_filled(done, 1.5, ACCENT);
}
