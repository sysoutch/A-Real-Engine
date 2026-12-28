//! Sprites from 3D objects: a recipe in the project's folder `sprites` says how
//! a model, a prefab or an object of a scene becomes pictures. The window for it shows them while something is
//! changed, and writes them into the folder `images`, together with a prefab
//! that shows them.

mod colors;
mod export;
mod files;
pub mod scene;
mod source;
#[cfg(test)]
mod tests;
mod window;
mod worker;

use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use real_engine::prelude::*;
use real_runtime::{AssetKind, PREFAB_END, SPRITE_END};
use real_sprites::{Looks, Palette, Show, Source, SpriteRecipe, Take, AHEAD, WAITING};

pub use export::only_for_pictures;
pub use files::Refused;
pub use source::copy_of;
pub use window::show;
pub use worker::Finished;

use crate::document::{Id, Node};
use crate::workspace::{file_label, safe_name, Dialog, Workspace};
use window::Open;
use worker::{News, Worker};

const FOLDER: &str = "sprites";
/// A new recipe shows at most this many animations.
const FIRST_TAKES: usize = 6;
/// Something that is this many times as long as wide is seen from the side.
const LONG: f32 = 1.3;
/// Pictures in one second of an animation, for a new recipe.
const PER_SECOND: f32 = 10.0;

/// How the pictures of a recipe are doing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// Nothing was made yet.
    New,
    Fresh,
    /// The recipe or the object changed, or an image is gone.
    Outdated,
    /// The file cannot be read, or its object is gone.
    Broken(String),
}

impl State {
    pub fn label(&self) -> &'static str {
        match self {
            Self::New => "New",
            Self::Fresh => "Up to date",
            Self::Outdated => "Outdated",
            Self::Broken(_) => "Broken",
        }
    }
}

pub struct Known {
    stamp: Option<crate::workspace::Stamp>,
    pub recipe: Result<SpriteRecipe, String>,
    pub state: State,
}

/// What the pictures are for that are being made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Purpose {
    /// To be looked at in the window.
    Preview,
    /// The recipe takes care of itself.
    ByItself,
    /// Somebody waits for them.
    Asked,
    /// A whole scene becomes fake 3D.
    Scene,
}

/// Something that was read to know whether it changed.
struct Read {
    /// When its files were written.
    stamps: Vec<(String, Option<crate::workspace::Stamp>)>,
    /// Of all files, because a prefab can name one that was not there yet.
    files: usize,
    number: u64,
}

struct Job {
    file: String,
    recipe: SpriteRecipe,
    purpose: Purpose,
    done: u32,
    /// 0 as long as the object is being read.
    all: u32,
}

/// The sprites of a project, and what is being done with them.
#[derive(Default)]
pub struct Sprites {
    worker: Option<Worker>,
    job: Option<Job>,
    known: BTreeMap<String, Known>,
    /// What recipes are made from, by its name and that of the palette.
    sources: HashMap<(String, String), Read>,
    /// The palettes of the project, by their files.
    palettes: Vec<(String, Vec<real_sprites::Color>)>,
    /// What was tried without success, so that it is not tried forever.
    tried: HashMap<String, u64>,
    open: Option<Open>,
    /// How work ended that somebody waits for.
    answer: Option<Result<Box<Finished>, String>>,
    /// The scene that becomes fake 3D.
    whole: Option<scene::Whole>,
    /// What is typed to find a model or a prefab.
    search: String,
}

impl Sprites {
    /// Pictures that are done and to be made, while there is work.
    fn progress(&self) -> Option<(u32, u32)> {
        self.job.as_ref().map(|job| (job.done, job.all))
    }

    /// Whether pictures are being made.
    pub fn is_busy(&self) -> bool {
        self.job.is_some()
    }

    fn order(&mut self, job: Job, project: &real_runtime::Project, setup: fn(&mut App)) {
        // What this replaces has to be done later.
        if let Some(before) = self.job.take() {
            if before.purpose == Purpose::ByItself {
                self.tried.remove(&before.file);
            }
        }
        if job.purpose != Purpose::Preview {
            if let Some(open) = &mut self.open {
                open.order_again();
            }
        }
        let worker = self.worker.get_or_insert_with(|| Worker::start(setup));
        worker.order(job.recipe.clone(), project.clone());
        self.job = Some(job);
    }
}

/// The prefab that shows the pictures of a recipe.
pub fn prefab_of(file: &str) -> String {
    let name = file.strip_suffix(SPRITE_END).unwrap_or(file);
    format!("{name}{PREFAB_END}")
}

/// Words for movements that end instead of beginning again.
const ONCE: [&str; 10] = [
    "jump", "die", "death", "dead", "attack", "hit", "hurt", "shoot", "throw", "land",
];

