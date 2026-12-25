//! Tools for levels made of tiles: making and painting them, asking what is
//! where, and saying what the tiles of an image do.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;

use real_engine::glam::IVec2;
use real_engine::prelude::*;
use real_runtime::{AssetKind, TILESET_END};
use real_tiles::{read, say, Cell, Joins, Layer, Solid, TileInfo, TileMap, Tileset};
use serde_json::Value;

use super::tools::{
    counted, done, find, label, need, number, place_text, short, text, vector, Answer, Context,
};
use crate::document::Id;
use crate::tiles::line;
use crate::workspace::{file_label, safe_name, Workspace};

/// So much of a map is shown at once.
const MOST: IVec2 = IVec2::new(160, 80);

/// The object with tiles that is meant: the one that is named, or the only one.
fn wanted(workspace: &Workspace, arguments: &Value) -> Result<Id, String> {
    let all = workspace.tilemaps();
    if let Some(value) = arguments.get("object").filter(|value| !value.is_null()) {
        let id = find(workspace, value)?;
        return match all.iter().any(|(own, _)| *own == id) {
            true => Ok(id),
            false => Err(format!(
                "{} has no Tilemap. tilemap_make makes one.",
                label(workspace, id)
            )),
        };
    }
    match all.as_slice() {
        [] => Err("There is no Tilemap in this scene. tilemap_make makes one.".into()),
        [(id, _)] => Ok(*id),
        several => {
            let names = several.iter().map(|(id, _)| label(workspace, *id));
            let names: Vec<String> = names.collect();
            Err(format!("Say which `object`: {}.", names.join(", ")))
        }
    }
}

fn map_of(workspace: &Workspace, id: Id) -> Result<TileMap, String> {
    let name = workspace.asset_of(id, "Tilemap", "map").unwrap_or_default();
    let map = workspace.document.levels.maps.get(&name);
    map.map(|map| (**map).clone())
        .ok_or_else(|| format!("{} has no level yet.", label(workspace, id)))
}

fn set_name(workspace: &Workspace, wanted: &str) -> Result<String, String> {
    let sets = &workspace.document.levels.sets;
    let fits = |name: &&String| *name == wanted || file_label(name) == wanted;
    sets.keys().find(fits).cloned().ok_or_else(|| {
        let names: Vec<&str> = sets.keys().map(String::as_str).collect();
        match names.is_empty() {
            true => "The project has no tileset yet. tileset_change makes one of an image.".into(),
            false => format!(
                "There is no tileset `{wanted}`. Known: {}.",
                names.join(", ")
            ),
        }
    })
}

/// A place in tiles, as column and row.
fn cell(value: &Value, name: &str) -> Result<Option<IVec2>, String> {
    let Some(place) = value.get(name).filter(|place| !place.is_null()) else {
        return Ok(None);
    };
    let numbers = place.as_array().map(|all| all.iter().map(Value::as_i64));
    let numbers: Option<Vec<i64>> = numbers.and_then(Iterator::collect);
    match numbers.as_deref() {
        Some([x, y]) if x.abs().max(y.abs()) <= real_tiles::REACH as i64 => {
            Ok(Some(IVec2::new(*x as i32, *y as i32)))
        }
        _ => Err(format!("`{name}` must be [column, row], in whole tiles.")),
    }
}

fn need_cell(value: &Value, name: &str) -> Result<IVec2, String> {
    cell(value, name)?.ok_or_else(|| format!("`{name}` is missing."))
}

fn tile(map: &mut TileMap, set: &Tileset, name: &str) -> Result<Cell, String> {
    if name.trim().is_empty() {
        return Ok(Cell::EMPTY);
    }
    let (plain, turn) = read(name)?;
    if set.info(&plain).is_none() {
        let known: Vec<&str> = set.tiles.iter().map(|tile| tile.name.as_str()).collect();
        return Err(format!(
            "there is no tile `{plain}`. Known: {}",
            known.join(", ")
        ));
    }
    map.cell(&plain, turn)
}

