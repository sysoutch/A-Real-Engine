//! Downloads from a small server on this computer that can misbehave.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::system::hash_of;
use super::*;

/// What the server does wrong.
#[derive(Clone, Copy, PartialEq)]
enum Mood {
    Good,
    /// Sends other bytes than were released.
    Forged,
    /// Hangs up after a third of what is left, once.
    BreaksOff,
    /// Sends a little and then nothing more.
    Stalls,
    /// Has no such file.
    Empty,
}

struct Server {
    address: String,
    mood: Arc<Mutex<Mood>>,
    /// From where on each request wanted the file.
    asked: Arc<Mutex<Vec<usize>>>,
}

fn file() -> Vec<u8> {
    (0..3_000_000u32).map(|n| (n * 7 / 3) as u8).collect()
}

fn latest() -> String {
    serde_json::json!({
        "version": "99.0.0",
        "bytes": file().len(),
        "sha256": hash_of(&file()).unwrap(),
        "news": ["Something new"],
    })
    .to_string()
}

impl Server {
    fn start(mood: Mood) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (mood, asked) = (Arc::new(Mutex::new(mood)), Arc::new(Mutex::new(Vec::new())));
        let (moods, asks) = (mood.clone(), asked.clone());
        std::thread::spawn(move || {
            for mut visitor in listener.incoming().flatten() {
                let mut lines = BufReader::new(visitor.try_clone().unwrap()).lines();
                let request = lines.next().unwrap().unwrap();
                let mut from = 0;
                for line in lines.map_while(Result::ok).take_while(|l| !l.is_empty()) {
                    if let Some(range) = line.to_lowercase().strip_prefix("range: bytes=") {
                        from = range.trim_end_matches('-').parse().unwrap();
                    }
                }
                let mut mood = *moods.lock().unwrap();
                let mut body = file();
                if request.contains("latest.json") {
                    // Only the installer makes trouble.
                    body = latest().into_bytes();
                    mood = Mood::Good;
                } else {
                    asks.lock().unwrap().push(from);
                }
                if mood == Mood::Empty {
                    let none = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n";
                    visitor.write_all(none.as_bytes()).ok();
                    continue;
                }
                if mood == Mood::Forged {
                    body[1_000_000] ^= 1;
                }
                let all = body.len();
                let head = format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\n\
                     Content-Range: bytes {from}-{}/{all}\r\nConnection: close\r\n\r\n",
                    all - from,
                    all - 1
                );
                visitor.write_all(head.as_bytes()).ok();
                let end = match mood {
                    Mood::BreaksOff => from + (all - from) / 3,
                    Mood::Stalls => from + 100_000,
                    _ => all,
                };
                visitor.write_all(&body[from..end]).ok();
                match mood {
                    Mood::BreaksOff => *moods.lock().unwrap() = Mood::Good,
                    // Until the test goes on, however slow the computer is.
                    Mood::Stalls => {
                        let since = Instant::now();
                        while *moods.lock().unwrap() == Mood::Stalls
                            && since.elapsed() < Duration::from_secs(60)
                        {
                            std::thread::sleep(Duration::from_millis(20));
                        }
                    }
                    _ => {}
                }
            }
        });
        Self {
            address,
            mood,
            asked,
        }
    }
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let name = format!("real-updates-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        std::fs::remove_dir_all(&folder).ok();
        Self(folder)
    }

    fn setup(&self) -> PathBuf {
        self.0.join("a-real-engine-99.0.0-setup.exe")
    }

    fn part(&self) -> PathBuf {
        self.0.join("a-real-engine-99.0.0-setup.exe.part")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn until(updates: &mut Updates, done: impl Fn(&Updates) -> bool) {
    let since = Instant::now();
    while !done(updates) {
        let slow = since.elapsed() > Duration::from_secs(30);
        assert!(!slow, "still {:?}", updates.stage);
        updates.tick();
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn settled(updates: &Updates) -> bool {
    let works = matches!(updates.stage, Stage::Loading(..) | Stage::Checking);
    !works && !updates.is_looking()
}

/// Looks, finds the version, and starts to download it.
fn begin(server: &Server, folder: &Folder) -> Updates {
    let mut updates = Updates::trial(&server.address, &folder.0);
    updates.look = Some(look::Look::start(updates.source.clone()));
    until(&mut updates, settled);
    assert_eq!(updates.news().unwrap().version, "99.0.0");
    assert!(!updates.open, "nothing opens by itself");
    updates.download();
    updates
}

#[test]
fn a_broken_connection_goes_on_where_it_ended() {
    let (server, folder) = (Server::start(Mood::BreaksOff), Folder::new("breaks"));
    let mut updates = begin(&server, &folder);
    until(&mut updates, settled);
    assert_eq!(updates.stage, Stage::Ready(folder.setup()));
    assert_eq!(std::fs::read(folder.setup()).unwrap(), file());
    assert_eq!(*server.asked.lock().unwrap(), [0, 1_000_000]);
    // The next start only checks the file again.
    updates.stage = Stage::Found;
    updates.see_what_is_there();
    until(&mut updates, settled);
    assert_eq!(updates.stage, Stage::Ready(folder.setup()));
    assert_eq!(server.asked.lock().unwrap().len(), 2);
}

#[test]
fn a_file_that_does_not_match_is_deleted() {
    let (server, folder) = (Server::start(Mood::Forged), Folder::new("forged"));
    let mut updates = begin(&server, &folder);
    until(&mut updates, settled);
    assert_eq!(updates.stage, Stage::Failed(Problem::Wrong));
    assert!(!folder.setup().exists() && !folder.part().exists());
    // Nor is one that was changed after it was downloaded.
    std::fs::write(folder.setup(), b"something else").unwrap();
    let release = updates.release.clone().unwrap();
    let checked = download::checked(&folder.setup(), &release);
    assert_eq!(checked.err(), Some(Problem::Wrong));
    assert!(!folder.setup().exists());
}

#[test]
fn a_stopped_download_keeps_what_is_there() {
    let (server, folder) = (Server::start(Mood::Stalls), Folder::new("stops"));
    let mut updates = begin(&server, &folder);
    until(
        &mut updates,
        |updates| matches!(updates.stage, Stage::Loading(have, _) if have >= 90_000),
    );
    // A second window leaves it alone.
    let mut other = Updates::trial(&server.address, &folder.0);
    other.release = updates.release.clone();
    other.download();
    until(&mut other, settled);
    assert_eq!(other.stage, Stage::Failed(Problem::Busy));

    updates.stop();
    until(&mut updates, settled);
    // The last bytes that came are not in the file yet: `curl` collects some.
    let Stage::Stopped(have) = updates.stage else {
        panic!("{:?}", updates.stage);
    };
    assert!((90_000..=100_000).contains(&have), "{have}");
    *server.mood.lock().unwrap() = Mood::Good;
    updates.download();
    until(&mut updates, settled);
    assert_eq!(updates.stage, Stage::Ready(folder.setup()));
    assert_eq!(server.asked.lock().unwrap().last(), Some(&(have as usize)));
}

#[test]
fn a_missing_file_and_an_unknown_hash_are_said() {
    let (server, folder) = (Server::start(Mood::Good), Folder::new("missing"));
    let mut updates = begin(&server, &folder);
    until(&mut updates, settled);
    tidy_all(&folder);
    *server.mood.lock().unwrap() = Mood::Empty;
    updates.download();
    until(&mut updates, settled);
    assert_eq!(updates.stage, Stage::Failed(Problem::NotThere));

    // Without a hash, or from source, there is only the link.
    updates.release.as_mut().unwrap().sha256.clear();
    assert!(!updates.can_install());
    updates.stage = Stage::Found;
    updates.download();
    assert_eq!(updates.stage, Stage::Found);
}

fn tidy_all(folder: &Folder) {
    download::tidy(&folder.0, None);
    assert!(!folder.setup().exists());
}

#[test]
fn later_hides_it_until_the_user_looks() {
    let (server, folder) = (Server::start(Mood::Good), Folder::new("later"));
    let mut updates = begin(&server, &folder);
    until(&mut updates, settled);
    updates.stage = Stage::Found;
    updates.later();
    assert!(updates.news().is_none());
    // A look of its own says nothing new.
    let known = updates.release.clone();
    updates.hear(known.clone());
    assert!(updates.news().is_none());
    // One that was asked for does, and opens the card.
    updates.by_hand = true;
    updates.hear(known);
    assert!(updates.news().is_some());
    updates.tick();
    assert!(updates.open);
    // And says so if there is nothing.
    updates.stage = Stage::Found;
    updates.by_hand = true;
    updates.hear(Some(named(own_version())));
    let (said, time) = updates.said().unwrap();
    assert_eq!((said, time.len(), &time[2..3]), (Said::Newest, 5, ":"));
    // The card in a project answers too, and offers to try again.
    updates.asked = true;
    updates.by_hand = true;
    updates.hear(None);
    assert_eq!(updates.said().unwrap().0, Said::NoAnswer);
    assert!(updates.asked);
    assert!(updates.news().is_none());
}
