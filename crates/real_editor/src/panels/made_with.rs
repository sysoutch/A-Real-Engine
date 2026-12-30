//! What an exported game shows before its first scene, and a small picture of
//! it.

use std::sync::Arc;

use egui::text::{LayoutJob, TextFormat};
use egui::{
    pos2, vec2, Align2, Color32, FontId, Galley, Rect, Sense, TextureHandle, TextureOptions, Ui,
};
use real_engine::prelude::Vec2;
use real_runtime::made_with::{self, ascii, pixels, Logo, MadeWith};
use real_runtime::{AssetKind, Project};

use crate::inspector;
use crate::theme::*;
use crate::widgets;
use crate::workspace::file_label;

/// How wide the picture is for its height, as on most screens.
const WIDE: f32 = 16.0 / 9.0;
/// Seconds between two pictures of what moves.
const STEP: f32 = 1.0 / 20.0;
/// The moment that is seen while the mouse is elsewhere, in seconds after the start.
const STILL: f32 = 1.75;
/// So many units of the screen are seen from top to bottom. A game has 720, but there is nothing
/// near the edges, and the logo would be tiny.
const UNITS: f32 = 520.0;

const HINT: &str = "The exported game shows this for a moment before its first scene, which is loaded meanwhile. Any key, click or touch ends it early. You can change it or turn it off. It is not shown when you press Play here. Point at this picture to see it move.";

/// The rows in the settings of the project.
pub(super) fn settings(
    ui: &mut Ui,
    look: &mut MadeWith,
    assets: &[(AssetKind, String)],
    project: &Project,
    spots: &mut Vec<(String, Rect)>,
) {
    inspector::name(ui, "Start screen");
    let check = widgets::check(ui, &mut look.show).on_hover_text(HINT);
    spots.push(("start screen".into(), check.rect));
    ui.end_row();
    if !look.show {
        return;
    }
    inspector::name(ui, "");
    let area = preview(ui, look, project);
    spots.push(("start preview".into(), area));
    ui.end_row();
    inspector::name(ui, "Start text");
    let field = egui::TextEdit::singleline(&mut look.text).hint_text("No text");
    ui.add(field.desired_width(f32::INFINITY));
    ui.end_row();
    inspector::name(ui, "Start picture");
    let chosen = match look.image.as_str() {
        "" => look.logo.label().to_string(),
        image => file_label(image),
    };
    let combo = widgets::combo("picture at the start")
        .selected_text(chosen)
        .show_ui(ui, |ui| {
            for logo in Logo::ALL {
                let is_chosen = look.image.is_empty() && look.logo == logo;
                let entry = ui.selectable_label(is_chosen, logo.label());
                spots.push((format!("start logo {logo:?}"), entry.rect));
                if entry.clicked() {
                    look.logo = logo;
                    look.image.clear();
                }
            }
            let mut images = assets.iter().filter(|asset| asset.0 == AssetKind::Image);
            if let Some(first) = images.next() {
                ui.separator();
                for (_, name) in std::iter::once(first).chain(images) {
                    ui.selectable_value(&mut look.image, name.clone(), file_label(name));
                }
            }
        })
        .response
        .on_hover_text(
            "The logo of A Real Engine in gold, in 3D, in pixel art or in ASCII, or an image of your project, such as the logo of your studio.",
        );
    spots.push(("start picture".into(), combo.rect));
    ui.end_row();
    inspector::name(ui, "Start color");
    ui.color_edit_button_srgb(&mut look.background)
        .on_hover_text("Behind the text and the picture");
    ui.end_row();
    inspector::name(ui, "Start time");
    let slider = egui::Slider::new(&mut look.seconds, 0.5..=made_with::LONGEST);
    ui.add(slider.max_decimals(1).suffix(" s"))
        .on_hover_text("How long it stays. It stays longer if the first scene is not loaded yet.");
    ui.end_row();
}

/// A picture for the screen, or none if the file is not one. `wide` is how many points it takes
/// there: large ones are made smaller first, or they would look rough.
fn texture(
    ui: &Ui,
    name: &str,
    wide: f32,
    read: impl FnOnce() -> Option<image::RgbaImage>,
) -> Option<TextureHandle> {
    // The next power of two, so that not every width of the panel needs another one.
    let pixels = (wide * ui.ctx().pixels_per_point()).max(1.0) as u32;
    let pixels = pixels.next_power_of_two();
    let id = egui::Id::unique(("start screen", name, pixels));
    if let Some(known) = ui.data(|data| data.get_temp::<Option<TextureHandle>>(id)) {
        return known;
    }
    let texture = read().map(|mut picture| {
        if picture.width() > pixels {
            let high = (picture.height() * pixels).div_ceil(picture.width());
            let filter = image::imageops::FilterType::Triangle;
            picture = image::imageops::resize(&picture, pixels, high, filter);
        }
        let size = [picture.width() as usize, picture.height() as usize];
        let picture = egui::ColorImage::from_rgba_unmultiplied(size, &picture);
        ui.ctx().load_texture(name, picture, TextureOptions::LINEAR)
    });
    ui.data_mut(|data| data.insert_temp(id, texture.clone()));
    texture
}

