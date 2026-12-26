//! A game's files in one, for a game that is given away: the exported
//! program finds it next to itself.
//!
//! The format is as plain as possible. All numbers are little-endian:
//!
//! ```text
//! "REALPACK"          8 bytes
//! version             u32, now 2
//! number of contents  u32
//! for each content:
//!     how it is kept  u8, 0 as it is, 1 compressed (deflate)
//!     length          u64
//!     length in here  u64
//!     content
//! number of files     u32
//! for each file:
//!     what it is      u8, 0 a file of the project, 1 only a part of models
//!     length of name  u32
//!     name            UTF-8, the path inside the project, with `/`
//!     content         u32, which of the contents above
//! checksum            u32, CRC-32 of everything before it
//! ```
//!
//! Files with the same content share it. A `.gltf` stays apart from its
//! textures and data, so that several models can share those as well.
//!
//! Version 1 had no compression, parts or checksum: the number of files, and for
//! each the length of its name, its name, its length as u64 and its content.
//! Games that were exported with it can still be opened.

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use flate2::{Compress, Compression, Crc, CrcWriter, Decompress, FlushCompress, FlushDecompress};
use real_engine::prelude::*;

use crate::project::join_models;

/// What the name of a pack ends with.
pub const PACK_END: &str = "pack";
/// The folder next to an exported game with its compiled C# scripts.
pub const COMPILED_FOLDER: &str = "csharp";

/// The names of files, and what is in them.
pub type Files = Vec<(String, Vec<u8>)>;

const MAGIC: &[u8; 8] = b"REALPACK";
const VERSION: u32 = 2;
/// The first version, which older exports have.
const PLAIN_VERSION: u32 = 1;

const AS_IT_IS: u8 = 0;
const COMPRESSED: u8 = 1;
const FILE: u8 = 0;
const PART: u8 = 1;

/// These are compressed already, so trying it again only costs time.
const COMPRESSED_ENDS: [&str; 7] = [".png", ".jpg", ".jpeg", ".webp", ".ogg", ".mp3", ".flac"];
/// Unpacking has to be worth it: at least one part in this many must go away.
const WORTH_IT: usize = 20;
/// Deflate never makes anything smaller than this share. A pack that says so is
/// damaged, and must not take all memory.
const MOST_SHRUNK: usize = 1040;
/// Another thread takes longer to start than to unpack less than this.
#[cfg(not(target_arch = "wasm32"))]
const BYTES_PER_THREAD: usize = 1_000_000;

/// Writes files as a pack. `parts` are files that only models refer to.
pub fn write_pack(
    files: &[(String, Vec<u8>)],
    parts: &[(String, Vec<u8>)],
    to: &mut impl Write,
) -> std::io::Result<()> {
    let mut contents: Vec<(&str, &[u8])> = Vec::new();
    let mut known: HashMap<&[u8], u32> = HashMap::new();
    let files = files.iter().map(|file| (FILE, file));
    let all = files.chain(parts.iter().map(|part| (PART, part)));
    let list: Vec<(u8, &str, u32)> = all
        .map(|(kind, (name, bytes))| {
            let content = *known.entry(bytes).or_insert_with(|| {
                contents.push((name, bytes));
                contents.len() as u32 - 1
            });
            (kind, name.as_str(), content)
        })
        .collect();
    let size = |(_, bytes): &(&str, &[u8])| bytes.len();
    let packed = for_all(&contents, size, |(name, bytes)| compress(name, bytes));

    let mut to = CrcWriter::new(to);
    to.write_all(MAGIC)?;
    to.write_all(&VERSION.to_le_bytes())?;
    to.write_all(&(contents.len() as u32).to_le_bytes())?;
    for ((_, bytes), packed) in contents.iter().zip(&packed) {
        let (way, inside) = match packed {
            Some(packed) => (COMPRESSED, &packed[..]),
            None => (AS_IT_IS, *bytes),
        };
        to.write_all(&[way])?;
        to.write_all(&(bytes.len() as u64).to_le_bytes())?;
        to.write_all(&(inside.len() as u64).to_le_bytes())?;
        to.write_all(inside)?;
    }
    to.write_all(&(list.len() as u32).to_le_bytes())?;
    for (kind, name, content) in list {
        to.write_all(&[kind])?;
        to.write_all(&(name.len() as u32).to_le_bytes())?;
        to.write_all(name.as_bytes())?;
        to.write_all(&content.to_le_bytes())?;
    }
    let checksum = to.crc().sum();
    to.into_inner().write_all(&checksum.to_le_bytes())
}

