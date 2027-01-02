//! Paths: how they go, what lies along their sides, and rails on top of them.

use std::f32::consts::TAU;

use glam::{Quat, Vec2, Vec3, Vec4};
use serde::{Deserialize, Serialize};

use super::mesh::Random;
use super::{srgb, Material, Mesh, Vertex};

/// The kinds of edge that [`Mesh::path_edge`] makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum PathEdge {
    #[default]
    /// Field stones of different sizes, half in the ground.
    Stones,
    /// Two rows of cut stones, close together.
    Cobblestones,
    /// Long blades that hang over the path.
    Grass,
    /// A low bank of earth with crumbs on it.
    Dirt,
    /// A bank of shoveled snow.
    Snow,
    /// Splinters of ice.
    Ice,
}

impl PathEdge {
    pub const ALL: [Self; 6] = [
        Self::Stones,
        Self::Cobblestones,
        Self::Grass,
        Self::Dirt,
        Self::Snow,
        Self::Ice,
    ];

    /// What stands for it in the numbers of a ground material, where zero is
    /// no edge. Also in `shaders/surfaces/ground_look.wgsl`.
    pub fn number(self) -> f32 {
        1.0 + self as u32 as f32
    }

    pub fn from_number(number: f32) -> Option<Self> {
        Self::ALL.into_iter().find(|edge| edge.number() == number)
    }

    /// The material that its mesh is made for. Stones and dirt bring their
    /// colors along, so any lit material suits them.
    pub fn material(self) -> Material {
        let mut frozen = Material::snow_ice();
        match self {
            Self::Stones | Self::Cobblestones | Self::Dirt => {
                Material::lit(Vec4::ONE).metallic_roughness(0.0, 0.92)
            }
            Self::Grass => Material::grass(),
            Self::Snow => {
                // Snow on every side, however steep.
                frozen.params.x = 1.6;
                frozen
            }
            Self::Ice => {
                frozen.params.x = 0.05;
                frozen
            }
        }
    }
}

/// How a path goes through a square piece of ground, see
/// [`Material::with_path`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PathShape {
    /// Along X.
    Straight,
    /// From the side at negative X to the one at positive Z.
    Bend,
    /// Along X and along Z.
    Crossing,
}

impl PathShape {
    pub const ALL: [Self; 3] = [Self::Straight, Self::Bend, Self::Crossing];

    /// What stands for it in the numbers of a ground material, where zero is
    /// no path of its own. Also in `shaders/surfaces/ground_look.wgsl`.
    pub fn number(self) -> f32 {
        1.0 + self as u32 as f32
    }

    pub fn from_number(number: f32) -> Option<Self> {
        Self::ALL.into_iter().find(|shape| shape.number() == number)
    }
}

/// Over how many meters banks of dirt and snow run out at both ends.
const BANK_END: f32 = 0.4;

/// A line that is walked in even steps.
struct Walk<'a> {
    line: &'a [Vec2],
    length: f32,
}

impl<'a> Walk<'a> {
    fn new(line: &'a [Vec2]) -> Self {
        let length = line.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
        Self { line, length }
    }

    /// The place this far along, and which way the line goes there.
    fn at(&self, far: f32) -> (Vec2, Vec2) {
        let mut left = far;
        let mut last = (Vec2::ZERO, Vec2::X);
        for pair in self.line.windows(2) {
            let way = pair[1] - pair[0];
            let length = way.length();
            if length <= f32::EPSILON {
                continue;
            }
            last = (pair[1], way / length);
            if left <= length {
                return (pair[0] + last.1 * left, last.1);
            }
            left -= length;
        }
        last
    }

    /// The same, some way to the right, where the path is.
    fn beside(&self, far: f32, right: f32) -> Vec2 {
        let (place, way) = self.at(far);
        place + Vec2::new(-way.y, way.x) * right
    }

    /// Goes up and down along the line, -1 to 1, about once every `every`
    /// meters. It ends as it starts, so that pieces fit together.
    fn uneven(&self, far: f32, every: f32, start: f32) -> f32 {
        let times = (self.length / every).round().max(1.0);
        (far / self.length * times * TAU + start).sin()
    }
}

