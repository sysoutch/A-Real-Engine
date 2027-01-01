//! Lets an assistant such as Claude work in the open editor, while the user
//! watches. The tools it can use are in `tools.rs`. The program `real_mcp`
//! passes its calls on to the door that is opened here.

mod animation;
mod building;
mod cleaning;
mod fake_scene;
mod files;
mod generate;
mod geometry;
mod input;
mod interface;
mod library;
mod light;
mod melting;
mod nodes;
mod particles;
mod prefabs;
pub(crate) mod ron_text;
mod scripts;
mod sight;
mod speed;
mod sprites;
mod terrain;
mod textures;
mod tiles;
mod tools;
mod walking;

#[cfg(test)]
mod tests;

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use egui::ClippedPrimitive;
use real_engine::input::{Input, KeyCode, MouseButton};
use real_engine::render::Renderer;
use real_mcp::{text_result, tools_file, Door};
use serde_json::{json, Value};

use crate::editor::Editor;
use crate::links;
use crate::opening::Opening;
use crate::screen::{photo, Screen};

pub use files::{is_set_up, leave_address, mend, set_up};
pub use tools::{call, document, list};

/// Pictures are made smaller than this, so that they stay quick to look at.
const WIDEST: u32 = 1600;
/// How long the bar at the bottom shows what the assistant did.
const SHOWN: Duration = Duration::from_secs(8);
/// How long after its last call the assistant counts as being at work.
const AT_WORK: Duration = Duration::from_secs(90);

/// How long after a call the editor keeps drawing at full speed while its
/// window is behind others. Long enough to span the pause between two calls
/// of an assistant that is at work, short enough to save power soon after.
const WATCHED: Duration = Duration::from_secs(5);
/// Over how long drawn frames are counted to say how fast the editor draws.
const COUNTED: Duration = Duration::from_millis(500);

/// How long a picture may wait for the next frame.
const PICTURE_WAIT: Duration = Duration::from_secs(5);

/// What the assistant did last, and when. The bar at the bottom shows it.
static ACTIVITY: Mutex<Option<(String, Instant)>> = Mutex::new(None);

pub(crate) fn note(text: &str) {
    // A line that leads to a list ends with a colon, which the bar has no use for.
    let line = text
        .lines()
        .next()
        .unwrap_or_default()
        .trim_end_matches(':');
    // The bar has little room next to the project's name.
    const LONGEST: usize = 56;
    let mut short: String = line.chars().take(LONGEST).collect();
    if line.chars().count() > LONGEST {
        short = short.trim_end().to_string() + "…";
    }
    let mut activity = ACTIVITY.lock().unwrap_or_else(|error| error.into_inner());
    *activity = Some((short, Instant::now()));
}

/// What to show in the bar at the bottom: whether an assistant is at work, and
/// what it just did.
pub fn activity() -> Option<(bool, Option<String>)> {
    let activity = ACTIVITY.lock().unwrap_or_else(|error| error.into_inner());
    let (text, when) = activity.as_ref()?;
    let age = when.elapsed();
    Some((age < AT_WORK, (age < SHOWN).then(|| text.clone())))
}

/// When the assistant last asked for something, or was still waited on.
static LAST_CALL: Mutex<Option<Instant>> = Mutex::new(None);

fn called() {
    let mut last = LAST_CALL.lock().unwrap_or_else(|error| error.into_inner());
    *last = Some(Instant::now());
}

fn is_recent(last: Option<Instant>, now: Instant) -> bool {
    last.is_some_and(|last| now.saturating_duration_since(last) < WATCHED)
}

/// Whether an assistant used a tool a moment ago. Then somebody is probably
/// watching the editor next to the window they type in, so it should not save
/// power by drawing slowly.
pub fn is_watched() -> bool {
    let last = LAST_CALL.lock().unwrap_or_else(|error| error.into_inner());
    is_recent(*last, Instant::now())
}

/// Frames since a moment, and the speed that was measured before that with
/// the moment it was measured at.
struct Frames {
    since: Instant,
    count: u32,
    speed: Option<(f32, Instant)>,
}

