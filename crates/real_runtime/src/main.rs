// Started from the Start menu, a release build opens no console window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

//! Plays a project: `cargo run -p real_runtime -- <project folder>`.

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    let Some(folder) = std::env::args().nth(1) else {
        eprintln!("usage: real_player <project folder>");
        std::process::exit(2);
    };
    real_engine::show_log();
    let result = real_runtime::open(std::path::Path::new(&folder))
        .and_then(|app| app.run().map_err(|error| error.to_string()));
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