fn layer(map: &TileMap, value: &Value) -> Result<usize, String> {
    let Some(name) = text(value, "layer") else {
        return map
            .main_layer()
            .ok_or_else(|| "The tilemap has no layer.".into());
    };
    map.layer(name).ok_or_else(|| {
        let names: Vec<&str> = map.layers.iter().map(|layer| layer.name.as_str()).collect();
        format!("there is no layer `{name}`. Known: {}", names.join(", "))
    })
}

fn flag(value: &Value, name: &str) -> Option<bool> {
    value.get(name).and_then(Value::as_bool)
}

/// Takes over the settings of a layer that are named.
fn set_layer(layer: &mut Layer, value: &Value) -> Result<(), String> {
    if let Some(z) = number(value, "depth") {
        layer.z = z.clamp(-50.0, 50.0);
    }
    layer.shown = flag(value, "shown").unwrap_or(layer.shown);
    layer.solid = flag(value, "solid").unwrap_or(layer.solid);
    layer.shadows = flag(value, "shadows").unwrap_or(layer.shadows);
    if let Some(color) = value.get("color").filter(|color| !color.is_null()) {
        let parts = color.as_array().map(|all| all.iter().map(Value::as_f64));
        let parts: Option<Vec<f64>> = parts.and_then(Iterator::collect);
        layer.color = match parts.as_deref() {
            Some([r, g, b]) => Vec4::new(*r as f32, *g as f32, *b as f32, 1.0),
            Some([r, g, b, a]) => Vec4::new(*r as f32, *g as f32, *b as f32, *a as f32),
            _ => return Err("`color` must be three or four numbers.".into()),
        };
    }
    Ok(())
}

// ------------------------------------------------------------------------ maps

pub fn make(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let set = match text(arguments, "tileset") {
        Some(name) => Some(set_name(workspace, name)?),
        None => None,
    };
    let size = number(arguments, "size").unwrap_or(1.0);
    if !(0.01..=1000.0).contains(&size) {
        return Err("`size` must be from 0.01 to 1000 meters.".into());
    }
    let parent = match arguments.get("parent").filter(|value| !value.is_null()) {
        Some(value) => Some(find(workspace, value)?),
        None => None,
    };
    let place = vector(arguments, "position")?;
    let mut layers = Vec::new();
    for value in arguments
        .get("layers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let name = need(value, "name")?.trim();
        if name.is_empty() || layers.iter().any(|layer: &Layer| layer.name == name) {
            return Err("Every layer needs a name of its own.".into());
        }
        let z = number(value, "depth").unwrap_or(0.0);
        let mut layer = Layer::new(name, z);
        if z != 0.0 {
            // What is not where the figures are does not stop them.
            layer = layer.only_picture();
        }
        set_layer(&mut layer, value)?;
        layers.push(layer);
    }
    let id = workspace.make_tilemap(parent, set.as_deref());
    if let Some(name) = text(arguments, "name").filter(|name| !name.trim().is_empty()) {
        workspace
            .document
            .edit(id, |node| node.name = name.trim().into());
    }
    if let Some(place) = place {
        workspace.document.edit(id, |node| {
            let mut transform = node.transform().unwrap_or_default();
            transform.translation = place;
            node.set_transform(&transform);
        });
    }
    workspace.edit_map(id, |map| {
        map.size = size;
        if !layers.is_empty() {
            map.layers = layers;
        }
    });
    let mut answer = format!("Made {}.\n", label(workspace, id));
    describe(workspace, id, &mut answer)?;
    done(answer)
}

