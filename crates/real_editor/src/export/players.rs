//! The players that an export needs and that the editor does not bring along: the one
//! for browsers, the larger ones with fast JavaScript, and the one for the other system.
//! They would make the download of the editor twice as large, and many never need them.
//!
//! Each is a file of its own in the release of the same version on GitHub, made by
//! `installer/pack_players.mjs`. The same script writes `players.json`, with their sizes
//! and checksums, which the installer puts next to the editor. So only what was
//! built together with this editor is ever taken. What was fetched stays on the
//! computer until a newer version takes its place.
//!
//! An editor built from source has no `players.json`, and finds what was built with it.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use flate2::read::GzDecoder;

use crate::library::entry::Listed;
use crate::library::fetch::{self, Source, Store, Wanted};
use crate::templates::starters::size;

/// Which players there are to fetch.
pub(super) const LIST: &str = "players.json";
pub(super) const WEB: &str = "web";
pub(super) const WINDOWS: &str = "windows";
pub(super) const WINDOWS_FAST: &str = "windows-fast";
pub(super) const LINUX: &str = "linux";
pub(super) const LINUX_FAST: &str = "linux-fast";

const VERSION: &str = env!("CARGO_PKG_VERSION");
const RELEASE: &[&str] = &[concat!(
    "https://github.com/sysoutch/A-Real-Engine/releases/download/v",
    env!("CARGO_PKG_VERSION")
)];
/// No player is near that large when it is unpacked.
const LARGEST: u64 = 1024 * 1024 * 1024;
/// How much of a checksum is in the name of a folder.
const SHORT: usize = 16;
const GLANCE: Duration = Duration::from_millis(30);
const STOPPED: &str = "The download was stopped, and nothing was exported.";

/// How far a download is, for the window that shows it and can stop it.
#[derive(Clone, Default)]
pub struct Progress(Arc<Shared>);

#[derive(Default)]
struct Shared {
    have: AtomicU64,
    /// Zero while nothing is downloaded.
    all: AtomicU64,
    stop: AtomicBool,
}

impl Progress {
    /// Bytes that are there, and all of them, while something is downloaded.
    pub fn download(&self) -> Option<(u64, u64)> {
        let all = self.0.all.load(Ordering::Relaxed);
        (all > 0).then(|| (self.0.have.load(Ordering::Relaxed).min(all), all))
    }

    /// Ends a download. What is being written is always finished.
    pub fn stop(&self) {
        self.0.stop.store(true, Ordering::Relaxed);
    }

    pub fn is_stopped(&self) -> bool {
        self.0.stop.load(Ordering::Relaxed)
    }

    fn set(&self, have: u64, all: u64) {
        self.0.have.store(have, Ordering::Relaxed);
        self.0.all.store(all, Ordering::Relaxed);
    }

    pub fn pretend(have: u64, all: u64) -> Self {
        let progress = Self::default();
        progress.set(have, all);
        progress
    }
}

/// What can be fetched, and where it is kept.
pub(super) struct Players {
    listed: Vec<Listed>,
    /// The folder of the editor. A file from the release that someone put there is taken
    /// without internet.
    beside: PathBuf,
    kept: PathBuf,
    source: Source,
}

