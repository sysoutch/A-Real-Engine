//! Games over the network, with one player as host. The computers of the
//! players talk to each other directly (WebRTC), also with browsers. A small
//! server, the lobby, only helps them to find each other.
//!
//! Nothing here waits: everything is asked for what happened, once a frame.
//! What comes in is never trusted: it is limited in size and rate.

#[cfg(not(target_arch = "wasm32"))]
pub mod fetch;
pub mod link;
pub mod lobby;
pub mod session;
pub mod socket;

pub use link::{ChannelKind, Link, LinkEvent, Relay, Trouble, Ways};
pub use session::{Joining, Player, PlayerId, Session, SessionEvent, State};
pub use socket::{Socket, SocketEvent};