impl Mesh {
    /// The edge of a path, along a line of X and Z. The path lies at the right
    /// hand of someone who follows the line. It stands on `ground(x, z)`, and
    /// nothing is there where that is `None`. Use it with
    /// [`PathEdge::material`].
    ///
    /// Banks of dirt and snow run out over the last 0.4 meters at both ends, so
    /// let two of them overlap by twice as much where one should go on.
    pub fn path_edge(
        kind: PathEdge,
        line: &[Vec2],
        ground: impl Fn(f32, f32) -> Option<f32>,
    ) -> Self {
        Self::path_edge_as(kind, line, false, &ground)
    }

    /// The same edge for the low-poly style.
    pub fn simple_path_edge(
        kind: PathEdge,
        line: &[Vec2],
        ground: impl Fn(f32, f32) -> Option<f32>,
    ) -> Self {
        Self::path_edge_as(kind, line, true, &ground)
    }

    /// Two rails on wooden sleepers along a line of X and Z, 2 meters wide. Lay
    /// it on a road of gravel, and use it with [`Material::railway`].
    pub fn railway(line: &[Vec2], ground: impl Fn(f32, f32) -> Option<f32>) -> Self {
        Self::railway_as(line, false, &ground)
    }

    /// The same rails for the low-poly style.
    pub fn simple_railway(line: &[Vec2], ground: impl Fn(f32, f32) -> Option<f32>) -> Self {
        Self::railway_as(line, true, &ground)
    }

    fn railway_as(line: &[Vec2], simple: bool, ground: &dyn Fn(f32, f32) -> Option<f32>) -> Self {
        /// From the middle of the track to a rail.
        const RAIL: f32 = 0.6;
        const SLEEPER: f32 = 0.62;
        let mut mesh = Self::default();
        let walk = Walk::new(line);
        if walk.length <= 0.0 {
            return mesh;
        }
        let mut random = Random::new(0xBB67_AE85);
        let count = (walk.length / SLEEPER).round().max(1.0);
        let detail = if simple { 1 } else { 2 };
        for index in 0..count as u32 {
            let far = (index as f32 + 0.5) * walk.length / count;
            let (place, way) = walk.at(far);
            let Some(height) = ground(place.x, place.y) else {
                continue;
            };
            let light = 0.85 + 0.3 * random.next();
            let askew = (random.next() - 0.5) * 0.05;
            mesh.push_stone(
                Vec3::new(place.x, height + 0.02, place.y),
                Vec3::new(0.125, 0.09, 0.93 + 0.07 * random.next()),
                Quat::from_rotation_y(-way.y.atan2(way.x) + askew),
                srgb(0.42, 0.29, 0.20) * light,
                1.0,
                detail,
                &mut random,
            );
        }
        // From the outside at the bottom over the top to the inside.
        let shape: &[(f32, f32)] = if simple {
            &[(-0.05, 0.08), (-0.05, 0.24), (0.05, 0.24), (0.05, 0.08)]
        } else {
            &[
                (-0.075, 0.08),
                (-0.075, 0.115),
                (-0.022, 0.13),
                (-0.022, 0.18),
                (-0.045, 0.195),
                (-0.045, 0.23),
                (-0.033, 0.242),
                (0.033, 0.242),
                (0.045, 0.23),
                (0.045, 0.195),
                (0.022, 0.18),
                (0.022, 0.13),
                (0.075, 0.115),
                (0.075, 0.08),
            ]
        };
        let steps = (walk.length / if simple { 0.8 } else { 0.25 }).ceil() as u32;
        for side in [-RAIL, RAIL] {
            let rows: Vec<Option<Vec<Vec3>>> = (0..=steps)
                .map(|step| {
                    let far = walk.length * step as f32 / steps as f32;
                    let middle = walk.beside(far, side);
                    let height = ground(middle.x, middle.y)?;
                    let place = |(right, up): &(f32, f32)| {
                        let at = walk.beside(far, side + right);
                        Vec3::new(at.x, height + up, at.y)
                    };
                    Some(shape.iter().map(place).collect())
                })
                .collect();
            for pair in rows.windows(2) {
                let [Some(from), Some(to)] = pair else {
                    continue;
                };
                for index in 0..shape.len() - 1 {
                    let corners = [from[index], from[index + 1], to[index], to[index + 1]];
                    let normal = (corners[1] - corners[0])
                        .cross(corners[2] - corners[0])
                        .try_normalize()
                        .unwrap_or(Vec3::Y);
                    // Wheels keep the top bright, the rest is rusty.
                    let color = if shape[index].1.min(shape[index + 1].1) > 0.225 {
                        srgb(0.80, 0.82, 0.86)
                    } else {
                        srgb(0.47, 0.38, 0.33)
                    };
                    let base = mesh.vertices.len() as u32;
                    mesh.vertices
                        .extend(corners.map(|corner| colored(corner, normal, color)));
                    mesh.indices
                        .extend([0, 1, 2, 1, 3, 2].map(|corner| base + corner));
                }
            }
        }
        mesh
    }

