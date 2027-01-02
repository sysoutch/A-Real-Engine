//! New versions of the engine: whether there is one, its download and its
//! installation. The hub and an open project show the same.
//!
//! At most once a day, and only if the user did not turn it off, the editor
//! reads one small file from the website, which names the newest version.
//! Nothing about the user or their projects is sent. Nothing is downloaded or
//! installed without a click. What this protects against, and what not, is in
//! `memory-bank/decisions.md`.

mod download;
mod install;
mod look;
mod release;
mod system;
#[cfg(all(test, windows))]
mod tests;
mod view;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use real_mcp::Update;

use crate::hub::{change_settings, settings};
pub use download::Problem;
use download::{End, Job};
pub use look::agent;
use release::Source;
pub use release::{is_newer, own_version, Release};
pub use system::{curl, hash_of, For};
pub use view::{covers, hub_check, hub_entry, hub_version, section, sign, ABOUT};

/// Seconds between two looks, and how long "Later" lasts.
const EVERY: u64 = 20 * 60 * 60;

/// The hub and the open project have the same one.
pub type Shared = Rc<RefCell<Updates>>;

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |time| time.as_secs())
}

/// How far a new version is.
#[derive(Debug, Clone, PartialEq)]
pub enum Stage {
    /// It is out, or nothing is known.
    Found,
    /// `true` while the connection is broken.
    Loading(u64, bool),
    /// All of it is there and is being checked.
    Checking,
    Stopped(u64),
    Failed(Problem),
    /// Downloaded and checked.
    Ready(PathBuf),
    /// The installer starts, and the editor closes in a moment.
    Starting,
    /// This is the new version, opened by the installer.
    Updated,
    /// The installer opened the editor again, but it is still the old version.
    NotInstalled,
}

/// What the last look came to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Said {
    Newest,
    NoAnswer,
}

pub struct Updates {
    /// Nothing is read, remembered or downloaded, in tests and pictures.
    quiet: bool,
    source: Source,
    folder: Option<PathBuf>,
    /// Whether the installer put this program where it is, and for whom.
    /// Only then can it replace itself.
    pub installed: Option<For>,
    /// Whether the website is asked now and then.
    pub looks: bool,
    /// The version that is shown, if any.
    pub release: Option<Release>,
    pub stage: Stage,
    /// The user does not want to hear of the release now.
    hidden: bool,
    look: Option<look::Look>,
    by_hand: bool,
    /// With the time of the day.
    said: Option<(Said, String)>,
    /// The user asked in the menu of a project, so the answer gets a card.
    asked: bool,
    job: Option<Job>,
    start: Option<install::Start>,
    /// The project to open again.
    project: Option<PathBuf>,
    /// Whether the card is open, and whether it opens in the next frame. A
    /// click that opened it at once would also close it.
    open: bool,
    opens: bool,
    /// The note of the version before is read, and can go.
    noted: bool,
}

impl Updates {
    pub fn shared(quiet: bool) -> Shared {
        Rc::new(RefCell::new(Self::new(quiet)))
    }

    fn new(quiet: bool) -> Self {
        let mut updates = Self {
            quiet,
            source: Source::usual(),
            folder: None,
            installed: None,
            looks: false,
            release: None,
            stage: Stage::Found,
            hidden: false,
            look: None,
            by_hand: false,
            said: None,
            asked: false,
            job: None,
            start: None,
            project: None,
            open: false,
            opens: false,
            noted: false,
        };
        if quiet {
            return updates;
        }
        let kept = settings();
        updates.installed = system::installed();
        updates.folder = std::env::var_os("LOCALAPPDATA")
            .map(|base| Path::new(&base).join("A Real Engine").join("updates"));
        updates.looks = kept.look_for_updates;
        if kept.look_for_updates && now().saturating_sub(kept.looked) >= EVERY {
            updates.look = Some(look::Look::start(updates.source.clone()));
        }
        updates.hidden = kept.left_out == kept.newest.version || now() < kept.later_until;
        updates.release = Some(kept.newest).filter(|it| is_newer(&it.version, own_version()));
        if updates.installed.is_some() {
            install::tidy();
        }
        updates.read_note();
        updates.see_what_is_there();
        updates
    }

