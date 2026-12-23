//! Makes a game that runs on a computer without the engine: File → "Export
//! for Windows…".
//!
//! Nothing is compiled except C# scripts. The player that comes with the
//! editor is copied under the game's name, and finds the project's files in a
//! pack next to itself (see `real_runtime::pack`).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::{RichText, Ui};
use real_runtime::{Project, COMPILED_FOLDER, CSHARP_END, PACK_END};
use real_script::dotnet;

use crate::dress::dress;
use crate::icons;
use crate::theme::*;
use crate::widgets;
use crate::workspace::{Dialog, Workspace};

/// The license texts of the libraries in the programs. The installer puts it
/// next to the editor.
const LICENSES: &str = "licenses.txt";
/// Used when the project's name has no letter that a file can have.
const FALLBACK_NAME: &str = "Game";
const DIALOG_WIDTH: f32 = 440.0;

const NO_LICENSES: &str = "There is no licenses.txt, because this editor was built from source. \
    Make one with `node installer/licenses.mjs licenses.txt` before you give the game away.";
const DEBUG_PLAYER: &str = "This is a debug build: the game is slow and opens a console window. \
    Export from an installed editor to give it away.";
const NO_ICON: &str = "The game has the engine's gem as its icon. \
    Choose an image of the project as its own under Project, Icon.";
const UNSAVED: &str =
    "The open scene has unsaved changes, which are not in the game. Save and export again.";

/// What an export wrote.
#[derive(Debug, Clone)]
pub struct Export {
    pub game: String,
    pub folder: PathBuf,
    /// The name of the file that starts the game.
    pub program: String,
    /// The names in the folder, and their sizes in bytes.
    pub written: Vec<(String, u64)>,
    /// How many of the project's files are in the pack.
    pub packed: usize,
    /// What the user should know before giving the game away.
    pub notes: Vec<String>,
}

impl Export {
    /// The file that starts the game.
    pub fn program(&self) -> PathBuf {
        self.folder.join(&self.program)
    }

    fn size(&self) -> u64 {
        self.written.iter().map(|(_, size)| size).sum()
    }

    /// For an assistant.
    pub fn summary(&self) -> String {
        let mut text = format!(
            "Exported {} to {} ({}, {} files of the project packed):\n",
            self.game,
            self.folder.display(),
            size_text(self.size()),
            self.packed
        );
        for (name, size) in &self.written {
            text += &format!("  {name} ({})\n", size_text(*size));
        }
        text += "Start the first of them to play. The whole folder is the game.\n";
        for note in &self.notes {
            text += &format!("Note: {note}\n");
        }
        text
    }
}

fn size_text(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    let bytes = bytes as f64;
    if bytes >= MB / 10.0 {
        format!("{:.1} MB", bytes / MB)
    } else {
        format!("{:.0} KB", (bytes / 1024.0).ceil())
    }
}

/// A file that comes with the editor and lies next to it.
fn beside_editor(name: &str) -> PathBuf {
    let program = std::env::current_exe().unwrap_or_default();
    program.parent().unwrap_or(Path::new("")).join(name)
}

/// The name of the game as the name of a file.
fn file_name(game: &str) -> String {
    let forbidden = |c: char| c.is_control() || r#"\/:*?"<>|"#.contains(c);
    let name: String = game.chars().filter(|c| !forbidden(*c)).collect();
    // Windows drops dots and spaces at the end.
    let name = name.trim().trim_end_matches('.').trim();
    // These mean devices, whatever comes after a dot.
    const DEVICES: [&str; 6] = ["con", "prn", "aux", "nul", "com", "lpt"];
    let start = name.split('.').next().unwrap_or_default();
    let start = start.trim_end_matches(|c: char| c.is_ascii_digit());
    let device = DEVICES.contains(&start.to_ascii_lowercase().as_str());
    if name.is_empty() || device {
        FALLBACK_NAME.into()
    } else {
        name.into()
    }
}

/// Exports with the player and the licenses that lie next to the editor.
pub fn export(project: &Project, folder: &Path) -> Result<Export, String> {
    if !cfg!(windows) {
        return Err("Games for Windows can only be exported on Windows for now.".into());
    }
    let player = beside_editor(&format!("real_player{}", std::env::consts::EXE_SUFFIX));
    if !player.is_file() {
        return Err(format!(
            "The player is missing: {} does not exist. An installed editor has it. \
             Built from source, make it with `cargo build -p real_runtime`, or with `--release` for a game to give away.",
            player.display()
        ));
    }
    let mut export = export_with(project, folder, &player, &beside_editor(LICENSES))?;
    if cfg!(debug_assertions) {
        export.notes.push(DEBUG_PLAYER.into());
    }
    Ok(export)
}

