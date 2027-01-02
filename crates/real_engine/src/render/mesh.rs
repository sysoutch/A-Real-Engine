use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};

use super::Skin;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// Linear. Multiplied with the color of lit materials.
    pub color: [u8; 4],
}

impl Vertex {
    pub fn new(position: Vec3, normal: Vec3, uv: Vec2) -> Self {
        Self {
            position: position.into(),
            normal: normal.into(),
            uv: uv.into(),
            color: [255; 4],
        }
    }
}

/// Triangles, counter-clockwise when seen from the front.
#[derive(Debug, Clone, Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    /// For characters that move.
    pub skin: Option<Skin>,
    /// What heat did to every vertex, for [`Surface::Melt`]. Empty otherwise.
    ///
    /// [`Surface::Melt`]: super::Surface::Melt
    pub heat: Vec<[u8; 4]>,
    /// More numbers for every vertex, for a
    /// [`ShaderProgram`](super::ShaderProgram): as many vectors each as it
    /// asks for, one vertex after the other. Empty otherwise.
    pub extras: Vec<[f32; 4]>,
}

impl Mesh {
    pub fn cuboid(size: Vec3) -> Self {
        let mut mesh = Self::default();
        let half = size * 0.5;
        for normal in [
            Vec3::X,
            Vec3::NEG_X,
            Vec3::Y,
            Vec3::NEG_Y,
            Vec3::Z,
            Vec3::NEG_Z,
        ] {
            let up = if normal.y == 0.0 { Vec3::Y } else { Vec3::Z };
            let right = up.cross(normal);
            let base = mesh.vertices.len() as u32;
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                mesh.vertices.push(Vertex::new(
                    (normal + right * x + up * y) * half,
                    normal,
                    Vec2::new(x * 0.5 + 0.5, 0.5 - y * 0.5),
                ));
            }
            mesh.indices
                .extend([0, 1, 2, 0, 2, 3].map(|index| base + index));
        }
        mesh
    }

    pub fn sphere(radius: f32) -> Self {
        const RINGS: u32 = 24;
        const SEGMENTS: u32 = 48;
        let mut mesh = Self::default();
        for ring in 0..=RINGS {
            let v = ring as f32 / RINGS as f32;
            let (ring_sin, ring_cos) = (v * PI).sin_cos();
            for segment in 0..=SEGMENTS {
                let u = segment as f32 / SEGMENTS as f32;
                let (sin, cos) = (u * TAU).sin_cos();
                let normal = Vec3::new(ring_sin * cos, ring_cos, -ring_sin * sin);
                mesh.vertices
                    .push(Vertex::new(normal * radius, normal, Vec2::new(u, v)));
            }
        }
        mesh.push_grid_indices(SEGMENTS, RINGS);
        mesh
    }

    /// A ball of even triangles: 20 of them, and four times as many for every
    /// step of `detail`.
    pub fn icosphere(radius: f32, detail: u32) -> Self {
        let t = (1.0 + 5.0f32.sqrt()) / 2.0;
        let mut points: Vec<Vec3> = [
            (-1.0, t, 0.0),
            (1.0, t, 0.0),
            (-1.0, -t, 0.0),
            (1.0, -t, 0.0),
            (0.0, -1.0, t),
            (0.0, 1.0, t),
            (0.0, -1.0, -t),
            (0.0, 1.0, -t),
            (t, 0.0, -1.0),
            (t, 0.0, 1.0),
            (-t, 0.0, -1.0),
            (-t, 0.0, 1.0),
        ]
        .map(|point| Vec3::from(point).normalize())
        .to_vec();
        let mut triangles: Vec<[u32; 3]> = vec![
            [0, 11, 5],
            [0, 5, 1],
            [0, 1, 7],
            [0, 7, 10],
            [0, 10, 11],
            [1, 5, 9],
            [5, 11, 4],
            [11, 10, 2],
            [10, 7, 6],
            [7, 1, 8],
            [3, 9, 4],
            [3, 4, 2],
            [3, 2, 6],
            [3, 6, 8],
            [3, 8, 9],
            [4, 9, 5],
            [2, 4, 11],
            [6, 2, 10],
            [8, 6, 7],
            [9, 8, 1],
        ];
        for _ in 0..detail {
            // Neighbors share the corner between them.
            let mut known = HashMap::new();
            let mut middle = |a: u32, b: u32| {
                *known.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    points.push((points[a as usize] + points[b as usize]).normalize());
                    points.len() as u32 - 1
                })
            };
            triangles = triangles
                .into_iter()
                .flat_map(|[a, b, c]| {
                    let (ab, bc, ca) = (middle(a, b), middle(b, c), middle(c, a));
                    [[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]
                })
                .collect();
        }
        let vertices = points.iter().map(|point| {
            let uv = Vec2::new(point.x.atan2(point.z) / TAU + 0.5, point.y.acos() / PI);
            Vertex::new(*point * radius, *point, uv)
        });
        Self {
            vertices: vertices.collect(),
            indices: triangles.concat(),
            skin: None,
            heat: Vec::new(),
            extras: Vec::new(),
        }
    }

    /// Whether a triangle fades from one color to another. Never true for
    /// characters, which [`Mesh::faceted`] would leave without their bones.
    pub fn has_blended_colors(&self) -> bool {
        self.skin.is_none()
            && self.indices.as_chunks::<3>().0.iter().any(|three| {
                let [a, b, c] = [0, 1, 2].map(|i| self.vertices[three[i] as usize].color);
                a != b || b != c
            })
    }

    /// How many vectors every vertex has in [`Mesh::extras`].
    pub(super) fn extras_each(&self) -> usize {
        match self.vertices.len() {
            0 => 0,
            count => self.extras.len() / count,
        }
    }

    /// The same shape with flat triangles of one color each: every triangle
    /// takes its color and its place in a texture from its middle.
    pub fn faceted(&self) -> Self {
        let mut flat = Self::default();
        let extras = self.extras_each();
        for three in self.indices.as_chunks::<3>().0 {
            for &index in three {
                let start = index as usize * extras;
                flat.extras
                    .extend_from_slice(&self.extras[start..start + extras]);
            }
            let corners = [0, 1, 2].map(|index| self.vertices[three[index] as usize]);
            let [a, b, c] = corners.map(|corner| Vec3::from(corner.position));
            let normal = (b - a).cross(c - a).normalize_or(Vec3::Y);
            let uv = corners
                .map(|corner| Vec2::from(corner.uv))
                .iter()
                .sum::<Vec2>()
                / 3.0;
            let color = [0, 1, 2, 3].map(|part| {
                let sum: u32 = corners.iter().map(|corner| corner.color[part] as u32).sum();
                (sum / 3) as u8
            });
            for corner in corners {
                flat.indices.push(flat.vertices.len() as u32);
                flat.vertices.push(Vertex {
                    normal: normal.into(),
                    uv: uv.into(),
                    color,
                    ..corner
                });
            }
        }
        flat
    }

    /// A cylinder standing along Y, with flat ends.
    pub fn cylinder(radius: f32, height: f32) -> Self {
        let (y, up) = (height * 0.5, Vec2::Y);
        // The rim is listed twice to keep a hard edge.
        Self::lathe(&[
            (Vec2::new(0.0, y), up),
            (Vec2::new(radius, y), up),
            (Vec2::new(radius, y), Vec2::X),
            (Vec2::new(radius, -y), Vec2::X),
            (Vec2::new(radius, -y), -up),
            (Vec2::new(0.0, -y), -up),
        ])
    }

    /// A round tube around Z. `radius` is how far its middle is from the center,
    /// `thick` how far its outside is from that, and `sides` how many it has
    /// around its hole and around the tube.
    pub fn ring(radius: f32, thick: f32, sides: [u32; 2]) -> Self {
        let [around, tube] = sides.map(|count| count.max(3));
        let mut mesh = Self::default();
        for row in 0..=around {
            let along = row as f32 / around as f32;
            let out = Vec2::from_angle(along * TAU);
            for column in 0..=tube {
                let part = column as f32 / tube as f32;
                let (sin, cos) = (part * TAU).sin_cos();
                let normal = (out * cos).extend(sin);
                let place = (out * radius).extend(0.0) + normal * thick;
                let uv = Vec2::new(along, part);
                mesh.vertices.push(Vertex::new(place, normal, uv));
                if row < around && column < tube {
                    let corner = row * (tube + 1) + column;
                    let next = corner + tube + 1;
                    mesh.indices
                        .extend([corner, next, next + 1, corner, next + 1, corner + 1]);
                }
            }
        }
        mesh
    }

    /// A cylinder with round ends. `height` includes them.
    pub fn capsule(radius: f32, height: f32) -> Self {
        Self::capsule_with(radius, height, 10, Self::SEGMENTS)
    }

    /// A capsule of few triangles, for the low-poly style.
    pub fn simple_capsule(radius: f32, height: f32) -> Self {
        Self::capsule_with(radius, height, 2, 8).faceted()
    }

    fn capsule_with(radius: f32, height: f32, steps: u32, segments: u32) -> Self {
        let straight = (height * 0.5 - radius).max(0.0);
        let profile: Vec<_> = (0..=2 * steps + 1)
            .map(|index| {
                let lower = index > steps;
                let step = index - lower as u32;
                let (sin, cos) = (step as f32 / (2 * steps) as f32 * PI).sin_cos();
                let normal = Vec2::new(sin, cos);
                let shift = if lower { -straight } else { straight };
                (normal * radius + Vec2::Y * shift, normal)
            })
            .collect();
        Self::lathe_with(&profile, segments)
    }

    /// How many sides round things have.
    const SEGMENTS: u32 = 32;

    /// Turns an outline of (point, normal) around the Y axis, top to bottom.
    fn lathe(profile: &[(Vec2, Vec2)]) -> Self {
        Self::lathe_with(profile, Self::SEGMENTS)
    }

    fn lathe_with(profile: &[(Vec2, Vec2)], segments: u32) -> Self {
        let mut mesh = Self::default();
        let rows = profile.len() as u32 - 1;
        for (row, (point, normal)) in profile.iter().enumerate() {
            for segment in 0..=segments {
                let u = segment as f32 / segments as f32;
                let (sin, cos) = (u * TAU).sin_cos();
                let turn = |v: Vec2| Vec3::new(v.x * cos, v.y, -v.x * sin);
                mesh.vertices.push(Vertex::new(
                    turn(*point),
                    turn(*normal),
                    Vec2::new(u, row as f32 / rows as f32),
                ));
            }
        }
        mesh.push_grid_indices(segments, rows);
        mesh
    }

    /// A flat square facing up.
    pub fn plane(size: f32, divisions: u32) -> Self {
        Self::terrain(size, divisions, |_, _| 0.0)
    }

    /// A square whose height comes from `height(x, z)`.
    pub fn terrain(size: f32, divisions: u32, height: impl Fn(f32, f32) -> f32) -> Self {
        let divisions = divisions.max(1);
        let step = size / divisions as f32;
        let mut mesh = Self::default();
        for row in 0..=divisions {
            for column in 0..=divisions {
                let x = column as f32 * step - size * 0.5;
                let z = row as f32 * step - size * 0.5;
                let e = step * 0.5;
                let normal = Vec3::new(
                    height(x - e, z) - height(x + e, z),
                    2.0 * e,
                    height(x, z - e) - height(x, z + e),
                );
                mesh.vertices.push(Vertex::new(
                    Vec3::new(x, height(x, z), z),
                    normal.normalize(),
                    Vec2::new(column as f32, row as f32) / divisions as f32,
                ));
            }
        }
        mesh.push_grid_indices(divisions, divisions);
        mesh
    }

    /// Empty, with room for so many blades of grass and the flowers among them.
    fn with_room_for_blades(count: usize) -> Self {
        // A blade has 7 and 15 of them, and a flower more.
        const EACH: [usize; 2] = [8, 17];
        Self {
            vertices: Vec::with_capacity(count * EACH[0]),
            indices: Vec::with_capacity(count * EACH[1]),
            ..Default::default()
        }
    }

    /// Grass blades scattered over a square, standing on `ground(x, z)`.
    /// Blades where `ground` returns `None` are left out.
    ///
    /// Flowers stand among the blades, one for about every 45 of them. How
    /// many of those show is up to the material, see `Material::grass`.
    pub fn grass(
        size: f32,
        blades: u32,
        blade_height: f32,
        ground: impl Fn(f32, f32) -> Option<f32>,
    ) -> Self {
        let mut mesh = Self::with_room_for_blades(blades as usize);
        let mut random = Random(0x9E37_79B9);
        for _ in 0..blades {
            let x = (random.next() - 0.5) * size;
            let z = (random.next() - 0.5) * size;
            let angle = random.next() * TAU;
            let height = blade_height * (0.6 + 0.7 * random.next());
            let lean = height * 0.45 * random.next();
            let shade = random.next().min(0.999);
            let Some(y) = ground(x, z) else {
                continue;
            };
            let side = Vec3::new(angle.cos(), 0.0, angle.sin()) * blade_height * 0.055;
            let forward = Vec3::new(-angle.sin(), 0.0, angle.cos());
            // A little below the ground, or on a slope one side of the root
            // would hang in the air.
            let root = Vec3::new(x, y - blade_height * 0.09, z);
            mesh.push_blade(root, side, forward, height, lean, shade);
        }
        // Their own random numbers, so that the blades stay where they were.
        let mut random = Random(0x51ED_270B);
        for _ in 0..blades / 45 {
            let x = (random.next() - 0.5) * size;
            let z = (random.next() - 0.5) * size;
            let height = blade_height * (0.95 + 0.6 * random.next());
            let lean = random.next() * TAU;
            let Some(y) = ground(x, z) else {
                continue;
            };
            let root = Vec3::new(x, y, z);
            let facing = (Vec3::Y + Vec3::new(lean.cos(), 0.0, lean.sin()) * 0.45).normalize();
            mesh.push_flower(root, height, facing, blade_height * 0.17, &mut random);
        }
        mesh
    }

    /// Grass blades and flowers that stand on the given places, each as tall as
    /// its number says, where 1 is `blade_height`. One in about 45 is a flower.
    pub fn grass_at(places: &[(Vec3, f32)], blade_height: f32) -> Self {
        let mut mesh = Self::with_room_for_blades(places.len());
        for (place, size) in places {
            // The same place always gets the same blade.
            let seed = place.to_array().map(f32::to_bits);
            let seed = seed[0] ^ seed[1].rotate_left(11) ^ seed[2].rotate_left(22);
            let mut random = Random(seed | 1);
            for _ in 0..3 {
                random.next();
            }
            let height = blade_height * size;
            if random.next() < 1.0 / 45.0 {
                let turn = random.next() * TAU;
                let facing = Vec3::new(turn.cos() * 0.45, 1.0, turn.sin() * 0.45).normalize();
                let tall = height * (0.95 + 0.6 * random.next());
                mesh.push_flower(*place, tall, facing, height * 0.17, &mut random);
                continue;
            }
            let angle = random.next() * TAU;
            let height = height * (0.6 + 0.7 * random.next());
            let lean = height * 0.45 * random.next();
            let shade = random.next().min(0.999);
            let side = Vec3::new(angle.cos(), 0.0, angle.sin()) * blade_height * size * 0.055;
            let forward = Vec3::new(-angle.sin(), 0.0, angle.cos());
            let root = *place - Vec3::Y * blade_height * 0.09;
            mesh.push_blade(root, side, forward, height, lean, shade);
        }
        mesh
    }

    /// One blade of grass, `side` wide to each side, that bends `lean` over
    /// towards `forward`.
    pub(super) fn push_blade(
        &mut self,
        root: Vec3,
        side: Vec3,
        forward: Vec3,
        height: f32,
        lean: f32,
        shade: f32,
    ) {
        // (height along the blade, width at that height)
        const PROFILE: [(f32, f32); 3] = [(0.0, 1.0), (0.4, 0.85), (0.75, 0.5)];
        let base = self.vertices.len() as u32;
        for (t, width) in PROFILE {
            let center = root + Vec3::Y * height * t + forward * lean * t * t;
            for sign in [-1.0, 1.0] {
                // Normals fan out so that a flat blade looks rounded.
                let normal = (forward + side.normalize() * sign * 0.6).normalize();
                self.vertices.push(Vertex::new(
                    center + side * sign * width,
                    normal,
                    Vec2::new(shade, t),
                ));
            }
        }
        let tip = root + Vec3::Y * height + forward * lean;
        self.vertices
            .push(Vertex::new(tip, forward, Vec2::new(shade, 1.0)));
        self.indices
            .extend([0, 1, 3, 0, 3, 2, 2, 3, 5, 2, 5, 4, 4, 5, 6].map(|index| base + index));
    }

    /// Where grass grows when it stands in tufts with bare ground between
    /// them, for the `ground` of [`Mesh::grass`] and [`Mesh::tufts`]. `count`
    /// tufts of different sizes and shapes lie in a square. Towards the rim of
    /// a tuft its blades sink into the ground, up to `sink` deep, so they
    /// look shorter there.
    pub fn grass_spots(size: f32, count: u32, sink: f32) -> impl Fn(f32, f32) -> Option<f32> {
        let mut random = Random(0x3C6E_F372);
        let spots: Vec<_> = (0..count)
            .map(|index| {
                // A few large ones, and many small ones around them.
                let large = index % 3 == 0;
                let radius = size * if large { 0.13 } else { 0.05 } * (0.7 + 0.6 * random.next());
                let room = size * 0.5 - radius * 1.3;
                let x = (random.next() * 2.0 - 1.0) * room;
                let z = (random.next() * 2.0 - 1.0) * room;
                (Vec2::new(x, z), radius, random.next() * TAU)
            })
            .collect();
        move |x, z| {
            let place = Vec2::new(x, z);
            let nearest = spots.iter().map(|&(middle, radius, turn)| {
                let way = place - middle;
                let angle = way.y.atan2(way.x);
                let uneven = (angle * 2.0 + turn).sin() * 0.2 + (angle * 5.0 - turn).sin() * 0.1;
                way.length() / (radius * (1.0 + uneven))
            });
            let share = nearest.fold(f32::MAX, f32::min);
            (share < 1.0).then_some(-sink * share * share)
        }
    }

    /// Tufts of a few broad blades, and flowers between them: what
    /// [`Mesh::grass`] is in the low-poly style.
    pub fn tufts(
        size: f32,
        count: u32,
        height: f32,
        ground: impl Fn(f32, f32) -> Option<f32>,
    ) -> Self {
        let mut mesh = Self::default();
        let mut random = Random(0x71C2_44D9);
        for index in 0..count {
            let x = (random.next() - 0.5) * size;
            let z = (random.next() - 0.5) * size;
            let start = random.next() * TAU;
            let shade = random.next().min(0.999);
            let tall = height * (0.7 + 0.6 * random.next());
            let Some(y) = ground(x, z) else {
                continue;
            };
            let root = Vec3::new(x, y, z);
            if index % 6 == 0 {
                let facing = Vec3::new(start.cos() * 0.4, 1.0, start.sin() * 0.4).normalize();
                mesh.push_flower(root, tall * 1.1, facing, height * 0.24, &mut random);
                continue;
            }
            for blade in 0..4 {
                let angle = start + blade as f32 * TAU / 4.0 + random.next() * 0.7;
                let out = Vec3::new(angle.cos(), 0.0, angle.sin());
                let side = Vec3::new(-out.z, 0.0, out.x) * tall * 0.17;
                let tip = root + out * tall * 0.5 + Vec3::Y * tall * (0.75 + 0.35 * random.next());
                let normal = (out + Vec3::Y).normalize();
                let base = mesh.vertices.len() as u32;
                for (place, up) in [(root + side, 0.1), (root - side, 0.1), (tip, 1.0)] {
                    mesh.vertices
                        .push(Vertex::new(place, normal, Vec2::new(shade, up)));
                }
                mesh.indices.extend([base, base + 1, base + 2]);
            }
        }
        mesh
    }

    /// The bushes that [`Mesh::bushes`] would make, at the same places, as
    /// lumps with flat sides.
    pub fn simple_bushes(
        size: f32,
        count: u32,
        height: f32,
        ground: impl Fn(f32, f32) -> Option<f32>,
    ) -> Self {
        Self::bushes_as(size, count, height, true, ground)
    }

    /// Round bushes of single leaves scattered over a square, standing on
    /// `ground(x, z)`. Use them with a grass material: they sway in the wind,
    /// give way to passers-by, and carry blossoms when the material has
    /// flowers. A `size` of zero puts one bush in the middle.
    pub fn bushes(
        size: f32,
        count: u32,
        height: f32,
        ground: impl Fn(f32, f32) -> Option<f32>,
    ) -> Self {
        Self::bushes_as(size, count, height, false, ground)
    }

    fn bushes_as(
        size: f32,
        count: u32,
        height: f32,
        simple: bool,
        ground: impl Fn(f32, f32) -> Option<f32>,
    ) -> Self {
        const LEAVES: u32 = 150;
        const BLOSSOMS: u32 = 7;
        let mut mesh = Self::default();
        let mut random = Random(0x2F6B_91C3);
        for _ in 0..count {
            let x = (random.next() - 0.5) * size;
            let z = (random.next() - 0.5) * size;
            let tall = height * (0.7 + 0.6 * random.next());
            let wide = tall * (0.65 + 0.3 * random.next());
            let Some(y) = ground(x, z) else {
                continue;
            };
            let middle = Vec3::new(x, y + tall * 0.5, z);
            let reach = Vec3::new(wide, tall * 0.5, wide);
            // A place on the bush's round outside, and the way out from there.
            let outside = |random: &mut Random, depth: f32| {
                let turn = random.next() * TAU;
                let up = random.next() * 1.7 - 0.7;
                let flat = (1.0 - up * up).max(0.0).sqrt();
                let out = Vec3::new(turn.cos() * flat, up, turn.sin() * flat);
                (middle + out * reach * depth, out)
            };
            // A closed shape inside, so that no gap between leaves shows the
            // far side or the ground.
            const SIDES: u32 = 8;
            const RINGS: u32 = 4;
            let base = mesh.vertices.len() as u32;
            let first_index = mesh.indices.len();
            for ring in 0..=RINGS {
                let rise = ring as f32 / RINGS as f32;
                let up = (rise * 1.7 - 0.7).min(1.0);
                let flat = (1.0 - up * up).max(0.0).sqrt();
                for side in 0..=SIDES {
                    let turn = side as f32 / SIDES as f32 * TAU;
                    let out = Vec3::new(turn.cos() * flat, up, turn.sin() * flat);
                    let place = middle + out * reach * 0.66;
                    let height = ((place.y - y) / tall).clamp(0.0, 1.0) * 0.4;
                    mesh.vertices.push(Vertex::new(
                        place,
                        out,
                        Vec2::new(GRASS_LEAF + 0.5, height),
                    ));
                }
            }
            mesh.push_grid_indices(SIDES, RINGS);
            let added = (SIDES * RINGS * 6) as usize;
            let start = mesh.indices.len() - added;
            for index in &mut mesh.indices[start..] {
                *index += base;
            }
            for index in 0..LEAVES {
                // Every third leaf sits further in and closes the gaps.
                let inner = index % 3 == 0;
                let depth = if inner { 0.6 } else { 0.86 } + 0.14 * random.next();
                let (place, out) = outside(&mut random, depth);
                let shade = random.next().min(0.999);
                // Leaves lie on the bush like scales, their tips a little up
                // and out, so the whole stays round.
                let across = out.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
                let along = (across.cross(out) + out * 0.35).normalize();
                let leaf = tall * (0.22 + 0.1 * random.next());
                let base = mesh.vertices.len() as u32;
                for corner in [
                    place - along * leaf * 0.5,
                    place + across * leaf * 0.42 - along * leaf * 0.05,
                    place + across * leaf * 0.3 + along * leaf * 0.45,
                    place + along * leaf * 0.8,
                    place - across * leaf * 0.3 + along * leaf * 0.45,
                    place - across * leaf * 0.42 - along * leaf * 0.05,
                ] {
                    // Inner leaves count as lower, which makes them darker.
                    let up =
                        ((corner.y - y) / tall).clamp(0.0, 1.0) * if inner { 0.45 } else { 1.0 };
                    mesh.vertices
                        .push(Vertex::new(corner, out, Vec2::new(GRASS_LEAF + shade, up)));
                }
                mesh.indices
                    .extend([0, 1, 5, 1, 2, 5, 2, 4, 5, 2, 3, 4].map(|index| base + index));
            }
            for _ in 0..BLOSSOMS {
                let (place, out) = outside(&mut random, 1.08);
                if out.y < -0.1 {
                    continue;
                }
                let up = ((place.y - y) / tall).clamp(0.0, 1.0);
                mesh.push_bloom(place, out, tall * 0.13, up, &mut random);
            }
            if simple {
                // Everything above was only for the same random numbers.
                mesh.vertices.truncate(base as usize);
                mesh.indices.truncate(first_index);
                mesh.push_lump(middle, reach, base);
            }
        }
        mesh
    }

    /// A flower on a stem, see [`Mesh::grass`].
    fn push_flower(
        &mut self,
        root: Vec3,
        height: f32,
        facing: Vec3,
        size: f32,
        random: &mut Random,
    ) {
        let pick = random.next().min(0.999);
        let top = root + Vec3::Y * height + Vec3::new(facing.x, 0.0, facing.z) * height * 0.12;
        let side = facing.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X) * size * 0.07;
        let base = self.vertices.len() as u32;
        for (place, up) in [(root, 0.0), (top, 1.0)] {
            for sign in [-1.0, 1.0] {
                self.vertices.push(Vertex::new(
                    place + side * sign,
                    Vec3::Y,
                    Vec2::new(GRASS_STEM + pick, up),
                ));
            }
        }
        self.indices
            .extend([0, 1, 3, 0, 3, 2].map(|index| base + index));
        // The same number again, so stem and bloom show or hide together.
        self.push_bloom_as(top, facing, size, 1.0, pick, random);
    }

    /// Petals around a heart, facing `facing`. `up` is how high it sits on
    /// its plant, which decides how far the wind moves it.
    fn push_bloom(&mut self, middle: Vec3, facing: Vec3, size: f32, up: f32, random: &mut Random) {
        let pick = random.next().min(0.999);
        self.push_bloom_as(middle, facing, size, up, pick, random);
    }

    fn push_bloom_as(
        &mut self,
        middle: Vec3,
        facing: Vec3,
        size: f32,
        up: f32,
        pick: f32,
        random: &mut Random,
    ) {
        const PETALS: u32 = 6;
        let across = facing.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
        let along = across.cross(facing);
        let around =
            |angle: f32, far: f32| middle + (across * angle.cos() + along * angle.sin()) * far;
        let start = random.next() * TAU;
        for petal in 0..PETALS {
            let angle = start + petal as f32 / PETALS as f32 * TAU;
            let base = self.vertices.len() as u32;
            // Petals rise a little towards their tips, like a shallow bowl.
            for corner in [
                middle,
                around(angle - 0.42, size * 0.8) + facing * size * 0.12,
                around(angle, size) + facing * size * 0.2,
                around(angle + 0.42, size * 0.8) + facing * size * 0.12,
            ] {
                self.vertices.push(Vertex::new(
                    corner,
                    facing,
                    Vec2::new(GRASS_PETAL + pick, up),
                ));
            }
            self.indices
                .extend([0, 1, 2, 0, 2, 3].map(|index| base + index));
        }
        let base = self.vertices.len() as u32;
        for corner in 0..4 {
            let angle = start + corner as f32 * TAU / 4.0;
            self.vertices.push(Vertex::new(
                around(angle, size * 0.3) + facing * size * 0.1,
                facing,
                Vec2::new(GRASS_HEART + pick, up),
            ));
        }
        self.indices
            .extend([0, 1, 2, 0, 2, 3].map(|index| base + index));
    }

    /// A bush without leaves, with a few dents.
    fn push_lump(&mut self, middle: Vec3, reach: Vec3, seed: u32) {
        let mut random = Random(seed.wrapping_mul(0x9E37_79B9) | 1);
        let mut lump = Self::icosphere(1.0, 1);
        let shade = random.next();
        for vertex in &mut lump.vertices {
            let out = Vec3::from(vertex.position) * (0.86 + 0.26 * random.next());
            vertex.position = (middle + out * reach).into();
            vertex.uv = [0.0, (out.y * 0.5 + 0.5).clamp(0.0, 1.0)];
        }
        let base = self.vertices.len() as u32;
        let flat = lump.faceted();
        for (index, mut vertex) in flat.vertices.into_iter().enumerate() {
            // Every side a little lighter or darker than the next.
            let side = ((index / 3) as f32 * 0.618).fract() * 0.3;
            vertex.uv[0] = GRASS_LEAF + (shade * 0.6 + side).min(0.999);
            self.vertices.push(vertex);
        }
        self.indices
            .extend(flat.indices.iter().map(|index| base + index));
    }

    fn push_grid_indices(&mut self, columns: u32, rows: u32) {
        let stride = columns + 1;
        for row in 0..rows {
            for column in 0..columns {
                let a = row * stride + column;
                let c = a + stride;
                self.indices.extend([a, c, a + 1, a + 1, c, c + 1]);
            }
        }
    }
}