fn wordmark() -> Option<image::RgbaImage> {
    let words = image::load_from_memory(made_with::WORDMARK)
        .ok()?
        .to_luma8();
    Some(image::RgbaImage::from_fn(
        words.width(),
        words.height(),
        |x, y| image::Rgba([255, 255, 255, words.get_pixel(x, y).0[0]]),
    ))
}

/// What is seen of a picture that is only made larger or smaller here. Large pixels stay sharp.
fn sampled(picture: &real_engine::prelude::Image) -> (egui::ColorImage, TextureOptions) {
    let size = [picture.width as usize, picture.height as usize];
    let options = match picture.nearest {
        true => TextureOptions {
            magnification: egui::TextureFilter::Nearest,
            ..TextureOptions::LINEAR
        },
        false => TextureOptions::LINEAR,
    };
    let picture = egui::ColorImage::from_rgba_unmultiplied(size, &picture.rgba);
    (picture, options)
}

/// The gem of a version of the logo as it is after some seconds.
fn gem(ui: &Ui, logo: Logo, seconds: f32, wide: f32) -> TextureHandle {
    let side = (wide * ui.ctx().pixels_per_point()).round();
    let side = side.clamp(16.0, 512.0) as u32;
    let drawn = (logo, seconds, side);
    let id = egui::Id::unique("start screen gem");
    let known = ui.data(|data| data.get_temp::<((Logo, f32, u32), TextureHandle)>(id));
    if let Some((_, texture)) = known.as_ref().filter(|known| known.0 == drawn) {
        return texture.clone();
    }
    let (picture, options) = sampled(&logo.gem(seconds, side));
    let texture = match known {
        Some((_, mut texture)) => {
            texture.set(picture, options);
            texture
        }
        None => ui.ctx().load_texture("gem", picture, options),
    };
    ui.data_mut(|data| data.insert_temp(id, (drawn, texture.clone())));
    texture
}

/// The small text in pixel art, unless it is written in a font.
fn pixel_text(ui: &Ui, look: &MadeWith) -> Option<TextureHandle> {
    let id = egui::Id::unique("start screen small text");
    let wanted = (look.logo, look.text.clone(), look.is_light());
    type Known = ((Logo, String, bool), Option<TextureHandle>);
    let known = ui.data(|data| data.get_temp::<Known>(id));
    if let Some((_, texture)) = known.filter(|known| known.0 == wanted) {
        return texture;
    }
    let texture = look.pixel_text().map(|text| {
        let (picture, options) = sampled(&text);
        ui.ctx().load_texture("pixel text", picture, options)
    });
    ui.data_mut(|data| data.insert_temp(id, (wanted, texture.clone())));
    texture
}

/// The name in pixel art.
fn pixel_name(ui: &Ui, color: [u8; 3]) -> TextureHandle {
    let id = egui::Id::unique(("start screen name", color));
    if let Some(known) = ui.data(|data| data.get_temp::<TextureHandle>(id)) {
        return known;
    }
    let (picture, options) = sampled(&pixels::name(color));
    let texture = ui.ctx().load_texture("pixel name", picture, options);
    ui.data_mut(|data| data.insert_temp(id, texture.clone()));
    texture
}

/// Lines of letters, each in the color with its number.
fn letters(ui: &Ui, written: &ascii::Written, size: f32, colors: &[[u8; 3]]) -> Arc<Galley> {
    let mut job = LayoutJob::default();
    let color = |number: u8| {
        let [r, g, b] = colors[usize::from(number.saturating_sub(b'0')).min(colors.len() - 1)];
        Color32::from_rgb(r, g, b)
    };
    let (text, numbers) = (written.text.as_bytes(), written.colors.as_bytes());
    let mut start = 0;
    while start < text.len() {
        let same = numbers[start..]
            .iter()
            .take_while(|&&n| n == numbers[start]);
        let end = start + same.count();
        let mut format = TextFormat::simple(FontId::monospace(size), color(numbers[start]));
        format.line_height = Some(size * ascii::HIGH);
        job.append(&written.text[start..end], 0.0, format);
        start = end;
    }
    ui.painter().layout_job(job)
}

/// What is shown below the small text.
enum Part {
    Picture(Option<TextureHandle>, Color32),
    Letters(Arc<Galley>),
}

