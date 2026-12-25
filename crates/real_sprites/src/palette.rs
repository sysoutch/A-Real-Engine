//! The colors that pixel art may use: chosen by the engine, ready-made, or from
//! a file of the project.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::pixels::choose_colors;

pub type Color = [u8; 3];

/// Where the palettes of a project are, one `.hex` file for each.
pub const PALETTES: &str = "palettes/";
pub const PALETTE_END: &str = ".hex";
const FEWEST: usize = 2;
const MOST: usize = 256;
/// A photo has thousands of colors. This many of them stand for it.
const FROM_PHOTOS: usize = 32;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Palette {
    /// The colors that stand best for the pictures, as many as there may be.
    #[default]
    Automatic,
    /// One of [`READY`], by its name.
    Ready(String),
    /// A file of the project, such as "palettes/my game.hex".
    File(String),
}

/// The palettes that come with the engine. The first four are the plain
/// numbers of well-known computers and palettes that everybody may use:
/// PICO-8's is in the public domain, DawnBringer gave his to everyone, and the
/// other two are what the machines show. The rest was made for this engine.
pub const READY: [(&str, &str); 9] = [
    (
        "PICO-8",
        "000000 1d2b53 7e2553 008751 ab5236 5f574f c2c3c7 fff1e8 \
         ff004d ffa300 ffec27 00e436 29adff 83769c ff77a8 ffccaa",
    ),
    (
        "DawnBringer 16",
        "140c1c 442434 30346d 4e4a4e 854c30 346524 d04648 757161 \
         597dce d27d2c 8595a1 6daa2c d2aa99 6dc2ca dad45e deeed6",
    ),
    (
        "Commodore 64",
        "000000 ffffff 68372b 70a4b2 6f3d86 588d43 352879 b8c76f \
         6f4f25 433900 9a6759 444444 6c6c6c 9ad284 6c5eb5 959595",
    ),
    ("Game Boy", "0f380f 306230 8bac0f 9bbc0f"),
    (
        "Meadow",
        "16141f 2e2c3d 4d4d61 777a8a a7abb3 d9dbd8 fbf7ea 2b1a1c \
         4d2d26 78492f a87242 d3a468 f0d59e 5c1a2a 97293a d1493f \
         ee7d49 f9b152 fbe078 173029 23553a 3b803e 71ab45 b4d366 \
         16304f 23598a 3b8fc0 7bcbdf c6eef0 3f2558 7a3f87 c06fa4",
    ),
    (
        "Autumn",
        "1d1520 3b2430 5e3436 8a4636 b8623a dd8b47 f0bb68 f7e3a8 \
         2c3a33 4f5e3c 7f8447 b3ac62 3d4a5c 6b7d8b a5b1ad e4ddcb",
    ),
    (
        "Night",
        "0a0d1f 161b3a 26305c 3b4d85 5478ab 84adc9 bfdde0 f4f3dc \
         2c1a40 54285c 8c3d6b cf6a6c f2a96f",
    ),
    ("Four grays", "17171c 5c5d66 a4a6a8 f1f0ea"),
    ("Black and white", "14131a f2efe4"),
];

/// The colors of a ready-made palette.
pub fn ready_made(name: &str) -> Option<Vec<Color>> {
    let (_, colors) = READY.iter().find(|(known, _)| *known == name)?;
    colors.split_whitespace().map(color).collect()
}

/// `d1493f`, also with a # or with how solid it is in front of it.
fn color(text: &str) -> Option<Color> {
    let text = text.trim().trim_start_matches('#');
    if !text.is_ascii() || !matches!(text.len(), 6 | 8) {
        return None;
    }
    let number = u32::from_str_radix(text, 16).ok()?;
    let [_, red, green, blue] = number.to_be_bytes();
    Some([red, green, blue])
}

/// Reads the colors of a `.hex` or `.txt` file with one color in each line, of a
/// `.gpl` file from GIMP, of a `.pal` file, or of a picture.
pub fn read_palette(bytes: &[u8]) -> Result<Vec<Color>, String> {
    let mut colors = match image::guess_format(bytes) {
        Ok(_) => of_picture(bytes)?,
        Err(_) => {
            let text = std::str::from_utf8(bytes)
                .map_err(|_| "This is neither a picture nor a list of colors.")?;
            of_text(text)
        }
    };
    let mut known = Vec::new();
    colors.retain(|color| {
        let is_new = !known.contains(color);
        if is_new {
            known.push(*color);
        }
        is_new
    });
    match colors.len() {
        0 => Err("There are no colors in this file.".into()),
        count if count < FEWEST => Err("A palette needs at least two colors.".into()),
        count if count > MOST => Err(format!(
            "These are {count} colors. A palette can have up to {MOST}."
        )),
        _ => Ok(colors),
    }
}

