//! The surface of colliders as triangles, for whoever has to know what they
//! look like without simulating them.

use rapier2d::parry::transformation::convex_hull as flat_hull;
use rapier3d::parry::shape::{Ball, Capsule};
use rapier3d::parry::transformation::try_convex_hull;
use real_engine::glam::{IVec2, Vec2, Vec3};

use crate::components::{Collider, ColliderShape, Dimension};

/// Triangles that face outwards, counted against the clock.
pub type Surface = (Vec<Vec3>, Vec<[u32; 3]>);

/// Into how many pieces round things are cut.
const ROUND: u32 = 12;

impl Collider {
    /// Its surface around the entity, with the scale of the entity worked in as
    /// physics does it. In 2D it is flat, at Z 0. `None` if it has none that
    /// can be simulated.
    pub fn surface(&self, scale: Vec3, dimension: Dimension) -> Option<Surface> {
        let is_flat = dimension == Dimension::D2;
        let size = scale.abs();
        let positive = |value: f32| value.is_finite() && value > 0.0;
        let (mut points, triangles) = match &self.shape {
            ColliderShape::Box { size: full } => {
                let half = *full * size * 0.5;
                if !positive(half.x) || !positive(half.y) || !(is_flat || positive(half.z)) {
                    return None;
                }
                match is_flat {
                    true => polygon(
                        &[(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                            .map(|(x, y)| Vec2::new(x, y) * half.truncate()),
                    ),
                    false => {
                        let corners = (0..8).map(|index| {
                            let side = |bit: i32| if index >> bit & 1 == 0 { -1.0 } else { 1.0 };
                            half * Vec3::new(side(0), side(1), side(2))
                        });
                        hull(&corners.collect::<Vec<_>>())?
                    }
                }
            }
            ColliderShape::Sphere { radius } => {
                let widest = if is_flat {
                    size.x.max(size.y)
                } else {
                    size.max_element()
                };
                let radius = radius * widest;
                if !positive(radius) {
                    return None;
                }
                match is_flat {
                    true => polygon(&circle(radius, 0.0)),
                    false => Ball::new(radius).to_trimesh(ROUND, ROUND),
                }
            }
            ColliderShape::Capsule { radius, height } => {
                let radius = radius * if is_flat { size.x } else { size.x.max(size.z) };
                let half = (height * size.y * 0.5 - radius).max(0.0);
                if !positive(radius) || !half.is_finite() {
                    return None;
                }
                match is_flat {
                    true => polygon(&circle(radius, half)),
                    false => Capsule::new_y(half, radius).to_trimesh(ROUND, ROUND / 2),
                }
            }
            ColliderShape::Convex { points } => convex(points, scale, is_flat)?,
            ColliderShape::Parts { parts } => together(
                parts
                    .iter()
                    .filter_map(|points| convex(points, scale, is_flat)),
            ),
            ColliderShape::Cells { cells, size, .. } => {
                let size = *size * scale.truncate();
                if !is_flat || !positive(size.x.abs()) || !positive(size.y.abs()) {
                    return None;
                }
                together(rectangles(cells).into_iter().map(|(first, last)| {
                    let (a, b) = (first.as_vec2() * size, (last + IVec2::ONE).as_vec2() * size);
                    let (low, high) = (a.min(b), a.max(b));
                    polygon(&[
                        low,
                        Vec2::new(high.x, low.y),
                        high,
                        Vec2::new(low.x, high.y),
                    ])
                }))
            }
            ColliderShape::Mesh { vertices, indices } => {
                let mut triangles = indices.clone();
                // Mirrored triangles face the other way.
                if scale.x * scale.y * scale.z < 0.0 {
                    triangles
                        .iter_mut()
                        .for_each(|triangle| triangle.swap(1, 2));
                }
                (
                    vertices.iter().map(|point| *point * scale).collect(),
                    triangles,
                )
            }
        };
        let offset = self.offset * scale;
        for point in &mut points {
            *point += offset;
            if is_flat {
                point.z = 0.0;
            }
        }
        (!triangles.is_empty()).then_some((points, triangles))
    }
}

/// The hull around points before the scale.
fn convex(points: &[Vec3], scale: Vec3, is_flat: bool) -> Option<Surface> {
    let points: Vec<Vec3> = points.iter().map(|point| *point * scale).collect();
    if !points.iter().all(|point| point.is_finite()) {
        return None;
    }
    if !is_flat {
        return hull(&points);
    }
    let flat: Vec<Vec2> = points.iter().map(|p| p.truncate()).collect();
    (flat.len() >= 3).then(|| polygon(&flat_hull(&flat)))
}

fn together(parts: impl Iterator<Item = Surface>) -> Surface {
    let (mut points, mut triangles) = Surface::default();
    for (more, corners) in parts {
        let start = points.len() as u32;
        points.extend(more);
        triangles.extend(corners.iter().map(|corners| corners.map(|at| at + start)));
    }
    (points, triangles)
}

/// The same places in few rectangles, each with its first and last place.
fn rectangles(cells: &[IVec2]) -> Vec<(IVec2, IVec2)> {
    let mut cells = cells.to_vec();
    cells.sort_unstable_by_key(|at| (at.y, at.x));
    cells.dedup();
    let mut rows: Vec<(IVec2, IVec2)> = Vec::new();
    for at in cells {
        match rows.last_mut() {
            Some((_, last)) if *last + IVec2::X == at => *last = at,
            _ => rows.push((at, at)),
        }
    }
    // Rows that are as wide as those below them join them.
    rows.sort_unstable_by_key(|(first, last)| (first.x, last.x, first.y));
    let mut joined: Vec<(IVec2, IVec2)> = Vec::new();
    for (first, end) in rows {
        match joined.last_mut() {
            Some((below, last)) if (below.x, last.x, last.y + 1) == (first.x, end.x, first.y) => {
                *last = end
            }
            _ => joined.push((first, end)),
        }
    }
    joined
}

fn hull(points: &[Vec3]) -> Option<Surface> {
    (points.len() >= 4)
        .then(|| try_convex_hull(points).ok())
        .flatten()
}

/// The outline of a circle, or of one that is drawn out along Y.
fn circle(radius: f32, half: f32) -> Vec<Vec2> {
    let points = (0..ROUND * 2).map(|step| {
        let angle = (step as f32 + 0.5) / ROUND as f32 * std::f32::consts::PI;
        let point = Vec2::from_angle(angle) * radius;
        point + Vec2::Y * half.copysign(point.y)
    });
    points.collect()
}

/// The inside of a convex outline.
fn polygon(outline: &[Vec2]) -> Surface {
    let points = outline.iter().map(|point| point.extend(0.0)).collect();
    let last = outline.len().saturating_sub(1) as u32;
    (
        points,
        (1..last).map(|index| [0, index, index + 1]).collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Positive only if the triangles face outwards.
    fn volume((points, triangles): &Surface) -> f32 {
        let one = |[a, b, c]: &[u32; 3]| {
            let [a, b, c] = [a, b, c].map(|index| points[*index as usize]);
            a.dot(b.cross(c)) / 6.0
        };
        triangles.iter().map(one).sum()
    }

    fn area((points, triangles): &Surface) -> f32 {
        let one = |[a, b, c]: &[u32; 3]| {
            let [a, b, c] = [a, b, c].map(|index| points[*index as usize]);
            (b - a).cross(c - a).z * 0.5
        };
        triangles.iter().map(one).sum()
    }

    #[test]
    fn surfaces_have_the_size_of_what_is_simulated() {
        let corners = vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z];
        let scale = Vec3::new(2.0, -1.0, 1.0);
        for (collider, wanted, flat) in [
            (Collider::cuboid(Vec3::new(1.0, 2.0, 3.0)), 12.0, 4.0),
            (Collider::sphere(0.5), 4.19, std::f32::consts::PI),
            (Collider::capsule(0.25, 2.0), 1.31, 1.79),
            (Collider::convex(corners.clone()), 0.33, 1.0),
            (
                Collider::mesh(corners, vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]]),
                0.33,
                f32::NAN,
            ),
        ] {
            let collider = collider.with_offset(Vec3::new(3.0, 1.0, 0.0));
            let surface = collider.surface(scale, Dimension::D3).unwrap();
            let found = volume(&surface);
            assert!(
                (found / wanted - 1.0).abs() < 0.12,
                "{:?} {found}",
                collider.shape
            );
            if !flat.is_nan() {
                let found = area(&collider.surface(scale, Dimension::D2).unwrap()).abs();
                assert!(
                    (found / flat - 1.0).abs() < 0.05,
                    "{:?} {found}",
                    collider.shape
                );
            }
        }
        // An L of five places and one alone, then two slopes.
        let cells = [(0, 0), (1, 0), (2, 0), (0, 1), (0, 2), (4, 4)].map(IVec2::from);
        assert_eq!(rectangles(&cells).len(), 3);
        let grid = Collider::new(ColliderShape::Cells {
            cells: cells.to_vec(),
            border: Vec::new(),
            size: Vec2::new(0.5, 1.0),
        });
        let slope = vec![Vec3::ZERO, Vec3::X, Vec3::ONE.with_z(0.0)];
        let slopes = Collider::new(ColliderShape::Parts {
            parts: vec![slope.clone(), slope],
        });
        for (collider, wanted) in [(&grid, 6.0), (&slopes, 2.0)] {
            let surface = collider.surface(scale, Dimension::D2).unwrap();
            assert!((area(&surface) - wanted).abs() < 1e-4, "{surface:?}");
        }
        assert!(grid.surface(scale, Dimension::D3).is_none());
        assert!(Collider::sphere(0.0)
            .surface(Vec3::ONE, Dimension::D3)
            .is_none());
    }
}
