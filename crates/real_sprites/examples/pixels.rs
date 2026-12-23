//! Turns a picture into pixel art:
//!
//! `cargo run -p real_sprites --example pixels -- hut.png hut_pixel.png 64x74`
//!
//! After the size may follow how many colors it gets, `plain` for no dark line
//! around it, and how much brighter it becomes, such as `0.07`.

use real_sprites::{pixels::pixel_art, PixelArt};

const HELP: &str = "pixels <picture> <result> <width>x<height> [colors] [plain] [brightness]";

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [picture, result, size, more @ ..] = arguments.as_slice() else {
        panic!("{HELP}");
    };
    let (width, height) = size.split_once('x').expect(HELP);
    let size = (width.parse().expect(HELP), height.parse().expect(HELP));
    let mut art = PixelArt::default();
    for part in more {
        match (part.as_str(), part.parse::<u32>()) {
            ("plain", _) => art.outline = false,
            (_, Ok(colors)) => art.colors = colors,
            _ => art.brightness = part.parse().expect(HELP),
        }
    }
    let picture = image::open(picture).expect("cannot read the picture");
    let made = pixel_art(&picture.to_rgba8(), size, &art);
    made.save(result).expect("could not save the picture");
}
