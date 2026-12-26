//! Levels made of tiles: their files, and painting them in the scene view.

mod panel;
mod window;

use std::collections::BTreeMap;
use std::sync::Arc;

use egui::{pos2, vec2, Color32, ColorImage, Key, Pos2, Rect, Response, Stroke, TextureHandle, Ui};
use real_engine::glam::IVec2;
use real_engine::prelude::*;
use real_runtime::{AssetKind, BUILTIN_TILEMAP, TILEMAP_END, TILESET_END};
use real_scene::{RawValue, Value};
use real_tiles::{Cell, Layer, TileInfo, TileMap, Tileset, Turn, AROUND};

use crate::camera::Screen;
use crate::document::{same_maps, Id, Node};
use crate::gizmo::Tool;
use crate::theme::*;
use crate::workspace::{file_label, safe_name, Dialog, Tab, Workspace};

pub use window::SetWindow;

/// The tiles that come with the editor. `games/tools/tiles/build.py` draws them.
pub const MEADOW: &str = "tiles/meadow.tileset.ron";
const MEADOW_FILES: [(&str, &[u8]); 4] = [
    (
        "tiles/meadow.png",
        include_bytes!("../../templates/tiles/meadow.png"),
    ),
    (
        "tiles/meadow_normal.png",
        include_bytes!("../../templates/tiles/meadow_normal.png"),
    ),
    (
        "tiles/meadow_pixel.png",
        include_bytes!("../../templates/tiles/meadow_pixel.png"),
    ),
    (
        MEADOW,
        include_bytes!("../../templates/tiles/meadow.tileset.ron"),
    ),
];

/// Tiles for worlds seen from above.
pub const ISLAND: &str = "tiles/island.tileset.ron";
const ISLAND_FILES: [(&str, &[u8]); 4] = [
    (
        "tiles/island.png",
        include_bytes!("../../templates/tiles/island.png"),
    ),
    (
        "tiles/island_normal.png",
        include_bytes!("../../templates/tiles/island_normal.png"),
    ),
    (
        "tiles/island_pixel.png",
        include_bytes!("../../templates/tiles/island_pixel.png"),
    ),
    (
        ISLAND,
        include_bytes!("../../templates/tiles/island.tileset.ron"),
    ),
];

/// The air at the horizon.
pub const HAZE: &str = "tiles/haze.png";
const HAZE_FILES: [(&str, &[u8]); 1] = [(HAZE, include_bytes!("../../templates/tiles/haze.png"))];

/// Those files, for new projects.
pub fn meadow_files() -> impl Iterator<Item = (&'static str, &'static [u8])> {
    MEADOW_FILES.into_iter()
}

/// Names of files and what is in them.
type Files = &'static [(&'static str, &'static [u8])];

/// All of them, each with the name that says whether a project uses them.
pub fn all_files() -> [(&'static str, Files); 3] {
    [
        (MEADOW, &MEADOW_FILES),
        (ISLAND, &ISLAND_FILES),
        (HAZE, &HAZE_FILES),
    ]
}

/// How far apart new layers are.
const STEP: f32 = 0.5;
/// In front of the figures of 2D presets, which are at 0.5.
const FRONT: f32 = 1.0;
/// The pencil and the eraser are at most this many tiles wide.
const WIDEST: i32 = 9;

// ---------------------------------------------------------------------- files

/// All maps and tilesets of the project, by their files. Copies share what is
/// the same.
#[derive(Debug, Clone, Default)]
pub struct Levels {
    pub maps: BTreeMap<String, Arc<TileMap>>,
    pub sets: BTreeMap<String, Arc<Tileset>>,
}

impl Levels {
    pub fn loaded(world: &World) -> Self {
        fn all<T: Clone + Send + Sync + 'static>(world: &World) -> BTreeMap<String, Arc<T>> {
            let known = world.resource::<Assets<T>>();
            let names = known.names().into_iter();
            names
                .filter(|name| *name != BUILTIN_TILEMAP)
                .filter_map(|name| {
                    let asset = known.get(known.find(name)?)?;
                    Some((name.to_string(), Arc::new(asset.clone())))
                })
                .collect()
        }
        Self {
            maps: all(world),
            sets: all(world),
        }
    }

    pub fn is_same(&self, other: &Self) -> bool {
        same_maps(&self.maps, &other.maps) && same_maps(&self.sets, &other.sets)
    }

    pub fn has(&self, name: &str) -> bool {
        self.maps.contains_key(name) || self.sets.contains_key(name)
    }

    /// Takes over one file from another state.
    pub fn take(&mut self, name: &str, from: &Self) {
        if let Some(map) = from.maps.get(name) {
            self.maps.insert(name.into(), map.clone());
        }
        if let Some(set) = from.sets.get(name) {
            self.sets.insert(name.into(), set.clone());
        }
    }

    /// Puts what is different from `before` into a world.
    pub fn show(&self, before: &Self, world: &mut World) {
        for (name, set) in &self.sets {
            let known = before.sets.get(name);
            if !known.is_some_and(|known| Arc::ptr_eq(known, set)) {
                let mut sets = world.resource_mut::<Assets<Tileset>>();
                sets.add_named(name.clone(), (**set).clone());
            }
        }
        for (name, map) in &self.maps {
            let known = before.maps.get(name);
            if !known.is_some_and(|known| Arc::ptr_eq(known, map)) {
                let mut maps = world.resource_mut::<Assets<TileMap>>();
                maps.add_named(name.clone(), (**map).clone());
            }
        }
    }

    /// Reads one file from its text.
    pub fn read(&mut self, name: &str, text: &str) -> Result<(), String> {
        if name.ends_with(TILESET_END) {
            let set = Tileset::from_ron(text)?;
            self.sets.insert(name.into(), Arc::new(set));
        } else {
            let map = TileMap::from_ron(text)?;
            self.maps.insert(name.into(), Arc::new(map));
        }
        Ok(())
    }

    /// What is in a file, as text.
    pub fn text(&self, name: &str) -> Option<String> {
        let map = self.maps.get(name).map(|map| map.to_ron());
        map.or_else(|| self.sets.get(name).map(|set| set.to_ron()))
    }

    /// The files that are different from `saved`, as text.
    pub fn changed(&self, saved: &Self) -> BTreeMap<String, String> {
        let names = self.changed_names(saved).into_iter();
        names
            .filter_map(|name| Some((name.clone(), self.text(&name)?)))
            .collect()
    }

    fn changed_names(&self, saved: &Self) -> Vec<String> {
        let maps = self.maps.iter().filter(|(name, map)| {
            let known = saved.maps.get(*name);
            !known.is_some_and(|known| Arc::ptr_eq(known, map) || known == *map)
        });
        let sets = self.sets.iter().filter(|(name, set)| {
            let known = saved.sets.get(*name);
            !known.is_some_and(|known| Arc::ptr_eq(known, set) || known == *set)
        });
        let maps = maps.map(|(name, _)| name.clone());
        maps.chain(sets.map(|(name, _)| name.clone())).collect()
    }
}