/// Exports with a given player and file of licenses.
pub fn export_with(
    project: &Project,
    folder: &Path,
    player: &Path,
    licenses: &Path,
) -> Result<Export, String> {
    // What makes a game that cannot start is found before anything is written.
    let files = project.files();
    let scene = &project.settings.main_scene;
    if !files.iter().any(|(name, _)| name == scene) {
        return Err(format!(
            "The game would not start: its first scene, {scene}, does not exist. \
             Save a scene under this name, or name another one as main_scene in project.ron."
        ));
    }
    let icon = icon_of(project, &files)?;
    let scripts: Vec<(String, Arc<str>)> = files
        .iter()
        .filter(|(name, _)| name.to_ascii_lowercase().ends_with(CSHARP_END))
        .map(|(name, bytes)| (name.clone(), String::from_utf8_lossy(bytes).into()))
        .collect();
    if !scripts.is_empty() && !dotnet::can_compile() {
        return Err(
            "This game has C# scripts, and exporting compiles them. That needs the .NET SDK 10 \
             or newer, from https://dotnet.microsoft.com/download. Install it and start the editor again."
                .into(),
        );
    }
    let game = file_name(&project.settings.name);
    let failed = |path: &Path| {
        let path = path.display().to_string();
        move |error: std::io::Error| format!("Could not write {path}: {error}")
    };
    std::fs::create_dir_all(folder).map_err(failed(folder))?;
    let mut notes = Vec::new();
    let mut written = Vec::new();
    let mut add = |name: String| {
        let size = folder_size(&folder.join(&name));
        written.push((name, size));
    };

    let compiled = folder.join(COMPILED_FOLDER);
    // Scripts of an older export must not be mistaken for this game's.
    std::fs::remove_dir_all(&compiled).ok();
    let has_scripts = !scripts.is_empty();
    if has_scripts {
        dotnet::export(scripts, &compiled).map_err(|problems| {
            format!(
                "The C# scripts could not be compiled into the game:\n{}",
                problems.join("\n")
            )
        })?;
    }

    let program = format!("{game}{}", std::env::consts::EXE_SUFFIX);
    let to = folder.join(&program);
    std::fs::copy(player, &to).map_err(|error| {
        format!(
            "Could not write {}: {error}. If the game is running, close it first.",
            to.display()
        )
    })?;
    // Only programs of Windows have a place for it.
    let is_program = std::fs::read(&to).is_ok_and(|bytes| bytes.starts_with(b"MZ"));
    if cfg!(windows) && is_program {
        let picture = icon.unwrap_or_else(|| {
            notes.push(NO_ICON.into());
            crate::hub::logo_picture(256).into()
        });
        // The game works without it, for example when a virus scanner holds
        // the new file for a moment.
        if let Err(error) = dress(&to, &project.settings.name, &picture) {
            notes.push(format!(
                "The program still has the engine's icon and description, because Windows did \
                 not let them be changed: {error}. Export again to try once more."
            ));
        }
    }
    add(program.clone());

    let pack = format!("{game}.{PACK_END}");
    let to = folder.join(&pack);
    // Written next to it first, so the old pack stays whole if this fails.
    let temporary = folder.join(format!("{pack}.tmp"));
    let write = || -> std::io::Result<()> {
        let mut file = std::io::BufWriter::new(std::fs::File::create(&temporary)?);
        real_runtime::write_pack(&files, &mut file)?;
        file.flush()?;
        drop(file);
        std::fs::rename(&temporary, &to)
    };
    write().map_err(failed(&to))?;
    add(pack);

    if has_scripts {
        add(COMPILED_FOLDER.into());
        let version = dotnet::version().unwrap_or(10);
        notes.push(format!(
            "Because of its C# scripts, the game needs the free .NET Runtime {version} or newer \
             on the computer it is played on. It says so when that is missing."
        ));
    }

    if licenses.is_file() {
        let to = folder.join(LICENSES);
        std::fs::copy(licenses, &to).map_err(failed(&to))?;
        add(LICENSES.into());
    } else {
        notes.push(NO_LICENSES.into());
    }
    Ok(Export {
        game: project.settings.name.clone(),
        folder: folder.into(),
        program,
        written,
        packed: files.len(),
        notes,
    })
}

/// The project's own icon, if it has chosen one.
fn icon_of(
    project: &Project,
    files: &[(String, Vec<u8>)],
) -> Result<Option<image::DynamicImage>, String> {
    let icon = &project.settings.icon;
    if icon.is_empty() {
        return Ok(None);
    }
    let file = files.iter().find(|(name, _)| name == icon);
    let (_, bytes) = file.ok_or_else(|| {
        format!(
            "The game's icon, {icon}, is not among the project's images. \
             Choose another one under Project, or name one as icon in project.ron."
        )
    })?;
    let picture = image::load_from_memory(bytes);
    picture
        .map(Some)
        .map_err(|error| format!("The game's icon, {icon}, could not be read: {error}"))
}

