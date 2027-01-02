//! Puts meshes together from bent sheets, round things and boxes. The same
//! calls make the fine mesh, and one with few flat facets.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use real_engine::prelude::*;
use real_engine::render::Vertex;

/// What a face is covered with. The first ones are one material each, and the
/// others are parts of their pictures: see [`Skin::cover`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Skin {
    /// Smooth paint that mirrors a little, with fine flakes.
    Paint,
    /// Plastic with a fine grain, and what is dark inside.
    Matte,
    /// Polished.
    Metal,
    Glass,
    /// A round lamp.
    Lamp,
    RearLamp,
    /// Windows and lanterns with a warm light behind.
    Candle,
    /// Canvas, seen from both sides.
    Cloth,
    /// Cloth that the wind moves.
    Flag,
    /// The sign of the pirates, cut out.
    Skull,
    /// The blades of a quick propeller.
    Blur,
    /// Painted plates with lines and rivets, which cover airplanes.
    Panel,
    /// Painted cloth over ribs, which covers old airplanes.
    Fabric,
    /// With its grain along it.
    Wood,
    /// Planks beside each other, one for each step of a sheet.
    Planks,

    // In the picture of `Matte`:
    Leather,
    /// Leather that is sewn in folds.
    Quilt,
    /// Smooth wood of small parts.
    Veneer,
    Tread,
    SideWall,
    /// A mesh of six-sided holes.
    Grille,
    NumberPlate,
    /// A round field with a number.
    Number,
    Dial,
    Rope,
    Strap,

    // In the picture of `Metal`:
    Brushed,
    /// Rough from its mold.
    Cast,

    // In the picture of `Lamp`:
    LampBar,
    RearLampBar,
}

pub const SKINS: usize = 15;

/// Those that are a material, in the order of their numbers.
pub const ALL: [Skin; SKINS] = [
    Skin::Paint,
    Skin::Matte,
    Skin::Metal,
    Skin::Glass,
    Skin::Lamp,
    Skin::RearLamp,
    Skin::Candle,
    Skin::Cloth,
    Skin::Flag,
    Skin::Skull,
    Skin::Blur,
    Skin::Panel,
    Skin::Fabric,
    Skin::Wood,
    Skin::Planks,
];

/// How a picture lies on a sheet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lay {
    /// It repeats in both ways.
    Free,
    /// It repeats along the sheet, and every so many steps across it.
    Steps(f32),
    /// It repeats along the sheet, and lies in a band of the picture that is so many
    /// meters high. What is higher begins again at the start of the band.
    Band(f32),
    /// It repeats along the sheet. All rows together fill a band of the picture.
    Across,
    /// A part of the picture covers all of it, as seen along [`Kit::front`].
    Front,
    /// The whole picture from its first to its last corner.
    Whole,
}

/// Which part of which picture covers a face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cover {
    /// The skin whose material it is.
    pub skin: Skin,
    pub lay: Lay,
    /// How many meters the picture is wide, and high where it is not a band. Below
    /// zero turns it around.
    pub meters: Vec2,
    /// From the left and top to the right and bottom of its part of the picture.
    pub from: Vec2,
    pub to: Vec2,
}

