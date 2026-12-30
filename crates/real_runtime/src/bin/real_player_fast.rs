// Started from the Start menu, a release build opens no console window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

//! The same as `real_player`, but it compiles JavaScript while the game runs,
//! with V8. It has a name of its own, because the editor needs both: it puts
//! this larger one only into games that gain from it.

fn main() {
    real_runtime::play_program();
}
