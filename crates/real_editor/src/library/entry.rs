//! What the library has: entries with files, and the list of all of them.
//!
//! An entry is a folder in the repository A-Real-Engine-Assets with an
//! `entry.ron` that tells about it. `build.rs` checks them and writes the
//! list, `index.json`. The editor reads only the list, and trusts none of it:
//! what does not look right is left out.

use real_runtime::AssetKind;
use serde::{Deserialize, Serialize};

use crate::updates::{is_newer, own_version};

/// The version of `index.json`. A newer one is for newer editors.
pub const FORMAT: u32 = 1;
/// The folder of a project where entries go, each into one of its own.
pub const FOLDER: &str = "library";
/// The file that tells about an entry.
pub const ABOUT: &str = "entry.ron";
/// What an entry may be used under. All of them allow selling a game.
pub const LICENSES: [&str; 3] = ["CC0-1.0", "CC-BY-4.0", "MIT"];

const LONGEST_NAME: usize = 40;
const LONGEST_TEXT: usize = 300;
const MOST_TAGS: usize = 12;
const MOST_FILES: usize = 64;
const MOST_NEEDS: usize = 16;
const MOST_ENTRIES: usize = 10_000;
/// Bytes of one file. Music is the largest there is.
const LARGEST_FILE: u64 = 24 * 1024 * 1024;

/// What an entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Kind {
    Play,
    /// Several files that make one whole feature of a game.
    Systems,
    Things,
    Nature,
    Figures,
    Vehicles,
    Effects,
    Materials,
    Sounds,
    Music,
}

impl Kind {
    pub const ALL: [Self; 10] = [
        Self::Play,
        Self::Systems,
        Self::Things,
        Self::Nature,
        Self::Figures,
        Self::Vehicles,
        Self::Effects,
        Self::Materials,
        Self::Sounds,
        Self::Music,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Play => "Ready to play",
            Self::Systems => "Systems",
            Self::Things => "Things",
            Self::Nature => "Nature",
            Self::Figures => "Figures",
            Self::Vehicles => "Vehicles",
            Self::Effects => "Effects",
            Self::Materials => "Materials",
            Self::Sounds => "Sounds",
            Self::Music => "Music",
        }
    }

    /// By the name that people see, or the one in files.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| {
            kind.name().eq_ignore_ascii_case(name) || format!("{kind:?}").eq_ignore_ascii_case(name)
        })
    }
}

/// What people look at together. The kinds of models share a shelf, and each has
/// a part of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Shelf {
    #[default]
    Everything,
    Models,
    Of(Kind),
}

impl Shelf {
    /// In their order. The parts of a shelf come after it.
    pub fn all() -> impl Iterator<Item = Self> {
        let kinds = Kind::ALL.into_iter().flat_map(|kind| {
            let models = (kind == Kind::Things).then_some(Self::Models);
            models.into_iter().chain([Self::Of(kind)])
        });
        [Self::Everything].into_iter().chain(kinds)
    }

    /// Whether it is a part of the shelf with models.
    pub fn is_part(self) -> bool {
        let Self::Of(kind) = self else {
            return false;
        };
        matches!(
            kind,
            Kind::Things | Kind::Nature | Kind::Figures | Kind::Vehicles
        )
    }

    pub fn has(self, kind: Kind) -> bool {
        match self {
            Self::Everything => true,
            Self::Models => Self::Of(kind).is_part(),
            Self::Of(one) => one == kind,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Everything => "Everything",
            Self::Models => "Models",
            Self::Of(kind) => kind.name(),
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::all()
            .find(|shelf| shelf.name().eq_ignore_ascii_case(name))
            .or_else(|| Kind::from_name(name).map(Self::Of))
    }
}

/// What `entry.ron` says.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct About {
    pub name: String,
    pub about: String,
    pub kind: Kind,
    #[serde(default)]
    pub tags: Vec<String>,
    pub author: String,
    /// Of everything except code.
    pub license: String,
    /// Of scripts and shaders.
    #[serde(default = "usual_code_license")]
    pub code_license: String,
    /// Counts up with each change.
    pub version: u32,
    /// The oldest engine that can use it.
    pub engine: String,
    /// The file that is put into the scene.
    pub main: String,
    /// Other entries that it uses.
    #[serde(default)]
    pub needs: Vec<String>,
    /// Its pictures were taken in a game, because its model says too little. They stay.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pictured: bool,
}

