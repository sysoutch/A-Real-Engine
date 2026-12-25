//! Downloads an installer in the background and checks it.
//!
//! `curl` writes into a file that ends in `.part`. What is there stays when the
//! connection breaks, the user stops it or the editor closes, and the next try
//! goes on from there. Only a file with the size and the SHA-256 that the
//! website names gets its real name.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::look::agent;
use super::release::{Release, Source};
use super::system::{curl, free_space, hash_of};

/// What has to stay free besides the download: room to unpack and install it.
pub const SPARE: u64 = 400_000_000;
/// How long to wait before each new try, in seconds. The count starts anew
/// whenever more of the file arrived.
const PAUSES: [u64; 6] = [1, 2, 4, 8, 15, 30];
/// A connection that brings nothing for this many seconds is broken.
const SILENCE: &str = "20";
const GLANCE: Duration = Duration::from_millis(100);

// What `curl` ends with.
const HTTP_ERROR: i32 = 22;
const CANNOT_WRITE: i32 = 23;
const CANNOT_GO_ON: [i32; 2] = [33, 36];

/// Why there is no new version yet.
#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    /// Bytes that are needed.
    NoRoom(u64),
    Connection,
    /// GitHub does not have the file.
    NotThere,
    /// Not the file that was released. It was deleted.
    Wrong,
    /// Another window of the editor downloads it already.
    Busy,
    /// Another window of the editor is open, perhaps with this project.
    OtherWindow(Option<String>),
    /// The installer did not start.
    NotStarted,
    /// Anything else, in the words of Windows.
    Other(String),
}

#[derive(Debug, PartialEq)]
pub enum End {
    Done(PathBuf),
    Stopped,
    Failed(Problem),
}

/// A download that is under way. Dropping it stops it.
pub struct Job {
    have: Arc<AtomicU64>,
    waits: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    end: Receiver<End>,
}

/// Where the thread of a job tells how far it is.
struct Work {
    release: Release,
    address: String,
    protocols: &'static str,
    folder: PathBuf,
    have: Arc<AtomicU64>,
    waits: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
}

impl Job {
    pub fn start(release: &Release, source: &Source, folder: &Path) -> Self {
        let (sender, end) = channel();
        let (have, waits, stop) = Default::default();
        let job = Self {
            have,
            waits,
            stop,
            end,
        };
        let work = Work {
            release: release.clone(),
            address: source.setup(release),
            protocols: source.protocols(),
            folder: folder.into(),
            have: job.have.clone(),
            waits: job.waits.clone(),
            stop: job.stop.clone(),
        };
        std::thread::spawn(move || sender.send(work.run()).ok());
        job
    }

    /// Bytes that are there.
    pub fn have(&self) -> u64 {
        self.have.load(Ordering::Relaxed)
    }

    /// Whether the connection is broken and the next try comes soon.
    pub fn waits(&self) -> bool {
        self.waits.load(Ordering::Relaxed)
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub fn end(&self) -> Option<End> {
        self.end.try_recv().ok()
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        self.stop();
        // `curl` would go on after the editor closed. Its thread stops it.
        self.end.recv_timeout(Duration::from_secs(2)).ok();
    }
}

fn part_of(file: &Path) -> PathBuf {
    file.with_extension("exe.part")
}

/// How much of an installer is there already.
pub fn part_there(release: &Release, folder: &Path) -> u64 {
    let file = folder.join(release.file_name());
    size(&file).max(size(&part_of(&file))).min(release.bytes)
}

fn size(file: &Path) -> u64 {
    std::fs::metadata(file).map_or(0, |data| data.len())
}

/// Whether a file is the one that was released. The answer holds as long as
/// the returned file is open: nobody can write to it until then.
pub fn checked(file: &Path, release: &Release) -> Result<File, Problem> {
    let other = |error: std::io::Error| Problem::Other(error.to_string());
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const OTHERS_MAY_READ: u32 = 1;
        options.share_mode(OTHERS_MAY_READ);
    }
    let mut open = options.open(file).map_err(other)?;
    let mut bytes = Vec::new();
    // One byte more is enough to see that it is too large.
    let most = release.bytes + 1;
    std::io::Read::read_to_end(&mut std::io::Read::take(&mut open, most), &mut bytes)
        .map_err(other)?;
    let right = release.can_be_checked()
        && bytes.len() as u64 == release.bytes
        && hash_of(&bytes).is_some_and(|hash| hash == release.sha256);
    if right {
        return Ok(open);
    }
    drop(open);
    std::fs::remove_file(file).map_err(other)?;
    Err(Problem::Wrong)
}

