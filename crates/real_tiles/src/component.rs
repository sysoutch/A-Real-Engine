//! Maps as part of a game: what is shown of them, and what changes them.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use bevy_ecs::prelude::*;
use real_engine::glam::{IVec2, Mat4, Vec2, Vec3, Vec4};
use real_engine::prelude::*;
use real_engine::render::Shades2d;
use real_engine::transform::world_matrix;

use crate::looks::{Look, Sheet, AROUND};
use crate::map::{Cell, Layer, TileMap, Turn, SIDE};
use crate::solids::{shades, solids, Solids};
use crate::tileset::{Joins, Solid, Tileset};

/// A level painted with tiles.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(Transform)]
pub struct Tilemap {
    pub map: Handle<TileMap>,
    /// Multiplied with all pictures.
    pub color: Vec4,
    /// Figures can stand on its solid tiles.
    pub solid: bool,
    pub friction: f32,
}

impl Tilemap {
    pub const FRICTION: f32 = 0.7;

    pub fn new(map: Handle<TileMap>) -> Self {
        Self {
            map,
            color: Vec4::ONE,
            solid: true,
            friction: Self::FRICTION,
        }
    }
}

/// One block of one layer, on an object below the one with the [`Tilemap`].
/// Collisions are made from it.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct TilePart {
    /// In tiles, seen from the map.
    pub solids: Arc<Solids>,
    /// How large a tile is in meters.
    pub size: Vec2,
    pub friction: f32,
}

/// All pictures of a tileset in one image, for every map that uses it.
struct Ready {
    sheet: Arc<Sheet>,
    /// Goes up whenever pictures move to other cells.
    layout: u64,
    pictures: Handle<Image>,
    /// What it was made from: the tileset and its images.
    versions: [Option<u64>; 5],
    /// Tiles without a name that some map shows.
    more: BTreeSet<String>,
}

/// The images for the pictures of all tilesets.
#[derive(Resource, Default)]
struct Sheets {
    all: HashMap<Handle<Tileset>, Ready>,
    layouts: u64,
}

/// Images for blocks that are free again. [`Assets`] never take one away.
#[derive(Resource, Default)]
struct Spare(Vec<Handle<Image>>);

struct Part {
    entity: Entity,
    cells: Handle<Image>,
}

type Key = (usize, (i32, i32));

/// What a [`Tilemap`] looks like right now.
struct Shown {
    /// As long as nobody changes it, this is the same as the asset.
    map: TileMap,
    /// As it was when the scene started.
    start: TileMap,
    version: Option<u64>,
    settings: Tilemap,
    /// The layout of the sheet that its blocks were made for.
    layout: u64,
    parts: HashMap<Key, Part>,
    changed: BTreeSet<Key>,
    touched: bool,
}

/// Taken out while it is worked on.
#[derive(Component)]
struct State(Option<Box<Shown>>);

/// Every object that has something shown, to clean up after those that go.
#[derive(Resource, Default)]
struct Owners(HashMap<Entity, Vec<(Entity, Handle<Image>)>>);

pub fn plugin(app: &mut App) {
    app.world.init_resource::<Assets<TileMap>>();
    app.world.init_resource::<Assets<Tileset>>();
    app.world.init_resource::<Sheets>();
    app.world.init_resource::<Spare>();
    app.world.init_resource::<Owners>();
    app.add_systems(Stage::PostUpdate, refresh.before(EngineSet::Transforms));
}

/// Brings what is shown in line with the maps. Games do this by themselves,
/// tools call it before they draw. Maps that are switched off are made too, so that
/// nothing stops when they are switched on.
pub fn refresh(world: &mut World) {
    forget_gone(world);
    let mut all = world.query_filtered::<(Entity, &Tilemap), Allow<Disabled>>();
    let mut all: Vec<_> = all.iter(world).map(|(e, t)| (e, *t)).collect();
    all.sort_by_key(|(entity, _)| *entity);
    for (entity, tilemap) in all {
        let Some(mut shown) = take(world, entity, &tilemap) else {
            continue;
        };
        shown.follow(world, &tilemap);
        shown.build(world, entity);
        world.entity_mut(entity).insert(State(Some(shown)));
    }
}

