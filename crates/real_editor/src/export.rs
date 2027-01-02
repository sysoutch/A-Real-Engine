//! Makes a game that runs without the engine: File → "Export…", for Windows,
//! Linux or browsers.
//!
//! Nothing is compiled except C# scripts. The player that comes with the
//! editor is copied, and finds the project's files in a pack next to itself
//! (see `real_runtime::pack`). For browsers there is a second player, and a
//! page that loads it and the pack.

mod archive;
mod fast;
mod players;

use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread::JoinHandle;

use egui::{RichText, Ui};
use real_runtime::{Files, Project, COMPILED_FOLDER, CSHARP_END, PACK_END, SHADER_LIST};
use real_script::dotnet;

use crate::choosing::{cover, What};
use crate::dress::{dress, About};
use crate::icons;
use crate::library::{self, CREDITS_FILE};
use crate::theme::*;
use crate::widgets;
use crate::workspace::{Chosen, Dialog, Workspace};
use archive::ARCHIVE_END;
pub use fast::JavaScript;
use players::Players;
pub use players::Progress;

/// The license texts of the libraries in the programs. The installer puts it
/// next to the editor.
const LICENSES: &str = "licenses.txt";
/// The folder next to the editor with the player for browsers.
const WEB_PLAYER: &str = "web_player";
/// The same with the player for Windows, for an editor on Linux.
const WINDOWS_PLAYER: &str = "windows_player";
/// One for Linux that does not name the folders it was built in.
const LINUX_PLAYER: &str = "linux_player";
/// The page of a game for browsers, and what it loads.
const PAGE: &str = "index.html";
const PAGE_ICON: &str = "icon.png";
const PAGE_PACK: &str = "game.pack";
/// How a phone opens the game from its home screen: without a browser around it.
const PAGE_MANIFEST: &str = "manifest.json";
const HOME_SCREEN: &str = r#"<link rel="manifest" href="manifest.json">
<meta name="mobile-web-app-capable" content="yes">
<meta name="apple-mobile-web-app-capable" content="yes">"#;
const WEB_PROGRAM: [&str; 2] = ["game.js", "game_bg.wasm"];
/// Starts C# in the page.
const WEB_CSHARP_START: &str = "start.js";
/// The scripts, and what they use of .NET.
const WEB_CSHARP_PACK: &str = "scripts.pack";
/// .NET for browsers as Microsoft made it, with its licenses.
const WEB_DOTNET: [&str; 6] = [
    "dotnet.js",
    "dotnet.runtime.js",
    "dotnet.native.js",
    "dotnet.native.wasm",
    "LICENSE.TXT",
    "THIRD-PARTY-NOTICES.TXT",
];
/// What the page loads itself, in the order that `web_csharp.js` wants.
const WEB_CSHARP_LARGE: [&str; 2] = ["dotnet.native.wasm", WEB_CSHARP_PACK];
/// How a page says that it is one of ours, and may be replaced.
const OUR_PAGE: &str = r#"name="generator" content="A Real Engine""#;
/// Used when the project's name has no letter that a file can have.
const FALLBACK_NAME: &str = "Game";
const DIALOG_WIDTH: f32 = 440.0;

const NO_LICENSES: &str = "There is no licenses.txt, because this editor was built from source. \
    Make one with `node installer/licenses.mjs licenses.txt` before you give the game away.";
const DEBUG_PLAYER: &str = if cfg!(windows) {
    "This is a debug build: the game is slow and opens a console window. \
    Export from an installed editor to give it away."
} else {
    "This is a debug build: the game is slow. \
    Build the editor and the player with `--release` to give it away."
};
const NAMES_FOLDERS: &str = "The program contains the names of the folders that it was built in, \
    and so your user name. Before you give the game away, run `installer/players.sh linux` and export again.";
const UPLOAD: &str =
    "Browsers do not start it from a file. Start it here to try it, and upload the \
    whole folder to a website for others.";
const NO_ICON: &str = "The game has the engine's gem as its icon. \
    Choose an image of the project as its own under Project, Icon.";
const ENGINE_ICON: &str = "The program has the engine's icon and description, because only an \
    editor on Windows can change them. The window shows the game's own name.";
const UNSAVED: &str =
    "The open scene has unsaved changes, which are not in the game. Save and export again.";

/// What the choice in the window and in the settings says.
pub const FAST_JAVASCRIPT: &str = "Compiles scripts while the game runs, with V8, the JavaScript \
    engine of Chrome. Worth it for three.js and for much calculation. The program gets about \
    60 MB larger. Browsers always do it.";

/// What a game is made for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Windows,
    Linux,
    Web,
}

impl Target {
    pub const ALL: [Self; 3] = [Self::Windows, Self::Linux, Self::Web];
    /// The system that the editor runs on.
    pub const HERE: Self = if cfg!(target_os = "linux") {
        Self::Linux
    } else {
        Self::Windows
    };
    /// What this editor can export for.
    pub const OFFERED: &'static [Self] = if cfg!(target_os = "linux") {
        &[Self::Linux, Self::Windows, Self::Web]
    } else if cfg!(windows) {
        &[Self::Windows, Self::Linux, Self::Web]
    } else {
        &[Self::Windows, Self::Web]
    };

    /// The end of the name of a program there.
    fn program_end(self) -> &'static str {
        match self {
            Self::Windows => ".exe",
            Self::Linux | Self::Web => "",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::Linux => "linux",
            Self::Web => "web",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        let name = name.trim();
        Self::ALL
            .into_iter()
            .find(|target| target.name().eq_ignore_ascii_case(name))
    }
}

/// What an export wrote.
#[derive(Debug, Clone)]
pub struct Export {
    pub target: Target,
    pub game: String,
    pub folder: PathBuf,
    /// The name of the file that starts the game.
    pub program: String,
    /// The names in the folder, and their sizes in bytes.
    pub written: Vec<(String, u64)>,
    /// How many of the project's files are in the pack.
    pub packed: usize,
    /// Whether its program compiles JavaScript while it runs.
    pub fast: bool,
    /// What the user should know before giving the game away.
    pub notes: Vec<String>,
}

