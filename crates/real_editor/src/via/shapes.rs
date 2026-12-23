//! What the things of a world look like at first. Via places boxes, balls and
//! cones where a house, a tree or a rock belongs. Here they get a simple shape
//! of their own, until the user puts a model in their place.

use real_engine::prelude::{Mesh, Vec2, Vec3};
use real_engine::render::Vertex;

use super::built::Asset;

/// Collects painted shapes in one mesh.
#[derive(Default)]
struct Shapes(Mesh);

fn paint(color: [f32; 3], light: f32) -> [u8; 4] {
    let part = |index: usize| ((color[index] * light).clamp(0.0, 1.0) * 255.0) as u8;
    [part(0), part(1), part(2), 255]
}

impl Shapes {
    fn add(&mut self, mesh: Mesh, size: Vec3, at: Vec3, color: [f32; 3]) {
        let base = self.0.vertices.len() as u32;
        for vertex in mesh.vertices {
            let normal = Vec3::from(vertex.normal) / size;
            self.0.vertices.push(Vertex {
                color: paint(color, 1.0),
                ..Vertex::new(
                    Vec3::from(vertex.position) * size + at,
                    normal.normalize_or(Vec3::Y),
                    vertex.uv.into(),
                )
            });
        }
        self.0
            .indices
            .extend(mesh.indices.iter().map(|index| base + index));
    }

    fn cube(&mut self, size: Vec3, at: Vec3, color: [f32; 3]) {
        self.add(Mesh::cuboid(Vec3::ONE), size, at, color);
    }

    fn ball(&mut self, size: Vec3, at: Vec3, color: [f32; 3], detail: u32) {
        self.add(Mesh::icosphere(0.5, detail), size, at, color);
    }

    fn flat(&mut self, corners: &[Vec3], color: [f32; 3]) {
        let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        let base = self.0.vertices.len() as u32;
        for corner in corners {
            self.0.vertices.push(Vertex {
                color: paint(color, 1.0),
                ..Vertex::new(*corner, normal.normalize_or(Vec3::Y), Vec2::ZERO)
            });
        }
        for index in 2..corners.len() as u32 {
            self.0
                .indices
                .extend([base, base + index - 1, base + index]);
        }
    }

    /// A roof with its ridge along X, or along Z if `turned`.
    fn roof(&mut self, size: Vec3, at: Vec3, color: [f32; 3], turned: bool) {
        let half = size * 0.5;
        let place = |x: f32, y: f32, z: f32| match turned {
            true => at + Vec3::new(z * half.x, y * size.y, -x * half.z),
            false => at + Vec3::new(x * half.x, y * size.y, z * half.z),
        };
        let (a, b) = (place(-1.0, 0.0, 1.0), place(1.0, 0.0, 1.0));
        let (c, d) = (place(1.0, 0.0, -1.0), place(-1.0, 0.0, -1.0));
        let (left, right) = (place(-1.0, 1.0, 0.0), place(1.0, 1.0, 0.0));
        let gable = color.map(|part| part * 0.8);
        self.flat(&[a, b, right, left], color);
        self.flat(&[c, d, left, right], color);
        self.flat(&[d, a, left], gable);
        self.flat(&[b, c, right], gable);
        self.flat(&[a, d, c, b], gable);
    }

    fn cone(&mut self, size: Vec3, at: Vec3, color: [f32; 3]) {
        let place = |side: u32| {
            let angle = side as f32 / 16.0 * std::f32::consts::TAU;
            at + Vec3::new(angle.sin() * size.x * 0.5, 0.0, angle.cos() * size.z * 0.5)
        };
        for side in 0..16 {
            self.flat(
                &[place(side), place(side + 1), at + Vec3::Y * size.y],
                color,
            );
        }
    }
}

