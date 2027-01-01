//! A project is a folder with a `project.ron`. Every other file in it is an
//! asset, named by its path inside the folder.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use real_audio::Sound;
use real_engine::model::pack;
use real_engine::prelude::*;
use real_engine::render::LightGrid;
use real_geometry::Graph;
use real_input::InputConfig;
use real_scene::{Prefabs, SaveStore, Scene, Scenes};
use real_script::{Saves, ScriptFiles};
use real_terrain::Volume;
use real_tiles::{TileMap, Tileset};
use real_ui::Font;
use serde::{Deserialize, Serialize};

use crate::images::use_image_settings;
use crate::loading::Later;
use crate::made_with::MadeWith;
use crate::pack::Files;
use crate::theme::{use_theme, ThemeFile};
use crate::MaterialFile;

pub const SCENE_END: &str = ".scene.ron";
pub const MATERIAL_END: &str = ".material.ron";
pub const PREFAB_END: &str = ".prefab.ron";
pub const SPRITE_END: &str = ".sprite.ron";
pub const TEXTURE_END: &str = ".texture.ron";
pub const SHADER_END: &str = ".wgsl";
/// Ground made of volume, see `real_terrain`.
pub const TERRAIN_END: &str = ".terrain";
pub const LIGHT_END: &str = ".light";
/// A level painted with tiles, see `real_tiles`.
pub const TILEMAP_END: &str = ".tilemap.ron";
/// What tiles there are to paint with.
pub const TILESET_END: &str = ".tileset.ron";
pub const SCRIPT_END: &str = ".lua";
pub const CSHARP_END: &str = ".cs";
pub const JAVASCRIPT_END: &str = ".js";
pub const TYPESCRIPT_END: &str = ".ts";
/// Types for code editors, which are not scripts.
const TYPES_END: &str = ".d.ts";
/// Models that are built by a graph of nodes, see `real_geometry`.
pub use real_geometry::GEOMETRY_END;
/// Scripts that are connected instead of written.
pub use real_script::nodes::NODES_END;
/// Where tools for JavaScript put thousands of files of their own.
const TOOLS_FOLDER: &str = "node_modules";
const SETTINGS: &str = "project.ron";
/// Actions of the game and the keys that belong to them, see `real_input`.
pub const INPUT_END: &str = ".input.ron";
/// Longer files are decoded while they play instead of up front.
const STREAMED_SIZE: usize = 1_000_000;
/// The same for ogg, mp3 and flac, which are about ten times as long.
const STREAMED_COMPRESSED: usize = 150_000;

fn streamed_size(bytes: &[u8]) -> usize {
    match bytes.starts_with(b"RIFF") {
        true => STREAMED_SIZE,
        false => STREAMED_COMPRESSED,
    }
}

/// Where a game is meant to run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Platform {
    Desktop,
    Web,
    Mobile,
}

