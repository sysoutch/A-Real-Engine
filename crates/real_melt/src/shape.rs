//! The surface of what is left of a body: one point in every cell that it goes
//! through, joined to those of the cells around it (surface nets). Where the
//! rock is whole, the points lie on the mesh it came from.

use real_engine::glam::{IVec3, Vec2, Vec3};
use real_engine::render::Vertex;

use crate::body::{crossing, NONE};
use crate::heat::{block_at, Melt, BLOCK, GONE, HOTTEST};
use crate::noise::smoothstep;

/// Cells from one before the block to its last.
const CELLS: i32 = BLOCK + 1;
/// How far soft rock sags before it is gone, in cells.
const SAGS: f32 = 0.45;
/// How far below the old surface a wall counts as the inside of the rock.
const SKIN_DEEP: f32 = 0.9;

/// What heat did to the surface at a point, each from 0 to 255: how hot it is;
/// whether it was inside of the rock, and in the upper half how deep; how
/// scorched it is, and in the upper half how glassy; and how hot it is right
/// below.
pub type Heat = [u8; 4];

/// The surface within one block, in the space of the body.
#[derive(Default, Clone)]
pub struct Shape {
    pub vertices: Vec<Vertex>,
    pub heat: Vec<Heat>,
    pub indices: Vec<u32>,
    /// Where each point is in the grid, and which way it faces.
    places: Vec<(Vec3, Vec3)>,
}

impl Shape {
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Takes over the heat at every point. The shape stays.
    pub(crate) fn warm(&mut self, melt: &Melt) {
        for (heat, (at, normal)) in self.heat.iter_mut().zip(&self.places) {
            *heat = heat_at(melt, *at, *normal);
        }
    }
}