static FRAMES: Mutex<Option<Frames>> = Mutex::new(None);

/// Call this once for every frame that was drawn.
pub fn frame_drawn() {
    let now = Instant::now();
    let mut frames = FRAMES.lock().unwrap_or_else(|error| error.into_inner());
    let frames = frames.get_or_insert(Frames {
        since: now,
        count: 0,
        speed: None,
    });
    frames.count += 1;
    let time = now.duration_since(frames.since);
    if time >= COUNTED {
        frames.speed = Some((frames.count as f32 / time.as_secs_f32(), now));
        (frames.since, frames.count) = (now, 0);
    }
}

/// How many frames a second the editor drew lately. `None` if it draws
/// nothing, as while its window is minimized.
pub fn frames_per_second() -> Option<f32> {
    let frames = FRAMES.lock().unwrap_or_else(|error| error.into_inner());
    let (speed, when) = frames.as_ref()?.speed?;
    (when.elapsed() < COUNTED * 4).then_some(speed)
}

/// Which picture a tool asked for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum View {
    Scene,
    Game,
    /// The whole editor, as the user sees it.
    Window,
}

/// What a tool leaves to do once it returned.
pub enum Outcome {
    Done(String),
    /// Answers after some time, for input that is held for a while.
    After(Duration, String),
    Picture(View, Option<(u32, u32)>),
    /// A picture as PNG that is there already, and words about it.
    Shown(Vec<u8>, String),
    /// Answers as soon as this gives something. It is asked with every frame.
    When(Waiting),
}

/// What an answer waits for, such as files from the internet.
pub type Waiting = Box<dyn FnMut(&mut Editor) -> Option<Result<String, String>>>;

/// What tools change besides the editor itself.
#[derive(Default)]
pub struct State {
    /// Keys the assistant holds down in the running game, and until when.
    pub held: Vec<(KeyCode, Instant)>,
    /// Until when the assistant holds the left mouse button down there.
    pub mouse: Option<Instant>,
}

struct Request {
    tool: String,
    arguments: Value,
    answer: Sender<Value>,
}

/// A picture that was asked for: of what, how large, whom to answer, and
/// since when it waits.
type Wanted = (View, Option<(u32, u32)>, Sender<Value>, Instant);

pub struct Assistant {
    door: Door,
    requests: Receiver<Request>,
    state: State,
    later: Vec<(Instant, String, Sender<Value>)>,
    pictures: Vec<Wanted>,
    waiting: Vec<(Waiting, Sender<Value>)>,
    /// A link was opened, and the user wants to see where it leads.
    pub wants_front: bool,
}

fn random_key() -> String {
    // Seeded by the system, differently every time.
    let part = || RandomState::new().build_hasher().finish();
    format!("{:016x}{:016x}", part(), part())
}