impl Workspace {
    /// Writes what changed. `text` is the scene or the prefab, because a map
    /// that was made and taken away again needs no file.
    pub(crate) fn write_levels(&self, text: &str) -> Result<Vec<String>, String> {
        let mut written = Vec::new();
        let levels = &self.document.levels;
        let mut names = levels.changed_names(self.saved_levels());
        // One whose file was taken away while it is in use.
        let maps = levels.maps.keys();
        names.extend(maps.filter(|n| !self.project.path(n).exists()).cloned());
        for name in names {
            let is_new = !self.project.path(&name).exists();
            let is_map = levels.maps.contains_key(&name);
            if written.contains(&name) || is_new && is_map && !text.contains(name.as_str()) {
                continue;
            }
            if let Some(text) = levels.text(&name) {
                self.project.write(&name, &text)?;
                written.push(name);
            }
        }
        Ok(written)
    }

    /// Looks at a file that is new or that another program changed. What was
    /// changed here and not saved yet counts more.
    pub(crate) fn read_level(&mut self, kind: AssetKind, name: &str) {
        let text = match std::fs::read_to_string(self.project.path(name)) {
            Ok(text) => text,
            Err(error) => return log::error!("{name}: {error}"),
        };
        let saved = self.saved_levels();
        if saved.text(name).is_some_and(|saved| saved == text) {
            return;
        }
        let is_open = match kind {
            AssetKind::Tileset => {
                let (own, saved) = (self.document.levels.sets.get(name), saved.sets.get(name));
                own.is_some() && own != saved
            }
            _ => {
                let (own, saved) = (self.document.levels.maps.get(name), saved.maps.get(name));
                own.is_some() && own != saved
            }
        };
        if is_open {
            log::warn!("{name} was changed by another program, but it has unsaved changes here");
            return;
        }
        let mut read = Levels::default();
        if let Err(error) = read.read(name, &text) {
            log::error!("{name}: {error}");
            self.say(format!("{name} has a mistake, see the console"));
            return;
        }
        self.everywhere(|document| document.levels.take(name, &read));
    }

    // ------------------------------------------------------------------- objects

    /// All objects with a map of tiles, and its name.
    pub fn tilemaps(&self) -> Vec<(Id, String)> {
        let ids = self.document.ids().iter().copied();
        ids.filter_map(|id| Some((id, self.asset_of(id, "Tilemap", "map")?)))
            .collect()
    }

    /// The name that a field of a component has.
    pub fn asset_of(&self, id: Id, component: &str, wanted: &str) -> Option<String> {
        let text = self.document.get(id)?.components.get(component)?;
        let (value, _) = self.registry().open(component, text).ok()?;
        let Value::Struct(_, fields) = value else {
            return None;
        };
        fields.into_iter().find_map(|(name, value)| match value {
            Value::Text(text) if name == wanted => Some(text),
            _ => None,
        })
    }

    /// The object that is painted on: a selected one, or the first one.
    pub fn painted_tilemap(&self) -> Option<(Id, String)> {
        let all = self.tilemaps();
        let chosen = self.selection.iter().rev();
        let chosen = chosen.filter_map(|id| all.iter().find(|(own, _)| own == id));
        chosen.chain(&all).next().cloned()
    }

    /// Puts the tiles that come with the editor into the project.
    pub fn add_meadow(&mut self) -> String {
        if !self.document.levels.sets.contains_key(MEADOW) {
            for (name, bytes) in meadow_files() {
                if self.project.path(name).exists() {
                    continue;
                }
                if let Err(error) = self.project.write(name, bytes) {
                    log::error!("{error}");
                    self.say("Could not write the tiles, see the console");
                }
            }
            self.refresh();
        }
        MEADOW.into()
    }

    /// A new map in the project, and its name.
    pub fn new_map(&mut self, name: &str, set: &str) -> String {
        let file = self.free_name("levels", &safe_name(name, "level"), TILEMAP_END);
        let map = Arc::new(first_map(set));
        self.document.levels.maps.insert(file.clone(), map);
        file
    }

