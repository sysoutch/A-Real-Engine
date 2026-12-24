// Started from the Start menu, a release build opens no console window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

//! Plays a project: `cargo run -p real_runtime -- <project folder>`.
//!
//! Without a folder it plays the pack next to itself, which has the same name
//! and ends with `.pack`. This is what an exported game is: this program under
//! the game's name, and its pack.
//!
//! In a browser, the page around it has loaded the pack already and left it in
//! `globalThis.realPack`.

#[cfg(target_arch = "wasm32")]
fn main() {
    let page = js_sys::global();
    let name = "realPack".into();
    let pack = js_sys::Reflect::get(&page, &name).unwrap_or_default();
    let bytes = js_sys::Uint8Array::new(&pack).to_vec();
    // It can be large, and is not needed any more.
    let _ = js_sys::Reflect::delete_property(&page, &name);
    let game = real_runtime::open_pack_bytes(&bytes);
    drop(bytes);
    let result = game.and_then(|app| app.run().map_err(|error| error.to_string()));
    if let Err(error) = result {
        // The page shows it.
        wasm_bindgen::throw_str(&error);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    use std::path::Path;

    real_engine::show_log();
    let project = match (std::env::args().nth(1), real_runtime::pack_of_program()) {
        (Some(folder), _) => Ok(folder),
        (None, Some(pack)) => Err(pack),
        (None, None) => {
            eprintln!("usage: real_player <project folder>");
            std::process::exit(2);
        }
    };
    let result = real_engine::start_safely(env!("CARGO_PKG_VERSION"), || {
        let game = match &project {
            Ok(folder) => real_runtime::open(Path::new(folder)),
            Err(pack) => real_runtime::open_pack(pack),
        };
        game?.run().map_err(|error| error.to_string())
    });
    if let Err(error) = result {
        let name = std::env::current_exe().ok();
        let name = name.as_deref().and_then(|path| path.file_stem());
        let title = name.map_or("Game".into(), |name| name.to_string_lossy());
        real_engine::end_with(&title, &format!("The game could not start.\n\n{error}"));
    }
}
