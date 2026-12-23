//! The project in `games/interface_parts`: every ready-made part of interfaces,
//! in every state. Its files are built into the program, so it also runs in a
//! browser.

#[cfg(not(target_arch = "wasm32"))]
pub mod tour;

use real_engine::prelude::*;

const FILES: [(&str, &str); 3] = [
    (
        "project.ron",
        include_str!("../../../games/interface_parts/project.ron"),
    ),
    (
        "scenes/parts.scene.ron",
        include_str!("../../../games/interface_parts/scenes/parts.scene.ron"),
    ),
    (
        "scripts/gallery.lua",
        include_str!("../../../games/interface_parts/scripts/gallery.lua"),
    ),
];

pub fn game(app: &mut App) {
    let files = FILES.map(|(name, text)| (name.to_string(), text.as_bytes().to_vec()));
    real_runtime::add_files(app, files.into()).expect("the project is complete");
}
