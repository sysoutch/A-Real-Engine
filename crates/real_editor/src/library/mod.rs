//! The asset library: free things for games that are found and added from
//! within the editor.
//!
//! Each entry goes into a folder of its own in the project, `library/<entry>`,
//! under names that nothing else has. Existing files are never replaced, so
//! what the user changed stays. `library/credits.json` remembers what came
//! from where, and exports write it down for players.

pub(crate) mod build;
pub(crate) mod entry;
pub(crate) mod fetch;
#[cfg(test)]
mod tests;
mod view;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

use egui::{Context, TextureHandle};
use real_audio::{Audio, Sound, SoundId};
use real_engine::prelude::*;
use real_runtime::{AssetKind, Project};
use serde::{Deserialize, Serialize};

pub use build::build;
use entry::Index;
pub use entry::{is_id, Entry, Kind, Shelf};
use entry::{Listed, FOLDER};
use fetch::{Job, Source, Store, Wanted};
pub use view::DraggedEntry;

use crate::document::Id;
use crate::workspace::{Tab, Workspace};

const CREDITS: &str = "credits.json";
/// The file with the credits that lies beside an exported game.
pub const CREDITS_FILE: &str = "library-credits.txt";
/// How many pictures are asked for at once.
const SOME_PICTURES: usize = 24;

/// Where something from the library goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    /// Into the project only.
    Project,
    /// In front of the camera.
    Scene,
    /// Dropped there, perhaps onto an object.
    At(Vec3, Option<Id>),
}

/// Something that is on its way.
struct Adding {
    id: String,
    place: Place,
    job: Job<()>,
    bytes: u64,
}

/// A sound of the library that can be heard before it is added.
struct Listening {
    app: App,
    playing: Option<(String, SoundId)>,
    /// It is played as soon as it is here.
    fetching: Option<(Listed, Job<()>)>,
}

pub struct Library {
    pub index: Option<Index>,
    source: Source,
    store: Store,
    look: Option<Job<Index>>,
    looked: bool,
    /// Why there is nothing to see, or nothing new.
    problem: Option<String>,
    adding: Option<Adding>,
    /// What became of the last one, for an assistant that waits.
    pub added: Option<Result<Added, String>>,
    listening: Option<Listening>,

    /// By their checksums.
    pictures: HashMap<String, TextureHandle>,
    wanted: Vec<Wanted>,
    getting: Option<Job<()>>,
    /// Those that could not be fetched.
    given_up: HashSet<String>,
    /// Those that are on their way.
    asked: Vec<Wanted>,

    /// An entry that is shown as soon as the list has it.
    looked_for: Option<LookedFor>,
    pub shown: view::Shown,
}

struct LookedFor {
    id: String,
    /// The list was not new enough, so it was asked for once more.
    again: bool,
}

/// What was added.
#[derive(Debug, Clone, PartialEq)]
pub struct Added {
    pub name: String,
    pub id: String,
    /// The file to use, by its name in the project.
    pub main: String,
    /// The files that are new.
    pub files: Vec<String>,
    /// The object, if one was made.
    pub object: Option<Id>,
}

/// What the project remembers of an entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Credit {
    name: String,
    version: u32,
    author: String,
    license: String,
    /// Only if there are scripts or shaders.
    #[serde(default)]
    code_license: String,
}

type Credits = BTreeMap<String, Credit>;

impl Library {
    /// `quiet` ones, as in tests and pictures, never ask the servers.
    pub fn new(quiet: bool) -> Self {
        #[allow(unused_mut)]
        let mut source = match quiet {
            true => Source::Folder(PathBuf::new()),
            false => Source::Servers(fetch::SERVERS),
        };
        // For trying entries out before they are in the library.
        #[cfg(debug_assertions)]
        if let (false, Some(folder)) = (quiet, std::env::var_os("REAL_LIBRARY")) {
            source = Source::Folder(folder.into());
        }
        let store = match quiet {
            true => Store::new(
                std::env::temp_dir().join(format!("real_library_{}", std::process::id())),
            ),
            false => Store::usual(),
        };
        Self {
            index: None,
            source,
            store,
            look: None,
            looked: false,
            problem: None,
            adding: None,
            added: None,
            listening: None,
            pictures: HashMap::new(),
            wanted: Vec::new(),
            getting: None,
            given_up: HashSet::new(),
            asked: Vec::new(),
            looked_for: None,
            shown: Default::default(),
        }
    }

    /// Reads the library from a folder with its repository.
    pub fn read_from(&mut self, folder: PathBuf) {
        self.source = Source::Folder(folder);
        self.look_again();
    }

    /// Asks for the list the first time it is needed, and never before.
    pub fn open(&mut self) {
        if !self.looked {
            self.look_again();
        }
    }

