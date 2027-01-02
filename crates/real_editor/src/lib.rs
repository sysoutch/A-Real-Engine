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

mod alone;
mod assistant;
mod bars;
mod built;
mod camera;
mod choosing;
mod clean;
mod company;
mod console;
mod content;
mod document;
mod dress;
mod editor;
mod export;
mod fields;
#[rustfmt::skip] // Written by tools/gem.mjs of A-Real-Engine-Website.
mod gem;
mod gizmo;
mod ground;
mod hub;
mod icons;
mod input;
mod inspector;
mod interface;
mod interface_frame;
mod kinds;
mod library;
mod light;
mod links;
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
mod textures;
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
/// <folder>` writes the project as a game for this computer's system
/// without opening a window, and with `web`, `windows` or `linux` as a last word as one for that.
/// `--set-up <project folder>` writes what an assistant needs into a project,
/// as the Assistant menu does. `--updated` is
/// what the installer opens the editor with after an update: the project that
/// was open before opens again. `--link <address>` shows what a link of the
/// website leads to, in the editor that is open if there is one.
pub fn run(setup: fn(&mut App)) {
    HAS_OWN_RUST.store(true, Ordering::Relaxed);
    start(setup);
}

/// Opens the window. If that is not possible, a message says why.
fn open(setup: fn(&mut App), project: Option<&Path>, link: Option<&str>) -> Result<(), String> {
    let run = || shell::run(setup, project, link);
    real_engine::start_safely(env!("CARGO_PKG_VERSION"), run).map_err(|error| {
        let text = format!("The editor could not start.\n\n{error}");
        real_engine::end_with("A Real Engine", &text)
    })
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
            .and_then(|project| export_here(&project, Target::HERE, folder))
            .map(|export| println!("{}", export.summary())),
        ["--export", project, folder, target] => Target::from_name(target)
            .ok_or_else(|| format!("{target} is neither windows, linux nor web"))
            .and_then(|target| {
                let project = real_runtime::Project::load(Path::new(project))?;
                export_here(&project, target, folder)
            })
            .map(|export| println!("{}", export.summary())),
        // For an assistant whose project comes from another computer.
        ["--set-up", project] => real_runtime::Project::load(Path::new(project))
            .and_then(|project| assistant::set_up(&project.folder))
            .map(|written| println!("{}", written.summary())),
        // Finds out the bounced light of a scene and writes it into the project.
        ["--light", project, scene] => real_runtime::Project::load(Path::new(project))
            .and_then(|project| {
                real_runtime::bounce::bake_scene(&project, scene, Default::default())
            })
            .map(|files| println!("wrote {}", files.join(" and "))),
        // Checks the entries of the asset library and writes their pictures and list.
        ["--library", folder, ref only @ ..] => library::build(Path::new(folder), only, setup),
        ["--updated"] => {
            let note = real_mcp::Update::read();
            let project = note.and_then(|note| note.project);
            open(setup, project.as_deref().map(Path::new), None)
        }
        // From the website, see `installer/real-engine.iss`.
        ["--link", link] => links::open(setup, link),
        [project] => open(setup, Some(Path::new(project)), None),
        [] => open(setup, None, None),
        _ => Err(
            "usage: real_editor [project folder], or real_editor --export <project folder> <folder> [windows|linux|web], \
             or real_editor --set-up <project folder>"
                .into(),
        ),
    };
    if let Err(error) = result {
        use std::io::Write;
        writeln!(std::io::stderr(), "{error}").ok();
        std::process::exit(1);
    }
}

/// Exports without a window, and says so when that takes a download.
fn export_here(
    project: &real_runtime::Project,
    target: Target,
    folder: &str,
) -> Result<export::Export, String> {
    if let Some(bytes) = export::download_for(project, target) {
        let size = templates::starters::size(bytes);
        eprintln!("Downloading the player for it ({size}), which is needed once.");
    }
    export::export(project, target, Path::new(folder), &Default::default())
}