impl Skin {
    pub fn cover(self) -> Cover {
        let whole = |lay, wide: f32, high: f32| Cover {
            skin: self,
            lay,
            meters: Vec2::new(wide, high),
            from: Vec2::ZERO,
            to: Vec2::ONE,
        };
        let part = |skin, lay, wide: f32, [left, top, right, bottom]: [f32; 4]| Cover {
            skin,
            lay,
            meters: Vec2::new(wide, 1.0),
            from: Vec2::new(left, top),
            to: Vec2::new(right, bottom),
        };
        let band = |name: Band, lay, wide| {
            let [top, bottom] = name.rows();
            part(Self::Matte, lay, wide, [0.0, top, 1.0, bottom])
        };
        let sign = |left: f32, right: f32| {
            let [top, bottom] = Band::Signs.rows();
            part(Self::Matte, Lay::Front, 1.0, [left, top, right, bottom])
        };
        match self {
            Self::Paint => whole(Lay::Free, 0.5, 0.5),
            Self::Panel => whole(Lay::Free, 1.6, 1.6),
            Self::Fabric => whole(Lay::Free, 0.68, 0.68),
            Self::Wood => whole(Lay::Free, 1.6, 0.8),
            Self::Planks => whole(Lay::Steps(4.0), 1.6, 1.0),
            Self::Cloth | Self::Flag => whole(Lay::Free, 1.28, 1.28),
            Self::Glass | Self::Candle | Self::Skull | Self::Blur => whole(Lay::Whole, 1.0, 1.0),
            Self::Matte => band(Band::Grain, Lay::Band(0.19), 1.0),
            Self::Leather => band(Band::Leather, Lay::Band(0.10), 0.8),
            Self::Quilt => band(Band::Quilt, Lay::Band(0.10), 0.8),
            Self::Veneer => band(Band::Veneer, Lay::Band(0.14), 0.9),
            Self::Tread => band(Band::Tread, Lay::Across, 0.5),
            Self::SideWall => band(Band::SideWall, Lay::Across, -1.0),
            Self::Grille => band(Band::Grille, Lay::Band(0.16), 1.3),
            Self::Rope => band(Band::Rope, Lay::Across, 0.4),
            Self::Strap => band(Band::Strap, Lay::Across, 0.3),
            Self::NumberPlate => sign(0.0, 0.5),
            Self::Number => sign(0.5, 0.625),
            Self::Dial => sign(0.625, 0.75),
            Self::Metal => part(self, Lay::Band(0.20), 0.5, [0.0, 0.01, 1.0, 0.32]),
            Self::Brushed => part(Self::Metal, Lay::Band(0.20), 0.5, [0.0, 0.34, 1.0, 0.65]),
            Self::Cast => part(Self::Metal, Lay::Band(0.20), 0.5, [0.0, 0.67, 1.0, 0.99]),
            Self::Lamp => part(self, Lay::Front, 1.0, [0.0, 0.0, 0.25, 0.5]),
            Self::LampBar => part(Self::Lamp, Lay::Front, 1.0, [0.25, 0.0, 1.0, 0.5]),
            Self::RearLamp => part(self, Lay::Front, 1.0, [0.0, 0.5, 0.25, 1.0]),
            Self::RearLampBar => part(Self::RearLamp, Lay::Front, 1.0, [0.25, 0.5, 1.0, 1.0]),
        }
    }
}

/// The bands in the picture of [`Skin::Matte`], from its top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Band {
    Grain,
    Leather,
    Quilt,
    Veneer,
    Tread,
    SideWall,
    Grille,
    Signs,
    Rope,
    Strap,
}

impl Band {
    /// Each with its height in pixels.
    pub const ALL: [(Self, usize); 10] = [
        (Self::Grain, 192),
        (Self::Leather, 128),
        (Self::Quilt, 128),
        (Self::Veneer, 96),
        (Self::Tread, 128),
        (Self::SideWall, 96),
        (Self::Grille, 80),
        (Self::Signs, 128),
        (Self::Rope, 24),
        (Self::Strap, 24),
    ];
    pub const PIXELS: usize = 1024;

    /// Where it begins and ends, as shares of the picture. A little inside, so that
    /// nothing of its neighbors shows from afar.
    fn rows(self) -> [f32; 2] {
        let mut from = 0;
        for (band, high) in Self::ALL {
            if band == self {
                let edge = if high < 64 { 1.0 } else { 3.0 };
                let share = |row: f32| row / Self::PIXELS as f32;
                return [
                    share(from as f32 + edge),
                    share((from + high) as f32 - edge),
                ];
            }
            from += high;
        }
        [0.0, 1.0]
    }
}

