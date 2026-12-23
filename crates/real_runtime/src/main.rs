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
    let game = match (std::env::args().nth(1), real_runtime::pack_of_program()) {
        (Some(folder), _) => real_runtime::open(Path::new(&folder)),
        (None, Some(pack)) => real_runtime::open_pack(&pack),
        (None, None) => {
            eprintln!("usage: real_player <project folder>");
            std::process::exit(2);
        }
    };
    let result = game.and_then(|app| app.run().map_err(|error| error.to_string()));
    if let Err(error) = result {
        eprintln!("{error}");
        tell(&error);
        std::process::exit(1);
    }
}

/// Shows a problem in a window, because a game that was started with a double
/// click has no console to write it to.
#[cfg(windows)]
fn tell(problem: &str) {
    use std::ffi::c_void;

    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(owner: *mut c_void, text: *const u16, title: *const u16, kind: u32) -> i32;
    }
    const ERROR_ICON: u32 = 0x10;
    let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
    let name = std::env::current_exe().ok();
    let name = name.as_deref().and_then(|path| path.file_stem());
    let title = wide(&name.map_or("Game".into(), |name| name.to_string_lossy()));
    let text = wide(&format!("The game could not start.\n\n{problem}"));
    // Safety: both texts end with a zero and live until the call returns.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            ERROR_ICON,
        );
    }
}

#[cfg(all(not(windows), not(target_arch = "wasm32")))]
fn tell(_problem: &str) {}