/// How an animation is pictured until somebody says something else.
pub fn first_take(animation: &str, seconds: f32) -> Take {
    let lower = animation.to_lowercase();
    Take {
        animation: animation.into(),
        pictures: ((seconds * PER_SECOND).round() as u32).clamp(2, 12),
        looping: !ONCE.iter().any(|word| lower.contains(word)),
        ..Default::default()
    }
}

/// Whether this is something that moves by itself, not an animation of a model.
fn is_own_movement(animation: &str) -> bool {
    [AHEAD, WAITING].contains(&animation)
}

/// The animations of a new recipe.
fn first_takes(animations: &[(String, f32)]) -> Vec<Take> {
    let own = animations.iter().filter(|(name, _)| !is_own_movement(name));
    own.take(FIRST_TAKES)
        .map(|(name, seconds)| first_take(name, *seconds))
        .collect()
}

impl Workspace {
    /// The recipes of the project, with how they are doing.
    pub fn known_sprites(&self) -> &BTreeMap<String, Known> {
        &self.sprites.known
    }

    pub fn sprite_state(&self, file: &str) -> Option<&State> {
        self.sprites.known.get(file).map(|known| &known.state)
    }

    pub fn model_of_sprite(&self, file: &str) -> Option<String> {
        let recipe = self.sprites.known.get(file)?.recipe.as_ref().ok()?;
        Some(recipe.model.clone())
    }

    /// The recipe that made an image, if one did.
    pub fn sprite_of_image(&self, image: &str) -> Option<String> {
        let made = |known: &Known| {
            let made = known.recipe.as_ref().ok()?.made.as_ref()?;
            made.files
                .iter()
                .any(|(name, _)| name == image)
                .then_some(())
        };
        let mut all = self.sprites.known.iter();
        all.find(|(_, known)| made(known).is_some())
            .map(|(file, _)| file.clone())
    }

    /// The names and seconds of the animations that a model or a prefab can
    /// show.
    pub fn animations_of(&self, model: &str) -> Vec<(String, f32)> {
        real_sprites::animations_of(&self.live.app.world, model)
    }

    /// A good start for this model or prefab.
    pub fn first_recipe(&self, model: &str) -> Result<SpriteRecipe, String> {
        let can_be = |asset: &(AssetKind, String)| {
            asset.1 == model && matches!(asset.0, AssetKind::Model | AssetKind::Prefab)
        };
        if !self.assets.iter().any(can_be) {
            return Err(format!("The project has no model or prefab named {model}."));
        }
        let takes = first_takes(&self.animations_of(model));
        Ok(SpriteRecipe {
            model: model.into(),
            show: match takes.is_empty() {
                true => Show::Still,
                false => Show::Animations(takes),
            },
            looks: match self.project.settings.pixel_art {
                true => Looks::PixelArt,
                false => Looks::Both,
            },
            ..Default::default()
        })
    }

    /// A file for a new recipe. Pictures of the same name that came from
    /// elsewhere stay as they are.
    fn free_sprite(&self, base: &str) -> String {
        let is_free = |file: &String| {
            let images = SpriteRecipe::images_of(file);
            let taken = |name: String| self.project.path(&name).exists();
            !taken(file.clone())
                && !taken(copy_of(file))
                && !taken(format!("{images}.png"))
                && !taken(format!("{images}_pixel.png"))
        };
        (1..)
            .map(|number| match number {
                1 => format!("{FOLDER}/{base}{SPRITE_END}"),
                _ => format!("{FOLDER}/{base} {number}{SPRITE_END}"),
            })
            .find(is_free)
            .expect("numbers never run out")
    }

    /// Writes a recipe that is a good start for this model or prefab. Returns
    /// its file.
    pub fn new_sprite(&mut self, model: &str, named: Option<&str>) -> Result<String, String> {
        let mut recipe = self.first_recipe(model)?;
        // What is long, such as a car, shows its side and looks to the right.
        if AssetKind::of(model) == Some(AssetKind::Prefab) && recipe.show == Show::Still {
            let size = self.size_of(model);
            if size.is_some_and(|size| size.z > size.x * LONG) {
                recipe.turn = -90.0;
            }
        }
        let base = safe_name(named.unwrap_or(&file_label(model)), "sprite");
        let file = self.free_sprite(&base);
        self.project.write(&file, recipe.to_ron()?)?;
        self.refresh();
        Ok(file)
    }

    /// Opens the window with a recipe, or to choose what a new one is made from.
    pub fn open_sprite(&mut self, file: Option<&str>) {
        self.close_sprite();
        if let Some(file) = file {
            match self.sprites.known.get(file).map(|known| &known.recipe) {
                Some(Ok(recipe)) => {
                    let recipe = recipe.clone();
                    self.sprites.open = Some(Open::new(file, recipe, !self.project.settings.two_d));
                }
                Some(Err(problem)) => {
                    log::error!("{file}: {problem}");
                    self.say(format!("{file} cannot be read, see the console"));
                    return;
                }
                None => return,
            }
        }
        self.sprites.search.clear();
        self.dialog = Some(Dialog::Sprite);
    }