impl Assistant {
    /// Opens the door. Only programs on this computer can reach it, and only
    /// with the key from the door's file.
    pub fn open() -> Result<Self, String> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .map_err(|error| format!("the assistant cannot connect: {error}"))?;
        let port = listener
            .local_addr()
            .map_err(|error| error.to_string())?
            .port();
        let door = Door {
            port,
            key: random_key(),
            project: None,
            process: std::process::id(),
            program: std::env::current_exe()
                .ok()
                .map(|program| program.to_string_lossy().into_owned()),
        };
        door.write()?;
        // So that the tools are known while no editor is open.
        if let Ok(text) = serde_json::to_string(&list()) {
            std::fs::write(tools_file(), text).ok();
        }
        let (sender, requests) = channel();
        let key = door.key.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (sender, key) = (sender.clone(), key.clone());
                std::thread::spawn(move || serve(stream, &key, &sender));
            }
        });
        Ok(Self {
            door,
            requests,
            state: State::default(),
            later: Vec::new(),
            pictures: Vec::new(),
            waiting: Vec::new(),
            wants_front: false,
        })
    }

    /// Does what was asked since the last frame.
    pub fn work(&mut self, editor: &mut Editor) {
        let opening = editor.opening.as_ref().map(|opening| &opening.folder);
        let folder = editor.workspace.as_ref();
        let folder = folder.map(|workspace| &workspace.project.folder);
        let project = opening.or(folder).map(|folder| {
            let real = std::fs::canonicalize(folder).unwrap_or_else(|_| folder.clone());
            real.to_string_lossy().into_owned()
        });
        if project != self.door.project {
            self.door.project = project;
            if let Err(problem) = self.door.write() {
                log::warn!("{problem}");
            }
        }
        if editor.opening.as_ref().is_some_and(Opening::is_reading) {
            // What was asked waits until the project is there.
            return;
        }
        self.release_keys(editor);
        let now = Instant::now();
        let (due, later) = std::mem::take(&mut self.later)
            .into_iter()
            .partition(|(when, _, _)| *when <= now);
        self.later = later;
        for (_, text, answer) in due {
            answer.send(text_result(text, false)).ok();
        }
        // Pictures are taken when a frame is drawn, which a minimized window
        // never does.
        let (stale, fresh) = std::mem::take(&mut self.pictures)
            .into_iter()
            .partition(|(.., asked)| asked.elapsed() > PICTURE_WAIT);
        self.pictures = fresh;
        for (_, _, answer, _) in stale {
            let problem = "The editor draws nothing right now. Its window may be minimized: \
                           ask the user to bring it back.";
            answer.send(text_result(problem, true)).ok();
        }
        self.waiting
            .retain_mut(|(wait, answer)| match wait(editor) {
                None => true,
                Some(result) => {
                    let failed = result.is_err();
                    let (Ok(text) | Err(text)) = result;
                    if !failed {
                        note(&text);
                    }
                    answer.send(text_result(text, failed)).ok();
                    false
                }
            });
        // An answer that is still owed counts as work too.
        let owed = !self.later.is_empty() || !self.waiting.is_empty();
        if owed || !self.pictures.is_empty() {
            called();
        }
        while let Ok(request) = self.requests.try_recv() {
            // The user clicked on it, so it does not count as the assistant's work.
            if request.tool == links::CALL {
                editor.follow(request.arguments["link"].as_str().unwrap_or_default());
                self.wants_front = true;
                request.answer.send(text_result("It is shown.", false)).ok();
                continue;
            }
            called();
            let outcome = call(editor, &mut self.state, &request.tool, &request.arguments);
            match outcome {
                Ok(Outcome::Done(text)) => {
                    note(&text);
                    request.answer.send(text_result(text, false)).ok();
                }
                Ok(Outcome::After(time, text)) => {
                    note(&text);
                    self.later
                        .push((Instant::now() + time, text, request.answer));
                }
                Ok(Outcome::When(wait)) => self.waiting.push((wait, request.answer)),
                Ok(Outcome::Shown(png, text)) => {
                    note(&text);
                    request.answer.send(with_picture(png, &text)).ok();
                }
                Ok(Outcome::Picture(view, size)) => {
                    self.pictures
                        .push((view, size, request.answer, Instant::now()));
                }
                Err(problem) => {
                    request.answer.send(text_result(problem, true)).ok();
                }
            }
        }
    }

    fn release_keys(&mut self, editor: &mut Editor) {
        let now = Instant::now();
        let play = editor.workspace.as_mut().and_then(|w| w.play.as_mut());
        let Some(play) = play else {
            self.state.held.clear();
            self.state.mouse = None;
            return;
        };
        let mut input = play.live.app.world.resource_mut::<Input>();
        if self.state.mouse.is_some_and(|until| until <= now) {
            input.set_mouse(MouseButton::Left, false);
            self.state.mouse = None;
        }
        self.state.held.retain(|(key, until)| {
            if *until <= now {
                input.set_key(*key, false);
            }
            *until > now
        });
    }

    /// Takes the pictures that were asked for. Call it after a frame was
    /// drawn, with what that frame showed.
    pub fn take_pictures(
        &mut self,
        renderer: &mut Renderer,
        screen: &mut Screen,
        editor: &mut Editor,
        shapes: &[ClippedPrimitive],
        pixels_per_point: f32,
        window: (u32, u32),
    ) {
        for (view, size, answer, _) in std::mem::take(&mut self.pictures) {
            let picture = take_picture(
                renderer,
                screen,
                editor,
                shapes,
                pixels_per_point,
                window,
                view,
                size,
            );
            let result = match picture {
                Ok((png, width, height)) => {
                    with_picture(png, &format!("{width} x {height} pixels"))
                }
                Err(problem) => text_result(problem, true),
            };
            answer.send(result).ok();
        }
    }
}

