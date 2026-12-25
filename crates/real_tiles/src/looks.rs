//! Which picture a tile shows, and the image that all of them are put into for
//! the graphics card.

use std::collections::{BTreeSet, HashMap};
use std::sync::OnceLock;

use real_engine::glam::IVec2;
use real_engine::render::Image;

use crate::tileset::{Joins, TileInfo, Tileset};

/// What goes on around a tile: the top counts 1 and it doubles clockwise.
pub const AROUND: [IVec2; 8] = [
    IVec2::new(0, 1),
    IVec2::new(1, 1),
    IVec2::new(1, 0),
    IVec2::new(1, -1),
    IVec2::new(0, -1),
    IVec2::new(-1, -1),
    IVec2::new(-1, 0),
    IVec2::new(-1, 1),
];

/// Corners only show between two sides that go on.
fn simple(around: u8) -> u8 {
    let has = |bit: u8| around & (1 << (bit % 8)) != 0;
    (0..8)
        .filter(|bit| has(*bit) && (bit % 2 == 0 || (has(bit + 7) && has(bit + 1))))
        .fold(0, |all, bit| all | 1 << bit)
}

struct Shapes {
    /// The number of the shape for everything that can be around.
    number: [u8; 256],
    /// What is around in each of the 47 shapes.
    around: Vec<u8>,
}

fn shapes() -> &'static Shapes {
    static SHAPES: OnceLock<Shapes> = OnceLock::new();
    SHAPES.get_or_init(|| {
        let around: BTreeSet<u8> = (0..=255).map(simple).collect();
        let around: Vec<u8> = around.into_iter().collect();
        let number = std::array::from_fn(|index| {
            let own = simple(index as u8);
            around.iter().position(|other| *other == own).unwrap_or(0) as u8
        });
        Shapes { number, around }
    })
}

/// The shape for what goes on around a tile.
pub fn shape_for(joins: Joins, around: u8) -> u32 {
    match joins {
        Joins::No => 0,
        Joins::Sides => [0, 2, 4, 6]
            .iter()
            .enumerate()
            .map(|(index, bit)| ((around >> bit & 1) as u32) << index)
            .sum(),
        Joins::Quarters | Joins::Blob => shapes().number[around as usize] as u32,
    }
}

/// The cells of the image that a shape is made of, for its left upper, right
/// upper, left lower and right lower quarter. Seen from the first cell.
fn quarters(joins: Joins, shape: u32) -> [(u32, u32); 4] {
    match joins {
        Joins::No => [(0, 0); 4],
        Joins::Sides => [(shape % 4, shape / 4); 4],
        Joins::Blob => [(shape % 8, shape / 8); 4],
        Joins::Quarters => {
            let around = shapes().around[shape as usize];
            let has = |bit: u32| around & (1 << bit) != 0;
            [(0, 6, 7), (0, 2, 1), (4, 6, 5), (4, 2, 3)].map(|(vertical, sideways, corner)| {
                let cell = match (has(vertical), has(sideways)) {
                    (false, false) => 0,
                    (true, false) => 1,
                    (false, true) => 2,
                    (true, true) if !has(corner) => 3,
                    _ => 4,
                };
                (cell, 0)
            })
        }
    }
}

/// The cells of the image that a tile is made of, seen from its first cell: for
/// its left upper, right upper, left lower and right lower quarter.
pub fn parts(joins: Joins, around: u8) -> [(u32, u32); 4] {
    quarters(joins, shape_for(joins, around))
}

/// Where the pictures of one kind of tile are in the [`Sheet`].
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub info: TileInfo,
    /// Its first cell. The frames of a shape follow each other, then come the
    /// other variants of it, then the next shape.
    first: u32,
}

impl Look {
    fn cells(info: &TileInfo) -> u32 {
        info.joins.shapes() * info.frames * info.variants
    }

    /// The cell of the sheet for a tile at a place.
    pub fn cell(&self, around: u8, at: IVec2) -> u32 {
        let shape = shape_for(self.info.joins, around);
        let variant = match self.info.variants {
            1 => 0,
            count => dice(at) % count,
        };
        self.first + (shape * self.info.variants + variant) * self.info.frames
    }
}

/// Always the same number for a place, without a pattern that one can see.
fn dice(at: IVec2) -> u32 {
    let mut all = (at.x as u32).wrapping_mul(0x9e37_79b1) ^ (at.y as u32).wrapping_mul(0x85eb_ca77);
    all = (all ^ all >> 15).wrapping_mul(0x2c1b_3c6d);
    all = (all ^ all >> 12).wrapping_mul(0x297a_2d39);
    all ^ all >> 15
}

/// Every picture of a tileset that a map can show, in one grid. The first cell
/// is always empty.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sheet {
    pub looks: HashMap<String, Look>,
    pub columns: u32,
    pub rows: u32,
    count: u32,
}