fn all(world: &mut World) -> Vec<(Entity, Tilemap)> {
    let mut all = world.query::<(Entity, &Tilemap)>();
    let mut all: Vec<_> = all.iter(world).map(|(e, t)| (e, *t)).collect();
    all.sort_by_key(|(entity, _)| *entity);
    all
}

fn forget_gone(world: &mut World) {
    let owners: Vec<Entity> = world.resource::<Owners>().0.keys().copied().collect();
    for entity in owners {
        let known = world.get_entity(entity).ok();
        if known.is_some_and(|entity| entity.contains::<Tilemap>()) {
            continue;
        }
        let parts = world.resource_mut::<Owners>().0.remove(&entity);
        for (part, cells) in parts.into_iter().flatten() {
            world.try_despawn(part).ok();
            give_back(world, cells);
        }
        if let Ok(mut entity) = world.get_entity_mut(entity) {
            entity.remove::<State>();
        }
    }
}

fn give_back(world: &mut World, cells: Handle<Image>) {
    let mut images = world.resource_mut::<Assets<Image>>();
    images.set(cells, Image::empty(true));
    world.resource_mut::<Spare>().0.push(cells);
}

fn take(world: &mut World, entity: Entity, tilemap: &Tilemap) -> Option<Box<Shown>> {
    if let Some(mut state) = world.get_mut::<State>(entity) {
        return state.0.take();
    }
    let maps = world.resource::<Assets<TileMap>>();
    let map = maps.get(tilemap.map)?.clone();
    let mut shown = Shown {
        version: maps.version(tilemap.map),
        start: map.clone(),
        map,
        settings: *tilemap,
        layout: 0,
        parts: HashMap::new(),
        changed: BTreeSet::new(),
        touched: false,
    };
    shown.touch_all();
    world.resource_mut::<Owners>().0.insert(entity, Vec::new());
    Some(Box::new(shown))
}

