//! Grass, flowers and bushes that thin out with the distance.
//!
//! Every plant has a random number. The further away it stands, the lower that
//! number has to be for it to show: at twice the distance half of the blades
//! are left, each twice as wide, so a meadow covers the ground just as well and
//! a blade on the screen stays about as wide as it was. A plant that goes
//! sinks into the ground on the way, so none is ever there in one picture and
//! gone in the next.
//!
//! The shader does all of that. What is here saves the work for plants that
//! cannot show: the triangles are sorted by that number, so the far parts of a
//! meadow only send the first of them.

use std::ops::Range;

use glam::Vec3;

use super::culling::{blocks_of, join};
use super::mesh::{GRASS_HEART, GRASS_LEAF, GRASS_PETAL, GRASS_STEM};
use super::{Mesh, Vertex};

/// How many times longer flowers and leaves stay than blades. There are far
/// fewer of them and they are larger, so each one counts more. The shader
/// knows the same numbers.
const FLOWERS_STAY: f32 = 2.0;
const LEAVES_STAY: f32 = 5.0;
/// However far away, this share always stays.
const FEWEST: f32 = 0.12;

/// The triangles lie in layers, by the share of the plants from which on they
/// show. Finer steps would save little more, and each costs a call.
const LAYERS: usize = 8;
const FROM: [f32; LAYERS] = [0.0, 0.07, 0.12, 0.18, 0.26, 0.37, 0.52, 0.72];

/// How many triangles a block of a meadow has, roughly, and how many blocks
/// there can be.
const BLOCK: usize = 2_500;
const MOST_BLOCKS: usize = 128;
/// Meadows with fewer triangles are one block.
const WORTH_BLOCKS: usize = 8_000;
/// So many calls draw one meadow at most.
const MOST_CALLS: usize = 12;

/// Offsets are stored in a byte with their root, which keeps the small ones
/// exact. These are the largest, in meters.
const WIDEST: f32 = 1.0;
const TALLEST: f32 = 4.0;
/// A leaf has fewer corners than this. What has more is the inside of a bush,
/// which always stays.
const LEAF_CORNERS: usize = 12;

struct Block {
    low: Vec3,
    high: Vec3,
    /// For each layer, its part of the indices.
    layers: [Range<u32>; LAYERS],
}

/// How the triangles of a mesh of plants are sorted.
pub(super) struct Plants {
    blocks: Vec<Block>,
    /// Where each layer ends.
    ends: [u32; LAYERS],
}

/// How many layers can show anything where this share of the plants is left.
fn layers_for(share: f32) -> u8 {
    FROM.iter().filter(|from| **from < share).count().max(1) as u8
}

/// How many layers can show anything so far away. `reach` is where plants begin
/// to thin out, zero if they never do, and `blades` the share of the blades that
/// the quality lets grow.
pub(super) fn layers_at(away: f32, reach: f32, blades: f32) -> u8 {
    let all = blades.max(1.0 / FLOWERS_STAY);
    let share = match reach > 0.0 {
        true => blades * (reach / away.max(0.01)).max(FEWEST),
        false => all,
    };
    layers_for(share.min(all))
}

impl Plants {
    /// The parts of the indices to draw. `needed` gives for the box around a
    /// block, and its triangles, how many layers of it can show. Zero is
    /// nothing at all.
    pub fn parts(&self, mut needed: impl FnMut(Vec3, Vec3, u32) -> u8) -> Vec<Range<u32>> {
        let needed: Vec<usize> = self
            .blocks
            .iter()
            .map(|block| {
                let indices: u32 = block.layers.iter().map(|part| part.len() as u32).sum();
                needed(block.low, block.high, indices / 3) as usize
            })
            .collect();
        let shown = (0..LAYERS).flat_map(|layer| {
            let blocks = self.blocks.iter().zip(&needed);
            let blocks = blocks.filter(move |(_, needed)| **needed > layer);
            blocks.map(move |(block, _)| block.layers[layer].clone())
        });
        join(shown.filter(|part| !part.is_empty()), MOST_CALLS)
    }

    /// The same for the whole mesh.
    pub fn whole(&self, layers: u8) -> Range<u32> {
        0..self.ends[(layers as usize).clamp(1, LAYERS) - 1]
    }