    fn path_edge_as(
        kind: PathEdge,
        line: &[Vec2],
        simple: bool,
        ground: &dyn Fn(f32, f32) -> Option<f32>,
    ) -> Self {
        let mut mesh = Self::default();
        let walk = Walk::new(line);
        if walk.length <= 0.0 {
            return mesh;
        }
        let mut random = Random::new(0x6A09_E667 ^ kind as u32);
        let detail = if simple { 1 } else { 2 };
        let on_ground = |place: Vec2| Some(Vec3::new(place.x, ground(place.x, place.y)?, place.y));
        match kind {
            PathEdge::Stones => {
                let mut far = 0.0;
                while far < walk.length {
                    // Mostly middling ones, and now and then a large one.
                    let size = 0.13 + 0.07 * random.next() + 0.11 * random.next().powi(4);
                    far += size;
                    let place = walk.beside(far, (random.next() - 0.5) * 0.14);
                    let gray = 0.42 + 0.26 * random.next();
                    let warm = random.next() * 0.05;
                    let color = srgb(gray + warm, gray + warm * 0.4, gray - warm * 0.4);
                    let reach = Vec3::new(
                        size * (1.0 + 0.3 * random.next()),
                        size * (0.62 + 0.3 * random.next()),
                        size * (0.8 + 0.25 * random.next()),
                    );
                    let turn = Quat::from_rotation_y(random.next() * TAU);
                    if let Some(at) = on_ground(place) {
                        let middle = at + Vec3::Y * reach.y * 0.25;
                        mesh.push_stone(middle, reach, turn, color, 0.0, detail, &mut random);
                    }
                    far += size * (0.95 + 0.5 * random.next().powi(3));
                }
            }
            PathEdge::Cobblestones => {
                for row in 0..2 {
                    // The second row is set off by half a stone.
                    let count = (walk.length / 0.27).round().max(1.0);
                    let step = walk.length / count;
                    for index in 0..count as u32 {
                        let far = (index as f32 + 0.25 + row as f32 * 0.5) * step;
                        let right = row as f32 * 0.2 - 0.1 + (random.next() - 0.5) * 0.02;
                        let gray = 0.40 + 0.16 * random.next();
                        let color = srgb(gray, gray * 0.98, gray * 0.95);
                        let reach =
                            Vec3::new(step * 0.47, 0.13, 0.094) * (0.93 + 0.09 * random.next());
                        let (_, way) = walk.at(far);
                        let turn = Quat::from_rotation_y(-way.y.atan2(way.x))
                            * Quat::from_rotation_z((random.next() - 0.5) * 0.1);
                        if let Some(at) = on_ground(walk.beside(far, right)) {
                            let middle = at + Vec3::Y * (0.0 + 0.025 * random.next());
                            mesh.push_stone(middle, reach, turn, color, 1.0, detail, &mut random);
                        }
                    }
                }
            }
            PathEdge::Grass => {
                let each = if simple { 9.0 } else { 150.0 };
                for _ in 0..(walk.length * each) as u32 {
                    let far = random.next() * walk.length;
                    // Thick at the line, thinner towards the meadow.
                    let right = 0.1 - 0.42 * random.next().powi(2);
                    let (_, way) = walk.at(far);
                    let turn = (random.next() - 0.5) * 2.2;
                    let over = Vec2::new(-way.y, way.x).rotate(Vec2::from_angle(turn));
                    let height = 0.24 + 0.24 * random.next();
                    let lean = height * (0.25 + 0.6 * random.next());
                    let shade = random.next().min(0.999);
                    let Some(root) = on_ground(walk.beside(far, right)) else {
                        continue;
                    };
                    let forward = Vec3::new(over.x, 0.0, over.y);
                    let side = Vec3::new(over.y, 0.0, -over.x);
                    if simple {
                        let root = root - Vec3::Y * 0.05;
                        mesh.push_leaf(root, side * 0.09, forward * lean, height * 1.4, shade);
                    } else {
                        mesh.push_blade(root, side * 0.024, forward, height, lean, shade);
                    }
                }
            }
            PathEdge::Dirt => {
                let color = |high: f32, along: f32| {
                    let light = 0.75 + 0.3 * high + 0.07 * along;
                    srgb(0.40, 0.28, 0.16) * light
                };
                mesh.push_bank(&walk, 0.27, 0.12, simple, &on_ground, color);
                for _ in 0..(walk.length * 7.0) as u32 {
                    let far = random.next() * walk.length;
                    let place = walk.beside(far, (random.next() - 0.45) * 0.6);
                    let size = 0.025 + 0.05 * random.next().powi(2);
                    let light = 0.7 + 0.5 * random.next();
                    let color = srgb(0.42, 0.30, 0.18) * light;
                    let turn = Quat::from_rotation_y(random.next() * TAU);
                    if let Some(at) = on_ground(place) {
                        let lift = 0.09 * (1.0 - (place.distance(walk.at(far).0) / 0.27).min(1.0));
                        let reach = Vec3::new(size, size * 0.8, size);
                        mesh.push_stone(
                            at + Vec3::Y * lift,
                            reach,
                            turn,
                            color,
                            0.0,
                            1,
                            &mut random,
                        );
                    }
                }
            }
            PathEdge::Snow => {
                mesh.push_bank(&walk, 0.42, 0.26, simple, &on_ground, |_, _| Vec4::ONE);
            }
            PathEdge::Ice => {
                let mut far = 0.0;
                while far < walk.length {
                    let size = 0.07 + 0.09 * random.next();
                    let tall = 0.14 + 0.36 * random.next().powi(2);
                    far += size * 0.8;
                    let place = walk.beside(far, (random.next() - 0.5) * 0.2);
                    let lean = Vec2::new(random.next() - 0.5, random.next() - 0.5) * 0.9;
                    let spin = random.next() * TAU;
                    far += size * 0.9;
                    let Some(at) = on_ground(place) else {
                        continue;
                    };
                    // Five sides, a bent top and a tip.
                    let ring = |up: f32, wide: f32| -> [Vec3; 5] {
                        std::array::from_fn(|side| {
                            let angle = spin + side as f32 / 5.0 * TAU;
                            let out = Vec3::new(angle.cos(), 0.0, angle.sin()) * size * wide;
                            at + out + Vec3::new(lean.x * up, up, lean.y * up)
                        })
                    };
                    let (low, high) = (ring(-0.08, 1.0), ring(tall * 0.62, 0.72));
                    let tip = at + Vec3::new(lean.x, 1.0, lean.y) * tall + Vec3::X * size * 0.2;
                    for side in 0..5 {
                        let next = (side + 1) % 5;
                        mesh.push_flat([low[side], high[next], low[next]]);
                        mesh.push_flat([low[side], high[side], high[next]]);
                        mesh.push_flat([high[side], tip, high[next]]);
                    }
                }
            }
        }
        mesh
    }

