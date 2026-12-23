//! Loads the images and models of a project while the game runs. Only what the
//! first scene shows is loaded before it starts. The rest is known from the
//! start, but empty, and nothing that uses it is shown until it is there.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::{Mutex, MutexGuard, PoisonError};

use real_engine::background::{Task, Worker};
use real_engine::model::ModelReader;
use real_engine::prelude::*;
use real_engine::render::{ImageReader, Upload};
use real_scene::{Loading, LoadingHooks};

use crate::model::{insert_model, ReadModel};
use crate::project::{
    is_pixel_version, pair_images, AssetKind, MATERIAL_END, NORMAL_ENDING, PIXEL_ENDING,
};
use crate::{full_name, low_poly_name};

/// How long unpacking may take in each frame, in milliseconds. Only browsers
/// do it between frames.
const UNPACK_FOR: f32 = 4.0;
/// The same while the game waits for a scene.
const UNPACK_FOR_SCENE: f32 = 7.0;
/// How long what is unpacked may keep a frame, in milliseconds.
const INSERT_FOR: f32 = 1.5;
/// How many files are handed over at a time. What the game asks for comes
/// after them.
const AT_A_TIME: usize = 3;
/// Names in texts are shorter than this.
const LONGEST_NAME: usize = 200;

/// A file on its way.
struct Unpack {
    name: String,
    work: Work,
}

enum Work {
    Image(ImageReader),
    Model(Box<ModelReader>),
    ImageDone(Image),
    ModelDone(Box<ReadModel>),
    Failed(String),
}

impl Task for Unpack {
    fn step(&mut self) -> bool {
        let result = match &mut self.work {
            Work::Image(reader) => match reader.step() {
                Some(image) => image.map(Work::ImageDone),
                None => return false,
            },
            Work::Model(reader) => match reader.step() {
                Some(model) => model.map(|model| Work::ModelDone(Box::new(ReadModel::new(model)))),
                None => return false,
            },
            _ => return true,
        };
        self.work = result.unwrap_or_else(Work::Failed);
        true
    }
}

#[derive(Default)]
struct Queue {
    worker: Worker<Unpack>,
    /// What the worker does not have yet.
    later: VecDeque<Unpack>,
    done: VecDeque<Unpack>,
}

/// Only the systems here use it, one at a time. The lock is for the kinds of
/// readers that cannot be shared.
#[derive(Resource, Default)]
struct Files {
    queue: Mutex<Queue>,
    needs: HashMap<String, Needs>,
}

fn queue(files: &Files) -> MutexGuard<'_, Queue> {
    files.queue.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a scene, prefab, material or script uses, also through others.
#[derive(Debug, Default, Clone, PartialEq)]
struct Needs {
    /// Images and models.
    files: BTreeSet<String>,
    /// Those of the images that are shown flat.
    pictures: BTreeSet<String>,
    materials: BTreeSet<String>,
}

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(Stage::PreUpdate, go_on);
}

/// Images and models that are loaded later, and the texts that say who needs
/// them.
pub(crate) struct Later {
    pub nearest: bool,
    pub files: Vec<(AssetKind, String, Vec<u8>)>,
    pub texts: Vec<(String, String)>,
}

impl Later {
    /// Makes all files known by name, and gives back those that the scene
    /// needs, which have to be loaded now.
    pub fn start(self, world: &mut World, scene: &str) -> Vec<(AssetKind, String, Vec<u8>)> {
        let names = self.files.iter().map(|(_, name, _)| name.as_str());
        let needs = all_needs(names, &self.texts);
        let first = needs
            .get(scene)
            .map(|needs| needs.files.clone())
            .unwrap_or_default();
        let (now, later): (Vec<_>, Vec<_>) = self
            .files
            .into_iter()
            .partition(|(_, name, _)| first.contains(name));
        let mut files = Files::default();
        let mut waiting = Vec::new();
        for (kind, name, bytes) in later {
            match announce(world, kind, &name, bytes, self.nearest) {
                Ok(work) => {
                    waiting.push(name.clone());
                    queue(&files).later.push_back(Unpack { name, work });
                }
                Err(error) => log::error!("{name}: {error}"),
            }
        }
        let known = needs.iter().map(|(name, needs)| {
            let files = needs.files.iter().cloned().collect();
            (name.clone(), files)
        });
        let hooks = LoadingHooks { finish, is_ready };
        world.insert_resource(Loading::new(waiting, known.collect(), hooks));
        files.needs = needs;
        world.insert_resource(files);
        now
    }
}

