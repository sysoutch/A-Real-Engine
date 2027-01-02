//! Packs an exported game into a `.tar.gz`. An editor on Windows needs that to export for
//! Linux: files there say themselves whether they are programs, and folders of
//! Windows cannot keep it, nor do most `.zip` files.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use flate2::{write::GzEncoder, Compression};

/// What the name of a packed game ends with.
pub const ARCHIVE_END: &str = ".tar.gz";
/// Headers and files fill whole blocks.
const BLOCK: usize = 512;
/// Longer names get an entry of their own.
const LONGEST: usize = 100;
/// A size is written with eleven digits of eight.
const LARGEST: u64 = 0o77777777777;

/// Packs all files of `from` into the file `to`, inside a folder called `folder`.
/// `program` is the one that can be started.
pub fn pack(from: &Path, folder: &str, program: &str, to: &Path) -> io::Result<()> {
    let time = SystemTime::now().duration_since(UNIX_EPOCH);
    let mut writer = Writer {
        to: GzEncoder::new(BufWriter::new(File::create(to)?), Compression::default()),
        time: time.map_or(0, |time| time.as_secs()),
    };
    writer.folder(from, folder, program)?;
    writer.to.write_all(&[0; 2 * BLOCK])?;
    writer.to.finish()?.flush()
}

struct Writer<W: Write> {
    to: W,
    time: u64,
}

impl<W: Write> Writer<W> {
    fn folder(&mut self, from: &Path, name: &str, program: &str) -> io::Result<()> {
        self.header(&format!("{name}/"), b'5', 0o755, 0)?;
        let mut entries = std::fs::read_dir(from)?.collect::<io::Result<Vec<_>>>()?;
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let file = entry.file_name().to_string_lossy().into_owned();
            let inside = format!("{name}/{file}");
            if entry.file_type()?.is_dir() {
                self.folder(&entry.path(), &inside, "")?;
                continue;
            }
            let mut content = File::open(entry.path())?;
            let size = content.metadata()?.len();
            let mode = if file == program { 0o755 } else { 0o644 };
            self.header(&inside, b'0', mode, size)?;
            if io::copy(&mut content, &mut self.to)? != size {
                return Err(io::Error::other(format!("{file} changed meanwhile")));
            }
            self.fill(size)?;
        }
        Ok(())
    }

    /// Up to the end of a block.
    fn fill(&mut self, size: u64) -> io::Result<()> {
        let rest = size.next_multiple_of(BLOCK as u64) - size;
        self.to.write_all(&[0; BLOCK][..rest as usize])
    }

    fn header(&mut self, name: &str, kind: u8, mode: u64, size: u64) -> io::Result<()> {
        if size > LARGEST {
            return Err(io::Error::other(format!("{name} is too large")));
        }
        if name.len() > LONGEST {
            // The whole name comes before, as GNU tar does it, which all others read.
            let text = [name.as_bytes(), b"\0"].concat();
            self.header("././@LongLink", b'L', 0o644, text.len() as u64)?;
            self.to.write_all(&text)?;
            self.fill(text.len() as u64)?;
        }
        let mut header = [0; BLOCK];
        let mut put = |at: usize, text: &[u8]| header[at..at + text.len()].copy_from_slice(text);
        put(0, &name.as_bytes()[..name.len().min(LONGEST)]);
        put(100, format!("{mode:07o}").as_bytes());
        // The user and the group, who are nobody in particular.
        put(108, b"0000000");
        put(116, b"0000000");
        put(124, format!("{size:011o}").as_bytes());
        put(136, format!("{:011o}", self.time).as_bytes());
        put(148, b"        ");
        put(156, &[kind]);
        put(257, b"ustar  \0");
        let sum: u32 = header.iter().map(|byte| u32::from(*byte)).sum();
        header[148..155].copy_from_slice(format!("{sum:06o}\0").as_bytes());
        self.to.write_all(&header)
    }
}