    /// A long low hill along a walk, `wide` to each side.
    fn push_bank(
        &mut self,
        walk: &Walk,
        wide: f32,
        tall: f32,
        simple: bool,
        on_ground: &dyn Fn(Vec2) -> Option<Vec3>,
        color: impl Fn(f32, f32) -> Vec4,
    ) {
        let (step, columns) = if simple { (0.7, 4) } else { (0.1, 10) };
        let rows = (walk.length / step).ceil() as u32;
        let mut places = Vec::new();
        for row in 0..=rows {
            let far = walk.length * row as f32 / rows as f32;
            let swell = walk.uneven(far, 1.3, 0.4) * 0.5 + walk.uneven(far, 0.55, 2.0) * 0.5;
            let shift = walk.uneven(far, 1.9, 1.0) * wide * 0.18;
            // It runs out into the ground at both ends.
            let end = (far.min(walk.length - far) / BANK_END).clamp(0.0, 1.0);
            let end = end * end * (3.0 - 2.0 * end);
            for column in 0..=columns {
                let across = column as f32 / columns as f32 * 2.0 - 1.0;
                let lumps = walk.uneven(far, 0.33, across * 4.0) * 0.12;
                let high = (1.0 - across * across).max(0.0).powf(0.8);
                let reach = wide * (1.0 + 0.16 * swell) * (0.3 + 0.7 * end);
                let up =
                    tall * high * (0.82 + 0.25 * swell + lumps) * end - tall * (0.4 - 0.2 * end);
                let place = on_ground(walk.beside(far, across * reach + shift));
                let color = color(high, walk.uneven(far, 0.4, across * 7.0));
                places.push(place.map(|place| (place + Vec3::Y * up, color)));
            }
        }
        let stride = columns + 1;
        let base = self.vertices.len() as u32;
        for place in &places {
            let (place, color) = place.unwrap_or((Vec3::ZERO, Vec4::ONE));
            self.vertices.push(colored(place, Vec3::Y, color));
        }
        let first = self.indices.len();
        for row in 0..rows {
            for column in 0..columns {
                let a = row * stride + column;
                let corners = [a, a + 1, a + stride, a + stride + 1];
                if corners
                    .iter()
                    .all(|corner| places[*corner as usize].is_some())
                {
                    let [a, b, c, d] = corners.map(|corner| base + corner);
                    self.indices.extend([a, b, c, b, d, c]);
                }
            }
        }
        self.smooth_normals(base as usize, first);
    }