/// `None` if the content is better kept as it is.
fn compress(name: &str, bytes: &[u8]) -> Option<Vec<u8>> {
    let name = name.to_ascii_lowercase();
    if COMPRESSED_ENDS.iter().any(|end| name.ends_with(end)) {
        return None;
    }
    // It only counts if it fits into less than there was.
    let mut packed = Vec::with_capacity(bytes.len() - bytes.len() / WORTH_IT);
    let mut deflate = Compress::new(Compression::best(), false);
    let state = deflate.compress_vec(bytes, &mut packed, FlushCompress::Finish);
    let is_whole = matches!(state, Ok(flate2::Status::StreamEnd));
    (is_whole && packed.len() < bytes.len()).then_some(packed)
}

fn decompress(packed: &[u8], length: usize) -> Result<Vec<u8>, String> {
    if length / MOST_SHRUNK > packed.len() {
        return Err(DAMAGED.into());
    }
    let mut bytes = vec![0; length];
    let mut inflate = Decompress::new(false);
    let state = inflate.decompress(packed, &mut bytes, FlushDecompress::Finish);
    let is_whole = matches!(state, Ok(flate2::Status::StreamEnd));
    if is_whole && inflate.total_out() == length as u64 {
        Ok(bytes)
    } else {
        Err(DAMAGED.into())
    }
}

/// Does the same work for all items, on several cores if that is worth it.
/// `size` is how many bytes an item has.
#[cfg_attr(target_arch = "wasm32", allow(unused_variables))]
fn for_all<T: Sync, R: Send>(
    items: &[T],
    size: impl Fn(&T) -> usize,
    work: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let cores = std::thread::available_parallelism().map_or(1, |count| count.get());
        let bytes = items.iter().map(size).fold(0, usize::saturating_add);
        let threads = cores.min(bytes / BYTES_PER_THREAD).min(items.len());
        let next = AtomicUsize::new(0);
        let take = || {
            let mine = std::iter::from_fn(|| {
                let index = next.fetch_add(1, Ordering::Relaxed);
                items.get(index).map(|item| (index, work(item)))
            });
            mine.collect::<Vec<_>>()
        };
        let mut done: Vec<(usize, R)> = std::thread::scope(|scope| {
            let helpers: Vec<_> = (1..threads).map(|_| scope.spawn(take)).collect();
            let mut done = take();
            for helper in helpers {
                done.extend(helper.join().expect("the work does not panic"));
            }
            done
        });
        done.sort_by_key(|(index, _)| *index);
        done.into_iter().map(|(_, result)| result).collect()
    }
    #[cfg(target_arch = "wasm32")]
    items.iter().map(work).collect()
}

/// The files of a pack. Models contain their parts.
pub fn read_pack(bytes: &[u8]) -> Result<Files, String> {
    if !bytes.starts_with(MAGIC) {
        return Err("this is not a pack of A Real Engine".into());
    }
    let mut rest = Rest(&bytes[MAGIC.len()..]);
    match rest.number()? {
        PLAIN_VERSION => read_plain(rest),
        VERSION => {
            let (all, checksum) = bytes.split_last_chunk().ok_or(DAMAGED)?;
            let mut crc = Crc::new();
            crc.update(all);
            if crc.sum() != u32::from_le_bytes(*checksum) {
                return Err(DAMAGED.into());
            }
            read_packed(rest)
        }
        version => Err(format!(
            "the pack has version {version}, but this program only knows versions up to \
             {VERSION}. The program and the pack are from different exports: export the game \
             again, and keep its files together"
        )),
    }
}

