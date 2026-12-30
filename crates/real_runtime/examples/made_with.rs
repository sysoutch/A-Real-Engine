//! Pictures of what a game shows before its first scene:
//! `cargo run -p real_runtime --example made_with -- <picture folder> [project folder] [logo]`.
//! Without the name of a logo (`Image`, `ThreeD`, `PixelArt`, `Ascii`) it takes all of them, each on a dark and a light background.

use std::path::Path;

use real_engine::prelude::*;
use real_engine::render::Renderer;
use real_runtime::made_with::{play_with, Logo, MadeWith};

const STEP: f32 = 1.0 / 30.0;
const SIZES: [(u32, u32); 4] = [(1280, 720), (390, 844), (844, 390), (2560, 1440)];
const LIGHT: [u8; 3] = [236, 232, 220];
/// When there is a picture, in seconds: it appears, stays, and goes away over
/// the first scene.
const TIMES: [f32; 4] = [0.2, 1.0, 2.15, 2.35];

fn main() {
    let mut words = std::env::args().skip(1);
    let folder = words.next().expect("no folder for the pictures");
    let project = words.next().unwrap_or("games/coin_rush".into());
    std::fs::create_dir_all(&folder).expect("could not make the folder");
    let wanted = words.next();
    for logo in Logo::ALL {
        let name = format!("{logo:?}");
        if wanted.as_ref().is_some_and(|wanted| *wanted != name) {
            continue;
        }
        let look = MadeWith {
            logo,
            ..MadeWith::default()
        };
        for size in SIZES {
            pictures(&project, &look, size, &TIMES, &format!("{folder}/{name}"));
        }
        let light = MadeWith {
            background: LIGHT,
            ..look
        };
        let name = format!("{folder}/{name}-light");
        pictures(&project, &light, SIZES[0], &[1.6], &name);
    }
}

fn pictures(project: &str, look: &MadeWith, size: (u32, u32), times: &[f32], start: &str) {
    let (width, height) = size;
    let mut app = play_with(Path::new(project), look).expect("a project");
    let mut renderer = pollster::block_on(Renderer::headless(false)).expect("no graphics");
    {
        let mut window = app.world.resource_mut::<WindowState>();
        (window.width, window.height) = size;
    }
    let mut seconds = 0.0;
    for at in times {
        while seconds < *at {
            app.tick(STEP);
            seconds += STEP;
        }
        let picture = renderer.capture(&mut app.world, width, height);
        let picture = picture.expect("could not draw");
        let name = format!("{start}-{width}x{height}-{at}.png");
        let picture = image::RgbaImage::from_raw(picture.width, picture.height, picture.rgba);
        picture
            .expect("complete")
            .save(name)
            .expect("could not save");
    }
}
