use super::*;
use crate::lobby::{Lobby, LobbySettings};

const PATIENCE: Duration = Duration::from_secs(20);

fn lobby() -> (Lobby, String) {
    let lobby = Lobby::start(LobbySettings::new(([127, 0, 0, 1], 0).into())).unwrap();
    let address = format!("ws://{}", lobby.address());
    (lobby, address)
}

fn joining(lobby: &str, name: &str) -> Joining {
    Joining {
        lobby: lobby.into(),
        game: "test".into(),
        name: name.into(),
        relay_only: false,
    }
}

/// Lets all of them go on until one of them has this event.
fn wait(
    sessions: &mut [&mut Session],
    heard: &mut Vec<(usize, SessionEvent)>,
    done: impl Fn(&[(usize, SessionEvent)]) -> bool,
) {
    let began = Instant::now();
    while !done(heard) {
        assert!(began.elapsed() < PATIENCE, "{heard:?}");
        for (index, session) in sessions.iter_mut().enumerate() {
            while let Some(event) = session.poll() {
                heard.push((index, event));
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn players_find_each_other_talk_and_leave() {
    let (lobby, address) = lobby();
    let mut heard = Vec::new();
    let mut host = Session::host(joining(&address, "Ada"), 3);
    wait(&mut [&mut host], &mut heard, |heard| !heard.is_empty());
    let code = host.code().to_string();
    assert_eq!(heard, [(0, SessionEvent::Hosting(code.clone()))]);

    // As people type it.
    let typed = format!(" {}-{} ", code[..2].to_lowercase(), &code[2..]);
    let mut bob = Session::join(joining(&address, " Bob\n"), &typed);
    wait(&mut [&mut host, &mut bob], &mut heard, |heard| {
        heard.contains(&(1, SessionEvent::Joined(2)))
    });
    assert!(heard.contains(&(0, SessionEvent::Arrived(2))));
    // Without a name, and after the lobby is gone for those who are in it.
    let mut third = Session::join(joining(&address, ""), &code);
    wait(
        &mut [&mut host, &mut bob, &mut third],
        &mut heard,
        |heard| {
            heard.contains(&(2, SessionEvent::Joined(3)))
                && heard.contains(&(1, SessionEvent::Arrived(3)))
        },
    );
    let names = |session: &Session| {
        let names = session.players().iter().map(|player| player.name.clone());
        names.collect::<Vec<_>>()
    };
    assert_eq!(names(&bob), ["Ada", "Bob", "Player 3"]);
    assert_eq!(names(&bob), names(&host));
    let mut fourth = Session::join(joining(&address, ""), &code);
    let full = (3, SessionEvent::Ended("this game is full".into()));
    let mut late = Vec::new();
    wait(
        &mut [&mut host, &mut bob, &mut third, &mut fourth],
        &mut late,
        |heard| {
            heard
                .iter()
                .any(|(who, event)| *who == 3 && matches!(event, SessionEvent::Ended(_)))
        },
    );
    assert!(late.contains(&full), "{late:?}");
    drop(lobby);

    host.send(Some(2), true, b"only for Bob").unwrap();
    host.send(None, false, b"for all").unwrap();
    third.send(None, true, b"to the host").unwrap();
    assert!(host.send(None, true, &vec![0; LARGEST_MESSAGE]).is_err());
    let message = |from, sure, data: &[u8]| SessionEvent::Message {
        from,
        sure,
        data: data.into(),
    };
    let mut heard = Vec::new();
    wait(
        &mut [&mut host, &mut bob, &mut third],
        &mut heard,
        |heard| {
            heard.contains(&(1, message(1, true, b"only for Bob")))
                && heard.contains(&(1, message(1, false, b"for all")))
                && heard.contains(&(2, message(1, false, b"for all")))
                && heard.contains(&(0, message(3, true, b"to the host")))
        },
    );
    assert!(!heard.contains(&(2, message(1, true, b"only for Bob"))));

    drop(third);
    host.kick(2, "rude");
    let mut heard = Vec::new();
    wait(&mut [&mut host, &mut bob], &mut heard, |heard| {
        heard.contains(&(1, SessionEvent::Ended("rude".into())))
            && heard
                .iter()
                .any(|(who, event)| *who == 0 && matches!(event, SessionEvent::Left(3, _)))
    });
    assert_eq!(host.players().len(), 1);
}

#[test]
fn wrong_codes_and_missing_lobbies_are_told() {
    let (lobby, address) = lobby();
    let ends = |mut session: Session| {
        let mut heard = Vec::new();
        wait(&mut [&mut session], &mut heard, |heard| !heard.is_empty());
        assert_eq!(session.state(), State::Ended);
        heard.remove(0).1
    };
    let ended = |why: &str| SessionEvent::Ended(why.into());
    let wrong = Session::join(joining(&address, "Bob"), "AAAAA");
    assert_eq!(ends(wrong), ended("there is no game with this code"));
    let mut host = Session::host(joining(&address, "Ada"), 4);
    wait(&mut [&mut host], &mut Vec::new(), |heard| !heard.is_empty());
    let mut other = joining(&address, "Bob");
    other.game = "another".into();
    assert_eq!(
        ends(Session::join(other, host.code())),
        ended("this code belongs to another game")
    );
    host.set_open(false);
    std::thread::sleep(Duration::from_millis(100));
    let late = Session::join(joining(&address, "Bob"), host.code());
    assert_eq!(ends(late), ended("this game lets nobody in now"));
    drop(lobby);
    let nobody = Session::host(joining(&address, "Ada"), 4);
    assert_eq!(ends(nobody), ended("the lobby cannot be reached"));
}