impl Export {
    /// The file that starts the game.
    pub fn program(&self) -> PathBuf {
        self.folder.join(&self.program)
    }

    /// Whether all of the game is in one packed file.
    fn is_packed(&self) -> bool {
        self.program.ends_with(ARCHIVE_END)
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
        text += match self.target {
            _ if self.is_packed() => {
                "This file is the whole game, to give away as it is. On Linux it is unpacked, and the program in its folder starts the game.\n"
            }
            Target::Windows | Target::Linux => {
                "Start the first of them to play. The whole folder is the game.\n"
            }
            Target::Web => {
                "The whole folder is the game. Upload it to a website, where index.html shows it.\n"
            }
        };
        if self.fast {
            text += "It compiles JavaScript while it runs (fast_javascript in project_settings).\n";
        }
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

/// Where the player for browsers or for another system is: next to an installed
/// editor, or in `dist` for one that was built from source.
fn player_folder(name: &str) -> PathBuf {
    let installed = beside_editor(name);
    let program = std::env::current_exe().unwrap_or_default();
    let built = program
        .ancestors()
        .map(|folder| folder.join("dist").join(name))
        .find(|folder| folder.is_dir());
    match built {
        Some(built) if !installed.is_dir() => built,
        _ => installed,
    }
}

/// Exports with the player and the licenses that lie next to the editor. A player that an
/// installed editor does not bring along is downloaded first.
pub fn export(
    project: &Project,
    target: Target,
    folder: &Path,
    progress: &Progress,
) -> Result<Export, String> {
    match target {
        Target::Linux if cfg!(windows) => export_packed(project, folder, |to| {
            export_program(project, target, to, progress)
        }),
        Target::Windows | Target::Linux => export_program(project, target, folder, progress),
        Target::Web => {
            let player = fetched(project, players::WEB, progress)?;
            export_web(
                project,
                folder,
                &player.unwrap_or_else(|| player_folder(WEB_PLAYER)),
                &beside_editor(LICENSES),
            )
        }
    }
}

/// Lets `export` write a game for Linux into a folder that is only there for a moment, and
/// packs it into one file.
fn export_packed(
    project: &Project,
    folder: &Path,
    export: impl FnOnce(&Path) -> Result<Export, String>,
) -> Result<Export, String> {
    let game = file_name(&project.settings.name);
    let name = format!("{game}{ARCHIVE_END}");
    let was_there = folder.is_dir();
    let id = std::process::id();
    let loose = folder.join(format!(".exporting-{id}"));
    let part = folder.join(format!(".exporting-{id}{ARCHIVE_END}"));
    let result = export(&loose).and_then(|mut export| {
        let to = folder.join(&name);
        archive::pack(&loose, &game, &export.program, &part)
            .and_then(|()| std::fs::rename(&part, &to))
            .map_err(failed(&to))?;
        export.folder = folder.into();
        export.written = vec![(name.clone(), folder_size(&to))];
        export.program = name;
        Ok(export)
    });
    std::fs::remove_dir_all(&loose).ok();
    std::fs::remove_file(&part).ok();
    if result.is_err() && !was_there {
        // Only if it is empty.
        std::fs::remove_dir(folder).ok();
    }
    result
}

/// The folder with a player that is not part of the installed editor. `None` for an editor
/// that was built from source.
fn fetched(project: &Project, name: &str, progress: &Progress) -> Result<Option<PathBuf>, String> {
    let players = Players::usual();
    if players.missing(name).is_some() {
        // Nobody should wait for a download only to read that the game cannot start.
        let Contents { files, .. } = contents_of(project)?;
        icon_of(project, &files)?;
        csharp_scripts(&files)?;
    }
    players.get(name, progress)
}

/// How much an export has to download first.
pub fn download_for(project: &Project, target: Target) -> Option<u64> {
    Players::usual().missing(to_fetch(target, fast::is_wanted(project))?)
}

/// Which player a game needs that an installed editor does not bring along.
fn to_fetch(target: Target, fast: bool) -> Option<&'static str> {
    match target {
        Target::Web => Some(players::WEB),
        Target::Windows if fast => Some(players::WINDOWS_FAST),
        Target::Linux if fast => Some(players::LINUX_FAST),
        _ if target == Target::HERE => None,
        Target::Windows => Some(players::WINDOWS),
        Target::Linux => Some(players::LINUX),
    }
}

/// What goes into a game.
struct Contents {
    files: Files,
    /// What only its models refer to.
    parts: Files,
    /// What should be said about it.
    notes: Vec<String>,
}

/// The project's files, if the game can start with them.
fn contents_of(project: &Project) -> Result<Contents, String> {
    let mut files = project.files_apart();
    let mut parts = real_runtime::parts_of_models(project, &mut files);
    // Decided for all models, because those that are left out take theirs along.
    let twice = match crate::HAS_OWN_RUST.load(Ordering::Relaxed) {
        true => Vec::new(),
        false => real_runtime::only_in_models(&files, &parts),
    };
    let mut notes = Vec::new();
    let spare = crate::sprites::only_for_pictures(project, &files);
    if !spare.is_empty() {
        files.retain(|(name, _)| !spare.contains(name));
        parts = real_runtime::parts_of_models(project, &mut files);
        notes.push(format!(
            "Only the pictures of sprites were made from {}, so the game does not contain it.",
            spare.join(", ")
        ));
    }
    let scene = &project.settings.main_scene;
    if !files.iter().any(|(name, _)| name == scene) {
        return Err(format!(
            "The game would not start: its first scene, {scene}, does not exist. \
             Save a scene under this name, or name another one as main_scene in project.ron."
        ));
    }
    if !twice.is_empty() {
        files.retain(|(name, _)| !twice.contains(name));
        log::info!("only in models of the exported game: {}", twice.join(", "));
        notes.push(format!(
            "Left out as images of their own, because only models use them, which bring them \
             along: {}. The console names all of them.",
            shortened(&twice)
        ));
    }
    Ok(Contents {
        files,
        parts,
        notes,
    })
}

/// The first names of a list, and how many more there are.
fn shortened(names: &[String]) -> String {
    const SHOWN: usize = 3;
    let first = names[..names.len().min(SHOWN)].join(", ");
    match names.len().saturating_sub(SHOWN) {
        0 => first,
        more => format!("{first} and {more} more"),
    }
}

fn is_csharp(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(CSHARP_END)
}

/// For problems with a file.
fn failed(path: &Path) -> impl Fn(std::io::Error) -> String {
    let path = path.display().to_string();
    move |error| format!("Could not write {path}: {error}")
}

/// Text that stands for itself in a page.
fn in_page(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The C# scripts of a game, which have to be compiled for it.
fn csharp_scripts(files: &Files) -> Result<Vec<(String, Arc<str>)>, String> {
    let scripts: Vec<(String, Arc<str>)> = files
        .iter()
        .filter(|(name, _)| is_csharp(name))
        .map(|(name, bytes)| (name.clone(), String::from_utf8_lossy(bytes).into()))
        .collect();
    if !scripts.is_empty() && !dotnet::can_compile() {
        return Err(
            "This game has C# scripts, and exporting compiles them. That needs the .NET SDK 10 \
             or newer, from https://dotnet.microsoft.com/download. Install it and start the editor again."
                .into(),
        );
    }
    Ok(scripts)
}

fn not_compiled(problems: Vec<String>) -> String {
    format!(
        "The C# scripts could not be compiled into the game:\n{}",
        problems.join("\n")
    )
}

/// What the page needs for C#: .NET as it is, and the scripts with the
/// libraries that they use. The names have the folder in front.
fn web_csharp(
    scripts: Vec<(String, Arc<str>)>,
    runtime: &Path,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut files = vec![(
        WEB_CSHARP_START.to_string(),
        include_bytes!("web_csharp.js").to_vec(),
    )];
    for name in WEB_DOTNET {
        let path = runtime.join(name);
        let bytes = std::fs::read(&path).map_err(|_| {
            format!(
                ".NET for browsers is missing: {} does not exist. An installed editor downloads it. \
                 Built from source, make it with `web\\build.ps1 -Player`, or on Linux with `installer/players.sh web`.",
                path.display()
            )
        })?;
        files.push((name.to_string(), bytes));
    }
    let libraries = dotnet::export_web(scripts, runtime).map_err(not_compiled)?;
    let mut pack = Vec::new();
    real_runtime::write_pack(&libraries, &Files::new(), &mut pack)
        .map_err(|error| format!("The C# scripts could not be packed: {error}"))?;
    files.push((WEB_CSHARP_PACK.to_string(), pack));
    let inside = files
        .into_iter()
        .map(|(name, bytes)| (format!("{COMPILED_FOLDER}/{name}"), bytes));
    Ok(inside.collect())
}

/// Exports for browsers with a given player and file of licenses.
pub fn export_web(
    project: &Project,
    folder: &Path,
    player: &Path,
    licenses: &Path,
) -> Result<Export, String> {
    let Contents {
        mut files,
        parts: model_parts,
        mut notes,
    } = contents_of(project)?;
    // Browsers build shaders in their own time.
    files.retain(|(name, _)| name != SHADER_LIST);
    let scripts = csharp_scripts(&files)?;
    let icon = icon_of(project, &files)?;
    let mut program = Vec::new();
    for name in WEB_PROGRAM {
        let path = player.join(name);
        let bytes = std::fs::read(&path).map_err(|_| {
            format!(
                "The player for browsers is missing: {} does not exist. An installed editor downloads it. \
                 Built from source, make it with `web\\build.ps1 -Player`, or on Linux with `installer/players.sh web`.",
                path.display()
            )
        })?;
        program.push((name, bytes));
    }
    let csharp = if scripts.is_empty() {
        Vec::new()
    } else {
        web_csharp(scripts, &player.join(COMPILED_FOLDER))?
    };
    // Somebody's website is not overwritten.
    let page = folder.join(PAGE);
    if page.exists() && !std::fs::read_to_string(&page).is_ok_and(|page| page.contains(OUR_PAGE)) {
        return Err(format!(
            "{} is there already, and is not from an export. Choose an empty folder.",
            page.display()
        ));
    }

    notes.insert(0, UPLOAD.to_string());
    let picture = icon.unwrap_or_else(|| {
        notes.push(NO_ICON.into());
        crate::hub::logo_picture(256).into()
    });
    let mut icon = Vec::new();
    picture
        .thumbnail(256, 256)
        .write_to(
            &mut std::io::Cursor::new(&mut icon),
            image::ImageFormat::Png,
        )
        .map_err(|error| format!("The icon could not be written: {error}"))?;
    let mut pack = Vec::new();
    real_runtime::write_pack(&files, &model_parts, &mut pack)
        .map_err(failed(&folder.join(PAGE_PACK)))?;

    let mut version = std::hash::DefaultHasher::new();
    pack.hash(&mut version);
    program.hash(&mut version);
    csharp.hash(&mut version);
    // What the page's bar shows. The rest is small.
    let mut sizes = serde_json::Map::new();
    sizes.insert(PAGE_PACK.into(), pack.len().into());
    let parts = program.iter().map(|(name, bytes)| (*name, bytes));
    let more = csharp.iter().map(|(name, bytes)| (name.as_str(), bytes));
    for (name, bytes) in parts.chain(more) {
        if name == WEB_PROGRAM[1] || WEB_CSHARP_LARGE.iter().any(|end| name.ends_with(end)) {
            sizes.insert(name.into(), bytes.len().into());
        }
    }
    let full_screen = project.settings.full_screen_on_phones;
    let text = include_str!("web_page.html")
        .replace("{version}", &format!("{:x}", version.finish()))
        .replace("{sizes}", &serde_json::Value::Object(sizes).to_string())
        .replace("{full_screen}", &full_screen.to_string())
        .replace("{opens_full}", &project.settings.full_screen.to_string())
        .replace("{home_screen}", if full_screen { HOME_SCREEN } else { "" })
        // Last, because it can be any text.
        .replace("{title}", &in_page(&project.settings.name));
    let old = folder.join(COMPILED_FOLDER);
    // Of an older export. A folder with something else stays.
    if old.join(WEB_CSHARP_START).is_file() {
        std::fs::remove_dir_all(&old).map_err(failed(&old))?;
    }
    if !csharp.is_empty() {
        std::fs::create_dir_all(&old).map_err(failed(&old))?;
    }
    let mut parts = vec![(PAGE, text.into_bytes()), (PAGE_PACK, pack)];
    parts.extend(program);
    parts.push((PAGE_ICON, icon));
    if full_screen {
        let manifest = serde_json::json!({
            "name": project.settings.name,
            "start_url": "./",
            "scope": "./",
            "display": "fullscreen",
            "background_color": "#14161c",
            "theme_color": "#14161c",
            "icons": [{ "src": PAGE_ICON, "sizes": "any", "type": "image/png" }],
        });
        parts.push((PAGE_MANIFEST, manifest.to_string().into_bytes()));
    }
    match std::fs::read(licenses) {
        Ok(text) => parts.push((LICENSES, text)),
        Err(_) => notes.push(NO_LICENSES.into()),
    }
    if let Some(text) = library::credits_text(project) {
        parts.push((CREDITS_FILE, text.into_bytes()));
    }
    std::fs::create_dir_all(folder).map_err(failed(folder))?;
    let mut written = Vec::new();
    for (name, bytes) in parts {
        let to = folder.join(name);
        std::fs::write(&to, &bytes).map_err(failed(&to))?;
        written.push((name.to_string(), bytes.len() as u64));
    }
    for (name, bytes) in &csharp {
        let to = folder.join(name);
        std::fs::write(&to, bytes).map_err(failed(&to))?;
    }
    if !csharp.is_empty() {
        let size = csharp.iter().map(|(_, bytes)| bytes.len() as u64).sum();
        written.push((COMPILED_FOLDER.to_string(), size));
    }
    Ok(Export {
        target: Target::Web,
        game: project.settings.name.clone(),
        folder: folder.into(),
        program: PAGE.into(),
        written,
        packed: files.len(),
        fast: false,
        notes,
    })
}

/// The program that plays a project on this computer.
pub fn player_here() -> Result<PathBuf, String> {
    let program = format!("real_player{}", Target::HERE.program_end());
    let beside = beside_editor(&program);
    let packed = player_folder(LINUX_PLAYER).join(&program);
    let found = [beside.clone(), packed]
        .into_iter()
        .find(|path| path.is_file());
    found.ok_or_else(|| {
        format!(
            "The player is missing: {} does not exist. An installed editor has it. Built from source, make it with `cargo build -p real_runtime`.",
            beside.display()
        )
    })
}

fn export_program(
    project: &Project,
    target: Target,
    folder: &Path,
    progress: &Progress,
) -> Result<Export, String> {
    if !Target::OFFERED.contains(&target) || !cfg!(any(windows, target_os = "linux")) {
        return Err("Games for Windows and Linux can only be exported there for now.".into());
    }
    let program = format!("real_player{}", target.program_end());
    let licenses = beside_editor(LICENSES);
    let is_fast = fast::is_wanted(project);
    if let Some(name) = to_fetch(target, is_fast) {
        if let Some(found) = fetched(project, name, progress)? {
            let player = found.join(&program);
            let player = if is_fast {
                fast::beside(&player)
            } else {
                player
            };
            let mut export = export_with(project, target, folder, &player, &licenses)?;
            export.fast = is_fast;
            return Ok(export);
        }
    }
    let packed = match target {
        Target::Linux => Some(player_folder(LINUX_PLAYER).join(&program)),
        _ if target != Target::HERE => Some(player_folder(WINDOWS_PLAYER).join(&program)),
        _ => None,
    };
    if let Some(player) = packed.filter(|player| player.is_file()) {
        return export_choosing(project, target, folder, &player, &licenses);
    }
    if target != Target::HERE {
        let (system, folder) = match target {
            Target::Linux => ("Linux", LINUX_PLAYER),
            _ => ("Windows", WINDOWS_PLAYER),
        };
        return Err(format!(
            "The player for {system} is missing: {} does not exist. An installed editor downloads it. \
             Built from source, make it with `installer/players.sh {}` on Linux.",
            player_folder(folder).join(&program).display(),
            target.name()
        ));
    }
    let player = beside_editor(&program);
    if !player.is_file() {
        return Err(format!(
            "The player is missing: {} does not exist. An installed editor has it. \
             Built from source, make it with `cargo build -p real_runtime`, or with `--release` for a game to give away.",
            player.display()
        ));
    }
    let mut export = export_choosing(project, target, folder, &player, &licenses)?;
    if cfg!(debug_assertions) {
        export.notes.push(DEBUG_PLAYER.into());
    }
    if target == Target::Linux {
        export.notes.push(NAMES_FOLDERS.into());
    }
    Ok(export)
}

/// Exports with the given player, or with the one next to it that compiles
/// JavaScript, if the game is to have that.
fn export_choosing(
    project: &Project,
    target: Target,
    folder: &Path,
    player: &Path,
    licenses: &Path,
) -> Result<Export, String> {
    if !fast::is_wanted(project) {
        return export_with(project, target, folder, player, licenses);
    }
    let fast = fast::beside(player);
    let found = fast.is_file();
    let player = if found { &*fast } else { player };
    let mut export = export_with(project, target, folder, player, licenses)?;
    export.fast = found;
    if !found {
        export.notes.push(fast::NO_FAST_PLAYER.into());
    }
    Ok(export)
}

/// Exports with a given player and file of licenses.
pub fn export_with(
    project: &Project,
    target: Target,
    folder: &Path,
    player: &Path,
    licenses: &Path,
) -> Result<Export, String> {
    // What makes a game that cannot start is found before anything is written.
    let Contents {
        files,
        parts,
        mut notes,
    } = contents_of(project)?;
    let icon = icon_of(project, &files)?;
    let scripts = csharp_scripts(&files)?;
    let game = file_name(&project.settings.name);
    std::fs::create_dir_all(folder).map_err(failed(folder))?;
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
        dotnet::export(scripts, &compiled).map_err(not_compiled)?;
    }

    let program = format!("{game}{}", target.program_end());
    let to = folder.join(&program);
    std::fs::copy(player, &to).map_err(|error| {
        format!(
            "Could not write {}: {error}. If the game is running, close it first.",
            to.display()
        )
    })?;
    // Only programs of Windows have a place for it.
    let is_program = std::fs::read(&to).is_ok_and(|bytes| bytes.starts_with(b"MZ"));
    if is_program && !cfg!(windows) {
        notes.push(ENGINE_ICON.into());
    } else if is_program {
        let picture = icon.unwrap_or_else(|| {
            notes.push(NO_ICON.into());
            crate::hub::logo_picture(256).into()
        });
        // The game works without it, for example when a virus scanner holds
        // the new file for a moment.
        let about = About {
            game: &project.settings.name,
            version: &project.settings.version,
            publisher: &project.settings.publisher,
        };
        if let Err(error) = dress(&to, &about, &picture) {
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
        real_runtime::write_pack(&files, &parts, &mut file)?;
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
    let to = folder.join(CREDITS_FILE);
    match library::credits_text(project) {
        Some(text) => {
            std::fs::write(&to, text).map_err(failed(&to))?;
            add(CREDITS_FILE.into());
        }
        // One of an older export would be wrong now.
        None => {
            std::fs::remove_file(&to).ok();
        }
    }
    Ok(Export {
        target,
        game: project.settings.name.clone(),
        folder: folder.into(),
        program,
        written,
        packed: files.len(),
        fast: false,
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
    pub fn export_to(&mut self, target: Target, folder: &Path) -> Result<Export, String> {
        let mut export = export(&self.project, target, folder, &Progress::default())?;
        if self.is_any_changed() {
            export.notes.insert(0, UNSAVED.into());
        }
        Ok(export)
    }

    /// Exports the project as it is saved, while the editor goes on.
    pub fn export_aside(&self, target: Target, folder: &Path) -> Exporting {
        let (project, folder) = (self.project.clone(), folder.to_path_buf());
        let unsaved = self.is_any_changed();
        Exporting::start(move |progress| {
            let mut export = export(&project, target, &folder, progress)?;
            if unsaved {
                export.notes.insert(0, UNSAVED.into());
            }
            Ok(export)
        })
    }

    /// Asks for a folder. Once it is chosen, the game is exported into it.
    pub fn export_asking(&mut self, target: Target) {
        let title = match target {
            Target::Windows => "Export for Windows: choose a folder for the game",
            Target::Linux => "Export for Linux: choose a folder for the game",
            Target::Web => "Export for browsers: choose an empty folder for the game",
        };
        let window = rfd::AsyncFileDialog::new().set_title(title);
        self.choosing
            .ask(Chosen::Export(target), What::Folder, window);
    }

    /// Shows what an export wrote, once it is finished.
    pub fn follow_export(&mut self) {
        // Another question that is open is answered first.
        if self.dialog.is_some() {
            return;
        }
        let result = self.exporting.as_mut().and_then(Exporting::result);
        if let Some(result) = result {
            let was_stopped = self
                .exporting
                .take()
                .is_some_and(|exporting| exporting.progress.is_stopped());
            if was_stopped && result.is_err() {
                return;
            }
            self.dialog = Some(Dialog::Exported(Box::new(result)));
        }
    }
}

/// A game that is being written, which takes a while with C# scripts. If the
/// editor closes meanwhile, it waits until the game is complete, but not for a download.
pub struct Exporting {
    work: Option<JoinHandle<Result<Export, String>>>,
    progress: Progress,
}

impl Exporting {
    fn start(run: impl FnOnce(&Progress) -> Result<Export, String> + Send + 'static) -> Self {
        let progress = Progress::default();
        let shown = progress.clone();
        Self {
            work: Some(std::thread::spawn(move || run(&progress))),
            progress: shown,
        }
    }

    /// One that only shows a download, for pictures and tests.
    pub fn pretend(have: u64, all: u64) -> Self {
        let wait = |progress: &Progress| loop {
            if progress.is_stopped() {
                return Err(String::new());
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        let progress = Progress::pretend(have, all);
        let shown = progress.clone();
        Self {
            work: Some(std::thread::spawn(move || wait(&progress))),
            progress: shown,
        }
    }

    /// What came of it, once.
    pub fn result(&mut self) -> Option<Result<Export, String>> {
        let work = self.work.take_if(|work| work.is_finished())?;
        let failed = |_| Err("The export stopped, see the console.".into());
        Some(work.join().unwrap_or_else(failed))
    }

    pub fn cover(&self, context: &egui::Context) {
        cover(context, |ui| {
            if let Some((have, all)) = self.progress.download() {
                let size = crate::templates::starters::size;
                let title = "Downloading the player";
                widgets::title(ui, icons::DOWNLOAD_SIMPLE, CYAN, title);
                ui.label(
                    "What runs the exported game. It is downloaded once for this version of the \
                     editor. After that, exporting works without internet.",
                );
                ui.add_space(12.0);
                widgets::bar(ui, have, all, CYAN);
                ui.weak(format!("{} of {}", size(have), size(all)));
                ui.add_space(14.0);
                if widgets::secondary(ui, "", "Cancel").clicked() {
                    self.progress.stop();
                }
                ui.ctx().request_repaint();
                return;
            }
            widgets::title(ui, icons::EXPORT, CYAN, "Exporting the game");
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("This takes a moment.");
            });
        });
    }
}

impl Drop for Exporting {
    fn drop(&mut self) {
        self.progress.stop();
        if let Some(work) = self.work.take() {
            work.join().ok();
        }
    }
}

/// What a file of an exported game is, in a few words.
fn about(name: &str, packed: usize, fast: bool) -> (&'static str, String) {
    if name.ends_with(ARCHIVE_END) {
        (icons::PACKAGE, "the whole game, packed".into())
    } else if name == LICENSES {
        (icons::SCROLL, "the licenses of the libraries".into())
    } else if name == COMPILED_FOLDER {
        (icons::CODE, "the compiled C# scripts".into())
    } else if name.ends_with(PACK_END) {
        (icons::PACKAGE, format!("{packed} files of the project"))
    } else if name == PAGE {
        (icons::GLOBE, "the page that shows the game".into())
    } else if WEB_PROGRAM.contains(&name) {
        (icons::CODE, "the engine for browsers".into())
    } else if name == PAGE_ICON {
        (icons::IMAGE, "the icon of the page".into())
    } else if name == PAGE_MANIFEST {
        (icons::CODE, "for the home screen of a phone".into())
    } else {
        let what = match fast {
            true => "starts the game, with fast JavaScript",
            false => "starts the game",
        };
        (icons::GAME_CONTROLLER, what.into())
    }
}

/// Asks what to export for. `fast` is whether scripts are compiled, for games
/// with JavaScript. Returns whether to keep the dialog open, and the answer.
pub fn choose(ui: &mut Ui, fast: Option<&mut bool>) -> (bool, Option<Target>) {
    ui.set_width(DIALOG_WIDTH);
    widgets::title(ui, icons::EXPORT, CYAN, "Export the game");
    ui.weak("Makes a game that others can play without the engine.");
    ui.add_space(10.0);
    let mut chosen = None;
    let players = Players::usual();
    let is_fast = fast.as_deref().copied().unwrap_or(false);
    for &target in Target::OFFERED {
        let (icon, color, name, about) = match target {
            Target::Windows => (
                icons::WINDOWS_LOGO,
                BLUE,
                "For Windows",
                "A program with its files, to zip and give away.",
            ),
            Target::Linux => (
                icons::LINUX_LOGO,
                AMBER,
                "For Linux",
                if cfg!(windows) {
                    "The whole game in one packed file, to give away."
                } else {
                    "A program with its files, to pack and give away."
                },
            ),
            Target::Web => (
                icons::GLOBE,
                GREEN,
                "For browsers",
                "A page to upload. Plays on computers and phones.",
            ),
        };
        let missing = to_fetch(target, is_fast).and_then(|name| players.missing(name));
        if widgets::choice(ui, icon, color, name, about, missing).clicked() {
            chosen = Some(target);
        }
        ui.add_space(8.0);
    }
    if let Some(fast) = fast {
        ui.add_space(4.0);
        ui.horizontal_top(|ui| {
            widgets::check(ui, fast);
            ui.vertical(|ui| {
                let name = egui::Label::new("Fast JavaScript").sense(egui::Sense::click());
                if ui.add(name).clicked() {
                    *fast = !*fast;
                }
                ui.add(egui::Label::new(RichText::new(FAST_JAVASCRIPT).weak()).wrap());
            });
        });
        ui.add_space(6.0);
    }
    ui.add_space(6.0);
    let cancelled = widgets::secondary(ui, "", "Cancel").clicked();
    (!cancelled && chosen.is_none(), chosen)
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
                let (icon, what) = about(name, export.packed, export.fast);
                ui.label(widgets::label(icon, BLUE, name));
                ui.weak(what);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.weak(size_text(*size));
                });
                ui.end_row();
            }
        });
    ui.add_space(8.0);
    let size = size_text(export.size());
    let game = file_name(&export.game);
    ui.label(match export.target {
        _ if export.is_packed() => format!("This file is the whole game. Give it away as it is. On Linux, unpack it and start {game} in its folder."),
        Target::Windows => format!("The folder is the whole game, {size}. Zip it to give it away."),
        Target::Linux => format!("The folder is the whole game, {size}. Pack it as .tar.gz to give it away, which keeps it startable."),
        Target::Web => format!("The folder is the whole game, {size}."),
    });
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
        // One for another system does not start here.
        let starts = [Target::HERE, Target::Web].contains(&export.target);
        if starts && widgets::secondary(ui, icons::PLAY, "Start the game").clicked() && !silent {
            let started = match export.target {
                Target::Windows | Target::Linux => std::process::Command::new(export.program())
                    .current_dir(&export.folder)
                    .spawn()
                    .map(|_| ()),
                Target::Web => crate::serve::address(&export.folder)
                    .map(|address| crate::scripts::open_address(&address)),
            };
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
        let export = export_with(&project, Target::HERE, &to, &player, &licenses).unwrap();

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
        // It comes after the start screen, which waits until it is loaded.
        let mut names = app.world.query::<&real_engine::prelude::Name>();
        let begin = std::time::Instant::now();
        while !names.iter(&app.world).any(|name| name.as_str() == "Player") {
            assert!(begin.elapsed().as_secs() < 60, "the game did not begin");
            app.tick(1.0 / 10.0);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }

        // Without the file of licenses, the export says so.
        let export = export_with(
            &project,
            Target::HERE,
            &to,
            &player,
            &folder.0.join("none.txt"),
        )
        .unwrap();
        assert_eq!(export.notes, [NO_LICENSES]);
    }

