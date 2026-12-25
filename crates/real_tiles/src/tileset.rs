//! What tiles there are: where they are in an image, what they do, and how they
//! join the same ones next to them.

use std::borrow::Cow;
use std::fmt::Write;

use serde::{Deserialize, Serialize};

/// What a tile is to figures and things.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum Solid {
    /// Only a picture.
    #[default]
    No,
    /// All of it.
    Full,
    /// Figures jump up through it and stand on it.
    OneWay,
    /// The heights of its left and right side, from 0 to 1. `Slope(0.0, 1.0)`
    /// goes up to the right.
    Slope(f32, f32),
}

/// How a tile chooses its shape by the same ones around it. All need cells next
/// to the first one in the image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Joins {
    /// It always looks the same.
    #[default]
    No,
    /// Five cells in a row, from which every shape is put together in quarters:
    /// one that stands alone, one with only its left and right edge, one with
    /// only its upper and lower edge, one with only its four inner corners, and
    /// one without edges.
    Quarters,
    /// Four by four cells. Those that go on to the top count 1, to the right 2,
    /// to the bottom 4 and to the left 8.
    Sides,
    /// All 47 shapes in rows of eight, for edges and corners. They are ordered
    /// by what goes on around them, where the top counts 1 and it doubles with
    /// every step around, clockwise. Corners only count between two sides.
    Blob,
}

impl Joins {
    /// How many cells in the image belong to one tile.
    pub fn cells(self) -> (u32, u32) {
        match self {
            Self::No => (1, 1),
            Self::Quarters => (5, 1),
            Self::Sides => (4, 4),
            Self::Blob => (8, 6),
        }
    }

    /// How many shapes there are.
    pub fn shapes(self) -> u32 {
        match self {
            Self::No => 1,
            Self::Sides => 16,
            Self::Quarters | Self::Blob => 47,
        }
    }
}

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

fn one() -> u32 {
    1
}

fn is_one(count: &u32) -> bool {
    *count == 1
}

fn usual_speed() -> f32 {
    TileInfo::SPEED
}

fn is_usual(speed: &f32) -> bool {
    *speed == TileInfo::SPEED
}

/// One kind of tile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TileInfo {
    pub name: String,
    /// The column and the row of its first cell, from the top left.
    pub at: (u32, u32),
    #[serde(default, skip_serializing_if = "is_default")]
    pub solid: Solid,
    #[serde(default, skip_serializing_if = "is_default")]
    pub joins: Joins,
    /// The names of others that count as the same when it chooses its shape.
    #[serde(default, skip_serializing_if = "is_default")]
    pub joins_with: Vec<String>,
    /// How many pictures its movement has. They follow to the right.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub frames: u32,
    /// Pictures per second.
    #[serde(default = "usual_speed", skip_serializing_if = "is_usual")]
    pub speed: f32,
    /// How many looks it has, one below the other. Each place gets one of them.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub variants: u32,
    /// Holds up the light of a 2D light. Solid tiles do that without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow: Option<bool>,
    /// Shines by itself: 2D lights do not matter to it.
    #[serde(default, skip_serializing_if = "is_default")]
    pub glows: bool,
}

impl TileInfo {
    pub const SPEED: f32 = 6.0;
    pub const MOST_FRAMES: u32 = 16;
    pub const MOST_SPEED: f32 = 30.0;
    pub const MOST_VARIANTS: u32 = 16;

    pub fn new(name: impl Into<String>, at: (u32, u32)) -> Self {
        Self {
            name: name.into(),
            at,
            solid: Solid::No,
            joins: Joins::No,
            joins_with: Vec::new(),
            frames: 1,
            speed: Self::SPEED,
            variants: 1,
            shadow: None,
            glows: false,
        }
    }

    pub fn casts_shadow(&self) -> bool {
        self.shadow
            .unwrap_or(matches!(self.solid, Solid::Full | Solid::Slope(..)))
    }

    /// Whether it counts as the same as another one next to it.
    pub fn joins_to(&self, other: &str) -> bool {
        self.name == other || self.joins_with.iter().any(|name| name == other)
    }

    /// How many columns and rows of cells all its pictures take.
    pub fn cells(&self) -> (u32, u32) {
        let (wide, high) = self.joins.cells();
        (wide * self.frames.max(1), high * self.variants.max(1))
    }
}

/// An image with tiles in it, and what they do.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tileset {
    /// Its pixel-art version ("x_pixel.png") and its normal map
    /// ("x_normal.png") are used like those of sprites.
    pub image: String,
    /// The size of a tile in pixels.
    pub tile: (u32, u32),
    /// Pixels around all tiles.
    #[serde(default)]
    pub margin: u32,
    /// Pixels between tiles.
    #[serde(default)]
    pub gap: u32,
    #[serde(default)]
    pub tiles: Vec<TileInfo>,
}

impl Default for Tileset {
    fn default() -> Self {
        Self {
            image: String::new(),
            tile: (32, 32),
            margin: 0,
            gap: 0,
            tiles: Vec::new(),
        }
    }
}

impl Tileset {
    pub fn from_ron(text: &str) -> Result<Self, String> {
        let set: Self = ron::from_str(text).map_err(|error| error.to_string())?;
        set.check()?;
        Ok(set)
    }

