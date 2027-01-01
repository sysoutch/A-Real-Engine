//! A relay (TURN) on this computer, to try games with "Relay only":
//! `cargo run --example relay -- [127.0.0.1:3478] [secret]`, and then
//! `TURN_SECRET=secret real_lobby --turn turn:127.0.0.1:3478`.
//! It is made for tests and not for the internet. It takes UDP and TCP, and with the
//! variable `NO_UDP` only TCP, as in a network that lets nothing else out.
//!
//! `--host ws://127.0.0.1:7780 NAME` also opens a game with this name at a lobby, as a
//! computer that others meet only over the relay. `web/relay.mjs` uses both.

#[cfg(not(target_arch = "wasm32"))]
#[allow(dead_code)]
#[path = "../tests/relay/mod.rs"]
mod relay;

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    use std::sync::atomic::Ordering;
    use std::time::Duration;

    let words: Vec<String> = std::env::args().skip(1).collect();
    if let [flag, lobby, game] = &words[..] {
        assert_eq!(flag, "--host", "unknown");
        return host(lobby, game);
    }
    let mut words = words.into_iter();
    let address = words.next().unwrap_or("127.0.0.1:3478".into());
    let secret = words.next().unwrap_or("secret".into());
    let doors = relay::Doors {
        packets: std::env::var_os("NO_UDP").is_none(),
        streams: true,
        ..Default::default()
    };
    let relay = relay::start_with(address.parse().expect("no address"), &secret, doors);
    println!("A relay for tests at turn:{}", relay.address);
    let mut before = 0;
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let passed = relay.counts.passed.load(Ordering::Relaxed);
        if passed != before {
            let places = relay.counts.places.load(Ordering::Relaxed);
            println!("{places} players had a place, {passed} packets went through");
            before = passed;
        }
    }
}

/// Opens a game and says what happens in it, until somebody was there and left.
#[cfg(not(target_arch = "wasm32"))]
fn host(lobby: &str, game: &str) {
    use real_net::{Joining, Session, SessionEvent};

    let joining = Joining {
        lobby: lobby.into(),
        game: game.into(),
        name: "Computer".into(),
        relay_only: true,
    };
    let mut session = Session::host(joining, 2);
    loop {
        while let Some(event) = session.poll() {
            println!("{event:?}");
            if matches!(event, SessionEvent::Left(..) | SessionEvent::Ended(_)) {
                return;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {}
