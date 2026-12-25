//! A level made of tiles, as an asset and as text that is good to read.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write;
use std::sync::Arc;

use real_engine::glam::{IVec2, Vec4};
use serde::Deserialize;

use crate::tileset::{check_name, place_of};

/// Maps are kept and drawn in blocks with so many tiles on each side.
pub const SIDE: i32 = 64;
/// How far tiles can be from the middle.
pub const REACH: i32 = 16_000;
/// So many can be filled at once.
pub const MOST_AT_ONCE: usize = 4_000_000;
const MOST_KINDS: usize = (1 << 13) - 1;

/// How a tile is put down. It is turned first, a quarter to the right, then
/// mirrored, then put on its head.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, PartialOrd, Ord)]
pub struct Turn {
    pub turned: bool,
    pub mirrored: bool,
    pub upside_down: bool,
}

impl Turn {
    pub(crate) fn bits(self) -> u8 {
        self.mirrored as u8 | (self.upside_down as u8) << 1 | (self.turned as u8) << 2
    }

    pub(crate) fn from_bits(bits: u8) -> Self {
        Self {
            mirrored: bits & 1 != 0,
            upside_down: bits & 2 != 0,
            turned: bits & 4 != 0,
        }
    }

    /// The same, mirrored once more.
    pub fn mirror(self) -> Self {
        Self {
            mirrored: !self.mirrored,
            ..self
        }
    }

    pub fn flip(self) -> Self {
        Self {
            upside_down: !self.upside_down,
            ..self
        }
    }

    /// The same, a quarter further to the right.
    pub fn right(self) -> Self {
        // Turning something mirrored is like putting the turned one on its
        // head, and two quarters are the same as both.
        let (mut mirrored, mut upside_down) = (self.upside_down, self.mirrored);
        if self.turned {
            (mirrored, upside_down) = (!mirrored, !upside_down);
        }
        Self {
            turned: !self.turned,
            mirrored,
            upside_down,
        }
    }

    /// Where a point of the tile gets to. From 0 to 1, up is up.
    pub fn place(self, (mut x, mut y): (f32, f32)) -> (f32, f32) {
        if self.turned {
            (x, y) = (y, 1.0 - x);
        }
        if self.mirrored {
            x = 1.0 - x;
        }
        if self.upside_down {
            y = 1.0 - y;
        }
        (x, y)
    }

    fn words(self) -> String {
        let mut words = String::new();
        for (word, is_on) in [
            (", turned", self.turned),
            (", mirrored", self.mirrored),
            (", upside down", self.upside_down),
        ] {
            if is_on {
                words.push_str(word);
            }
        }
        words
    }
}

/// What a tile is called in files and scripts: its name and how it is turned.
pub fn say(name: &str, turn: Turn) -> String {
    format!("{name}{}", turn.words())
}

/// The other way around: "grass, mirrored".
pub fn read(text: &str) -> Result<(String, Turn), String> {
    let mut turn = Turn::default();
    let mut name = text.trim();
    while let Some((before, word)) = name.rsplit_once(',') {
        match word.trim() {
            "turned" => turn.turned = true,
            "mirrored" => turn.mirrored = true,
            "upside down" => turn.upside_down = true,
            _ => break,
        }
        name = before.trim();
    }
    if place_of(name).is_none() {
        check_name(name)?;
    }
    Ok((name.to_string(), turn))
}

/// One place of a map: nothing, or a kind of tile and how it is turned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, PartialOrd, Ord)]
pub struct Cell(u16);

impl Cell {
    pub const EMPTY: Self = Self(0);