fn usual_code_license() -> String {
    "MIT".into()
}

/// A file as the list names it. `path` is inside the entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Listed {
    pub path: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    /// The name of its folder.
    pub id: String,
    pub card: About,
    pub files: Vec<Listed>,
    /// One in each look, the stylized one first. Sounds have none.
    #[serde(default)]
    pub pictures: Vec<Listed>,
}

/// Small letters, digits and `-`, as in `fire-bowl`.
pub fn is_id(text: &str) -> bool {
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    let ends = text.starts_with('-') || text.ends_with('-');
    !text.is_empty() && text.len() <= LONGEST_NAME && !ends && text.chars().all(plain)
}

/// Whether a path stays inside its folder on every system.
pub fn is_path(path: &str) -> bool {
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "-_.".contains(c);
    let part = |part: &str| {
        let device = part.split('.').next().unwrap_or(part);
        // Names that mean devices to Windows, with any ending.
        let device = matches!(device, "con" | "prn" | "aux" | "nul")
            || device.len() == 4 && (device.starts_with("com") || device.starts_with("lpt"));
        !part.is_empty()
            && !device
            && !part.starts_with('.')
            && !part.ends_with('.')
            && part.chars().all(plain)
    };
    path.len() <= 120 && path.split('/').count() <= 4 && path.split('/').all(part)
}

fn is_text(text: &str, longest: usize) -> bool {
    let length = text.chars().count();
    (1..=longest).contains(&length)
        && text.trim() == text
        && !text.chars().any(|c| c.is_control() || "<>".contains(c))
}

/// Which files an entry can have. Scenes would replace what the user makes. C#
/// can reach all files of a computer, which other scripts cannot. A `.gltf`
/// refers to others, which is what `.glb` is for.
pub fn is_welcome(path: &str) -> bool {
    let refused = [".cs", ".gltf"].iter().any(|end| path.ends_with(end));
    let kind = AssetKind::of(path);
    !refused && kind.is_some_and(|kind| kind != AssetKind::Scene)
}

/// Whether a file is a program.
pub fn is_code(path: &str) -> bool {
    let kind = AssetKind::of(path);
    matches!(kind, Some(AssetKind::Script | AssetKind::Shader))
}

impl About {
    /// What is wrong with it.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let mut check = |right: bool, words: &str| {
            if !right {
                problems.push(words.to_string());
            }
        };
        check(
            is_text(&self.name, LONGEST_NAME),
            "`name` has to be one short line",
        );
        check(
            is_text(&self.about, LONGEST_TEXT),
            "`about` has to be a sentence or two on one line",
        );
        check(
            is_text(&self.author, LONGEST_NAME * 2),
            "`author` has to be a name",
        );
        let tags = self.tags.iter().all(|tag| is_id(tag)) && self.tags.len() <= MOST_TAGS;
        check(tags, "`tags` are a few words in small letters");
        for license in [&self.license, &self.code_license] {
            let words = format!("`{license}` is not one of {}", LICENSES.join(", "));
            check(LICENSES.contains(&license.as_str()), &words);
        }
        let version = self
            .engine
            .split('.')
            .all(|part| part.parse::<u32>().is_ok());
        check(version, "`engine` has to be a version such as 0.5.0");
        check(self.version > 0, "`version` starts with 1");
        check(is_path(&self.main), "`main` has to be a file of the entry");
        let needs = self.needs.iter().all(|id| is_id(id)) && self.needs.len() <= MOST_NEEDS;
        check(needs, "`needs` are the folders of other entries");
        problems
    }
}