    #[test]
    fn games_with_three_js_get_the_player_that_compiles() {
        let folder = Folder::new("fast");
        let (player, licenses) = stand_ins(&folder.0);
        let mut project = Project::create(&folder.0.join("project"), Default::default()).unwrap();
        let scene = "(version: 1, entities: [])";
        project.write("scenes/main.scene.ron", scene).unwrap();
        let to = folder.0.join("game");
        let program = |project: &Project| {
            let export = export_choosing(project, Target::HERE, &to, &player, &licenses).unwrap();
            let warned = export.notes.iter().any(|note| note == fast::NO_FAST_PLAYER);
            (
                std::fs::read(export.program()).unwrap(),
                export.fast,
                warned,
            )
        };
        let (usual, compiles) = (b"the player".to_vec(), b"with V8".to_vec());
        let script = "export default class Box extends Script {}";
        project.write("scripts/box.ts", script).unwrap();
        assert_eq!(program(&project), (usual.clone(), false, false));
        let page = "import * as THREE from 'three';";
        project.write("scripts/page.js", page).unwrap();
        assert_eq!(program(&project), (usual.clone(), false, true));
        std::fs::write(fast::beside(&player), &compiles).unwrap();
        assert_eq!(program(&project), (compiles.clone(), true, false));
        project.settings.fast_javascript = real_runtime::FastJavaScript::Off;
        assert_eq!(program(&project), (usual, false, false));
        std::fs::remove_file(folder.0.join("project/scripts/page.js")).unwrap();
        project.settings.fast_javascript = real_runtime::FastJavaScript::On;
        assert_eq!(program(&project), (compiles, true, false));
    }