/// The size of a file, or of all files in a folder.
fn folder_size(path: &Path) -> u64 {
    match std::fs::read_dir(path) {
        Ok(entries) => entries
            .flatten()
            .map(|entry| folder_size(&entry.path()))
            .sum(),
        Err(_) => std::fs::metadata(path).map_or(0, |data| data.len()),
    }
}

impl Workspace {
    /// Exports the project as it is saved.
    pub fn export_to(&mut self, folder: &Path) -> Result<Export, String> {
        let mut export = export(&self.project, folder)?;
        if self.is_changed() {
            export.notes.insert(0, UNSAVED.into());
        }
        Ok(export)
    }

    /// Asks for a folder, exports into it and shows what came of it.
    pub fn export_asking(&mut self) {
        let folder = rfd::FileDialog::new()
            .set_title("Export for Windows: choose a folder for the game")
            .pick_folder();
        if let Some(folder) = folder {
            let result = self.export_to(&folder);
            self.dialog = Some(Dialog::Exported(Box::new(result)));
        }
    }
}

/// What a file of an exported game is, in a few words.
fn about(name: &str, packed: usize) -> (&'static str, String) {
    if name == LICENSES {
        (icons::SCROLL, "the licenses of the libraries".into())
    } else if name == COMPILED_FOLDER {
        (icons::CODE, "the compiled C# scripts".into())
    } else if name.ends_with(PACK_END) {
        (icons::PACKAGE, format!("{packed} files of the project"))
    } else {
        (icons::GAME_CONTROLLER, "starts the game".into())
    }
}

