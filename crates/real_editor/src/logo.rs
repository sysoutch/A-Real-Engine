//! The logo: a cut gem of nine faces whose colors all come from one hue, as on
//! the website. A click on it opens a small menu with other colors, and shows it
//! as a picture or in letters.

use egui::{pos2, vec2, Align2, Color32, CursorIcon, FontId, Pos2, Rect, Response, Sense};
use egui::{Shape, Stroke, Ui, Vec2};
use serde::{Deserialize, Serialize};

use crate::icons;
use crate::theme::*;
use crate::widgets::{self, Tool};

pub const GOLD: u16 = 44;
const COLORS: [(u16, &str); 8] = [
    (GOLD, "Gold"),
    (355, "Red"),
    (22, "Orange"),
    (140, "Green"),
    (176, "Teal"),
    (212, "Blue"),
    (265, "Purple"),
    (322, "Pink"),
];
const MENU: f32 = 240.0;

/// How the user wants the logo. Kept in the settings of this computer.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// 0 to 359.
    pub hue: u16,
    pub letters: bool,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            hue: GOLD,
            letters: false,
        }
    }
}

struct Face {
    /// In a square of 64 by 64, before the gem is tilted.
    points: [[f32; 2]; 3],
    saturation: f32,
    lightness: f32,
    /// How far the hue turns towards the shade.
    turn: f32,
}

const fn face(points: [[f32; 2]; 3], saturation: f32, lightness: f32, turn: f32) -> Face {
    Face {
        points,
        saturation,
        lightness,
        turn,
    }
}

/// The same as in `website/tools/update.mjs`.
const FACES: [Face; 9] = [
    face([[6., 26.], [20., 10.], [22., 26.]], 0.92, 0.68, 0.0),
    face([[20., 10.], [44., 10.], [32., 26.]], 0.95, 0.84, 0.0),
    face([[20., 10.], [32., 26.], [22., 26.]], 0.88, 0.56, 0.0),
    face([[44., 10.], [42., 26.], [32., 26.]], 0.88, 0.56, 0.0),
    face([[44., 10.], [58., 26.], [42., 26.]], 0.82, 0.45, 6.0),
    face([[6., 26.], [22., 26.], [32., 58.]], 0.88, 0.56, 0.0),
    face([[22., 26.], [32., 26.], [32., 58.]], 0.92, 0.68, 0.0),
    face([[32., 26.], [42., 26.], [32., 58.]], 0.82, 0.45, 6.0),
    face([[42., 26.], [58., 26.], [32., 58.]], 0.78, 0.34, 12.0),
];

/// The gem in letters, made by the ASCII tool of URage Now, and the face that
/// each letter lies on.
const SMALL: [[&str; 2]; 4] = [
    [" *%#S+: ", " 211144 "],
    ["%%%S*;;,", "00267888"],
    [":+?%+:. ", "5556788 "],
    ["   +*.  ", "   578  "],
];
const LARGE: [[&str; 2]; 12] = [
    ["           xO0XXxc       ", "           1111144       "],
    ["    d0NMMMMMMMM0kxxoc    ", "    01111111111334444    "],
    ["   kN00XMMMMMM0Okddxxdl  ", "   00021111111333444444  "],
    ["  OXXXOkOKWMM0OOOdddoooo:", "  00002222111333344444888"],
    [" 0NXXXKOOO0X0xxxxllllll: ", " 00000022222777778888888 "],
    ["0X0000O0XXXXOddddlllll:  ", "00055555666667777888888  "],
    [" dOOOOOO0XXXKxdxollll:   ", " 555555556666777788888   "],
    ["   okOOOOOKXXOdxolll:    ", "   555555566677788888    "],
    ["      dO0OOKXKddlll:     ", "      55555666778888     "],
    ["        okOOKXkdll,      ", "        55556677888      "],
    ["           dOK0dl,       ", "           5566788       "],
    ["             o0x,        ", "             5678        "],
];
/// How wide a letter is next to its height.
const LETTER: f32 = 0.5;

fn color(hue: f32, saturation: f32, lightness: f32) -> Color32 {
    let most = saturation * lightness.min(1.0 - lightness);
    let part = |offset: f32| {
        let at = (offset + hue.rem_euclid(360.0) / 30.0) % 12.0;
        let value = lightness - most * (at - 3.0).min(9.0 - at).clamp(-1.0, 1.0);
        (value * 255.0).round() as u8
    };
    Color32::from_rgb(part(0.0), part(8.0), part(4.0))
}