/// Lets only one window of the editor download at a time.
fn lock(folder: &Path) -> Option<File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(0);
    }
    options.open(folder.join("lock")).ok()
}

/// Deletes installers of other versions.
pub fn tidy(folder: &Path, keep: Option<&Release>) {
    let keep = keep.map(Release::file_name);
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let ours = name.starts_with("a-real-engine-");
        let kept = keep.as_ref().is_some_and(|keep| name.starts_with(keep));
        if ours && !kept {
            std::fs::remove_file(entry.path()).ok();
        }
    }
}

impl Work {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn run(&self) -> End {
        match self.load() {
            Ok(Some(file)) => End::Done(file),
            Ok(None) => End::Stopped,
            Err(problem) => End::Failed(problem),
        }
    }

    fn load(&self) -> Result<Option<PathBuf>, Problem> {
        std::fs::create_dir_all(&self.folder).map_err(|error| Problem::Other(error.to_string()))?;
        let _lock = lock(&self.folder).ok_or(Problem::Busy)?;
        tidy(&self.folder, Some(&self.release));
        let file = self.folder.join(self.release.file_name());
        let part = part_of(&file);
        if file.exists() {
            self.have.store(self.release.bytes, Ordering::Relaxed);
            if checked(&file, &self.release).is_ok() {
                return Ok(Some(file));
            }
        }
        if size(&part) > self.release.bytes {
            std::fs::remove_file(&part).ok();
        }
        self.have.store(size(&part), Ordering::Relaxed);
        let needed = self.release.bytes - size(&part) + SPARE;
        if free_space(&self.folder).is_some_and(|free| free < needed) {
            return Err(Problem::NoRoom(needed));
        }
        let mut tries = 0;
        while size(&part) < self.release.bytes {
            let before = size(&part);
            let Some(code) = self.fetch(&part)? else {
                return Ok(None);
            };
            let now = size(&part);
            if code == 0 {
                // All there is, right or not.
                break;
            }
            if code == CANNOT_WRITE {
                return Err(Problem::NoRoom(self.release.bytes - now + SPARE));
            }
            if CANNOT_GO_ON.contains(&code) {
                std::fs::remove_file(&part).ok();
            }
            if now > before {
                tries = 0;
            }
            log::warn!("the download broke off after {now} bytes (curl {code})");
            // A server that is there and says no will hardly change its mind.
            let most = if code == HTTP_ERROR { 2 } else { PAUSES.len() };
            if tries >= most {
                return Err(match code {
                    HTTP_ERROR => Problem::NotThere,
                    _ => Problem::Connection,
                });
            }
            self.waits.store(true, Ordering::Relaxed);
            let since = Instant::now();
            while since.elapsed() < Duration::from_secs(PAUSES[tries]) {
                if self.stopped() {
                    return Ok(None);
                }
                std::thread::sleep(GLANCE);
            }
            tries += 1;
        }
        self.have.store(size(&part), Ordering::Relaxed);
        checked(&part, &self.release)?;
        std::fs::rename(&part, &file).map_err(|error| Problem::Other(error.to_string()))?;
        Ok(Some(file))
    }

    /// Runs `curl` until it ends, and returns what it ended with. `None` if
    /// the user stopped it.
    fn fetch(&self, part: &Path) -> Result<Option<i32>, Problem> {
        let mut child = curl()
            .args(["--fail", "--silent", "--location", "--max-redirs", "5"])
            .args(["--proto", self.protocols, "--proto-redir", self.protocols])
            .args(["--connect-timeout", "15"])
            .args(["--speed-limit", "1", "--speed-time", SILENCE])
            .args(["--user-agent", &agent()])
            .args(["--continue-at", "-", "--output"])
            .arg(part)
            .arg(&self.address)
            .spawn()
            .map_err(|error| Problem::Other(format!("curl does not start: {error}")))?;
        let end = |child: &mut Child| {
            child.kill().ok();
            child.wait().ok();
        };
        let before = size(part);
        loop {
            let now = size(part);
            self.have.store(now, Ordering::Relaxed);
            if now > before {
                self.waits.store(false, Ordering::Relaxed);
            }
            if self.stopped() {
                end(&mut child);
                return Ok(None);
            }
            if now > self.release.bytes {
                end(&mut child);
                std::fs::remove_file(part).ok();
                return Err(Problem::Wrong);
            }
            match child.try_wait() {
                Ok(Some(status)) => return Ok(Some(status.code().unwrap_or(-1))),
                Ok(None) => std::thread::sleep(GLANCE),
                Err(error) => {
                    end(&mut child);
                    return Err(Problem::Other(error.to_string()));
                }
            }
        }
    }
}
