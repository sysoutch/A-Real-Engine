//! Models made from words or pictures with URage Now, a program of its own on
//! this computer. The engine needs none of it: it is the last of the ways in the
//! window for a new model.

mod fake;
mod http;
mod stand;
#[cfg(test)]
mod tests;
mod window;
mod work;

use std::io::Cursor;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use real_runtime::{low_poly_name, AssetKind};
use serde::{Deserialize, Serialize};

pub use fake::Fake;
pub use window::{above, content, name_field, paint_picture, picture_field, show_models};
pub use work::Step;

use crate::hub::{remember, remembered};
use crate::new_model::Way;
use crate::workspace::{file_label, safe_name, Dialog, Workspace};
use http::Server;
use work::{Brake, End, Kept, News, Order};

const ADDRESS: &str = "http://127.0.0.1:4782";
const SETTINGS: &str = "urage.ron";
/// How often the editor looks whether the program is there.
const LOOK: Duration = Duration::from_secs(20);
/// Pictures are not sent larger than this.
const WIDEST: u32 = 1536;
pub const FACES: std::ops::RangeInclusive<u32> = 100..=50_000;
/// Words for things that become bad models.
const TERRAIN: [&str; 14] = [
    "terrain",
    "landscape",
    "landscapes",
    "beach",
    "shore",
    "coast",
    "island",
    "valley",
    "hill",
    "hills",
    "mountain",
    "mountains",
    "meadow",
    "river",
];

/// Remembered for all projects.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    address: String,
}

/// What somebody chooses in the window.
#[derive(Debug, Clone, PartialEq)]
pub struct Form {
    /// Made from words, and not from a picture.
    pub from_words: bool,
    pub about: String,
    /// The name of a picture and what is in it.
    pub picture: Option<(String, Vec<u8>)>,
    /// Empty for one that fits.
    pub name: String,
    pub faces: u32,
    pub low_faces: u32,
    pub look_first: bool,
    pub replace: bool,
}

impl Default for Form {
    fn default() -> Self {
        Self {
            from_words: true,
            about: String::new(),
            picture: None,
            name: String::new(),
            faces: 6000,
            low_faces: 600,
            look_first: true,
            replace: false,
        }
    }
}

impl Form {
    /// The name that is typed, or one from the words or the picture.
    pub fn chosen_name(&self) -> String {
        if !self.name.trim().is_empty() {
            return safe_name(&self.name, "model");
        }
        if !self.from_words {
            let name = self.picture.as_ref().map(|(name, _)| file_label(name));
            return safe_name(&name.unwrap_or_default(), "model");
        }
        // What comes after these only says how it looks.
        const ENDS: [&str; 9] = [
            "with", "and", "of", "in", "on", "made", "painted", "that", "for",
        ];
        let about = self.about.trim().to_lowercase();
        let first = about.split([',', '.', ':', ';', '\n']).next();
        let words = first
            .unwrap_or_default()
            .split(|c: char| !c.is_alphanumeric());
        let words = words
            .filter(|word| !word.is_empty() && !["a", "an", "the", "one", "single"].contains(word));
        let words = words.take_while(|word| !ENDS.contains(word));
        let words: Vec<&str> = words.take(4).collect();
        safe_name(&words.join(" "), "model")
    }

    /// The same where words and a picture can be given together.
    pub fn name_for_all(&self) -> String {
        let from_words = !self.about.trim().is_empty() || self.picture.is_none();
        let form = Self {
            from_words,
            ..self.clone()
        };
        form.chosen_name()
    }

    /// Whether this sounds like ground, which has to be made in another way.
    pub fn is_terrain(&self) -> bool {
        self.from_words && self.is_about_terrain()
    }

    pub fn is_about_terrain(&self) -> bool {
        let words = self.about.to_lowercase();
        let mut words = words.split(|c: char| !c.is_alphanumeric());
        words.any(|word| TERRAIN.contains(&word))
    }
}

/// How the newest work is going.
#[derive(Debug, Clone, PartialEq)]
pub enum Phase {
    /// Nothing was asked for.
    Form,
    Working,
    /// Somebody should look at the picture.
    Look,
    /// The name of the model that is in the project now.
    Done(String),
    /// Which step failed, and why.
    Failed(Step, String),
}

struct Job {
    news: Receiver<News>,
    brake: Brake,
    server: Server,
    stopping: bool,
}

pub struct Urage {
    /// Where it listens.
    pub address: String,
    token: Option<String>,
    /// Whether it answered the last time.
    pub answers: bool,
    /// Whether it ever did since the editor started. The window stays then.
    pub answered: bool,
    probe: Option<Receiver<bool>>,
    next_probe: Option<Instant>,

