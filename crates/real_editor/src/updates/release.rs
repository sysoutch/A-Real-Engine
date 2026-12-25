//! What a version of the engine is, and where it can be had.
//!
//! Addresses are always built from the version. None is ever taken from what
//! was read.

use serde::{Deserialize, Serialize};

/// Written by `website/tools/update.mjs` after a release.
const LATEST: &str = "https://arealengine.com/download/latest.json";
/// The releases of this project, and of no other.
const RELEASES: &str = "https://github.com/sysoutch/A-Real-Engine/releases";
/// No installer of the engine is near that large. More is a mistake or worse.
const LARGEST: u64 = 2 * 1024 * 1024 * 1024;
/// How much of the news is shown.
const LINES: usize = 6;
const LETTERS: usize = 160;

pub fn own_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn numbers(version: &str) -> Option<Vec<u32>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}

/// Whether `other` is a version after `own`. Anything that is not made of
/// numbers and dots is no version.
pub fn is_newer(other: &str, own: &str) -> bool {
    match (numbers(other), numbers(own)) {
        (Some(other), Some(own)) => other > own,
        _ => false,
    }
}

/// A version that was released, as the website names it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Release {
    pub version: String,
    /// How large the installer is, and its SHA-256 in small letters. Without
    /// them nothing is downloaded.
    pub bytes: u64,
    pub sha256: String,
    /// What is new, in a few lines.
    pub news: Vec<String>,
}

impl Release {
    /// The version a file from the website names, if it looks like one.
    pub fn read(text: &str) -> Option<Self> {
        let file: serde_json::Value =
            serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
        let version = file.get("version")?.as_str()?;
        // It is shown in the editor and becomes part of an address and of a
        // file's name, so it must be nothing but a version.
        let digits = version.bytes().all(|b| b.is_ascii_digit() || b == b'.');
        if version.len() > 20 || !digits || numbers(version).is_none() {
            return None;
        }
        let hash = file.get("sha256").and_then(|hash| hash.as_str());
        let hash = hash.map(str::to_ascii_lowercase).unwrap_or_default();
        let is_hash = hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit());
        let bytes = file.get("bytes").and_then(|bytes| bytes.as_u64());
        let news = file.get("news").and_then(|news| news.as_array());
        let lines = news.into_iter().flatten().filter_map(|line| line.as_str());
        Some(Self {
            version: version.into(),
            bytes: bytes.filter(|bytes| *bytes <= LARGEST).unwrap_or(0),
            sha256: if is_hash { hash } else { String::new() },
            news: lines
                .map(plain)
                .filter(|l| !l.is_empty())
                .take(LINES)
                .collect(),
        })
    }

    /// Whether enough is known to check a download.
    pub fn can_be_checked(&self) -> bool {
        self.bytes > 0 && !self.sha256.is_empty()
    }

    pub fn file_name(&self) -> String {
        format!("a-real-engine-{}-setup.exe", self.version)
    }

    /// The page about it on GitHub.
    pub fn page(&self) -> String {
        format!("{RELEASES}/tag/v{}", self.version)
    }
}

/// One line without anything that is not a letter or a sign.
fn plain(line: &str) -> String {
    let line: String = line.chars().filter(|c| !c.is_control()).collect();
    let line = line.trim();
    if line.chars().count() <= LETTERS {
        return line.into();
    }
    let short: String = line.chars().take(LETTERS - 1).collect();
    format!("{}…", short.trim_end())
}

/// Where versions are looked for.
#[derive(Debug, Clone)]
pub struct Source {
    /// The folder on another server, in tests only.
    test: Option<String>,
}

impl Source {
    /// The website and GitHub.
    pub fn usual() -> Self {
        // Finished programs do not even contain the name of this variable:
        // `installer/build.ps1` looks.
        #[cfg(debug_assertions)]
        if let Ok(address) = std::env::var("REAL_TEST_UPDATES") {
            return Self::test(&address);
        }
        Self { test: None }
    }

    /// A server on this computer.
    #[cfg(debug_assertions)]
    pub fn test(address: &str) -> Self {
        assert!(address.starts_with("http://127.0.0.1:"));
        Self {
            test: Some(address.trim_end_matches('/').into()),
        }
    }

    pub fn latest(&self) -> String {
        match &self.test {
            Some(base) => format!("{base}/latest.json"),
            None => LATEST.into(),
        }
    }

    pub fn setup(&self, release: &Release) -> String {
        let (version, name) = (&release.version, release.file_name());
        match &self.test {
            Some(base) => format!("{base}/{name}"),
            None => format!("{RELEASES}/download/v{version}/{name}"),
        }
    }

    /// The protocols `curl` may use, also where it is sent on to.
    pub fn protocols(&self) -> &'static str {
        match self.test {
            Some(_) => "=http",
            None => "=https",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_compared_by_their_numbers() {
        assert!(is_newer("0.2.0", "0.1.0"));
        assert!(is_newer("0.10.0", "0.9.3"));
        assert!(is_newer("1.0", "0.9.9"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1.0"));
        assert!(!is_newer("soon", "0.1.0"));
    }

    #[test]
    fn only_what_looks_right_is_taken_from_the_website() {
        // As it was up to 0.4.1: enough to tell, not enough to download.
        let old = Release::read(r#"{"bytes": 1, "version": "0.2.0"}"#).unwrap();
        assert_eq!(old.version, "0.2.0");
        assert!(!old.can_be_checked());
        for bad in [
            r#"{"version": "<b>0.2</b>"}"#,
            r#"{"version": "+1.2"}"#,
            r#"{"version": "1/../../2"}"#,
            "not found",
        ] {
            assert_eq!(Release::read(bad), None, "{bad}");
        }
        let hash = "AB".repeat(32);
        let text = serde_json::json!({
            "version": "0.5.0", "bytes": 5, "sha256": hash, "address": "https://example.com/x.exe",
            "news": ["Tile\u{7}maps", "", "x".repeat(400), 3, "a", "b", "c", "d", "e"],
        });
        let new = Release::read(&text.to_string()).unwrap();
        assert!(new.can_be_checked());
        assert_eq!(new.sha256, "ab".repeat(32));
        assert_eq!(new.news.len(), LINES);
        assert_eq!(new.news[0], "Tilemaps");
        assert_eq!(new.news[1].chars().count(), LETTERS);
        // The address comes from the version alone.
        assert_eq!(
            Source { test: None }.setup(&new),
            "https://github.com/sysoutch/A-Real-Engine/releases/download/v0.5.0/a-real-engine-0.5.0-setup.exe"
        );
    }
}