    /// A stone: a ball whose sides are cut off flat. `square` makes a cut
    /// block with round corners of it.
    #[allow(clippy::too_many_arguments)]
    fn push_stone(
        &mut self,
        middle: Vec3,
        reach: Vec3,
        turn: Quat,
        color: Vec4,
        square: f32,
        detail: u32,
        random: &mut Random,
    ) {
        let cuts: [(Vec3, f32); 7] = std::array::from_fn(|_| {
            let way = Vec3::new(
                random.next() - 0.5,
                random.next() - 0.35,
                random.next() - 0.5,
            );
            (
                way.try_normalize().unwrap_or(Vec3::Y),
                0.7 + 0.22 * random.next(),
            )
        });
        let ball = Self::icosphere(1.0, detail);
        let base = self.vertices.len();
        for vertex in &ball.vertices {
            let way = Vec3::from(vertex.position);
            let round = cuts.iter().fold(1.0, |reach: f32, (cut, at)| {
                let toward = way.dot(*cut);
                if toward > 0.05 {
                    reach.min(at / toward)
                } else {
                    reach
                }
            });
            let block = 1.0 / way.abs().powf(5.0).element_sum().powf(0.2);
            let place = way * (round + (block - round) * square) * reach;
            // A little darker towards the ground.
            let light = 0.82 + 0.18 * way.y;
            self.vertices
                .push(colored(middle + turn * place, Vec3::Y, color * light));
        }
        let first = self.indices.len();
        // Nobody sees what is deep in the ground.
        for corners in ball.indices.as_chunks::<3>().0 {
            let height = |corner: &u32| ball.vertices[*corner as usize].position[1];
            if corners.iter().any(|corner| height(corner) > -0.5) {
                self.indices
                    .extend(corners.iter().map(|corner| base as u32 + corner));
            }
        }
        self.smooth_normals(base, first);
    }

