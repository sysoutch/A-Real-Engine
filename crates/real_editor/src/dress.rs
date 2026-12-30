//! Gives an exported program the game's own icon and description, which the
//! Explorer, the taskbar and the Task Manager of Windows show.

use std::path::Path;

use image::imageops::FilterType;
use image::{DynamicImage, RgbaImage};

/// How large the pictures in the program are. Windows picks the best one.
const SIZES: [u32; 7] = [256, 64, 48, 40, 32, 24, 16];

/// Kinds of resources in a Windows program.
mod kind {
    pub const ICON: u16 = 3;
    pub const ICON_GROUP: u16 = 14;
    pub const VERSION: u16 = 16;
}

// Only Windows can write them into a program.
#[cfg_attr(not(windows), allow(dead_code))]
struct Resource {
    kind: u16,
    id: u16,
    bytes: Vec<u8>,
}

/// The picture in a square of this size, with clear edges if it is not one.
fn square(picture: &DynamicImage, size: u32) -> RgbaImage {
    // Small pixel art stays sharp when it grows.
    let grows = picture.width().max(picture.height()) < size;
    let filter = match grows {
        true => FilterType::Nearest,
        false => FilterType::Lanczos3,
    };
    let small = picture.resize(size, size, filter).to_rgba8();
    let mut whole = RgbaImage::new(size, size);
    let left = (size - small.width()) / 2;
    let top = (size - small.height()) / 2;
    image::imageops::overlay(&mut whole, &small, left.into(), top.into());
    whole
}

/// A picture as Windows keeps it in programs.
fn icon(picture: RgbaImage) -> Result<Vec<u8>, String> {
    let size = picture.width();
    let mut bytes = Vec::new();
    if size >= 256 {
        let mut to = std::io::Cursor::new(&mut bytes);
        picture
            .write_to(&mut to, image::ImageFormat::Png)
            .map_err(|error| error.to_string())?;
        return Ok(bytes);
    }
    for number in [40, size, size * 2] {
        bytes.extend(number.to_le_bytes());
    }
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(32u16.to_le_bytes());
    bytes.extend([0; 24]);
    for row in picture.rows().rev() {
        for pixel in row {
            let [r, g, b, a] = pixel.0;
            bytes.extend([b, g, r, a]);
        }
    }
    // An older kind of transparency, not used beside the one above. Its rows
    // fill whole groups of 32 bits.
    let row = size.div_ceil(32) * 4;
    bytes.resize(bytes.len() + (row * size) as usize, 0);
    Ok(bytes)
}

fn icons(picture: &DynamicImage) -> Result<Vec<Resource>, String> {
    let mut found = Vec::new();
    let mut group = Vec::new();
    for number in [0, 1, SIZES.len() as u16] {
        group.extend(number.to_le_bytes());
    }
    for (id, size) in (1u16..).zip(SIZES) {
        let bytes = icon(square(picture, size))?;
        // 256 is written as 0.
        let side = size as u8;
        group.extend([side, side, 0, 0, 1, 0, 32, 0]);
        group.extend((bytes.len() as u32).to_le_bytes());
        group.extend(id.to_le_bytes());
        found.push(Resource {
            kind: kind::ICON,
            id,
            bytes,
        });
    }
    // The first group is the program's icon, and the player's window asks
    // for number 1.
    found.push(Resource {
        kind: kind::ICON_GROUP,
        id: 1,
        bytes: group,
    });
    Ok(found)
}

fn wide(text: &str) -> Vec<u8> {
    let letters = text.encode_utf16().chain([0]);
    letters.flat_map(u16::to_le_bytes).collect()
}

fn pad(bytes: &mut Vec<u8>) {
    bytes.resize(bytes.len().next_multiple_of(4), 0);
}

