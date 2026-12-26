//! The Real Engine editor.
//!
//! A game with its own components and systems opens the editor from its own
//! program, so that both are available in it:
//!
//! ```no_run
//! fn game(app: &mut real_engine::app::App) {
//!     // Register components in `real_scene::Registry` and add systems here.
//! }
//! real_editor::run(game);
//! ```
#![cfg(not(target_arch = "wasm32"))]

mod assistant;
mod bars;
mod built;
mod camera;
mod clean;
mod console;
mod content;
mod document;
mod dress;
mod editor;
mod export;
#[rustfmt::skip] // Written by website/tools/gem.mjs.
mod gem;
mod gizmo;
mod ground;
mod hub;
mod icons;
mod inspector;
mod interface;
mod kinds;
mod library;
mod live;
mod logo;
mod new_model;
mod nodes;
mod objects;
mod opening;
mod overlay;
mod panels;
mod parts;
mod path_points;
mod pictures;
mod prefab_bar;
mod screen;
mod scripts;
mod serve;
mod shaders;
mod shell;
mod splash;
mod sprites;
mod templates;
#[cfg(test)]
mod tests;
mod theme;
mod thumbs;
mod tiles;
mod updates;
mod urage;
mod via;
mod walking;
mod widgets;
mod workspace;

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use real_engine::app::App;

use export::Target;

/// Whether a game's own Rust may be in the player, which can use files that no
/// other file of the project names.
static HAS_OWN_RUST: AtomicBool = AtomicBool::new(false);

/// Opens the editor as it is installed, for games without Rust of their own.
/// Reads the command line as [`run`] does.
pub fn run_alone() {
    start(|_| {});
}

/// Opens the editor. `setup` adds the game's own components and systems.
///
/// Reads the command line: a project folder to open right away, or
/// `--shot <folder>` to save pictures of the editor instead. A third word
/// saves one part of them only: `--shot <folder> replacer`. `--tools <file>`
/// writes the page about the assistant's tools. `--export <project folder>
/// <folder>` writes the project as a game for Windows without opening a
/// window, and with `web` as a last word as one for browsers. `--updated` is
/// what the installer opens the editor with after an update: the project that
/// was open before opens again.
pub fn run(setup: fn(&mut App)) {
    HAS_OWN_RUST.store(true, Ordering::Relaxed);
    start(setup);
}

/// Opens the window. If that is not possible, a message says why.
fn open(setup: fn(&mut App), project: Option<&Path>) -> Result<(), String> {
    real_engine::start_safely(env!("CARGO_PKG_VERSION"), || shell::run(setup, project)).map_err(
        |error| {
            let text = format!("The editor could not start.\n\n{error}");
            real_engine::end_with("A Real Engine", &text)
        },
    )
}

fn start(setup: fn(&mut App)) {
    console::install();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let result = match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--tools", file] => std::fs::write(file, assistant::document())
            .map_err(|error| format!("could not write {file}: {error}")),
        ["--shot", folder] => pictures::save(Path::new(folder), setup),
        ["--shot", folder, part] => pictures::save_part(Path::new(folder), part, setup),
        ["--export", project, folder] => real_runtime::Project::load(Path::new(project))
            .and_then(|project| export::export(&project, Target::Windows, Path::new(folder)))
            .map(|export| println!("{}", export.summary())),
        ["--export", project, folder, target] => Target::from_name(target)
            .ok_or_else(|| format!("{target} is neither windows nor web"))
            .and_then(|target| {
                let project = real_runtime::Project::load(Path::new(project))?;
                export::export(&project, target, Path::new(folder))
            })
            .map(|export| println!("{}", export.summary())),
        // Checks the entries of the asset library and writes their pictures and list.
        ["--library", folder, ref only @ ..] => library::build(Path::new(folder), only, setup),
        ["--updated"] => {
            let note = real_mcp::Update::read();
            let project = note.and_then(|note| note.project);
            open(setup, project.as_deref().map(Path::new))
        }
        [project] => open(setup, Some(Path::new(project))),
        [] => open(setup, None),
        _ => Err(
            "usage: real_editor [project folder], or real_editor --export <project folder> <folder> [web]"
                .into(),
        ),
    };
    if let Err(error) = result {
        use std::io::Write;
        writeln!(std::io::stderr(), "{error}").ok();
        std::process::exit(1);
    }
}