fn draw_picture(ui: &Ui, area: Rect, hue: u16) {
    let scale = area.width().min(area.height()) / 64.0;
    let (sin, cos) = (-12f32).to_radians().sin_cos();
    let place = |[x, y]: [f32; 2]| -> Pos2 {
        let (x, y) = (x - 32.0, y - 34.0);
        area.center() + vec2(x * cos - y * sin, 2.0 + x * sin + y * cos) * scale
    };
    for face in &FACES {
        let color = color(hue as f32 - face.turn, face.saturation, face.lightness);
        // The thin line in the same color closes the hairlines between faces.
        let line = Stroke::new(0.6 * scale.max(1.0), color);
        let points = face.points.map(place).to_vec();
        ui.painter().add(Shape::convex_polygon(points, color, line));
    }
}

fn draw_letters(ui: &Ui, area: Rect, hue: u16, rows: &[[&str; 2]]) {
    let columns = rows[0][0].len() as f32;
    let high = rows.len() as f32;
    let row = (area.height() / high).min(area.width() / (columns * LETTER));
    let start = area.center() - vec2(columns * LETTER, high) * row * 0.5;
    let font = FontId::monospace(row * 0.86);
    for (y, [letters, faces]) in rows.iter().enumerate() {
        for (x, (letter, face)) in letters.chars().zip(faces.chars()).enumerate() {
            let Some(face) = face.to_digit(10).map(|face| &FACES[face as usize]) else {
                continue;
            };
            // Thin letters look darker than faces.
            let light = (face.lightness * 1.25).min(0.9);
            let color = color(hue as f32 - face.turn, face.saturation, light);
            let at = start + vec2((x as f32 + 0.5) * LETTER, y as f32 + 0.5) * row;
            let font = font.clone();
            ui.painter()
                .text(at, Align2::CENTER_CENTER, letter, font, color);
        }
    }
}

/// Draws the logo as the user wants it.
pub fn draw(ui: &Ui, area: Rect, look: Look) {
    if look.letters {
        ui.painter().rect_filled(area, area.width() * 0.16, INPUT);
        draw_letters(ui, area.shrink(area.width() * 0.05), look.hue, &SMALL);
    } else {
        draw_picture(ui, area, look.hue);
    }
}

/// The logo in `area`. A click on it opens the menu that changes it. `spots`
/// remembers where things are, for tests and pictures.
pub fn button(ui: &mut Ui, area: Rect, look: &mut Look, spots: &mut Vec<(String, Rect)>) {
    let id = ui.scope_id().with("logo");
    let response = ui
        .interact(area, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let over = ui
        .ctx()
        .animate_bool(id, response.hovered() || response.has_focus());
    draw(ui, area.expand(area.width() * 0.04 * over), *look);
    if response.has_focus() {
        let line = Stroke::new(2.0, ACCENT_FILL_HOVER);
        let kind = egui::StrokeKind::Outside;
        ui.painter().rect_stroke(area, CORNER, line, kind);
    }
    spots.push(("logo".into(), area));
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    let response = if open {
        response
    } else {
        response.on_hover_text("Change the logo")
    };
    egui::Popup::from_toggle_button_response(&response)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| menu(ui, look, spots));
}

fn menu(ui: &mut Ui, look: &mut Look, spots: &mut Vec<(String, Rect)>) {
    ui.set_width(MENU);
    ui.spacing_mut().item_spacing = vec2(6.0, 10.0);
    let (stage, _) = ui.allocate_exact_size(vec2(MENU, 160.0), Sense::hover());
    ui.painter().rect_filled(stage, CORNER, INPUT);
    match look.letters {
        true => draw_letters(ui, stage.shrink(10.0), look.hue, &LARGE),
        false => draw_picture(ui, stage.shrink(10.0), look.hue),
    }

    widgets::group(ui, |ui| {
        let half = (MENU - 6.0) * 0.5;
        for (icon, name, letters) in [
            (icons::IMAGE, "Image", false),
            (icons::TEXT_AA, "ASCII", true),
        ] {
            let kind = Tool::new(icon, "").text(name).wide(half);
            let kind = kind.on(look.letters == letters).show(ui);
            spots.push((format!("logo {name}"), kind.rect));
            if kind.clicked() {
                look.letters = letters;
            }
        }
    });

    egui::Grid::new("logo colors")
        .spacing(vec2(6.0, 6.0))
        .show(ui, |ui| {
            for (index, (hue, name)) in COLORS.into_iter().enumerate() {
                let size = vec2((MENU - 18.0) / 4.0, 42.0);
                let (area, response) = ui.allocate_exact_size(size, Sense::click());
                let chosen = look.hue == hue;
                if chosen || response.hovered() || response.has_focus() {
                    ui.painter().rect_filled(area, CORNER, INPUT);
                }
                if chosen || response.has_focus() {
                    let line = if chosen { TEXT } else { ACCENT_FILL_HOVER };
                    let kind = egui::StrokeKind::Inside;
                    let line = Stroke::new(2.0, line);
                    ui.painter().rect_stroke(area, CORNER, line, kind);
                }
                let gem = Rect::from_center_size(area.center(), Vec2::splat(30.0));
                draw(ui, gem, Look { hue, ..*look });
                spots.push((format!("logo {name}"), area));
                let response = response.on_hover_cursor(CursorIcon::PointingHand);
                if response.on_hover_text(name).clicked() {
                    look.hue = hue;
                }
                if index % 4 == 3 {
                    ui.end_row();
                }
            }
        });

    ui.label(egui::RichText::new("Any color").size(BODY).color(WEAK));
    let slider = hue_slider(ui, &mut look.hue);
    spots.push(("logo hue".into(), slider.rect));
    ui.add_space(2.0);
}