    pub fn new(kind: usize, turn: Turn) -> Self {
        Self((kind as u16 + 1) | (turn.bits() as u16) << 13)
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The number of its name in [`TileMap::names`].
    pub fn kind(self) -> Option<usize> {
        (self.0 & 0x1fff).checked_sub(1).map(usize::from)
    }

    pub fn turn(self) -> Turn {
        Turn::from_bits((self.0 >> 13) as u8)
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Block {
    cells: Box<[Cell]>,
    count: u32,
}

impl Default for Block {
    fn default() -> Self {
        Self {
            cells: vec![Cell::EMPTY; (SIDE * SIDE) as usize].into(),
            count: 0,
        }
    }
}

fn split(at: IVec2) -> ((i32, i32), usize) {
    let block = (at.x.div_euclid(SIDE), at.y.div_euclid(SIDE));
    let inside = at.y.rem_euclid(SIDE) * SIDE + at.x.rem_euclid(SIDE);
    (block, inside as usize)
}

/// Tiles that lie at the same depth.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub name: String,
    /// Higher ones are in front. Figures are usually at 0.
    pub z: f32,
    pub shown: bool,
    /// Whether its solid tiles hold figures up.
    pub solid: bool,
    /// Whether its tiles throw 2D shadows.
    pub shadows: bool,
    /// Multiplied with the pictures.
    pub color: Vec4,
    blocks: BTreeMap<(i32, i32), Arc<Block>>,
}

impl Default for Layer {
    fn default() -> Self {
        Self {
            name: "Ground".into(),
            z: 0.0,
            shown: true,
            solid: true,
            shadows: true,
            color: Vec4::ONE,
            blocks: BTreeMap::new(),
        }
    }
}

impl Layer {
    pub fn new(name: impl Into<String>, z: f32) -> Self {
        Self {
            name: name.into(),
            z,
            ..Self::default()
        }
    }

    /// For what stands behind figures and does not stop them.
    pub fn only_picture(mut self) -> Self {
        (self.solid, self.shadows) = (false, false);
        self
    }

    /// Whether everything but the tiles is the same.
    pub fn is_alike(&self, other: &Self) -> bool {
        (self.z, self.shown, self.solid, self.shadows, self.color)
            == (
                other.z,
                other.shown,
                other.solid,
                other.shadows,
                other.color,
            )
    }

    pub fn get(&self, at: IVec2) -> Cell {
        let (block, inside) = split(at);
        self.blocks
            .get(&block)
            .map_or(Cell::EMPTY, |block| block.cells[inside])
    }

    /// Says whether this changed anything. Places too far away stay empty.
    pub fn set(&mut self, at: IVec2, cell: Cell) -> bool {
        let (place, inside) = split(at);
        if cell.is_empty() && !self.blocks.contains_key(&place)
            || at.abs().max_element() > REACH
            || self.get(at) == cell
        {
            return false;
        }
        let block = Arc::make_mut(self.blocks.entry(place).or_default());
        let before = std::mem::replace(&mut block.cells[inside], cell);
        block.count += cell.is_empty() as u32 ^ 1;
        block.count -= before.is_empty() as u32 ^ 1;
        if block.count == 0 {
            self.blocks.remove(&place);
        }
        true
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    /// How many tiles there are.
    pub fn count(&self) -> usize {
        self.blocks.values().map(|block| block.count as usize).sum()
    }

    /// The blocks with something in them.
    pub fn blocks(&self) -> impl Iterator<Item = IVec2> + '_ {
        self.blocks.keys().map(|(x, y)| IVec2::new(*x, *y))
    }

    pub fn has_block(&self, block: IVec2) -> bool {
        self.blocks.contains_key(&(block.x, block.y))
    }

    /// Blocks that are not the same in both.
    pub fn differences<'a>(&'a self, other: &'a Self) -> impl Iterator<Item = IVec2> + 'a {
        let all: BTreeSet<_> = self.blocks.keys().chain(other.blocks.keys()).collect();
        let differ = |at: &(i32, i32)| match (self.blocks.get(at), other.blocks.get(at)) {
            (Some(a), Some(b)) => !Arc::ptr_eq(a, b) && a != b,
            (a, b) => a.is_some() || b.is_some(),
        };
        all.into_iter()
            .copied()
            .filter(differ)
            .map(|(x, y)| IVec2::new(x, y))
    }

    /// Whether both share their tiles, without looking at them.
    fn is_shared(&self, other: &Self) -> bool {
        self.blocks.len() == other.blocks.len()
            && self
                .blocks
                .iter()
                .zip(&other.blocks)
                .all(|(a, b)| a.0 == b.0 && Arc::ptr_eq(a.1, b.1))
    }

    /// Everything that is there, block by block.
    pub fn tiles(&self) -> impl Iterator<Item = (IVec2, Cell)> + '_ {
        self.blocks.iter().flat_map(|((x, y), block)| {
            let low = IVec2::new(*x, *y) * SIDE;
            let cells = block.cells.iter().zip(0..);
            cells
                .filter(|(cell, _)| !cell.is_empty())
                .map(move |(cell, index)| (low + IVec2::new(index % SIDE, index / SIDE), *cell))
        })
    }

    /// The lowest and the highest place with a tile.
    pub fn bounds(&self) -> Option<(IVec2, IVec2)> {
        // Only blocks at the rim can have them.
        let low = self.blocks().reduce(IVec2::min)?;
        let high = self.blocks().reduce(IVec2::max)?;
        let mut found: Option<(IVec2, IVec2)> = None;
        for ((x, y), block) in &self.blocks {
            let at = IVec2::new(*x, *y);
            if at.cmpgt(low).all() && at.cmplt(high).all() {
                continue;
            }
            for (cell, index) in block.cells.iter().zip(0..) {
                if !cell.is_empty() {
                    let at = at * SIDE + IVec2::new(index % SIDE, index / SIDE);
                    let (low, high) = found.unwrap_or((at, at));
                    found = Some((low.min(at), high.max(at)));
                }
            }
        }
        found
    }
}

/// A level made of tiles. A clone is cheap: both share the tiles until one of
/// them changes.
#[derive(Debug, Clone)]
pub struct TileMap {
    /// The name of its [`Tileset`](crate::Tileset).
    pub tileset: String,
    /// How wide a tile is, in meters.
    pub size: f32,
    pub layers: Vec<Layer>,
    names: Vec<String>,
    /// Which character stands for what in the file, so that it stays the same.
    signs: BTreeMap<Cell, char>,
}

impl Default for TileMap {
    fn default() -> Self {
        Self::new("", 1.0)
    }
}

impl PartialEq for TileMap {
    fn eq(&self, other: &Self) -> bool {
        (&self.tileset, self.size, &self.names) == (&other.tileset, other.size, &other.names)
            && self.layers.len() == other.layers.len()
            && self.layers.iter().zip(&other.layers).all(|(a, b)| {
                a.name == b.name && a.is_alike(b) && (a.is_shared(b) || a.blocks == b.blocks)
            })
    }
}

#[derive(Deserialize)]
struct MapFile {
    #[serde(default)]
    tileset: String,
    #[serde(default = "usual_size")]
    size: f32,
    #[serde(default)]
    tiles: BTreeMap<char, String>,
    #[serde(default)]
    layers: Vec<LayerFile>,
}

fn usual_size() -> f32 {
    1.0
}

#[derive(Deserialize)]
#[serde(default)]
struct LayerFile {
    name: String,
    z: f32,
    shown: bool,
    solid: bool,
    shadows: bool,
    color: Vec4,
    /// Where the first character of the first row is.
    at: (i32, i32),
    rows: Vec<String>,
}

impl Default for LayerFile {
    fn default() -> Self {
        let layer = Layer::default();
        Self {
            name: layer.name,
            z: layer.z,
            shown: layer.shown,
            solid: layer.solid,
            shadows: layer.shadows,
            color: layer.color,
            at: (0, 0),
            rows: Vec::new(),
        }
    }
}

/// Stands for nothing in the rows of a file.
const NOTHING: char = '.';

impl TileMap {
    pub fn new(tileset: impl Into<String>, size: f32) -> Self {
        Self {
            tileset: tileset.into(),
            size,
            layers: Vec::new(),
            names: Vec::new(),
            signs: BTreeMap::new(),
        }
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// The name of a tile, without how it is turned.
    pub fn name_of(&self, cell: Cell) -> Option<&str> {
        cell.kind()
            .and_then(|kind| self.names.get(kind))
            .map(String::as_str)
    }

    /// What a tile is called, together with how it is turned.
    pub fn say(&self, cell: Cell) -> Option<String> {
        self.name_of(cell).map(|name| say(name, cell.turn()))
    }

    /// A cell with a tile of this name. New names are remembered.
    pub fn cell(&mut self, name: &str, turn: Turn) -> Result<Cell, String> {
        if let Some(kind) = self.names.iter().position(|known| known == name) {
            return Ok(Cell::new(kind, turn));
        }
        if place_of(name).is_none() {
            check_name(name)?;
        }
        if self.names.len() >= MOST_KINDS {
            return Err("there are too many kinds of tiles in this map".into());
        }
        self.names.push(name.to_string());
        Ok(Cell::new(self.names.len() - 1, turn))
    }

    /// The same for "grass, mirrored". An empty text is an empty cell.
    pub fn cell_from(&mut self, text: &str) -> Result<Cell, String> {
        if text.trim().is_empty() {
            return Ok(Cell::EMPTY);
        }
        let (name, turn) = read(text)?;
        self.cell(&name, turn)
    }

    /// Follows a tile that got another name.
    pub fn rename(&mut self, from: &str, to: &str) {
        let find = |names: &[String], name: &str| names.iter().position(|known| known == name);
        let Some(old) = find(&self.names, from) else {
            return;
        };
        let Some(new) = find(&self.names, to) else {
            self.names[old] = to.to_string();
            return;
        };
        for layer in &mut self.layers {
            let own: Vec<_> = layer
                .tiles()
                .filter(|(_, c)| c.kind() == Some(old))
                .collect();
            for (at, cell) in own {
                layer.set(at, Cell::new(new, cell.turn()));
            }
        }
    }

    pub fn layer(&self, name: &str) -> Option<usize> {
        self.layers.iter().position(|layer| layer.name == name)
    }

    /// The layer that figures walk on: the first solid one.
    pub fn main_layer(&self) -> Option<usize> {
        let solid = self.layers.iter().position(|layer| layer.solid);
        solid.or((!self.layers.is_empty()).then_some(0))
    }

    /// The lowest and the highest place with a tile on any layer.
    pub fn bounds(&self) -> Option<(IVec2, IVec2)> {
        let all = self.layers.iter().filter_map(Layer::bounds);
        all.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    }

    /// Fills everything between two corners, both included. Gives how many
    /// tiles changed.
    pub fn fill(&mut self, layer: usize, a: IVec2, b: IVec2, cell: Cell) -> usize {
        let Some(layer) = self.layers.get_mut(layer) else {
            return 0;
        };
        let (from, to) = (a.min(b), a.max(b));
        let (from, to) = (from.max(IVec2::splat(-REACH)), to.min(IVec2::splat(REACH)));
        let mut changed = 0;
        for y in from.y..=to.y {
            for x in from.x..=to.x {
                changed += layer.set(IVec2::new(x, y), cell) as usize;
            }
        }
        changed
    }

    /// The places that hang together with this one and have the same tile, or
    /// nothing. Empty ones only go on inside of the box around the map, and
    /// `None` says that they reach its rim, so there is nothing to fill.
    pub fn same_around(&self, layer: usize, at: IVec2) -> Option<Vec<IVec2>> {
        let own = self.layers.get(layer)?;
        let wanted = own.get(at);
        let (low, high) = self.bounds()?;
        if at.cmplt(low).any() || at.cmpgt(high).any() {
            return None;
        }
        let wide = (high.x - low.x + 1) as usize;
        let tall = (high.y - low.y + 1) as usize;
        if wide.saturating_mul(tall) > 4 * MOST_AT_ONCE {
            return None;
        }
        let number = |at: IVec2| (at.y - low.y) as usize * wide + (at.x - low.x) as usize;
        let mut seen = vec![false; wide * tall];
        seen[number(at)] = true;
        let mut found = vec![at];
        let mut next = 0;
        while let Some(at) = found.get(next).copied() {
            next += 1;
            for way in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
                let to = at + way;
                if to.cmplt(low).any() || to.cmpgt(high).any() || seen[number(to)] {
                    continue;
                }
                if own.get(to) == wanted {
                    seen[number(to)] = true;
                    found.push(to);
                }
            }
        }
        Some(found)
    }