impl Drop for Assistant {
    fn drop(&mut self) {
        Door::remove(self.door.process);
    }
}

fn with_picture(png: Vec<u8>, text: &str) -> Value {
    json!({
        "content": [
            { "type": "text", "text": text },
            { "type": "image", "data": base64::encode(png), "mimeType": "image/png" },
        ],
        "isError": false,
    })
}

fn serve(stream: TcpStream, key: &str, requests: &Sender<Request>) {
    let Ok(mut output) = stream.try_clone() else {
        return;
    };
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else {
            return;
        };
        let answer = answer_to(&line, key, requests);
        if writeln!(output, "{answer}").is_err() {
            return;
        }
    }
}

fn answer_to(line: &str, key: &str, requests: &Sender<Request>) -> Value {
    let Ok(request) = serde_json::from_str::<Value>(line) else {
        return text_result("the request is not JSON", true);
    };
    if request.get("key").and_then(Value::as_str) != Some(key) {
        return text_result("wrong key", true);
    }
    let tool = request.get("tool").and_then(Value::as_str).unwrap_or("");
    if tool == "tools/list" {
        return json!({ "tools": list() });
    }
    let (answer, result) = channel();
    let request = Request {
        tool: tool.into(),
        arguments: request.get("arguments").cloned().unwrap_or(json!({})),
        answer,
    };
    if requests.send(request).is_err() {
        return text_result("the editor is closing", true);
    }
    // The editor answers from its own frame, so a closing editor drops it.
    result
        .recv()
        .unwrap_or_else(|_| text_result("the editor closed before it answered", true))
}

#[allow(clippy::too_many_arguments)]
fn take_picture(
    renderer: &mut Renderer,
    screen: &mut Screen,
    editor: &mut Editor,
    shapes: &[ClippedPrimitive],
    pixels_per_point: f32,
    window: (u32, u32),
    view: View,
    size: Option<(u32, u32)>,
) -> Result<(Vec<u8>, u32, u32), String> {
    let index = usize::from(view == View::Game);
    let size = match (view, &editor.workspace) {
        (View::Window, _) => window,
        (_, None) => return Err("No project is open, so there is no such view.".into()),
        (_, Some(workspace)) => size
            .or(Some(workspace.views[index].size).filter(|size| size.0 > 0 && size.1 > 0))
            .unwrap_or((1280, 720)),
    };
    let size = (size.0.clamp(16, 4096), size.1.clamp(16, 4096));
    let mut image = photo(renderer, size, |renderer, target| {
        match (view, &mut editor.workspace) {
            (View::Window, _) => {
                screen.draw(renderer, editor, shapes, pixels_per_point, target, size)
            }
            // Always laid out for the picture's own size: the game view may be
            // hidden, and then has the size it had when it was last in front.
            (View::Game, Some(workspace)) => workspace.render_game_as(renderer, target, size),
            (_, Some(workspace)) => workspace.render(index, renderer, target, size),
            (_, None) => {}
        }
    })?;
    if size.0 > WIDEST {
        let height = (size.1 as f32 * WIDEST as f32 / size.0 as f32).round() as u32;
        let filter = image::imageops::FilterType::Triangle;
        image = image::imageops::resize(&image, WIDEST, height.max(1), filter);
    }
    let (width, height) = image.dimensions();
    let mut png = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok((png.into_inner(), width, height))
}