impl Players {
    /// Those of this editor.
    pub fn usual() -> &'static Self {
        static USUAL: OnceLock<Players> = OnceLock::new();
        USUAL.get_or_init(|| {
            let beside = super::beside_editor("");
            let kept = Store::usual_folder().join("players");
            Self::new(beside, kept, Source::Release(RELEASE))
        })
    }

    pub fn new(beside: PathBuf, kept: PathBuf, source: Source) -> Self {
        let text = std::fs::read_to_string(beside.join(LIST)).unwrap_or_default();
        let listed = match text.is_empty() {
            true => Vec::new(),
            false => serde_json::from_str(&text).unwrap_or_else(|error| {
                log::error!("{LIST} next to the editor cannot be read: {error}");
                Vec::new()
            }),
        };
        Self {
            listed,
            beside,
            kept,
            source,
        }
    }

    fn named(&self, name: &str) -> Option<&Listed> {
        self.listed.iter().find(|one| one.path == name)
    }

    /// Where the files of a player are once it was fetched.
    fn place(&self, one: &Listed) -> PathBuf {
        let sum = &one.sha256[..one.sha256.len().min(SHORT)];
        self.kept.join(format!("{}-{sum}", one.path))
    }

    /// How much has to be downloaded before this player can be used.
    pub fn missing(&self, name: &str) -> Option<u64> {
        let one = self.named(name)?;
        let is_here = self.place(one).is_dir() || self.beside.join(file_name(name)).is_file();
        (!is_here).then_some(one.bytes)
    }

    /// The folder with a player, which is fetched if it is not here yet. `None` if this
    /// editor does not have it from a release.
    pub fn get(&self, name: &str, progress: &Progress) -> Result<Option<PathBuf>, String> {
        let Some(one) = self.named(name) else {
            return Ok(None);
        };
        let place = self.place(one);
        if place.is_dir() {
            return Ok(Some(place));
        }
        let near = std::fs::read(self.beside.join(file_name(name))).ok();
        let packed = match near.filter(|bytes| fetch::is_right(bytes, one)) {
            Some(bytes) => bytes,
            None => self.fetch(one, progress)?,
        };
        unpack(&packed, &place)
            .map_err(|error| format!("{} could not be unpacked: {error}", in_words(name)))?;
        self.forget_older(one);
        Ok(Some(place))
    }

    fn fetch(&self, one: &Listed, progress: &Progress) -> Result<Vec<u8>, String> {
        log::info!("downloading {} ({})", file_name(&one.path), size(one.bytes));
        let store = Store::new(self.kept.clone());
        let wanted = Wanted {
            address: file_name(&one.path),
            file: one.clone(),
        };
        let job = fetch::files(self.source.clone(), store.clone(), vec![wanted]);
        let result = loop {
            if progress.is_stopped() {
                // Until it has ended, or the next try would write the same file.
                job.stop();
                job.wait().ok();
                break Err(STOPPED.to_string());
            }
            progress.set(job.have(), one.bytes);
            if let Some(result) = job.result() {
                break result.map_err(|problem| not_fetched(&one.path, &problem));
            }
            std::thread::sleep(GLANCE);
        };
        progress.set(0, 0);
        result?;
        let bytes = store.read(one);
        // Its content is unpacked in a moment.
        store.remove(one);
        bytes.ok_or_else(|| "The player got lost on this computer. Try again.".into())
    }

    /// Players of other versions, which take much room.
    fn forget_older(&self, one: &Listed) {
        let place = self.place(one);
        let folders = std::fs::read_dir(&self.kept)
            .into_iter()
            .flatten()
            .flatten();
        for folder in folders.map(|entry| entry.path()) {
            let name = folder.file_name().unwrap_or_default().to_string_lossy();
            let same = name
                .rsplit_once('-')
                .is_some_and(|(name, _)| name == one.path);
            if same && folder != place {
                std::fs::remove_dir_all(&folder).ok();
            }
        }
    }
}

/// The name of a player's file in a release.
fn file_name(name: &str) -> String {
    format!("a-real-engine-{VERSION}-player-{name}.tar.gz")
}

fn in_words(name: &str) -> &'static str {
    match name {
        WEB => "The player for browsers",
        WINDOWS => "The player for Windows",
        LINUX => "The player for Linux",
        _ => "The player with fast JavaScript",
    }
}

fn not_fetched(name: &str, problem: &str) -> String {
    let without = match name {
        WINDOWS_FAST | LINUX_FAST => {
            " Or untick Fast JavaScript: then the game is exported without this download."
        }
        _ => "",
    };
    format!(
        "{} is needed once, and could not be downloaded. {problem}{without}\n\n\
         On a computer without internet: get {} from {}, and put it next to the editor's program.",
        in_words(name),
        file_name(name),
        RELEASE[0].replace("/download/", "/tag/"),
    )
}

