//! The files of finished games and of the preset Realistic room. They would make the
//! editor more than twice as large, so it only knows their names, sizes and checksums, which
//! `build.rs` of this crate writes down. The files come from the folder `games` of the
//! engine's own public repository when someone chooses one, and stay on the computer.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::options::{Game, Recipe};
use crate::library::entry::Listed;
use crate::library::fetch::{self, Job, Source, Store, Wanted};

/// As this version was released, and the newest state for one that is not out yet. Only
/// files with the right checksum are ever taken, wherever they come from.
const SERVERS: &[&str] = &[
    concat!(
        "https://raw.githubusercontent.com/sysoutch/A-Real-Engine/v",
        env!("CARGO_PKG_VERSION")
    ),
    "https://raw.githubusercontent.com/sysoutch/A-Real-Engine/main",
];
const GAMES: &str = "games";
/// The demo that the preset Realistic room is made of.
const ROOM: &str = "quiet_room";

struct File {
    path: &'static str,
    bytes: u64,
    sha256: &'static str,
}

/// A demo that projects start from.
pub struct Starter {
    /// The name of its folder in `games`.
    folder: &'static str,
    files: &'static [File],
}

include!(concat!(env!("OUT_DIR"), "/starters.rs"));

/// What a project with these choices needs that the editor does not bring along.
pub fn of(recipe: &Recipe) -> Option<&'static Starter> {
    match (recipe.finished, recipe.game) {
        (Some(finished), _) => Some(named(finished.folder())),
        (None, Game::Room) => Some(named(ROOM)),
        _ => None,
    }
}

pub fn named(folder: &str) -> &'static Starter {
    let found = STARTERS.iter().find(|starter| starter.folder == folder);
    found.expect("build.rs lists its files")
}

/// The folder `games` next to an editor that was built from source, which then needs no
/// internet.
fn own_games() -> Option<&'static Path> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    let find = || {
        #[cfg(test)]
        let start = Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")));
        #[cfg(not(test))]
        let start = std::env::current_dir().ok();
        let program = std::env::current_exe().ok();
        let starts = start.into_iter().chain(program);
        let mut above = starts.flat_map(|start| {
            let above = start.ancestors().map(|folder| folder.join(GAMES));
            above.collect::<Vec<_>>()
        });
        above.find(|games| games.join(ROOM).join("project.ron").is_file())
    };
    FOUND.get_or_init(find).as_deref()
}

impl File {
    fn listed(&self) -> Listed {
        Listed {
            path: self.path.into(),
            bytes: self.bytes,
            sha256: self.sha256.into(),
        }
    }
}

impl Starter {
    /// How much there is to download.
    pub fn bytes(&self) -> u64 {
        self.files.iter().map(|file| file.bytes).sum()
    }

    pub fn names(&self) -> impl Iterator<Item = &'static str> {
        self.files.iter().map(|file| file.path)
    }

    /// Where a file lies next to an editor built from source.
    fn place(&self, file: &File) -> Option<PathBuf> {
        Some(own_games()?.join(self.folder).join(file.path))
    }

    /// The content of a file that is on this computer.
    fn content(&self, file: &File, store: &Store) -> Option<Vec<u8>> {
        let listed = file.listed();
        let near = self.place(file).and_then(|place| std::fs::read(place).ok());
        let near = near.and_then(|bytes| {
            if fetch::is_right(&bytes, &listed) {
                return Some(bytes);
            }
            // With the line ends of Windows, as Git may have written it.
            let text = String::from_utf8(bytes).ok()?;
            let bytes = text.replace("\r\n", "\n").into_bytes();
            fetch::is_right(&bytes, &listed).then_some(bytes)
        });
        near.or_else(|| store.read(&listed))
    }

    /// Whether nothing has to be downloaded. Only a quick look, not at what is in them.
    pub fn is_here(&self) -> bool {
        let store = Store::usual();
        self.files.iter().all(|file| {
            let near = self.place(file).is_some_and(|place| place.is_file());
            near || store.has(&file.listed())
        })
    }

    /// Gets what is missing in the background.
    pub fn fetch(&self) -> Job<()> {
        let store = Store::usual();
        let missing = self.files.iter().filter(|file| {
            let near = self.place(file).is_some() && self.content(file, &store).is_some();
            !near
        });
        fetch::files(
            Source::Servers(SERVERS),
            store.clone(),
            self.wanted(missing),
        )
    }

    fn wanted<'a>(&self, files: impl Iterator<Item = &'a File>) -> Vec<Wanted> {
        let wanted = files.map(|file| Wanted {
            address: format!("{GAMES}/{}/{}", self.folder, file.path),
            file: file.listed(),
        });
        wanted.collect()
    }

    /// All its files. Waits for those that have to be downloaded.
    pub fn read(&self) -> Result<Vec<(String, Vec<u8>)>, String> {
        let store = Store::usual();
        let all = || {
            let read = |file: &File| Some((file.path.to_string(), self.content(file, &store)?));
            self.files.iter().map(read).collect::<Option<Vec<_>>>()
        };
        if let Some(files) = all() {
            return Ok(files);
        }
        self.fetch().wait().map_err(|problem| in_words(&problem))?;
        all().ok_or_else(|| "A file got lost on this computer. Try again.".into())
    }
}

/// Why a download did not work, and what can be done.
pub fn in_words(problem: &str) -> String {
    format!(
        "The download did not finish. {problem} What has arrived is kept. Without internet, \
         start from a preset other than Realistic room."
    )
}

/// A size as people read it.
pub fn size(bytes: u64) -> String {
    const MB: f64 = 1_000_000.0;
    match bytes as f64 / MB {
        small if small < 0.1 => format!("{} KB", bytes.div_ceil(1000)),
        some if some < 9.95 => format!("{some:.1} MB"),
        many => format!("{many:.0} MB"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::templates::{Finished, Kind};

    #[test]
    fn only_finished_games_and_the_room_need_files() {
        for finished in Finished::ALL {
            let starter = of(&Recipe::of_finished("", finished)).unwrap();
            assert!(starter.names().any(|name| name == "project.ron"));
            assert!(starter.is_here(), "{}", starter.folder);
        }
        assert!(of(&Recipe::new("", Kind::ThreeD, Game::Room)).is_some());
        assert!(of(&Recipe::new("", Kind::ThreeD, Game::Platformer)).is_none());
    }

    #[test]
    fn sizes_are_short() {
        let sizes = [900, 40_100, 3_210_000, 24_400_000].map(size);
        assert_eq!(sizes, ["1 KB", "41 KB", "3.2 MB", "24 MB"]);
    }

    /// `cargo quick -p real_editor -- --ignored starters_come` needs the internet.
    #[test]
    #[ignore = "downloads from GitHub"]
    fn starters_come_from_the_repository() {
        let folder = std::env::temp_dir().join(format!("starters-{}", std::process::id()));
        let store = Store::new(folder.clone());
        let starter = named("race");
        let wanted = starter.wanted(starter.files.iter());
        let job = fetch::files(Source::Servers(SERVERS), store.clone(), wanted);
        let result = job.wait();
        let all = starter.files.iter().all(|file| store.has(&file.listed()));
        std::fs::remove_dir_all(&folder).ok();
        result.unwrap();
        assert!(all);
        assert_eq!(job.have(), starter.bytes());
    }
}