/// The shape of an asset, around the point it stands on. Its back is north,
/// which is -Z in the engine.
pub fn shape(asset: &Asset) -> Mesh {
    let [x0, y0, z0, x1, y1, z1] = asset.bounds;
    let size = Vec3::new(x1 - x0, z1 - z0, y1 - y0).max(Vec3::splat(0.01));
    let foot = Vec3::new((x0 + x1) * 0.5, z0, -(y0 + y1) * 0.5);
    let up = |share: f32| foot + Vec3::Y * size.y * share;
    let color = asset.colour.unwrap_or([0.6, 0.6, 0.6]);
    let kind = asset.taxon.as_deref().unwrap_or_default();
    let is = |start: &str| kind == start || kind.starts_with(&format!("{start}/"));
    let mut shapes = Shapes::default();
    if is("plant/tree") {
        let trunk = Vec3::new(size.x * 0.11, size.y * 0.5, size.z * 0.11);
        let bark = [0.16, 0.09, 0.045];
        shapes.add(Mesh::cylinder(0.5, 1.0), trunk, up(0.25), bark);
        for (x, y, z, wide, light) in [
            (0.0, 0.62, 0.0, 0.78, 0.9),
            (0.2, 0.5, 0.12, 0.56, 0.72),
            (-0.21, 0.54, -0.08, 0.56, 0.8),
            (-0.03, 0.52, 0.22, 0.5, 0.76),
            (0.04, 0.8, -0.03, 0.5, 1.15),
        ] {
            let lump = Vec3::new(size.x * wide, size.y * wide * 0.72, size.z * wide);
            let at = up(y) + Vec3::new(x * size.x, 0.0, z * size.z);
            shapes.ball(lump, at, color.map(|part| part * light), 2);
        }
    } else if is("plant/bush") {
        for (x, z, wide, light) in [
            (0.0, 0.0, 0.8, 1.1),
            (0.22, 0.1, 0.56, 0.85),
            (-0.2, 0.14, 0.54, 0.95),
            (-0.02, -0.22, 0.54, 0.8),
        ] {
            let at = up(wide * 0.45) + Vec3::new(x * size.x, 0.0, z * size.z);
            shapes.ball(size * wide, at, color.map(|part| part * light), 2);
        }
    } else if is("building") {
        let turned = size.z > size.x;
        let walls = Vec3::new(size.x * 0.94, size.y * 0.64, size.z * 0.94);
        shapes.cube(walls, up(0.32), color);
        let roof = Vec3::new(size.x, size.y * 0.36, size.z);
        shapes.roof(roof, up(0.64), [0.27, 0.075, 0.045], turned);
        // The door is in the north, where Via's houses have it.
        let front = -walls.z * 0.5;
        let door = Vec3::new(1.0, 2.0, 0.1).min(walls * Vec3::new(0.4, 0.85, 1.0));
        let wood = [0.13, 0.065, 0.03];
        shapes.cube(door, foot + Vec3::new(0.0, door.y * 0.5, front), wood);
        let pane = Vec3::new(0.9, 0.9, 0.1).min(walls * Vec3::new(0.2, 0.4, 1.0));
        let glass = [0.12, 0.22, 0.3];
        for x in [-0.3, 0.3] {
            for z in [front, -front] {
                let at = foot + Vec3::new(x * walls.x, walls.y * 0.6, z);
                shapes.cube(pane + Vec3::new(0.2, 0.2, -0.04), at, [0.7, 0.66, 0.58]);
                shapes.cube(pane, at, glass);
            }
        }
    } else if is("rock") {
        let mut rock = Mesh::icosphere(0.5, 2);
        for vertex in &mut rock.vertices {
            let place = Vec3::from(vertex.position);
            let uneven = (place * 9.0).sin().dot(Vec3::new(0.06, 0.05, 0.07));
            vertex.position = (place * (0.94 + uneven)).into();
        }
        shapes.add(rock.faceted(), size, up(0.42), color);
    } else {
        match asset.primitive.as_deref() {
            Some("sphere") => shapes.ball(size, up(0.5), color, 3),
            Some("cylinder") => shapes.add(Mesh::cylinder(0.5, 1.0), size, up(0.5), color),
            Some("cone") => shapes.cone(size, foot, color),
            Some("prism") => shapes.roof(size, foot, color, false),
            _ => shapes.cube(size, up(0.5), color),
        }
    }
    shapes.0
}