    /// Adds an object with a new map, and starts to paint on it.
    pub fn make_tilemap(&mut self, parent: Option<Id>, set: Option<&str>) -> Id {
        let set = match set {
            Some(set) => set.to_string(),
            None => self.add_meadow(),
        };
        let file = self.new_map("level", &set);
        let mut node = Node {
            name: "Tilemap".into(),
            parent,
            ..Default::default()
        };
        let registry = self.registry();
        let text = format!("(map: {file:?})");
        let text = RawValue::from_ron(&text).map_err(|error| error.to_string());
        let text = text.and_then(|text| registry.open("Tilemap", text));
        match text.and_then(|(value, _)| registry.close("Tilemap", &value)) {
            Ok(text) => {
                node.components.insert("Tilemap".into(), text);
            }
            Err(error) => log::error!("`Tilemap`: {error}"),
        }
        node.set_transform(&Transform::default());
        let id = self.document.add(node);
        self.select(id, false);
        if self.camera.two_d {
            self.tool = Tool::Shape;
            self.show = Some(Tab::Scene);
        }
        self.choose_first_tile(&set);
        id
    }

    /// The name of a map that this object can change. An object without one of
    /// its own gets a new one.
    pub fn own_tilemap(&mut self, id: Id) -> Option<String> {
        let name = self.asset_of(id, "Tilemap", "map")?;
        if self.document.levels.maps.contains_key(&name) {
            return Some(name);
        }
        let label = self.document.get(id)?.name.clone();
        let set = self.add_meadow();
        let own = self.new_map(&label, &set);
        self.set_name(id, "Tilemap", "map", &own);
        Some(own)
    }

    /// Changes the map of an object.
    pub fn edit_map<R>(&mut self, id: Id, work: impl FnOnce(&mut TileMap) -> R) -> Option<R> {
        let name = self.own_tilemap(id)?;
        let map = self.document.levels.maps.get_mut(&name)?;
        Some(work(Arc::make_mut(map)))
    }

    /// How large the tiles of a map are.
    pub fn tile_size(&self, map: &TileMap) -> Vec2 {
        let set = self.document.levels.sets.get(&map.tileset);
        let aspect = set.map_or(1.0, |set| set.aspect());
        Vec2::new(map.size, map.size * aspect)
    }

    // ------------------------------------------------------------------ tilesets

    /// Makes a tileset of an image, and opens it.
    pub fn new_tileset(&mut self, image: &str) -> String {
        let images = self.live.app.world.resource::<Assets<Image>>();
        let size = images.find(image).and_then(|image| images.get(image));
        let (width, height) = size.map_or((0, 0), |image| (image.width, image.height));
        let set = Tileset {
            image: image.into(),
            tile: guess_tile(width, height),
            ..Default::default()
        };
        let name = self.free_name(
            "tiles",
            &safe_name(&file_label(image), "tiles"),
            TILESET_END,
        );
        let sets = &mut self.document.levels.sets;
        sets.insert(name.clone(), Arc::new(set));
        self.open_tileset(&name);
        name
    }

    pub fn open_tileset(&mut self, name: &str) {
        self.dialog = Some(Dialog::Tileset(SetWindow::new(name)));
    }

    /// Changes a tileset, unless the result could not be used.
    pub fn edit_set(&mut self, name: &str, work: impl FnOnce(&mut Tileset)) -> Result<(), String> {
        let known = self.document.levels.sets.get_mut(name);
        let known = known.ok_or_else(|| format!("there is no tileset {name}"))?;
        let mut set = (**known).clone();
        work(&mut set);
        set.check()?;
        if set != **known {
            *known = Arc::new(set);
        }
        Ok(())
    }

    /// Gives a tile another name, also in every map that has it.
    pub fn rename_tile(&mut self, set: &str, from: &str, to: &str) -> Result<(), String> {
        self.edit_set(set, |set| {
            for tile in &mut set.tiles {
                if tile.name == from {
                    tile.name = to.into();
                }
                for other in &mut tile.joins_with {
                    if other == from {
                        *other = to.into();
                    }
                }
            }
        })?;
        for map in self.document.levels.maps.values_mut() {
            if map.tileset == set && map.names().iter().any(|name| name == from) {
                Arc::make_mut(map).rename(from, to);
            }
        }
        if self.tiles.tile == from {
            self.tiles.tile = to.into();
        }
        Ok(())
    }

    fn choose_first_tile(&mut self, set: &str) {
        let Some(set) = self.document.levels.sets.get(set) else {
            return;
        };
        if set.info(&self.tiles.tile).is_none() {
            let first = set.tiles.first().map(|tile| tile.name.clone());
            self.tiles.tile = first.unwrap_or_else(|| "0,0".into());
        }
    }
}

/// Something behind figures, what they stand on, and something in front.
pub(crate) fn first_map(set: &str) -> TileMap {
    let mut map = TileMap::new(set, 1.0);
    map.layers = vec![
        Layer::new("Behind", -STEP).only_picture(),
        Layer::new("Ground", 0.0),
        Layer::new("In front", FRONT).only_picture(),
    ];
    map
}

/// The largest usual size that divides an image into a good number of tiles.
fn guess_tile(width: u32, height: u32) -> (u32, u32) {
    let sizes = [128, 64, 48, 32, 24, 16, 8];
    let fits = |size: &u32| {
        let (wide, high) = (width / size, height / size);
        width.is_multiple_of(*size) && height.is_multiple_of(*size) && wide * high >= 12
    };
    let size = sizes.into_iter().find(fits).unwrap_or(32);
    (size, size)
}

// ------------------------------------------------------------------- painting

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Pencil,
    Rectangle,
    Fill,
    Eraser,
    Pick,
}

impl Way {
    pub const ALL: [Self; 5] = [
        Self::Pencil,
        Self::Rectangle,
        Self::Fill,
        Self::Eraser,
        Self::Pick,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Pencil => "pencil",
            Self::Rectangle => "rectangle",
            Self::Fill => "fill",
            Self::Eraser => "eraser",
            Self::Pick => "pick",
        }
    }
}