/// A color with what it covers.
pub type Look = (Skin, Vec3);

pub fn matte(shade: f32) -> Look {
    (Skin::Matte, Vec3::splat(shade))
}

/// Which way pictures run along a sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// From column to column.
    Columns,
    /// From row to row.
    Rows,
    /// Around the axis of something turned, but wood grows along it.
    Turned,
}

/// Dust that lies low on a vehicle: where it is thickest and where it ends.
#[derive(Debug, Clone, Copy)]
pub struct Dust {
    pub low: f32,
    pub high: f32,
}

pub struct Kit {
    pub fine: bool,
    pub meshes: [Mesh; SKINS],
    /// What covers painted parts.
    pub coat: Skin,
    /// To the right and up, as one sees signs and lamps.
    pub front: [Vec3; 2],
    pub dust: Option<Dust>,
}

fn bytes(color: Vec3) -> [u8; 4] {
    let [r, g, b] = (color.clamp(Vec3::ZERO, Vec3::ONE) * 255.0 + 0.5).to_array();
    [r as u8, g as u8, b as u8, 255]
}

/// The same for places that are as good as the same.
fn spot(place: Vec3) -> [i32; 3] {
    (place * 4000.0).round().as_ivec3().to_array()
}

/// A value along a line of known ones, without corners.
pub fn curve(known: &[(f32, f32)], at: f32) -> f32 {
    let next = known.iter().position(|(place, _)| *place > at);
    let next = match next {
        Some(0) => return known[0].1,
        None => return known[known.len() - 1].1,
        Some(next) => next,
    };
    let ((from, low), (to, high)) = (known[next - 1], known[next]);
    let part = (at - from) / (to - from);
    let slope = |index: usize| {
        if index == 0 || index + 1 >= known.len() {
            return 0.0;
        }
        let (before, after) = (known[index - 1], known[index + 1]);
        let (left, right) = (known[index].1 - before.1, after.1 - known[index].1);
        // Level at the top of a hill, so it never shoots over.
        if left * right <= 0.0 {
            return 0.0;
        }
        (after.1 - before.1) / (after.0 - before.0)
    };
    let (square, cube) = (part * part, part * part * part);
    let wide = to - from;
    low * (2.0 * cube - 3.0 * square + 1.0)
        + slope(next - 1) * wide * (cube - 2.0 * square + part)
        + high * (3.0 * square - 2.0 * cube)
        + slope(next) * wide * (cube - square)
}

/// So many equal steps from one value to another, both included.
pub fn steps(from: f32, to: f32, count: usize) -> Vec<f32> {
    let part = |step| from + (to - from) * step as f32 / count as f32;
    (0..=count).map(part).collect()
}

impl Kit {
    pub fn new(fine: bool) -> Self {
        Self {
            fine,
            meshes: Default::default(),
            coat: Skin::Paint,
            front: [Vec3::X, Vec3::Y],
            dust: None,
        }
    }

    pub fn coated(self, coat: Skin) -> Self {
        Self { coat, ..self }
    }

    /// How finely something is divided in this version.
    pub fn many(&self, fine: usize, plain: usize) -> usize {
        if self.fine {
            fine
        } else {
            plain
        }
    }

    /// A sheet of `rows` by `columns` faces. `look` says what covers each, or
    /// that there is a hole. It faces away from `inside`. Grain runs from column to
    /// column.
    pub fn sheet(
        &mut self,
        rows: usize,
        columns: usize,
        inside: Vec3,
        place: impl Fn(usize, usize) -> Vec3,
        look: impl Fn(usize, usize) -> Option<Look>,
    ) {
        self.bent([rows, columns], inside, place, look, Way::Columns, 0.0);
    }