/// All hues side by side, with a round handle on the chosen one.
fn hue_slider(ui: &mut Ui, hue: &mut u16) -> Response {
    let (area, response) = ui.allocate_exact_size(vec2(MENU, 22.0), Sense::click_and_drag());
    let radius = area.height() * 0.5;
    let (left, right) = (area.left() + radius, area.right() - radius);
    if let Some(at) = response.interact_pointer_pos() {
        let share = ((at.x - left) / (right - left)).clamp(0.0, 1.0);
        *hue = (share * 359.0).round() as u16;
    }
    if response.has_focus() {
        // The arrows turn the color instead of going to the next thing.
        let keys = egui::EventFilter {
            horizontal_arrows: true,
            ..Default::default()
        };
        ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, keys));
        let steps = ui.input(|input| {
            input.num_presses(egui::Key::ArrowRight) as i32
                - input.num_presses(egui::Key::ArrowLeft) as i32
        });
        *hue = (*hue as i32 + steps * 3).rem_euclid(360) as u16;
    }
    let shade = |hue: f32| color(hue, 0.85, 0.6);
    let painter = ui.painter();
    painter.circle_filled(pos2(left, area.center().y), radius, shade(0.0));
    painter.circle_filled(pos2(right, area.center().y), radius, shade(359.0));
    let mut band = egui::Mesh::default();
    const STEPS: u32 = 36;
    for step in 0..=STEPS {
        let share = step as f32 / STEPS as f32;
        let x = egui::lerp(left..=right, share);
        band.colored_vertex(pos2(x, area.top()), shade(share * 359.0));
        band.colored_vertex(pos2(x, area.bottom()), shade(share * 359.0));
        if step > 0 {
            let last = step * 2;
            band.add_triangle(last - 2, last - 1, last);
            band.add_triangle(last - 1, last, last + 1);
        }
    }
    painter.add(band);
    let x = egui::lerp(left..=right, *hue as f32 / 359.0);
    let handle = pos2(x, area.center().y);
    let line = match response.has_focus() {
        true => ACCENT_FILL_HOVER,
        false => Color32::WHITE,
    };
    painter.circle(
        handle,
        radius - 1.0,
        color(*hue as f32, 0.88, 0.56),
        Stroke::new(3.0, line),
    );
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// Gives a picture of the golden gem another color.
pub fn dye(picture: &mut image::RgbaImage, hue: u16) {
    if hue == GOLD {
        return;
    }
    for pixel in picture.pixels_mut() {
        let [red, green, blue, _] = pixel.0.map(|part| part as f32 / 255.0);
        let (most, least) = (red.max(green).max(blue), red.min(green).min(blue));
        let (range, light) = (most - least, (most + least) * 0.5);
        if range <= 0.0 {
            continue;
        }
        let saturation = range / (1.0 - (2.0 * light - 1.0).abs()).max(0.001);
        let own = 60.0
            * if most == red {
                (green - blue) / range
            } else if most == green {
                (blue - red) / range + 2.0
            } else {
                (red - green) / range + 4.0
            };
        let new = color(own + hue as f32 - GOLD as f32, saturation.min(1.0), light);
        pixel.0[..3].copy_from_slice(&[new.r(), new.g(), new.b()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_those_of_the_website() {
        // hsl(44 88% 56%) and hsl(212 92% 68%), as browsers draw them.
        assert_eq!(color(44.0, 0.88, 0.56), Color32::from_rgb(242, 189, 44));
        assert_eq!(color(212.0, 0.92, 0.68), Color32::from_rgb(98, 168, 248));
        assert_eq!(color(-6.0, 0.82, 0.45), color(354.0, 0.82, 0.45));
        for [letters, faces] in SMALL.iter().chain(&LARGE) {
            assert_eq!(letters.len(), faces.len());
        }
    }

    #[test]
    fn a_dyed_picture_keeps_its_shape() {
        let gold = crate::hub::logo_picture(32);
        let mut blue = gold.clone();
        dye(&mut blue, 212);
        let mut same = gold.clone();
        dye(&mut same, GOLD);
        assert_eq!(same, gold);
        assert!(gold
            .pixels()
            .zip(blue.pixels())
            .all(|(a, b)| a.0[3] == b.0[3]));
        let middle = blue.get_pixel(14, 16).0;
        assert!(middle[2] > middle[0], "{middle:?} is not blue");
    }
}
