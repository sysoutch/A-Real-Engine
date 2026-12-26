//! What new ground can look like.

use real_engine::glam::{IVec3, UVec3, Vec2, Vec3};
use real_engine::render::Material;
use serde::{Deserialize, Serialize};

use crate::noise::{fbm, fbm2, noise};
use crate::volume::{Layer, Volume, DEEP, OPEN, REACH, SIDE, STEPS};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum StartShape {
    #[default]
    Flat,
    Hills,
    /// Two high banks with ledges, and the bed of a river between them.
    Cliffs,
    /// The same, with a rock arch over the river and tunnels in the banks.
    Arch,
}

impl StartShape {
    pub const ALL: [Self; 4] = [Self::Flat, Self::Hills, Self::Cliffs, Self::Arch];

    pub fn name(self) -> &'static str {
        match self {
            Self::Flat => "flat",
            Self::Hills => "hills",
            Self::Cliffs => "cliffs",
            Self::Arch => "arch",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        let name = name.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|shape| shape.name() == name)
    }

    /// How the ground looks. Along rivers there is sand.
    pub fn material(self) -> Material {
        let mut material = Material::terrain();
        if self.has_river() {
            material.params.z = 0.9;
        }
        material
    }

    /// Whether water at height zero belongs to it.
    pub fn has_river(self) -> bool {
        matches!(self, Self::Cliffs | Self::Arch)
    }
}

/// How to make new ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Start {
    pub shape: StartShape,
    /// In blocks of 32 cells.
    pub size: UVec3,
    /// Meters from sample to sample. Smaller is finer and takes more memory.
    pub cell: f32,
    pub seed: u32,
}

impl Default for Start {
    fn default() -> Self {
        Self {
            shape: StartShape::Flat,
            size: UVec3::new(6, 2, 6),
            cell: 0.5,
            seed: 1,
        }
    }
}

/// The parts of a shape that stay the same for every place.
struct Land {
    shape: StartShape,
    seed: u32,
    /// Half of how wide it is.
    reach: f32,
}

/// The higher of two, with a soft edge between them.
fn soft_max(a: f32, b: f32, soft: f32) -> f32 {
    let h = (soft - (a - b).abs()).max(0.0) / soft;
    a.max(b) + h * h * soft * 0.25
}

fn soft_min(a: f32, b: f32, soft: f32) -> f32 {
    -soft_max(-a, -b, soft)
}