    /// Sorts a mesh of plants. Gives its corners, which now also hold how they
    /// thin out in place of a color, and its indices.
    pub fn new(mesh: &Mesh) -> (Self, Vec<Vertex>, Vec<u32>) {
        let (vertices, groups, ranks) = describe(mesh);
        let layer = |triangle: &[u32]| {
            let [a, b, c] = [0, 1, 2].map(|corner| groups[triangle[corner] as usize]);
            // A triangle between two plants belongs to neither, so it stays.
            if a != b || b != c {
                return 0;
            }
            let rank = ranks[a as usize];
            FROM.iter().rposition(|from| rank >= *from).unwrap_or(0)
        };
        let count = mesh.indices.len() / 3;
        let wanted = match count < WORTH_BLOCKS {
            true => 1,
            false => (count / BLOCK).clamp(2, MOST_BLOCKS),
        };
        let numbers = blocks_of(mesh, wanted);
        let mut triangles: Vec<(usize, u32, u32)> = mesh
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .zip(numbers)
            .zip(0..)
            .map(|((triangle, block), index)| (layer(triangle), block, index))
            .collect();
        triangles.sort_unstable();

        let mut order: Vec<u32> = triangles.iter().map(|(_, block, _)| *block).collect();
        order.sort_unstable();
        order.dedup();
        let mut blocks: Vec<Block> = order
            .iter()
            .map(|_| Block {
                low: Vec3::MAX,
                high: Vec3::MIN,
                layers: std::array::from_fn(|_| 0..0),
            })
            .collect();
        let mut ends = [0; LAYERS];
        let mut indices = Vec::with_capacity(count * 3);
        for (layer, number, index) in triangles {
            let start = indices.len() as u32;
            let first = index as usize * 3;
            let corners = &mesh.indices[first..first + 3];
            indices.extend_from_slice(corners);
            let end = indices.len() as u32;
            let block = order.binary_search(&number).unwrap_or(0);
            let block = &mut blocks[block];
            for &corner in corners {
                let place = Vec3::from(mesh.vertices[corner as usize].position);
                block.low = block.low.min(place);
                block.high = block.high.max(place);
            }
            let part = &mut block.layers[layer];
            if part.start == part.end {
                part.start = start;
            }
            part.end = end;
            ends[layer] = end;
        }
        // A layer without triangles ends where the one before it does.
        for layer in 1..LAYERS {
            ends[layer] = ends[layer].max(ends[layer - 1]);
        }
        (Self { blocks, ends }, vertices, indices)
    }
}

/// A number from -1 to 1 as a byte, finer around zero. 127 is zero.
fn signed(value: f32) -> u8 {
    let value = value.clamp(-1.0, 1.0);
    (value.signum() * value.abs().sqrt() * 127.0 + 127.0).round() as u8
}