    /// The same, with its grain from row to row.
    pub fn upright(
        &mut self,
        rows: usize,
        columns: usize,
        inside: Vec3,
        place: impl Fn(usize, usize) -> Vec3,
        look: impl Fn(usize, usize) -> Option<Look>,
    ) {
        self.bent([rows, columns], inside, place, look, Way::Rows, 0.0);
    }

    /// `start` is how far along its pictures begin, in meters.
    fn bent(
        &mut self,
        [rows, columns]: [usize; 2],
        inside: Vec3,
        place: impl Fn(usize, usize) -> Vec3,
        look: impl Fn(usize, usize) -> Option<Look>,
        way: Way,
        start: f32,
    ) {
        let wide = columns + 1;
        let places: Vec<Vec3> = (0..=rows)
            .flat_map(|row| (0..wide).map(move |column| (row, column)))
            .map(|(row, column)| place(row, column))
            .collect();
        let at = |row: usize, column: usize| row * wide + column;
        // Flat facets keep hard edges, so they need no normals of corners.
        let mut normals: HashMap<[i32; 3], Vec3> = HashMap::new();
        let mut outward = 0.0;
        let mut faces = Vec::with_capacity(rows * columns);
        for row in 0..rows {
            for column in 0..columns {
                let corners = [
                    at(row, column),
                    at(row + 1, column),
                    at(row + 1, column + 1),
                    at(row, column + 1),
                ];
                let [a, b, c, d] = corners.map(|corner| places[corner]);
                let normal = (c - a).cross(d - b);
                outward += normal.dot((a + b + c + d) * 0.25 - inside);
                for corner in [a, b, c, d] {
                    *normals.entry(spot(corner)).or_default() += normal;
                }
                let look = look(row, column).map(|(skin, color)| match skin {
                    Skin::Paint => (self.coat, color),
                    _ => (skin, color),
                });
                faces.push((corners, look));
            }
        }
        let turned = outward < 0.0;
        let lengths = Lengths::of(&places, [rows, columns]);
        let mut laid: Vec<(Skin, Laid)> = Vec::new();
        let mut known: HashMap<(usize, Skin, [u8; 4], usize), u32> = HashMap::new();
        for (index, (corners, look)) in faces.iter().enumerate() {
            let Some((skin, color)) = *look else {
                continue;
            };
            let which = laid.iter().position(|(own, _)| *own == skin);
            let which = which.unwrap_or_else(|| {
                let uses = |row: usize, column: usize| {
                    faces[row * columns + column].1.map(|look| look.0) == Some(skin)
                };
                let new = Laid::new(skin, &lengths, way, start, uses, &places, self.front);
                laid.push((skin, new));
                laid.len() - 1
            });
            let laid = &laid[which].1;
            let (row, column) = (index / columns, index % columns);
            let run = laid.run(row, column);
            let mesh = &mut self.meshes[laid.cover.skin as usize];
            let [a, b, c, d] = corners.map(|corner| {
                let place = places[corner];
                let color = match self.dust.filter(|_| self.fine) {
                    Some(dust) => dust.on(laid.cover.skin, color, place),
                    None => color,
                };
                let color = bytes(color);
                *known.entry((corner, skin, color, run)).or_insert_with(|| {
                    let normal = normals[&spot(place)].normalize_or(Vec3::Y);
                    let normal = if turned { -normal } else { normal };
                    let uv = laid.uv(corner / wide, corner % wide, run, place);
                    let mut vertex = Vertex::new(place, normal, uv);
                    vertex.color = color;
                    mesh.vertices.push(vertex);
                    mesh.vertices.len() as u32 - 1
                })
            });
            match turned {
                false => mesh.indices.extend([a, b, c, a, c, d]),
                true => mesh.indices.extend([a, c, b, a, d, c]),
            }
        }
    }