/// The pictures for a tileset, made anew if something about them changed.
fn sheet_for(world: &mut World, map: &TileMap) -> Option<(Arc<Sheet>, u64, Handle<Image>)> {
    let sets = world.resource::<Assets<Tileset>>();
    let handle = sets.find(&map.tileset)?;
    let set = sets.get_shared(handle)?;
    let images = world.resource::<Assets<Image>>();
    let plain = images.find(&set.image);
    let normals_of = |image: Option<Handle<Image>>| world.resource::<NormalImages>().get(image?);
    let pixels = plain.and_then(|plain| world.resource::<PixelImages>().get(plain));
    let sources = [plain, normals_of(plain), pixels, normals_of(pixels)];
    let version = |image: Option<Handle<Image>>| images.version(image?);
    let versions = [
        sets.version(handle),
        version(sources[0]),
        version(sources[1]),
        version(sources[2]),
        version(sources[3]),
    ];
    let used = map.names().iter().filter(|name| {
        crate::tileset::place_of(name).is_some()
            && !set.tiles.iter().any(|tile| tile.name == **name)
    });
    let sheets = world.resource::<Sheets>();
    let known = sheets.all.get(&handle);
    let mut more = known.map(|ready| ready.more.clone()).unwrap_or_default();
    let before = more.len();
    more.extend(used.cloned());
    if let Some(ready) = known {
        if ready.versions == versions && more.len() == before {
            return Some((ready.sheet.clone(), ready.layout, ready.pictures));
        }
    }
    let sheet = Arc::new(Sheet::new(&set, more.iter().map(String::as_str)));
    let size = plain
        .and_then(|plain| images.get(plain))
        .map_or((0, 0), |image| (image.width, image.height));
    let made = sources.map(|source| {
        let image = images.get(source?)?;
        Some((image.is_empty(), image))
    });
    let clear = [0, 0, 0, 0];
    let ahead = [128, 128, 255, 255];
    let made: Vec<Option<Image>> = made
        .into_iter()
        .zip([clear, ahead, clear, ahead])
        .map(|(source, empty)| {
            let (is_empty, source) = source?;
            Some(match is_empty {
                true => Image::empty(source.nearest),
                false => sheet.picture(&set, source, size, empty),
            })
        })
        .collect();
    // Blocks are only made anew if pictures moved to other cells.
    let known = world.resource_mut::<Sheets>().all.remove(&handle);
    let same = known.as_ref().filter(|ready| ready.sheet == sheet);
    let (pictures, layout) = match same {
        Some(ready) => (Some(ready.pictures), ready.layout),
        None => {
            let mut sheets = world.resource_mut::<Sheets>();
            sheets.layouts += 1;
            (known.as_ref().map(|ready| ready.pictures), sheets.layouts)
        }
    };
    let mut made = made.into_iter();
    let mut next = || made.next().flatten();
    let (color, bumps) = (next(), next());
    let (pixel, pixel_bumps) = (next(), next());
    let pictures = put(world, pictures, color.unwrap_or(Image::empty(true)));
    put_normals(world, pictures, bumps);
    let old = world.resource::<PixelImages>().get(pictures);
    match pixel {
        Some(image) => {
            let pixels = put(world, old, image);
            world.resource_mut::<PixelImages>().insert(pictures, pixels);
            put_normals(world, pixels, pixel_bumps);
        }
        None => {
            if let Some(old) = old {
                world
                    .resource_mut::<Assets<Image>>()
                    .set(old, Image::empty(true));
            }
            world.resource_mut::<PixelImages>().remove(pictures);
        }
    }
    let ready = Ready {
        sheet: sheet.clone(),
        layout,
        pictures,
        versions,
        more,
    };
    world.resource_mut::<Sheets>().all.insert(handle, ready);
    Some((sheet, layout, pictures))
}

fn put(world: &mut World, place: Option<Handle<Image>>, image: Image) -> Handle<Image> {
    let mut images = world.resource_mut::<Assets<Image>>();
    let place = match place {
        Some(place) => {
            images.set(place, image);
            place
        }
        None => images.add(image),
    };
    // Flat pictures stay exact, as sprites do. Blocks would also carry colors
    // from one tile into the next.
    world
        .get_resource_or_insert_with(ImageCompression::default)
        .keep_exact(place, true);
    place
}

fn put_normals(world: &mut World, image: Handle<Image>, normals: Option<Image>) {
    let old = world.resource::<NormalImages>().get(image);
    match normals {
        Some(normals) => {
            let normals = put(world, old, normals);
            world.resource_mut::<NormalImages>().insert(image, normals);
        }
        None => world.resource_mut::<NormalImages>().remove(image),
    }
}

/// What every kind of tile in the map looks like, by its number.
fn looks_of(map: &TileMap, sheet: &Sheet) -> Vec<Option<Look>> {
    let names = map.names().iter();
    names.map(|name| sheet.looks.get(name).cloned()).collect()
}