impl Entry {
    /// What is wrong with it.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = self.card.problems();
        if !is_id(&self.id) {
            problems.push("the folder's name has small letters, digits and - only".into());
        }
        if self.files.is_empty() || self.files.len() > MOST_FILES {
            problems.push(format!("it has {} files", self.files.len()));
        }
        for file in &self.files {
            if !is_welcome(&file.path) {
                problems.push(format!("{} is no file for a project", file.path));
            }
        }
        for file in self.files.iter().chain(&self.pictures) {
            if !is_path(&file.path) {
                problems.push(format!(
                    "{:?} has to be made of small letters, digits, - and _",
                    file.path
                ));
            }
            if !(1..=LARGEST_FILE).contains(&file.bytes) {
                problems.push(format!("{} has {} bytes", file.path, file.bytes));
            }
            let hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
            if file.sha256.len() != 64 || !file.sha256.chars().all(hex) {
                problems.push(format!("{} has no checksum", file.path));
            }
        }
        if !self.files.iter().any(|file| file.path == self.card.main) {
            problems.push(format!("{} is not there", self.card.main));
        }
        problems
    }

    /// A file's name inside a project.
    pub fn in_project(&self, path: &str) -> String {
        format!("{FOLDER}/{}/{path}", self.id)
    }

    pub fn main(&self) -> String {
        self.in_project(&self.card.main)
    }

    pub fn bytes(&self) -> u64 {
        self.files.iter().map(|file| file.bytes).sum()
    }

    /// Whether it brings programs along.
    pub fn has_code(&self) -> bool {
        self.files.iter().any(|file| is_code(&file.path))
    }

    /// Whether this editor is new enough for it.
    pub fn fits(&self) -> bool {
        !is_newer(&self.card.engine, own_version())
    }

    /// How well it fits what somebody looks for. 0 is not at all.
    fn points(&self, words: &[String]) -> usize {
        let card = &self.card;
        let mut sum = 0;
        for word in words {
            let begins = |text: &str| {
                let text = text.to_lowercase();
                let mut parts = text.split(|c: char| !c.is_alphanumeric());
                parts.any(|part| part.starts_with(word.as_str()))
            };
            sum += match () {
                () if begins(&card.name) => 8,
                () if card.tags.iter().any(|tag| begins(tag)) => 5,
                () if begins(card.kind.name()) => 3,
                () if begins(&card.about) => 1,
                // All words have to be somewhere.
                () => return 0,
            };
        }
        sum
    }
}

/// All entries of the library.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Index {
    pub format: u32,
    pub entries: Vec<Entry>,
}

impl Index {
    /// Reads the list. Entries that do not look right are left out, and so
    /// are those of a kind that only newer editors know.
    pub fn read(text: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Raw {
            format: u32,
            entries: Vec<serde_json::Value>,
        }
        let raw: Raw = serde_json::from_str(text).map_err(|error| error.to_string())?;
        if raw.format > FORMAT {
            return Err("the library is for a newer version of the engine".into());
        }
        let mut entries: Vec<Entry> = Vec::new();
        for value in raw.entries.into_iter().take(MOST_ENTRIES) {
            let Ok(entry) = serde_json::from_value::<Entry>(value) else {
                continue;
            };
            let known = entries.iter().any(|other| other.id == entry.id);
            if !known && entry.problems().is_empty() {
                entries.push(entry);
            }
        }
        Ok(Self {
            format: raw.format,
            entries,
        })
    }

    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    /// An entry and all that it needs, itself last.
    pub fn with_needs(&self, id: &str) -> Result<Vec<&Entry>, String> {
        let mut all: Vec<&Entry> = Vec::new();
        let mut open = vec![id];
        while let Some(id) = open.pop() {
            if all.iter().any(|entry| entry.id == id) {
                continue;
            }
            let entry = self
                .get(id)
                .ok_or_else(|| format!("the library has no `{id}`"))?;
            if !entry.fits() {
                let (name, engine) = (&entry.card.name, &entry.card.engine);
                return Err(format!("{name} needs version {engine} of the engine"));
            }
            all.push(entry);
            open.extend(entry.card.needs.iter().map(String::as_str));
        }
        all.reverse();
        Ok(all)
    }

    /// What fits the words, the best first. All of a shelf without any words.
    pub fn search(&self, text: &str, shelf: Shelf) -> Vec<&Entry> {
        let text = text.to_lowercase();
        let words: Vec<String> = text
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(|word| match word.strip_suffix('s') {
                Some(one) if one.len() > 2 => one.into(),
                _ => word.into(),
            })
            .collect();
        let is_there = |entry: &&Entry| shelf.has(entry.card.kind);
        let mut found: Vec<(usize, &Entry)> = self
            .entries
            .iter()
            .filter(is_there)
            .map(|entry| (entry.points(&words), entry))
            .filter(|(points, _)| words.is_empty() || *points > 0)
            .collect();
        found.sort_by_key(|(points, entry)| {
            let order = (entry.card.kind, entry.card.name.as_str());
            (std::cmp::Reverse(*points), order)
        });
        found.into_iter().map(|(_, entry)| entry).collect()
    }
}
