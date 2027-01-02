//! Gets files of the library and keeps them on this computer.
//!
//! A file is kept under its checksum, so it is fetched once, and what was
//! fetched works without a connection. The servers are written into the
//! program; none is ever taken from what was read. The starter projects of the hub
//! (`templates/starters.rs`) come the same way.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::entry::{Entry, Index, Listed};
use crate::updates::{agent, curl, hash_of};

/// The own server, and the repository in case that one does not answer.
pub const SERVERS: &[&str] = &[
    "https://assets.arealengine.com",
    "https://raw.githubusercontent.com/sysoutch/A-Real-Engine-Assets/main",
];
pub const INDEX: &str = "index.json";
/// The folder of the repository with an own folder for each entry.
pub const ENTRIES: &str = "entries";
const LARGEST_INDEX: &str = "8000000";
/// Files that one `curl` gets over the same connection.
const AT_ONCE: usize = 12;
/// `curl` is ended when nothing arrives for so long, should it not notice by itself.
const SILENCE: Duration = Duration::from_secs(25);
const GLANCE: Duration = Duration::from_millis(30);

/// Where the library is.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// Each is asked for what the ones before it did not have.
    Servers(&'static [&'static str]),
    /// A release on GitHub, which sends on to another server for its files.
    Release(&'static [&'static str]),
    /// A folder with the repository, for tests and for those who add to it.
    Folder(PathBuf),
}

/// A file that is wanted: where it is on a server, and what it has to be.
#[derive(Debug, Clone, PartialEq)]
pub struct Wanted {
    pub address: String,
    pub file: Listed,
}

impl Wanted {
    pub fn of(entry: &Entry) -> impl Iterator<Item = Self> + '_ {
        entry.files.iter().map(|file| Self::from(&entry.id, file))
    }

    pub fn from(id: &str, file: &Listed) -> Self {
        Self {
            address: format!("{ENTRIES}/{id}/{}", file.path),
            file: file.clone(),
        }
    }

    /// The address without spaces and other signs that mean something in one.
    fn link(&self, server: &str) -> String {
        let mut link = format!("{server}/");
        for byte in self.address.bytes() {
            match byte {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b'.' | b'-' | b'_' => {
                    link.push(byte as char)
                }
                other => link.push_str(&format!("%{other:02X}")),
            }
        }
        link
    }
}

/// The files that were fetched so far.
#[derive(Debug, Clone)]
pub struct Store(PathBuf);

impl Store {
    pub fn new(folder: PathBuf) -> Self {
        Self(folder)
    }

    pub fn usual() -> Self {
        Self(Self::usual_folder().join("library"))
    }

    /// Where the engine keeps what it fetched.
    pub fn usual_folder() -> PathBuf {
        let named = |name: &str| std::env::var_os(name).map(PathBuf::from);
        let base = named("LOCALAPPDATA")
            .or_else(|| named("XDG_CACHE_HOME"))
            .or_else(|| Some(named("HOME")?.join(".cache")))
            .unwrap_or_else(std::env::temp_dir);
        base.join("A Real Engine")
    }

    fn place(&self, file: &Listed) -> PathBuf {
        self.0.join("files").join(&file.sha256)
    }

    /// The content of a file, if it is here and still what it should be.
    pub fn read(&self, file: &Listed) -> Option<Vec<u8>> {
        let place = self.place(file);
        let size = std::fs::metadata(&place).ok()?.len();
        let bytes = (size == file.bytes)
            .then(|| std::fs::read(&place).ok())
            .flatten()?;
        if is_right(&bytes, file) {
            return Some(bytes);
        }
        std::fs::remove_file(&place).ok();
        None
    }

    /// Without a look at its content.
    pub fn has(&self, file: &Listed) -> bool {
        std::fs::metadata(self.place(file)).is_ok_and(|data| data.len() == file.bytes)
    }

    pub fn remove(&self, file: &Listed) {
        std::fs::remove_file(self.place(file)).ok();
    }

    fn keep(&self, file: &Listed, bytes: &[u8]) -> Result<(), String> {
        write_whole(&self.place(file), bytes)
    }

    /// The list as it was when it was last fetched.
    pub fn index(&self) -> Option<Index> {
        let text = std::fs::read_to_string(self.0.join(INDEX)).ok()?;
        Index::read(&text).ok()
    }
}