/// The pixels that say which tile is where in a block, and the part of it that
/// has any.
fn picture_of(
    layer: &Layer,
    looks: &[Option<Look>],
    joined: &[Vec<bool>],
    block: IVec2,
) -> (Image, Option<(IVec2, IVec2)>) {
    let mut image = Image {
        width: SIDE as u32,
        height: SIDE as u32,
        rgba: vec![0; (SIDE * SIDE * 4) as usize],
        nearest: true,
    };
    let mut part: Option<(IVec2, IVec2)> = None;
    for index in 0..SIDE * SIDE {
        let at = block * SIDE + IVec2::new(index % SIDE, index / SIDE);
        let cell = layer.get(at);
        let Some(kind) = cell.kind() else { continue };
        let Some(look) = looks.get(kind).and_then(Option::as_ref) else {
            continue;
        };
        let around = match look.info.joins {
            Joins::No => 0,
            _ => (0..8).fold(0, |all, bit| {
                let other = layer.get(at + AROUND[bit]).kind();
                let same = other.is_some_and(|other| joined[kind][other]);
                all | (same as u8) << bit
            }),
        };
        let code = TileBlock::code(
            look.cell(around, at) as u16,
            cell.turn().bits(),
            look.info.glows,
            look.info.frames,
            look.info.speed,
        );
        let pixel = index as usize * 4;
        image.rgba[pixel..pixel + 4].copy_from_slice(&code);
        let (low, high) = part.unwrap_or((at, at));
        part = Some((low.min(at), high.max(at)));
    }
    (image, part)
}

/// What is worked out for a block before anything in the world changes.
struct Made {
    image: Image,
    part: Option<(IVec2, IVec2)>,
    solids: Solids,
    shades: Vec<real_engine::render::Shade2d>,
}

impl Shown {
    fn tile_size(&self, world: &World) -> Vec2 {
        let sets = world.resource::<Assets<Tileset>>();
        let set = sets.find(&self.map.tileset).and_then(|set| sets.get(set));
        let aspect = set.map_or(1.0, Tileset::aspect);
        Vec2::new(self.map.size, self.map.size * aspect)
    }

    fn touch_all(&mut self) {
        for (index, layer) in self.map.layers.iter().enumerate() {
            let blocks = layer.blocks().map(|block| (index, (block.x, block.y)));
            self.changed.extend(blocks);
        }
        self.changed.extend(self.parts.keys().copied());
    }

    /// Marks a place of a layer, and the blocks next to it if it is at a rim.
    fn touch(&mut self, layer: usize, at: IVec2) {
        for y in -1..=1 {
            for x in -1..=1 {
                let block = (at + IVec2::new(x, y)).div_euclid(IVec2::splat(SIDE));
                self.changed.insert((layer, (block.x, block.y)));
            }
        }
    }

    /// Shows another map that has grown from the same one.
    fn exchange(&mut self, map: TileMap) {
        let same = map.layers.len() == self.map.layers.len()
            && map.tileset == self.map.tileset
            && map.size == self.map.size
            && (map.names().starts_with(self.map.names())
                || self.map.names().starts_with(map.names()))
            && map
                .layers
                .iter()
                .zip(&self.map.layers)
                .all(|(a, b)| a.is_alike(b));
        if !same {
            self.touch_all();
            self.map = map;
            self.touch_all();
            return;
        }
        for (index, (new, old)) in map.layers.iter().zip(&self.map.layers).enumerate() {
            for block in new.differences(old) {
                // What is next to it may look different now.
                for y in -1..=1 {
                    for x in -1..=1 {
                        self.changed.insert((index, (block.x + x, block.y + y)));
                    }
                }
            }
        }
        self.map = map;
    }

    /// Takes over what changed about the object and its assets.
    fn follow(&mut self, world: &World, tilemap: &Tilemap) {
        let maps = world.resource::<Assets<TileMap>>();
        let version = maps.version(tilemap.map);
        if version != self.version || tilemap.map != self.settings.map {
            self.version = version;
            if let Some(map) = maps.get(tilemap.map).cloned() {
                self.exchange(map.clone());
                self.start = map;
                self.touched = false;
            }
        }
        if *tilemap != self.settings {
            self.settings = *tilemap;
            self.touch_all();
        }
    }

