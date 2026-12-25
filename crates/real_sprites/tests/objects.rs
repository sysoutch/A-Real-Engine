//! Makes real pictures of prefabs, so it needs a graphics card and does nothing
//! without. Set `SPRITES_OUT` to a folder to look at them.
#![cfg(not(target_arch = "wasm32"))]

use std::path::Path;

use real_engine::glam::IVec2;
use real_runtime::Project;
use real_sprites::{
    parts_of, Directions, Dither, Palette, Pictures, Show, Source, SpriteRecipe, Studio, Take,
    AHEAD, WAITING,
};
use real_tiles::{Layer, TileMap, Turn};

fn entity(name: &str, more: &str) -> String {
    format!("(name: Some({name:?}), {more}),")
}

fn write(folder: &Path, name: &str, text: impl AsRef<[u8]>) {
    let file = folder.join(name);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

/// A project with a prefab for all kinds of objects.
fn project(folder: &Path) -> Project {
    let games = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/coin_rush");
    for model in ["hero", "crate", "chest"] {
        let name = format!("models/{model}.glb");
        write(folder, &name, std::fs::read(games.join(&name)).unwrap());
    }
    write(folder, "project.ron", "(name: \"Objects\")");
    write(
        folder,
        "materials/paint.material.ron",
        "(color: (0.05, 0.5, 0.12, 1), params: (0.0, 0.5, 0, 0))",
    );
    let prefab = |name: &str, entities: &[String]| {
        let text = format!("(version: 1, entities: [{}])", entities.concat());
        write(folder, &format!("prefabs/{name}.prefab.ron"), text);
    };
    let one = |name: &str, components: &str| {
        prefab(
            name,
            &[entity(name, &format!("components: {{{components}}}"))],
        );
    };
    one(
        "car",
        r#""Car": (kind: Pickup, stripes: Two), "RigidBody": ()"#,
    );
    one("plane", r#""Airplane": (kind: Biplane)"#);
    one("ship", r#""Ship": (length: 12, width: 4)"#);
    one("tree", r#""Plant": (kind: Leafy, height: 4, width: 3)"#);
    one(
        "painted",
        r#""Transform": (translation: (7, 3, 1), scale: (1, 2, 0.5)),
        "MeshRenderer": (mesh: "cube", material: "materials/paint.material.ron"),
        "PointLight": (intensity: 50)"#,
    );
    prefab(
        "stack",
        &[
            entity(
                "Crate",
                r#"prefab: Some("models/crate.glb"), components: {}"#,
            ),
            entity(
                "Chest",
                r#"parent: Some(0), prefab: Some("models/chest.glb"),
                components: {"Transform": (translation: (0.1, 1, 0), scale: (0.6, 0.6, 0.6))}"#,
            ),
            entity(
                "Little tree",
                r#"parent: Some(0), prefab: Some("prefabs/tree.prefab.ron"),
                components: {"Transform": (translation: (1.2, 0, 0), scale: (0.4, 0.4, 0.4))}"#,
            ),
        ],
    );
    prefab(
        "figure",
        &[
            entity("Figure", r#"components: {"CharacterController": ()}"#),
            entity(
                "Looks",
                r#"parent: Some(0), prefab: Some("models/hero.glb"),
                components: {"Transform": (rotation: (0, 1, 0, 0))}"#,
            ),
        ],
    );
    // A little island of tiles: a row of grass on two rows of bricks.
    let tiles = Path::new(env!("CARGO_MANIFEST_DIR")).join("../real_editor/templates/tiles");
    for name in ["meadow.png", "meadow_normal.png", "meadow.tileset.ron"] {
        let file = format!("tiles/{name}");
        write(folder, &file, std::fs::read(tiles.join(name)).unwrap());
    }
    let mut map = TileMap::new("tiles/meadow.tileset.ron", 1.0);
    let mut layer = Layer::new("ground", 0.0);
    for (x, y) in (0..5).flat_map(|x| (0..3).map(move |y| (x, y))) {
        let name = if y == 2 { "grass" } else { "brick" };
        layer.set(IVec2::new(x, y), map.cell(name, Turn::default()).unwrap());
    }
    map.layers.push(layer);
    write(folder, "maps/island.tilemap.ron", map.to_ron());
    one("island", r#""Tilemap": (map: "maps/island.tilemap.ron")"#);
    Project::load(folder).unwrap()
}

fn make(studio: &mut Studio, project: &Project, name: &str, recipe: &SpriteRecipe) -> Pictures {
    let started = std::time::Instant::now();
    let source = Source::read(project, recipe, None).unwrap();
    let made = studio.make(recipe, &source, &mut |_, _| true);
    let made = made.unwrap().expect("nobody stopped it");
    let (count, size) = (made.count, made.size);
    println!("{name}: {count} of {size} in {:?}", started.elapsed());
    if let Ok(folder) = std::env::var("SPRITES_OUT") {
        for (file, bytes) in made.files(name).unwrap() {
            std::fs::write(format!("{folder}/{file}"), bytes).unwrap();
        }
    }
    made
}

/// The part of a picture's height that is empty below what is shown.
fn below(made: &Pictures, index: u32) -> f32 {
    let look = made.smooth.as_ref().unwrap();
    let (width, height) = look.colors.dimensions();
    let (width, height) = (width / made.columns, height / made.rows);
    let (left, top) = (index % made.columns * width, index / made.columns * height);
    let is_empty =
        |y: &u32| (0..width).all(|x| look.colors.get_pixel(left + x, top + y).0[3] < 128);
    let empty = (0..height).rev().take_while(is_empty).count();
    assert!(empty < height as usize, "picture {index} is empty");
    empty as f32 / height as f32
}

#[test]
fn objects_become_pictures() {
    let mut studio = match Studio::open() {
        Ok(studio) => studio,
        Err(error) => return println!("skipped: {error}"),
    };
    let folder = std::env::temp_dir().join(format!("real_sprites_objects_{}", std::process::id()));
    let project = project(&folder);
    let recipe = |name: &str| SpriteRecipe {
        model: format!("prefabs/{name}.prefab.ron"),
        ..Default::default()
    };

    // Seen from the side, and a crate with what stands on it.
    let aside = |name: &str| SpriteRecipe {
        turn: 90.0,
        ..recipe(name)
    };
    for name in ["car", "plane", "ship", "tree", "painted", "stack"] {
        let made = make(&mut studio, &project, name, &aside(name));
        assert!(below(&made, 0) < 0.1, "{name}");
    }
    let made = make(&mut studio, &project, "painted", &recipe("painted"));
    // Its scale counts, its place does not.
    assert!((made.own_height - 2.0).abs() < 0.01, "{}", made.own_height);
    let looks = made.smooth.unwrap().colors;
    let middle = looks.get_pixel(looks.width() / 2, looks.height() / 2).0;
    assert!(middle[1] > middle[0] && middle[1] > middle[2], "{middle:?}");

    // Tiles are flat already, and still come out as they are.
    let made = make(&mut studio, &project, "island", &recipe("island"));
    assert!((made.own_height - 3.0).abs() < 0.1, "{}", made.own_height);
    let looks = made.smooth.unwrap().colors;
    let seen = looks.pixels().filter(|pixel| pixel.0[3] > 200).count();
    assert!(seen * 10 > (looks.width() * looks.height()) as usize * 8);

    let parts = parts_of(&project, "prefabs/stack.prefab.ron");
    assert_eq!(parts.len(), 4, "{parts:?}");

    // All sides of a figure from above, each with its animations.
    let take = |animation: &str, pictures| Take {
        animation: animation.into(),
        pictures,
        ..Default::default()
    };
    let mut walker = SpriteRecipe {
        turn: 180.0,
        tilt: 40.0,
        directions: Directions::Eight,
        show: Show::Animations(vec![take("Idle", 2), take("Run", 6)]),
        ..recipe("figure")
    };
    let made = make(&mut studio, &project, "figure", &walker);
    assert_eq!((made.count, made.clips.len()), (64, 16));
    assert_eq!(made.clips[8].name, "Run down");
    walker.pixel_art.palette = Palette::Ready("PICO-8".into());
    walker.pixel_art.dither = Dither::Pattern;
    let made = make(&mut studio, &project, "figure_pico", &walker);
    let allowed = real_sprites::ready_made("PICO-8").unwrap();
    for pixel in made.pixel_art.unwrap().colors.pixels() {
        let [red, green, blue, alpha] = pixel.0;
        assert!(alpha == 0 || allowed.contains(&[red, green, blue]));
    }

    // What moves by itself: the wheels of a car, and leaves in the wind.
    let ahead = SpriteRecipe {
        show: Show::Animations(vec![take(AHEAD, 6)]),
        ..aside("car")
    };
    let first = make(&mut studio, &project, "car_ahead", &ahead);
    let again = make(&mut studio, &project, "car_again", &ahead);
    // Panes that lie on each other can come out one way or the other.
    let (first, again) = (first.smooth.unwrap().colors, again.smooth.unwrap().colors);
    let pairs = first.pixels().zip(again.pixels());
    let other = pairs.filter(|(a, b)| (0..4).any(|part| a.0[part].abs_diff(b.0[part]) > 8));
    let other = other.count();
    let all = (first.width() * first.height()) as usize;
    assert!(other < all / 2000, "{other} of {all} pixels changed");
    let sway = SpriteRecipe {
        show: Show::Animations(vec![take(WAITING, 6)]),
        ..recipe("tree")
    };
    make(&mut studio, &project, "tree_sways", &sway);

    // A change of any part is noticed.
    let number = |project: &Project| {
        let source = Source::read(project, &recipe("stack"), None).unwrap();
        source.number()
    };
    let before = number(&project);
    write(
        &folder,
        "prefabs/tree.prefab.ron",
        r#"(version: 1, entities: [(components: {"Plant": (kind: Fir)})])"#,
    );
    assert_ne!(number(&project), before);
    let gone = Source::read(&project, &recipe("nothing"), None);
    assert!(gone.err().unwrap().contains("prefabs/nothing.prefab.ron"));
    std::fs::remove_dir_all(folder).unwrap();
}