struct Held {
    way: Way,
    erases: bool,
    from: IVec2,
    last: IVec2,
}

/// What is chosen for painting.
pub struct TilePaint {
    pub way: Way,
    /// What the pick goes back to.
    before: Way,
    /// Of the pencil and the eraser, in tiles.
    pub wide: i32,
    pub tile: String,
    pub turn: Turn,
    /// The name of a layer.
    pub layer: String,
    /// Shows which tiles hold figures up.
    pub solids: bool,
    stroke: Option<Held>,
    pictures: Option<Pictures>,
}

impl Default for TilePaint {
    fn default() -> Self {
        Self {
            way: Way::Pencil,
            before: Way::Pencil,
            wide: 1,
            tile: String::new(),
            turn: Turn::default(),
            layer: "Ground".into(),
            solids: false,
            stroke: None,
            pictures: None,
        }
    }
}

impl TilePaint {
    pub fn let_go(&mut self) {
        self.stroke = None;
    }

    pub fn choose(&mut self, way: Way) {
        if way == Way::Pick && self.way != Way::Pick {
            self.before = self.way;
        }
        self.way = way;
    }

    /// The layer that is painted on.
    pub fn layer_of(&self, map: &TileMap) -> Option<usize> {
        map.layer(&self.layer).or_else(|| map.main_layer())
    }

    /// The square that a wide pencil covers.
    fn square(&self, at: IVec2) -> (IVec2, IVec2) {
        let low = at - IVec2::splat((self.wide - 1) / 2);
        (low, low + self.wide - 1)
    }
}

/// All places on a straight way from one to the other.
pub fn line(from: IVec2, to: IVec2) -> impl Iterator<Item = IVec2> {
    let way = to - from;
    let steps = way.abs().max_element().max(1);
    (0..=steps).map(move |step| {
        let part = step as f32 / steps as f32;
        (from.as_vec2() + way.as_vec2() * part).round().as_ivec2()
    })
}

/// What the mouse and the keys say.
struct Hand {
    pointer: Option<Pos2>,
    held: bool,
    erases: bool,
    picks: bool,
    escape: bool,
}

impl Workspace {
    /// Paints with the mouse in the scene view. Says whether the mouse belongs
    /// to it.
    pub fn paint_tiles(&mut self, ui: &Ui, view: &Response, screen: &Screen, busy: bool) -> bool {
        let hand = ui.input(|input| Hand {
            pointer: input.pointer.latest_pos(),
            held: input.pointer.primary_down() && !busy && view.is_pointer_button_down_on(),
            erases: input.modifiers.command,
            picks: input.modifiers.alt,
            escape: input.key_pressed(Key::Escape),
        });
        let Some((id, name)) = self.painted_tilemap() else {
            self.tiles.stroke = None;
            return true;
        };
        let empty = Arc::new(TileMap::default());
        let known = self.document.levels.maps.get(&name).cloned();
        let map = known.unwrap_or(empty);
        self.choose_first_tile(&map.tileset);
        self.pictures_of(ui.ctx(), &map.tileset);
        let plane = Plane {
            matrix: self.document.world_matrix(id),
            size: self.tile_size(&map),
            z: self
                .tiles
                .layer_of(&map)
                .map_or(0.0, |index| map.layers[index].z),
        };
        if self.grid {
            plane.draw_grid(ui, screen);
        }
        if self.tiles.solids {
            self.draw_solids(ui, screen, &plane, &map);
        }
        let over = view.hovered() || hand.held;
        let at = hand
            .pointer
            .filter(|_| over && !busy)
            .and_then(|at| plane.cell_at(screen, at));
        if hand.escape {
            self.tiles.stroke = None;
        }
        // A quick click is over before it can be held.
        let clicked = view.clicked() && self.tiles.stroke.is_none() && !hand.escape;
        if let Some(at) = at.filter(|_| hand.held || clicked) {
            self.paint_at(id, &hand, at);
            ui.ctx().request_repaint();
        }
        if !hand.held {
            if let Some(stroke) = self.tiles.stroke.take() {
                if stroke.way == Way::Rectangle {
                    self.fill_tiles(id, stroke.from, stroke.last, stroke.erases);
                }
            }
        }
        if let Some(at) = at {
            self.draw_hand(ui, screen, &plane, &hand, at);
        }
        true
    }

    /// The button went down here, or the mouse moved while it is held.
    fn paint_at(&mut self, id: Id, hand: &Hand, at: IVec2) {
        let Some(stroke) = &mut self.tiles.stroke else {
            let way = if hand.picks {
                Way::Pick
            } else {
                self.tiles.way
            };
            if way != Way::Pick && !self.can_paint(id) {
                return;
            }
            let erases = hand.erases || way == Way::Eraser;
            self.tiles.stroke = Some(Held {
                way,
                erases,
                from: at,
                last: at,
            });
            match way {
                Way::Pencil | Way::Eraser => self.draw_tiles(id, at, at, erases),
                Way::Fill => self.fill_same(id, at, erases),
                Way::Pick => self.pick_tile(id, at),
                Way::Rectangle => {}
            }
            return;
        };
        let last = std::mem::replace(&mut stroke.last, at);
        let (way, erases) = (stroke.way, stroke.erases);
        if last == at {
            return;
        }
        match way {
            Way::Pencil | Way::Eraser => self.draw_tiles(id, last, at, erases),
            Way::Pick => self.pick_tile(id, at),
            Way::Rectangle | Way::Fill => {}
        }
    }

