//! Lets grass stand on the ground, wherever it is green.

use real_engine::glam::{Vec2, Vec3, Vec4};
use real_engine::render::{Material, Mesh, PathsNear};

use crate::mesher::Shape;
use crate::noise::{fbm2, hash};
use crate::volume::SIDE;

/// Every block has this many patches of grass along each side, so that digging
/// only plants what is close by anew.
pub(crate) const PATCHES: i32 = 2;
pub(crate) const PATCH_COUNT: usize = (PATCHES * PATCHES) as usize;

/// Where blades stand, with how tall each one is (1 is usual).
pub(crate) type Roots = Vec<(Vec3, f32)>;

/// Blades only stand on what faces up at least this much.
const STEEPEST: f32 = 0.45;

fn mix<T: Copy + std::ops::Mul<f32, Output = T> + std::ops::Add<Output = T>>(
    all: [T; 3],
    weights: [f32; 3],
) -> T {
    all[0] * weights[0] + all[1] * weights[1] + all[2] * weights[2]
}

/// The triangles of each patch where anything grows.
fn split(shape: &Shape, cell: f32) -> [Vec<[u32; 3]>; PATCH_COUNT] {
    let wide = (SIDE / PATCHES) as f32 * cell;
    let mut patches: [Vec<[u32; 3]>; PATCH_COUNT] = Default::default();
    for corners in shape.indices.as_chunks::<3>().0 {
        let middle = corners
            .iter()
            .map(|corner| Vec3::from(shape.vertices[*corner as usize].position))
            .sum::<Vec3>()
            / 3.0;
        let number = |along: f32| ((along / wide) as usize).min(PATCHES as usize - 1);
        patches[number(middle.x) + number(middle.z) * PATCHES as usize].push(*corners);
    }
    patches
}

/// Where grass stands on one block. `low` is where the block is in the world,
/// `paths` what stays clear, and `amount` how many blades there are for each square meter.
pub(crate) fn roots(
    shape: &Shape,
    (material, paths): (&Material, Option<&PathsNear>),
    low: Vec3,
    cell: f32,
    amount: f32,
) -> [Roots; PATCH_COUNT] {
    split(shape, cell).map(|triangles| {
        let mut roots = Vec::new();
        for corners in triangles {
            let vertices = corners.map(|corner| &shape.vertices[corner as usize]);
            let places = vertices.map(|vertex| Vec3::from(vertex.position));
            let normals = vertices.map(|vertex| Vec3::from(vertex.normal));
            // Not on walls, and not where nobody could see it.
            if normals.iter().all(|normal| normal.y < STEEPEST) {
                continue;
            }
            let skies = vertices.map(|vertex| Vec2::from(vertex.uv));
            let painted = vertices
                .map(|vertex| Vec4::from_array(vertex.color.map(|part| part as f32 / 255.0)));
            let area = (places[1] - places[0])
                .cross(places[2] - places[0])
                .length()
                * 0.5;
            // The same triangle always gets the same blades, whatever happens
            // around it.
            let seed = ((low + places[0]) * 16.0).round().as_ivec3();
            let random = |index: u32| hash(seed, index);
            let count = (area * amount + random(0)) as u32;
            for blade in 0..count {
                let [mut a, mut b] = [1, 2].map(|part| random(blade * 4 + part));
                if a + b > 1.0 {
                    (a, b) = (1.0 - a, 1.0 - b);
                }
                let weights = [1.0 - a - b, a, b];
                let place = mix(places, weights);
                let world = low + place;
                let up = mix(normals, weights).normalize_or_zero().y;
                if up < STEEPEST || paths.is_some_and(|paths| paths.covers(world)) {
                    continue;
                }
                let sky = mix(skies, weights);
                let green = material.terrain_green(world, up, sky.x, sky.y, mix(painted, weights));
                if green < 0.3 {
                    continue;
                }
                let clump = fbm2(Vec2::new(world.x, world.z) * 0.35, 2, 77);
                // It gets thin and short before it ends.
                let share = (green * 1.3 - 0.3).min(1.0) * (0.85 + clump * 0.7).clamp(0.35, 1.0);
                if random(blade * 4 + 3) < share {
                    roots.push((place, 0.35 + 0.75 * share + clump * 0.25));
                }
            }
        }
        roots
    })
}

/// A number that is only the same for the same blades.
pub(crate) fn fingerprint(roots: &Roots) -> u64 {
    let mut sum = 0xCBF2_9CE4_8422_2325u64 ^ roots.len() as u64;
    for (place, size) in roots {
        for part in [place.x, place.y, place.z, *size] {
            sum = (sum ^ part.to_bits() as u64).wrapping_mul(0x100_0000_01B3);
        }
    }
    sum
}

pub(crate) fn mesh(roots: &Roots, height: f32) -> Mesh {
    Mesh::grass_at(roots, height)
}
