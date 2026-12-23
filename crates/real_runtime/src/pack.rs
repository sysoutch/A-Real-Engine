//! A game's files in one, for a game that is given away: the exported
//! program finds it next to itself.
//!
//! The format is as plain as possible. All numbers are little-endian:
//!
//! ```text
//! "REALPACK"          8 bytes
//! version             u32, now 1
//! number of files     u32
//! for each file:
//!     length of name  u32
//!     name            UTF-8, the path inside the project, with `/`
//!     length          u64
//!     content
//! ```
//!
//! Nothing is compressed: images, models and sounds already are.

use std::io::Write;
use std::path::{Path, PathBuf};

use real_engine::prelude::*;

/// What the name of a pack ends with.
pub const PACK_END: &str = "pack";
/// The folder next to an exported game with its compiled C# scripts.
pub const COMPILED_FOLDER: &str = "csharp";

const MAGIC: &[u8; 8] = b"REALPACK";
const VERSION: u32 = 1;

/// Writes files as a pack.
pub fn write_pack(files: &[(String, Vec<u8>)], to: &mut impl Write) -> std::io::Result<()> {
    to.write_all(MAGIC)?;
    to.write_all(&VERSION.to_le_bytes())?;
    to.write_all(&(files.len() as u32).to_le_bytes())?;
    for (name, bytes) in files {
        to.write_all(&(name.len() as u32).to_le_bytes())?;
        to.write_all(name.as_bytes())?;
        to.write_all(&(bytes.len() as u64).to_le_bytes())?;
        to.write_all(bytes)?;
    }
    Ok(())
}

/// The files of a pack.
pub fn read_pack(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut rest = Rest(bytes);
    if rest.take(MAGIC.len())? != MAGIC {
        return Err("this is not a pack of A Real Engine".into());
    }
    let version = rest.number()?;
    if version != VERSION {
        return Err(format!(
            "the pack has version {version}, but this program reads version {VERSION}"
        ));
    }
    let count = rest.number()?;
    let mut files = Vec::new();
    for _ in 0..count {
        let length = rest.number()? as usize;
        let name = String::from_utf8(rest.take(length)?.to_vec()).map_err(|_| BROKEN)?;
        let length = u64::from_le_bytes(rest.take(8)?.try_into().expect("eight bytes"));
        let length = usize::try_from(length).map_err(|_| BROKEN)?;
        files.push((name, rest.take(length)?.to_vec()));
    }
    Ok(files)
}

const BROKEN: &str = "the pack is cut off";

/// What of a pack was not read yet.
struct Rest<'a>(&'a [u8]);

impl<'a> Rest<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8], String> {
        let (part, rest) = self.0.split_at_checked(length).ok_or(BROKEN)?;
        self.0 = rest;
        Ok(part)
    }

    fn number(&mut self) -> Result<u32, String> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes(bytes.try_into().expect("four bytes")))
    }
}

/// The pack of the running program: a file next to it with the same name,
/// ending with `.pack`. This is how an exported game finds its files.
pub fn pack_of_program() -> Option<PathBuf> {
    let pack = std::env::current_exe().ok()?.with_extension(PACK_END);
    pack.is_file().then_some(pack)
}

/// A game that is ready to run from a pack. Its C# scripts were compiled when
/// it was exported, and lie in a folder next to the pack.
pub fn open_pack(path: &Path) -> Result<App, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let files = read_pack(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    drop(bytes);
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    {
        let has_csharp = files
            .iter()
            .any(|(name, _)| name.to_ascii_lowercase().ends_with(crate::CSHARP_END));
        if has_csharp {
            let folder = path.parent().unwrap_or(path).join(COMPILED_FOLDER);
            real_script::dotnet::use_compiled(&folder)?;
        }
    }
    open_files(files)
}

/// The same for a pack in memory, as browsers have it. C# does not run there.
pub fn open_pack_bytes(bytes: &[u8]) -> Result<App, String> {
    open_files(read_pack(bytes)?)
}

fn open_files(files: Vec<(String, Vec<u8>)>) -> Result<App, String> {
    let mut app = App::new();
    crate::add_files(&mut app, files)?;
    Ok(app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pack_gives_back_its_files() {
        let files = vec![
            ("project.ron".to_string(), b"()".to_vec()),
            ("images/empty.png".to_string(), Vec::new()),
            ("scenes/größe.scene.ron".to_string(), vec![0, 255, 7]),
        ];
        let mut pack = Vec::new();
        write_pack(&files, &mut pack).unwrap();
        assert_eq!(read_pack(&pack).unwrap(), files);
        // A file that was not copied completely is noticed.
        assert!(read_pack(&pack[..pack.len() - 1]).is_err());
        assert!(read_pack(b"something else").is_err());
    }
}