    /// Whether the layer can be seen. Says why nothing happens otherwise.
    fn can_paint(&mut self, id: Id) -> bool {
        let map = self.asset_of(id, "Tilemap", "map");
        let map = map.and_then(|name| self.document.levels.maps.get(&name));
        let layer = map.and_then(|map| Some(&map.layers[self.tiles.layer_of(map)?]));
        let hidden = layer.filter(|layer| !layer.shown);
        if let Some(layer) = hidden {
            let words = format!("The layer {} is hidden. Show it to paint on it", layer.name);
            self.say(words);
            return false;
        }
        true
    }

    /// The cell to paint with, or nothing for the eraser.
    fn paint(map: &mut TileMap, paint: (&str, Turn), erases: bool) -> Option<Cell> {
        match erases {
            true => Some(Cell::EMPTY),
            false => map.cell(paint.0, paint.1).ok(),
        }
    }

    fn draw_tiles(&mut self, id: Id, from: IVec2, to: IVec2, erases: bool) {
        let (tile, turn) = (self.tiles.tile.clone(), self.tiles.turn);
        let squares: Vec<_> = line(from, to).map(|at| self.tiles.square(at)).collect();
        let layer = self.tiles.layer.clone();
        self.edit_map(id, |map| {
            let layer = map.layer(&layer).or_else(|| map.main_layer());
            let cell = Self::paint(map, (&tile, turn), erases);
            if let (Some(layer), Some(cell)) = (layer, cell) {
                for (low, high) in squares {
                    map.fill(layer, low, high, cell);
                }
            }
        });
    }

    fn fill_tiles(&mut self, id: Id, from: IVec2, to: IVec2, erases: bool) {
        let area = (to - from).abs() + 1;
        if area.x as i64 * area.y as i64 > real_tiles::MOST_AT_ONCE as i64 {
            self.say("This is too large to fill it at once");
            return;
        }
        let (tile, turn) = (self.tiles.tile.clone(), self.tiles.turn);
        let layer = self.tiles.layer.clone();
        self.edit_map(id, |map| {
            let layer = map.layer(&layer).or_else(|| map.main_layer());
            let cell = Self::paint(map, (&tile, turn), erases);
            if let (Some(layer), Some(cell)) = (layer, cell) {
                map.fill(layer, from, to, cell);
            }
        });
    }

    /// Fills everything that hangs together and is the same.
    fn fill_same(&mut self, id: Id, at: IVec2, erases: bool) {
        let (tile, turn) = (self.tiles.tile.clone(), self.tiles.turn);
        let layer = self.tiles.layer.clone();
        let done = self.edit_map(id, |map| {
            let layer = map.layer(&layer).or_else(|| map.main_layer())?;
            let places = map.same_around(layer, at)?;
            let cell = Self::paint(map, (&tile, turn), erases)?;
            for at in places {
                map.layers[layer].set(at, cell);
            }
            Some(())
        });
        if done.flatten().is_none() {
            self.say("Nothing closes this place off. Fill works on tiles and inside of walls");
        }
    }

    /// Chooses the tile in front at a place, together with its layer.
    fn pick_tile(&mut self, id: Id, at: IVec2) {
        let name = self.asset_of(id, "Tilemap", "map");
        let Some(map) = name.and_then(|name| self.document.levels.maps.get(&name)) else {
            return;
        };
        let layers = map.layers.iter().filter(|layer| layer.shown);
        let found = layers.filter(|layer| !layer.get(at).is_empty());
        let Some(layer) = found.max_by(|a, b| a.z.total_cmp(&b.z)) else {
            return;
        };
        let cell = layer.get(at);
        let tile = map.name_of(cell).unwrap_or_default().to_string();
        (self.tiles.layer, self.tiles.turn) = (layer.name.clone(), cell.turn());
        self.tiles.tile = tile;
        if self.tiles.way == Way::Pick {
            self.tiles.way = match self.tiles.before {
                Way::Eraser => Way::Pencil,
                before => before,
            };
        }
    }

    /// Keys that only work while tiles are painted.
    pub fn tile_keys(&mut self, key: impl Fn(Key) -> bool) {
        let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
        for (number, way) in keys.into_iter().zip(Way::ALL) {
            if key(number) {
                self.tiles.choose(way);
            }
        }
        let paint = &mut self.tiles;
        for (step, more) in [(Key::OpenBracket, -1), (Key::CloseBracket, 1)] {
            if key(step) {
                paint.wide = (paint.wide + more).clamp(1, WIDEST);
            }
        }
        if key(Key::X) {
            paint.turn = paint.turn.mirror();
        }
        if key(Key::C) {
            paint.turn = paint.turn.right();
        }
    }

    // ------------------------------------------------------------------ pictures

    /// Gets the pictures of a tileset ready, if it has some.
    fn pictures_of(&mut self, context: &egui::Context, name: &str) -> Option<&Pictures> {
        let set = self.document.levels.sets.get(name)?.clone();
        let images = self.live.app.world.resource::<Assets<Image>>();
        let handle = images.find(&set.image);
        let version = handle.and_then(|image| images.version(image));
        let known = self.tiles.pictures.as_ref();
        let fresh = known.is_some_and(|k| Arc::ptr_eq(&k.set, &set) && k.version == version);
        if !fresh {
            let image = handle.and_then(|image| images.get(image));
            let image = image.filter(|image| !image.is_empty());
            // Only settings of tiles changed, so the texture stays.
            let old = self.tiles.pictures.take().filter(|old| {
                (&old.set.image, old.set.tile) == (&set.image, set.tile) && old.version == version
            });
            self.tiles.pictures = image.map(|image| {
                Pictures::new(context, set, version, image, old.map(|old| old.texture))
            });
        }
        self.tiles.pictures.as_ref()
    }