    // ------------------------------------------------------------- as text

    pub fn from_ron(text: &str) -> Result<Self, String> {
        let file: MapFile = ron::from_str(text).map_err(|error| error.to_string())?;
        if !(file.size > 0.0 && file.size <= 1000.0) {
            return Err("the size of a tile has to be above 0 and at most 1000".into());
        }
        let mut map = Self::new(file.tileset, file.size);
        let mut known = HashMap::from([(NOTHING, Cell::EMPTY), (' ', Cell::EMPTY)]);
        for (sign, name) in file.tiles {
            let cell = map
                .cell_from(&name)
                .map_err(|error| format!("`{sign}`: {error}"))?;
            if known.insert(sign, cell).is_some() {
                return Err(format!("`{sign}` always stands for nothing"));
            }
            map.signs.insert(cell, sign);
        }
        for file in file.layers {
            let mut layer = Layer {
                name: file.name,
                z: file.z,
                shown: file.shown,
                solid: file.solid,
                shadows: file.shadows,
                color: file.color,
                blocks: BTreeMap::new(),
            };
            let at = IVec2::new(file.at.0, file.at.1);
            if at.abs().max_element() > REACH {
                return Err(format!("`{}` is too far away from the middle", layer.name));
            }
            for (row, line) in (0..).zip(&file.rows) {
                for (column, sign) in (0..).zip(line.chars()) {
                    let cell = *known.get(&sign).ok_or_else(|| {
                        let name = &layer.name;
                        format!("row {} of `{name}`: no tile has the sign `{sign}`", row + 1)
                    })?;
                    if !cell.is_empty() {
                        layer.set(at + IVec2::new(column, -row), cell);
                    }
                }
            }
            map.layers.push(layer);
        }
        Ok(map)
    }