    fn build(&mut self, world: &mut World, entity: Entity) {
        let Some((sheet, layout, pictures)) = sheet_for(world, &self.map) else {
            // Without a tileset there is nothing to see.
            for (_, part) in std::mem::take(&mut self.parts) {
                drop_part(world, entity, part);
            }
            self.touch_all();
            self.layout = 0;
            return;
        };
        if layout != self.layout {
            self.layout = layout;
            self.touch_all();
        }
        if self.changed.is_empty() {
            return;
        }
        let size = self.tile_size(world);
        let map = &self.map;
        let looks = looks_of(map, &sheet);
        let joined: Vec<Vec<bool>> = looks
            .iter()
            .map(|look| {
                let names = map.names().iter();
                let same = |name: &String| look.as_ref().is_some_and(|l| l.info.joins_to(name));
                names.map(same).collect()
            })
            .collect();
        let keys: Vec<Key> = std::mem::take(&mut self.changed).into_iter().collect();
        let made = real_engine::background::each(keys.len(), |index| {
            let (layer, (x, y)) = keys[index];
            let layer = map.layers.get(layer)?;
            let block = IVec2::new(x, y);
            if !layer.has_block(block) {
                return None;
            }
            let (image, part) = picture_of(layer, &looks, &joined, block);
            Some(Made {
                image,
                part: part.filter(|_| layer.shown),
                solids: match layer.solid && self.settings.solid {
                    true => solids(layer, &looks, block),
                    false => Solids::default(),
                },
                shades: match layer.shadows && layer.shown {
                    true => shades(layer, &looks, block, size),
                    false => Vec::new(),
                },
            })
        });
        for (key, made) in keys.into_iter().zip(made) {
            let made = made.filter(|made| made.part.is_some() || !made.solids.is_empty());
            let Some(made) = made else {
                if let Some(part) = self.parts.remove(&key) {
                    drop_part(world, entity, part);
                }
                continue;
            };
            let layer = &self.map.layers[key.0];
            let (low, high) = made.part.unwrap_or_default();
            let place = Transform::from_xyz(0.0, 0.0, layer.z);
            let solid = TilePart {
                solids: Arc::new(made.solids),
                size,
                friction: self.settings.friction,
            };
            let part = self.parts.entry(key).or_insert_with(|| {
                let spare = world.resource_mut::<Spare>().0.pop();
                let cells = put(world, spare, Image::empty(true));
                let part = world.spawn((Generated, place, ChildOf(entity))).id();
                let mut owners = world.resource_mut::<Owners>();
                owners.0.entry(entity).or_default().push((part, cells));
                Part {
                    entity: part,
                    cells,
                }
            });
            world
                .resource_mut::<Assets<Image>>()
                .set(part.cells, made.image);
            let block = made.part.map(|_| TileBlock {
                pictures,
                grid: (sheet.columns, sheet.rows),
                cells: part.cells,
                low,
                high: high + 1,
                size,
                color: layer.color * self.settings.color,
                layer: key.0 as u32,
            });
            let mut part = world.entity_mut(part.entity);
            if part.get::<Transform>() != Some(&place) {
                part.insert(place);
            }
            match block {
                Some(block) => part.insert(block),
                None => part.remove::<TileBlock>(),
            };
            // Collisions are only made anew if they are different.
            if part.get::<TilePart>() != Some(&solid) {
                part.insert(solid);
            }
            match made.shades.is_empty() {
                true => part.remove::<Shades2d>(),
                false => part.insert(Shades2d(Arc::new(made.shades))),
            };
        }
    }
}

fn drop_part(world: &mut World, owner: Entity, part: Part) {
    world.try_despawn(part.entity).ok();
    give_back(world, part.cells);
    if let Some(parts) = world.resource_mut::<Owners>().0.get_mut(&owner) {
        parts.retain(|(entity, _)| *entity != part.entity);
    }
}

// ------------------------------------------------------- for games and scripts

/// Calls `work` with every map in the world, the matrix from the world into it,
/// and the size of its tiles.
fn each(world: &mut World, mut work: impl FnMut(&World, &mut Shown, Mat4, Vec2)) {
    for (entity, tilemap) in all(world) {
        if let Some(mut shown) = take(world, entity, &tilemap) {
            let inverse = world_matrix(world, entity).inverse();
            let size = shown.tile_size(world);
            work(world, &mut shown, inverse, size);
            world.entity_mut(entity).insert(State(Some(shown)));
        }
    }
}

