//! Puts the gem icon and the program's name into the Windows program file,
//! for Explorer, the Start menu and the taskbar, and lists the files of a
//! preset and of the finished games.

use std::fmt::Write;
use std::path::{Path, PathBuf};

/// The demo that the preset "Realistic room" is made of, and what it takes from there.
const ROOM: &str = "../../games/quiet_room";
const ROOM_FOLDERS: [&str; 4] = ["images", "light", "materials", "models"];

/// Writes a list of the files of the room, which the program then contains.
fn room() {
    let mut list = String::from("const FILES: &[(&str, &[u8])] = &[\n");
    for folder in ROOM_FOLDERS {
        let place = Path::new(ROOM).join(folder);
        println!("cargo:rerun-if-changed={}", place.display());
        let entries = std::fs::read_dir(&place).expect("the demo Quiet room");
        let mut files: Vec<_> = entries.map(|entry| entry.unwrap().path()).collect();
        files.sort();
        for file in files {
            let name = file.file_name().unwrap().to_string_lossy();
            let full = std::path::absolute(&file).unwrap();
            writeln!(
                list,
                "    ({:?}, include_bytes!({full:?})),",
                format!("{folder}/{name}")
            )
            .unwrap();
        }
    }
    let written = Path::new(&std::env::var("OUT_DIR").unwrap()).join("room.rs");
    std::fs::write(written, list + "];\n").unwrap();
}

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
/// What scripts and scenes are written in, and licenses.
const TEXTS: [&str; 5] = ["ron", "lua", "js", "wgsl", "txt"];
const OTHERS: [&str; 7] = ["glb", "png", "jpg", "ttf", "ogg", "wav", "terrain"];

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

/// Writes a list of the finished games with all their files, which the program then
/// contains.
fn finished() {
    let mut list = String::from("const FINISHED: &[Files] = &[\n");
    for game in FINISHED {
        let folder = Path::new(GAMES).join(game);
        let mut files = Vec::new();
        files_in(&folder, &mut files);
        let (mut texts, mut others) = (String::new(), String::new());
        for file in files {
            let end = file.extension().unwrap_or_default().to_string_lossy();
            let (list, how) = match &*end {
                end if TEXTS.contains(&end) => (&mut texts, "include_str"),
                end if OTHERS.contains(&end) => (&mut others, "include_bytes"),
                // Notes, and what an editor or an assistant left there.
                _ => continue,
            };
            let name = file.strip_prefix(&folder).unwrap();
            let name = name.to_string_lossy().replace('\\', "/");
            let full = std::path::absolute(&file).unwrap();
            writeln!(list, "            ({name:?}, {how}!({full:?})),").unwrap();
        }
        write!(
            list,
            "    Files {{\n        folder: {game:?},\n        texts: &[\n{texts}        ],\n        \
             others: &[\n{others}        ],\n    }},\n"
        )
        .unwrap();
    }
    let written = Path::new(&std::env::var("OUT_DIR").unwrap()).join("finished.rs");
    std::fs::write(written, list + "];\n").unwrap();
}

fn main() {
    room();
    finished();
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