    /// The map and the layer that a click would paint on.
    fn painted_layer(&self) -> Option<(&TileMap, usize)> {
        let (_, name) = self.painted_tilemap()?;
        let map = self.document.levels.maps.get(&name)?;
        Some((map, self.tiles.layer_of(map)?))
    }

    /// Shows what a click would do.
    fn draw_hand(&self, ui: &Ui, screen: &Screen, plane: &Plane, hand: &Hand, at: IVec2) {
        let stroke = self.tiles.stroke.as_ref();
        let way = match stroke {
            Some(stroke) => stroke.way,
            None if hand.picks => Way::Pick,
            None => self.tiles.way,
        };
        let erases = stroke.map_or(hand.erases || way == Way::Eraser, |stroke| stroke.erases);
        let (low, high) = match (way, stroke) {
            (Way::Rectangle, Some(stroke)) => (stroke.from.min(at), stroke.from.max(at)),
            (Way::Pencil | Way::Eraser, _) => self.tiles.square(at),
            _ => (at, at),
        };
        let painter = ui.painter_at(screen.rect);
        let color = match (way, erases) {
            (Way::Pick, _) => YELLOW,
            (_, true) => ERROR,
            _ => Color32::WHITE,
        };
        let area = high - low + 1;
        let paints = way != Way::Pick && !erases;
        let few = area.x as i64 * area.y as i64 <= 2500;
        if let Some(pictures) = self.tiles.pictures.as_ref().filter(|_| paints && few) {
            let info = pictures.set.info(&self.tiles.tile);
            if let Some(info) = info {
                let layer = self.painted_layer();
                let goes_on = |at: IVec2| {
                    let inside = at.cmpge(low).all() && at.cmple(high).all();
                    inside
                        || layer.is_some_and(|(map, layer)| {
                            let name = map.name_of(map.layers[layer].get(at));
                            name.is_some_and(|name| info.joins_to(name))
                        })
                };
                let mut mesh = egui::Mesh::with_texture(pictures.texture.id());
                for y in low.y..=high.y {
                    for x in low.x..=high.x {
                        let corners = plane.corners(screen, IVec2::new(x, y), IVec2::new(x, y));
                        if let Some(corners) = corners {
                            let bits = AROUND.iter().enumerate();
                            let around = bits
                                .filter(|(_, step)| goes_on(IVec2::new(x, y) + **step))
                                .fold(0, |all, (bit, _)| all | 1 << bit);
                            let parts = match self.tiles.turn == Turn::default() {
                                true => real_tiles::parts(info.joins, around),
                                false => real_tiles::parts(info.joins, 0),
                            };
                            if parts.iter().all(|part| *part == parts[0]) {
                                let cell = (info.at.0 + parts[0].0, info.at.1 + parts[0].1);
                                let uv = pictures.uv(cell);
                                add_tile(&mut mesh, corners, uv, self.tiles.turn);
                                continue;
                            }
                            for (index, part) in parts.iter().enumerate() {
                                let right = (index % 2) as f32 * 0.5;
                                let up = 0.5 - (index / 2) as f32 * 0.5;
                                let uv = pictures.uv((info.at.0 + part.0, info.at.1 + part.1));
                                let left = uv.left() + uv.width() * right;
                                let top = uv.top() + uv.height() * (0.5 - up);
                                let uv = Rect::from_min_size(pos2(left, top), uv.size() * 0.5);
                                let place = |x: f32, y: f32| {
                                    let below = corners[0].lerp(corners[1], x);
                                    below.lerp(corners[3].lerp(corners[2], x), y)
                                };
                                let quarter = [
                                    place(right, up),
                                    place(right + 0.5, up),
                                    place(right + 0.5, up + 0.5),
                                    place(right, up + 0.5),
                                ];
                                add_tile(&mut mesh, quarter, uv, self.tiles.turn);
                            }
                        }
                    }
                }
                painter.add(mesh);
            }
        }
        if let Some([a, b, c, d]) = plane.corners(screen, low, high) {
            let fill = match paints {
                true => Color32::TRANSPARENT,
                false => color.gamma_multiply(0.22),
            };
            let shade = Stroke::new(4.0, Color32::from_black_alpha(130));
            painter.add(egui::Shape::closed_line(vec![a, b, c, d], shade));
            let line = Stroke::new(2.0, color);
            painter.add(egui::Shape::convex_polygon(vec![a, b, c, d], fill, line));
        }
        if way == Way::Rectangle && stroke.is_some() {
            let words = format!("{} × {}", area.x, area.y);
            let place = hand.pointer.unwrap_or_default() + vec2(16.0, 14.0);
            let words = painter.layout_no_wrap(words, medium(SMALL), Color32::WHITE);
            let ground = Rect::from_min_size(place, words.size()).expand2(vec2(7.0, 4.0));
            painter.rect_filled(ground, CORNER, Color32::from_black_alpha(190));
            painter.galley(place, words, Color32::WHITE);
        }
    }

