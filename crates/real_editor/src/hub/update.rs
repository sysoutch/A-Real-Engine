//! Looks whether the website has a newer version of the engine.
//!
//! At most once a day, and only if the user did not turn it off, the editor
//! reads one small file from the website, which names the newest version.
//! Nothing about the user or their projects is sent. Without a connection
//! nothing happens, and the next start tries again.

use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{SystemTime, UNIX_EPOCH};

/// Written by `installer/build.ps1` and put online with the website.
const NEWEST: &str = "https://arealengine.com/download/latest.json";
/// Where the newer version can be had. Never taken from what was read.
pub const PAGE: &str = "https://arealengine.com/#start";
/// Seconds between two looks.
const EVERY: u64 = 20 * 60 * 60;

pub fn own_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |time| time.as_secs())
}

/// Whether it is time to look again.
pub fn is_due(looked: u64) -> bool {
    now().saturating_sub(looked) >= EVERY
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

/// A look that is under way.
pub struct Look(Receiver<String>);

impl Look {
    /// Asks in the background, so that the editor never waits for the network.
    pub fn start() -> Self {
        let (sender, receiver) = channel();
        std::thread::spawn(move || {
            if let Some(version) = read() {
                sender.send(version).ok();
            }
        });
        Self(receiver)
    }

    /// The newest version, once it is known.
    pub fn result(&self) -> Option<String> {
        self.0.try_recv().ok()
    }
}

/// Reads the file with `curl`, which Windows, macOS and most Linux systems
/// bring along, so the editor needs no network library of its own.
fn read() -> Option<String> {
    let mut command = Command::new("curl");
    let agent = format!("A Real Engine {}", own_version());
    command
        .args([
            "--fail",
            "--silent",
            "--max-time",
            "10",
            "--proto",
            "=https",
        ])
        .args(["--user-agent", &agent, NEWEST])
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window may flash up.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    let text = String::from_utf8(output.stdout).ok()?;
    version_in(&text)
}

/// The version a file from the website names, if it looks like one.
fn version_in(text: &str) -> Option<String> {
    let file: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let version = file.get("version")?.as_str()?;
    // It is shown in the editor, so it must be nothing but a version.
    let plain = version.len() <= 20 && numbers(version).is_some();
    plain.then(|| version.to_string())
}

/// Opens the page with the download in the browser.
pub fn open_page() {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    if let Err(error) = Command::new(program).arg(PAGE).spawn() {
        log::error!("could not open {PAGE}: {error}");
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
        assert_eq!(
            version_in(r#"{"bytes": 1, "version": "0.2.0"}"#).as_deref(),
            Some("0.2.0")
        );
        assert_eq!(version_in(r#"{"version": "<b>0.2</b>"}"#), None);
        assert_eq!(version_in("not found"), None);
    }
}