/// What the numbers of columns and rows mean, the layers, and the tiles.
fn describe(workspace: &Workspace, id: Id, answer: &mut String) -> Result<TileMap, String> {
    let map = map_of(workspace, id)?;
    let size = workspace.tile_size(&map);
    let matrix = workspace.document.world_matrix(id);
    let zero = matrix.transform_point3(Vec3::ZERO);
    let _ = writeln!(
        answer,
        "Tiles are {} by {} m. The left lower corner of column 0, row 0 is at {}. Rows go up.",
        short(size.x),
        short(size.y),
        place_text(zero)
    );
    answer.push_str("Layers, from behind to the front:\n");
    let mut order: Vec<&Layer> = map.layers.iter().collect();
    order.sort_by(|a, b| a.z.total_cmp(&b.z));
    for layer in order {
        let _ = write!(answer, "  {}: depth {}", layer.name, short(layer.z));
        for (word, is_so) in [
            ("solid", layer.solid),
            ("throws shadows", layer.shadows),
            ("hidden", !layer.shown),
        ] {
            if is_so {
                let _ = write!(answer, ", {word}");
            }
        }
        let _ = match layer.bounds() {
            Some((low, high)) => writeln!(
                answer,
                ", {} from [{}, {}] to [{}, {}]",
                counted(layer.count(), "tile"),
                low.x,
                low.y,
                high.x,
                high.y
            ),
            None => writeln!(answer, ", empty"),
        };
    }
    match workspace.document.levels.sets.get(&map.tileset) {
        Some(set) => {
            let _ = writeln!(answer, "Tiles of {}:", map.tileset);
            describe_tiles(set, answer);
        }
        None => answer.push_str("It has no tileset yet: tilemap_layer sets one.\n"),
    }
    Ok(map)
}

fn describe_tiles(set: &Tileset, answer: &mut String) {
    for tile in &set.tiles {
        let _ = write!(answer, "  {}", tile.name);
        let mut words = Vec::new();
        match tile.solid {
            Solid::No => {}
            Solid::Full => words.push("solid".to_string()),
            Solid::OneWay => words.push("one jumps up through it".into()),
            Solid::Slope(left, right) => words.push(format!(
                "slope from height {} on its left to {} on its right",
                short(left),
                short(right)
            )),
        }
        if tile.joins != Joins::No {
            words.push("chooses its edges by itself".into());
        }
        if tile.frames > 1 {
            words.push("moves".into());
        }
        if tile.glows {
            words.push("glows".into());
        }
        if !words.is_empty() {
            let _ = write!(answer, ": {}", words.join(", "));
        }
        answer.push('\n');
    }
}

pub fn paint(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let id = wanted(workspace, arguments)?;
    let steps = arguments.get("steps").and_then(Value::as_array);
    let steps = steps
        .filter(|steps| !steps.is_empty())
        .ok_or("`steps` must be a list of changes.")?;
    // One that has no level of its own yet gets it here.
    workspace.own_tilemap(id);
    let mut map = map_of(workspace, id)?;
    let set = workspace.document.levels.sets.get(&map.tileset).cloned();
    let set = set.ok_or("The tilemap has no tileset. tilemap_layer sets one.")?;
    let mut changed = 0;
    for (index, value) in steps.iter().enumerate() {
        changed += step(&mut map, &set, value)
            .map_err(|problem| format!("Nothing was changed. Step {}: {problem}", index + 1))?;
    }
    workspace.edit_map(id, |own| *own = map);
    done(format!(
        "{} on {}: {} changed. Look with view_picture; edit_undo takes all of it back.",
        counted(steps.len(), "step"),
        label(workspace, id),
        counted(changed, "tile"),
    ))
}