    pub fn look_again(&mut self) {
        self.looked = true;
        self.problem = None;
        self.given_up.clear();
        self.look = Some(fetch::index(self.source.clone(), self.store.clone()));
    }

    pub fn is_looking(&self) -> bool {
        self.look.is_some()
    }

    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    /// Whether an entry is still looked for, to be shown.
    pub fn is_finding(&self) -> bool {
        self.looked_for.is_some()
    }

    /// Picks the entry that is looked for, or says why that does not work.
    fn find(&mut self) -> Option<String> {
        if self.is_looking() {
            return None;
        }
        let LookedFor { id, again } = self.looked_for.take()?;
        if self
            .index
            .as_ref()
            .is_some_and(|index| index.get(&id).is_some())
        {
            self.shown.reveal = true;
            self.shown.picked = Some(id);
            return None;
        }
        // The tab itself says why there is no list.
        self.index.as_ref()?;
        if !again {
            self.look_again();
            self.looked_for = Some(LookedFor { id, again: true });
            return None;
        }
        Some(format!("The library has no {id}"))
    }

    /// The entry that is on its way, and how much of it is here, from 0 to 1.
    pub fn progress(&self) -> Option<(&str, f32)> {
        let adding = self.adding.as_ref()?;
        let part = adding.job.have() as f32 / adding.bytes.max(1) as f32;
        Some((&adding.id, part.min(1.0)))
    }

    pub fn is_busy(&self) -> bool {
        let listening = self.listening.as_ref();
        self.look.is_some()
            || self.adding.is_some()
            || self.getting.is_some()
            || !self.wanted.is_empty()
            || listening.is_some_and(|it| it.playing.is_some() || it.fetching.is_some())
    }

    fn finish_look(&mut self) {
        let Some(result) = self.look.as_ref().and_then(Job::result) else {
            return;
        };
        self.look = None;
        match result {
            Ok(index) => self.index = Some(index),
            Err(problem) => {
                // What was seen last time is better than nothing.
                if self.index.is_none() {
                    self.index = self.store.index();
                }
                self.problem = Some(problem);
            }
        }
    }

    /// The picture of an entry in one of the two looks.
    fn picture(&mut self, entry: &Entry, low: bool) -> Option<egui::TextureId> {
        let file = entry
            .pictures
            .get(low as usize)
            .or(entry.pictures.first())?;
        if let Some(texture) = self.pictures.get(&file.sha256) {
            return Some(texture.id());
        }
        let mut waiting = self.wanted.iter().chain(&self.asked);
        let known = waiting.any(|one| one.file == *file);
        if !known && !self.given_up.contains(&file.sha256) {
            self.wanted.push(Wanted::from(&entry.id, file));
        }
        None
    }

    fn get_pictures(&mut self, context: &Context) {
        if let Some(result) = self.getting.as_ref().and_then(Job::result) {
            self.getting = None;
            if let Err(problem) = result {
                log::warn!("pictures of the library: {problem}");
            }
            for one in std::mem::take(&mut self.asked) {
                match self.store.has(&one.file) {
                    true => self.wanted.push(one),
                    // It is not asked for again before the user looks again.
                    false => {
                        self.given_up.insert(one.file.sha256);
                    }
                }
            }
        }
        let wanted = std::mem::take(&mut self.wanted);
        let mut missing = Vec::new();
        for one in wanted {
            let Some(bytes) = self.store.read(&one.file) else {
                missing.push(one);
                continue;
            };
            match image::load_from_memory(&bytes) {
                Ok(picture) => {
                    let picture = picture.to_rgba8();
                    let size = [picture.width() as usize, picture.height() as usize];
                    let picture = egui::ColorImage::from_rgba_unmultiplied(size, &picture);
                    let options = egui::TextureOptions::LINEAR;
                    let name = format!("library {}", one.address);
                    let texture = context.load_texture(name, picture, options);
                    self.pictures.insert(one.file.sha256, texture);
                }
                Err(error) => {
                    log::warn!("the picture of {}: {error}", one.address);
                    self.given_up.insert(one.file.sha256);
                }
            }
        }
        if self.getting.is_none() && !missing.is_empty() {
            missing.truncate(SOME_PICTURES);
            self.asked = missing.clone();
            let (source, store) = (self.source.clone(), self.store.clone());
            self.getting = Some(fetch::files(source, store, missing));
        }
    }

    // --------------------------------------------------------------- listening

    /// Whether this entry is heard, or will be in a moment.
    fn is_heard(&self, entry: &Entry) -> bool {
        self.listening.as_ref().is_some_and(|it| {
            let wanted = it.fetching.as_ref();
            it.playing.as_ref().is_some_and(|(id, _)| *id == entry.id)
                || wanted.is_some_and(|(file, _)| entry.files.contains(file))
        })
    }