    /// Sets the normals of the vertices from `base` on to the middle of those
    /// of the triangles around them.
    fn smooth_normals(&mut self, base: usize, first_index: usize) {
        let mut sums = vec![Vec3::ZERO; self.vertices.len() - base];
        for corners in self.indices[first_index..].as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|index| corners[index] as usize);
            let [pa, pb, pc] = [a, b, c].map(|index| Vec3::from(self.vertices[index].position));
            let normal = (pb - pa).cross(pc - pa);
            for index in [a, b, c] {
                sums[index - base] += normal;
            }
        }
        for (vertex, sum) in self.vertices[base..].iter_mut().zip(sums) {
            vertex.normal = sum.try_normalize().unwrap_or(Vec3::Y).into();
        }
    }

    /// One triangle that looks flat.
    fn push_flat(&mut self, corners: [Vec3; 3]) {
        let [a, b, c] = corners;
        let normal = (b - a).cross(c - a).try_normalize().unwrap_or(Vec3::Y);
        let base = self.vertices.len() as u32;
        self.vertices
            .extend(corners.map(|corner| Vertex::new(corner, normal, Vec2::ZERO)));
        self.indices.extend([base, base + 1, base + 2]);
    }

    /// A single broad blade of a low-poly tuft.
    fn push_leaf(&mut self, root: Vec3, side: Vec3, lean: Vec3, height: f32, shade: f32) {
        let normal = (lean.normalize_or_zero() + Vec3::Y).normalize();
        let base = self.vertices.len() as u32;
        let tip = root + lean + Vec3::Y * height;
        for (place, up) in [(root + side, 0.1), (root - side, 0.1), (tip, 1.0)] {
            self.vertices
                .push(Vertex::new(place, normal, Vec2::new(shade, up)));
        }
        self.indices.extend([base, base + 1, base + 2]);
    }
}

fn colored(place: Vec3, normal: Vec3, color: Vec4) -> Vertex {
    let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    Vertex {
        color: [byte(color.x), byte(color.y), byte(color.z), 255],
        ..Vertex::new(place, normal, Vec2::ZERO)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rails_lie_on_the_ground_and_face_up() {
        let line = [Vec2::new(-4.0, 0.0), Vec2::new(4.0, 0.0)];
        for mesh in [
            Mesh::railway(&line, |_, _| Some(1.0)),
            Mesh::simple_railway(&line, |_, _| Some(1.0)),
        ] {
            let top = mesh
                .vertices
                .iter()
                .map(|vertex| vertex.position[1])
                .fold(0.0, f32::max);
            assert!((1.2..1.3).contains(&top), "{top}");
            for corners in mesh.indices.as_chunks::<3>().0 {
                let [a, b, c] = [0, 1, 2]
                    .map(|index| Vec3::from(mesh.vertices[corners[index] as usize].position));
                let normal = (b - a).cross(c - a).normalize_or_zero();
                assert!(normal.y > -0.9 || a.y < 1.2, "the top faces down");
            }
        }
        assert!(Mesh::railway(&line, |_, _| None).indices.is_empty());
    }

    #[test]
    fn edges_follow_the_line_and_face_up() {
        let line = [
            Vec2::new(-2.0, 0.0),
            Vec2::new(0.0, 0.0),
            Vec2::new(2.0, 1.0),
        ];
        for kind in PathEdge::ALL {
            for mesh in [
                Mesh::path_edge(kind, &line, |_, _| Some(3.0)),
                Mesh::simple_path_edge(kind, &line, |_, _| Some(3.0)),
            ] {
                assert!(!mesh.indices.is_empty(), "{kind:?}");
                let count = mesh.vertices.len() as u32;
                assert!(mesh.indices.iter().all(|index| *index < count));
                let mut up = 0.0;
                for vertex in &mesh.vertices {
                    let [x, y, z] = vertex.position;
                    assert!((2.6..4.0).contains(&y), "{kind:?} is at {y}");
                    assert!((-2.8..2.8).contains(&x) && (-1.0..2.0).contains(&z));
                    assert!(Vec3::from(vertex.normal).is_normalized());
                }
                for corners in mesh.indices.as_chunks::<3>().0 {
                    let [a, b, c] = [0, 1, 2]
                        .map(|index| Vec3::from(mesh.vertices[corners[index] as usize].position));
                    up += (b - a).cross(c - a).y;
                }
                // Blades have two sides, the rest has to face outwards.
                assert!(kind == PathEdge::Grass || up > 0.0, "{kind:?} faces down");
            }
            assert!(Mesh::path_edge(kind, &line, |_, _| None).indices.is_empty());
        }
    }
}