    /// Something round around a line of places with a radius.
    pub fn tube(&mut self, line: &[(Vec3, f32)], sides: usize, look: Look) {
        let sides = self.many(sides, (sides / 2).max(4));
        let mut right = Vec3::ZERO;
        let mut rings = Vec::new();
        for (index, &(middle, radius)) in line.iter().enumerate() {
            let before = line[index.saturating_sub(1)].0;
            let ahead = (line[(index + 1).min(line.len() - 1)].0 - before).normalize_or(Vec3::Y);
            if index == 0 {
                right = ahead.any_orthonormal_vector();
            }
            right = (right - ahead * right.dot(ahead)).normalize_or(Vec3::X);
            let front = right.cross(ahead);
            rings.push((middle, radius, right, front));
        }
        // Each piece faces away from its own middle.
        let mut start = 0.0;
        for pair in rings.windows(2) {
            let inside = (pair[0].0 + pair[1].0) * 0.5;
            let place = |row: usize, column: usize| {
                let (middle, radius, right, front) = pair[row];
                let turn = column as f32 / sides as f32 * TAU;
                middle + (right * turn.cos() + front * turn.sin()) * radius
            };
            let covers = |_: usize, _: usize| Some(look);
            self.bent([1, sides], inside, place, covers, Way::Rows, start);
            start += pair[0].0.distance(pair[1].0);
        }
    }

    /// Turned like on a potter's wheel: places along an axis and how far from it
    /// the surface is there.
    pub fn turned(
        &mut self,
        foot: Vec3,
        axis: Vec3,
        line: &[(f32, f32)],
        sides: usize,
        look: impl Fn(usize) -> Look,
    ) {
        let right = axis.any_orthonormal_vector();
        let front = axis.cross(right);
        let middle = line.iter().map(|(up, _)| *up).sum::<f32>() / line.len() as f32;
        let place = |row: usize, column: usize| {
            let (up, radius) = line[row];
            let turn = column as f32 / sides as f32 * TAU;
            foot + axis * up + (right * turn.cos() + front * turn.sin()) * radius
        };
        let rows = line.len() - 1;
        let covers = |row: usize, _: usize| Some(look(row));
        let inside = foot + axis * middle;
        self.bent([rows, sides], inside, place, covers, Way::Turned, 0.0);
    }

    /// Something round and hollow that is open along `axis`, such as a rim or
    /// a cup: over its edge and into it. It is seen from the open side.
    pub fn bowl(&mut self, foot: Vec3, axis: Vec3, line: &[(f32, f32)], sides: usize, look: Look) {
        // Seen from far behind, all of it faces the open side.
        let deep = line.iter().map(|(up, out)| up.abs() + out).sum::<f32>() * 20.0;
        let right = axis.any_orthonormal_vector();
        let front = axis.cross(right);
        let place = |row: usize, column: usize| {
            let (up, radius) = line[row];
            let turn = column as f32 / sides as f32 * TAU;
            foot + axis * up + (right * turn.cos() + front * turn.sin()) * radius
        };
        let inside = foot - axis * deep;
        self.sheet(line.len() - 1, sides, inside, place, |_, _| Some(look));
    }

    pub fn ball(&mut self, middle: Vec3, size: Vec3, look: Look) {
        let (rows, sides) = (self.many(8, 4), self.many(14, 7));
        let place = |row: usize, column: usize| {
            let up = row as f32 / rows as f32 * PI;
            let turn = column as f32 / sides as f32 * TAU;
            let out = Vec3::new(up.sin() * turn.cos(), up.cos(), up.sin() * turn.sin());
            middle + out * size
        };
        self.sheet(rows, sides, middle, place, |_, _| Some(look));
    }

