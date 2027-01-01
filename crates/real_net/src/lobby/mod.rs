//! How players find each other. The host opens a room and gets a code for it.
//! Others give the code, and the lobby passes the first messages between them
//! and the host. Once they are connected to each other, it has nothing to do.

#[cfg(not(target_arch = "wasm32"))]
mod server;
#[cfg(not(target_arch = "wasm32"))]
pub use server::{Lobby, LobbySettings, RelayServer};

use serde::{Deserialize, Serialize};

use crate::link::Relay;

/// Where a lobby listens if nobody says otherwise.
pub const USUAL_PORT: u16 = 7780;
/// The largest text that a lobby takes. Descriptions of a connection have about 1 KB.
pub const LARGEST_TEXT: usize = 16 << 10;
/// Letters and digits that nobody mistakes for others.
#[cfg(not(target_arch = "wasm32"))]
const LETTERS: &[u8] = b"ACDEFGHJKLMNPQRTUVWXY34679";
#[cfg(not(target_arch = "wasm32"))]
const CODE_LENGTH: usize = 5;

/// Makes what somebody typed look like a code.
pub fn tidy_code(code: &str) -> String {
    let letters = code.chars().filter(|letter| letter.is_ascii_alphanumeric());
    letters.map(|letter| letter.to_ascii_uppercase()).collect()
}

/// What two players tell each other to get connected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Note {
    Offer(String),
    Answer(String),
    Candidate(String),
}

/// From a player to the lobby.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ask {
    Host {
        /// Rooms of other games cannot be joined.
        game: String,
        /// How many may join.
        guests: u16,
        /// The code from before, after the way to the lobby broke.
        #[serde(default)]
        code: Option<String>,
    },
    /// Without a code, it is the newest open game in the same home.
    Join { game: String, code: String },
    /// A host names the guest. Guests only talk with their host.
    Pass {
        #[serde(default)]
        to: u32,
        note: Note,
    },
    /// The host is done with a guest, which is connected, or not wanted for a reason.
    Forget {
        guest: u32,
        #[serde(default)]
        why: Option<String>,
    },
    /// The host lets nobody in any more, or again.
    Open(bool),
}

/// From the lobby to a player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Say {
    /// The room is there. `servers` tell players their address outside, and `relays`
    /// pass on what cannot go directly. It comes again when the login for them gets old.
    Hosting {
        code: String,
        servers: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        relays: Vec<Relay>,
    },
    Joined {
        servers: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        relays: Vec<Relay>,
    },
    /// Somebody wants to join.
    Guest(u32),
    From {
        guest: u32,
        note: Note,
    },
    /// A guest left before it was connected.
    Gone(u32),
    /// It did not work, for this reason. The connection ends.
    Refused(String),
}
