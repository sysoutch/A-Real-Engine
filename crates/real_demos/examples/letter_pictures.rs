//! Takes the pictures of the 3D models that `games/glyph_mine` turns into
//! letters: `cargo run -p real_demos --example letter_pictures -- <folder>`.
//! What happens with them is described in `games/glyph_mine/art/README.md`.

use real_engine::model::Model;
use real_engine::prelude::Vec3;
use real_props::{Figure, FigureKind, Prop, PropKind};
use real_sprites::{Looks, Show, Source, SpriteRecipe, Studio, Take};

/// Everything is seen from a little above, as the mine is.
const TILT: f32 = 28.0;
const PIXELS_PER_METER: u32 = 160;

const WALL: &str = "crates/real_demos/models/wall.glb";

/// What is in a picture. Names of files are for what is not made from numbers.
fn model(name: &str) -> Model {
    let prop = |kind| Prop::of(kind).model(false);
    let figure = |kind| Figure::of(kind);
    match name {
        "hero" => Figure::default().explorer().model(false),
        "ball" => figure(FigureKind::Chaser).part("Ball", false),
        "crab" => figure(FigureKind::Crab).model(false),
        "chest" => prop(PropKind::Chest),
        "open chest" => {
            let mut chest = Prop::of(PropKind::Chest);
            chest.open = 0.75;
            chest.filled = true;
            chest.model(false)
        }
        "crate" => prop(PropKind::Crate),
        "brazier" => prop(PropKind::Brazier),
        "torch" => prop(PropKind::Torch),
        "door" => prop(PropKind::Door),
        "spikes" => prop(PropKind::Spikes),
        "ruin" => prop(PropKind::Ruin),
        "drum" => prop(PropKind::Drum),
        file => {
            let bytes = std::fs::read(file).expect("start this in the repository's folder");
            Model::from_bytes(&bytes).expect("a sound model")
        }
    }
}

fn take(animation: &str, pictures: u32, from: f32, to: f32) -> Take {
    Take {
        animation: animation.into(),
        pictures,
        from,
        to,
        ..Default::default()
    }
}

/// Name, model, and what is different from the others.
fn recipes() -> Vec<(&'static str, SpriteRecipe)> {
    let recipe = |model: &str, height: f32, turn: f32| SpriteRecipe {
        model: model.into(),
        height,
        turn,
        tilt: TILT,
        shade: 0.75,
        looks: Looks::Smooth,
        pixels_per_meter: PIXELS_PER_METER,
        ..Default::default()
    };
    let hero = |turn: f32| SpriteRecipe {
        show: Show::Animations(vec![take("Idle", 2, 0.0, 1.0), take("Run", 6, 0.0, 1.0)]),
        ..recipe("hero", 1.9, turn)
    };
    vec![
        ("hero_front", hero(180.0)),
        ("hero_back", hero(0.0)),
        ("hero_side", hero(270.0)),
        (
            "hero_cheer",
            SpriteRecipe {
                show: Show::Animations(vec![take("Cheer", 8, 0.0, 1.0)]),
                ..recipe("hero", 1.9, 180.0)
            },
        ),
        ("crab", recipe("crab", 1.0, 180.0)),
        (
            "ball",
            SpriteRecipe {
                show: Show::Turn {
                    pictures: 8,
                    pictures_per_second: 8.0,
                },
                tint: Vec3::new(1.0, 0.8, 0.8),
                ..recipe("ball", 1.4, 180.0)
            },
        ),
        ("chest", recipe("chest", 0.9, 180.0)),
        ("chest_open", recipe("open chest", 1.35, 180.0)),
        ("crate", recipe("crate", 1.0, 180.0)),
        ("brazier", recipe("brazier", 1.3, 180.0)),
        ("torch", recipe("torch", 1.2, 180.0)),
        ("door", recipe("door", 2.0, 180.0)),
        ("spikes", recipe("spikes", 0.8, 180.0)),
        ("wall", recipe(WALL, 1.0, 0.0)),
        ("ruin", recipe("ruin", 2.0, 180.0)),
        ("drum", recipe("drum", 1.0, 180.0)),
    ]
}

fn main() {
    let folder = std::env::args().nth(1).expect("which folder?");
    std::fs::create_dir_all(&folder).expect("cannot make the folder");
    let mut studio = Studio::open().expect("no graphics card available");
    for (name, recipe) in recipes() {
        let model = model(&recipe.model).to_bytes().expect("a model");
        let pictures = studio
            .make(&recipe, &Source::model(&model), &mut |_, _| true)
            .expect("the pictures could not be made")
            .expect("nobody stopped it");
        let look = pictures.smooth.expect("it was asked for");
        let (columns, rows) = (pictures.columns, pictures.rows);
        // The number of pictures beside and above each other is in the name.
        let path = format!("{folder}/{name}.{columns}x{rows}.png");
        look.colors.save(&path).expect("could not save a picture");
        println!("{path}: {} pictures", pictures.count);
    }
}