/// Images get no larger than this, which every graphics card can show.
const WIDEST: u32 = 2048;

impl Sheet {
    /// With everything that has a name, and `more` that has none.
    pub fn new<'a>(set: &'a Tileset, more: impl IntoIterator<Item = &'a str>) -> Self {
        let mut sheet = Self {
            count: 1,
            ..Self::default()
        };
        let named = set.tiles.iter().map(|tile| tile.name.as_str());
        for name in named.chain(more) {
            let Some(info) = set.info(name) else {
                continue;
            };
            let cells = Look::cells(&info);
            // More do not fit into the numbers that a map has for them.
            if sheet.count + cells > u16::MAX as u32 || sheet.looks.contains_key(name) {
                continue;
            }
            let look = Look {
                info: info.into_owned(),
                first: sheet.count,
            };
            sheet.looks.insert(name.to_string(), look);
            sheet.count += cells;
        }
        sheet.columns = (sheet.count as f32).sqrt().ceil() as u32;
        sheet.columns = sheet.columns.next_power_of_two();
        sheet.rows = sheet.count.div_ceil(sheet.columns).next_power_of_two();
        sheet
    }

    /// Puts all pictures into one image. `source` is laid out like the image of
    /// the tileset, but may have more or fewer pixels. `plain` is the size of
    /// that image, and `empty` what is where the source has nothing.
    pub fn picture(
        &self,
        set: &Tileset,
        source: &Image,
        plain: (u32, u32),
        empty: [u8; 4],
    ) -> Image {
        if source.is_empty() || plain.0 == 0 || plain.1 == 0 {
            return Image::empty(source.nearest);
        }
        let scale = (
            source.width as f32 / plain.0 as f32,
            source.height as f32 / plain.1 as f32,
        );
        let own = (set.tile.0 as f32 * scale.0, set.tile.1 as f32 * scale.1);
        // Smaller copies are only exact if every cell can be halved again and
        // again, so smooth pictures get such a size.
        let fit = |own: f32, count: u32| match source.nearest {
            true => (own.round() as u32).max(1),
            false => {
                let mut size = (own.round() as u32).clamp(1, 512).next_power_of_two();
                while size * count > WIDEST && size > 4 {
                    size /= 2;
                }
                size
            }
        };
        let (wide, high) = (fit(own.0, self.columns), fit(own.1, self.rows));
        let mut image = Image {
            width: self.columns * wide,
            height: self.rows * high,
            rgba: empty.repeat((self.columns * wide * self.rows * high) as usize),
            nearest: source.nearest,
        };
        let step = (own.0 / wide as f32, own.1 / high as f32);
        for look in self.looks.values() {
            let info = &look.info;
            let block = info.joins.cells();
            for index in 0..Look::cells(info) {
                let frame = index % info.frames;
                let variant = index / info.frames % info.variants;
                let shape = index / info.frames / info.variants;
                let parts = quarters(info.joins, shape).map(|(column, row)| {
                    let (x, y) = set.pixel((
                        info.at.0 + frame * block.0 + column,
                        info.at.1 + variant * block.1 + row,
                    ));
                    (x as f32 * scale.0, y as f32 * scale.1)
                });
                let cell = look.first + index;
                let to = (cell % self.columns * wide, cell / self.columns * high);
                for y in 0..high {
                    for x in 0..wide {
                        let quarter = (x * 2 >= wide) as usize + 2 * (y * 2 >= high) as usize;
                        let from = parts[quarter];
                        let area = (
                            from.0 + x as f32 * step.0,
                            from.1 + y as f32 * step.1,
                            step.0,
                            step.1,
                        );
                        let low = ((from.0).round() as u32, (from.1).round() as u32);
                        let high_edge =
                            (low.0 + own.0.round() as u32, low.1 + own.1.round() as u32);
                        if let Some(pixel) = read(source, area, low, high_edge) {
                            let at = ((to.1 + y) * image.width + to.0 + x) as usize * 4;
                            image.rgba[at..at + 4].copy_from_slice(&pixel);
                        }
                    }
                }
                if !source.nearest {
                    bleed(&mut image, to, (wide, high));
                }
            }
        }
        image
    }
}