fn step(map: &mut TileMap, set: &Tileset, value: &Value) -> Result<usize, String> {
    let layer = layer(map, value)?;
    let kind = need(value, "do")?;
    let chosen = |map: &mut TileMap| match kind {
        "erase" => Ok(Cell::EMPTY),
        _ => tile(map, set, need(value, "tile")?),
    };
    match kind {
        "fill" | "erase" => {
            let from = need_cell(value, "at")?;
            let to = cell(value, "to")?.unwrap_or(from);
            let area = (to - from).abs() + 1;
            if area.x as usize * area.y as usize > real_tiles::MOST_AT_ONCE {
                return Err("this is too large to fill it at once".into());
            }
            let cell = chosen(map)?;
            Ok(map.fill(layer, from, to, cell))
        }
        "line" => {
            let from = need_cell(value, "at")?;
            let to = need_cell(value, "to")?;
            let cell = chosen(map)?;
            let layer = &mut map.layers[layer];
            Ok(line(from, to).filter(|at| layer.set(*at, cell)).count())
        }
        "same" => {
            let at = need_cell(value, "at")?;
            let cell = chosen(map)?;
            let places = map.same_around(layer, at);
            let places = places.ok_or("nothing closes this place off, so it cannot be filled")?;
            let layer = &mut map.layers[layer];
            Ok(places.iter().filter(|at| layer.set(**at, cell)).count())
        }
        "rows" => {
            let from = need_cell(value, "at")?;
            let mut signs = HashMap::from([('.', Cell::EMPTY)]);
            let known = value.get("signs").and_then(Value::as_object);
            for (sign, name) in known.ok_or("`signs` is missing.")? {
                let mut letters = sign.chars();
                let (Some(sign), None) = (letters.next(), letters.next()) else {
                    return Err(format!("`{sign}` in `signs` must be one character"));
                };
                let name = name.as_str().ok_or("`signs` gives names of tiles")?;
                signs.insert(sign, tile(map, set, name)?);
            }
            let rows = value.get("rows").and_then(Value::as_array);
            let rows = rows.ok_or("`rows` is missing.")?;
            let mut changed = 0;
            for (down, row) in (0..).zip(rows) {
                let row = row.as_str().ok_or("`rows` must be texts")?;
                for (right, sign) in (0..).zip(row.chars()) {
                    // A space leaves what is there.
                    if sign == ' ' {
                        continue;
                    }
                    let cell = signs.get(&sign);
                    let cell = *cell.ok_or_else(|| format!("`{sign}` is not in `signs`"))?;
                    let at = from + IVec2::new(right, -down);
                    changed += map.layers[layer].set(at, cell) as usize;
                }
            }
            Ok(changed)
        }
        other => Err(format!(
            "`{other}` is no step. Known: fill, erase, line, same, rows"
        )),
    }
}

pub fn get(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let id = wanted(workspace, arguments)?;
    let mut answer = format!("{}\n", label(workspace, id));
    let map = describe(workspace, id, &mut answer)?;
    let shown = layer(&map, arguments)?;
    let layer = &map.layers[shown];
    let Some((low, high)) = layer.bounds() else {
        return done(answer);
    };
    let from = cell(arguments, "from")?;
    let to = cell(arguments, "to")?;
    let (from, to) = match (from, to) {
        (Some(from), Some(to)) => (from.min(to), from.max(to)),
        (Some(from), None) => (from, from + MOST - 1),
        _ => (low, high),
    };
    let to = to.min(from + MOST - 1);
    let mut signs: BTreeMap<Cell, char> = BTreeMap::new();
    let mut rows = Vec::new();
    for y in (from.y..=to.y).rev() {
        let mut row = String::new();
        for x in from.x..=to.x {
            let cell = layer.get(IVec2::new(x, y));
            if cell.is_empty() {
                row.push('.');
                continue;
            }
            let sign = match signs.get(&cell) {
                Some(sign) => *sign,
                None => {
                    let first = map.name_of(cell).and_then(|name| name.chars().next());
                    let first = first.filter(char::is_ascii_alphabetic);
                    let more = ('a'..='z').chain('A'..='Z').chain('0'..='9');
                    let more = more
                        .chain("#=+*~^%&@$!?".chars())
                        .chain('\u{c0}'..='\u{2ff}');
                    let mut free = first.into_iter().chain(more);
                    let sign = free.find(|sign| !signs.values().any(|used| used == sign));
                    let sign = sign.unwrap_or('?');
                    signs.insert(cell, sign);
                    sign
                }
            };
            row.push(sign);
        }
        rows.push(format!("{y:>6} {row}"));
    }
    let _ = writeln!(
        answer,
        "{} from column {} to {}, with the row in front:\n{}",
        layer.name,
        from.x,
        to.x,
        rows.join("\n")
    );
    let names: Vec<String> = signs
        .iter()
        .map(|(cell, sign)| {
            let name = map.name_of(*cell).unwrap_or_default();
            format!("{sign} {}", say(name, cell.turn()))
        })
        .collect();
    let _ = write!(answer, "Signs: {}", names.join(" | "));
    if to.x < high.x || to.y < high.y || from.x > low.x || from.y > low.y {
        answer.push_str("\nThere is more: ask for another part with `from` and `to`.");
    }
    done(answer)
}