    /// A box with edges that catch the light. `turn` is around its middle.
    pub fn block(&mut self, middle: Vec3, size: Vec3, turn: Quat, look: Look) {
        let half = size * 0.5;
        let edge = half.min_element() * if self.fine { 0.3 } else { 0.0 };
        let inner = half - Vec3::splat(edge);
        let sides = [
            (Vec3::X, Vec3::Y, Vec3::Z),
            (Vec3::Y, Vec3::Z, Vec3::X),
            (Vec3::Z, Vec3::X, Vec3::Y),
        ];
        let mut put = |corners: [Vec3; 4]| {
            let place = |row: usize, column: usize| {
                let corner = match (row, column) {
                    (0, 0) => 0,
                    (1, 0) => 1,
                    (1, _) => 2,
                    _ => 3,
                };
                middle + turn * corners[corner]
            };
            // Along the longer side.
            let way = match corners[0].distance(corners[1]) > corners[0].distance(corners[3]) {
                true => Way::Rows,
                false => Way::Columns,
            };
            let covers = |_: usize, _: usize| Some(look);
            let start = spread(middle) * 3.0;
            self.bent([1, 1], middle, place, covers, way, start);
        };
        for (out, across, up) in sides {
            for sign in [-1.0, 1.0] {
                let face = out * half * sign;
                let (across, up) = (across * inner, up * inner);
                put([
                    face - across - up,
                    face + across - up,
                    face + across + up,
                    face - across + up,
                ]);
                // The slanted edge to the next side, along the third way.
                if edge > 0.0 {
                    for other in [-1.0, 1.0] {
                        let low = out * half * sign + across * other;
                        let high = out * inner * sign + across.normalize() * other * half;
                        put([low - up, low + up, high + up, high - up]);
                    }
                }
            }
        }
        if edge > 0.0 {
            for corner in 0..8 {
                let sign = |bit: u32| if corner >> bit & 1 == 0 { 1.0 } else { -1.0 };
                let signs = Vec3::new(sign(0), sign(1), sign(2));
                let [x, y, z] =
                    [Vec3::X, Vec3::Y, Vec3::Z].map(|out| (inner + out * (half - inner)) * signs);
                put([x, y, z, z]);
            }
        }
    }

    /// A round flat plate that looks along `out`.
    pub fn plate(&mut self, middle: Vec3, out: Vec3, radius: f32, sides: usize, look: Look) {
        let sides = self.many(sides, (sides / 2).max(6));
        self.turned(middle, out, &[(0.0, radius), (0.001, 0.0)], sides, |_| look);
    }

    /// A flat sign around `middle`, from there to its right and to its upper edge.
    pub fn sign(&mut self, middle: Vec3, right: Vec3, up: Vec3, look: Look) {
        let place = |row: usize, column: usize| {
            let (x, y) = (column as f32 * 2.0 - 1.0, 1.0 - row as f32 * 2.0);
            middle + right * x + up * y
        };
        let behind = middle - right.cross(up).normalize_or(Vec3::Z);
        let before = self.front;
        self.front = [right.normalize_or(Vec3::X), up.normalize_or(Vec3::Y)];
        self.sheet(1, 1, behind, place, |_, _| Some(look));
        self.front = before;
    }

    /// The finished meshes: hard edges in the plain version.
    pub fn done(self) -> [Mesh; SKINS] {
        let fine = self.fine;
        self.meshes
            .map(|mesh| if fine { mesh } else { faceted(mesh) })
    }
}

/// A value from 0 to 1 that looks random and belongs to a place.
fn spread(place: Vec3) -> f32 {
    let mixed = place.dot(Vec3::new(12.989, 78.233, 37.719)).sin() * 437.58;
    mixed - mixed.floor()
}

impl Dust {
    /// Brown and uneven, and thinner the higher it is.
    fn on(self, skin: Skin, color: Vec3, place: Vec3) -> Vec3 {
        let most = match skin {
            Skin::Paint => 0.30,
            Skin::Matte => 0.07,
            _ => return color,
        };
        let uneven = (place.z * 5.1).sin() * 0.5 + (place.z * 11.7 + place.x * 3.0).sin() * 0.3;
        let high = self.high + uneven * (self.high - self.low) * 0.25;
        let part = ((high - place.y) / (high - self.low)).clamp(0.0, 1.0);
        color.lerp(Vec3::new(0.27, 0.21, 0.145), part * part * most)
    }
}

