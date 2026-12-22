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

    /// A cylinder with round ends. `height` includes them.
    pub fn capsule(radius: f32, height: f32) -> Self {
        const STEPS: u32 = 10;
        let straight = (height * 0.5 - radius).max(0.0);
        let profile: Vec<_> = (0..=2 * STEPS + 1)
            .map(|index| {
                let lower = index > STEPS;
                let step = index - lower as u32;
                let (sin, cos) = (step as f32 / (2 * STEPS) as f32 * PI).sin_cos();
                let normal = Vec2::new(sin, cos);
                let shift = if lower { -straight } else { straight };
                (normal * radius + Vec2::Y * shift, normal)
            })
            .collect();
        Self::lathe(&profile)
    }

    /// Turns an outline of (point, normal) around the Y axis, top to bottom.
    fn lathe(profile: &[(Vec2, Vec2)]) -> Self {
        const SEGMENTS: u32 = 32;
        let mut mesh = Self::default();
        let rows = profile.len() as u32 - 1;
        for (row, (point, normal)) in profile.iter().enumerate() {
            for segment in 0..=SEGMENTS {
                let u = segment as f32 / SEGMENTS as f32;
                let (sin, cos) = (u * TAU).sin_cos();
                let turn = |v: Vec2| Vec3::new(v.x * cos, v.y, -v.x * sin);
                mesh.vertices.push(Vertex::new(
                    turn(*point),
                    turn(*normal),
                    Vec2::new(u, row as f32 / rows as f32),
                ));
            }
        }
        mesh.push_grid_indices(SEGMENTS, rows);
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

    /// Grass blades scattered over a square, standing on `ground(x, z)`.
    /// Blades where `ground` returns `None` are left out.
    pub fn grass(
        size: f32,
        blades: u32,
        blade_height: f32,
        ground: impl Fn(f32, f32) -> Option<f32>,
    ) -> Self {
        // (height along the blade, width at that height)
        const PROFILE: [(f32, f32); 3] = [(0.0, 1.0), (0.4, 0.85), (0.75, 0.5)];
        let mut mesh = Self::default();
        let mut random = Random(0x9E37_79B9);
        for _ in 0..blades {
            let x = (random.next() - 0.5) * size;
            let z = (random.next() - 0.5) * size;
            let angle = random.next() * TAU;
            let height = blade_height * (0.6 + 0.7 * random.next());
            let lean = height * 0.45 * random.next();
            let shade = random.next();
            let Some(y) = ground(x, z) else {
                continue;
            };
            let side = Vec3::new(angle.cos(), 0.0, angle.sin()) * blade_height * 0.055;
            let forward = Vec3::new(-angle.sin(), 0.0, angle.cos());
            let root = Vec3::new(x, y, z);
            let base = mesh.vertices.len() as u32;
            for (t, width) in PROFILE {
                let center = root + Vec3::Y * height * t + forward * lean * t * t;
                for sign in [-1.0, 1.0] {
                    // Normals fan out so that a flat blade looks rounded.
                    let normal = (forward + side.normalize() * sign * 0.6).normalize();
                    mesh.vertices.push(Vertex::new(
                        center + side * sign * width,
                        normal,
                        Vec2::new(shade, t),
                    ));
                }
            }
            let tip = root + Vec3::Y * height + forward * lean;
            mesh.vertices
                .push(Vertex::new(tip, forward, Vec2::new(shade, 1.0)));
            mesh.indices
                .extend([0, 1, 3, 0, 3, 2, 2, 3, 5, 2, 5, 4, 4, 5, 6].map(|index| base + index));
        }
        mesh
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

struct Random(u32);

impl Random {
    /// The next value in 0..1 (xorshift).
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }
}