/// Whether an exported program compiles JavaScript while it runs, which makes
/// it larger.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FastJavaScript {
    /// Only if scripts use three.js.
    #[default]
    Auto,
    On,
    Off,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectSettings {
    pub name: String,
    /// An image of the project for the program's file and window. Empty for the
    /// engine's gem.
    pub icon: String,
    /// The version of the game, such as `1.2.0`, for the program's file.
    pub version: String,
    /// Who makes the game, for the program's file. Empty says nothing.
    pub publisher: String,
    /// The scene a game starts with.
    pub main_scene: String,
    /// Keep hard edges in all images.
    pub pixel_art: bool,
    /// Keep images on models compressed on the graphics card, where they take
    /// a quarter of the memory. Files stay as they are.
    pub compress_images: bool,
    /// Images, and models with all of theirs, that are never compressed.
    pub exact_images: Vec<String>,
    /// New objects are for a 2D game.
    pub two_d: bool,
    /// Leave out false jumps of the mouse, which browsers report now and then.
    /// Only matters in browsers.
    pub fix_mouse_jumps: bool,
    /// Hide the address bar of a phone's browser: the game fills the screen
    /// from the first touch on.
    pub full_screen_on_phones: bool,
    /// The game opens on the whole screen. In a browser, with the first click.
    pub full_screen: bool,
    /// Players turn between the whole screen and a window with F11 or Alt+Enter.
    pub full_screen_keys: bool,
    /// How many pictures a second the game draws at most. 0 is as many as the
    /// display shows, as in projects from before there was a limit.
    #[serde(default)]
    pub most_frames: u32,
    /// The same while another window is in front of the game.
    #[serde(default)]
    pub most_frames_in_background: u32,
    /// The same while the game is paused.
    #[serde(default)]
    pub most_frames_in_pause: u32,
    /// Pictures are shown at once instead of waiting for the display, which is the
    /// fastest a computer can, but fast movement can show a tear.
    #[serde(default)]
    pub free_frames: bool,
    /// The picture gets cheaper by itself where a computer or phone cannot keep
    /// up. Off in projects from before this could be chosen.
    #[serde(default)]
    pub auto_quality: bool,
    /// Whether the exported program compiles JavaScript while it runs. Browsers
    /// always do.
    #[serde(default)]
    pub fast_javascript: FastJavaScript,
    /// What the exported game shows before its first scene.
    pub made_with: MadeWith,
    /// What the game is made for. Projects from before this was asked are for
    /// desktop.
    pub platforms: Vec<Platform>,
    /// The file with the actions of the game and their keys. Empty for the usual ones,
    /// such as Move, Look and Jump.
    #[serde(default)]
    pub input: String,
    /// The server where players of the game find each other, such as
    /// `wss://lobby.example.com`. Empty for a lobby on the computer of the host.
    #[serde(default)]
    pub lobby: String,
    /// Players only connect over a relay (TURN), which the lobby has to name. Then
    /// nobody learns the network address of another player.
    #[serde(default)]
    pub relay_only: bool,
    /// The colors, corners and fonts of all ready-made parts of the interface.
    pub theme: ThemeFile,
}

impl ProjectSettings {
    pub fn frame_rate(&self) -> FrameRate {
        FrameRate {
            most: self.most_frames,
            in_background: self.most_frames_in_background,
            in_pause: self.most_frames_in_pause,
            rests: false,
            free: self.free_frames,
        }
    }
}