fn tile_at(place: Vec3, matrix: Mat4, size: Vec2) -> IVec2 {
    let own = matrix.transform_point3(place).truncate() / size;
    own.floor()
        .clamp(Vec2::splat(-1e6), Vec2::splat(1e6))
        .as_ivec2()
}

/// The numbers of the layers that a name means. Without one, those that figures
/// touch, or all if there are none.
fn layers_for(map: &TileMap, name: Option<&str>) -> Vec<usize> {
    let all = 0..map.layers.len();
    match name {
        Some(name) => all
            .filter(|index| map.layers[*index].name == name)
            .collect(),
        None => {
            let solid: Vec<usize> = all
                .clone()
                .filter(|index| map.layers[*index].solid)
                .collect();
            match solid.is_empty() {
                true => all.collect(),
                false => solid,
            }
        }
    }
}

fn no_layer(world: &mut World, name: &str) -> String {
    let mut names = Vec::new();
    each(world, |_, shown, _, _| {
        names.extend(shown.map.layers.iter().map(|layer| layer.name.clone()));
    });
    match names.is_empty() {
        true => "this scene has no Tilemap".into(),
        false => format!(
            "no Tilemap has a layer called `{name}`, only {}",
            names.join(", ")
        ),
    }
}

pub fn has_tilemap(world: &mut World) -> bool {
    world.query::<&Tilemap>().iter(world).next().is_some()
}

/// The tile at a place, "grass" or "grass, mirrored". Without a layer it is the
/// one in front.
pub fn get(world: &mut World, place: Vec3, layer: Option<&str>) -> Result<Option<String>, String> {
    let mut found: Option<(f32, String)> = None;
    let mut known = layer.is_none();
    each(world, |_, shown, matrix, size| {
        let at = tile_at(place, matrix, size);
        for own in &shown.map.layers {
            if layer.is_some_and(|name| name != own.name) {
                continue;
            }
            known = true;
            let name = shown.map.say(own.get(at));
            if let Some(name) = name.filter(|_| own.shown || layer.is_some()) {
                if found.as_ref().is_none_or(|(z, _)| own.z >= *z) {
                    found = Some((own.z, name));
                }
            }
        }
    });
    match (known, layer) {
        (false, Some(name)) => Err(no_layer(world, name)),
        _ => Ok(found.map(|(_, name)| name)),
    }
}

/// Puts a tile into every place between two corners. Without a layer it is the
/// first solid one. An empty name takes tiles away. Gives how many changed.
pub fn fill(
    world: &mut World,
    from: Vec3,
    to: Vec3,
    name: &str,
    layer: Option<&str>,
) -> Result<usize, String> {
    let mut changed = 0;
    let mut problem = None;
    let mut done = false;
    each(world, |world, shown, matrix, size| {
        let layers = &shown.map;
        let index = match layer {
            Some(name) => layers.layer(name),
            None => layers.main_layer(),
        };
        // Several maps have several places, so only the first one gets it.
        let Some(index) = index.filter(|_| !done) else {
            return;
        };
        done = true;
        let (a, b) = (tile_at(from, matrix, size), tile_at(to, matrix, size));
        let area = (b - a).abs() + 1;
        if area.x as i64 * area.y as i64 > crate::map::MOST_AT_ONCE as i64 {
            problem = Some("this is too large to fill it at once".to_string());
            return;
        }
        let cell = match known_cell(world, &mut shown.map, name) {
            Ok(cell) => cell,
            Err(error) => {
                problem = Some(error);
                return;
            }
        };
        for y in a.y.min(b.y)..=a.y.max(b.y) {
            for x in a.x.min(b.x)..=a.x.max(b.x) {
                let at = IVec2::new(x, y);
                if shown.map.layers[index].set(at, cell) {
                    shown.touch(index, at);
                    changed += 1;
                }
            }
        }
        shown.touched |= changed > 0;
    });
    match (problem, done) {
        (Some(problem), _) => Err(problem),
        (None, false) => Err(no_layer(world, layer.unwrap_or_default())),
        _ => Ok(changed),
    }
}