fn read_plain(mut rest: Rest) -> Result<Files, String> {
    let count = rest.number()?;
    let mut files = Vec::new();
    for _ in 0..count {
        let name = rest.name()?;
        let length = rest.length()?;
        files.push((name, rest.take(length)?.to_vec()));
    }
    Ok(files)
}

fn read_packed(mut rest: Rest) -> Result<Files, String> {
    let mut contents = Vec::new();
    for _ in 0..rest.number()? {
        let way = rest.byte()?;
        let length = rest.length()?;
        let inside = rest.length()?;
        contents.push((way, length, rest.take(inside)?));
    }
    let size = |(_, length, _): &(u8, usize, &[u8])| *length;
    let unpacked = for_all(&contents, size, |(way, length, inside)| match *way {
        AS_IT_IS if inside.len() == *length => Ok(inside.to_vec()),
        COMPRESSED => decompress(inside, *length),
        _ => Err(DAMAGED.to_string()),
    });
    let mut unpacked = unpacked.into_iter().collect::<Result<Vec<_>, _>>()?;

    let mut list = Vec::new();
    let mut uses = vec![0; unpacked.len()];
    for _ in 0..rest.number()? {
        let (kind, name) = (rest.byte()?, rest.name()?);
        let content = rest.number()? as usize;
        *uses.get_mut(content).ok_or(DAMAGED)? += 1;
        list.push((kind, name, content));
    }
    let (mut files, mut parts) = (Files::new(), Files::new());
    for (kind, name, content) in list {
        uses[content] -= 1;
        // Only what several files share is copied.
        let bytes = match uses[content] {
            0 => std::mem::take(&mut unpacked[content]),
            _ => unpacked[content].clone(),
        };
        match kind {
            FILE => files.push((name, bytes)),
            PART => parts.push((name, bytes)),
            _ => return Err(DAMAGED.into()),
        }
    }
    join_models(&mut files, &parts);
    Ok(files)
}

const DAMAGED: &str = "the pack is damaged, or was not copied completely. \
    Copy or download the game again";

/// What of a pack was not read yet.
struct Rest<'a>(&'a [u8]);

impl<'a> Rest<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8], String> {
        let (part, rest) = self.0.split_at_checked(length).ok_or(DAMAGED)?;
        self.0 = rest;
        Ok(part)
    }

    fn byte(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn number(&mut self) -> Result<u32, String> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes(bytes.try_into().expect("four bytes")))
    }

    fn length(&mut self) -> Result<usize, String> {
        let bytes = self.take(8)?;
        let length = u64::from_le_bytes(bytes.try_into().expect("eight bytes"));
        usize::try_from(length).map_err(|_| DAMAGED.into())
    }

    fn name(&mut self) -> Result<String, String> {
        let length = self.number()? as usize;
        String::from_utf8(self.take(length)?.to_vec()).map_err(|_| DAMAGED.into())
    }
}

/// The pack of the running program: a file next to it with the same name,
/// ending with `.pack`. This is how an exported game finds its files.
pub fn pack_of_program() -> Option<PathBuf> {
    let pack = pack_beside(&std::env::current_exe().ok()?);
    pack.is_file().then_some(pack)
}