    /// Characters for all tiles that are used. Those that had one keep it.
    fn all_signs(&self) -> BTreeMap<Cell, char> {
        let mut cells = BTreeSet::new();
        for layer in &self.layers {
            for block in layer.blocks.values() {
                let mut last = Cell::EMPTY;
                for cell in block.cells.iter().filter(|cell| !cell.is_empty()) {
                    if *cell != last {
                        cells.insert(*cell);
                        last = *cell;
                    }
                }
            }
        }
        let kept = self.signs.iter().filter(|(cell, _)| cells.contains(cell));
        let mut signs: BTreeMap<Cell, char> = kept.map(|(cell, sign)| (*cell, *sign)).collect();
        let mut used: BTreeSet<char> = signs.values().copied().collect();
        for cell in cells {
            if signs.contains_key(&cell) {
                continue;
            }
            let first = self.name_of(cell).and_then(|name| name.chars().next());
            let first = first.filter(char::is_ascii_alphabetic);
            let (small, large) = (
                first.map(|c| c.to_ascii_lowercase()),
                first.map(|c| c.to_ascii_uppercase()),
            );
            let letters = match cell.turn() == Turn::default() {
                true => [small, large],
                false => [large, small],
            };
            let more = ('a'..='z').chain('A'..='Z').chain('0'..='9');
            let more = more.chain("#=+*-~^%&@$!?<>|/:;_".chars());
            let far = ('\u{c0}'..='\u{ffff}').filter(|c| c.is_alphabetic());
            let mut free = letters.into_iter().flatten().chain(more).chain(far);
            if let Some(sign) = free.find(|sign| !used.contains(sign)) {
                used.insert(sign);
                signs.insert(cell, sign);
            }
        }
        signs
    }

