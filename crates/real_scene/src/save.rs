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
            Self::Name(name) => write!(f, "`{name}` is not a valid save name"),
            Self::File(error) => write!(f, "could not access the save file: {error}"),
            Self::Damaged(problem) => write!(f, "the save file is damaged: {problem}"),
        }
    }
}

impl std::error::Error for SaveError {}

/// A folder of named save slots.
#[derive(Debug, Clone)]
pub struct SaveStore {
    folder: PathBuf,
}

impl SaveStore {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
        }
    }

    pub fn save<T: Serialize>(&self, slot: &str, data: &T) -> Result<(), SaveError> {
        let path = self.path(slot)?;
        let text = ron::to_string(data).map_err(|error| SaveError::Damaged(error.to_string()))?;
        std::fs::create_dir_all(&self.folder).map_err(SaveError::File)?;
        write_safely(&path, &text).map_err(SaveError::File)
    }

    /// `None` if the slot has never been saved.
    pub fn load<T: DeserializeOwned>(&self, slot: &str) -> Result<Option<T>, SaveError> {
        match std::fs::read_to_string(self.path(slot)?) {
            Ok(text) => ron::from_str(&text)
                .map(Some)
                .map_err(|error| SaveError::Damaged(error.to_string())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(SaveError::File(error)),
        }
    }

    fn path(&self, slot: &str) -> Result<PathBuf, SaveError> {
        let valid = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        if slot.is_empty() || !slot.chars().all(valid) {
            return Err(SaveError::Name(slot.into()));
        }
        Ok(self.folder.join(format!("{slot}.ron")))
    }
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
        std::fs::remove_dir_all(folder).unwrap();
    }
}
