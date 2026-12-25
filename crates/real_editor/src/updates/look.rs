//! Asks the website which version is the newest.

use std::process::Stdio;
use std::sync::mpsc::{channel, Receiver, TryRecvError};

use super::release::{own_version, Release, Source};
use super::system::curl;

/// A look that is under way.
pub struct Look(Receiver<Option<Release>>);

impl Look {
    /// Asks in the background, so that the editor never waits for the network.
    pub fn start(source: Source) -> Self {
        let (sender, receiver) = channel();
        std::thread::spawn(move || sender.send(read(&source)).ok());
        Self(receiver)
    }

    /// The newest version once it is known, or `Some(None)` if it could not be
    /// found out.
    pub fn result(&self) -> Option<Option<Release>> {
        match self.0.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(None),
        }
    }
}

/// How the editor calls itself when it asks for a file.
pub fn agent() -> String {
    format!("A Real Engine {}", own_version())
}

fn read(source: &Source) -> Option<Release> {
    let output = curl()
        .args(["--fail", "--silent", "--max-time", "10"])
        .args(["--max-filesize", "100000"])
        .args(["--proto", source.protocols()])
        .args(["--user-agent", &agent(), &source.latest()])
        .stdout(Stdio::piped())
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    Release::read(&String::from_utf8(output.stdout).ok()?)
}
