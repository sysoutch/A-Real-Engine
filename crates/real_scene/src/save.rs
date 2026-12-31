//! Player progress and settings.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use serde::{de::DeserializeOwned, Serialize};

#[derive(Debug)]
pub enum SaveError {
    /// Slot names may only use letters, digits, `-` and `_`.
    Name(String),
    File(io::Error),
    /// The file exists but cannot be understood.
    Damaged(String),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Name(name) => {
                write!(f, "`{name}` is not a name to save under: use letters without accents, digits, - and _")
            }
            Self::File(error) => write!(f, "could not save or read: {error}"),
            Self::Damaged(problem) => write!(f, "what was saved is damaged: {problem}"),
        }
    }
}

impl std::error::Error for SaveError {}

/// Named save slots, in a folder or in the storage of a web page.
#[derive(Debug, Clone)]
pub struct SaveStore(Place);

#[derive(Debug, Clone)]
enum Place {
    Folder(PathBuf),
    /// In the storage that a browser keeps for a website. Several games can
    /// share a website, so names there begin with the game's.
    #[cfg(target_arch = "wasm32")]
    Page(String),
}

impl SaveStore {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self(Place::Folder(folder.into()))
    }

    /// Where the files are. `None` in the storage of a web page.
    pub fn folder(&self) -> Option<&Path> {
        match &self.0 {
            Place::Folder(folder) => Some(folder),
            #[cfg(target_arch = "wasm32")]
            Place::Page(_) => None,
        }
    }

    /// The usual place for a game, by its name: a folder for the user of the
    /// computer, or the storage of the web page. `None` if there is none.
    pub fn of_game(name: &str) -> Option<Self> {
        let name = file_name(name);
        #[cfg(target_arch = "wasm32")]
        return Some(Self(Place::Page(name)));
        #[cfg(not(target_arch = "wasm32"))]
        {
            let folder = |name: &str| std::env::var_os(name).map(PathBuf::from);
            let base = if cfg!(windows) {
                folder("APPDATA")
            } else if cfg!(target_os = "macos") {
                folder("HOME").map(|home| home.join("Library/Application Support"))
            } else {
                folder("XDG_DATA_HOME")
                    .or_else(|| folder("HOME").map(|home| home.join(".local/share")))
            };
            base.map(|base| Self::new(base.join(name).join("saves")))
        }
    }

    pub fn save<T: Serialize>(&self, slot: &str, data: &T) -> Result<(), SaveError> {
        check(slot)?;
        let text = ron::to_string(data).map_err(|error| SaveError::Damaged(error.to_string()))?;
        match &self.0 {
            Place::Folder(folder) => std::fs::create_dir_all(folder)
                .and_then(|()| write_safely(&file(folder, slot), &text))
                .map_err(SaveError::File),
            #[cfg(target_arch = "wasm32")]
            Place::Page(game) => storage()?
                .set_item(&format!("{game}/{slot}"), &text)
                .map_err(|_| no_storage()),
        }
    }

    /// `None` if the slot has never been saved.
    pub fn load<T: DeserializeOwned>(&self, slot: &str) -> Result<Option<T>, SaveError> {
        check(slot)?;
        let text = match &self.0 {
            Place::Folder(folder) => match std::fs::read_to_string(file(folder, slot)) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => None,
                text => Some(text.map_err(SaveError::File)?),
            },
            #[cfg(target_arch = "wasm32")]
            Place::Page(game) => storage()?
                .get_item(&format!("{game}/{slot}"))
                .map_err(|_| no_storage())?,
        };
        text.map(|text| ron::from_str(&text))
            .transpose()
            .map_err(|error| SaveError::Damaged(error.to_string()))
    }

    /// Does nothing if the slot has never been saved.
    pub fn remove(&self, slot: &str) -> Result<(), SaveError> {
        check(slot)?;
        match &self.0 {
            Place::Folder(folder) => match std::fs::remove_file(file(folder, slot)) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    Err(SaveError::File(error))
                }
                _ => Ok(()),
            },
            #[cfg(target_arch = "wasm32")]
            Place::Page(game) => storage()?
                .remove_item(&format!("{game}/{slot}"))
                .map_err(|_| no_storage()),
        }
    }
}

fn check(slot: &str) -> Result<(), SaveError> {
    let valid = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    match !slot.is_empty() && slot.chars().all(valid) {
        true => Ok(()),
        false => Err(SaveError::Name(slot.into())),
    }
}

fn file(folder: &Path, slot: &str) -> PathBuf {
    folder.join(format!("{slot}.ron"))
}

/// A game's name as the name of a folder.
fn file_name(name: &str) -> String {
    let allowed = |c: char| !c.is_control() && !r#"<>:"/\|?*"#.contains(c);
    let name = name.replace(|c| !allowed(c), "_");
    match name.trim().trim_end_matches('.') {
        "" => "Game".into(),
        name => name.into(),
    }
}

#[cfg(target_arch = "wasm32")]
fn storage() -> Result<web_sys::Storage, SaveError> {
    let storage = web_sys::window().and_then(|window| window.local_storage().ok().flatten());
    storage.ok_or_else(no_storage)
}

/// Browsers can be told to keep nothing, and have a limit for each website.
#[cfg(target_arch = "wasm32")]
fn no_storage() -> SaveError {
    SaveError::File(io::Error::other("the browser does not let the page save"))
}

/// Writes to a second file first, so a crash halfway never destroys the old one.
pub(crate) fn write_safely(path: &Path, text: &str) -> io::Result<()> {
    use std::io::Write;
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    let mut file = std::fs::File::create(&temporary)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_can_be_replaced_and_read_back() {
        let folder = std::env::temp_dir().join(format!("real_scene_{}", std::process::id()));
        let store = SaveStore::new(&folder);
        assert_eq!(store.load::<u32>("slot-1").unwrap(), None);
        store.save("slot-1", &1u32).unwrap();
        store.save("slot-1", &2u32).unwrap();
        assert_eq!(store.load::<u32>("slot-1").unwrap(), Some(2));
        assert!(store.save("../outside", &1u32).is_err());
        store.remove("slot-1").unwrap();
        store.remove("slot-1").unwrap();
        assert_eq!(store.load::<u32>("slot-1").unwrap(), None);
        std::fs::remove_dir_all(folder).unwrap();
        assert_eq!(file_name("Salt/Pepper: 2."), "Salt_Pepper_ 2");
        assert_eq!(file_name(" .. "), "Game");
    }
}
