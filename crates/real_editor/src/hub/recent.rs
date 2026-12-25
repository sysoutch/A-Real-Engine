//! The projects that were opened lately, and where new ones go. Kept in the
//! user's settings folder, not in any project.

use std::path::{Path, PathBuf};

use real_runtime::{Platform, Project};
use serde::{Deserialize, Serialize};

use crate::updates::Release;

const MAX_RECENT: usize = 20;
const FOLDER: &str = "RealEngine";
const RECENT: &str = "recent.ron";
const SETTINGS: &str = "hub.ron";

/// What the list shows about a project.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub folder: PathBuf,
    pub name: String,
    pub two_d: bool,
    pub platforms: Vec<Platform>,
    /// The folder is gone or has no project in it any more.
    pub missing: bool,
}

impl Entry {
    fn read(folder: &Path) -> Self {
        let folder_name = folder.file_name().unwrap_or_default().to_string_lossy();
        match Project::load(folder) {
            Ok(project) => Self {
                folder: folder.into(),
                name: project.settings.name,
                two_d: project.settings.two_d,
                platforms: project.settings.platforms,
                missing: false,
            },
            Err(_) => Self {
                folder: folder.into(),
                name: folder_name.into(),
                two_d: false,
                platforms: Vec::new(),
                missing: true,
            },
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The folder that new projects are made in.
    projects_folder: String,
    /// Ask the website now and then whether there is a newer version.
    pub look_for_updates: bool,
    /// The newest version the website named, and when it was asked, in
    /// seconds since 1970.
    pub newest: Release,
    pub looked: u64,
    /// The version the user does not want.
    pub left_out: String,
    /// Until when the user does not want to hear of new versions.
    pub later_until: u64,
    /// The color of the logo, and whether it is drawn in letters.
    pub logo: crate::logo::Look,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            projects_folder: String::new(),
            look_for_updates: true,
            newest: Release::default(),
            looked: 0,
            left_out: String::new(),
            later_until: 0,
            logo: Default::default(),
        }
    }
}

pub(super) fn settings_folder() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))?;
    Some(base.join(FOLDER))
}

pub fn read<T: serde::de::DeserializeOwned + Default>(file: &str) -> T {
    let text = settings_folder().and_then(|folder| std::fs::read_to_string(folder.join(file)).ok());
    text.and_then(|text| ron::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn write<T: Serialize>(file: &str, value: &T) {
    let Some(folder) = settings_folder() else {
        return;
    };
    let write = || {
        std::fs::create_dir_all(&folder)?;
        std::fs::write(folder.join(file), ron::to_string(value).unwrap_or_default())
    };
    if let Err(error) = write() {
        log::warn!("could not write {file}: {error}");
    }
}

/// Where projects go if nothing else was chosen yet.
fn usual_projects_folder() -> String {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"));
    let folder = home.map(|home| PathBuf::from(home).join("Documents").join("A Real Engine"));
    folder.map_or(String::new(), |folder| folder.display().to_string())
}

/// What is remembered besides the projects.
pub fn settings() -> Settings {
    read(SETTINGS)
}

pub fn change_settings(change: impl FnOnce(&mut Settings)) {
    let mut settings = settings();
    change(&mut settings);
    write(SETTINGS, &settings);
}

pub struct Recent {
    pub entries: Vec<Entry>,
    /// Nothing is read from or written to this computer's settings.
    pub(super) quiet: bool,
}

impl Recent {
    pub fn load(quiet: bool) -> Self {
        let folders: Vec<PathBuf> = if quiet { Vec::new() } else { read(RECENT) };
        Self {
            entries: folders.iter().map(|folder| Entry::read(folder)).collect(),
            quiet,
        }
    }

    fn save(&self) {
        if !self.quiet {
            let folders: Vec<&PathBuf> = self.entries.iter().map(|entry| &entry.folder).collect();
            write(RECENT, &folders);
        }
    }

    /// Puts a project first in the list.
    pub fn add(&mut self, folder: &Path) {
        self.entries.retain(|entry| entry.folder != folder);
        self.entries.insert(0, Entry::read(folder));
        self.entries.truncate(MAX_RECENT);
        self.save();
    }

    /// Takes a project off the list. Its folder stays as it is.
    pub fn remove(&mut self, folder: &Path) {
        self.entries.retain(|entry| entry.folder != folder);
        self.save();
    }

    /// Looks at all projects again, because names change and folders vanish.
    pub fn refresh(&mut self) {
        for entry in &mut self.entries {
            *entry = Entry::read(&entry.folder);
        }
    }

    pub fn projects_folder(&self) -> String {
        if self.quiet {
            return String::new();
        }
        let chosen = settings().projects_folder;
        if chosen.is_empty() {
            usual_projects_folder()
        } else {
            chosen
        }
    }

    pub fn set_projects_folder(&self, folder: &str) {
        self.change(|settings| settings.projects_folder = folder.into());
    }

    /// What is remembered besides the projects. `None` where nothing is.
    pub fn settings(&self) -> Option<Settings> {
        (!self.quiet).then(settings)
    }

    pub fn change(&self, change: impl FnOnce(&mut Settings)) {
        if !self.quiet {
            change_settings(change);
        }
    }
}