/// Written next to it first, so that no half file is ever taken for a whole.
fn write_whole(place: &Path, bytes: &[u8]) -> Result<(), String> {
    let write = || {
        std::fs::create_dir_all(place.parent().unwrap_or(place))?;
        let part = place.with_extension(format!("part{}", std::process::id()));
        std::fs::write(&part, bytes)?;
        std::fs::rename(&part, place)
    };
    write().map_err(|error| format!("could not write {}: {error}", place.display()))
}

pub fn is_right(bytes: &[u8], file: &Listed) -> bool {
    bytes.len() as u64 == file.bytes && hash_of(bytes).is_some_and(|hash| hash == file.sha256)
}

/// Something that is fetched in the background. Dropping it stops it.
pub struct Job<T> {
    end: Receiver<Result<T, String>>,
    stop: Arc<AtomicBool>,
    have: Arc<AtomicU64>,
}

impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl<T: Send + 'static> Job<T> {
    fn start(
        work: impl FnOnce(&AtomicBool, &AtomicU64) -> Result<T, String> + Send + 'static,
    ) -> Self {
        let (sender, end) = channel();
        let (stop, have) = (Arc::<AtomicBool>::default(), Arc::<AtomicU64>::default());
        let job = Self {
            end,
            stop: stop.clone(),
            have: have.clone(),
        };
        std::thread::spawn(move || sender.send(work(&stop, &have)).ok());
        job
    }

    /// What came out, once it is over.
    pub fn result(&self) -> Option<Result<T, String>> {
        match self.end.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("it ended early".into())),
        }
    }

    /// Lets it end early.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// Stays here until it is over.
    pub fn wait(&self) -> Result<T, String> {
        self.end
            .recv()
            .unwrap_or_else(|_| Err("it ended early".into()))
    }

    /// Bytes that are there.
    pub fn have(&self) -> u64 {
        self.have.load(Ordering::Relaxed)
    }
}

/// Fetches the list.
pub fn index(source: Source, store: Store) -> Job<Index> {
    Job::start(move |stop, _| {
        let mut problem = String::new();
        let texts = match &source {
            Source::Folder(folder) => vec![std::fs::read_to_string(folder.join(INDEX))
                .map_err(|error| format!("{}: {error}", folder.join(INDEX).display()))],
            // One after the other, and only as many as needed.
            Source::Servers(_) | Source::Release(_) => Vec::new(),
        };
        let mut look = |text: Result<String, String>| match text
            .and_then(|text| Index::read(&text).map(|index| (text, index)))
        {
            Ok((text, index)) => {
                write_whole(&store.0.join(INDEX), text.as_bytes()).ok();
                Some(index)
            }
            Err(error) => {
                problem = error;
                None
            }
        };
        for text in texts {
            if let Some(index) = look(text) {
                return Ok(index);
            }
        }
        if let Source::Servers(servers) = source {
            for server in servers {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                if let Some(index) = look(read_index(server)) {
                    return Ok(index);
                }
            }
        }
        log::warn!("the library's list could not be read: {problem}");
        Err("There is no connection to the library.".into())
    })
}

fn read_index(server: &str) -> Result<String, String> {
    let output = usual_curl()
        .args(["--max-time", "15", "--max-filesize", LARGEST_INDEX])
        .arg(format!("{server}/{INDEX}"))
        .stdout(Stdio::piped())
        .output()
        .map_err(|error| format!("curl does not start: {error}"))?;
    if !output.status.success() {
        return Err(format!("{server} did not answer ({})", output.status));
    }
    String::from_utf8(output.stdout).map_err(|error| error.to_string())
}

/// Never follows to another address.
fn usual_curl() -> std::process::Command {
    let mut command = curl();
    command
        .args(["--fail", "--silent", "--proto", "=https"])
        .args(["--connect-timeout", "8", "--user-agent", &agent()]);
    command
}