/// Adds an image or model without what is in it.
fn announce(
    world: &mut World,
    kind: AssetKind,
    name: &str,
    bytes: Vec<u8>,
    nearest: bool,
) -> Result<Work, String> {
    if kind == AssetKind::Model {
        let reader = ModelReader::new(&bytes)?;
        insert_model(world, name, ReadModel::new(reader.outline()?))?;
        return Ok(Work::Model(Box::new(reader)));
    }
    let image = Image::empty(nearest || is_pixel_version(name));
    world.resource_mut::<Assets<Image>>().add_named(name, image);
    pair_images(world, name);
    Ok(Work::Image(ImageReader::new(bytes)))
}

/// Puts what is unpacked in its place.
fn insert(world: &mut World, file: Unpack) {
    let Unpack { name, work } = file;
    let result = match work {
        Work::ImageDone(image) => {
            let mut images = world.resource_mut::<Assets<Image>>();
            let known = images.find(&name).and_then(|known| images.get(known));
            let nearest = known.is_some_and(|known| known.nearest);
            images.add_named(name.as_str(), Image { nearest, ..image });
            Ok(())
        }
        Work::ModelDone(model) => insert_model(world, &name, *model),
        Work::Failed(error) => Err(error),
        Work::Image(_) | Work::Model(_) => Err("the file is damaged".into()),
    };
    if let Err(error) = result {
        log::error!("{name}: {error}");
        if AssetKind::of(&name) == Some(AssetKind::Image) {
            // What uses it should still be seen.
            let plain = Image {
                width: 1,
                height: 1,
                rgba: vec![255; 4],
                nearest: false,
            };
            world
                .resource_mut::<Assets<Image>>()
                .add_named(name.as_str(), plain);
        }
    }
    world.resource_mut::<Loading>().arrived(&name);
}

fn go_on(world: &mut World) {
    let Some(files) = world.remove_resource::<Files>() else {
        return;
    };
    // Tools and tests have no window, and want the same in every run.
    let all_at_once = !world.contains_resource::<Uploads>();
    let loading = world.resource::<Loading>();
    let time = match loading.next_scene() {
        Some(_) => UNPACK_FOR_SCENE,
        None => UNPACK_FOR,
    };
    let urgent: Vec<String> = loading.urgent().map(String::from).collect();
    {
        let mut queue = queue(&files);
        let queue = &mut *queue;
        if all_at_once {
            for mut file in std::mem::take(&mut queue.later) {
                while !file.step() {}
                queue.done.push_back(file);
            }
        }
        while queue.worker.waiting() < AT_A_TIME {
            let is_in = |name: &String| queue.later.iter().position(|file| file.name == *name);
            let next = urgent.iter().find_map(is_in).unwrap_or(0);
            let Some(file) = queue.later.remove(next) else {
                break;
            };
            queue.worker.add(file);
        }
        let done = queue.worker.collect(time);
        queue.done.extend(done.into_iter().map(|end| end.task));
        let started = web_time::Instant::now();
        while all_at_once || started.elapsed().as_secs_f32() * 1000.0 < INSERT_FOR {
            let Some(file) = queue.done.pop_front() else {
                break;
            };
            insert(world, file);
        }
    }
    // What the game asked for comes to the graphics card right away, so that
    // it can be shown at any time.
    for name in world.resource_mut::<Loading>().take_ready() {
        let uploads = uploads(world, files.needs.get(&name));
        if let Some(mut waiting) = world.get_resource_mut::<Uploads>() {
            waiting.bring(uploads);
        }
    }
    world.insert_resource(files);
    real_scene::show_next_scene(world);
}