    /// Plays the sound of an entry, or stops it.
    fn listen(&mut self, entry: &Entry) {
        let heard = self.is_heard(entry);
        let (source, store) = (self.source.clone(), self.store.clone());
        let listening = self.listening.get_or_insert_with(|| {
            let mut app = App::new();
            app.add_plugin(real_audio::plugin);
            Listening {
                app,
                playing: None,
                fetching: None,
            }
        });
        listening.fetching = None;
        if let Some((_, id)) = listening.playing.take() {
            listening.app.world.resource_mut::<Audio>().stop(id, 0.1);
        }
        let main = entry.files.iter().find(|file| file.path == entry.card.main);
        if let (false, Some(main)) = (heard, main) {
            let wanted = Wanted::from(&entry.id, main);
            let job = fetch::files(source, store, vec![wanted]);
            listening.fetching = Some((main.clone(), job));
        }
    }

    fn keep_playing(&mut self, delta: f32) {
        let Some(listening) = &mut self.listening else {
            return;
        };
        let result = listening
            .fetching
            .as_ref()
            .and_then(|(_, job)| job.result());
        if let (Some(result), Some((file, _))) = (result, listening.fetching.take_if(|_| true)) {
            let entries = self.index.as_ref().map(|index| index.entries.iter());
            let of = |entry: &&Entry| entry.files.contains(&file);
            let id = entries
                .and_then(|mut all| all.find(of))
                .map(|e| e.id.clone());
            let sound = result
                .and_then(|()| self.store.read(&file).ok_or("it is gone".to_string()))
                .and_then(|bytes| Sound::from_bytes(&bytes).map_err(|error| error.to_string()));
            match sound {
                Ok(sound) => {
                    let world = &mut listening.app.world;
                    let sound = world.resource_mut::<Assets<Sound>>().add(sound);
                    let playing = world.resource_mut::<Audio>().play(sound);
                    listening.playing = Some((id.unwrap_or_default(), playing));
                }
                Err(problem) => log::warn!("{}: {problem}", file.path),
            }
        }
        if let Some((_, id)) = &listening.playing {
            let id = *id;
            listening.app.tick(delta);
            if !listening.app.world.resource::<Audio>().is_playing(id) {
                listening.playing = None;
            }
        }
    }
}

fn credits_name() -> String {
    format!("{FOLDER}/{CREDITS}")
}

fn read_credits(project: &Project) -> Credits {
    let text = std::fs::read_to_string(project.path(&credits_name())).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}

/// Who made what the project took from the library, for players to read. `None`
/// if it took nothing.
pub fn credits_text(project: &Project) -> Option<String> {
    let mut lines = Vec::new();
    for (id, credit) in read_credits(project) {
        // Its folder may have been deleted since.
        if !project.path(&format!("{FOLDER}/{id}")).is_dir() {
            continue;
        }
        let code = match credit.code_license.is_empty() || credit.code_license == credit.license {
            true => String::new(),
            false => format!(", scripts and shaders {}", credit.code_license),
        };
        lines.push(format!(
            "{} by {}: {}{code}",
            credit.name, credit.author, credit.license
        ));
    }
    if lines.is_empty() {
        return None;
    }
    Some(format!(
        "This game uses things from the library of A Real Engine, https://arealengine.com/library/\n\n\
         {}\n\n\
         The licenses:\n\
         CC0-1.0    https://creativecommons.org/publicdomain/zero/1.0/\n\
         CC-BY-4.0  https://creativecommons.org/licenses/by/4.0/\n\
         MIT        https://github.com/sysoutch/A-Real-Engine-Assets/blob/main/LICENSE-MIT.txt\n",
        lines.join("\n")
    ))
}

impl Workspace {
    /// Whether an entry is in the project already.
    pub fn has_entry(&self, entry: &Entry) -> bool {
        self.project.path(&entry.main()).exists()
    }

    /// Opens the Library tab with this entry in it.
    pub fn show_entry(&mut self, id: &str) {
        self.show = Some(Tab::Library);
        let shown = &mut self.library.shown;
        shown.shelf = Shelf::Everything;
        shown.search.clear();
        shown.picked = None;
        self.library.open();
        self.library.looked_for = Some(LookedFor {
            id: id.into(),
            again: false,
        });
    }

