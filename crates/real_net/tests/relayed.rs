//! Players who only meet over a relay, and never learn where the other one is.
#![cfg(not(target_arch = "wasm32"))]

mod relay;

use std::net::UdpSocket;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use real_net::link::{ChannelKind, Link, LinkEvent, Relay, Ways, NO_RELAY};
use real_net::lobby::{Lobby, LobbySettings, RelayServer};
use real_net::{Joining, Session, SessionEvent, State};

const PATIENCE: Duration = Duration::from_secs(25);
const SECRET: &str = "a secret of the test";
const LARGE: usize = 200_000;

fn here() -> std::net::SocketAddr {
    ([127, 0, 0, 1], 0).into()
}

fn login(urls: &str, secret: &str) -> Relay {
    Relay::for_a_while(&[urls.into()], secret, "ada", Duration::from_secs(60))
}

fn ways(relays: Vec<Relay>, relay_only: bool) -> Ways {
    Ways {
        servers: Vec::new(),
        relays,
        relay_only,
    }
}

/// Connects two players, and lets them say something large. Returns what both heard.
fn talk(ways: [Ways; 2]) -> [Vec<LinkEvent>; 2] {
    let mut links = ways.map(|ways| Link::new(&ways));
    let mut heard = [Vec::new(), Vec::new()];
    links[0].offer(&[ChannelKind::quick("state"), ChannelKind::sure("events")]);
    let began = Instant::now();
    let mut is_said = false;
    let came = |heard: &[LinkEvent]| {
        let large = |event: &LinkEvent| matches!(event, LinkEvent::Message { data, .. } if data.len() == LARGE);
        heard.iter().any(large)
    };
    while !heard.iter().all(|heard| came(heard)) {
        assert!(began.elapsed() < PATIENCE, "{heard:?}");
        for from in 0..2 {
            while let Some(event) = links[from].poll() {
                match &event {
                    LinkEvent::Description { is_offer, sdp } => {
                        links[1 - from].describe(*is_offer, sdp)
                    }
                    LinkEvent::Candidate(text) => links[1 - from].candidate(text),
                    LinkEvent::Closed(_) => {
                        heard[from].push(event);
                        return heard;
                    }
                    _ => {}
                }
                heard[from].push(event);
            }
        }
        let open = |heard: &Vec<LinkEvent>| heard.contains(&LinkEvent::Open("events".into()));
        if !is_said && heard.iter().all(open) {
            is_said = true;
            links
                .iter()
                .for_each(|link| link.send("events", false, &vec![7; LARGE]));
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    heard
}

/// Everything that one player tells the other about its addresses.
fn told(heard: &[LinkEvent]) -> Vec<String> {
    let text = |event: &LinkEvent| match event {
        LinkEvent::Description { sdp: text, .. } | LinkEvent::Candidate(text) => {
            let lines = text.lines().filter(|line| line.contains("candidate:"));
            lines.map(str::to_string).collect()
        }
        _ => Vec::new(),
    };
    heard.iter().flat_map(text).collect()
}

fn count(number: &AtomicUsize) -> usize {
    number.load(Ordering::Relaxed)
}

#[test]
fn nobody_sees_an_address_and_everything_arrives() {
    let relay = relay::start(here(), SECRET);
    let login = || vec![login(&format!("turn:{}", relay.address), SECRET)];
    let heard = talk([ways(login(), true), ways(login(), true)]);
    for heard in &heard {
        let told = told(heard);
        assert!(!told.is_empty());
        for text in told {
            assert!(text.contains("typ relay raddr 0.0.0.0 rport 0"), "{text}");
        }
    }
    assert!(count(&relay.counts.passed) > 2 * LARGE / 1500);
    assert_eq!(count(&relay.counts.places), 2);
    std::thread::sleep(Duration::from_millis(300));
    // Nobody waits for the answer to a goodbye, so a relay that wants a newer nonce
    // just then keeps the place until its time is over.
    assert!(count(&relay.counts.given_back) > 0);
}

#[test]
fn one_player_can_hide_from_another_one_who_does_not() {
    let relay = relay::start(here(), SECRET);
    let login = || {
        vec![login(
            &format!("turn:{}?transport=udp", relay.address),
            SECRET,
        )]
    };
    for hidden in 0..2 {
        let heard = talk([ways(login(), hidden == 0), ways(login(), hidden == 1)]);
        assert!(told(&heard[hidden])
            .iter()
            .all(|text| text.contains("typ relay")));
        assert!(told(&heard[1 - hidden])
            .iter()
            .any(|text| text.contains("typ host")));
    }
}

#[test]
fn a_direct_way_is_taken_if_it_may_be() {
    let relay = relay::start(here(), SECRET);
    let login = || vec![login(&format!("turn:{}", relay.address), SECRET)];
    talk([ways(login(), false), ways(login(), false)]);
    let passed = count(&relay.counts.passed);
    assert!(
        passed < LARGE / 1500,
        "{passed} packets went over the relay"
    );
}

#[test]
fn a_relay_that_does_not_work_is_told() {
    let relay = relay::start(here(), SECRET);
    let address = format!("turn:{}", relay.address);
    let cases = [
        (vec![], NO_RELAY),
        // Nothing in it that could be asked.
        (
            vec![login("turns:a.example?transport=udp", SECRET)],
            NO_RELAY,
        ),
        (
            vec![login(&address, "another secret")],
            "the relay does not accept the login",
        ),
    ];
    for (relays, why) in cases {
        let heard = talk([ways(relays.clone(), true), ways(relays.clone(), true)]);
        let closed = LinkEvent::Closed(why.into());
        let is_told = heard.iter().any(|heard| heard.contains(&closed));
        assert!(is_told, "{why}: {heard:?}");
        // Without the wish to hide, the players connect as before.
        talk([ways(relays.clone(), false), ways(relays, false)]);
    }
    // One that says nothing holds nobody up. How long it is asked is tested in `turn.rs`.
    let silent = UdpSocket::bind(here()).unwrap();
    let silent = format!("turn:{}", silent.local_addr().unwrap());
    let relays = || vec![login(&silent, SECRET)];
    talk([ways(relays(), false), ways(relays(), false)]);
}

/// Players whose network lets no packets (UDP) out.
#[test]
fn a_connection_to_the_relay_is_enough() {
    let doors = relay::Doors {
        streams: true,
        ..Default::default()
    };
    let relay = relay::start_with(here(), SECRET, doors);
    let address = relay.address;
    let urls = ["udp", "tcp"].map(|way| format!("turn:{address}?transport={way}"));
    let login = || {
        vec![Relay::for_a_while(
            &urls,
            SECRET,
            "ada",
            Duration::from_secs(60),
        )]
    };
    let began = Instant::now();
    let heard = talk([ways(login(), true), ways(login(), true)]);
    // It does not wait until the silent way is given up.
    assert!(began.elapsed() < Duration::from_secs(5));
    for heard in &heard {
        let told = told(heard);
        assert!(told.iter().all(|text| text.contains("typ relay")));
    }
    assert!(count(&relay.counts.passed) > LARGE / 1500);
    assert_eq!(count(&relay.counts.places), 2);
}

/// As with a relay whose login is right, but that somebody else may pretend to be.
#[test]
fn an_encrypted_way_needs_a_valid_certificate() {
    let made = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
    let key = rustls::pki_types::PrivatePkcs8KeyDer::from(made.signing_key.serialize_der());
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![made.cert.der().clone()], key.into())
        .unwrap();
    let doors = relay::Doors {
        secure: Some(Arc::new(config)),
        ..Default::default()
    };
    let relay = relay::start_with(here(), SECRET, doors);
    let port = relay.secure.unwrap().port();
    let login = |host: &str| {
        let url = format!("turns:{host}:{port}?transport=tcp");
        vec![login(&url, SECRET)]
    };
    let refused = |host: &str| {
        let heard = talk([ways(login(host), true), ways(login(host), true)]);
        let why = LinkEvent::Closed("the certificate of the relay is not valid".into());
        assert!(
            heard.iter().any(|heard| heard.contains(&why)),
            "{host}: {heard:?}"
        );
    };
    refused("localhost");

    // Now this computer trusts it, but only under its own name.
    let text = base64::encode(made.cert.der());
    let file = std::env::temp_dir().join(format!("real-relay-{port}.pem"));
    let text = format!("-----BEGIN CERTIFICATE-----\n{text}\n-----END CERTIFICATE-----\n");
    std::fs::write(&file, text).unwrap();
    std::env::set_var("SSL_CERT_FILE", &file);
    talk([
        ways(login("localhost"), true),
        ways(login("localhost"), true),
    ]);
    assert!(count(&relay.counts.passed) > LARGE / 1500);
    refused("127.0.0.1");
    std::fs::remove_file(file).ok();
}

fn joining(lobby: &Lobby, name: &str) -> Joining {
    Joining {
        lobby: format!("ws://{}", lobby.address()),
        game: "test".into(),
        name: name.into(),
        relay_only: true,
    }
}

fn wait(
    sessions: &mut [&mut Session],
    done: impl Fn(&[&mut Session], &[SessionEvent]) -> bool,
) -> Vec<SessionEvent> {
    let began = Instant::now();
    let mut heard = Vec::new();
    while !done(sessions, &heard) {
        assert!(began.elapsed() < PATIENCE, "{heard:?}");
        for session in sessions.iter_mut() {
            heard.extend(std::iter::from_fn(|| session.poll()));
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    heard
}

#[test]
fn a_lobby_hands_out_the_login() {
    let relay = relay::start(here(), SECRET);
    let mut settings = LobbySettings::new(here());
    settings.relay = Some(RelayServer {
        urls: vec![format!("turn:{}", relay.address)],
        secret: SECRET.into(),
    });
    assert!(!format!("{settings:?}").contains(SECRET));
    let lobby = Lobby::start(settings).unwrap();
    let mut host = Session::host(joining(&lobby, "Ada"), 4);
    wait(&mut [&mut host], |all, _| all[0].state() == State::Hosting);
    let mut guest = Session::join(joining(&lobby, "Bob"), host.code());
    wait(&mut [&mut host, &mut guest], |all, _| {
        all[1].state() == State::Joined
    });
    host.send(None, true, b"hello").unwrap();
    wait(&mut [&mut host, &mut guest], |_, heard| {
        heard
            .iter()
            .any(|event| matches!(event, SessionEvent::Message { data, .. } if data == b"hello"))
    });
    assert!(count(&relay.counts.passed) > 0);
}

#[test]
fn without_a_relay_nobody_is_shown() {
    let lobby = Lobby::start(LobbySettings::new(here())).unwrap();
    let mut host = Session::host(joining(&lobby, "Ada"), 4);
    let heard = wait(&mut [&mut host], |_, heard| !heard.is_empty());
    assert_eq!(heard, [SessionEvent::Ended(NO_RELAY.into())]);
}