/// Loads all that a scene needs in one go.
fn finish(world: &mut World, scene: &str) {
    let Some(files) = world.remove_resource::<Files>() else {
        return;
    };
    loop {
        let loading = world.resource::<Loading>();
        let needs = files.needs.get(scene);
        let is_missing = |name: &&String| loading.is_waiting(name);
        let missing = needs.and_then(|needs| needs.files.iter().find(is_missing));
        let Some(name) = missing else { break };
        let mut queue = queue(&files);
        let place = queue.later.iter().position(|file| file.name == *name);
        if let Some(mut file) = place.and_then(|place| queue.later.remove(place)) {
            while !file.step() {}
            insert(world, file);
            continue;
        }
        // The worker has it.
        let done = queue.worker.collect(f32::MAX);
        queue.done.extend(done.into_iter().map(|end| end.task));
        if queue.done.is_empty() && queue.worker.waiting() == 0 {
            log::error!("{name}: could not be loaded");
            world.resource_mut::<Loading>().arrived(name);
        }
        while let Some(file) = queue.done.pop_front() {
            insert(world, file);
        }
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    world.insert_resource(files);
}

/// Whether nothing would stop if the scene was shown now. Without a window
/// nobody minds that.
fn is_ready(world: &mut World, scene: &str) -> bool {
    if !world.contains_resource::<Uploads>() {
        return true;
    }
    if !world.resource::<Loading>().is_ready(scene) {
        return false;
    }
    // Nothing is drawn while the window is minimized, so nothing would arrive.
    let window = world.get_resource::<WindowState>();
    if window.is_some_and(|window| window.width == 0 || window.height == 0) {
        return true;
    }
    let needs = world.get_resource::<Files>();
    let needs = needs.and_then(|files| files.needs.get(scene));
    let uploads = uploads(world, needs);
    world.resource_mut::<Uploads>().bring(uploads)
}

/// Everything that has to be on the graphics card to show something.
fn uploads(world: &World, needs: Option<&Needs>) -> Vec<Upload> {
    let Some(needs) = needs else {
        return Vec::new();
    };
    let images = world.resource::<Assets<Image>>();
    let materials = world.resource::<Assets<Material>>();
    let meshes = world.resource::<Assets<Mesh>>();
    let pictures = needs.pictures.iter().filter_map(|name| images.find(name));
    let own = needs.materials.iter();
    let own = own.filter_map(|name| materials.find(name));
    // The parts of a model are called "model#part".
    let is_part = |name: &&str| {
        let model = name.split_once('#').map(|(model, _)| model);
        model.is_some_and(|model| needs.files.contains(model))
    };
    let parts = materials.names().into_iter().filter(is_part);
    let parts = parts.filter_map(|name| materials.find(name));
    let shapes = meshes.names().into_iter().filter(is_part);
    let shapes = shapes.filter_map(|name| meshes.find(name));
    pictures
        .map(Upload::Picture)
        .chain(own.chain(parts).map(Upload::Material))
        .chain(shapes.map(Upload::Mesh))
        .collect()
}

/// What each file needs. Scenes, prefabs, materials and scripts name others in
/// quotes, whole or only the part that people see. That finds too much rather
/// than too little. A name that a script puts together is not found: then the
/// file is loaded like all that nobody asked for.
fn all_needs<'a>(
    files: impl Iterator<Item = &'a str>,
    texts: &'a [(String, String)],
) -> HashMap<String, Needs> {
    let files: HashSet<&str> = files.collect();
    let mut known: HashMap<&str, Vec<&str>> = HashMap::new();
    let all = files.iter().copied();
    for name in all.chain(texts.iter().map(|(name, _)| name.as_str())) {
        let file = name.rsplit('/').next().unwrap_or(name);
        let label = file.split('.').next().unwrap_or(file);
        for called in BTreeSet::from([name, label]) {
            known.entry(called).or_default().push(name);
        }
    }
    let named: HashMap<&str, BTreeSet<&str>> = texts
        .iter()
        .map(|(name, text)| {
            let found = quoted(text).filter_map(|word| {
                let file = word.split_once('#').map_or(word, |(file, _)| file);
                known.get(file)
            });
            (name.as_str(), found.flatten().copied().collect())
        })
        .collect();

    let mut needs = HashMap::new();
    for &start in named.keys() {
        let mut result = Needs::default();
        let mut seen = HashSet::from([start]);
        let mut open = vec![start];
        while let Some(text) = open.pop() {
            if text.ends_with(MATERIAL_END) {
                result.materials.insert(text.into());
            }
            for &name in named.get(text).into_iter().flatten() {
                if files.contains(name) {
                    result.files.extend(versions(name, &files));
                    let is_picture = AssetKind::of(name) == Some(AssetKind::Image);
                    if is_picture && !text.ends_with(MATERIAL_END) {
                        result.pictures.insert(name.into());
                    }
                } else if AssetKind::of(name) != Some(AssetKind::Scene) && seen.insert(name) {
                    // Other scenes are loaded when it is their turn.
                    open.push(name);
                }
            }
        }
        needs.insert(start.to_string(), result);
    }
    for file in &files {
        let own = Needs {
            files: versions(file, &files).collect(),
            ..Default::default()
        };
        needs.insert(file.to_string(), own);
    }
    needs
}