/// One part of a program's description, which can hold others.
fn part(key: &str, text: bool, value: &[u8], inside: &[Vec<u8>]) -> Vec<u8> {
    let length = if text { value.len() / 2 } else { value.len() };
    let mut bytes = vec![0; 2];
    bytes.extend((length as u16).to_le_bytes());
    bytes.extend(u16::from(text).to_le_bytes());
    bytes.extend(wide(key));
    pad(&mut bytes);
    bytes.extend(value);
    for other in inside {
        pad(&mut bytes);
        bytes.extend(other);
    }
    let whole = bytes.len() as u16;
    bytes[..2].copy_from_slice(&whole.to_le_bytes());
    bytes
}

/// What Windows says about a program.
pub struct About<'a> {
    pub game: &'a str,
    pub version: &'a str,
    /// Empty says nothing about it.
    pub publisher: &'a str,
}

/// The four numbers that Windows compares versions by: `1.2.0-beta` is 1.2.0.0.
fn numbers(version: &str) -> [u16; 4] {
    let mut found = [0; 4];
    let version = version.trim().trim_start_matches(['v', 'V']);
    for (number, text) in found.iter_mut().zip(version.split('.')) {
        let digits = text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        *number = match text[..digits].parse::<u64>() {
            Ok(large) => large.min(u16::MAX.into()) as u16,
            Err(_) => 0,
        };
        if digits < text.len() {
            break;
        }
    }
    found
}

fn description(about: &About, program: &str) -> Resource {
    // Each part has a length of 16 bits, and the Explorer shows one line.
    let line = |text: &str| -> String { text.trim().chars().take(200).collect() };
    let (game, publisher) = (line(about.game), line(about.publisher));
    // Some programs only show the others when there is a version.
    let version = match &*line(about.version) {
        "" => "1.0.0".to_string(),
        version => version.to_string(),
    };
    let mut texts = vec![
        ("FileDescription", &*game),
        ("ProductName", &*game),
        ("OriginalFilename", program),
        ("FileVersion", &*version),
        ("ProductVersion", &*version),
    ];
    if !publisher.is_empty() {
        texts.push(("CompanyName", &*publisher));
    }
    let texts: Vec<_> = texts
        .into_iter()
        .map(|(key, text)| part(key, true, &wide(text), &[]))
        .collect();
    let [first, second, third, fourth] = numbers(&version).map(u32::from);
    let (high, low) = (first << 16 | second, third << 16 | fourth);
    let mut fixed = Vec::new();
    // Signature, layout, version of the file and the product, which flags
    // count, flags, Windows, a program.
    for number in [
        0xFEEF_04BD,
        1 << 16,
        high,
        low,
        high,
        low,
        0x3F,
        0,
        0x4_0004,
        1,
        0,
        0,
        0,
    ] {
        fixed.extend(u32::to_le_bytes(number));
    }
    // English, in Unicode.
    let texts = part("040904B0", true, &[], &texts);
    let language = part("Translation", false, &[0x09, 0x04, 0xB0, 0x04], &[]);
    let inside = [
        part("StringFileInfo", true, &[], &[texts]),
        part("VarFileInfo", true, &[], &[language]),
    ];
    Resource {
        kind: kind::VERSION,
        id: 1,
        bytes: part("VS_VERSION_INFO", false, &fixed, &inside),
    }
}

/// Replaces the icon and the description of a Windows program.
pub fn dress(program: &Path, about: &About, picture: &DynamicImage) -> Result<(), String> {
    let mut resources = icons(picture)?;
    let name = program.file_name().unwrap_or_default().to_string_lossy();
    resources.push(description(about, &name));
    write(program, &resources).map_err(|error| error.to_string())
}

#[cfg(not(windows))]
fn write(_program: &Path, _resources: &[Resource]) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

