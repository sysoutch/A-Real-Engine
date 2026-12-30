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

fn main() {
    real_runtime::play_program();
}