fn byte(share: f32) -> u8 {
    (share.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

fn heat_at(melt: &Melt, at: Vec3, normal: Vec3) -> Heat {
    let grid = &melt.body.grid;
    let heat = grid.sample(&melt.heat, at);
    // Heat below the surface shines through, so the glow reaches over the
    // edges of holes.
    let below = (1..=3).fold(0.0f32, |most, step| {
        let step = step as f32;
        let found = grid.sample(&melt.heat, at - normal * 1.6 * step);
        most.max(found * (1.0 - 0.22 * step))
    });
    let deep = grid.sample(&melt.body.depth, at);
    let inner =
        (deep / SKIN_DEEP).clamp(0.0, 1.0) * 0.5 + ((deep - SKIN_DEEP) / 6.0).clamp(0.0, 1.0) * 0.5;
    let scorch = grid.sample(&melt.scorch, at);
    let glass = grid.sample(&melt.glass, at);
    [
        byte(heat / HOTTEST),
        byte(inner),
        byte(scorch.min(1.0) * 0.5 + glass * 0.5),
        byte(heat.max(below) / HOTTEST),
    ]
}

/// The surface of one block. `has_image` keeps borders in images apart, which
/// takes a few more points.
pub(crate) fn shape(melt: &Melt, block: usize, has_image: bool) -> Shape {
    let body = &melt.body;
    let grid = &body.grid;
    let first = block_at(block, grid) * BLOCK;
    let steps = grid.steps();
    let mut shape = Shape::default();
    let mut points = vec![NONE; (CELLS * CELLS * CELLS) as usize];
    let point = |cell: IVec3| {
        let at = cell - first + 1;
        (at.x + (at.y + at.z * CELLS) * CELLS) as usize
    };
    // The triangle that the image of a point comes from, without one inside.
    let mut sheets: Vec<u32> = Vec::new();
    let low = (first - 1).max(IVec3::ZERO);
    let high = (first + BLOCK).min(grid.size - 1);
    for z in low.z..high.z {
        for y in low.y..high.y {
            for x in low.x..high.x {
                let cell = IVec3::new(x, y, z);
                let index = grid.index(cell);
                let depths = body.corners(&melt.density, index);
                let Some(inside) = crossing(&depths) else {
                    continue;
                };
                let mut at = cell.as_vec3() + inside;
                let mut normal = melt.slope(at).normalize_or(Vec3::Y);
                let mut color = [255; 4];
                let mut uv = Vec2::ZERO;
                let mut sheet = NONE;
                if let Some(skin) = body.skin.get(body.skins[index] as usize) {
                    // How much of the old surface is left here.
                    let whole = body.corners(&body.depth, index);
                    let moved = depths.iter().zip(&whole);
                    let moved =
                        moved.fold(0.0f32, |most, (now, before)| most.max((now - before).abs()));
                    let share = 1.0 - smoothstep(0.0, 1.0, moved);
                    let old = crossing(&whole).unwrap_or(inside);
                    at += (skin.at - cell.as_vec3() - old) * share;
                    normal = normal.lerp(skin.normal, share).normalize_or(skin.normal);
                    (color, uv, sheet) = (skin.color, skin.uv, skin.triangle);
                }
                let soft = grid.sample(&melt.melt, at);
                let sags = smoothstep(0.1, 0.5, soft) * (1.0 - smoothstep(GONE * 0.6, GONE, soft));
                let place = at + melt.down() * (sags * SAGS);
                let mut vertex = Vertex::new(grid.place(place), normal, uv);
                vertex.color = color;
                points[point(cell)] = shape.vertices.len() as u32;
                shape.vertices.push(vertex);
                shape.heat.push(heat_at(melt, at, normal));
                shape.places.push((at, normal));
                sheets.push(sheet);
            }
        }
    }
    if shape.vertices.is_empty() {
        return shape;
    }

    // (along the edge, and the two directions to the cells around it)
    let ways = [
        (IVec3::X, IVec3::Y, IVec3::Z),
        (IVec3::Y, IVec3::Z, IVec3::X),
        (IVec3::Z, IVec3::X, IVec3::Y),
    ];
    let low = first.max(IVec3::ONE);
    for z in low.z..high.z {
        for y in low.y..high.y {
            for x in low.x..high.x {
                let at = IVec3::new(x, y, z);
                let index = grid.index(at);
                let here = melt.density[index] > 0.0;
                for (axis, (_, u, v)) in ways.into_iter().enumerate() {
                    if (melt.density[index + steps[axis]] > 0.0) == here {
                        continue;
                    }
                    let mut around =
                        [at - u - v, at - v, at, at - u].map(|cell| points[point(cell)]);
                    if around.contains(&NONE) {
                        continue;
                    }
                    if !here {
                        around.reverse();
                    }
                    if has_image {
                        join_image(melt, &mut shape, &mut sheets, &mut around);
                    }
                    let [a, b, c, d] = around;
                    // The shorter way across bends less.
                    let place = |index: u32| Vec3::from(shape.vertices[index as usize].position);
                    let is_short =
                        place(a).distance_squared(place(c)) <= place(b).distance_squared(place(d));
                    shape.indices.extend(match is_short {
                        true => [a, b, c, a, c, d],
                        false => [a, b, d, b, c, d],
                    });
                }
            }
        }
    }
    shape
}

/// Images have borders: two points next to each other can lie in very
/// different places of it. Then all corners of a square go on in the image of
/// one of them.
fn join_image(melt: &Melt, shape: &mut Shape, sheets: &mut Vec<u32>, corners: &mut [u32; 4]) {
    let known = corners.map(|corner| sheets[corner as usize]);
    let Some(sheet) = known.into_iter().find(|sheet| *sheet != NONE) else {
        return;
    };
    let sheet_at = &melt.body.sheets[sheet as usize];
    let places = corners.map(|corner| shape.places[corner as usize].0);
    let wanted = places.map(|place| sheet_at.at(place));
    let wide = wanted
        .iter()
        .fold(0.0f32, |most, uv| most.max(uv.distance(wanted[0])));
    let limit = (wide * 1.5).max(0.004);
    let fits = corners
        .iter()
        .zip(known)
        .zip(wanted)
        .all(|((corner, sheet), wanted)| {
            let uv = Vec2::from(shape.vertices[*corner as usize].uv);
            sheet != NONE && uv.distance(wanted) <= limit
        });
    if fits {
        return;
    }
    for ((corner, wanted), known) in corners.iter_mut().zip(wanted).zip(known) {
        let old = *corner as usize;
        if known != NONE && Vec2::from(shape.vertices[old].uv).distance(wanted) < 1e-4 {
            continue;
        }
        let mut vertex = shape.vertices[old];
        vertex.uv = wanted.into();
        *corner = shape.vertices.len() as u32;
        shape.vertices.push(vertex);
        shape.heat.push(shape.heat[old]);
        shape.places.push(shape.places[old]);
        sheets.push(sheet);
    }
}
