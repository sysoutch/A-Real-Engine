//! Makes real pictures, so it needs a graphics card and does nothing without.
//! Set `SPRITES_OUT` to a folder to look at them.
#![cfg(not(target_arch = "wasm32"))]

use real_engine::prelude::*;
use real_props::{Prop, PropKind};
use real_sprites::{Looks, Pictures, Show, Source, SpriteRecipe, Studio, Take};

fn read(path: &str) -> Vec<u8> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    std::fs::read(format!("{root}/{path}")).expect("the model is part of the repository")
}

fn make(studio: &mut Studio, name: &str, model: &str, recipe: SpriteRecipe) -> Pictures {
    let bytes = match model {
        "trunk" => Prop::of(PropKind::Trunk).model(false).to_bytes().unwrap(),
        file => read(file),
    };
    let recipe = SpriteRecipe {
        model: "a.glb".into(),
        ..recipe
    };
    let started = std::time::Instant::now();
    let made = studio.make(&recipe, &Source::model(&bytes), &mut |_, _| true);
    let made = made.unwrap().expect("nobody stopped it");
    println!("{name}: {} pictures in {:?}", made.count, started.elapsed());
    if let Ok(folder) = std::env::var("SPRITES_OUT") {
        for (file, bytes) in made.files(name).unwrap() {
            std::fs::write(format!("{folder}/{file}"), bytes).unwrap();
        }
    }
    made
}

#[test]
fn models_become_pictures() {
    let mut studio = match Studio::open() {
        Ok(studio) => studio,
        Err(error) => return println!("skipped: {error}"),
    };
    let take = |animation: &str, pictures| Take {
        animation: animation.into(),
        pictures,
        ..Default::default()
    };
    let hero = "games/coin_rush/models/hero.glb";
    let walker = SpriteRecipe {
        turn: -62.0,
        height: 1.4,
        show: Show::Animations(vec![take("Idle", 4), take("Run", 8), take("Cheer", 4)]),
        ..Default::default()
    };
    let made = make(&mut studio, "hero", hero, walker.clone());
    assert!(made.own_height > 0.5 && made.own_height < 3.0);
    let (smooth, pixels) = (made.smooth.unwrap(), made.pixel_art.unwrap());
    // Both versions cover the same, or they could not be exchanged.
    let cell = |(width, height): (u32, u32)| (width / made.columns, height / made.rows);
    let small = cell(pixels.colors.dimensions());
    let large = cell(smooth.colors.dimensions());
    assert_eq!(large, (small.0 * 6, small.1 * 6));
    let meters = Vec2::new(small.0 as f32, small.1 as f32) / 16.0;
    assert_eq!(made.size, meters);
    assert!(made.size.y > 1.4 && made.size.y < 2.2, "{}", made.size);
    assert_eq!(pixels.normals.dimensions(), pixels.colors.dimensions());
    let clips: Vec<&str> = made.clips.iter().map(|clip| clip.name.as_str()).collect();
    assert_eq!(clips, ["Idle", "Run", "Cheer"]);
    // Every picture shows something, in few colors, with room around it.
    let mut colors = std::collections::BTreeSet::new();
    for index in 0..made.count {
        let left = index % made.columns * small.0;
        let top = index / made.columns * small.1;
        let mut solid = 0;
        for (x, y) in (0..small.0).flat_map(|x| (0..small.1).map(move |y| (x, y))) {
            let pixel = pixels.colors.get_pixel(left + x, top + y);
            if pixel.0[3] > 0 {
                assert!(x > 0 && x + 1 < small.0 && y > 0, "{index}: {x} {y}");
                solid += 1;
                colors.insert(pixel.0);
            }
        }
        assert!(solid > 40, "picture {index} is empty");
    }
    // Each color can also be part of the line.
    assert!(colors.len() <= 28 * 2, "{}", colors.len());

    // Seen from above, without light, painted, and only in pixel art.
    let above = SpriteRecipe {
        tilt: 90.0,
        shade: 0.0,
        tint: Vec3::new(1.0, 0.5, 0.5),
        looks: Looks::PixelArt,
        ..walker.clone()
    };
    let above = make(&mut studio, "above", hero, above);
    assert!(above.smooth.is_none());
    let files = above.files("images/above").unwrap();
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        ["images/above_pixel.png", "images/above_pixel_normal.png"]
    );

    // A coin that turns, and a tree without its trunk.
    let coin = SpriteRecipe {
        height: 0.75,
        show: Show::Turn {
            pictures: 8,
            pictures_per_second: 12.0,
        },
        ..Default::default()
    };
    make(&mut studio, "coin", "games/coin_rush/models/coin.glb", coin);
    let whole = SpriteRecipe {
        height: 5.4,
        ..Default::default()
    };
    let cut = SpriteRecipe {
        cut: 0.4,
        ..whole.clone()
    };
    let trunk = "trunk";
    let whole = make(&mut studio, "trunk", trunk, whole);
    let cut = make(&mut studio, "trunk_cut", trunk, cut);
    let part = cut.size.y / whole.size.y;
    assert!((part - 0.6).abs() < 0.03, "{part}");
    assert!(whole.clips.is_empty());

    // Clear words when something is wrong, and an end when nobody waits.
    let recipe = SpriteRecipe {
        model: "a.glb".into(),
        show: Show::Animations(vec![take("Fly", 4)]),
        ..Default::default()
    };
    let mut never = |_, _| panic!("there is nothing to do");
    let error = studio
        .make(&recipe, &Source::model(&read(hero)), &mut never)
        .unwrap_err();
    assert!(error.contains("no animation called Fly"), "{error}");
    let error = studio
        .make(&recipe, &Source::model(b"no model"), &mut never)
        .unwrap_err();
    assert!(!error.is_empty());
    let huge = SpriteRecipe {
        height: 100.0,
        show: Show::Still,
        ..recipe
    };
    let error = studio
        .make(&huge, &Source::model(&read(hero)), &mut never)
        .unwrap_err();
    assert!(error.contains("4096"), "{error}");
    let model = SpriteRecipe {
        model: "a.glb".into(),
        ..walker
    };
    let stopped = studio.make(&model, &Source::model(&read(hero)), &mut |done, _| done < 2);
    assert!(stopped.unwrap().is_none());
}