pub fn change_layer(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let id = wanted(workspace, arguments)?;
    let set = match text(arguments, "tileset") {
        Some(name) => Some(set_name(workspace, name)?),
        None => None,
    };
    workspace.own_tilemap(id);
    let mut map = map_of(workspace, id)?;
    if let Some(set) = set {
        map.tileset = set;
    }
    if let Some(name) = text(arguments, "layer") {
        match map.layer(name) {
            Some(index) if flag(arguments, "remove") == Some(true) => {
                map.layers.remove(index);
            }
            Some(index) => {
                if let Some(new) = text(arguments, "name").map(str::trim) {
                    if new.is_empty() || map.layer(new).is_some_and(|other| other != index) {
                        return Err("Every layer needs a name of its own.".into());
                    }
                    map.layers[index].name = new.into();
                }
                set_layer(&mut map.layers[index], arguments)?;
            }
            None if flag(arguments, "remove") == Some(true) => {
                return Err(format!("There is no layer `{name}`."));
            }
            None => {
                let z = number(arguments, "depth").unwrap_or(0.0);
                let mut new = Layer::new(name.trim(), z);
                if z != 0.0 {
                    new = new.only_picture();
                }
                set_layer(&mut new, arguments)?;
                map.layers.push(new);
            }
        }
    }
    workspace.edit_map(id, |own| *own = map);
    let mut answer = String::new();
    describe(workspace, id, &mut answer)?;
    done(answer)
}

// -------------------------------------------------------------------- tilesets

fn pair(value: &Value, name: &str) -> Result<Option<(u32, u32)>, String> {
    let Some(pair) = value.get(name).filter(|pair| !pair.is_null()) else {
        return Ok(None);
    };
    if let Some(one) = pair.as_u64().and_then(|one| u32::try_from(one).ok()) {
        return Ok(Some((one, one)));
    }
    let numbers = pair.as_array().map(|all| all.iter().map(Value::as_u64));
    let numbers: Option<Vec<u64>> = numbers.and_then(Iterator::collect);
    match numbers.as_deref() {
        Some([x, y]) if *x <= 4096 && *y <= 4096 => Ok(Some((*x as u32, *y as u32))),
        _ => Err(format!("`{name}` must be two whole numbers.")),
    }
}

fn change_tile(tile: &mut TileInfo, value: &Value) -> Result<(), String> {
    if let Some(at) = pair(value, "at")? {
        tile.at = at;
    }
    if let Some(solid) = text(value, "solid") {
        let heights = value.get("heights").and_then(Value::as_array);
        let heights = heights.map(|all| all.iter().filter_map(Value::as_f64).collect::<Vec<_>>());
        tile.solid = match (solid, heights.as_deref()) {
            ("no", _) => Solid::No,
            ("full", _) => Solid::Full,
            ("one way", _) => Solid::OneWay,
            ("slope", None) => Solid::Slope(0.0, 1.0),
            ("slope", Some([left, right])) => Solid::Slope(*left as f32, *right as f32),
            ("slope", _) => return Err("`heights` must be two numbers from 0 to 1.".into()),
            _ => return Err("`solid` must be no, full, one way or slope.".into()),
        };
    }
    if let Some(joins) = text(value, "joins") {
        tile.joins = match joins {
            "no" => Joins::No,
            "quarters" => Joins::Quarters,
            "sides" => Joins::Sides,
            "blob" => Joins::Blob,
            _ => return Err("`joins` must be no, quarters, sides or blob.".into()),
        };
    }
    if let Some(with) = value.get("joins_with").and_then(Value::as_array) {
        let names = with.iter().filter_map(Value::as_str);
        tile.joins_with = names.map(String::from).collect();
    }
    let count = |name: &str, usual: u32| {
        let count = value.get(name).and_then(Value::as_u64);
        count.map_or(usual, |count| count.min(1000) as u32)
    };
    tile.frames = count("frames", tile.frames);
    tile.variants = count("variants", tile.variants);
    tile.speed = number(value, "speed").unwrap_or(tile.speed);
    tile.shadow = flag(value, "shadow").or(tile.shadow);
    tile.glows = flag(value, "glows").unwrap_or(tile.glows);
    Ok(())
}

