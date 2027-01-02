//! The pictures that were made from 3D models, see
//! `crates/real_demos/tools/platformer_pictures.py`. Each one has a version in
//! pixel art, and most have a normal map for the lights.

use real_engine::prelude::*;

use super::art::PIXELS;

struct Files {
    name: &'static str,
    color: &'static [u8],
    alpha: &'static [u8],
    pixels: &'static [u8],
    normals: Option<&'static [u8]>,
}

macro_rules! file {
    ($name:literal, $ending:literal) => {
        include_bytes!(concat!("pictures/", $name, $ending))
    };
}

macro_rules! files {
    ($($name:literal)*; $($far:literal)*) => {
        &[
            $(Files {
                name: $name,
                color: file!($name, ".jpg"),
                alpha: file!($name, "_alpha.png"),
                pixels: file!($name, "_pixel.png"),
                normals: Some(file!($name, "_normal.jpg")),
            },)*
            $(Files {
                name: $far,
                color: file!($far, ".jpg"),
                alpha: file!($far, "_alpha.png"),
                pixels: file!($far, "_pixel.png"),
                normals: None,
            },)*
        ]
    };
}

const FILES: &[Files] = files![
    "hut" "palm" "palm_back" "tree" "ruin" "ruin_back" "leafy" "pine" "rock" "bush" "barrel"
    "chest" "brazier" "crate" "spikes" "raft" "crab" "hero" "coin" "flag"
    "ground_0" "ground_1" "ground_2" "ground_3" "ground_4"
    "ground_5" "ground_6" "ground_7" "ground_8" "ground_9"
    "front_0" "front_1" "front_2" "front_3" "front_4"
    "front_5" "front_6" "front_7" "front_8" "front_9";
    "mountains" "hills" "meadow" "canopy" "fern"
];

/// Where the pieces of ground belong: name, left, bottom, right and top.
const PIECES: &str = include_str!("pictures/pieces.txt");

pub fn pieces() -> impl Iterator<Item = (&'static str, [f32; 4])> {
    PIECES.lines().map(|line| {
        let mut parts = line.split(' ');
        let name = parts.next().unwrap_or_default();
        let mut side = || parts.next().and_then(|side| side.parse().ok());
        let place = [(); 4].map(|()| side().expect("a piece of ground has no place"));
        (name, place)
    })
}

#[derive(Clone, Copy)]
pub struct Picture {
    pub image: Handle<Image>,
    /// In meters.
    pub size: Vec2,
}

impl Picture {
    pub fn sprite(&self) -> Sprite {
        // Pictures repeat, so right at an edge the other one would show.
        let edge = Vec2::splat(0.08) / (self.size * PIXELS as f32);
        Sprite {
            image: Some(self.image),
            size: self.size,
            region: Vec4::new(edge.x, edge.y, 1.0 - edge.x, 1.0 - edge.y),
            ..Default::default()
        }
    }

    /// One of `count` pictures side by side.
    pub fn frame(&self, count: u32) -> Sprite {
        Sprite {
            size: Vec2::new(self.size.x / count as f32, self.size.y),
            region: super::art::cell(0, count),
            ..self.sprite()
        }
    }
}

/// All pictures by name.
#[derive(Resource, Default)]
pub struct Pictures(std::collections::HashMap<&'static str, Picture>);

impl Pictures {
    pub fn get(&self, name: &str) -> Picture {
        *self.0.get(name).expect("there is no picture of this name")
    }
}

/// Adds an image and its version in pixel art, which is [`PIXELS`] to the meter.
pub fn add_pair(world: &mut World, [full, pixels]: [Image; 2]) -> Picture {
    let size = Vec2::new(pixels.width as f32, pixels.height as f32) / PIXELS as f32;
    let mut images = world.resource_mut::<Assets<Image>>();
    let (image, pixels) = (images.add(full), images.add(pixels));
    let mut pairs = world.resource_mut::<PixelImages>();
    pairs.insert(image, pixels);
    Picture { image, size }
}

pub fn load(world: &mut World) -> Pictures {
    let read = |bytes| Image::from_bytes(bytes).expect("a picture of the game is damaged");
    let mut pictures = Pictures::default();
    for files in FILES {
        let mut full = read(files.color);
        let alpha = read(files.alpha);
        let both = full
            .rgba
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(alpha.rgba.as_chunks::<4>().0);
        for (pixel, alpha) in both {
            pixel[3] = alpha[0];
        }
        let mut pixels = read(files.pixels);
        pixels.nearest = true;
        let size = (pixels.width, pixels.height);
        let picture = add_pair(world, [full, pixels]);
        if let Some(normals) = files.normals {
            let normals = read(normals);
            let mut coarse = smaller(&normals, size);
            coarse.nearest = true;
            let mut images = world.resource_mut::<Assets<Image>>();
            let (normals, coarse) = (images.add(normals), images.add(coarse));
            let pixels = world.resource::<PixelImages>().get(picture.image);
            let mut known = world.resource_mut::<NormalImages>();
            known.insert(picture.image, normals);
            if let Some(pixels) = pixels {
                known.insert(pixels, coarse);
            }
        }
        pictures.0.insert(files.name, picture);
    }
    pictures
}

/// The middles of what each new pixel covers. Good enough for normal maps.
fn smaller(image: &Image, (width, height): (u32, u32)) -> Image {
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let from = (
                ((x * 2 + 1) * image.width / (width * 2)).min(image.width - 1),
                ((y * 2 + 1) * image.height / (height * 2)).min(image.height - 1),
            );
            let at = ((from.1 * image.width + from.0) * 4) as usize;
            rgba.extend_from_slice(&image.rgba[at..at + 4]);
        }
    }
    Image {
        width,
        height,
        rgba,
        nearest: false,
    }
}
