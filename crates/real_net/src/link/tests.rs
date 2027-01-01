use std::time::{Duration, Instant};

use super::*;

/// Lost messages are only sent again after 3 seconds, then 6 and so on.
const PATIENCE: Duration = Duration::from_secs(40);

/// Two players in one program who hand each other the texts themselves.
struct Pair {
    links: [Link; 2],
    heard: [Vec<LinkEvent>; 2],
}

impl Pair {
    fn new(trouble: Trouble) -> Self {
        let links = [Link::new(&Ways::default()), Link::new(&Ways::default())];
        links.iter().for_each(|link| link.trouble(trouble));
        links[0].offer(&[ChannelKind::quick("state"), ChannelKind::sure("events")]);
        Self {
            links,
            heard: Default::default(),
        }
    }

    fn until(&mut self, what: &str, done: impl Fn(&[Vec<LinkEvent>; 2]) -> bool) {
        let began = Instant::now();
        while !done(&self.heard) {
            assert!(began.elapsed() < PATIENCE, "{what}: {:?}", self.heard);
            for from in 0..2 {
                while let Some(event) = self.links[from].poll() {
                    let other = &self.links[1 - from];
                    match &event {
                        LinkEvent::Description { is_offer, sdp } => other.describe(*is_offer, sdp),
                        LinkEvent::Candidate(text) => other.candidate(text),
                        _ => {}
                    }
                    self.heard[from].push(event);
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

fn has(heard: &[LinkEvent], label: &str) -> bool {
    heard.contains(&LinkEvent::Open(label.into()))
}

fn messages<'a>(heard: &'a [LinkEvent], label: &str) -> Vec<&'a [u8]> {
    let of = |event: &'a LinkEvent| match event {
        LinkEvent::Message { channel, data, .. } if channel == label => Some(&data[..]),
        _ => None,
    };
    heard.iter().filter_map(of).collect()
}

fn both_open(heard: &[Vec<LinkEvent>; 2]) -> bool {
    heard
        .iter()
        .all(|one| has(one, "state") && has(one, "events"))
}

#[test]
fn a_candidate_tells_nothing_about_the_computer() {
    let text = "candidate:1 1 udp 41 203.0.113.9 5000 typ relay raddr 192.168.1.20 rport 61000 generation 0";
    assert!(is_relayed(text));
    assert_eq!(
        without_origin(text),
        "candidate:1 1 udp 41 203.0.113.9 5000 typ relay raddr 0.0.0.0 rport 0 generation 0"
    );
}

#[test]
fn two_players_talk_both_ways_and_one_leaves() {
    let mut pair = Pair::new(Trouble::default());
    pair.until("they connect", both_open);
    pair.links[0].send("events", true, "Grüezi".as_bytes());
    let large = vec![7; LARGEST_SENT];
    pair.links[1].send("events", false, &large);
    pair.links[1].send("state", false, &[1, 2, 3]);
    pair.until("messages arrive", |heard| {
        messages(&heard[0], "events").len() == 1
            && messages(&heard[0], "state").len() == 1
            && messages(&heard[1], "events").len() == 1
    });
    let text = LinkEvent::Message {
        channel: "events".into(),
        is_text: true,
        data: "Grüezi".into(),
    };
    assert!(pair.heard[1].contains(&text));
    assert_eq!(messages(&pair.heard[0], "events"), [&large[..]]);
    let began = Instant::now();
    while pair.links[1].waiting() > 0 {
        assert!(began.elapsed() < PATIENCE);
        std::thread::sleep(Duration::from_millis(1));
    }
    // Whoever leaves says so, and the other one need not wait for silence.
    let [first, mut second] = pair.links;
    drop(first);
    let began = Instant::now();
    while !matches!(second.poll(), Some(LinkEvent::Closed(_))) {
        assert!(began.elapsed() < Duration::from_secs(3), "nobody noticed");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_bad_network_loses_only_what_may_get_lost() {
    let mut pair = Pair::new(Trouble {
        delay: Duration::from_millis(30),
        jitter: Duration::from_millis(20),
        loss: 0.05,
    });
    pair.until("they connect", both_open);
    const MANY: usize = 200;
    for number in 0..MANY {
        pair.links[0].send("events", false, &(number as u32).to_le_bytes());
        pair.links[0].send("state", false, &(number as u32).to_le_bytes());
        std::thread::sleep(Duration::from_millis(1));
    }
    pair.until("all sure ones arrive", |heard| {
        messages(&heard[1], "events").len() == MANY
    });
    let order = (0..MANY as u32).map(u32::to_le_bytes).collect::<Vec<_>>();
    assert_eq!(messages(&pair.heard[1], "events"), order);
    let quick = messages(&pair.heard[1], "state").len();
    assert!(
        quick < MANY && quick > MANY / 2,
        "{quick} of {MANY} arrived"
    );
}