impl Default for ProjectSettings {
    fn default() -> Self {
        Self {
            name: "My game".into(),
            icon: String::new(),
            version: "1.0.0".into(),
            publisher: String::new(),
            main_scene: "scenes/main.scene.ron".into(),
            pixel_art: false,
            compress_images: true,
            exact_images: Vec::new(),
            two_d: false,
            fix_mouse_jumps: true,
            full_screen_on_phones: true,
            full_screen: false,
            full_screen_keys: true,
            most_frames: 60,
            most_frames_in_background: 15,
            most_frames_in_pause: 30,
            free_frames: false,
            auto_quality: true,
            fast_javascript: FastJavaScript::Auto,
            made_with: MadeWith::default(),
            platforms: vec![Platform::Desktop],
            input: String::new(),
            lobby: String::new(),
            relay_only: false,
            theme: ThemeFile::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetKind {
    Scene,
    Prefab,
    Material,
    Image,
    Model,
    Sound,
    Script,
    /// How the materials that name it look, see [`Shader`].
    Shader,
    Font,
    /// A graph of nodes that builds a model.
    Geometry,
    /// Ground that players can dig in.
    Terrain,
    /// Bounced light that was found out, see
    /// [`BouncedLight`](real_engine::render::BouncedLight).
    Light,
    /// What tiles there are.
    Tileset,
    /// A level painted with them.
    Tilemap,
    /// How to make the pictures of a sprite from a model. Only the editor
    /// reads it.
    Sprite,
    /// How to draw the images of a texture. Only the editor reads it.
    Texture,
    /// Actions of the game and their keys.
    Input,
}

impl AssetKind {
    pub fn of(name: &str) -> Option<Self> {
        let name = name.to_ascii_lowercase();
        let ends = |ends: &[&str]| ends.iter().any(|end| name.ends_with(end));
        if ends(&[SCENE_END]) {
            Some(Self::Scene)
        } else if ends(&[PREFAB_END]) {
            Some(Self::Prefab)
        } else if ends(&[SPRITE_END]) {
            Some(Self::Sprite)
        } else if ends(&[TEXTURE_END]) {
            Some(Self::Texture)
        } else if ends(&[INPUT_END]) {
            Some(Self::Input)
        } else if ends(&[MATERIAL_END]) {
            Some(Self::Material)
        } else if ends(&[".png", ".jpg", ".jpeg"]) {
            Some(Self::Image)
        } else if ends(&[".glb", ".gltf"]) {
            Some(Self::Model)
        } else if ends(&[".wav", ".ogg", ".mp3", ".flac"]) {
            Some(Self::Sound)
        } else if ends(&[TYPES_END]) {
            None
        } else if ends(&[
            SCRIPT_END,
            NODES_END,
            CSHARP_END,
            JAVASCRIPT_END,
            TYPESCRIPT_END,
        ]) {
            Some(Self::Script)
        } else if ends(&[SHADER_END]) {
            Some(Self::Shader)
        } else if ends(&[".ttf", ".otf"]) {
            Some(Self::Font)
        } else if ends(&[TERRAIN_END]) {
            Some(Self::Terrain)
        } else if ends(&[GEOMETRY_END]) {
            Some(Self::Geometry)
        } else if ends(&[LIGHT_END]) {
            Some(Self::Light)
        } else if ends(&[TILEMAP_END]) {
            Some(Self::Tilemap)
        } else if ends(&[TILESET_END]) {
            Some(Self::Tileset)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone)]
pub struct Project {
    pub folder: PathBuf,
    pub settings: ProjectSettings,
}

impl Project {
    pub fn load(folder: &Path) -> Result<Self, String> {
        let path = folder.join(SETTINGS);
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("{} is not a project: {error}", folder.display()))?;
        let settings =
            ron::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(Self {
            folder: folder.into(),
            settings,
        })
    }

    /// Creates the folder if needed. Never touches an existing project.
    pub fn create(folder: &Path, settings: ProjectSettings) -> Result<Self, String> {
        if folder.join(SETTINGS).exists() {
            return Err(format!("{} already is a project", folder.display()));
        }
        let project = Self {
            folder: folder.into(),
            settings,
        };
        project.save()?;
        Ok(project)
    }

    pub fn save(&self) -> Result<(), String> {
        let text = ron::ser::to_string_pretty(&self.settings, Default::default())
            .map_err(|error| error.to_string())?;
        self.write(SETTINGS, &text)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.folder.join(name)
    }

    /// Writes a file of the project, creating its folder if needed.
    pub fn write(&self, name: &str, content: impl AsRef<[u8]>) -> Result<(), String> {
        let path = self.path(name);
        let write = || {
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder)?;
            }
            // Written next to it first, so a crash never leaves half a file.
            let temporary = path.with_extension("tmp");
            std::fs::write(&temporary, content.as_ref())?;
            std::fs::rename(&temporary, &path)
        };
        write().map_err(|error| format!("could not write {}: {error}", path.display()))
    }

    /// The names of all assets, sorted by kind and name.
    pub fn assets(&self) -> Vec<(AssetKind, String)> {
        let mut found = Vec::new();
        let mut folders = vec![self.folder.clone()];
        while let Some(folder) = folders.pop() {
            let Ok(entries) = std::fs::read_dir(&folder) else {
                continue;
            };
            for entry in entries.flatten() {
                let name = entry.file_name();
                let hidden = name.to_string_lossy().starts_with('.') || name == TOOLS_FOLDER;
                // `file_type` does not follow links, which could form a loop.
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                if hidden {
                    continue;
                }
                if kind.is_dir() {
                    folders.push(entry.path());
                } else if let Ok(path) = entry.path().strip_prefix(&self.folder) {
                    let name = path.to_string_lossy().replace('\\', "/");
                    if let Some(kind) = AssetKind::of(&name) {
                        found.push((kind, name));
                    }
                }
            }
        }
        found.sort();
        found
    }

    /// Loads everything except materials. Problems are logged and the file is
    /// skipped.
    pub fn load_assets(&self, world: &mut World) {
        for (kind, name) in self.assets() {
            if let Err(error) = self.load_asset(world, kind, &name) {
                log::error!("{name}: {error}");
            }
        }
        self.finish_assets(world);
    }

    /// Call it when all files are loaded one by one.
    pub fn finish_assets(&self, world: &mut World) {
        // Only now, because they can use any font and image.
        use_theme(world, &self.settings.theme);
        use_image_settings(world, &self.settings);
    }

    pub fn load_asset(&self, world: &mut World, kind: AssetKind, name: &str) -> Result<(), String> {
        let bytes = self.read(name)?;
        self.load_content(world, kind, name, bytes)
    }

    /// The same for a file whose content is known already. Does nothing for
    /// materials: they need everything else first.
    pub fn load_content(
        &self,
        world: &mut World,
        kind: AssetKind,
        name: &str,
        bytes: Vec<u8>,
    ) -> Result<(), String> {
        load_bytes(world, &self.settings, kind, name, bytes)
    }

    /// Whether an image or the images of a model may be compressed.
    pub fn set_exact_image(&mut self, name: &str, exact: bool) {
        let files = &mut self.settings.exact_images;
        files.retain(|file| file != name);
        if exact {
            files.push(name.into());
            files.sort();
        }
    }

    /// Everything a running game needs: the settings and all assets, by name.
    /// Problems are logged and the file is skipped.
    pub fn files(&self) -> Files {
        self.files_read_by(|name| self.read(name))
    }

    /// The same as they are on the disk: a `.gltf` still refers to others.
    pub fn files_apart(&self) -> Files {
        self.files_read_by(|name| std::fs::read(self.path(name)).map_err(|error| error.to_string()))
    }

    fn files_read_by(&self, read: impl Fn(&str) -> Result<Vec<u8>, String>) -> Files {
        let assets = self.assets().into_iter();
        // What sprites and textures were made from is only for making them again.
        let recipe = |kind: &AssetKind| matches!(kind, AssetKind::Sprite | AssetKind::Texture);
        let needed = assets.filter(|(kind, _)| !recipe(kind));
        let names = needed.map(|(_, name)| name);
        let shaders = Some(crate::SHADER_LIST).filter(|name| self.path(name).is_file());
        let first = std::iter::once(SETTINGS).chain(shaders);
        let names = first.map(String::from).chain(names);
        let read = |name: String| match read(&name) {
            Ok(bytes) => Some((name, bytes)),
            Err(error) => {
                log::error!("{name}: {error}");
                None
            }
        };
        names.filter_map(read).collect()
    }

    /// The content of a file. A model contains everything that it refers to.
    pub fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        let path = self.path(name);
        let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
        if is_split(name) {
            pack_file(&path, &bytes)
        } else {
            Ok(bytes)
        }
    }
}