fn step(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Land {
    /// Where the middle of the river is.
    fn river(&self, x: f32) -> f32 {
        let turn = self.seed as f32 * 1.7;
        (x * 0.052 + turn).sin() * self.reach * 0.13 + (x * 0.021 + turn).sin() * self.reach * 0.1
    }

    /// Positive inside, roughly in meters.
    fn depth(&self, p: Vec3) -> f32 {
        match self.shape {
            StartShape::Flat => -p.y,
            StartShape::Hills => {
                let flat = Vec2::new(p.x, p.z);
                let broad = fbm2(flat * 0.022, 4, self.seed);
                let small = fbm2(flat * 0.11, 3, self.seed + 9);
                broad * 13.0 + small * 1.1 - p.y
            }
            StartShape::Cliffs => self.banks(p),
            StartShape::Arch => self.arch(p),
        }
    }

    fn banks(&self, p: Vec3) -> f32 {
        let flat = Vec2::new(p.x, p.z);
        // How far from the river, on which side.
        let across = p.z - self.river(p.x);
        let side = if across > 0.0 { 1.0 } else { 0.0 };
        let away = across.abs() + fbm2(flat * 0.06 + side * 40.0, 3, self.seed) * 4.0;
        // The bed, and a beach that rises slowly to both sides.
        let bed = -3.2
            + step(4.0, 11.0, away) * 3.6
            + step(9.0, 24.0, away) * 1.1
            + fbm2(flat * 0.13, 3, self.seed + 3) * 0.35;
        // Banks with a flat top. Hard layers of rock stick out, soft ones are
        // worn away, which makes ledges and overhangs.
        let high = 10.5 + side * 2.5 + fbm2(flat * 0.035 + 9.0, 3, self.seed + 5) * 3.6;
        let bend = p.y + fbm2(flat * 0.05, 2, self.seed + 8) * 2.4;
        let ledges = noise(
            Vec3::new(p.x * 0.05, bend * 0.42, p.z * 0.05),
            self.seed + 11,
        ) * 2.3
            + noise(
                Vec3::new(p.x * 0.09, bend * 1.05, p.z * 0.09),
                self.seed + 12,
            ) * 0.8;
        let chunks = fbm(
            Vec3::new(p.x * 0.14, p.y * 0.08, p.z * 0.14),
            3,
            self.seed + 13,
        ) * 3.2;
        let wall = away - (15.0 + p.y.max(0.0) * 0.18) + ledges + chunks;
        let bank = soft_min(wall, high - p.y, 1.4);
        // Some rocks lie on the beach.
        soft_max(bed - p.y, bank, 1.6)
    }

    fn arch(&self, p: Vec3) -> f32 {
        let mut depth = self.banks(p);
        // A bridge of rock from bank to bank, thicker at its feet.
        let middle = Vec3::new(self.reach * 0.08, 0.0, self.river(self.reach * 0.08));
        let from = p - middle;
        let bumps = fbm(p * 0.16, 3, self.seed + 21);
        let slabs = noise(Vec3::new(p.x * 0.06, p.y * 0.5, p.z * 0.06), self.seed + 22);
        let foot = step(5.0, 17.0, from.z.abs());
        let thick = 4.1 + foot * 3.4 + bumps * 1.9 + slabs * 0.8;
        let top = 10.8 + bumps * 1.2 + foot * 1.4;
        // The hole below it is round.
        let hole = Vec2::new(from.z / 1.12, p.y - 1.6).length() - (7.0 + bumps * 1.1 + slabs * 0.4);
        let wall = thick - from.x.abs();
        let bridge = soft_min(soft_min(wall, top - p.y, 1.6), hole, 1.2);
        let bridge = soft_min(bridge, 21.0 - from.z.abs(), 1.0);
        depth = soft_max(depth, bridge, 2.2);
        for (from, to, wide) in self.tunnels() {
            let way = to - from;
            let along = ((p - from).dot(way) / way.length_squared()).clamp(0.0, 1.0);
            let bow = Vec3::new((along * 5.0).sin() * 1.4, (along * 3.1).sin() * 0.7, 0.0);
            let off = p - (from + way * along + bow);
            // Flat floors, or nobody could walk there.
            let off = Vec3::new(off.x, if off.y < 0.0 { off.y * 1.45 } else { off.y }, off.z);
            let hollow = off.length() - (wide + bumps * 0.6 + slabs * 0.3);
            depth = soft_min(depth, hollow, 0.7);
        }
        depth
    }

    /// Where tunnels go: two into the far bank that meet inside of it, and one
    /// through the near one.
    fn tunnels(&self) -> [(Vec3, Vec3, f32); 3] {
        let at = |x: f32, away: f32, y: f32| Vec3::new(x, y, self.river(x) + away);
        let part = self.reach / 48.0;
        [
            (
                at(-13.0 * part, -13.0, 2.7),
                at(-19.0 * part, -31.0, 3.4),
                2.5,
            ),
            (
                at(-25.0 * part, -13.0, 2.6),
                at(-19.0 * part, -31.0, 3.4),
                2.1,
            ),
            (at(-15.0 * part, 12.0, 2.6), at(-3.0 * part, 34.0, 3.6), 2.4),
        ]
    }
}

/// Where lamps, the river and the player go in ground of this shape.
pub struct Sights {
    pub lamps: Vec<Vec3>,
    pub player: Vec3,
}

/// Places worth knowing in ground with [`StartShape::Arch`].
pub fn sights(start: &Start) -> Sights {
    let land = Land::new(start);
    let lamps = land
        .tunnels()
        .map(|(from, to, _)| from.lerp(to, 0.45) + Vec3::Y * 0.9);
    let x = -4.0;
    Sights {
        lamps: lamps.to_vec(),
        player: Vec3::new(x, 4.0, land.river(x) + 11.0),
    }
}

impl Land {
    fn new(start: &Start) -> Self {
        Self {
            shape: start.shape,
            seed: start.seed,
            reach: start.size.x.max(start.size.z) as f32 * SIDE as f32 * start.cell * 0.5,
        }
    }
}

/// How far below zero the ground goes.
fn below(start: &Start) -> f32 {
    let height = start.size.y as f32 * SIDE as f32 * start.cell;
    match start.shape {
        StartShape::Flat => height * 0.5,
        StartShape::Hills => height * 0.45,
        // The river lies a little below zero, and the banks need room.
        _ => (height * 0.25).max(5.0),
    }
}

pub fn make(start: &Start) -> Volume {
    let land = Land::new(start);
    let depth = |place| land.depth(place);
    shaped(start.size, start.cell, below(start), depth, None)
}

/// Says what lies on the ground at a place.
pub type Paint<'a> = &'a (dyn Fn(Vec3) -> Layer + Sync);

/// Ground of any shape. `depth` says roughly how many meters a place is inside of
/// it, negative outside, and `paint` what lies there. `below` is how far the ground
/// goes down.
pub fn shaped(
    size: UVec3,
    cell: f32,
    below: f32,
    depth: impl Fn(Vec3) -> f32 + Sync,
    paint: Option<Paint>,
) -> Volume {
    let mut volume = Volume::empty(size, cell, below);
    let count = volume.content.len();
    let filled = {
        let volume = &volume;
        real_engine::background::each(count, |index| fill_block(volume, &depth, index))
    };
    for (index, depths) in filled.into_iter().enumerate() {
        volume.samples_mut(index).depth = depths;
        volume.tidy(index);
    }
    if let Some(paint) = paint {
        let (low, cell) = (volume.low(), volume.cell());
        let all = crate::Region {
            low: IVec3::ZERO,
            high: volume.samples(),
        };
        volume.change(all, |sample, depth, old| {
            let is_near = depth > OPEN && depth < DEEP;
            let place = low + sample.as_vec3() * cell;
            (depth, if is_near { paint(place) as u8 } else { old })
        });
    }
    volume
}

fn fill_block(volume: &Volume, depth: &impl Fn(Vec3) -> f32, index: usize) -> Box<[i8]> {
    const WIDE: i32 = SIDE + 2;
    let first = volume.block_at(index) * SIDE;
    let cell = volume.cell();
    // One more on every side, to know how steep it is.
    let mut rough = vec![0.0f32; (WIDE * WIDE * WIDE) as usize];
    let at = |x: i32, y: i32, z: i32| (x + z * WIDE + y * WIDE * WIDE) as usize;
    for y in 0..WIDE {
        for z in 0..WIDE {
            for x in 0..WIDE {
                let place = volume.place(first + IVec3::new(x, y, z) - 1);
                rough[at(x, y, z)] = depth(place);
            }
        }
    }
    let most = volume.samples() - 1;
    let mut depths = Vec::with_capacity((SIDE * SIDE * SIDE) as usize);
    for y in 1..=SIDE {
        for z in 1..=SIDE {
            for x in 1..=SIDE {
                let sample = first + IVec3::new(x, y, z) - 1;
                if sample.x == 0
                    || sample.z == 0
                    || sample.x == most.x
                    || sample.z == most.z
                    || sample.y == most.y
                {
                    depths.push(OPEN);
                    continue;
                }
                if sample.y == 0 {
                    depths.push(DEEP);
                    continue;
                }
                let here = rough[at(x, y, z)];
                let slope = Vec3::new(
                    rough[at(x + 1, y, z)] - rough[at(x - 1, y, z)],
                    rough[at(x, y + 1, z)] - rough[at(x, y - 1, z)],
                    rough[at(x, y, z + 1)] - rough[at(x, y, z - 1)],
                ) / (2.0 * cell);
                // Divided by how fast it changes, it is a distance.
                let distance = here / slope.length().max(0.35) / cell;
                let kept = (distance.clamp(-REACH, REACH) * STEPS).round() as i8;
                depths.push(kept.max(OPEN));
            }
        }
    }
    depths.into()
}

/// Puts one kind of ground everywhere, for tools.
pub fn paint_all(volume: &mut Volume, layer: Layer) {
    let all = crate::Region {
        low: IVec3::ZERO,
        high: volume.samples(),
    };
    volume.change(all, |_, depth, old| {
        let is_near = depth > OPEN && depth < DEEP;
        (depth, if is_near { layer as u8 } else { old })
    });
}