    /// Draws a line around everything that holds figures up.
    fn draw_solids(&self, ui: &Ui, screen: &Screen, plane: &Plane, map: &TileMap) {
        let Some(set) = self.document.levels.sets.get(&map.tileset) else {
            return;
        };
        let (Some((low, high)), Some(bounds)) = (plane.visible(screen), map.bounds()) else {
            return;
        };
        let (low, high) = (low.max(bounds.0), high.min(bounds.1));
        let area = (high - low + 1).max(IVec2::ZERO);
        if area.x as i64 * area.y as i64 > 40_000 {
            // From so far away, nobody could tell the lines apart.
            return;
        }
        let kinds: Vec<_> = map
            .names()
            .iter()
            .map(|name| set.info(name).map(|info| info.solid))
            .collect();
        let painter = ui.painter_at(screen.rect);
        let line = Stroke::new(2.0, GOOD);
        for layer in map.layers.iter().filter(|layer| layer.solid) {
            let solid = |at: IVec2| {
                let cell = layer.get(at);
                let kind = cell.kind().and_then(|kind| *kinds.get(kind)?);
                (kind.unwrap_or_default(), cell.turn())
            };
            let full = |at: IVec2| solid(at).0 == real_tiles::Solid::Full;
            for y in low.y..=high.y {
                for x in low.x..=high.x {
                    let at = IVec2::new(x, y);
                    let place =
                        |x: f32, y: f32| plane.project(screen, at.as_vec2() + Vec2::new(x, y));
                    let draw = |from: (f32, f32), to: (f32, f32)| {
                        if let (Some(a), Some(b)) = (place(from.0, from.1), place(to.0, to.1)) {
                            painter.line_segment([a, b], line);
                        }
                    };
                    match solid(at) {
                        (real_tiles::Solid::No, _) => {}
                        (real_tiles::Solid::Full, _) => {
                            for (way, from, to) in [
                                (IVec2::Y, (0.0, 1.0), (1.0, 1.0)),
                                (IVec2::NEG_Y, (0.0, 0.0), (1.0, 0.0)),
                                (IVec2::X, (1.0, 0.0), (1.0, 1.0)),
                                (IVec2::NEG_X, (0.0, 0.0), (0.0, 1.0)),
                            ] {
                                if !full(at + way) {
                                    draw(from, to);
                                }
                            }
                        }
                        (real_tiles::Solid::OneWay, _) => draw((0.0, 1.0), (1.0, 1.0)),
                        (real_tiles::Solid::Slope(left, right), turn) => {
                            draw(turn.place((0.0, left)), turn.place((1.0, right)));
                        }
                    }
                }
            }
        }
    }
}

/// Where the tiles of a layer are in the world.
struct Plane {
    matrix: Mat4,
    size: Vec2,
    z: f32,
}

impl Plane {
    fn cell_at(&self, screen: &Screen, at: Pos2) -> Option<IVec2> {
        let ray = screen.ray(at);
        let middle = self.matrix.transform_point3(Vec3::Z * self.z);
        let normal = self.matrix.transform_vector3(Vec3::Z).normalize_or_zero();
        let place = ray.plane(middle, normal)?;
        let own = self.matrix.inverse().transform_point3(place).truncate() / self.size;
        let far = Vec2::splat(real_tiles::REACH as f32);
        (own.is_finite() && own.abs().cmple(far).all()).then(|| own.floor().as_ivec2())
    }

    /// `at` is in tiles.
    fn project(&self, screen: &Screen, at: Vec2) -> Option<Pos2> {
        let own = (at * self.size).extend(self.z);
        screen.project(self.matrix.transform_point3(own))
    }

    /// The corners around two places and all between them, from the left lower
    /// one on, counterclockwise.
    fn corners(&self, screen: &Screen, low: IVec2, high: IVec2) -> Option<[Pos2; 4]> {
        let (low, high) = (low.as_vec2(), (high + 1).as_vec2());
        let at = |x: f32, y: f32| self.project(screen, Vec2::new(x, y));
        Some([
            at(low.x, low.y)?,
            at(high.x, low.y)?,
            at(high.x, high.y)?,
            at(low.x, high.y)?,
        ])
    }

    /// The lowest and the highest place that is on screen.
    fn visible(&self, screen: &Screen) -> Option<(IVec2, IVec2)> {
        let rect = screen.rect;
        let corners = [
            rect.left_top(),
            rect.right_top(),
            rect.left_bottom(),
            rect.right_bottom(),
        ];
        let mut cells = corners.into_iter().map(|at| self.cell_at(screen, at));
        let first = cells.next()??;
        cells.try_fold((first, first), |(low, high), at| {
            let at = at?;
            Some((low.min(at), high.max(at)))
        })
    }

    fn draw_grid(&self, ui: &Ui, screen: &Screen) {
        let Some((low, high)) = self.visible(screen) else {
            return;
        };
        let (Some(a), Some(b)) = (
            self.project(screen, low.as_vec2()),
            self.project(screen, low.as_vec2() + Vec2::X),
        ) else {
            return;
        };
        // From far away, only every tenth line.
        let mut step = 1;
        while a.distance(b) * (step as f32) < 7.0 && step < 100_000 {
            step *= 10;
        }
        let painter = ui.painter_at(screen.rect);
        let line = |along: f32| match along as i32 {
            0 => Stroke::new(1.5, Color32::from_rgba_unmultiplied(120, 190, 255, 150)),
            index if index % (step * 10) == 0 => Stroke::new(1.0, Color32::from_white_alpha(70)),
            _ => Stroke::new(1.0, Color32::from_white_alpha(28)),
        };
        let (from, to) = (low.as_vec2(), (high + 1).as_vec2());
        for x in (low.x.div_euclid(step)..=(high.x + 1).div_euclid(step)).map(|x| (x * step) as f32)
        {
            let ends = [Vec2::new(x, from.y), Vec2::new(x, to.y)];
            if let [Some(a), Some(b)] = ends.map(|at| self.project(screen, at)) {
                painter.line_segment([a, b], line(x));
            }
        }
        for y in (low.y.div_euclid(step)..=(high.y + 1).div_euclid(step)).map(|y| (y * step) as f32)
        {
            let ends = [Vec2::new(from.x, y), Vec2::new(to.x, y)];
            if let [Some(a), Some(b)] = ends.map(|at| self.project(screen, at)) {
                painter.line_segment([a, b], line(y));
            }
        }
    }
}

