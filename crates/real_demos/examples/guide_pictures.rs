//! Takes the pictures of the guide `docs/rust.md`:
//! `cargo run --release -p real_demos --example guide_pictures -- --shot <folder> 1600x900`.

use real_demos::{guide, launch};
use real_engine::prelude::App;

#[allow(dead_code)]
#[path = "guide_marble.rs"]
mod marble;

fn main() {
    if std::env::args().nth(1).as_deref() != Some("--shot") {
        eprintln!("usage: guide_pictures --shot <folder> [size]");
        std::process::exit(2);
    }
    launch("Marble", marble::game, guide::roll, &[(7.0, "marble")]);
    launch(
        "Lighthouse",
        open_lighthouse,
        guide::visit,
        &[(6.0, "lighthouse")],
    );
}

fn open_lighthouse(app: &mut App) {
    let folder = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../games/lighthouse/project"
    );
    let opened = real_runtime::open(folder.as_ref()).and_then(lighthouse::with_game);
    *app = opened.expect("the project is complete");
    app.insert_resource(real_audio::Audio::silent());
}