    /// What the version before left, if it was replaced or should have been.
    fn read_note(&mut self) {
        let opened_by_installer = std::env::args().any(|word| word == "--updated");
        let Some(note) = Update::read() else {
            return;
        };
        if note.to == own_version() {
            let kept = settings().newest;
            let same = kept.version == note.to;
            self.release = Some(if same { kept } else { named(&note.to) });
            self.stage = Stage::Updated;
        } else if opened_by_installer && is_newer(&note.to, own_version()) {
            if self.release.is_none() {
                self.release = Some(named(&note.to));
            }
            self.stage = Stage::NotInstalled;
        } else if note.is_under_way() {
            // Not for this editor.
            return;
        }
        self.hidden = false;
        self.noted = true;
    }

    /// Goes on with a download of an earlier day where it ended.
    fn see_what_is_there(&mut self) {
        let Some(folder) = self.folder.clone() else {
            return;
        };
        let release = match &self.release {
            Some(release) if self.stage == Stage::Found => release.clone(),
            Some(_) if self.stage != Stage::Updated => return,
            _ => return download::tidy(&folder, None),
        };
        if !self.can_install() {
            return;
        }
        match download::part_there(&release, &folder) {
            0 => {}
            // Only has to be checked, which needs no network.
            all if all == release.bytes => self.download(),
            some => self.stage = Stage::Stopped(some),
        }
    }

    /// The version that the user should hear of, if there is one.
    pub fn news(&self) -> Option<&Release> {
        self.release.as_ref().filter(|_| !self.hidden)
    }

    /// Whether this program can replace itself with the release. Otherwise
    /// the user gets the link to it.
    pub fn can_install(&self) -> bool {
        let checked = self.release.as_ref().is_some_and(Release::can_be_checked);
        self.installed.is_some() && checked
    }

    /// In pictures, a look never ends by itself.
    pub fn is_looking(&self) -> bool {
        self.look.is_some() || self.by_hand
    }

    /// Whether the bar of a project shows something.
    pub fn has_sign(&self) -> bool {
        self.asked || self.news().is_some()
    }

    /// What the last look came to, and when it was.
    pub fn said(&self) -> Option<(Said, &str)> {
        let (said, time) = self.said.as_ref()?;
        Some((*said, time))
    }

    pub fn say(&mut self, said: Said, time: String) {
        self.by_hand = false;
        self.said = Some((said, time));
    }

    /// Looks now, and answers with a card in the bar of the project.
    pub fn ask(&mut self) {
        self.look_now();
        self.asked = self.is_looking();
        self.opens = true;
    }

    /// Looks now, because the user asked for it.
    pub fn look_now(&mut self) {
        if self.busy() {
            // It is known already which version comes.
            self.show();
            return;
        }
        self.by_hand = true;
        self.said = None;
        if self.look.is_none() && !self.quiet {
            self.look = Some(look::Look::start(self.source.clone()));
        }
    }

    /// Whether something goes on that a look must not disturb.
    fn busy(&self) -> bool {
        matches!(
            self.stage,
            Stage::Loading(..) | Stage::Checking | Stage::Ready(_) | Stage::Starting
        )
    }

    pub fn set_looks(&mut self, on: bool) {
        self.looks = on;
        self.change(|settings| settings.look_for_updates = on);
        if on && self.look.is_none() && !self.quiet {
            self.look = Some(look::Look::start(self.source.clone()));
        }
    }

    fn change(&self, change: impl FnOnce(&mut crate::hub::Settings)) {
        if !self.quiet {
            change_settings(change);
        }
    }

    /// Opens the card about the new version.
    pub fn show(&mut self) {
        self.hidden = false;
        self.opens = true;
    }

    /// Says nothing about it until tomorrow.
    fn later(&mut self) {
        self.hide();
        self.change(|settings| settings.later_until = now() + EVERY);
    }

    /// Never says anything about this version again, unless asked.
    fn leave_out(&mut self) {
        self.hide();
        let version = self.release.as_ref().map(|release| release.version.clone());
        self.change(|settings| settings.left_out = version.unwrap_or_default());
    }

    fn hide(&mut self) {
        self.hidden = true;
        self.open = false;
    }

    /// The user has read what is new.
    fn thank_you(&mut self) {
        self.release = None;
        self.stage = Stage::Found;
        self.open = false;
    }

    pub fn download(&mut self) {
        let (Some(release), Some(folder)) = (&self.release, &self.folder) else {
            return;
        };
        if !self.can_install() {
            return;
        }
        let have = download::part_there(release, folder);
        self.job = Some(Job::start(release, &self.source, folder));
        self.stage = Stage::Loading(have, false);
    }

    fn stop(&mut self) {
        if let Some(job) = &self.job {
            job.stop();
        }
    }