fn of_text(text: &str) -> Vec<Color> {
    let first = text.trim_start_matches('\u{feff}').trim_start();
    let is_numbers = first.starts_with("GIMP Palette") || first.starts_with("JASC-PAL");
    let lines = first.lines().map(str::trim);
    if is_numbers {
        let numbers = |line: &str| {
            let mut parts = line.split_whitespace().map(|part| part.parse::<u8>().ok());
            Some([parts.next()??, parts.next()??, parts.next()??])
        };
        return lines.filter_map(numbers).collect();
    }
    // Paint.NET writes notes behind a semicolon.
    let lines = lines.map(|line| line.split(';').next().unwrap_or_default());
    lines
        .flat_map(|line| line.split([',', ' ', '\t']))
        .filter_map(color)
        .collect()
}

fn of_picture(bytes: &[u8]) -> Result<Vec<Color>, String> {
    let picture = image::load_from_memory(bytes).map_err(|error| error.to_string())?;
    let mut used = BTreeMap::new();
    let mut in_order = Vec::new();
    for pixel in picture.to_rgba8().pixels() {
        let [red, green, blue, alpha] = pixel.0;
        if alpha < 128 {
            continue;
        }
        let color = [red, green, blue];
        let count = used.entry(color).or_insert(0u32);
        if *count == 0 && in_order.len() <= MOST {
            in_order.push(color);
        }
        *count += 1;
    }
    if used.len() <= MOST {
        return Ok(in_order);
    }
    let chosen = choose_colors(&used, FROM_PHOTOS);
    let whole = |color: [f32; 3]| color.map(|part| part.round() as u8);
    Ok(chosen.into_iter().map(whole).collect())
}

/// What is in the `.hex` file of a palette.
pub fn palette_text(colors: &[Color]) -> String {
    let line = |[red, green, blue]: &Color| format!("{red:02x}{green:02x}{blue:02x}\n");
    colors.iter().map(line).collect()
}

/// A color as the eye sees it: how bright, and how far to red and to yellow.
/// Two of them are as far apart as they look. (Oklab, by Björn Ottosson.)
pub(crate) fn as_seen(color: [f32; 3]) -> [f32; 3] {
    let [red, green, blue] = color.map(|part| {
        let part = (part / 255.0).clamp(0.0, 1.0);
        match part <= 0.04045 {
            true => part / 12.92,
            false => ((part + 0.055) / 1.055).powf(2.4),
        }
    });
    let long = (0.412_221_46 * red + 0.536_332_55 * green + 0.051_445_995 * blue).cbrt();
    let middle = (0.211_903_5 * red + 0.680_699_5 * green + 0.107_396_96 * blue).cbrt();
    let short = (0.088_302_46 * red + 0.281_718_85 * green + 0.629_978_7 * blue).cbrt();
    [
        0.210_454_26 * long + 0.793_617_8 * middle - 0.004_072_047 * short,
        1.977_998_5 * long - 2.428_592_2 * middle + 0.450_593_7 * short,
        0.025_904_037 * long + 0.782_771_77 * middle - 0.808_675_77 * short,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palettes_are_read_from_all_kinds_of_files() {
        for (name, _) in READY {
            let colors = ready_made(name).unwrap();
            assert_eq!(read_palette(palette_text(&colors).as_bytes()), Ok(colors));
        }
        let two = Ok(vec![[255, 0, 16], [1, 2, 3]]);
        for text in [
            "ff0010\n010203\nff0010\n",
            "#FF0010, #010203",
            ";paint.net Palette File\nFFFF0010\nFF010203 ; dark",
            "GIMP Palette\nName: Mine\nColumns: 2\n#\n255 0 16 Red\n  1   2   3 Dark\n",
            "JASC-PAL\r\n0100\r\n2\r\n255 0 16\r\n1 2 3\r\n",
        ] {
            assert_eq!(read_palette(text.as_bytes()), two, "{text}");
        }
        assert!(read_palette(b"nothing here").is_err());
        assert!(read_palette(b"ff0000").is_err());

        let png = |picture: image::RgbaImage| {
            let mut bytes = std::io::Cursor::new(Vec::new());
            let format = image::ImageFormat::Png;
            picture.write_to(&mut bytes, format).unwrap();
            bytes.into_inner()
        };
        let strip = image::RgbaImage::from_fn(6, 1, |x, _| match x {
            0 | 1 => image::Rgba([255, 0, 16, 255]),
            2 | 3 => image::Rgba([1, 2, 3, 255]),
            _ => image::Rgba([9, 9, 9, 0]),
        });
        assert_eq!(read_palette(&png(strip)), two);
        let photo = |x: u32, y: u32| image::Rgba([x as u8 * 4, y as u8 * 4, 90, 255]);
        let photo = image::RgbaImage::from_fn(60, 60, photo);
        assert_eq!(read_palette(&png(photo)).unwrap().len(), FROM_PHOTOS);
    }

    #[test]
    fn colors_are_as_far_apart_as_they_look() {
        let [white, gray, black] = [255.0, 128.0, 0.0].map(|part| as_seen([part; 3]));
        assert!((white[0] - 1.0).abs() < 1e-3 && black[0].abs() < 1e-3);
        assert!((gray[0] - 0.6).abs() < 0.01 && gray[1].abs() < 1e-3);
    }
}