    /// Makes a recipe for a model or a prefab and opens it.
    pub fn sprite_from(&mut self, model: &str) {
        match self.new_sprite(model, None) {
            Ok(file) => self.open_sprite(Some(&file)),
            Err(problem) => {
                log::error!("{problem}");
                self.say(problem);
            }
        }
    }

    /// Keeps what was changed in the window, and forgets the window.
    pub fn close_sprite(&mut self) {
        self.keep_sprite();
        self.sprites.open = None;
        let job = self.sprites.job.as_ref();
        if job.is_some_and(|job| job.purpose == Purpose::Preview) {
            self.sprites.job = None;
        }
    }

    /// Everything that a recipe is made from as a number, computed again when
    /// it changes.
    fn source_number(&mut self, recipe: &SpriteRecipe) -> Result<u64, String> {
        let name = &recipe.model;
        if name.is_empty() {
            return Err("It is not made from anything yet.".into());
        }
        if !self.assets.iter().any(|(_, known)| known == name) {
            return Err(format!("{name} is not there any more. Choose another one."));
        }
        let palette = match &recipe.pixel_art.palette {
            Palette::File(file) => file.clone(),
            _ => String::new(),
        };
        let project = &self.project;
        let stamps = |names: &mut dyn Iterator<Item = &str>| -> Vec<_> {
            let stamp = |name: &str| match self.stamps.get(name) {
                Some(stamp) if name != palette => Some(*stamp),
                _ => crate::workspace::stamp(&project.path(name)),
            };
            names.map(|name| (name.to_string(), stamp(name))).collect()
        };
        let key = (name.clone(), palette.clone());
        if let Some(known) = self.sprites.sources.get(&key) {
            let now = stamps(&mut known.stamps.iter().map(|(name, _)| name.as_str()));
            if known.files == self.assets.len() && known.stamps == now {
                return Ok(known.number);
            }
        }
        let source = Source::read(project, recipe, None)?;
        // A model alone does not know its name.
        let own = [name.as_str(), palette.as_str()];
        let mut names = own.into_iter().chain(source.names().skip(1));
        let read = Read {
            stamps: stamps(&mut names.by_ref().filter(|name| !name.is_empty())),
            files: self.assets.len(),
            number: source.number(),
        };
        let number = read.number;
        self.sprites.sources.insert(key, read);
        Ok(number)
    }

    /// Whether the pictures there were made from this recipe.
    fn state_of(&mut self, recipe: &SpriteRecipe) -> State {
        let model = match self.source_number(recipe) {
            Ok(model) => model,
            Err(problem) => return State::Broken(problem),
        };
        let Some(made) = &recipe.made else {
            return State::New;
        };
        let there = |(name, _): &(String, u64)| self.project.path(name).is_file();
        match made.from == recipe.fingerprint(model) && made.files.iter().all(there) {
            true => State::Fresh,
            false => State::Outdated,
        }
    }

    /// Looks at all recipes again, after the files of the project changed.
    pub fn look_at_sprites(&mut self) {
        self.look_at_palettes();
        let files: Vec<String> = self
            .assets
            .iter()
            .filter(|(kind, _)| *kind == AssetKind::Sprite)
            .map(|(_, name)| name.clone())
            .collect();
        self.sprites.known.retain(|file, _| files.contains(file));
        for file in files {
            let stamp = self.stamps.get(&file).copied();
            let before = self.sprites.known.remove(&file);
            let recipe = match before {
                Some(before) if before.stamp == stamp && stamp.is_some() => before.recipe,
                _ => std::fs::read_to_string(self.project.path(&file))
                    .map_err(|error| error.to_string())
                    .and_then(|text| SpriteRecipe::from_ron(&text)),
            };
            let state = match &recipe {
                Ok(recipe) => self.state_of(recipe),
                Err(problem) => State::Broken(problem.clone()),
            };
            // Somebody changed the file while the window shows it.
            if let (Some(open), Ok(recipe)) = (&mut self.sprites.open, &recipe) {
                if open.file == file {
                    open.renew(recipe);
                }
            }
            let known = Known {
                stamp,
                recipe,
                state,
            };
            self.sprites.known.insert(file, known);
        }
    }