    #[test]
    fn a_game_for_browsers_is_a_page_with_its_pack() {
        let folder = Folder::new("web");
        let (_, licenses) = stand_ins(&folder.0);
        let player = folder.0.join(WEB_PLAYER);
        std::fs::create_dir_all(&player).unwrap();
        let mut project = Project::create(&folder.0.join("project"), Default::default()).unwrap();
        project.settings.name = "Salt & <pepper>".into();
        let scene = "(version: 1, entities: [])";
        project.write("scenes/main.scene.ron", scene).unwrap();
        let to = folder.0.join("game");
        let problem = export_web(&project, &to, &player, &licenses).unwrap_err();
        assert!(problem.contains("web\\build.ps1 -Player"), "{problem}");
        for name in WEB_PROGRAM {
            std::fs::write(player.join(name), "a program").unwrap();
        }
        let export = export_web(&project, &to, &player, &licenses).unwrap();
        for (name, size) in &export.written {
            assert_eq!(std::fs::metadata(to.join(name)).unwrap().len(), *size);
        }
        let page = std::fs::read_to_string(export.program()).unwrap();
        assert!(page.contains("<title>Salt &amp; &lt;pepper&gt;</title>"));
        let pack = std::fs::read(to.join(PAGE_PACK)).unwrap();
        assert!(page.contains(&format!(r#""game.pack":{}"#, pack.len())));
        assert!(!["{title}", "{version}", "_size}", "_screen}"]
            .iter()
            .any(|left| page.contains(left)));
        real_runtime::open_pack_bytes(&pack).unwrap();

        // Phones hide the address bar, unless the project does not want it.
        assert!(page.contains("if (true && fill && isPhone") && page.contains(PAGE_MANIFEST));
        let manifest = std::fs::read(to.join(PAGE_MANIFEST)).unwrap();
        let manifest: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
        assert_eq!(manifest["name"], "Salt & <pepper>");
        // With a mouse, only a game that opens on the whole screen goes there.
        assert!(page.contains("if (false && fill && !isPhone"));
        project.settings.full_screen_on_phones = false;
        project.settings.full_screen = true;
        let plain = export_web(&project, &folder.0.join("plain"), &player, &licenses).unwrap();
        let page = std::fs::read_to_string(plain.program()).unwrap();
        assert!(page.contains("if (false && fill && isPhone") && !page.contains(PAGE_MANIFEST));
        assert!(page.contains("if (true && fill && !isPhone"));
        assert!(!folder.0.join("plain").join(PAGE_MANIFEST).exists());

        // Exporting again replaces it, but never somebody else's page.
        assert!(export_web(&project, &to, &player, &licenses).is_ok());
        std::fs::write(to.join(PAGE), "<h1>My website</h1>").unwrap();
        let problem = export_web(&project, &to, &player, &licenses).unwrap_err();
        assert!(problem.contains("empty folder"), "{problem}");
        let page = std::fs::read_to_string(to.join(PAGE)).unwrap();
        assert_eq!(page, "<h1>My website</h1>");

        // This player has no .NET next to it.
        project.write("scripts/spinner.cs", "").unwrap();
        let problem = export_web(&project, &to, &player, &licenses).unwrap_err();
        assert!(problem.contains(".NET"), "{problem}");
    }

    #[test]
    fn images_of_models_are_packed_once() {
        let folder = Folder::new("gltf");
        let (player, licenses) = stand_ins(&folder.0);
        let project = Project::create(&folder.0.join("project"), Default::default()).unwrap();
        let scene = "(version: 1, entities: [])";
        project.write("scenes/main.scene.ron", scene).unwrap();
        // Two models share a texture and the data of a triangle.
        let mut seed = 1u32;
        let picture = image::RgbImage::from_fn(64, 64, |_, _| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            image::Rgb([(seed >> 24) as u8, (seed >> 16) as u8, (seed >> 8) as u8])
        });
        let mut png = Vec::new();
        let mut to = std::io::Cursor::new(&mut png);
        picture.write_to(&mut to, image::ImageFormat::Png).unwrap();
        project.write("models/textures/wood.png", &png).unwrap();
        let corners = [0f32, 0., 0., 1., 0., 0., 0., 1., 0.];
        let data: Vec<u8> = corners.iter().flat_map(|part| part.to_le_bytes()).collect();
        project.write("models/shape.bin", &data).unwrap();
        for name in ["chair", "table"] {
            let model = r#"{
                "asset": { "version": "2.0" }, "scene": 0,
                "scenes": [{ "nodes": [0] }], "nodes": [{ "name": "NAME", "mesh": 0 }],
                "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 }, "material": 0 }] }],
                "materials": [{ "pbrMetallicRoughness": { "baseColorTexture": { "index": 0 } } }],
                "textures": [{ "source": 0 }], "images": [{ "uri": "textures/wood.png" }],
                "accessors": [{ "bufferView": 0, "componentType": 5126, "count": 3,
                    "type": "VEC3", "min": [0, 0, 0], "max": [1, 1, 0] }],
                "bufferViews": [{ "buffer": 0, "byteLength": 36 }],
                "buffers": [{ "uri": "shape.bin", "byteLength": 36 }]
            }"#;
            let file = format!("models/{name}.gltf");
            project.write(&file, model.replace("NAME", name)).unwrap();
        }
        let to = folder.0.join("game");
        let pack_of = |project: &Project| {
            let export = export_with(project, Target::HERE, &to, &player, &licenses).unwrap();
            let path = to.join("My game.pack");
            (export, std::fs::read(&path).unwrap(), path)
        };
        let (export, pack, path) = pack_of(&project);
        assert!(pack.len() < png.len() * 3 / 2, "{} bytes", pack.len());
        let left_out = export.notes.iter().any(|note| note.contains("wood.png"));
        assert!(left_out, "{:?}", export.notes);
        let mut all = project.files();
        all.retain(|(name, _)| name != "models/textures/wood.png");
        assert_eq!(real_runtime::read_pack(&pack).unwrap(), all);
        let app = real_runtime::open_pack(&path).unwrap();
        let images = app
            .world
            .resource::<real_engine::prelude::Assets<real_engine::prelude::Image>>();
        for model in ["chair", "table"] {
            let name = format!("models/{model}.gltf#wood");
            assert!(images.find(&name).is_some(), "{name}");
        }

        // A script that puts the name together gets the image, in no more space.
        let script = "local path = 'models/textures/' .. kind .. '.png'";
        project.write("scripts/kind.lua", script).unwrap();
        let (export, pack, _) = pack_of(&project);
        assert!(pack.len() < png.len() * 3 / 2, "{} bytes", pack.len());
        assert!(export.notes.is_empty(), "{:?}", export.notes);
        assert_eq!(real_runtime::read_pack(&pack).unwrap(), project.files());
    }

    #[test]
    fn programs_are_named_as_their_system_wants_it() {
        let folder = Folder::new("systems");
        let (player, licenses) = stand_ins(&folder.0);
        let mut project = Project::create(&folder.0.join("project"), Default::default()).unwrap();
        project.settings.name = "My game 1.5".into();
        let scene = "(version: 1, entities: [])";
        project.write("scenes/main.scene.ron", scene).unwrap();
        for (target, program) in [
            (Target::Windows, "My game 1.5.exe"),
            (Target::Linux, "My game 1.5"),
        ] {
            let to = folder.0.join(target.name());
            let export = export_with(&project, target, &to, &player, &licenses).unwrap();
            assert_eq!((export.target, &*export.program), (target, program));
            assert!(export.program().is_file() && to.join("My game 1.5.pack").is_file());
        }
    }

    #[test]
    fn a_game_for_linux_is_packed_on_windows() {
        let folder = Folder::new("packed");
        let (player, licenses) = stand_ins(&folder.0);
        let mut project = Project::create(&folder.0.join("project"), Default::default()).unwrap();
        // Longer than a name in a tar may be.
        let name = "Grüße ".repeat(9) + "from a very long name of a game";
        let scene = "(version: 1, entities: [])";
        let to = folder.0.join("game");
        let make = |project: &Project| {
            export_packed(project, &to, |to| {
                export_with(project, Target::Linux, to, &player, &licenses)
            })
        };
        // Nothing stays of a game that cannot start.
        assert!(make(&project).is_err() && !to.exists());
        project.write("scenes/main.scene.ron", scene).unwrap();
        for name in ["My game", &name] {
            project.settings.name = name.into();
            let export = make(&project).unwrap();
            let file = format!("{name}.tar.gz");
            assert_eq!(export.program, file);
            let size = std::fs::metadata(to.join(&file)).unwrap().len();
            assert_eq!(export.written, [(file.clone(), size)]);
            assert!(export.summary().contains("whole game"));
            // Nothing else is left in the folder.
            assert_eq!(std::fs::read_dir(&to).unwrap().count(), 1);

            // As other programs see it. Windows and Linux have this one.
            let list = std::process::Command::new("tar")
                .args(["-tvzf", &file])
                .env("LC_ALL", "C.UTF-8")
                .current_dir(&to)
                .output()
                .unwrap();
            let list = String::from_utf8_lossy(&list.stdout).into_owned();
            assert_eq!(list.lines().count(), 4, "{list}");
            let programs = list.lines().filter(|line| line.starts_with("-rwxr-xr-x"));
            assert_eq!(programs.count(), 1, "{list}");
            assert!(list.contains(".pack") && list.contains("licenses.txt"));
            std::fs::remove_file(to.join(&file)).unwrap();
        }
    }

    #[test]
    fn a_game_that_could_not_start_is_not_exported() {
        let folder = Folder::new("broken");
        let (player, licenses) = stand_ins(&folder.0);
        let project = Project::create(&folder.0.join("project"), Default::default()).unwrap();
        let to = folder.0.join("game");
        let problem = export_with(&project, Target::HERE, &to, &player, &licenses).unwrap_err();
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
        let export = export_with(&project, Target::HERE, &to, &player, &licenses).unwrap();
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
        let problem = export_with(&project, Target::HERE, &to, &player, &licenses).unwrap_err();
        assert!(problem.contains("scripts/spinner.cs:1"), "{problem}");
    }

    #[test]
    fn csharp_scripts_bring_dotnet_to_browsers() {
        let player = player_folder(WEB_PLAYER);
        if !dotnet::can_compile() || !player.join(COMPILED_FOLDER).is_dir() {
            println!("not checked, because the .NET SDK or the player for browsers is missing");
            return;
        }
        let folder = Folder::new("csharp-web");
        let (_, licenses) = stand_ins(&folder.0);
        let project = Project::create(&folder.0.join("project"), Default::default()).unwrap();
        project
            .write("scenes/main.scene.ron", "(objects: [])")
            .unwrap();
        let save = |script: &str| project.write("scripts/spinner.cs", script).unwrap();
        let libraries = |script: &str| {
            save(script);
            let scripts = vec![("scripts/spinner.cs".to_string(), script.into())];
            let files = dotnet::export_web(scripts, &player.join(COMPILED_FOLDER)).unwrap();
            files.into_iter().map(|(name, _)| name).collect::<Vec<_>>()
        };
        let json = "System.Text.Json.dll".to_string();
        let plain = libraries("public class Spinner : Script {}");
        for name in ["Game.dll", "RealEngine.dll", "System.Private.CoreLib.dll"] {
            assert!(plain.contains(&name.to_string()), "{name} of {plain:?}");
        }
        assert!(!plain.contains(&json), "{plain:?}");
        let uses = "public class Spinner : Script { public override void Start() \
                    => Print(System.Text.Json.JsonSerializer.Serialize(5)); }";
        assert!(libraries(uses).contains(&json));

        let to = folder.0.join("game");
        export_web(&project, &to, &player, &licenses).unwrap();
        for name in [WEB_CSHARP_START, WEB_CSHARP_PACK, "dotnet.js"] {
            assert!(to.join(COMPILED_FOLDER).join(name).is_file(), "{name}");
        }
        // Without scripts in C#, none of it stays.
        std::fs::remove_file(folder.0.join("project/scripts/spinner.cs")).unwrap();
        export_web(&project, &to, &player, &licenses).unwrap();
        assert!(!to.join(COMPILED_FOLDER).exists());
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
