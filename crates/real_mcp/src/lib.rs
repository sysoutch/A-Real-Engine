//! How an assistant finds the open editor.
//!
//! The editor listens on this computer only. It writes a small file, a "door",
//! that says where, and with which key. The program in `main.rs` speaks the
//! Model Context Protocol with the assistant and passes every tool call on
//! through that door. The tools themselves are part of the editor, so new
//! ones need no change here.
#![cfg(not(target_arch = "wasm32"))]

use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// How long a tool may take. Starting a game with C# scripts builds them first.
const PATIENCE: Duration = Duration::from_secs(300);

/// Where a running editor can be reached.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Door {
    pub port: u16,
    /// Only who can read the file can use the door.
    pub key: String,
    /// The folder of the open project, if there is one.
    pub project: Option<String>,
    /// The editor's process, which names the file.
    pub process: u32,
    /// The editor's program file. Editors before 0.5.0 do not say it.
    #[serde(default)]
    pub program: Option<String>,
}

fn home() -> PathBuf {
    std::env::temp_dir().join("a-real-engine")
}

/// A new version that is being installed. The editor writes it before it
/// closes, and the one that opens afterwards reads and removes it. Until then
/// it tells an assistant why no editor is open.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Update {
    /// The version that was replaced, and the new one.
    pub from: String,
    pub to: String,
    /// The folder of the project that was open.
    pub project: Option<String>,
    /// In seconds since 1970.
    pub started: u64,
}

/// An installer that takes longer than this, in seconds, has failed.
const LONGEST_UPDATE: u64 = 10 * 60;

impl Update {
    fn file() -> PathBuf {
        home().join("update.json")
    }

    pub fn write(&self) -> Result<(), String> {
        let text = serde_json::to_string(self).map_err(|error| error.to_string())?;
        std::fs::create_dir_all(home())
            .and_then(|()| std::fs::write(Self::file(), text))
            .map_err(|error| format!("could not write the note about the update: {error}"))
    }

    pub fn read() -> Option<Self> {
        serde_json::from_str(&std::fs::read_to_string(Self::file()).ok()?).ok()
    }

    pub fn remove() {
        // Missing is fine.
        std::fs::remove_file(Self::file()).ok();
    }

    pub fn is_under_way(&self) -> bool {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.map_or(0, |time| time.as_secs());
        now.saturating_sub(self.started) < LONGEST_UPDATE
    }
}

fn doors_folder() -> PathBuf {
    home().join("editors")
}

/// The tools of the editor that ran last, for when none is open.
pub fn tools_file() -> PathBuf {
    home().join("tools.json")
}

impl Door {
    fn file(process: u32) -> PathBuf {
        doors_folder().join(format!("{process}.json"))
    }

    pub fn write(&self) -> Result<(), String> {
        let text = serde_json::to_string(self).map_err(|error| error.to_string())?;
        std::fs::create_dir_all(doors_folder())
            .and_then(|()| std::fs::write(Self::file(self.process), text))
            .map_err(|error| format!("could not write the assistant's door: {error}"))
    }

    pub fn remove(process: u32) {
        // Missing is fine.
        std::fs::remove_file(Self::file(process)).ok();
    }

    /// The doors of all editors that answer, newest first. Files that editors
    /// left behind when they crashed are removed.
    pub fn all() -> Vec<Door> {
        let Ok(entries) = std::fs::read_dir(doors_folder()) else {
            return Vec::new();
        };
        let mut doors = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let door = std::fs::read_to_string(&path)
                .ok()
                .and_then(|text| serde_json::from_str::<Door>(&text).ok());
            let changed = entry.metadata().and_then(|data| data.modified()).ok();
            match door {
                Some(door) if door.connect(Duration::from_millis(300)).is_ok() => {
                    doors.push((changed, door));
                }
                _ => {
                    std::fs::remove_file(&path).ok();
                }
            }
        }
        doors.sort_by_key(|door| std::cmp::Reverse(door.0));
        doors.into_iter().map(|(_, door)| door).collect()
    }

    fn connect(&self, patience: Duration) -> std::io::Result<TcpStream> {
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, self.port));
        TcpStream::connect_timeout(&address, patience)
    }

    /// Runs a tool in the editor. The answer is the result of an MCP tool
    /// call: `content`, and `isError`.
    pub fn call(&self, tool: &str, arguments: &Value) -> Result<Value, String> {
        let problem = |error: std::io::Error| format!("the editor does not answer: {error}");
        let mut stream = self.connect(Duration::from_secs(2)).map_err(problem)?;
        stream.set_read_timeout(Some(PATIENCE)).map_err(problem)?;
        let request = json!({ "key": self.key, "tool": tool, "arguments": arguments });
        writeln!(stream, "{request}").map_err(problem)?;
        let mut line = String::new();
        BufReader::new(stream)
            .read_line(&mut line)
            .map_err(problem)?;
        if line.trim().is_empty() {
            return Err("the editor closed before it answered".into());
        }
        serde_json::from_str(&line).map_err(|error| format!("the editor answered oddly: {error}"))
    }
}

/// Whether two folders are the same one, however they are written.
pub fn same_folder(a: &Path, b: &Path) -> bool {
    let real = |path: &Path| std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let (a, b) = (real(a), real(b));
    if cfg!(windows) {
        a.to_string_lossy()
            .eq_ignore_ascii_case(&b.to_string_lossy())
    } else {
        a == b
    }
}

/// The answer of a tool that is only text.
pub fn text_result(text: impl Into<String>, is_error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text.into() }], "isError": is_error })
}