/// How far the rows and columns of a sheet are from its first ones, in meters.
struct Lengths {
    rows: Vec<f32>,
    columns: Vec<f32>,
    /// The last column lies on the first one.
    closed: bool,
}

impl Lengths {
    fn of(places: &[Vec3], [rows, columns]: [usize; 2]) -> Self {
        let wide = columns + 1;
        let place = |row: usize, column: usize| places[row * wide + column];
        let added = |count: usize, step: &dyn Fn(usize) -> f32| {
            let mut all = vec![0.0];
            for index in 0..count {
                all.push(all[index] + step(index));
            }
            all
        };
        let down = |row: usize| {
            let all = (0..wide).map(|column| place(row, column).distance(place(row + 1, column)));
            all.sum::<f32>() / wide as f32
        };
        let along = |column: usize| {
            let all = (0..=rows).map(|row| place(row, column).distance(place(row, column + 1)));
            all.sum::<f32>() / (rows + 1) as f32
        };
        Self {
            rows: added(rows, &down),
            columns: added(columns, &along),
            closed: columns > 2
                && (0..=rows).all(|row| place(row, 0).distance(place(row, columns)) < 1e-4),
        }
    }
}

/// How the picture of one skin lies on one sheet.
struct Laid {
    cover: Cover,
    is_wall: bool,
    /// Its pictures run from row to row.
    upright: bool,
    /// For every step along and across the picture, where it is there.
    along: Vec<f32>,
    across: Vec<f32>,
    /// Which run every step across belongs to, and where that begins and ends.
    runs: Vec<usize>,
    ends: Vec<[f32; 2]>,
    /// The corners of the sheet, as seen from the front.
    front: [Vec3; 2],
    low: Vec2,
    size: Vec2,
}

impl Laid {
    fn new(
        skin: Skin,
        lengths: &Lengths,
        way: Way,
        start: f32,
        uses: impl Fn(usize, usize) -> bool,
        places: &[Vec3],
        front: [Vec3; 2],
    ) -> Self {
        let cover = skin.cover();
        let upright = match way {
            Way::Columns => false,
            Way::Rows => true,
            Way::Turned => matches!(skin, Skin::Wood | Skin::Veneer | Skin::Fabric),
        };
        let (along, across) = match upright {
            true => (&lengths.rows, &lengths.columns),
            false => (&lengths.columns, &lengths.rows),
        };
        // What goes around ends where the picture does.
        let whole = |line: &[f32], meters: f32, closed: bool| {
            let total = line[line.len() - 1];
            match closed && total > 1e-5 {
                true => (total / meters).abs().round().max(1.0) * meters.signum() / total,
                false => 1.0 / meters,
            }
        };
        let share = whole(along, cover.meters.x, lengths.closed && !upright);
        let first = match lengths.closed && !upright {
            true => 0.0,
            false => start,
        };
        let along = along.iter().map(|far| (first + far) * share).collect();
        let share = match cover.lay {
            Lay::Free => whole(across, cover.meters.y, lengths.closed && upright),
            _ => 1.0,
        };
        let across: Vec<f32> = match cover.lay {
            Lay::Steps(count) => (0..across.len()).map(|step| step as f32 / count).collect(),
            _ => across.iter().map(|far| far * share).collect(),
        };
        let steps = across.len() - 1;
        let others = lengths.rows.len().max(lengths.columns.len()) - 1;
        let is_used = |step: usize| {
            (0..others).any(|other| match upright {
                true => other + 1 < lengths.rows.len() && uses(other, step),
                false => other + 1 < lengths.columns.len() && uses(step, other),
            })
        };
        let (mut runs, mut ends) = (Vec::new(), Vec::<[f32; 2]>::new());
        let mut was_used = false;
        for step in 0..steps {
            let (from, to) = (across[step], across[step + 1]);
            let is_used = is_used(step);
            let fits = match (cover.lay, ends.last()) {
                (_, None) => false,
                (Lay::Band(high), Some([begin, _])) => to - begin <= high,
                (Lay::Across, Some(_)) => is_used && was_used,
                _ => true,
            };
            match ends.last_mut().filter(|_| fits) {
                Some(end) => end[1] = to,
                None => ends.push([from, to]),
            }
            runs.push(ends.len() - 1);
            was_used = is_used;
        }
        let seen = |place: &Vec3| Vec2::new(place.dot(front[0]), -place.dot(front[1]));
        let low = places.iter().map(seen).fold(Vec2::MAX, Vec2::min);
        let high = places.iter().map(seen).fold(Vec2::MIN, Vec2::max);
        Self {
            cover,
            is_wall: skin == Skin::SideWall,
            upright,
            along,
            across,
            runs,
            ends,
            front,
            low,
            size: high - low,
        }
    }

