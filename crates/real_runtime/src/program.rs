//! What the programs `real_player` and `real_player_fast` do.

/// Plays the pack that the page around it has loaded.
#[cfg(target_arch = "wasm32")]
pub fn play_program() {
    let page = js_sys::global();
    let name = "realPack".into();
    let pack = js_sys::Reflect::get(&page, &name).unwrap_or_default();
    let bytes = js_sys::Uint8Array::new(&pack).to_vec();
    // It can be large, and is not needed any more.
    let _ = js_sys::Reflect::delete_property(&page, &name);
    let game = crate::open_pack_bytes(&bytes);
    drop(bytes);
    let result = game.and_then(|app| app.run().map_err(|error| error.to_string()));
    if let Err(error) = result {
        // The page shows it.
        wasm_bindgen::throw_str(&error);
    }
}

/// Plays the folder of a project, or the pack next to the program.
#[cfg(not(target_arch = "wasm32"))]
pub fn play_program() {
    use std::path::Path;

    let beside: Vec<String> = std::env::args().skip(2).collect();
    let is_beside = beside.first().is_some_and(|option| option == "--player");
    if is_beside {
        real_engine::show_own_log();
        end_with_the_editor();
    } else {
        real_engine::show_log();
    }
    let project = match (std::env::args().nth(1), crate::pack_of_program()) {
        (Some(folder), _) => Ok(folder),
        (None, Some(pack)) => Err(pack),
        (None, None) => {
            eprintln!("usage: real_player <project folder>");
            std::process::exit(2);
        }
    };
    let result = real_engine::start_safely(env!("CARGO_PKG_VERSION"), || {
        let game = match &project {
            Ok(folder) => match &beside[..] {
                // The editor tries a game out with several players.
                [_, player, scene, file] if is_beside => {
                    let text = std::fs::read(file).map_err(|error| format!("{file}: {error}"))?;
                    crate::made_with::play_beside(Path::new(folder), player, scene, text)
                }
                _ => crate::made_with::play(Path::new(folder)),
            },
            Err(pack) => crate::open_pack(pack),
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

/// The editor holds the other end of the input and never writes to it. So it ends
/// with the editor, also when that crashed.
#[cfg(not(target_arch = "wasm32"))]
fn end_with_the_editor() {
    std::thread::spawn(|| {
        std::io::copy(&mut std::io::stdin(), &mut std::io::sink()).ok();
        std::process::exit(0);
    });
}