pub fn change_set(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    workspace.refresh();
    let wanted = need(arguments, "tileset")?;
    let image = match text(arguments, "image") {
        Some(image) => {
            let fits = |(kind, name): &(AssetKind, String)| {
                *kind == AssetKind::Image && name.as_str() == image
            };
            if !workspace.assets.iter().any(fits) {
                return Err(format!(
                    "There is no image `{image}`. project_files lists them."
                ));
            }
            Some(image.to_string())
        }
        None => None,
    };
    let known = set_name(workspace, wanted);
    let mut set = match (&known, &image) {
        (Ok(name), _) => (*workspace.document.levels.sets[name]).clone(),
        (Err(_), Some(_)) => Tileset::default(),
        (Err(problem), None) => return Err(format!("{problem} A new one needs an `image`.")),
    };
    if let Some(image) = image {
        set.image = image;
    }
    if let Some(size) = pair(arguments, "tile")? {
        set.tile = size;
    }
    let pixels = |name: &str, usual: u32| {
        let count = arguments.get(name).and_then(Value::as_u64);
        count.map_or(usual, |count| count.min(100_000) as u32)
    };
    set.margin = pixels("margin", set.margin);
    set.gap = pixels("gap", set.gap);
    let mut renames = Vec::new();
    let tiles = arguments.get("tiles").and_then(Value::as_array);
    for value in tiles.into_iter().flatten() {
        let name = need(value, "name")?;
        let index = set.tiles.iter().position(|tile| tile.name == name);
        if flag(value, "remove") == Some(true) {
            let index = index.ok_or_else(|| format!("There is no tile `{name}`."))?;
            set.tiles.remove(index);
            continue;
        }
        let index = match index {
            Some(index) => index,
            None => {
                let at = pair(value, "at")?;
                let at = at.ok_or_else(|| format!("The new tile `{name}` needs `at`."))?;
                set.tiles.push(TileInfo::new(name, at));
                set.tiles.len() - 1
            }
        };
        change_tile(&mut set.tiles[index], value).map_err(|error| format!("`{name}`: {error}"))?;
        if let Some(new) = text(value, "rename") {
            renames.push((name.to_string(), new.to_string()));
        }
    }
    set.check()
        .map_err(|error| format!("Nothing was changed: {error}."))?;
    let name = match known {
        Ok(name) => name,
        Err(_) => {
            let base = safe_name(&file_label(wanted), "tiles");
            workspace.free_name("tiles", &base, TILESET_END)
        }
    };
    let set = std::sync::Arc::new(set);
    workspace.document.levels.sets.insert(name.clone(), set);
    for (from, to) in renames {
        workspace.rename_tile(&name, &from, &to)?;
    }
    let set = workspace.document.levels.sets[&name].clone();
    let mut answer = format!(
        "{name}: tiles of {} by {} pixels from {}.",
        set.tile.0, set.tile.1, set.image
    );
    let images = workspace.live.app.world.resource::<Assets<Image>>();
    let image = images.find(&set.image).and_then(|image| images.get(image));
    if let Some(image) = image {
        let (columns, rows) = set.grid(image.width, image.height);
        let _ = write!(
            answer,
            " The image has {columns} columns and {rows} rows, counted from 0 at the left upper corner."
        );
        for tile in &set.tiles {
            let (wide, high) = tile.cells();
            if tile.at.0 + wide > columns || tile.at.1 + high > rows {
                let _ = write!(
                    answer,
                    " {} needs {wide} by {high} cells from column {}, row {} on, which goes beyond the image.",
                    tile.name, tile.at.0, tile.at.1
                );
            }
        }
    }
    answer.push('\n');
    describe_tiles(&set, &mut answer);
    done(answer)
}