    /// A small text where every tile is one character.
    pub fn to_ron(&self) -> String {
        let text = |value: &str| ron::to_string(value).unwrap_or_default();
        let signs = self.all_signs();
        let mut out = String::from("(\n");
        let _ = writeln!(out, "    tileset: {},", text(&self.tileset));
        let _ = writeln!(out, "    size: {:?},", self.size);
        out.push_str("    tiles: {\n");
        let mut sorted: Vec<_> = signs.iter().collect();
        sorted.sort_by_key(|(_, sign)| **sign);
        for (cell, sign) in sorted {
            let name = self.say(*cell).unwrap_or_default();
            let _ = writeln!(out, "        {sign:?}: {},", text(&name));
        }
        out.push_str("    },\n    layers: [\n");
        for layer in &self.layers {
            out.push_str("        (\n");
            let _ = writeln!(out, "            name: {},", text(&layer.name));
            let _ = writeln!(out, "            z: {:?},", layer.z);
            let usual = Layer::default();
            for (name, value, usual) in [
                ("shown", layer.shown, usual.shown),
                ("solid", layer.solid, usual.solid),
                ("shadows", layer.shadows, usual.shadows),
            ] {
                if value != usual {
                    let _ = writeln!(out, "            {name}: {value},");
                }
            }
            if layer.color != usual.color {
                let [r, g, b, a] = layer.color.to_array();
                let _ = writeln!(out, "            color: ({r:?}, {g:?}, {b:?}, {a:?}),");
            }
            if let Some((low, high)) = layer.bounds() {
                let _ = writeln!(out, "            at: ({}, {}),", low.x, high.y);
                out.push_str("            rows: [\n");
                for y in (low.y..=high.y).rev() {
                    out.push_str("                \"");
                    let mut waiting = 0;
                    for x in low.x..=high.x {
                        match signs.get(&layer.get(IVec2::new(x, y))) {
                            Some(sign) => {
                                out.extend(std::iter::repeat_n(NOTHING, waiting));
                                waiting = 0;
                                if ['"', '\\'].contains(sign) {
                                    out.push('\\');
                                }
                                out.push(*sign);
                            }
                            None => waiting += 1,
                        }
                    }
                    out.push_str("\",\n");
                }
                out.push_str("            ],\n");
            }
            out.push_str("        ),\n");
        }
        out.push_str("    ],\n)\n");
        out
    }