/// Shows what an export did. Returns whether to keep the dialog open.
pub fn show(ui: &mut Ui, result: &Result<Export, String>, silent: bool) -> bool {
    ui.set_width(DIALOG_WIDTH);
    let warn = ui.visuals().warn_fg_color;
    let export = match result {
        Ok(export) => export,
        Err(problem) => {
            let title = "The game was not exported";
            widgets::title(ui, icons::WARNING_CIRCLE, ERROR, title);
            ui.label(problem);
            ui.add_space(14.0);
            return !widgets::secondary(ui, "", "Close").clicked();
        }
    };
    let title = format!("{} is exported", export.game);
    widgets::title(ui, icons::CHECK_CIRCLE, GOOD, &title);
    // As Explorer writes it.
    let folder: PathBuf = export.folder.components().collect();
    ui.add(egui::Label::new(RichText::new(folder.display().to_string()).weak()).wrap());
    ui.add_space(10.0);
    egui::Grid::new("exported files")
        .num_columns(3)
        .spacing([14.0, 6.0])
        .show(ui, |ui| {
            for (name, size) in &export.written {
                let (icon, what) = about(name, export.packed);
                ui.label(widgets::label(icon, BLUE, name));
                ui.weak(what);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.weak(size_text(*size));
                });
                ui.end_row();
            }
        });
    ui.add_space(8.0);
    ui.label(format!(
        "The folder is the whole game, {}. Zip it to give it away.",
        size_text(export.size())
    ));
    for note in &export.notes {
        ui.add_space(8.0);
        ui.horizontal_top(|ui| {
            ui.label(RichText::new(icons::WARNING).font(solid(16.0)).color(warn));
            ui.add(egui::Label::new(note).wrap());
        });
    }
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        let folder = widgets::primary(ui, icons::FOLDER_OPEN, "Show the folder", true);
        if folder.clicked() && !silent {
            crate::scripts::open_file(&export.folder);
        }
        let play = widgets::secondary(ui, icons::PLAY, "Start the game");
        if play.clicked() && !silent {
            let started = std::process::Command::new(export.program())
                .current_dir(&export.folder)
                .spawn();
            if let Err(error) = started {
                log::error!("could not start {}: {error}", export.program().display());
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            !widgets::secondary(ui, "", "Close").clicked()
        })
        .inner
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder that is removed again at the end of the test.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("real_export_{}_{name}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            std::fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }

    /// Stands in for the player and the licenses, which only an installed
    /// editor has next to it.
    fn stand_ins(folder: &Path) -> (PathBuf, PathBuf) {
        let player = folder.join("player.bin");
        let licenses = folder.join("all-licenses.txt");
        std::fs::write(&player, b"the player").unwrap();
        std::fs::write(&licenses, b"the licenses").unwrap();
        (player, licenses)
    }

    #[test]
    fn coin_rush_is_exported_and_starts_from_its_pack() {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/coin_rush");
        let project = Project::load(&source).unwrap();
        let folder = Folder::new("coin_rush");
        let (player, licenses) = stand_ins(&folder.0);
        let to = folder.0.join("game");
        let export = export_with(&project, &to, &player, &licenses).unwrap();

        let program = format!("Coin rush{}", std::env::consts::EXE_SUFFIX);
        let names: Vec<&str> = export.written.iter().map(|(name, _)| &**name).collect();
        assert_eq!(names, [&program, "Coin rush.pack", "licenses.txt"]);
        assert_eq!(std::fs::read(to.join(&program)).unwrap(), b"the player");
        assert_eq!(
            std::fs::read(to.join("licenses.txt")).unwrap(),
            b"the licenses"
        );
        assert!(export.notes.is_empty(), "{:?}", export.notes);
        assert!(export.summary().contains("Coin rush.pack"));

        let pack = std::fs::read(to.join("Coin rush.pack")).unwrap();
        let files = real_runtime::read_pack(&pack).unwrap();
        assert_eq!(files.len(), export.packed);
        let has = |wanted: &str| files.iter().any(|(name, _)| name == wanted);
        for name in [
            "project.ron",
            "scenes/main.scene.ron",
            "scripts/player.lua",
            "models/hero.glb",
        ] {
            assert!(has(name), "{name} is missing");
        }
        // Only what a game uses, with nothing of the editor or an assistant.
        for (name, _) in &files {
            let known = name == "project.ron" || real_runtime::AssetKind::of(name).is_some();
            assert!(known && !name.starts_with('.'), "{name} was packed");
        }

        // The game finds everything in the pack: the scene with its player.
        let mut app = real_runtime::open_pack(&to.join("Coin rush.pack")).unwrap();
        let title = &app
            .world
            .resource::<real_engine::prelude::WindowConfig>()
            .title;
        assert_eq!(title, "Coin rush");
        let mut names = app.world.query::<&real_engine::prelude::Name>();
        assert!(names.iter(&app.world).any(|name| name.as_str() == "Player"));

        // Without the file of licenses, the export says so.
        let export = export_with(&project, &to, &player, &folder.0.join("none.txt")).unwrap();
        assert_eq!(export.notes, [NO_LICENSES]);
    }

    #[test]
    fn a_game_that_could_not_start_is_not_exported() {
        let folder = Folder::new("broken");
        let (player, licenses) = stand_ins(&folder.0);
        let project = Project::create(&folder.0.join("project"), Default::default()).unwrap();
        let to = folder.0.join("game");
        let problem = export_with(&project, &to, &player, &licenses).unwrap_err();
        assert!(problem.contains("scenes/main.scene.ron"), "{problem}");
        assert!(!to.exists());
    }

    #[test]
    fn csharp_scripts_are_compiled_into_the_export() {
        if !dotnet::can_compile() {
            return;
        }
        let folder = Folder::new("csharp");
        let (player, licenses) = stand_ins(&folder.0);
        let project = Project::create(&folder.0.join("project"), Default::default()).unwrap();
        project
            .write("scenes/main.scene.ron", "(objects: [])")
            .unwrap();
        let script =
            "public class Spinner : Script { public override void Update(float delta) {} }";
        project.write("scripts/spinner.cs", script).unwrap();
        let to = folder.0.join("game");
        let export = export_with(&project, &to, &player, &licenses).unwrap();
        for name in [
            "Game.dll",
            "RealEngine.dll",
            "RealEngine.runtimeconfig.json",
        ] {
            assert!(to.join(COMPILED_FOLDER).join(name).is_file(), "{name}");
        }
        assert!(
            export.notes[0].contains(".NET Runtime"),
            "{:?}",
            export.notes
        );

        // A mistake in a script stops the export and names the line.
        project
            .write("scripts/spinner.cs", "public class Spinner : Script {")
            .unwrap();
        let problem = export_with(&project, &to, &player, &licenses).unwrap_err();
        assert!(problem.contains("scripts/spinner.cs:1"), "{problem}");
    }

    #[test]
    fn names_of_games_become_names_of_files() {
        assert_eq!(file_name("Coin rush"), "Coin rush");
        assert_eq!(file_name("What? A: game."), "What A game");
        assert_eq!(file_name("  ...  "), FALLBACK_NAME);
        assert_eq!(file_name("con"), FALLBACK_NAME);
        assert_eq!(file_name("COM1.final"), FALLBACK_NAME);
        assert_eq!(file_name("Größe 2"), "Größe 2");
    }
}