#[cfg(windows)]
fn write(program: &Path, resources: &[Resource]) -> std::io::Result<()> {
    use std::ffi::c_void;
    use std::io::Error;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    extern "system" {
        fn BeginUpdateResourceW(file: *const u16, delete: i32) -> *mut c_void;
        fn UpdateResourceW(
            update: *mut c_void,
            kind: *const u16,
            name: *const u16,
            language: u16,
            data: *const c_void,
            size: u32,
        ) -> i32;
        fn EndUpdateResourceW(update: *mut c_void, discard: i32) -> i32;
    }
    const ENGLISH: u16 = 0x0409;
    // A small number in place of a pointer to a name.
    let number = |id: u16| id as usize as *const u16;
    let path: Vec<u16> = program.as_os_str().encode_wide().chain([0]).collect();
    // Safety: the path ends with a zero, the data lives until the call that
    // copies it returns, and the handle is ended exactly once.
    unsafe {
        // The player only has the engine's icon and description, which go.
        let update = BeginUpdateResourceW(path.as_ptr(), 1);
        if update.is_null() {
            return Err(Error::last_os_error());
        }
        for resource in resources {
            let added = UpdateResourceW(
                update,
                number(resource.kind),
                number(resource.id),
                ENGLISH,
                resource.bytes.as_ptr().cast(),
                resource.bytes.len() as u32,
            );
            if added == 0 {
                let error = Error::last_os_error();
                EndUpdateResourceW(update, 1);
                return Err(error);
            }
        }
        match EndUpdateResourceW(update, 0) {
            0 => Err(Error::last_os_error()),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_icon_has_all_sizes_and_keeps_its_shape() {
        let red = image::Rgba([255, 0, 0, 255]);
        let wide = DynamicImage::ImageRgba8(RgbaImage::from_pixel(20, 10, red));
        let small = square(&wide, 16);
        assert_eq!(small.get_pixel(8, 0).0[3], 0);
        assert_eq!(*small.get_pixel(8, 8), red);

        let found = icons(&wide).unwrap();
        assert_eq!(found.len(), SIZES.len() + 1);
        assert!(found[0].bytes.starts_with(b"\x89PNG"));
        // Head, colors and the older transparency.
        assert_eq!(found[6].bytes.len(), 40 + 16 * 16 * 4 + 16 * 4);
        assert_eq!(found[7].kind, kind::ICON_GROUP);
        assert_eq!(found[7].bytes.len(), 6 + 14 * SIZES.len());
    }

    /// This test program stands in for the player.
    #[cfg(windows)]
    #[test]
    fn a_program_is_dressed_and_still_starts() {
        let from = std::env::current_exe().unwrap();
        let name = format!("real_dress_{}.exe", std::process::id());
        let to = std::env::temp_dir().join(name);
        std::fs::copy(from, &to).unwrap();
        let picture = DynamicImage::ImageRgba8(crate::hub::logo_picture(64));
        let about = About {
            game: "Größe 2",
            version: "0.11.2-beta",
            publisher: "Käse & Co.",
        };
        let dressed = dress(&to, &about, &picture);
        let bytes = std::fs::read(&to).unwrap();
        let started = std::process::Command::new(&to).arg("--list").output();
        std::fs::remove_file(&to).ok();
        dressed.unwrap();
        assert!(started.unwrap().status.success());
        for text in ["Größe 2", "0.11.2-beta", "Käse & Co."] {
            let text = wide(text);
            assert!(bytes.windows(text.len()).any(|part| part == text));
        }
    }

    #[test]
    fn versions_become_the_four_numbers_of_windows() {
        for (version, wanted) in [
            ("1.0.0", [1, 0, 0, 0]),
            ("0.11", [0, 11, 0, 0]),
            ("v2.3.4.5", [2, 3, 4, 5]),
            ("1.2.0-beta.7", [1, 2, 0, 0]),
            ("2026.123456", [2026, 65535, 0, 0]),
            ("early", [0; 4]),
            ("", [0; 4]),
        ] {
            assert_eq!(numbers(version), wanted, "{version}");
        }
    }

    /// A program without a publisher does not name an empty one.
    #[test]
    fn a_publisher_is_only_named_if_there_is_one() {
        let has = |publisher: &str| {
            let about = About {
                game: "Game",
                version: "",
                publisher,
            };
            let key = wide("CompanyName");
            let bytes = description(&about, "Game.exe").bytes;
            bytes.windows(key.len()).any(|part| part == key)
        };
        assert!(has("Somebody"));
        assert!(!has(" "));
    }
}
