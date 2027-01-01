//! A direct connection between two players, with some channels in it.
//!
//! One side makes an offer, the other one answers. Both also find out under
//! which addresses they can be reached. Somebody else has to carry these texts
//! over, which are the same ones as in browsers: SDP and ICE candidates.

#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
mod pipe;
#[cfg(not(target_arch = "wasm32"))]
mod relays;
#[cfg(not(target_arch = "wasm32"))]
pub mod secrets;
#[cfg(not(target_arch = "wasm32"))]
mod stun;
#[cfg(not(target_arch = "wasm32"))]
mod turn;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(not(target_arch = "wasm32"))]
pub use native::{own_addresses, Link};
#[cfg(target_arch = "wasm32")]
pub use web::Link;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

use std::time::Duration;

use serde::{Deserialize, Serialize};

/// The largest message that all browsers take.
pub const LARGEST_MESSAGE: usize = 64 << 10;
/// The largest one that can be sent, to those that take it.
pub const LARGEST_SENT: usize = 256 << 10;

/// Why there is no connection if it may only go over a relay.
pub const NO_RELAY: &str = "this game only connects through a relay, and its lobby has none";
#[cfg(target_arch = "wasm32")]
const SILENT_RELAY: &str = "the relay cannot be reached";

/// Servers that pass everything on between two players (TURN), and the login for
/// them, which is only good for a while.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Relay {
    /// All of the same relay, such as `turn:turn.example.com:3478?transport=udp`.
    pub urls: Vec<String>,
    pub username: String,
    pub credential: String,
}

#[cfg(not(target_arch = "wasm32"))]
impl Relay {
    /// A login that ends by itself, for a relay that knows the same secret, such as
    /// coturn with `use-auth-secret`.
    pub fn for_a_while(urls: &[String], secret: &str, name: &str, time: Duration) -> Self {
        let now = std::time::SystemTime::UNIX_EPOCH
            .elapsed()
            .unwrap_or_default();
        let username = format!("{}:{name}", (now + time).as_secs());
        let signature = secrets::sign(secret.as_bytes(), &[username.as_bytes()]);
        Self {
            urls: urls.to_vec(),
            username,
            credential: base64::encode(signature),
        }
    }
}

/// How two players may find a way to each other.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ways {
    /// Those that tell the address outside, such as `stun:stun.example.com:3478`.
    pub servers: Vec<String>,
    pub relays: Vec<Relay>,
    /// Everything goes over a relay, and the other player never learns an
    /// address of this computer.
    pub relay_only: bool,
}

/// Whether a candidate is a place at a relay.
#[cfg(any(test, target_arch = "wasm32"))]
fn is_relayed(candidate: &str) -> bool {
    candidate.contains(" typ relay")
}

/// A candidate without the address from which the relay was asked. Some browsers
/// tell it along.
#[cfg(any(test, target_arch = "wasm32"))]
fn without_origin(candidate: &str) -> String {
    let mut words: Vec<&str> = candidate.split(' ').collect();
    for at in 1..words.len() {
        match words[at - 1] {
            "raddr" => words[at] = "0.0.0.0",
            "rport" => words[at] = "0",
            _ => {}
        }
    }
    words.join(" ")
}

/// How messages of a channel travel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelKind {
    pub label: String,
    /// They arrive in the order in which they were sent.
    pub ordered: bool,
    /// How often a lost one is sent again. `None` until it arrives.
    pub retries: Option<u16>,
}

impl ChannelKind {
    /// Everything arrives, in order.
    pub fn sure(label: &str) -> Self {
        Self {
            label: label.into(),
            ordered: true,
            retries: None,
        }
    }

    /// Lost messages stay lost, so that they never hold up newer ones.
    pub fn quick(label: &str) -> Self {
        Self {
            label: label.into(),
            ordered: false,
            retries: Some(0),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkEvent {
    /// For the other side, who gives it to [`Link::describe`]. An offer or an answer.
    Description { is_offer: bool, sdp: String },
    /// An address of this side, for [`Link::candidate`] of the other one.
    Candidate(String),
    /// Both sides reach each other.
    Connected,
    /// A channel can be used, by its label.
    Open(String),
    Message {
        channel: String,
        is_text: bool,
        data: Vec<u8>,
    },
    /// The other side is gone or was never reached. Nothing follows.
    Closed(String),
}

/// A bad network, to try a game with. It holds up what this side sends.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Trouble {
    pub delay: Duration,
    /// Up to this much more, by chance.
    pub jitter: Duration,
    /// The part of the packets that get lost, from 0 to 1.
    pub loss: f32,
}