/// Adds a picture between four corners, the left lower one first.
fn add_tile(mesh: &mut egui::Mesh, corners: [Pos2; 4], uv: Rect, turn: Turn) {
    let start = mesh.vertices.len() as u32;
    let across = |x: f32, y: f32| {
        let below = corners[0].lerp(corners[1], x);
        let above = corners[3].lerp(corners[2], x);
        below.lerp(above, y)
    };
    for (x, y) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
        let to = turn.place((x, y));
        mesh.vertices.push(egui::epaint::Vertex {
            pos: across(to.0, to.1),
            uv: pos2(
                egui::lerp(uv.x_range(), x),
                egui::lerp(uv.bottom()..=uv.top(), y),
            ),
            color: Color32::from_white_alpha(190),
        });
    }
    for corner in [0, 1, 2, 0, 2, 3] {
        mesh.indices.push(start + corner);
    }
}

/// The image of a tileset, as the interface shows it.
pub struct Pictures {
    set: Arc<Tileset>,
    version: Option<u64>,
    texture: TextureHandle,
    /// Of the image.
    size: (u32, u32),
    /// How many columns and rows it has.
    grid: (u32, u32),
    /// Cells with something in them that belong to no tile with a name.
    plain: Vec<(u32, u32)>,
}

impl Pictures {
    fn new(
        context: &egui::Context,
        set: Arc<Tileset>,
        version: Option<u64>,
        image: &Image,
        known: Option<TextureHandle>,
    ) -> Self {
        let texture = known.unwrap_or_else(|| {
            // Tiles are shown small, and would flicker if they stayed large.
            let part = (set.tile.0.max(set.tile.1) / 64).max(1);
            let options = match set.tile.0.max(set.tile.1) <= 40 {
                true => egui::TextureOptions::NEAREST,
                false => egui::TextureOptions::LINEAR,
            };
            let name = format!("tiles {}", set.image);
            context.load_texture(name, smaller(image, part), options)
        });
        let grid = set.grid(image.width, image.height);
        let cells =
            (0..grid.1.min(256)).flat_map(|row| (0..grid.0.min(256)).map(move |c| (c, row)));
        let plain = cells
            .filter(|cell| set.tile_at(*cell).is_none() && !is_clear(image, &set, *cell))
            .collect();
        Self {
            size: (image.width, image.height),
            set,
            version,
            texture,
            grid,
            plain,
        }
    }

    /// Where a cell is in the texture, a little smaller, so that nothing of its
    /// neighbors shows.
    fn uv(&self, cell: (u32, u32)) -> Rect {
        let (x, y) = self.set.pixel(cell);
        let (wide, high) = (self.size.0.max(1) as f32, self.size.1.max(1) as f32);
        let [shown, _] = self.texture.resolution();
        let edge = 0.5 * wide / shown.max(1) as f32;
        let low = pos2((x as f32 + edge) / wide, (y as f32 + edge) / high);
        let (x, y) = (x + self.set.tile.0, y + self.set.tile.1);
        let high = pos2((x as f32 - edge) / wide, (y as f32 - edge) / high);
        Rect::from_min_max(low, high)
    }
}

fn is_clear(image: &Image, set: &Tileset, cell: (u32, u32)) -> bool {
    let (left, top) = set.pixel(cell);
    (top..(top + set.tile.1).min(image.height)).all(|y| {
        let row = left..(left + set.tile.0).min(image.width);
        row.into_iter()
            .all(|x| image.rgba[((y * image.width + x) * 4 + 3) as usize] < 8)
    })
}

/// The image with every side `part` times smaller.
fn smaller(image: &Image, part: u32) -> ColorImage {
    let (width, height) = (
        image.width.div_ceil(part).max(1),
        image.height.div_ceil(part).max(1),
    );
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        for x in 0..width {
            let (mut sum, mut count) = ([0u32; 4], 0);
            for y in y * part..((y + 1) * part).min(image.height) {
                for x in x * part..((x + 1) * part).min(image.width) {
                    let at = ((y * image.width + x) * 4) as usize;
                    let [r, g, b, a] = [0, 1, 2, 3].map(|part| image.rgba[at + part]);
                    let pixel = Color32::from_rgba_unmultiplied(r, g, b, a).to_array();
                    for (sum, value) in sum.iter_mut().zip(pixel) {
                        *sum += value as u32;
                    }
                    count += 1;
                }
            }
            let [r, g, b, a] = sum.map(|sum| (sum / count.max(1)) as u8);
            pixels.push(Color32::from_rgba_premultiplied(r, g, b, a));
        }
    }
    ColorImage::new([width as usize, height as usize], pixels)
}

/// What a tile does, in a few words.
fn about(info: &TileInfo) -> String {
    use real_tiles::{Joins, Solid};
    let mut words = Vec::new();
    words.push(match info.solid {
        Solid::No => "only a picture".to_string(),
        Solid::Full => "solid".into(),
        Solid::OneWay => "one can jump up through it".into(),
        Solid::Slope(..) => "a slope".into(),
    });
    if info.joins != Joins::No {
        words.push("joins its neighbors".into());
    }
    if info.frames > 1 {
        words.push("moves".into());
    }
    if info.variants > 1 {
        words.push(format!("{} looks", info.variants));
    }
    if info.glows {
        words.push("glows".into());
    }
    words.join(", ")
}

impl Workspace {
    /// Where the middle of a tile is in the window, for tests and pictures.
    pub fn tile_on_screen(&self, at: IVec2) -> Option<Pos2> {
        let (id, name) = self.painted_tilemap()?;
        let map = self.document.levels.maps.get(&name)?;
        let plane = Plane {
            matrix: self.document.world_matrix(id),
            size: self.tile_size(map),
            z: 0.0,
        };
        plane.project(&self.camera.screen(self.view_rect), at.as_vec2() + 0.5)
    }
}