/// The mean of a part of an image, without the pixels outside of `low` and
/// `high`. `None` outside of the image.
fn read(
    image: &Image,
    (x, y, wide, high): (f32, f32, f32, f32),
    low: (u32, u32),
    top: (u32, u32),
) -> Option<[u8; 4]> {
    let top = (top.0.min(image.width), top.1.min(image.height));
    if low.0 >= top.0 || low.1 >= top.1 {
        return None;
    }
    let pixel = |x: u32, y: u32| {
        let at = (y * image.width + x) as usize * 4;
        [0, 1, 2, 3].map(|channel| image.rgba[at + channel])
    };
    let clamp = |x: i64, y: i64| {
        (
            x.clamp(low.0 as i64, top.0 as i64 - 1) as u32,
            y.clamp(low.1 as i64, top.1 as i64 - 1) as u32,
        )
    };
    let whole = |value: f32| (value - value.round()).abs() < 1e-3;
    if whole(x) && whole(y) && whole(wide - 1.0) && whole(high - 1.0) || image.nearest {
        let (x, y) = clamp(
            (x + wide * 0.5).floor() as i64,
            (y + high * 0.5).floor() as i64,
        );
        return Some(pixel(x, y));
    }
    // Four looks, each between four pixels. Enough for the small steps to the
    // next size that halves well.
    let mut sum = [0.0f32; 4];
    for (right, down) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
        let (x, y) = (x + wide * right - 0.5, y + high * down - 0.5);
        let (left, up) = (x.floor(), y.floor());
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let part = |far: f32, second: i64| if second == 1 { far } else { 1.0 - far };
            let weight = part(x - left, dx) * part(y - up, dy) * 0.25;
            let (x, y) = clamp(left as i64 + dx, up as i64 + dy);
            let [r, g, b, a] = pixel(x, y).map(f32::from);
            let alpha = a / 255.0 * weight;
            for (sum, value) in sum.iter_mut().zip([r * alpha, g * alpha, b * alpha, alpha]) {
                *sum += value;
            }
        }
    }
    let [r, g, b, a] = sum;
    let color = |value: f32| (value / a.max(1e-5)).round().clamp(0.0, 255.0) as u8;
    Some([color(r), color(g), color(b), (a * 255.0).round() as u8])
}

/// Gives clear pixels the color of what is next to them, or edges would get a
/// dark line when they are drawn larger.
fn bleed(image: &mut Image, (left, top): (u32, u32), (wide, high): (u32, u32)) {
    let at = |x: u32, y: u32| (((top + y) * image.width + left + x) * 4) as usize;
    let mut found = Vec::new();
    for y in 0..high {
        for x in 0..wide {
            if image.rgba[at(x, y) + 3] != 0 {
                continue;
            }
            let (mut sum, mut count) = ([0u32; 3], 0);
            for near_y in y.saturating_sub(1)..(y + 2).min(high) {
                for near_x in x.saturating_sub(1)..(x + 2).min(wide) {
                    let near = at(near_x, near_y);
                    if image.rgba[near + 3] != 0 {
                        for (sum, value) in sum.iter_mut().zip(&image.rgba[near..near + 3]) {
                            *sum += *value as u32;
                        }
                        count += 1;
                    }
                }
            }
            if count > 0 {
                found.push((at(x, y), sum.map(|sum| (sum / count) as u8)));
            }
        }
    }
    for (at, color) in found {
        image.rgba[at..at + 3].copy_from_slice(&color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_47_shapes() {
        assert_eq!(shapes().around.len(), 47);
        assert_eq!(shape_for(Joins::Blob, 0), 0);
        assert_eq!(shape_for(Joins::Blob, 255), 46);
        // A corner without its two sides does not matter.
        assert_eq!(shape_for(Joins::Blob, 0b10), 0);
        assert_eq!(shape_for(Joins::Sides, 0b101), 3);
    }

    #[test]
    fn shapes_are_put_together_from_quarters() {
        // Five cells of 4 by 4 pixels, each of one color.
        let mut source = Image {
            width: 20,
            height: 4,
            rgba: Vec::new(),
            nearest: true,
        };
        for _ in 0..4 {
            for x in 0..20u8 {
                source.rgba.extend([x / 4 * 10 + 10, 0, 0, 255]);
            }
        }
        let mut tile = TileInfo::new("grass", (0, 0));
        tile.joins = Joins::Quarters;
        let set = Tileset {
            tile: (4, 4),
            tiles: vec![tile],
            ..Default::default()
        };
        let sheet = Sheet::new(&set, []);
        let image = sheet.picture(&set, &source, (20, 4), [0; 4]);
        // Goes on to the right, below, and between those two.
        let cell = sheet.looks["grass"].cell(0b11100, IVec2::ZERO);
        let corner = |x: u32, y: u32| {
            let (x, y) = (cell % sheet.columns * 4 + x, cell / sheet.columns * 4 + y);
            image.rgba[((y * image.width + x) * 4) as usize]
        };
        assert_eq!(
            [corner(0, 0), corner(3, 0), corner(0, 3), corner(3, 3)],
            [10, 30, 20, 50]
        );
        // The first cell shows nothing.
        assert_eq!(image.rgba[3], 0);
    }
}