// What a vertex of a grass mesh belongs to. The whole part of its first
// texture coordinate says so, and the rest is a random number of its plant.
// Blades have 0. The grass shader knows the same numbers.
pub(super) const GRASS_STEM: f32 = 1.0;
pub(super) const GRASS_PETAL: f32 = 2.0;
pub(super) const GRASS_HEART: f32 = 3.0;
pub(super) const GRASS_LEAF: f32 = 4.0;

pub(super) struct Random(u32);

impl Random {
    pub(super) fn new(seed: u32) -> Self {
        Self(seed)
    }

    /// The next value in 0..1 (xorshift).
    pub(super) fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facets_have_one_color_and_no_gaps() {
        let mut ball = Mesh::icosphere(1.0, 1);
        assert_eq!(ball.indices.len(), 80 * 3);
        assert!(!ball.has_blended_colors());
        for (index, vertex) in ball.vertices.iter_mut().enumerate() {
            vertex.color = [index as u8, 0, 0, 255];
        }
        assert!(ball.has_blended_colors());
        let flat = ball.faceted();
        assert!(!flat.has_blended_colors());
        assert_eq!(flat.indices.len(), ball.indices.len());
        // Every corner stays where it was, so neighbors still meet.
        for (flat_index, index) in flat.indices.iter().zip(&ball.indices) {
            let (new, old) = (
                flat.vertices[*flat_index as usize],
                ball.vertices[*index as usize],
            );
            assert_eq!(new.position, old.position);
        }
    }
}