    /// Takes what the thread made, and gives it more to do. Called for every
    /// picture of the editor.
    pub fn follow_sprites(&mut self) {
        while let Some(news) = self.sprites.worker.as_ref().and_then(Worker::news) {
            match (news, &mut self.sprites.job) {
                (News::Progress(done, all), Some(job)) => (job.done, job.all) = (done, all),
                (News::Done(result), Some(_)) => {
                    let job = self.sprites.job.take().expect("there is one");
                    self.take_pictures(job, result);
                }
                // It was given up.
                (_, None) => {}
            }
        }
        if self.sprites.open.is_some() {
            self.order_preview();
        } else if self.sprites.job.is_none() && self.play.is_none() && !self.is_faking() {
            self.order_by_itself();
        }
        self.follow_fake_scene();
    }

    /// Makes one of the recipes that take care of themselves, if there is
    /// something to do.
    fn order_by_itself(&mut self) {
        let due = self.sprites.known.iter().find_map(|(file, known)| {
            let recipe = known.recipe.as_ref().ok()?;
            let due = recipe.by_itself && matches!(known.state, State::New | State::Outdated);
            due.then(|| (file.clone(), recipe.clone()))
        });
        let Some((file, recipe)) = due else {
            return;
        };
        let Ok(model) = self.source_number(&recipe) else {
            return;
        };
        let from = recipe.fingerprint(model);
        if self.sprites.tried.get(&file) == Some(&from) {
            return;
        }
        self.sprites.tried.insert(file.clone(), from);
        let job = Job {
            file,
            recipe,
            purpose: Purpose::ByItself,
            done: 0,
            all: 0,
        };
        self.sprites.order(job, &self.project, self.setup);
    }

    fn take_pictures(&mut self, job: Job, result: Result<Box<Finished>, String>) {
        match job.purpose {
            Purpose::Preview => self.show_preview(result),
            Purpose::Asked => self.sprites.answer = Some(result),
            Purpose::Scene => self.take_scene_pictures(job.file, result),
            Purpose::ByItself => {
                let written = result.map_err(Refused::Problem);
                let written = written.and_then(|made| self.write_sprite(&job.file, &made, false));
                match written {
                    Ok(_) => self.say(format!("Made the pictures of {}", file_label(&job.file))),
                    Err(refused) => {
                        log::error!("{}: {refused}", job.file);
                        let name = file_label(&job.file);
                        self.say(format!("{name} was not made again, see the console"));
                    }
                }
            }
        }
    }

    /// Makes the pictures of a recipe and waits for them, for an assistant.
    pub fn make_sprite(
        &mut self,
        file: &str,
        force: bool,
        longest: Duration,
    ) -> Result<(Box<Finished>, String), String> {
        self.refresh();
        let known = self.sprites.known.get(file);
        let known = known.ok_or_else(|| format!("There is no sprite recipe named {file}."))?;
        let recipe = known.recipe.clone()?;
        let made = self.photograph(file, recipe, longest)?;
        let written = self.write_sprite(file, &made, force);
        let written = written.map_err(|refused| refused.to_string())?;
        Ok((made, written))
    }

    /// Makes pictures and waits for them, without writing any file. `file` only
    /// is a name for them.
    pub fn photograph(
        &mut self,
        file: &str,
        recipe: SpriteRecipe,
        longest: Duration,
    ) -> Result<Box<Finished>, String> {
        self.sprites.answer = None;
        let job = Job {
            file: file.into(),
            recipe,
            purpose: Purpose::Asked,
            done: 0,
            all: 0,
        };
        self.sprites.order(job, &self.project, self.setup);
        let start = Instant::now();
        loop {
            // Nothing else may take the place of this order meanwhile.
            while let Some(news) = self.sprites.worker.as_ref().and_then(Worker::news) {
                if let News::Done(result) = news {
                    self.sprites.job = None;
                    self.sprites.answer = Some(result);
                }
            }
            if let Some(answer) = self.sprites.answer.take() {
                return answer;
            }
            if start.elapsed() > longest {
                self.sprites.job = None;
                return Err("The pictures took too long. Ask for fewer or smaller ones.".into());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Adds a sprite to the scene, where the camera looks. Its pictures have to
    /// be there.
    pub fn place_sprite(&mut self, file: &str, at: Option<Vec3>) -> Option<Id> {
        if self.play.is_some() {
            self.say("Stop the game to change the scene");
            return None;
        }
        let prefab = prefab_of(file);
        if let Some(problem) = self.refusal(&prefab) {
            self.say(problem);
            return None;
        }
        if !self.project.path(&prefab).is_file() {
            // Its pictures have to be made first, which the window shows.
            self.open_sprite(Some(file));
            if let Some(open) = &mut self.sprites.open {
                open.wants = Some(window::After::Place);
            }
            return None;
        }
        let node = Node {
            name: file_label(file),
            prefab: Some(prefab),
            ..Default::default()
        };
        let id = self.place(node, None);
        if let Some(at) = at {
            self.document.edit(id, |node| {
                let mut place = node.transform().unwrap_or_default();
                place.translation = at;
                node.set_transform(&place);
            });
        }
        Some(id)
    }
}