    pub form: Form,
    pub phase: Phase,
    job: Option<Job>,
    kept: Kept,
    /// The name and whether to replace, from when it was ordered.
    target: (String, bool),
    pub step: Step,
    /// Since when this step runs.
    pub since: Instant,
    pub waiting: bool,
    /// How many seconds the steps usually take.
    pub usual: [Option<f32>; 4],
    /// Whether somebody saw the finished model.
    pub seen: bool,
    /// Why the last button did nothing.
    pub problem: Option<String>,
    picture: Option<egui::TextureHandle>,
}

impl Default for Urage {
    fn default() -> Self {
        Self {
            address: ADDRESS.into(),
            token: None,
            answers: false,
            answered: false,
            probe: None,
            next_probe: None,
            form: Form::default(),
            phase: Phase::Form,
            job: None,
            kept: Kept::default(),
            target: Default::default(),
            step: Step::Picture,
            since: Instant::now(),
            waiting: false,
            usual: [None; 4],
            seen: false,
            problem: None,
            picture: None,
        }
    }
}

impl Drop for Urage {
    /// Nobody would take the model any more.
    fn drop(&mut self) {
        if let Some(job) = &self.job {
            job.brake.pull_now(&job.server);
        }
    }
}

impl Urage {
    /// With the address that was used last, or the one that URage Now's own
    /// tools use.
    pub fn new() -> Self {
        let kept: Settings = remembered(SETTINGS);
        let named = std::env::var("URAGE_API_BASE_URL").unwrap_or_default();
        let known = [named, kept.address];
        let known = known
            .into_iter()
            .find(|address| Server::new(address, None).is_ok());
        let mut urage = Self::default();
        urage.address = known.unwrap_or(ADDRESS.into());
        urage.token = std::env::var("URAGE_API_TOKEN").ok();
        urage.next_probe = Some(Instant::now());
        urage
    }

    pub fn is_working(&self) -> bool {
        self.job.is_some()
    }

    pub fn is_stopping(&self) -> bool {
        self.job.as_ref().is_some_and(|job| job.stopping)
    }

    pub fn has(&self, step: Step) -> bool {
        self.kept.has(step) || matches!(self.phase, Phase::Done(_))
    }

    pub fn picture(&self) -> Option<&[u8]> {
        self.kept.picture.as_deref()
    }

    fn server(&self) -> Result<Server, String> {
        Server::new(&self.address, self.token.clone())
    }

    /// Looks again soon whether it answers.
    pub fn look_again(&mut self) {
        self.next_probe = Some(Instant::now());
    }

    /// Looks whether the program is there, now and then and without waiting.
    fn follow_probe(&mut self) {
        if let Some(probe) = &self.probe {
            match probe.try_recv() {
                Err(TryRecvError::Empty) => return,
                answer => {
                    self.answers = answer == Ok(true);
                    self.answered |= self.answers;
                    self.probe = None;
                    self.next_probe = Some(Instant::now() + LOOK);
                }
            }
        }
        let is_due = self.next_probe.is_some_and(|when| when <= Instant::now());
        // While it works for us, it is there.
        if !is_due || self.job.is_some() {
            return;
        }
        let Ok(server) = self.server() else {
            self.answers = false;
            self.next_probe = None;
            return;
        };
        let (sender, receiver) = channel();
        std::thread::spawn(move || sender.send(work::is_there(&server)).ok());
        self.probe = Some(receiver);
    }

    pub fn is_looking(&self) -> bool {
        self.probe.is_some()
    }

    pub fn set_address(&mut self, address: &str, silent: bool) -> Result<(), String> {
        Server::new(address, None)?;
        self.address = address.trim().into();
        // An answer that is on its way comes from the old address.
        self.probe = None;
        self.look_again();
        if !silent {
            let address = self.address.clone();
            remember(SETTINGS, &Settings { address });
        }
        Ok(())
    }

    fn start(&mut self, order: Order) -> Result<(), String> {
        let server = self.server()?;
        let (sender, news) = channel();
        let brake = Brake::default();
        let (own, kept, hands) = (server.clone(), self.kept.clone(), brake.clone());
        std::thread::spawn(move || work::run(&own, &order, kept, &hands, &sender));
        let first = Step::ALL.into_iter().find(|step| !self.kept.has(*step));
        self.step = first.unwrap_or(Step::LowPoly);
        self.since = Instant::now();
        self.waiting = false;
        self.problem = None;
        self.phase = Phase::Working;
        self.job = Some(Job {
            news,
            brake,
            server,
            stopping: false,
        });
        Ok(())
    }