/// Fetches files that are not here yet.
pub fn files(source: Source, store: Store, wanted: Vec<Wanted>) -> Job<()> {
    Job::start(move |stop, have| {
        let mut missing: Vec<Wanted> = Vec::new();
        for one in wanted {
            if missing
                .iter()
                .any(|other| other.file.sha256 == one.file.sha256)
            {
                continue;
            }
            match store.read(&one.file) {
                Some(_) => {
                    have.fetch_add(one.file.bytes, Ordering::Relaxed);
                }
                None => missing.push(one),
            }
        }
        let (servers, sends_on) = match source {
            Source::Servers(servers) => (servers, false),
            Source::Release(servers) => (servers, true),
            Source::Folder(folder) => {
                for one in &missing {
                    let bytes = std::fs::read(folder.join(&one.address))
                        .map_err(|error| format!("{}: {error}", one.address))?;
                    take(&store, one, &bytes, have)?;
                }
                return Ok(());
            }
        };
        if missing.is_empty() {
            return Ok(());
        }
        for server in servers {
            for some in missing.chunks(AT_ONCE) {
                let kept = fetch((server, sends_on), some, &store, stop, have)?;
                if kept == 0 {
                    // It is not there, or has another version.
                    break;
                }
            }
            missing.retain(|one| !store.has(&one.file));
            if missing.is_empty() {
                return Ok(());
            }
        }
        let names: Vec<&str> = missing.iter().map(|one| one.address.as_str()).collect();
        log::warn!("not fetched: {}", names.join(", "));
        Err("Check the connection to the internet and try again in a moment.".into())
    })
}

/// Keeps a file if it is the right one.
fn take(store: &Store, one: &Wanted, bytes: &[u8], have: &AtomicU64) -> Result<(), String> {
    if !is_right(bytes, &one.file) {
        return Err(format!("{} is not what the list says", one.address));
    }
    store.keep(&one.file, bytes)?;
    have.fetch_add(one.file.bytes, Ordering::Relaxed);
    Ok(())
}

/// Gets what this server has, and returns how many files that were. Only a disk that takes nothing is an error:
/// what is still missing is asked from the next server. With `sends_on`, the server may name
/// another address for a file.
fn fetch(
    (server, sends_on): (&str, bool),
    some: &[Wanted],
    store: &Store,
    stop: &AtomicBool,
    have: &AtomicU64,
) -> Result<usize, String> {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let folder = store.0.join(format!("new-{}-{count}", std::process::id()));
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let mut command = usual_curl();
    let largest = some.iter().map(|one| one.file.bytes).max().unwrap_or(0);
    command
        .args(["--speed-limit", "1", "--speed-time", "15"])
        .args(["--max-filesize", &largest.to_string()]);
    if sends_on {
        command
            .args(["--location", "--max-redirs", "5", "--proto-redir", "=https"])
            .args(["--retry", "3"]);
    }
    for (index, one) in some.iter().enumerate() {
        command.arg("--output").arg(folder.join(index.to_string()));
        command.arg(one.link(server));
    }
    let before = have.load(Ordering::Relaxed);
    let arrived = || {
        let sizes = (0..some.len()).map(|index| {
            let file = std::fs::metadata(folder.join(index.to_string()));
            file.map_or(0, |file| file.len())
        });
        sizes.sum::<u64>()
    };
    let mut run = || {
        let mut child = command
            .spawn()
            .map_err(|error| format!("curl does not start: {error}"))?;
        let mut last = (0, Instant::now());
        loop {
            if stop.load(Ordering::Relaxed) {
                child.kill().ok();
                child.wait().ok();
                return Err("stopped".to_string());
            }
            match child.try_wait() {
                Ok(None) => {
                    let now = arrived();
                    have.store(before + now, Ordering::Relaxed);
                    if now != last.0 {
                        last = (now, Instant::now());
                    } else if last.1.elapsed() > SILENCE {
                        log::warn!("{server} went silent");
                        child.kill().ok();
                        child.wait().ok();
                        break;
                    }
                    std::thread::sleep(GLANCE);
                }
                Ok(Some(_)) => break,
                Err(error) => return Err(error.to_string()),
            }
        }
        for (index, one) in some.iter().enumerate() {
            let Ok(bytes) = std::fs::read(folder.join(index.to_string())) else {
                continue;
            };
            if is_right(&bytes, &one.file) {
                take(store, one, &bytes, have)?;
            } else {
                log::warn!("{server} has another {}", one.address);
            }
        }
        Ok(())
    };
    let result = run();
    // From here on, only what was kept counts.
    let kept: Vec<_> = some.iter().filter(|one| store.has(&one.file)).collect();
    let bytes: u64 = kept.iter().map(|one| one.file.bytes).sum();
    have.store(before + bytes, Ordering::Relaxed);
    // Only what was written here a moment ago.
    std::fs::remove_dir_all(&folder).ok();
    result.map(|()| kept.len())
}