/// All words in quotes. A quote can also end a word that another one starts,
/// so some of these are what lies between two words.
fn quoted(text: &str) -> impl Iterator<Item = &str> {
    let quotes = text.char_indices();
    let quotes = quotes.filter(|(_, letter)| matches!(letter, '"' | '\'' | '`'));
    quotes.filter_map(|(start, quote)| {
        let rest = &text[start + 1..];
        let end = rest
            .char_indices()
            .take(LONGEST_NAME)
            .take_while(|(_, letter)| *letter != '\n')
            .find(|(_, letter)| *letter == quote)?;
        Some(&rest[..end.0])
    })
}

/// An image or model and all that belongs to it: the low-poly model, the
/// pixel-art image, and the normal maps.
fn versions(name: &str, files: &HashSet<&str>) -> impl Iterator<Item = String> {
    let mut all = vec![name.to_string()];
    all.extend(low_poly_name(name));
    all.extend(full_name(name));
    if let (Some(AssetKind::Image), Some((stem, ending))) =
        (AssetKind::of(name), name.rsplit_once('.'))
    {
        let stem = stem.strip_suffix(NORMAL_ENDING).unwrap_or(stem);
        let stem = stem.strip_suffix(PIXEL_ENDING).unwrap_or(stem);
        for pixel in ["", PIXEL_ENDING] {
            for normal in ["", NORMAL_ENDING] {
                all.push(format!("{stem}{pixel}{normal}.{ending}"));
            }
        }
    }
    let known = all.into_iter().filter(|name| files.contains(name.as_str()));
    known.collect::<Vec<_>>().into_iter()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture() -> Vec<u8> {
        let mut file = std::io::Cursor::new(Vec::new());
        image::RgbaImage::new(300, 300)
            .write_to(&mut file, image::ImageFormat::Png)
            .unwrap();
        file.into_inner()
    }

    /// A game whose second scene shows a picture through a prefab.
    fn game(is_drawn: bool) -> App {
        let texts = [
            ("project.ron", "(main_scene: \"a.scene.ron\")"),
            (
                "a.scene.ron",
                r#"(version: 1, entities: [(prefab: Some("one.prefab.ron"))])"#,
            ),
            (
                "b.scene.ron",
                r#"(version: 1, entities: [(prefab: Some("two.prefab.ron"))])"#,
            ),
            (
                "one.prefab.ron",
                r#"(version: 1, entities: [(components: {"Sprite": (image: Some("one.png"))})])"#,
            ),
            (
                "two.prefab.ron",
                r#"(version: 1, entities: [(components: {"Sprite": (image: Some("two.png"))})])"#,
            ),
        ];
        let mut files: Vec<_> = texts
            .map(|(name, text)| (name.to_string(), text.as_bytes().to_vec()))
            .into();
        let pictures = ["one.png", "two.png", "two_normal.png", "two_pixel.png"];
        files.extend(pictures.map(|name| (name.to_string(), picture())));
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        crate::add_files(&mut app, files).unwrap();
        if is_drawn {
            app.world.init_resource::<Uploads>();
            let mut window = app.world.resource_mut::<WindowState>();
            (window.width, window.height) = (100, 100);
        }
        app
    }

    fn is_there(app: &App, name: &str) -> bool {
        let images = app.world.resource::<Assets<Image>>();
        let image = images.find(name).and_then(|image| images.get(image));
        !image.expect("it is known from the start").is_empty()
    }

    #[test]
    fn the_first_scene_is_complete_and_the_next_one_waits_for_its_images() {
        let mut app = game(true);
        assert!(is_there(&app, "one.png") && !is_there(&app, "two.png"));
        real_scene::change_when_ready(&mut app.world, "b.scene.ron").unwrap();
        let current = |app: &App| app.world.resource::<real_scene::Scenes>().current.clone();
        assert_eq!(current(&app), "a.scene.ron", "the old scene goes on");
        for _ in 0..2000 {
            app.tick(1.0 / 60.0);
            if app.world.resource::<Loading>().progress(None) == 1.0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(is_there(&app, "two.png"));
        assert_eq!(current(&app), "a.scene.ron", "nothing drew it yet");
        // Nothing draws in a test, as if the window was minimized.
        app.world.resource_mut::<WindowState>().width = 0;
        app.tick(1.0 / 60.0);
        assert_eq!(current(&app), "b.scene.ron");
    }

    #[test]
    fn a_script_asks_for_a_scene_and_goes_there_when_it_is_loaded() {
        let script = r#"
            local Door = {}
            function Door:start()
                assert(not loading.is_ready("b") and loading.progress("b") == 0)
                assert(not pcall(loading.is_ready, "nothing"))
                loading.start("b")
            end
            function Door:update()
                if loading.is_ready("b") then
                    assert(loading.progress("b") == 1 and loading.progress() == 1)
                    scene.load("b")
                end
            end
            return Door
        "#;
        let scene = r#"(version: 1, entities: [
            (components: {"Scripts": [(file: "door.lua")]}),
        ])"#;
        let next = r#"(version: 1, entities: [
            (components: {"Sprite": (image: Some("two.png"))}),
        ])"#;
        let files = [
            ("project.ron", "(main_scene: \"a.scene.ron\")".into()),
            ("a.scene.ron", scene.into()),
            ("b.scene.ron", next.into()),
            ("door.lua", script.into()),
            ("two.png", picture()),
        ];
        let files = files.map(|(name, bytes): (_, Vec<u8>)| (name.to_string(), bytes));
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        crate::add_files(&mut app, files.into()).unwrap();
        app.world.init_resource::<Uploads>();
        app.world.resource_mut::<WindowState>().width = 0;
        let current = |app: &App| app.world.resource::<real_scene::Scenes>().current.clone();
        for _ in 0..2000 {
            app.tick(1.0 / 60.0);
            if current(&app) == "b.scene.ron" {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(current(&app), "b.scene.ron");
        assert!(is_there(&app, "two.png"));
    }

    #[test]
    fn a_change_that_cannot_wait_loads_the_rest_at_once() {
        let mut app = game(true);
        real_scene::change(&mut app.world, "b.scene.ron").unwrap();
        assert!(is_there(&app, "two.png") && is_there(&app, "two_normal.png"));
    }

    #[test]
    fn a_damaged_image_keeps_nobody_waiting() {
        let mut half = picture();
        half.truncate(half.len() / 2);
        let scene = "(version: 1, entities: [])";
        let files = [
            ("project.ron", b"(main_scene: \"a.scene.ron\")".to_vec()),
            ("a.scene.ron", scene.into()),
            ("half.png", half),
        ];
        let files = files.map(|(name, bytes)| (name.to_string(), bytes));
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        crate::add_files(&mut app, files.into()).unwrap();
        app.tick(1.0 / 60.0);
        assert!(app.world.resource::<Loading>().is_ready("half.png"));
        assert!(is_there(&app, "half.png"));
    }

    #[test]
    fn without_a_window_everything_is_there_after_the_first_frame() {
        let mut app = game(false);
        app.tick(1.0 / 60.0);
        assert!(is_there(&app, "two.png"));
    }

    #[test]
    fn needs_follow_prefabs_scripts_and_materials_but_not_scenes() {
        let texts = [
            (
                "a.scene.ron",
                r#""prefabs/tree.prefab.ron" "scripts/a.lua""#,
            ),
            (
                "prefabs/tree.prefab.ron",
                r#""models/tree.glb#Bark" "bark.material.ron""#,
            ),
            ("bark.material.ron", r#""images/bark.png""#),
            ("scripts/a.lua", "it's spawn('bird') scene.load('b')"),
            ("prefabs/bird.prefab.ron", r#""images/bird.png""#),
            ("b.scene.ron", r#""images/night.png""#),
        ];
        let texts = texts.map(|(name, text)| (name.to_string(), text.to_string()));
        let files = [
            "models/tree.glb",
            "models/tree_low.glb",
            "images/bark.png",
            "images/bark_normal.png",
            "images/bird.png",
            "images/night.png",
        ];
        let needs = all_needs(files.into_iter(), &texts);
        let needs = &needs["a.scene.ron"];
        let all: Vec<&str> = needs.files.iter().map(String::as_str).collect();
        let mut expected = files[..5].to_vec();
        expected.sort();
        assert_eq!(all, expected);
        let pictures: Vec<&str> = needs.pictures.iter().map(String::as_str).collect();
        assert_eq!(pictures, ["images/bird.png"]);
        assert!(needs.materials.contains("bark.material.ron"));
    }
}