    /// Gives the work up. It may still take a moment until it ends.
    pub fn stop(&mut self) {
        if let Some(job) = &mut self.job {
            job.stopping = true;
            job.brake.pull(job.server.clone());
        }
    }

    /// Whether somebody should see how it went.
    pub fn wants_a_look(&self) -> bool {
        match &self.phase {
            Phase::Look | Phase::Failed(..) => true,
            Phase::Done(_) => !self.seen,
            _ => false,
        }
    }

    /// The picture that shows is another one now.
    pub fn renew_picture(&mut self) {
        self.picture = None;
    }

    /// Back to the choices, which stay as they were.
    pub fn change(&mut self) {
        if self.job.is_none() {
            self.phase = Phase::Form;
            self.problem = None;
            self.picture = None;
        }
    }
}

/// A picture as URage Now likes it: not too large, and on white.
fn prepared(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let picture = image::load_from_memory(bytes);
    let picture = picture.map_err(|_| "This picture cannot be read.".to_string())?;
    let picture = match picture.width().max(picture.height()) > WIDEST {
        true => picture.thumbnail(WIDEST, WIDEST),
        false => picture,
    };
    let picture = picture.into_rgba8();
    let mut white = image::RgbaImage::from_pixel(
        picture.width(),
        picture.height(),
        image::Rgba([255, 255, 255, 255]),
    );
    image::imageops::overlay(&mut white, &picture, 0, 0);
    let mut png = Cursor::new(Vec::new());
    image::DynamicImage::from(white)
        .into_rgb8()
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(png.into_inner())
}

impl Workspace {
    /// Opens the window where URage Now makes models, with a picture of the
    /// project if one is given.
    pub fn open_urage(&mut self, picture: Option<&str>) {
        let urage = &mut self.urage;
        urage.look_again();
        let is_old = matches!(urage.phase, Phase::Done(_)) && urage.seen;
        if urage.job.is_none() && (picture.is_some() || is_old) {
            urage.kept = Kept::default();
            urage.phase = Phase::Form;
            urage.form.name.clear();
            urage.form.replace = false;
            if picture.is_none() {
                urage.form.about.clear();
            }
        }
        if let (Some(picture), true) = (picture, urage.job.is_none()) {
            self.choose_picture(picture);
        }
        self.new_model.way = Way::Urage;
        self.dialog = Some(Dialog::NewModel);
    }

    /// Takes a picture of the project.
    pub fn choose_picture(&mut self, name: &str) {
        match self.project.read(name) {
            Ok(bytes) => self.take_picture(name, &bytes),
            Err(problem) => self.urage.problem = Some(format!("{name}: {problem}")),
        }
    }

    /// Takes a picture from anywhere on the computer.
    pub fn choose_picture_file(&mut self, file: &Path) {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        match std::fs::read(file) {
            Ok(bytes) => self.take_picture(&name, &bytes),
            Err(problem) => self.urage.problem = Some(format!("{name}: {problem}")),
        }
    }

    fn take_picture(&mut self, name: &str, bytes: &[u8]) {
        let urage = &mut self.urage;
        urage.picture = None;
        urage.form.from_words = false;
        match prepared(bytes) {
            Ok(bytes) => {
                urage.form.picture = Some((name.into(), bytes));
                urage.problem = None;
            }
            Err(problem) => urage.problem = Some(format!("{name}: {problem}")),
        }
    }

    /// Why the model cannot be made like this.
    pub fn check_form(&self) -> Result<(), String> {
        let form = &self.urage.form;
        if form.from_words && form.about.trim().is_empty() {
            return Err("Describe the thing first.".into());
        }
        if !form.from_words && form.picture.is_none() {
            return Err("Choose a picture first.".into());
        }
        if !FACES.contains(&form.faces) || !FACES.contains(&form.low_faces) {
            return Err(format!(
                "A model can have {} to {} faces.",
                FACES.start(),
                FACES.end()
            ));
        }
        if form.low_faces >= form.faces {
            return Err("The low-poly version needs fewer faces than the model.".into());
        }
        let name = form.chosen_name();
        let file = format!("models/{name}.glb");
        if low_poly_name(&file).is_none() {
            return Err("Names that end in _low are for low-poly versions.".into());
        }
        if !form.replace && self.project.path(&file).exists() {
            return Err(format!("There already is {file}."));
        }
        Ok(())
    }

    /// Begins with what was chosen in the window.
    pub fn make_model(&mut self) -> Result<(), String> {
        if self.urage.job.is_some() {
            return Err("Another model is still being made. There is only one at a time.".into());
        }
        self.check_form()?;
        let urage = &mut self.urage;
        urage.picture = None;
        urage.kept = match (&urage.form.picture, urage.form.from_words) {
            (Some((_, bytes)), false) => Kept::from_picture(bytes.clone()),
            _ => Kept::default(),
        };
        urage.target = (urage.form.chosen_name(), urage.form.replace);
        self.go_on(self.urage.form.look_first)
    }

