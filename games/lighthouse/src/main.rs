// No console window next to the finished game.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
    real_engine::show_log();
    let app = open()
        .and_then(lighthouse::with_game)
        .expect("the game could not start");
    app.run().expect("the window closed with an error");
}

/// The pack of an exported game, or else the project's folder.
#[cfg(not(target_arch = "wasm32"))]
fn open() -> Result<real_engine::app::App, String> {
    match real_runtime::pack_of_program() {
        Some(pack) => real_runtime::open_pack(&pack),
        None => real_runtime::open("project".as_ref()),
    }
}

/// In a browser, the page of an exported game has loaded the pack.
#[cfg(target_arch = "wasm32")]
fn open() -> Result<real_engine::app::App, String> {
    let pack = js_sys::Reflect::get(&js_sys::global(), &"realPack".into());
    let pack = pack.map_err(|_| "the page brings no pack")?;
    real_runtime::open_pack_bytes(&js_sys::Uint8Array::new(&pack).to_vec())
}