/// The corners with how each thins out, the plant each belongs to, and for
/// every plant the share of plants from which on it shows.
///
/// All corners of a plant stand next to each other in the list and have the
/// same random number, which is how the mesh builder makes them. What is not
/// built like that never thins out.
fn describe(mesh: &Mesh) -> (Vec<Vertex>, Vec<u32>, Vec<f32>) {
    let mut vertices = mesh.vertices.clone();
    let mut groups = Vec::with_capacity(vertices.len());
    let mut ranks = Vec::new();
    // Petals and hearts of a flower are one thing, its stem is another.
    let kind_of = |vertex: &Vertex| match vertex.uv[0].floor() {
        kind if kind == GRASS_HEART => GRASS_PETAL,
        kind => kind,
    };
    let chance_of = |vertex: &Vertex| vertex.uv[0] - vertex.uv[0].floor();
    let mut start = 0;
    // The number and height of the last stem, which its blossom sinks with.
    let mut stem = (-1.0, 0.0);
    while start < vertices.len() {
        let first = vertices[start];
        let (kind, chance) = (kind_of(&first), chance_of(&first));
        let same =
            |vertex: &&Vertex| kind_of(vertex) == kind && (chance_of(vertex) - chance).abs() < 1e-5;
        let end = start + vertices[start..].iter().take_while(same).count();
        let plant = &mut vertices[start..end];
        let places: Vec<Vec3> = plant.iter().map(|corner| corner.position.into()).collect();
        let lowest = places.iter().map(|place| place.y).fold(f32::MAX, f32::min);
        let highest = places.iter().map(|place| place.y).fold(f32::MIN, f32::max);
        let middle = places.iter().sum::<Vec3>() / places.len() as f32;
        let leaf = kind >= GRASS_LEAF;
        let blossom = kind == GRASS_PETAL;
        if blossom && (stem.0 - chance).abs() > 1e-4 {
            stem = (-1.0, 0.0);
        }
        let rank = match kind {
            _ if leaf && end - start > LEAF_CORNERS => 0.0,
            _ if leaf => chance / LEAVES_STAY,
            _ if kind >= GRASS_STEM => chance / FLOWERS_STAY,
            _ => chance,
        };
        for (index, corner) in plant.iter_mut().enumerate() {
            let (side, up) = if leaf || blossom {
                // Grows and shrinks around its middle.
                (places[index] - middle, stem.1 * blossom as u32 as f32)
            } else {
                // Across the blade, from the middle of it at this height.
                let level = corner.uv[1];
                let mut across = (Vec3::ZERO, 0.0);
                for (place, other) in places.iter().zip(&mesh.vertices[start..end]) {
                    if other.uv[1] == level {
                        across = (across.0 + *place, across.1 + 1.0);
                    }
                }
                let side = places[index] - across.0 / across.1;
                (side, places[index].y - lowest)
            };
            let up = ((up / TALLEST).clamp(0.0, 1.0).sqrt() * 255.0).round() as u8;
            let [x, y, z] = (side / WIDEST).to_array().map(signed);
            corner.color = match rank == 0.0 && leaf {
                true => [127, 127, 127, 0],
                false => [x, y, z, up],
            };
        }
        if kind == GRASS_STEM {
            stem = (chance, highest - lowest);
        }
        groups.resize(end, ranks.len() as u32);
        ranks.push(rank);
        start = end;
    }
    (vertices, groups, ranks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn far_meadows_send_fewer_triangles_and_near_ones_all() {
        let mesh = Mesh::grass(20.0, 9_000, 0.5, |_, _| Some(0.0));
        let (plants, vertices, indices) = Plants::new(&mesh);
        assert_eq!(vertices.len(), mesh.vertices.len());
        // The same triangles in another order.
        let sorted = |indices: &[u32]| {
            let mut all: Vec<_> = indices.as_chunks::<3>().0.to_vec();
            all.sort_unstable();
            all
        };
        assert_eq!(sorted(&indices), sorted(&mesh.indices));
        let count = |parts: Vec<Range<u32>>| parts.iter().map(|part| part.len()).sum::<usize>();
        assert_eq!(count(plants.parts(|_, _, _| LAYERS as u8)), indices.len());
        assert_eq!(count(plants.parts(|_, _, _| 0)), 0);
        let mut last = usize::MAX;
        for share in [1.0, 0.5, 0.25, 0.1, 0.0] {
            let sent = plants.whole(layers_for(share)).len();
            assert!(sent < last);
            // Everything that can show at this share is in it, by the number
            // that the shader looks at.
            for triangle in indices[sent..].as_chunks::<3>().0 {
                let uv = mesh.vertices[triangle[0] as usize].uv[0];
                assert!(uv >= GRASS_STEM || uv.fract() >= share, "{uv} at {share}");
            }
            last = sent;
        }
        // Far less than half is left at a quarter.
        assert!(plants.whole(layers_for(0.25)).len() * 5 < indices.len() * 2);
    }

    #[test]
    fn the_inside_of_a_bush_always_stays() {
        let mesh = Mesh::bushes(0.0, 1, 1.0, |_, _| Some(0.0));
        let (plants, vertices, indices) = Plants::new(&mesh);
        let left = plants.whole(layers_for(0.0));
        let inside = |index: &u32| vertices[*index as usize].color == [127, 127, 127, 0];
        let all = indices.iter().filter(|index| inside(index)).count();
        let kept = indices[left.start as usize..left.end as usize].iter();
        assert!(all > 0);
        assert_eq!(kept.filter(|index| inside(index)).count(), all);
    }
}