    /// Does what is still missing, after the picture was looked at or after
    /// something failed.
    pub fn go_on(&mut self, look_first: bool) -> Result<(), String> {
        if self.urage.job.is_some() {
            return Err("Another model is still being made. There is only one at a time.".into());
        }
        let form = &self.urage.form;
        let order = Order {
            about: match form.from_words {
                true => form.about.trim().into(),
                false => String::new(),
            },
            faces: form.faces,
            low_faces: form.low_faces,
            look_first,
        };
        self.urage.start(order)
    }

    /// Paints another picture from the same words.
    pub fn another_picture(&mut self) -> Result<(), String> {
        if self.urage.job.is_none() {
            self.urage.kept = Kept::default();
            self.urage.picture = None;
        }
        self.go_on(true)
    }

    /// Takes in what was finished. Called for every picture of the editor.
    pub fn follow_urage(&mut self, context: Option<&egui::Context>) {
        self.urage.follow_probe();
        let Some(job) = &self.urage.job else {
            return;
        };
        if let Some(context) = context {
            context.request_repaint_after(Duration::from_millis(250));
        }
        let mut end = None;
        let mut all = Vec::new();
        loop {
            match job.news.try_recv() {
                Ok(News::End(how)) => end = Some(how),
                Ok(news) => all.push(news),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    end.get_or_insert(End::Failed("The work ended without an answer.".into()));
                    break;
                }
            }
        }
        for news in all {
            match news {
                News::Step(step) => (self.urage.step, self.urage.since) = (step, Instant::now()),
                News::Waiting(waiting) => {
                    (self.urage.waiting, self.urage.since) = (waiting, Instant::now());
                }
                News::Usual(step, seconds) => self.urage.usual[step as usize] = Some(seconds),
                News::Kept(kept) => {
                    if kept.picture != self.urage.kept.picture {
                        self.urage.picture = None;
                    }
                    self.urage.kept = kept;
                }
                News::End(_) => {}
            }
        }
        let Some(end) = end else {
            return;
        };
        self.urage.job = None;
        self.urage.waiting = false;
        let is_open =
            matches!(self.dialog, Some(Dialog::NewModel)) && self.new_model.way == Way::Urage;
        let (phase, words) = match end {
            End::Done(full, low) => match self.take_model(&full, &low) {
                Ok(file) => {
                    let words = format!("{} is in the project", file_label(&file));
                    (Phase::Done(file), words)
                }
                Err(problem) => {
                    let words = problem.clone();
                    (Phase::Failed(Step::LowPoly, problem), words)
                }
            },
            End::Look => (Phase::Look, "The picture for the new model is ready".into()),
            End::Stopped => (Phase::Form, "The model was given up".into()),
            End::Failed(problem) => {
                log::error!("URage Now, {}: {problem}", self.urage.step.label());
                let words = "The model could not be made".into();
                self.urage.look_again();
                (Phase::Failed(self.urage.step, problem), words)
            }
        };
        self.urage.phase = phase;
        self.urage.seen = false;
        if !is_open {
            self.say(words);
        }
    }

    /// Writes the finished models into the project.
    fn take_model(&mut self, full: &[u8], low: &[u8]) -> Result<String, String> {
        let (name, replace) = self.urage.target.clone();
        // Somebody may have made one of this name meanwhile.
        let file = match replace {
            true => format!("models/{name}.glb"),
            false => self.free_name("models", &name, ".glb"),
        };
        let light = low_poly_name(&file).ok_or("This name is for low-poly versions.")?;
        // Both by the same way, so that one can take the place of the other.
        let way = stand::way(full);
        let standing = |glb: &[u8]| way.and_then(|way| stand::moved(glb, way));
        let (full, low) = match (standing(full), standing(low)) {
            (Some(full), Some(low)) => (full, low),
            _ => (full.to_vec(), low.to_vec()),
        };
        self.project.write(&file, &full)?;
        self.project.write(&light, &low)?;
        // Two writes within one tick of the clock look like one.
        self.stamps.remove(&file);
        self.stamps.remove(&light);
        self.refresh();
        let is_there = |asset: &(AssetKind, String)| *asset == (AssetKind::Model, file.clone());
        if !self.assets.iter().any(is_there) {
            return Err(format!("{file} cannot be used, see the console."));
        }
        log::info!(
            "{file} and {light} came from URage Now ({} and {} KB)",
            full.len() / 1024,
            low.len() / 1024
        );
        Ok(file)
    }
}