/// Where the pack of a program is. Programs of Linux have no ending, so what
/// follows a dot there belongs to the name, as in "My game 1.5".
fn pack_beside(program: &Path) -> PathBuf {
    if !std::env::consts::EXE_SUFFIX.is_empty() {
        return program.with_extension(PACK_END);
    }
    let mut pack = program.as_os_str().to_owned();
    pack.push(".");
    pack.push(PACK_END);
    pack.into()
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

fn open_files(files: Files) -> Result<App, String> {
    let mut app = App::new();
    crate::add_files(&mut app, files)?;
    Ok(app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_finds_its_pack_when_its_name_has_a_dot() {
        let program = format!("My game 1.5{}", std::env::consts::EXE_SUFFIX);
        assert_eq!(
            pack_beside(Path::new(&program)),
            Path::new("My game 1.5.pack")
        );
    }

    fn file(name: &str, bytes: impl Into<Vec<u8>>) -> (String, Vec<u8>) {
        (name.to_string(), bytes.into())
    }

    /// Bytes that no compression makes smaller.
    fn noise(length: usize) -> Vec<u8> {
        let mut state = 1u32;
        let next = |_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        };
        (0..length).map(next).collect()
    }

    fn packed(files: &[(String, Vec<u8>)], parts: &[(String, Vec<u8>)]) -> Vec<u8> {
        let mut pack = Vec::new();
        write_pack(files, parts, &mut pack).unwrap();
        pack
    }

    fn some_files() -> Files {
        vec![
            file("project.ron", "()"),
            file("images/empty.png", ""),
            file("scenes/größe.scene.ron", "a line of a scene\n".repeat(500)),
            file("models/noise.glb", noise(5000)),
            file("sounds/song.ogg", noise(3000)),
            file("images/flat.png", vec![7; 4000]),
        ]
    }

    #[test]
    fn a_pack_gives_back_its_files() {
        let files = some_files();
        assert_eq!(read_pack(&packed(&files, &[])).unwrap(), files);
        assert_eq!(read_pack(&packed(&[], &[])).unwrap(), Files::new());
    }

    #[test]
    fn only_what_shrinks_is_compressed() {
        let text = "a line of a scene\n".repeat(500);
        assert!(compress("a.scene.ron", text.as_bytes()).unwrap().len() < 200);
        assert_eq!(compress("a.glb", &noise(5000)), None);
        assert_eq!(compress("a.glb", &[]), None);
        // It would shrink, but pictures are compressed already.
        assert_eq!(compress("A.PNG", &[7; 4000]), None);
    }

    #[test]
    fn the_same_content_is_packed_once() {
        let once = packed(&[file("a.png", noise(5000))], &[]);
        let files = [file("a.png", noise(5000)), file("b/a.png", noise(5000))];
        let twice = packed(&files, &[]);
        assert!(twice.len() < once.len() + 50);
        assert_eq!(read_pack(&twice).unwrap(), files);
    }

    #[test]
    fn a_damaged_pack_is_noticed() {
        let pack = packed(&some_files(), &[]);
        // Cut off anywhere, or with any byte changed.
        for length in 0..pack.len() {
            assert!(read_pack(&pack[..length]).is_err(), "{length}");
        }
        for index in (0..pack.len()).step_by(7) {
            let mut pack = pack.clone();
            pack[index] ^= 0x10;
            assert!(read_pack(&pack).is_err(), "{index}");
        }
        let problem = read_pack(&pack[..pack.len() - 1]).unwrap_err();
        assert!(problem.contains("damaged"), "{problem}");
        assert!(read_pack(b"something else").is_err());

        // Even with a checksum that fits, wrong numbers end in a message.
        let pack = packed(&some_files()[..3], &[]);
        for index in 12..pack.len() - 4 {
            let mut pack = pack.clone();
            pack[index] = 0xff;
            let end = pack.len() - 4;
            let mut crc = Crc::new();
            crc.update(&pack[..end]);
            pack[end..].copy_from_slice(&crc.sum().to_le_bytes());
            read_pack(&pack).ok();
        }
    }

    #[test]
    fn packs_of_other_versions_open_or_say_why() {
        let files = some_files();
        let mut old = MAGIC.to_vec();
        old.extend(1u32.to_le_bytes());
        old.extend((files.len() as u32).to_le_bytes());
        for (name, bytes) in &files {
            old.extend((name.len() as u32).to_le_bytes());
            old.extend(name.as_bytes());
            old.extend((bytes.len() as u64).to_le_bytes());
            old.extend(bytes);
        }
        assert_eq!(read_pack(&old).unwrap(), files);
        assert!(read_pack(&old[..old.len() - 1]).is_err());

        old[8] = 3;
        let problem = read_pack(&old).unwrap_err();
        assert!(problem.contains("export the game again"), "{problem}");
    }
}