    pub fn check(&self) -> Result<(), String> {
        if !(1..=512).contains(&self.tile.0) || !(1..=512).contains(&self.tile.1) {
            return Err("a tile has 1 to 512 pixels on each side".into());
        }
        if self.margin > 1024 || self.gap > 1024 {
            return Err("the margin and the gap have at most 1024 pixels".into());
        }
        for (index, tile) in self.tiles.iter().enumerate() {
            let name = &tile.name;
            check_name(name)?;
            if self.tiles[..index].iter().any(|other| other.name == *name) {
                return Err(format!("there are two tiles called `{name}`"));
            }
            if !(1..=TileInfo::MOST_FRAMES).contains(&tile.frames) {
                let most = TileInfo::MOST_FRAMES;
                return Err(format!("`{name}` can have 1 to {most} frames"));
            }
            if !(1..=TileInfo::MOST_VARIANTS).contains(&tile.variants) {
                let most = TileInfo::MOST_VARIANTS;
                return Err(format!("`{name}` can have 1 to {most} variants"));
            }
            if !(tile.speed >= 0.0 && tile.speed <= TileInfo::MOST_SPEED) {
                let most = TileInfo::MOST_SPEED;
                return Err(format!("the speed of `{name}` can be 0 to {most}"));
            }
            if let Solid::Slope(left, right) = tile.solid {
                let good = |height: f32| (0.0..=1.0).contains(&height);
                if !good(left) || !good(right) || left + right <= 0.0 {
                    return Err(format!("the heights of `{name}` go from 0 to 1"));
                }
            }
            if tile.at.0.max(tile.at.1) > 4096 {
                return Err(format!("`{name}` is outside of any image"));
            }
        }
        Ok(())
    }

    /// One line for every tile.
    pub fn to_ron(&self) -> String {
        let text = |value: &str| ron::to_string(value).unwrap_or_default();
        let mut out = String::from("(\n");
        let _ = writeln!(out, "    image: {},", text(&self.image));
        let _ = writeln!(out, "    tile: ({}, {}),", self.tile.0, self.tile.1);
        if self.margin > 0 {
            let _ = writeln!(out, "    margin: {},", self.margin);
        }
        if self.gap > 0 {
            let _ = writeln!(out, "    gap: {},", self.gap);
        }
        out.push_str("    tiles: [\n");
        let style = ron::ser::PrettyConfig::new()
            .depth_limit(0)
            .struct_names(false);
        for tile in &self.tiles {
            let line = ron::ser::to_string_pretty(tile, style.clone()).unwrap_or_default();
            let _ = writeln!(out, "        {line},");
        }
        out.push_str("    ],\n)\n");
        out
    }

    /// A tile by its name, or by its column and row in the image, "3,1". Those
    /// without a name are only pictures.
    pub fn info(&self, name: &str) -> Option<Cow<'_, TileInfo>> {
        if let Some(tile) = self.tiles.iter().find(|tile| tile.name == name) {
            return Some(Cow::Borrowed(tile));
        }
        let at = place_of(name)?;
        Some(Cow::Owned(TileInfo::new(name, at)))
    }

    /// How many columns and rows fit into an image of this size.
    pub fn grid(&self, width: u32, height: u32) -> (u32, u32) {
        let fit = |all: u32, tile: u32| {
            let inside = (all + self.gap).saturating_sub(2 * self.margin);
            inside / (tile + self.gap).max(1)
        };
        (fit(width, self.tile.0), fit(height, self.tile.1))
    }

    /// The left upper pixel of a cell.
    pub fn pixel(&self, (column, row): (u32, u32)) -> (u32, u32) {
        (
            self.margin + column * (self.tile.0 + self.gap),
            self.margin + row * (self.tile.1 + self.gap),
        )
    }

    /// The tile with a name that a cell of the image belongs to.
    pub fn tile_at(&self, (column, row): (u32, u32)) -> Option<usize> {
        self.tiles.iter().position(|tile| {
            let (wide, high) = tile.cells();
            let inside = |at: u32, from: u32, count: u32| at >= from && at < from + count;
            inside(column, tile.at.0, wide) && inside(row, tile.at.1, high)
        })
    }

    /// How high a tile is for its width.
    pub fn aspect(&self) -> f32 {
        self.tile.1 as f32 / self.tile.0.max(1) as f32
    }
}

/// "3,1" as column and row.
pub fn place_of(name: &str) -> Option<(u32, u32)> {
    let (column, row) = name.split_once(',')?;
    let read = |text: &str| {
        let digits = !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit());
        text.parse().ok().filter(|n| digits && *n < 4096)
    };
    Some((read(column)?, read(row)?))
}

/// Names stand in the text of maps, together with how a tile is turned.
pub fn check_name(name: &str) -> Result<(), String> {
    let good = |c: char| c.is_alphanumeric() || " _-".contains(c);
    let whole = !name.is_empty() && name.trim() == name && name.chars().all(good);
    match whole {
        true => Ok(()),
        false => Err(format!(
            "`{name}` cannot be the name of a tile: use letters, digits, spaces, - and _"
        )),
    }
}