    fn run(&self, row: usize, column: usize) -> usize {
        match self.cover.lay {
            Lay::Band(_) | Lay::Across => self.runs[if self.upright { column } else { row }],
            _ => 0,
        }
    }

    fn uv(&self, row: usize, column: usize, run: usize, place: Vec3) -> Vec2 {
        let Cover { from, to, .. } = self.cover;
        let (along, across) = match self.upright {
            true => (row, column),
            false => (column, row),
        };
        let (x, y) = (self.along[along], self.across[across]);
        match self.cover.lay {
            Lay::Free | Lay::Steps(_) => Vec2::new(x, y),
            Lay::Band(_) | Lay::Across => {
                let [begin, end] = self.ends[run];
                let long = match self.cover.lay {
                    Lay::Band(high) => high.max(end - begin),
                    _ => end - begin,
                };
                let part = ((y - begin) / long.max(1e-6)).clamp(0.0, 1.0);
                // The far side of a wheel, so that one can read both.
                let (x, part) = match self.is_wall && run == 0 {
                    true => (-x, 1.0 - part),
                    false => (x, part),
                };
                Vec2::new(x, from.y + (to.y - from.y) * part)
            }
            Lay::Front => {
                let seen = Vec2::new(place.dot(self.front[0]), -place.dot(self.front[1]));
                let part = |at: f32, low: f32, size: f32| match size > 1e-4 {
                    true => (at - low) / size,
                    false => 0.5,
                };
                let part = Vec2::new(
                    part(seen.x, self.low.x, self.size.x),
                    part(seen.y, self.low.y, self.size.y),
                );
                from + (to - from) * part
            }
            Lay::Whole => {
                let last = |line: &[f32]| (line.len() - 1).max(1) as f32;
                let (columns, rows) = match self.upright {
                    true => (last(&self.across), last(&self.along)),
                    false => (last(&self.along), last(&self.across)),
                };
                Vec2::new(column as f32 / columns, row as f32 / rows)
            }
        }
    }
}

fn faceted(mesh: Mesh) -> Mesh {
    let mut plain = Mesh::default();
    for three in mesh.indices.as_chunks::<3>().0 {
        let corners = [0, 1, 2].map(|corner| mesh.vertices[three[corner] as usize]);
        let [a, b, c] = corners.map(|corner| Vec3::from(corner.position));
        let normal = (b - a).cross(c - a);
        // Points of fans.
        if normal.length_squared() < 1e-14 {
            continue;
        }
        let first = plain.vertices.len() as u32;
        plain.indices.extend([first, first + 1, first + 2]);
        plain.vertices.extend(corners.map(|corner| {
            let mut vertex =
                Vertex::new(corner.position.into(), normal.normalize(), corner.uv.into());
            vertex.color = corner.color;
            vertex
        }));
    }
    plain
}