    /// Starts the installer. Unsaved work was dealt with before. Once it
    /// runs, [`Self::tick`] says that the editor can close.
    pub fn install(&mut self, project: Option<&Path>) {
        let (Stage::Ready(setup), Some(release), Some(whom)) =
            (&self.stage, &self.release, self.installed)
        else {
            return;
        };
        self.project = project.map(Path::to_path_buf);
        self.start = Some(install::start(setup.clone(), release.clone(), whom));
        self.stage = Stage::Starting;
        self.open = false;
    }

    /// Call it once in every frame. Returns whether the editor has to close
    /// now, because the installer waits for it.
    pub fn tick(&mut self) -> bool {
        if std::mem::take(&mut self.opens) {
            self.open = true;
        }
        if std::mem::take(&mut self.noted) {
            Update::remove();
        }
        if let Some(found) = self.look.as_ref().and_then(look::Look::result) {
            self.look = None;
            self.hear(found);
        }
        self.follow_download();
        self.follow_start()
    }

    fn hear(&mut self, found: Option<Release>) {
        let by_hand = std::mem::take(&mut self.by_hand);
        let Some(found) = found else {
            // Nobody has to know that a look of its own came to nothing.
            if by_hand {
                self.say(Said::NoAnswer, system::clock());
            }
            return;
        };
        self.change(|settings| {
            settings.newest = found.clone();
            settings.looked = now();
        });
        if !is_newer(&found.version, own_version()) {
            self.say(Said::Newest, system::clock());
            if self.stage != Stage::Updated && !self.busy() {
                self.release = None;
                self.stage = Stage::Found;
            }
            return;
        }
        self.said = None;
        self.asked = false;
        if self.busy() {
            return;
        }
        let known = self.release.as_ref() == Some(&found);
        // What was hidden stays so, but not for a version after it.
        let left_out = !self.quiet && settings().left_out == found.version;
        self.hidden = !by_hand && (left_out || (known && self.hidden));
        if !known {
            self.release = Some(found);
            self.stage = Stage::Found;
            self.see_what_is_there();
        }
        if by_hand {
            self.show();
        }
    }

    fn follow_download(&mut self) {
        let Some(job) = &self.job else {
            return;
        };
        let bytes = self.release.as_ref().map_or(0, |release| release.bytes);
        let have = job.have();
        self.stage = match job.end() {
            None if have >= bytes => Stage::Checking,
            None => Stage::Loading(have, job.waits()),
            Some(end) => {
                self.job = None;
                match end {
                    End::Done(file) => Stage::Ready(file),
                    End::Stopped => Stage::Stopped(have),
                    End::Failed(problem) => {
                        log::warn!("no new version: {problem:?}");
                        Stage::Failed(problem)
                    }
                }
            }
        };
    }

    fn follow_start(&mut self) -> bool {
        let Some(result) = self.start.as_ref().and_then(install::Start::result) else {
            return false;
        };
        self.start = None;
        match (result, &self.release) {
            (Ok(()), Some(release)) => {
                install::leave_note(release, self.project.as_deref());
                true
            }
            (Err(problem), _) => {
                log::warn!("the installer did not start: {problem:?}");
                self.stage = Stage::Failed(problem);
                self.show();
                false
            }
            (Ok(()), None) => false,
        }
    }

    /// What an assistant should know, if there is something.
    pub fn for_assistant(&self) -> Option<String> {
        let release = self.release.as_ref()?;
        let version = &release.version;
        let how = match &self.stage {
            Stage::Updated => return None,
            Stage::Starting => {
                return Some(format!(
                    "The editor closes in a moment and is updated to version {version}, as the \
                     user wished. It opens again by itself."
                ))
            }
            Stage::Loading(..) | Stage::Checking => "The user is downloading it.",
            Stage::Ready(_) => "It is downloaded. Only the user can install it, with one click.",
            _ if self.can_install() => {
                "Only the user can download and install it, with Check for updates in the File \
                 menu or in the hub."
            }
            _ => "This editor was not put here by the installer, so the user gets it from GitHub.",
        };
        let page = release.page();
        Some(format!(
            "Version {version} of the engine is out: {page}\n{how}"
        ))
    }
}

/// A version of which nothing else is known.
fn named(version: &str) -> Release {
    Release {
        version: version.into(),
        ..Default::default()
    }
}

#[cfg(all(test, windows))]
impl Updates {
    /// One that looks and downloads as usual, but remembers nothing.
    fn trial(address: &str, folder: &Path) -> Self {
        let mut updates = Self::new(true);
        updates.source = Source::test(address);
        updates.folder = Some(folder.into());
        updates.installed = Some(For::Me);
        updates
    }
}