/// Whether a file is a model that can refer to others.
pub(crate) fn is_split(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".gltf")
}

/// Puts a `.gltf` with the name `model` and the files it refers to into one.
/// `find` gets their names inside the project.
pub(crate) fn pack_beside(
    model: &str,
    bytes: &[u8],
    find: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Result<Vec<u8>, String> {
    let folder = model.rfind('/').map_or("", |end| &model[..=end]);
    let find = |part: &str| find(&format!("{folder}{part}"));
    pack(bytes, &find).map(|packed| packed.into_owned())
}

/// Puts each `.gltf` together with what it refers to, which can be among the
/// files or the parts.
pub(crate) fn join_models(files: &mut Files, parts: &Files) {
    for index in 0..files.len() {
        let (name, bytes) = &files[index];
        if !is_split(name) {
            continue;
        }
        let whole = pack_beside(name, bytes, &|wanted| {
            let mut known = parts.iter().chain(files.iter());
            let found = known.find(|(name, _)| name == wanted);
            found.map(|(_, bytes)| bytes.clone())
        });
        match whole {
            Ok(whole) => files[index].1 = whole,
            Err(error) => log::error!("{name}: {error}"),
        }
    }
}

/// Puts a `.gltf` and the files it refers to into one. `bytes` is what is in
/// the file at `path`.
pub fn pack_file(path: &Path, bytes: &[u8]) -> Result<Vec<u8>, String> {
    let folder = path.parent().unwrap_or(path);
    let find = |name: &str| std::fs::read(folder.join(name)).ok();
    pack(bytes, &find).map(|packed| packed.into_owned())
}

/// What marks the pixel-art version of an image: "hero_pixel.png" belongs to
/// "hero.png".
pub(crate) const PIXEL_ENDING: &str = "_pixel";

/// `hero_normal.png` says where the parts of `hero.png` face, for 2D lights.
pub(crate) const NORMAL_ENDING: &str = "_normal";

/// What the normal map of an image has to be called.
pub fn normal_map_of(image: &str) -> String {
    match image.rsplit_once('.') {
        Some((stem, ending)) => format!("{stem}{NORMAL_ENDING}.{ending}"),
        None => format!("{image}{NORMAL_ENDING}"),
    }
}

/// The image that its pixel-art version and normal maps belong to, without its
/// ending. All others belong to themselves.
pub(crate) fn plain_image(name: &str) -> &str {
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let stem = stem.strip_suffix(NORMAL_ENDING).unwrap_or(stem);
    stem.strip_suffix(PIXEL_ENDING).unwrap_or(stem)
}

pub(crate) fn is_pixel_version(name: &str) -> bool {
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let stem = stem.strip_suffix(NORMAL_ENDING).unwrap_or(stem);
    stem.ends_with(PIXEL_ENDING)
}

/// Lets an image know its pixel-art version and its normal map, whichever of
/// them is loaded last.
pub(crate) fn pair_images(world: &mut World, name: &str) {
    let Some((_, ending)) = name.rsplit_once('.') else {
        return;
    };
    // The picture that all others belong to.
    let plain = plain_image(name);
    let images = world.resource::<Assets<Image>>();
    let find = |stem: &str, more: &str| images.find(&format!("{stem}{more}.{ending}"));
    let full = find(plain, "");
    let pixels = find(plain, PIXEL_ENDING);
    let around = find(plain, NORMAL_ENDING);
    let own = find(&format!("{plain}{PIXEL_ENDING}"), NORMAL_ENDING);
    let mut known = world.resource_mut::<NormalImages>();
    if let (Some(full), Some(normals)) = (full, around) {
        known.insert(full, normals);
    }
    if let (Some(pixels), Some(normals)) = (pixels, own.or(around)) {
        known.insert(pixels, normals);
    }
    if let (Some(full), Some(pixels)) = (full, pixels) {
        world.resource_mut::<PixelImages>().insert(full, pixels);
    }
}

fn load_bytes(
    world: &mut World,
    settings: &ProjectSettings,
    kind: AssetKind,
    name: &str,
    bytes: Vec<u8>,
) -> Result<(), String> {
    let text = |bytes| String::from_utf8(bytes).map_err(|_| "this is not a text file".to_string());
    match kind {
        AssetKind::Image => {
            let mut image = Image::from_bytes(&bytes).map_err(|error| error.to_string())?;
            image.nearest = settings.pixel_art || is_pixel_version(name);
            world.resource_mut::<Assets<Image>>().add_named(name, image);
            pair_images(world, name);
        }
        AssetKind::Model => crate::add_model(world, name, &bytes)?,
        AssetKind::Sound => {
            let sound = if bytes.len() > streamed_size(&bytes) {
                Sound::streamed(bytes)
            } else {
                Sound::from_bytes(&bytes)
            };
            let sound = sound.map_err(|error| error.to_string())?;
            world.resource_mut::<Assets<Sound>>().add_named(name, sound);
        }
        AssetKind::Prefab | AssetKind::Scene => {
            let scene = Scene::from_ron(&text(bytes)?).map_err(|error| error.to_string())?;
            let known = match kind {
                AssetKind::Prefab => &mut world.resource_mut::<Prefabs>().0,
                _ => &mut world.resource_mut::<Scenes>().all,
            };
            known.insert(name.into(), scene);
        }
        AssetKind::Script => {
            let text = text(bytes)?;
            world.resource_mut::<ScriptFiles>().set(name, text);
        }
        AssetKind::Shader => {
            let shader = Shader::new(&text(bytes)?);
            let problem = shader.problem.clone();
            let mut shaders = world.resource_mut::<Assets<Shader>>();
            shaders.add_named(name, shader);
            if let Some(problem) = problem {
                return Err(problem.to_string());
            }
        }
        AssetKind::Font => {
            let font = Font::from_bytes(bytes)?;
            world.resource_mut::<Assets<Font>>().add_named(name, font);
        }
        AssetKind::Terrain => {
            let ground = Volume::from_bytes(&bytes)?;
            let mut known = world.resource_mut::<Assets<Volume>>();
            known.add_named(name, ground);
        }
        AssetKind::Geometry => {
            let graph = Graph::read(&text(bytes)?)?;
            let mut known = world.resource_mut::<Assets<Graph>>();
            known.add_named(name, graph);
        }
        AssetKind::Light => {
            let light = LightGrid::from_bytes(&bytes)?;
            let mut known = world.resource_mut::<Assets<LightGrid>>();
            known.add_named(name, light);
        }
        AssetKind::Tilemap => {
            let map = TileMap::from_ron(&text(bytes)?)?;
            let mut known = world.resource_mut::<Assets<TileMap>>();
            known.add_named(name, map);
        }
        AssetKind::Tileset => {
            let set = Tileset::from_ron(&text(bytes)?)?;
            let mut known = world.resource_mut::<Assets<Tileset>>();
            known.add_named(name, set);
        }
        AssetKind::Input => {
            let text = text(bytes)?;
            let config = InputConfig::read(&text)?;
            // Others could be for another version of the game.
            if name == settings.input {
                crate::actions::use_actions(world, &config, true);
            }
        }
        AssetKind::Material | AssetKind::Sprite | AssetKind::Texture => {}
    }
    Ok(())
}

/// All materials of a project by name. Problems are logged and skipped.
pub fn read_materials(project: &Project) -> BTreeMap<String, MaterialFile> {
    let mut materials = BTreeMap::new();
    for (kind, name) in project.assets() {
        if kind != AssetKind::Material {
            continue;
        }
        let text = std::fs::read_to_string(project.path(&name)).map_err(|error| error.to_string());
        let file = text.and_then(|text| ron::from_str(&text).map_err(|error| error.to_string()));
        match file {
            Ok(file) => {
                materials.insert(name, file);
            }
            Err(error) => log::error!("{name}: {error}"),
        }
    }
    materials
}

/// A game that is ready to run, showing the project's main scene.
pub fn open(folder: &Path) -> Result<App, String> {
    let project = Project::load(folder)?;
    let mut app = App::new();
    add_files(&mut app, project.files())?;
    Ok(app)
}

/// Whether a file is text that can name other files and materials.
fn names_others(file: &str) -> bool {
    [
        ".ron",
        SCRIPT_END,
        CSHARP_END,
        JAVASCRIPT_END,
        TYPESCRIPT_END,
    ]
    .iter()
    .any(|end| file.ends_with(end))
}

/// Sets up a game from the files of a project, which can come from anywhere,
/// such as the program itself. The names are the paths inside the project's
/// folder.
pub fn add_files(app: &mut App, files: Files) -> Result<(), String> {
    let settings = add_all(app, files, false)?;
    real_scene::change(&mut app.world, &settings.main_scene).map_err(|error| error.to_string())?;
    Ok(())
}

/// The same without showing a scene yet. If `opens` is set and the project shows
/// what it was made with, nothing waits for the images of the first scene.
pub(crate) fn add_all(
    app: &mut App,
    mut files: Files,
    opens: bool,
) -> Result<ProjectSettings, String> {
    join_models(&mut files, &Files::new());
    let settings = files.iter().find(|(name, _)| name == SETTINGS);
    let (_, settings) = settings.ok_or_else(|| format!("there is no {SETTINGS}"))?;
    let settings: ProjectSettings =
        ron::de::from_bytes(settings).map_err(|error| format!("{SETTINGS}: {error}"))?;
    app.add_plugin(crate::plugin);
    app.insert_resource(WindowConfig {
        title: settings.name.clone(),
        fullscreen: settings.full_screen,
        fullscreen_keys: settings.full_screen_keys,
        ..Default::default()
    });
    app.world
        .resource_mut::<real_engine::input::Input>()
        .fix_mouse_jumps = settings.fix_mouse_jumps;
    app.insert_resource(settings.frame_rate());
    if settings.auto_quality {
        app.world.resource_mut::<Quality>().auto_tune = true;
    }
    app.insert_resource(Saves::new(SaveStore::of_game(&settings.name)));
    app.insert_resource(crate::NetSettings {
        game: settings.name.clone(),
        lobby: settings.lobby.clone(),
        relay_only: settings.relay_only,
        trouble: None,
    });
    // Browsers should not prepare water and ice for a game that has none.
    let named = |material: &str| {
        let names = ['"', '\'', '`'].map(|quote| format!("{quote}{material}{quote}"));
        files.iter().any(|(file, bytes)| {
            let has = |name: &String| {
                bytes
                    .windows(name.len())
                    .any(|part| part == name.as_bytes())
            };
            names_others(file) && names.iter().any(has)
        })
    };
    let spare: Vec<_> = {
        let known = app.world.resource::<Assets<Material>>();
        let unused = crate::BUILTIN_MATERIALS.iter().filter(|name| !named(name));
        unused.filter_map(|name| known.find(name)).collect()
    };
    app.insert_resource(SpareMaterials(spare));
    let mut materials = Vec::new();
    let mut later = Later {
        nearest: settings.pixel_art,
        files: Vec::new(),
        texts: Vec::new(),
    };
    for (name, bytes) in files {
        let kind = AssetKind::of(&name);
        if let Some(kind @ (AssetKind::Image | AssetKind::Model)) = kind {
            later.files.push((kind, name, bytes));
            continue;
        }
        if names_others(&name) {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            later.texts.push((name.clone(), text));
        }
        let result = match kind {
            Some(AssetKind::Material) => ron::de::from_bytes::<MaterialFile>(&bytes)
                .map(|file| materials.push((name.clone(), file)))
                .map_err(|error| error.to_string()),
            Some(kind) => load_bytes(&mut app.world, &settings, kind, &name, bytes),
            None => Ok(()),
        };
        if let Err(error) = result {
            log::error!("{name}: {error}");
        }
    }
    // What the first scene shows has to be there. The rest follows while the
    // game runs.
    let first = match opens && settings.made_with.show {
        true => later.start_with(&mut app.world, &settings.made_with.image),
        false => later.start(&mut app.world, &settings.main_scene),
    };
    for (kind, name, bytes) in first {
        if let Err(error) = load_bytes(&mut app.world, &settings, kind, &name, bytes) {
            log::error!("{name}: {error}");
        }
    }
    use_theme(&mut app.world, &settings.theme);
    use_image_settings(&mut app.world, &settings);
    // Only now, because they can use any image.
    for (name, file) in materials {
        let material = file.to_material(&mut app.world);
        app.world
            .resource_mut::<Assets<Material>>()
            .add_named(name, material);
    }
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_new_projects_limit_their_pictures() {
        let new = ProjectSettings::default();
        assert_eq!((new.most_frames, new.auto_quality), (60, true));
        let old: ProjectSettings = ron::from_str("(name: \"Old\")").unwrap();
        assert_eq!(old.frame_rate(), FrameRate::default());
        assert!(!old.auto_quality && old.compress_images);
        let kept = ron::from_str(&ron::to_string(&new).unwrap()).unwrap();
        assert_eq!(new, kept);
    }

    #[test]
    fn built_in_materials_wait_unless_a_file_names_them() {
        let text = |name: &str, text: &str| (name.to_string(), text.as_bytes().to_vec());
        let mut app = App::new();
        let files = vec![
            text(
                SETTINGS,
                "(name: \"Test\", main_scene: \"scenes/main.scene.ron\")",
            ),
            text("scenes/main.scene.ron", "(version: 1, entities: [])"),
            text("scripts/pond.lua", "local wet = 'water' -- and snow"),
            text("scripts/cold.ts", "const cold: string = `ice` // and grass"),
        ];
        add_files(&mut app, files).unwrap();
        let materials = app.world.resource::<Assets<Material>>();
        let spare = &app.world.resource::<SpareMaterials>().0;
        let waits = |name| spare.contains(&materials.find(name).unwrap());
        assert!(!waits("water") && !waits("ice"));
        assert!(waits("snow") && waits("grass"));
    }

    #[test]
    fn materials_find_their_shader_files_and_say_what_is_wrong() {
        let text = |name: &str, text: &str| (name.to_string(), text.as_bytes().to_vec());
        let mut app = App::new();
        let glass = "(shader: Some(\"shaders/glass.wgsl\"), \
             values: {\"fill\": 0.5, \"way\": (1, 2.5)}, images: {\"dirt\": \"none.png\"})";
        let files = vec![
            text(SETTINGS, "(main_scene: \"a.scene.ron\")"),
            text("a.scene.ron", "(version: 1, entities: [])"),
            text("glass.material.ron", glass),
            text("gone.material.ron", "(shader: Some(\"shaders/gone.wgsl\"))"),
            text(
                "shaders/glass.wgsl",
                "value fill: f32;\nfn surface(at: Place, look: Look) -> Look { return look; }",
            ),
        ];
        add_files(&mut app, files).unwrap();
        let world = &mut app.world;
        let shader_of = |world: &World, name: &str| {
            let materials = world.resource::<Assets<Material>>();
            let material = materials.get(materials.find(name).unwrap()).unwrap();
            let shaders = world.resource::<Assets<Shader>>();
            shaders.get(material.shader.unwrap()).unwrap().clone()
        };
        assert_eq!(shader_of(world, "glass.material.ron").problem, None);
        let gone = shader_of(world, "gone.material.ron").problem.unwrap();
        assert!(gone.to_string().contains("shaders/gone.wgsl"));

        // What is written is what was read, with the image that is not there
        // left out.
        let materials = world.resource::<Assets<Material>>();
        let material = materials.get(materials.find("glass.material.ron").unwrap());
        let file = MaterialFile::describe(material.unwrap(), world.resource(), world.resource());
        assert_eq!(file.shader.as_deref(), Some("shaders/glass.wgsl"));
        assert_eq!(file.values["way"].numbers(), [1.0, 2.5]);
        let written = ron::to_string(&file).unwrap();
        assert_eq!(ron::from_str::<MaterialFile>(&written).unwrap(), file);

        // A mistake replaces it, for every material that uses it.
        let settings = ProjectSettings::default();
        let name = "shaders/glass.wgsl";
        let broken = b"\nfn surface(at: Place, look: Look) -> Look { return lok; }".to_vec();
        let error = load_bytes(world, &settings, AssetKind::Shader, name, broken).unwrap_err();
        assert!(
            error.starts_with("line 2: ") && error.contains("lok"),
            "{error}"
        );
        assert!(shader_of(world, "glass.material.ron").problem.is_some());
    }

    #[test]
    fn images_know_their_pixel_versions_whichever_comes_first() {
        let mut picture = std::io::Cursor::new(Vec::new());
        image::RgbaImage::new(2, 2)
            .write_to(&mut picture, image::ImageFormat::Png)
            .unwrap();
        let mut app = App::new();
        let settings = ProjectSettings::default();
        for name in [
            "images/a.png",
            "images/a_pixel.png",
            "images/b_pixel.png",
            "images/b.png",
        ] {
            let bytes = picture.get_ref().clone();
            load_bytes(&mut app.world, &settings, AssetKind::Image, name, bytes).unwrap();
        }
        let images = app.world.resource::<Assets<Image>>();
        let pairs = app.world.resource::<PixelImages>();
        for name in ["a", "b"] {
            let full = images.find(&format!("images/{name}.png")).unwrap();
            let pixels = images.find(&format!("images/{name}_pixel.png")).unwrap();
            assert_eq!(pairs.get(full), Some(pixels));
            assert!(images.get(pixels).unwrap().nearest && !images.get(full).unwrap().nearest);
        }

        // Pixel art uses the normal map of the other picture until it has one.
        let mut load = |name: &str| {
            let bytes = picture.get_ref().clone();
            load_bytes(&mut app.world, &settings, AssetKind::Image, name, bytes).unwrap();
            let images = app.world.resource::<Assets<Image>>();
            let known = app.world.resource::<NormalImages>();
            ["a", "a_pixel"].map(|name| {
                let shown = images.find(&format!("images/{name}.png")).unwrap();
                let normals = known.get(shown)?;
                ["images/a_normal.png", "images/a_pixel_normal.png"]
                    .iter()
                    .position(|name| images.find(name) == Some(normals))
            })
        };
        assert_eq!(load("images/a_normal.png"), [Some(0), Some(0)]);
        assert_eq!(load("images/a_pixel_normal.png"), [Some(0), Some(1)]);
    }
}