/// A cell for a name that the tileset of the map knows.
fn known_cell(world: &World, map: &mut TileMap, name: &str) -> Result<Cell, String> {
    if name.trim().is_empty() {
        return Ok(Cell::EMPTY);
    }
    let (plain, turn): (String, Turn) = crate::map::read(name)?;
    let sets = world.resource::<Assets<Tileset>>();
    let set = sets.find(&map.tileset).and_then(|set| sets.get(set));
    let Some(set) = set else {
        return Err("the Tilemap has no tileset".into());
    };
    if set.info(&plain).is_none() {
        let names: Vec<&str> = set.tiles.iter().map(|tile| tile.name.as_str()).collect();
        let names = names.join(", ");
        return Err(format!("there is no tile called `{plain}`, only {names}"));
    }
    map.cell(&plain, turn)
}

/// Takes away the tiles around a place, or the one there. Without a layer it is
/// from all solid ones. Gives how many went away.
pub fn remove(
    world: &mut World,
    place: Vec3,
    radius: f32,
    layer: Option<&str>,
) -> Result<usize, String> {
    let mut count = 0;
    let mut known = layer.is_none();
    each(world, |_, shown, matrix, size| {
        let middle = matrix.transform_point3(place).truncate();
        let reach = matrix.transform_vector3(Vec3::X * radius).length();
        let own = tile_at(place, matrix, size);
        let wide = (reach / size).ceil().as_ivec2();
        for index in layers_for(&shown.map, layer) {
            known = true;
            for y in own.y - wide.y..=own.y + wide.y {
                for x in own.x - wide.x..=own.x + wide.x {
                    let at = IVec2::new(x, y);
                    let center = (at.as_vec2() + 0.5) * size;
                    let inside = at == own || center.distance(middle) <= reach;
                    if inside && shown.map.layers[index].set(at, Cell::EMPTY) {
                        shown.touch(index, at);
                        count += 1;
                    }
                }
            }
        }
        shown.touched |= count > 0;
    });
    match (known, layer) {
        (false, Some(name)) => Err(no_layer(world, name)),
        _ => Ok(count),
    }
}

/// Whether a solid tile is there. Slopes count where they are.
pub fn is_solid(world: &mut World, place: Vec3) -> bool {
    let mut found = false;
    each(world, |world, shown, matrix, size| {
        let at = tile_at(place, matrix, size);
        let sets = world.resource::<Assets<Tileset>>();
        let set = sets.find(&shown.map.tileset).and_then(|set| sets.get(set));
        let Some(set) = set else { return };
        for index in layers_for(&shown.map, None) {
            let layer = &shown.map.layers[index];
            let cell = layer.get(at);
            let info = shown.map.name_of(cell).and_then(|name| set.info(name));
            let solid = info.map_or(Solid::No, |info| info.solid);
            found |= layer.solid
                && match solid {
                    Solid::No => false,
                    Solid::Full | Solid::OneWay => true,
                    Solid::Slope(left, right) => {
                        let inner = matrix.transform_point3(place).truncate() / size;
                        let inner = inner - at.as_vec2();
                        let (x, y) = back(cell.turn(), inner.into());
                        y <= left + (right - left) * x
                    }
                };
        }
    });
    found
}

/// Where a point of a turned tile was before.
fn back(turn: Turn, (mut x, mut y): (f32, f32)) -> (f32, f32) {
    if turn.upside_down {
        y = 1.0 - y;
    }
    if turn.mirrored {
        x = 1.0 - x;
    }
    if turn.turned {
        (x, y) = (1.0 - y, x);
    }
    (x, y)
}

