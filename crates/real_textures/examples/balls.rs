//! Every kind of texture on a ball, one picture for each look:
//! `cargo run --release -p real_textures --example balls -- <folder> [kind]`.
//! With a kind, its images and its ball with everything that can lie on top.

use std::path::Path;
use std::time::Instant;

use image::{imageops, RgbaImage};
use real_textures::{ball, Ball, Cover, Drawn, Look, TextureKind, TextureRecipe};

const SIZE: u32 = 300;
/// Images of pixel art are this small here, so that one sees the pixels on small balls.
const PIXELS: u32 = 32;

fn show(drawn: &Drawn, look: Look, size: u32) -> RgbaImage {
    let how = Ball {
        size,
        relief: Ball::relief_of(look),
        ..Ball::default()
    };
    let picture = RgbaImage::from_raw(size, size, ball(drawn, &how)).expect("the size is right");
    let mut back = RgbaImage::from_pixel(size, size, image::Rgba([38, 40, 46, 255]));
    imageops::overlay(&mut back, &picture, 0, 0);
    back
}

fn sheet(pictures: &[RgbaImage], columns: u32) -> RgbaImage {
    let (wide, high) = pictures[0].dimensions();
    let rows = (pictures.len() as u32).div_ceil(columns);
    let mut all = RgbaImage::new(columns * wide, rows * high);
    for (index, picture) in pictures.iter().enumerate() {
        let (x, y) = (index as u32 % columns * wide, index as u32 / columns * high);
        imageops::replace(&mut all, picture, x as i64, y as i64);
    }
    all
}

fn main() {
    let mut args = std::env::args().skip(1);
    let folder = args.next().expect("a folder for the pictures");
    let folder = Path::new(&folder);
    std::fs::create_dir_all(folder).expect("the folder can be made");
    let save = |name: String, picture: RgbaImage| {
        picture
            .save(folder.join(name))
            .expect("a picture can be written")
    };
    if let Some(name) = args.next() {
        let kind = TextureKind::ALL
            .into_iter()
            .find(|kind| format!("{kind:?}") == name)
            .expect("a kind");
        for look in Look::ALL {
            let recipe = TextureRecipe::new(kind, look);
            let begun = Instant::now();
            let drawn = recipe.draw();
            println!("{look:?}: {:?}", begun.elapsed());
            let of = |bytes: &[u8]| {
                let picture = RgbaImage::from_raw(drawn.size, drawn.size, bytes.to_vec())
                    .expect("the size is right");
                imageops::resize(
                    &picture,
                    512,
                    512,
                    if look == Look::PixelArt {
                        imageops::Nearest
                    } else {
                        imageops::Triangle
                    },
                )
            };
            let images = [&drawn.color, &drawn.normal, &drawn.surface, &drawn.height];
            let mut images: Vec<_> = images.into_iter().map(|bytes| of(bytes)).collect();
            images.push(show(&drawn, look, 512));
            save(format!("{name}-{look:?}.png"), sheet(&images, 5));
        }
        let covers = Cover::ALL.map(|cover| {
            let recipe = TextureRecipe {
                cover,
                ..TextureRecipe::new(kind, Look::Realistic)
            };
            show(&recipe.small(512).draw(), Look::Realistic, SIZE)
        });
        return save(format!("{name}-covers.png"), sheet(&covers, 4));
    }
    for look in Look::ALL {
        let begun = Instant::now();
        let balls = TextureKind::ALL.map(|kind| {
            let mut recipe = TextureRecipe::new(kind, look).small(512);
            if look == Look::PixelArt {
                recipe.size = PIXELS;
            }
            show(&recipe.draw(), look, SIZE)
        });
        println!("{look:?}: {:?}", begun.elapsed());
        save(format!("{look:?}.png"), sheet(&balls, 6));
    }
}