    // ----------------------------------------------------- for saved games

    /// What is different from an earlier version of this map, as one line. Tiles
    /// next to each other are one part: "layer:x,y,count=name".
    pub fn changes_since(&self, start: &Self) -> String {
        let mut parts: Vec<String> = Vec::new();
        for (index, layer) in self.layers.iter().enumerate() {
            let nothing = Layer::default();
            let before = start.layers.get(index).unwrap_or(&nothing);
            for block in layer.differences(before) {
                for y in 0..SIDE {
                    let mut run: Option<(IVec2, i32, Cell)> = None;
                    for x in 0..=SIDE {
                        let at = block * SIDE + IVec2::new(x, y);
                        let cell = layer.get(at);
                        let differs = x < SIDE && cell != before.get(at);
                        match &mut run {
                            Some((_, count, same)) if differs && *same == cell => *count += 1,
                            _ => {
                                if let Some((from, count, cell)) = run.take() {
                                    let name = self.say(cell).unwrap_or_default();
                                    let IVec2 { x, y } = from;
                                    parts.push(format!("{index}:{x},{y},{count}={name}"));
                                }
                                run = differs.then_some((at, 1, cell));
                            }
                        }
                    }
                }
            }
        }
        parts.join(";")
    }

    pub fn with_changes(&self, saved: &str) -> Result<Self, String> {
        let mut map = self.clone();
        for part in saved.split(';').filter(|part| !part.is_empty()) {
            let wrong = || format!("this does not come from tiles.changes: {part}");
            let (place, name) = part.split_once('=').ok_or_else(wrong)?;
            let (layer, place) = place.split_once(':').ok_or_else(wrong)?;
            let layer: usize = layer.parse().map_err(|_| wrong())?;
            let numbers: Result<Vec<i32>, _> = place.split(',').map(str::parse).collect();
            let [x, y, count] = numbers.map_err(|_| wrong())?[..] else {
                return Err(wrong());
            };
            let cell = map.cell_from(name)?;
            let layer = map.layers.get_mut(layer).ok_or_else(wrong)?;
            for x in x..x.saturating_add(count.min(SIDE)) {
                layer.set(IVec2::new(x, y), cell);
            }
        }
        Ok(map)
    }
}