/// The engine's logo, from top to bottom.
fn logo(ui: &Ui, look: &MadeWith, seconds: f32, scale: f32) -> [Part; 2] {
    let (_, name_color) = look.colors();
    let [gem_wide, name_wide] = look.logo.sizes().map(|size| size.x * scale);
    match look.logo {
        Logo::ThreeD | Logo::Image | Logo::PixelArt => {
            let gem = gem(ui, look.logo, seconds, gem_wide);
            let name = if look.logo == Logo::PixelArt {
                Part::Picture(Some(pixel_name(ui, name_color)), Color32::WHITE)
            } else {
                // This one is white and takes any color.
                let [r, g, b] = name_color;
                let name = texture(ui, "wordmark", name_wide, wordmark);
                Part::Picture(name, Color32::from_rgb(r, g, b))
            };
            [Part::Picture(Some(gem), Color32::WHITE), name]
        }
        Logo::Ascii => {
            let there = ascii::there(seconds);
            let gem = ascii::gem(look.logo.turned(seconds), there);
            let tones = ascii::tones(look.is_light());
            let text = ascii::name(there);
            let name = ascii::Written {
                colors: "0".repeat(text.len()),
                text,
            };
            [
                Part::Letters(letters(ui, &gem, ascii::GEM_LETTERS * scale, &tones)),
                Part::Letters(letters(
                    ui,
                    &name,
                    ascii::NAME_LETTERS * scale,
                    &[name_color],
                )),
            ]
        }
    }
}

/// How many seconds of the start screen have passed: it plays while the mouse is over it.
fn moment(ui: &Ui, is_pointed_at: bool) -> f32 {
    let id = egui::Id::unique("start screen plays since");
    if !is_pointed_at {
        ui.data_mut(|data| data.remove::<f64>(id));
        return STILL;
    }
    let now = ui.input(|input| input.time);
    let since = ui.data_mut(|data| *data.get_temp_mut_or(id, now));
    ui.ctx().request_repaint_after_secs(STEP);
    (((now - since) as f32) / STEP).floor() * STEP
}

/// The same as the game shows, only smaller.
fn preview(ui: &mut Ui, look: &MadeWith, project: &Project) -> Rect {
    let width = ui.available_width();
    let (area, response) = ui.allocate_exact_size(vec2(width, width / WIDE), Sense::hover());
    let response = response.on_hover_text(HINT);
    let painter = ui.painter_at(area);
    let [r, g, b] = look.background;
    painter.rect_filled(area, 6.0, Color32::from_rgb(r, g, b));
    let scale = area.height() / UNITS;
    let own = !look.image.is_empty();
    let light = || {
        let light = made_with::glow(256, own);
        image::RgbaImage::from_raw(light.width, light.height, light.rgba)
    };
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let name = if own { "white light" } else { "light" };
    if let Some(light) = texture(ui, name, made_with::GLOW * scale, light) {
        let place = Rect::from_center_size(area.center(), vec2(1.0, 1.0) * made_with::GLOW * scale);
        painter.image(light.id(), place, whole, Color32::WHITE);
    }
    let parts: Vec<(Part, Vec2)> = if own {
        let read = || {
            let bytes = project.read(&look.image).ok()?;
            Some(image::load_from_memory(&bytes).ok()?.to_rgba8())
        };
        let picture = texture(ui, &look.image, made_with::IMAGE * scale, read);
        let size = picture.as_ref().map_or(Vec2::ZERO, |picture| {
            let [width, height] = picture.resolution();
            made_with::fitted(width as u32, height as u32)
        });
        vec![(Part::Picture(picture, Color32::WHITE), size)]
    } else {
        let seconds = moment(ui, response.hovered());
        let parts = logo(ui, look, seconds, scale).into_iter();
        parts.zip(look.logo.sizes()).collect()
    };
    let ([r, g, b], _) = look.colors();
    let font = match !own && look.logo.is_old_school() {
        true => FontId::monospace(made_with::TEXT * scale),
        false => FontId::proportional(made_with::TEXT * scale),
    };
    let text = painter.layout_no_wrap(look.text.clone(), font, Color32::from_rgb(r, g, b));
    // In pixel art it is a picture as well.
    let drawn = match own {
        true => None,
        false => pixel_text(ui, look),
    };
    let text_size = drawn.as_ref().map_or(text.size(), |drawn| {
        let size = drawn.resolution_vec2();
        size * made_with::pixels::small_pixel(size.x as u32) * scale
    });
    let gap = made_with::GAP * scale;
    let mut height: f32 = parts.iter().map(|(_, size)| size.y * scale).sum();
    height += gap * (parts.len() - 1) as f32;
    let has_text = !look.text.is_empty();
    if has_text {
        height += text_size.y + gap;
    }
    let mut top = area.center().y - height * 0.5;
    if has_text {
        let place = Align2::CENTER_TOP.anchor_size(pos2(area.center().x, top), text_size);
        match drawn {
            Some(drawn) => {
                painter.image(drawn.id(), place, whole, Color32::WHITE);
            }
            None => painter.galley(place.min, text, WEAK),
        }
        top += text_size.y + gap;
    }
    for (part, size) in parts {
        let size = vec2(size.x, size.y) * scale;
        let place = Rect::from_min_size(pos2(area.center().x - size.x * 0.5, top), size);
        match part {
            Part::Picture(Some(picture), color) => {
                painter.image(picture.id(), place, whole, color);
            }
            Part::Picture(None, _) => {}
            Part::Letters(letters) => {
                painter.galley(place.min, letters, WEAK);
            }
        }
        top += size.y + gap;
    }
    area
}
