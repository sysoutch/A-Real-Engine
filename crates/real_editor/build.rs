//! Puts the gem icon and the program's name into the Windows program file,
//! for Explorer, the Start menu and the taskbar, and lists the files of a
//! preset and of the finished games with their checksums.

use std::fmt::Write;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// The demo that the preset "Realistic room" is made of, and what it takes from there.
const ROOM: &str = "quiet_room";
const ROOM_FOLDERS: [&str; 4] = ["images", "light", "materials", "models"];

/// The demos that new projects can start from as they are, by their folders.
const GAMES: &str = "../../games";
const FINISHED: [&str; 11] = [
    "landscape",
    "gem_digger",
    "meltdown",
    "coin_rush",
    "glyph_mine",
    "crate_crash",
    "race",
    "coin_party",
    "three_js",
    "custom_shaders",
    "interface_parts",
];
/// Folders that only the tools need that write a demo.
const LEFT_OUT: [&str; 2] = ["art", "levels"];
/// What belongs to a project. Anything else are notes, and what an editor or an
/// assistant left there.
const ENDS: [&str; 13] = [
    "ron", "lua", "js", "wgsl", "txt", "glb", "png", "jpg", "ttf", "ogg", "wav", "terrain", "light",
];

const TEXTS: [&str; 5] = ["ron", "lua", "js", "wgsl", "txt"];

/// All files below a folder, in a fixed order.
fn files_in(folder: &Path, found: &mut Vec<PathBuf>) {
    println!("cargo:rerun-if-changed={}", folder.display());
    let entries = std::fs::read_dir(folder).expect("the folder of a demo");
    let mut entries: Vec<_> = entries.map(|entry| entry.unwrap().path()).collect();
    entries.sort();
    for entry in entries {
        let name = entry.file_name().unwrap().to_string_lossy();
        if name.starts_with('.') || LEFT_OUT.contains(&&*name) {
            continue;
        }
        if entry.is_dir() {
            files_in(&entry, found);
        } else {
            found.push(entry);
        }
    }
}

/// Writes a list of the demos with the names, sizes and checksums of their files. The
/// editor downloads the files when somebody wants them.
fn starters() {
    let mut list = String::from("const STARTERS: &[Starter] = &[\n");
    for game in FINISHED.into_iter().chain([ROOM]) {
        let folder = Path::new(GAMES).join(game);
        let mut files = Vec::new();
        match game {
            ROOM => {
                for part in ROOM_FOLDERS {
                    files_in(&folder.join(part), &mut files);
                }
            }
            _ => files_in(&folder, &mut files),
        }
        writeln!(list, "    Starter {{ folder: {game:?}, files: &[").unwrap();
        for file in files {
            let end = file.extension().unwrap_or_default().to_string_lossy();
            if !ENDS.contains(&&*end) {
                continue;
            }
            let name = file.strip_prefix(&folder).unwrap();
            let name = name.to_string_lossy().replace('\\', "/");
            let mut content = std::fs::read(&file).unwrap();
            if TEXTS.contains(&&*end) {
                // Git may have written them with the line ends of Windows. Those in the
                // repository, which the checksums are for, have none.
                content = String::from_utf8(content)
                    .expect("text")
                    .replace("\r\n", "\n")
                    .into_bytes();
            }
            let mut sum = String::new();
            for byte in Sha256::digest(&content) {
                write!(sum, "{byte:02x}").unwrap();
            }
            writeln!(
                list,
                "        File {{ path: {name:?}, bytes: {}, sha256: {sum:?} }},",
                content.len()
            )
            .unwrap();
        }
        list.push_str("    ] },\n");
    }
    let written = Path::new(&std::env::var("OUT_DIR").unwrap()).join("starters.rs");
    std::fs::write(written, list + "];\n").unwrap();
}

fn main() {
    starters();
    println!("cargo:rerun-if-changed=../../installer/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // Drivers translate shaders on the thread that asks for them, and large ones
    // need more than the 1 MB that programs on Windows usually have.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/STACK:16777216");
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("../../installer/icon.ico")
        .set("ProductName", "A Real Engine")
        .set("FileDescription", "A Real Engine")
        .set("LegalCopyright", "MIT license");
    if let Err(error) = resource.compile() {
        // The program works without its icon, for example where no resource
        // compiler is installed.
        println!("cargo:warning=no icon in the program file: {error}");
    }
}
