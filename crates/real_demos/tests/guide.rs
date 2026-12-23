//! The examples of the guide `docs/rust.md`: it shows them as they are, and they
//! can be played.

use real_audio::Audio;
use real_demos::{guide, play};
use real_engine::prelude::*;
use real_ui::UiText;

#[allow(dead_code)]
#[path = "../examples/guide_marble.rs"]
mod marble;

const GUIDE: &str = include_str!("../../../docs/rust.md");

/// The Rust files that a reader ends up with, in the order of the guide.
const RUST: [&str; 5] = [
    include_str!("../examples/guide_window.rs"),
    include_str!("../examples/guide_marble.rs"),
    include_str!("../../../games/lighthouse/src/lib.rs"),
    include_str!("../../../games/lighthouse/src/main.rs"),
    include_str!("../../../games/lighthouse/examples/editor.rs"),
];
const LUA: [&str; 1] = [include_str!(
    "../../../games/lighthouse/project/scripts/horn.lua"
)];

/// Without empty lines and what a file says about itself.
fn lines_of<'a>(text: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    text.filter(|line| !line.is_empty() && !line.starts_with("//!"))
        .collect()
}

#[test]
fn the_guide_shows_the_examples_as_they_are() {
    for (language, files) in [("```rust", &RUST[..]), ("```lua", &LUA[..])] {
        let mut inside = false;
        let shown = lines_of(GUIDE.lines().filter(|line| {
            if line.starts_with("```") {
                inside = *line == language;
                return false;
            }
            inside
        }));
        let real = lines_of(files.iter().flat_map(|file| file.lines()));
        for (shown, real) in shown.iter().zip(&real) {
            assert_eq!(shown, real, "docs/rust.md shows something else");
        }
        assert_eq!(shown.len(), real.len(), "docs/rust.md misses the end");
    }
}

#[test]
fn the_marble_collects_coins() {
    let mut app = App::new();
    app.insert_resource(Audio::silent());
    marble::game(&mut app);
    let done = play(&mut app, guide::roll, 30.0, |app| {
        let mut texts = app.world.query::<&UiText>();
        texts.iter(&app.world).any(|text| text.text == "Coins: 8")
    });
    assert!(done, "the bot found too few coins");
}

#[test]
fn the_lighthouse_has_gulls_that_a_script_can_scare() {
    let folder = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../games/lighthouse/project"
    );
    let app = real_runtime::open(folder.as_ref()).and_then(lighthouse::with_game);
    let mut app = app.unwrap();
    app.insert_resource(Audio::silent());
    // How far the gulls are from the middle of their flock, on average.
    let mut spread = Vec::new();
    play(&mut app, guide::visit, 11.0, |app| {
        let mut flocks = app.world.query::<(&lighthouse::Flock, &Children)>();
        let (flock, birds) = flocks.single(&app.world).expect("one flock");
        assert_eq!(birds.len() as u32, flock.birds);
        let place = |bird: &Entity| app.world.get::<Transform>(*bird).unwrap().translation;
        let sum: f32 = birds.iter().map(|bird| place(&bird).length()).sum();
        spread.push(sum / birds.len() as f32);
        false
    });
    let (before, after) = (spread[590], spread[650]);
    assert!(after > before * 1.15, "from {before} to {after}");
    let mut names = app.world.query::<&Name>();
    let is_crate = |name: &&Name| name.as_str() == "Wood";
    assert!(names.iter(&app.world).filter(is_crate).count() >= 5);
}
