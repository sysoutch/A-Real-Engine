//! A small level, near and far, in both styles, and by the light of lamps:
//!
//! `cargo run -p real_tiles --example level -- <folder>` saves the pictures.
//! With `-- --time`, it measures a map of 1000 by 1000 tiles instead.

use std::time::Instant;

use real_engine::glam::IVec2;
use real_engine::prelude::*;
use real_engine::render::Renderer;
use real_tiles::{Cell, Layer, TileMap, Tilemap, Tileset};

const STEP: f32 = 1.0 / 60.0;
const SIZE: (u32, u32) = (1280, 720);
const FILES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../real_editor/templates/tiles"
);

const LEVEL: &str = r##############################"(
    tileset: "meadow",
    size: 1.0,
    tiles: {
        '#': "grass", 'S': "stone", '/': "slope", '\\': "slope, mirrored",
        'l': "slope low", 'h': "slope high", 'H': "slope high, mirrored", 'L': "slope low, mirrored",
        '=': "planks", 'b': "brick", 'c': "crate", '^': "spikes", '~': "water", 'w': "deep water",
        't': "tuft", 'f': "flower", 'm': "mushroom", 'B': "bush", 'F': "fence", 's': "sign",
        'r': "rock", 'v': "vine", 'x': "crystal", 'W': "wall", 'C': "crate, turned",
    },
    layers: [
        (name: "Wall", z: -2.0, solid: false, shadows: false, at: (5, 2), rows: [
            "WWWWWW",
            "WWWWWW",
            "WWWWWW",
        ]),
        (name: "Decoration", z: -1.0, solid: false, shadows: false, at: (-9, 4), rows: [
            "",
            "",
            ".....................FF",
            "...................f",
            "tfmBFFs..r.....x..t",
            "...............",
        ]),
        (name: "Ground", z: 0.0, at: (-9, 5), rows: [
            "..............bbb",
            "....===.......SSSSSS",
            "..............S....S",
            "....................S..###",
            "...........lhHL.......####",
            "........./########\\..#####",
            "##########################",
            "####.....######~~~~#######",
            "####^^^^^##.###wwww#######",
            "##########..##############",
        ]),
    ],
)"##############################;

fn game(map: &str) -> App {
    let mut app = App::new();
    app.add_plugin(real_tiles::plugin);
    let read = |name: &str| std::fs::read(format!("{FILES}/{name}")).expect(name);
    let mut images = app.world.resource_mut::<Assets<Image>>();
    let mut image = |name: &str, nearest: bool| {
        let mut image = Image::from_bytes(&read(name)).unwrap();
        image.nearest = nearest;
        images.add_named(format!("tiles/{name}"), image)
    };
    let plain = image("meadow.png", false);
    let normals = image("meadow_normal.png", false);
    let pixels = image("meadow_pixel.png", true);
    app.world
        .resource_mut::<PixelImages>()
        .insert(plain, pixels);
    let mut known = app.world.resource_mut::<NormalImages>();
    known.insert(plain, normals);
    known.insert(pixels, normals);
    let tileset = String::from_utf8(read("meadow.tileset.ron")).unwrap();
    let tileset = Tileset::from_ron(&tileset).unwrap();
    app.world
        .resource_mut::<Assets<Tileset>>()
        .add_named("meadow", tileset);
    let map = TileMap::from_ron(map).unwrap();
    let map = app.world.resource_mut::<Assets<TileMap>>().add(map);
    app.world.spawn(Tilemap::new(map));
    app
}

fn camera(app: &mut App, at: Vec2, height: f32) -> Entity {
    let camera = Camera {
        clear: Some(srgb(0.55, 0.76, 0.94)),
        ..Camera::orthographic(height)
    };
    app.world
        .spawn((camera, Transform::from_translation(at.extend(10.0))))
        .id()
}