    /// Adds an entry with everything it needs. Files that are not on this
    /// computer yet are fetched first, so it may take a moment: then
    /// `library.added` tells what became of it.
    pub fn add_entry(&mut self, id: &str, place: Place) -> Result<(), String> {
        if self.play.is_some() {
            return Err("Stop the game first. What is added now would be gone afterwards".into());
        }
        if self.library.adding.is_some() {
            return Err("Something else is being added".into());
        }
        let index = self.library.index.as_ref();
        let index = index.ok_or("The library is not here yet")?;
        let needed = index.with_needs(id)?;
        let new = needed.iter().filter(|entry| !self.has_entry(entry));
        let wanted: Vec<Wanted> = new.flat_map(|entry| Wanted::of(entry)).collect();
        let bytes = wanted.iter().map(|one| one.file.bytes).sum();
        let (source, store) = (self.library.source.clone(), self.library.store.clone());
        self.library.added = None;
        self.library.adding = Some(Adding {
            id: id.into(),
            place,
            job: fetch::files(source, store, wanted),
            bytes,
        });
        Ok(())
    }

    /// Goes on with what is under way. Called with every frame.
    pub fn work_on_library(&mut self, context: &Context, delta: f32) {
        self.library.finish_look();
        if let Some(problem) = self.library.find() {
            self.say(problem);
        }
        self.library.get_pictures(context);
        self.library.keep_playing(delta);
        let end = self.library.adding.as_ref();
        if let Some(result) = end.and_then(|adding| adding.job.result()) {
            if let Some(adding) = self.library.adding.take() {
                let added = result.and_then(|()| self.take_entry(&adding.id, adding.place));
                match &added {
                    Ok(added) => self.say(match (added.object, added.files.is_empty()) {
                        (Some(_), _) => format!("{} stands in the scene", added.name),
                        (None, false) => format!("{} is in the project now", added.name),
                        (None, true) => format!("{} was in the project already", added.name),
                    }),
                    Err(problem) => {
                        log::error!("{}: {problem}", adding.id);
                        self.say(problem.clone());
                    }
                }
                self.library.added = Some(added);
            }
        }
        if self.library.is_busy() {
            context.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    /// Writes the files of an entry into the project and places it.
    fn take_entry(&mut self, id: &str, place: Place) -> Result<Added, String> {
        let index = self.library.index.as_ref();
        let index = index.ok_or("The library is gone")?;
        let needed: Vec<Entry> = index.with_needs(id)?.into_iter().cloned().collect();
        // All of it is read before the first file is written.
        let mut new = Vec::new();
        for entry in needed.iter().filter(|entry| !self.has_entry(entry)) {
            for file in &entry.files {
                let name = entry.in_project(&file.path);
                let bytes = self.library.store.read(file);
                let bytes = bytes.ok_or_else(|| format!("{name} was not fetched"))?;
                // The user may have a file of that name although the main one is gone.
                if !self.project.path(&name).exists() {
                    new.push((name, bytes));
                }
            }
        }
        // The main file comes last: with it, the entry counts as there.
        new.sort_by_key(|(name, _)| needed.iter().any(|entry| entry.main() == *name));
        for (name, bytes) in &new {
            self.project.write(name, bytes)?;
        }
        if !new.is_empty() {
            self.credit(&needed)?;
            self.refresh();
        }
        let entry = needed.last().ok_or("nothing was found")?;
        let object = self.place_entry(entry, place);
        Ok(Added {
            name: entry.card.name.clone(),
            id: entry.id.clone(),
            main: entry.main(),
            files: new.into_iter().map(|(name, _)| name).collect(),
            object,
        })
    }

    fn credit(&mut self, entries: &[Entry]) -> Result<(), String> {
        let mut credits = read_credits(&self.project);
        for entry in entries {
            let card = &entry.card;
            let credit = Credit {
                name: card.name.clone(),
                version: card.version,
                author: card.author.clone(),
                license: card.license.clone(),
                code_license: match entry.has_code() {
                    true => card.code_license.clone(),
                    false => String::new(),
                },
            };
            credits.entry(entry.id.clone()).or_insert(credit);
        }
        let text = serde_json::to_string_pretty(&credits).map_err(|error| error.to_string())?;
        self.project.write(&credits_name(), text)
    }

    fn place_entry(&mut self, entry: &Entry, place: Place) -> Option<Id> {
        let main = entry.main();
        let kind = AssetKind::of(&main)?;
        let (at, onto) = match place {
            Place::Project => return None,
            Place::At(at, onto) => (at, onto),
            Place::Scene => {
                // Materials need an object, and most sounds are played by scripts.
                let stands = matches!(kind, AssetKind::Prefab | AssetKind::Model);
                if !stands {
                    return None;
                }
                (self.free_ground(), None)
            }
        };
        let before = self.document.ids().len();
        self.drop_asset(kind, &main, at, onto);
        if self.document.ids().len() == before {
            return None;
        }
        let id = self.selection.last().copied()?;
        let name = entry.card.name.clone();
        self.document.edit(id, |node| node.name = name);
        Some(id)
    }
}