/// The middle of the tile at a place, on the first map.
pub fn center(world: &mut World, place: Vec3) -> Option<Vec3> {
    let mut found = None;
    each(world, |_, _, matrix, size| {
        if found.is_none() {
            let middle = (tile_at(place, matrix, size).as_vec2() + 0.5) * size;
            let depth = matrix.transform_point3(place).z;
            found = Some(matrix.inverse().transform_point3(middle.extend(depth)));
        }
    });
    found
}

/// How wide and high a tile of the first map is in the world.
pub fn size(world: &mut World) -> Option<Vec2> {
    let mut found = None;
    each(world, |_, _, matrix, size| {
        let matrix = matrix.inverse();
        let long = |way: Vec3| matrix.transform_vector3(way).length();
        found = found.or(Some(Vec2::new(
            long(Vec3::X * size.x),
            long(Vec3::Y * size.y),
        )));
    });
    found
}

/// The middle of every tile with a name, however it is turned.
pub fn find(world: &mut World, name: &str, layer: Option<&str>) -> Vec<Vec3> {
    let mut found = Vec::new();
    each(world, |_, shown, matrix, size| {
        let back = matrix.inverse();
        let Some(kind) = shown.map.names().iter().position(|known| known == name) else {
            return;
        };
        for own in &shown.map.layers {
            if layer.is_some_and(|layer| layer != own.name) {
                continue;
            }
            let tiles = own.tiles().filter(|(_, cell)| cell.kind() == Some(kind));
            found.extend(tiles.map(|(at, _)| {
                let middle = (at.as_vec2() + 0.5) * size;
                back.transform_point3(middle.extend(own.z))
            }));
        }
    });
    found
}

/// Everything that changed since the scene started, as text for a saved game.
/// Several maps are on lines of their own.
pub fn changes(world: &mut World) -> String {
    let mut lines = Vec::new();
    each(world, |_, shown, _, _| {
        lines.push(match shown.touched {
            true => shown.map.changes_since(&shown.start),
            false => String::new(),
        });
    });
    match lines.iter().all(String::is_empty) {
        true => String::new(),
        false => lines.join("\n"),
    }
}

/// Brings back what [`changes`] gave. The scene has to be the same one.
pub fn restore(world: &mut World, saved: &str) -> Result<(), String> {
    let mut lines = saved.split('\n');
    let mut problem = None;
    each(world, |_, shown, _, _| {
        let line = lines.next().unwrap_or_default().trim();
        match shown.start.with_changes(line) {
            Ok(map) => {
                shown.exchange(map);
                shown.touched = !line.is_empty();
            }
            Err(error) => problem = Some(error),
        }
    });
    problem.map_or(Ok(()), Err)
}

/// Makes all maps as they were when the scene started.
pub fn forget_changes(world: &mut World) {
    restore(world, "").expect("nothing can be read as nothing");
}

/// The map of an object as it is right now, with everything scripts changed.
pub fn current(world: &World, entity: Entity) -> Option<&TileMap> {
    let state = world.get::<State>(entity)?;
    state.0.as_ref().map(|shown| &shown.map)
}

/// The map of an object as it is right now, and the size of its tiles.
pub fn map_of(world: &World, entity: Entity) -> Option<(&TileMap, Vec2)> {
    let map = match current(world, entity) {
        Some(map) => map,
        None => {
            let tilemap = world.get::<Tilemap>(entity)?;
            world.resource::<Assets<TileMap>>().get(tilemap.map)?
        }
    };
    let sets = world.resource::<Assets<Tileset>>();
    let set = sets.find(&map.tileset).and_then(|set| sets.get(set));
    let aspect = set.map_or(1.0, Tileset::aspect);
    Some((map, Vec2::new(map.size, map.size * aspect)))
}