fn pictures(folder: &str) {
    std::fs::create_dir_all(folder).unwrap();
    let mut renderer = pollster::block_on(Renderer::headless(false)).unwrap();
    let mut save = |app: &mut App, name: &str| {
        app.tick(STEP);
        let picture = renderer.capture(&mut app.world, SIZE.0, SIZE.1).unwrap();
        let path = format!("{folder}/{name}.png");
        image::save_buffer(
            &path,
            &picture.rgba,
            SIZE.0,
            SIZE.1,
            image::ColorType::Rgba8,
        )
        .unwrap();
        println!(
            "saved {path}, {:?}",
            app.world.resource::<FrameStats>().draws
        );
    };
    for style in ["smooth", "pixel"] {
        let mut app = game(LEVEL);
        if style == "pixel" {
            app.insert_resource(ArtStyle::PixelArt);
        }
        for (name, at, height) in [
            ("whole", Vec2::new(4.0, 1.0), 14.63),
            ("near", Vec2::new(6.3, 1.21), 5.3),
            ("far", Vec2::new(4.013, 1.0), 61.7),
        ] {
            let camera = camera(&mut app, at, height);
            save(&mut app, &format!("{style}_{name}"));
            app.world.despawn(camera);
        }
        // Turned a little, where lines between tiles would show at once.
        let eye = camera(&mut app, Vec2::new(4.0, 1.0), 12.0);
        app.world.get_mut::<Transform>(eye).unwrap().rotation = Quat::from_rotation_z(0.21);
        save(&mut app, &format!("{style}_turned"));
        app.world.despawn(eye);
        camera(&mut app, Vec2::new(4.0, 1.0), 12.0);
        let light = |kind, color, intensity| Light2d {
            kind,
            color,
            intensity,
            range: 9.0,
            ..Default::default()
        };
        app.world.spawn(light(
            Light2dKind::Surroundings,
            Vec3::new(0.4, 0.5, 0.9),
            0.35,
        ));
        let lamp = light(Light2dKind::Lamp, Vec3::new(1.0, 0.8, 0.5), 1.2);
        app.world.spawn((lamp, Transform::from_xyz(7.4, 1.6, 0.0)));
        app.world.spawn((lamp, Transform::from_xyz(-4.5, 2.4, 0.0)));
        save(&mut app, &format!("{style}_lamps"));
    }
}

fn measure() {
    let start = Instant::now();
    let mut map = TileMap::new("meadow", 1.0);
    map.layers.push(Layer::new("Back", -1.0).only_picture());
    map.layers.push(Layer::new("Ground", 0.0));
    let wall = map.cell_from("wall").unwrap();
    let kinds = ["grass", "stone", "brick", "crate"].map(|name| map.cell_from(name).unwrap());
    map.fill(0, IVec2::splat(-500), IVec2::splat(499), wall);
    let mut seed = 7u32;
    for y in -500..500 {
        for x in -500..500 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let hill = ((x as f32 * 0.11).sin() + (y as f32 * 0.17).cos()) > -0.4;
            let kind = kinds[(((x / 23) ^ (y / 17)) & 3) as usize];
            let cell = if hill && seed >> 28 != 0 {
                kind
            } else {
                Cell::EMPTY
            };
            map.layers[1].set(IVec2::new(x, y), cell);
        }
    }
    println!("filled in {:?}", start.elapsed());
    let start = Instant::now();
    let text = map.to_ron();
    println!("written in {:?}, {} KB", start.elapsed(), text.len() / 1024);
    let start = Instant::now();
    assert!(TileMap::from_ron(&text).unwrap() == TileMap::from_ron(&text).unwrap());
    println!("read twice and compared in {:?}", start.elapsed());

    let mut app = game(&text);
    let start = Instant::now();
    app.tick(STEP);
    println!("first tick {:?}", start.elapsed());
    let mut renderer = pollster::block_on(Renderer::headless(false)).unwrap();
    for height in [12.0, 60.0, 1100.0] {
        let camera = camera(&mut app, Vec2::new(3.0, 3.0), height);
        app.tick(STEP);
        renderer.capture(&mut app.world, SIZE.0, SIZE.1).unwrap();
        let start = Instant::now();
        let mut prepare = 0.0;
        for _ in 0..50 {
            app.tick(STEP);
            renderer.capture(&mut app.world, SIZE.0, SIZE.1).unwrap();
            prepare += app.world.resource::<FrameStats>().prepare_ms / 50.0;
        }
        let each = start.elapsed() / 50;
        let draws = app.world.resource::<FrameStats>().draws;
        println!("{height} m high: {draws} draws, prepared in {prepare:.2} ms, {each:?} with reading it back");
        app.world.despawn(camera);
    }
    let start = Instant::now();
    for x in 0..100 {
        let place = Vec3::new(x as f32 + 0.5, 0.5, 0.0);
        real_tiles::fill(&mut app.world, place, place, "brick", None).unwrap();
        app.tick(STEP);
    }
    println!(
        "a tile changes every tick: {:?} each",
        start.elapsed() / 100
    );
}

fn main() {
    real_engine::show_log();
    let argument = std::env::args().nth(1);
    match argument.as_deref() {
        Some("--time") => measure(),
        folder => pictures(folder.unwrap_or("target/tiles")),
    }
}