/// Writes the files of a `.tar.gz` into a folder, which is only there if all went well.
fn unpack(packed: &[u8], to: &Path) -> std::io::Result<()> {
    let part = to.with_extension(format!("part{}", std::process::id()));
    std::fs::remove_dir_all(&part).ok();
    let written = unpack_into(packed, &part).and_then(|()| std::fs::rename(&part, to));
    if written.is_err() {
        std::fs::remove_dir_all(&part).ok();
        // Another window of the editor was faster.
        if to.is_dir() {
            return Ok(());
        }
    }
    written
}

/// A tar has a header of 512 bytes before each file, and files fill whole blocks.
fn unpack_into(packed: &[u8], folder: &Path) -> std::io::Result<()> {
    const BLOCK: usize = 512;
    let broken = || std::io::Error::new(std::io::ErrorKind::InvalidData, "the file is damaged");
    let mut bytes = Vec::new();
    GzDecoder::new(packed)
        .take(LARGEST)
        .read_to_end(&mut bytes)?;
    let mut rest = &bytes[..];
    while rest.first().is_some_and(|first| *first != 0) {
        let (header, after) = rest.split_at_checked(BLOCK).ok_or_else(broken)?;
        let text = |from: usize, to: usize| {
            let field = &header[from..to];
            let end = field.iter().position(|byte| *byte == 0);
            std::str::from_utf8(&field[..end.unwrap_or(field.len())]).unwrap_or_default()
        };
        let number = |from, to| usize::from_str_radix(text(from, to).trim(), 8);
        let (name, mode) = (text(0, 100), number(100, 108));
        let size = number(124, 136).map_err(|_| broken())?;
        // Nothing may be written outside of the folder.
        let parts = Path::new(name).components();
        let inside = |part| matches!(part, std::path::Component::Normal(_));
        if name.is_empty() || !parts.clone().all(inside) {
            return Err(broken());
        }
        let content = after.get(..size).ok_or_else(broken)?;
        let to = folder.join(name);
        std::fs::create_dir_all(to.parent().unwrap_or(folder))?;
        std::fs::write(&to, content)?;
        #[cfg(unix)]
        if mode.is_ok_and(|mode| mode & 0o111 != 0) {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&to, std::fs::Permissions::from_mode(0o755))?;
        }
        #[cfg(not(unix))]
        let _ = mode;
        rest = after
            .get(size.next_multiple_of(BLOCK)..)
            .ok_or_else(broken)?;
    }
    match folder.is_dir() {
        true => Ok(()),
        false => Err(broken()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::updates::hash_of;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("real_players_{}_{name}", std::process::id());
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

    /// Packs players as a release does. Needs Node.js, as the installer does.
    fn pack(from: &Path, to: &Path) -> bool {
        let script = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../installer/pack_players.mjs"
        );
        let mut command = std::process::Command::new("node");
        command.arg(script).arg(to);
        command.arg(format!("{WEB}={}", from.display()));
        command.status().is_ok_and(|status| status.success())
    }

    #[test]
    fn a_player_is_fetched_once_and_replaces_older_ones() {
        let folder = Folder::new("fetch");
        let [made, release, editor, kept] =
            ["made", "release", "editor", "kept"].map(|name| folder.0.join(name));
        std::fs::create_dir_all(made.join("csharp/libraries")).unwrap();
        std::fs::create_dir_all(&editor).unwrap();
        let program: Vec<u8> = (0..2000u32).flat_map(|n| n.to_le_bytes()).collect();
        std::fs::write(made.join("game_bg.wasm"), &program).unwrap();
        std::fs::write(made.join("csharp/libraries/Empty.dll"), "").unwrap();
        std::fs::write(made.join("game.js"), [b'x'; 512]).unwrap();
        if !pack(&made, &release) {
            println!("not checked, because Node.js is missing");
            return;
        }
        std::fs::rename(release.join(LIST), editor.join(LIST)).unwrap();
        let source = Source::Folder(release.clone());
        let players = Players::new(editor.clone(), kept.clone(), source);
        let older = kept.join(format!("{WEB}-0123"));
        let other = kept.join(format!("{WEB}-fast-0123"));
        for folder in [&older, &other] {
            std::fs::create_dir_all(folder).unwrap();
        }

        let size = std::fs::metadata(release.join(file_name(WEB)))
            .unwrap()
            .len();
        assert_eq!(players.missing(WEB), Some(size));
        assert_eq!(players.get(LINUX_FAST, &Progress::default()), Ok(None));
        let stopped = Progress::default();
        stopped.stop();
        assert_eq!(players.get(WEB, &stopped), Err(STOPPED.into()));
        let place = players.get(WEB, &Progress::default()).unwrap().unwrap();
        assert_eq!(std::fs::read(place.join("game_bg.wasm")).unwrap(), program);
        assert_eq!(std::fs::read(place.join("game.js")).unwrap(), [b'x'; 512]);
        let empty = std::fs::read(place.join("csharp/libraries/Empty.dll"));
        assert_eq!(empty.unwrap(), b"");
        assert!(!older.exists() && other.exists());
        assert_eq!(players.missing(WEB), None);

        // From now on without a connection.
        let file = release.join(file_name(WEB));
        std::fs::rename(&file, editor.join(file_name(WEB))).unwrap();
        assert!(players.get(WEB, &Progress::default()).unwrap().is_some());
        // Or with the file next to the editor.
        std::fs::remove_dir_all(&kept).unwrap();
        assert_eq!(players.missing(WEB), None);
        assert!(players.get(WEB, &Progress::default()).unwrap().is_some());
        // But never with one of another build.
        std::fs::remove_dir_all(&kept).unwrap();
        std::fs::write(editor.join(file_name(WEB)), "another").unwrap();
        let problem = players.get(WEB, &Progress::default()).unwrap_err();
        assert!(problem.contains("releases/tag/v"), "{problem}");
        assert!(!kept.join("files").exists() || players.missing(WEB).is_none());
    }

    #[test]
    fn nothing_is_written_outside() {
        let folder = Folder::new("outside");
        for name in ["../up", "/root", "a/../../up"] {
            let mut tar = vec![0u8; 512];
            tar[..name.len()].copy_from_slice(name.as_bytes());
            tar[124..135].copy_from_slice(b"00000000000");
            let mut packed = flate2::write::GzEncoder::new(Vec::new(), Default::default());
            std::io::Write::write_all(&mut packed, &tar).unwrap();
            let to = folder.0.join("player");
            assert!(unpack(&packed.finish().unwrap(), &to).is_err(), "{name}");
            assert!(!to.exists() && !folder.0.join("up").exists());
        }
    }

    /// `cargo quick -p real_editor -- --ignored files_come` needs the internet.
    #[test]
    #[ignore = "downloads from GitHub"]
    fn files_come_from_a_release() {
        const FROM: &[&str] =
            &["https://github.com/sysoutch/A-Real-Engine/releases/download/v0.7.0"];
        // GitHub sends on to another server for it.
        let sums = "a-real-engine-0.7.0-setup.exe.sha256";
        let bytes = crate::updates::curl()
            .args(["--silent", "--location", &format!("{}/{sums}", FROM[0])])
            .stdout(std::process::Stdio::piped())
            .output()
            .unwrap()
            .stdout;
        let file = Listed {
            path: sums.into(),
            bytes: bytes.len() as u64,
            sha256: hash_of(&bytes).unwrap(),
        };
        let folder = Folder::new("release");
        let store = Store::new(folder.0.clone());
        let wanted = Wanted {
            address: sums.into(),
            file: file.clone(),
        };
        let fetch = |source| fetch::files(source, store.clone(), vec![wanted.clone()]).wait();
        assert!(fetch(Source::Servers(FROM)).is_err());
        fetch(Source::Release(FROM)).unwrap();
        assert!(store.has(&file));
    }
}
