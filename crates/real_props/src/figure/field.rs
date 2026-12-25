//! Soft shapes: a function says how far each place is from the surface, and a
//! mesh is laid around where that is zero. So limbs, clothes and faces flow into
//! each other without seams.

use std::collections::HashMap;

use real_engine::prelude::*;

/// Melts two shapes together where they are closer than `soft`.
pub fn join(a: f32, b: f32, soft: f32) -> f32 {
    let near = (soft - (a - b).abs()).max(0.0) / soft.max(1e-5);
    a.min(b) - near * near * soft * 0.25
}

/// Takes the second shape out of the first, with a soft edge.
pub fn cut(a: f32, b: f32, soft: f32) -> f32 {
    -join(-a, b, soft)
}

pub fn ball(at: Vec3, middle: Vec3, radius: f32) -> f32 {
    at.distance(middle) - radius
}

/// Stretched differently along X, Y and Z.
pub fn egg(at: Vec3, middle: Vec3, size: Vec3) -> f32 {
    let place = at - middle;
    let (one, two) = ((place / size).length(), (place / (size * size)).length());
    if two < 1e-6 {
        return -size.min_element();
    }
    one * (one - 1.0) / two
}

/// From one ball to another one.
pub fn limb(at: Vec3, (from, thick): (Vec3, f32), (to, thin): (Vec3, f32)) -> f32 {
    let along = to - from;
    let part = ((at - from).dot(along) / along.length_squared().max(1e-9)).clamp(0.0, 1.0);
    at.distance(from + along * part) - (thick + (thin - thick) * part)
}

/// A box with round edges.
pub fn slab(at: Vec3, middle: Vec3, half: Vec3, round: f32) -> f32 {
    let away = (at - middle).abs() - half + Vec3::splat(round);
    away.max(Vec3::ZERO).length() + away.max_element().min(0.0) - round
}

/// The mesh around everything where `distance` is below zero, between two
/// corners: places and directions of its vertices, and its triangles. `cell` is
/// about how long its edges are.
pub struct Skinned {
    pub places: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
}

pub fn wrap(low: Vec3, high: Vec3, cell: f32, distance: impl Fn(Vec3) -> f32) -> Skinned {
    let count = ((high - low) / cell).ceil();
    let [wide, tall, deep] = count.to_array().map(|count| count as usize + 2);
    let place = |x: usize, y: usize, z: usize| {
        low + (Vec3::new(x as f32, y as f32, z as f32) - Vec3::splat(0.5)) * cell
    };
    let at = |x: usize, y: usize, z: usize| (z * tall + y) * wide + x;
    let mut far = vec![0.0f32; wide * tall * deep];
    for z in 0..deep {
        for y in 0..tall {
            let mut x = 0;
            while x < wide {
                let own = distance(place(x, y, z));
                far[at(x, y, z)] = own;
                // Nothing can change its sign so far away.
                let skip = ((own.abs() * 0.6 / cell) as usize).min(wide - x - 1);
                for next in 1..=skip {
                    far[at(x + next, y, z)] = own;
                }
                x += skip + 1;
            }
        }
    }
    let slope = |at: Vec3| {
        let step = cell * 0.2;
        let along = |way: Vec3| distance(at + way * step) - distance(at - way * step);
        Vec3::new(along(Vec3::X), along(Vec3::Y), along(Vec3::Z)).normalize_or(Vec3::Y)
    };
    let mut known: HashMap<usize, u32> = HashMap::new();
    let mut places = Vec::new();
    for z in 0..deep - 1 {
        for y in 0..tall - 1 {
            for x in 0..wide - 1 {
                let corner = |bits: usize| (x + (bits & 1), y + (bits >> 1 & 1), z + (bits >> 2));
                let value = |bits: usize| {
                    let (x, y, z) = corner(bits);
                    far[at(x, y, z)]
                };
                let inside = (0..8).filter(|bits| value(*bits) < 0.0).count();
                if inside == 0 || inside == 8 {
                    continue;
                }
                let (mut sum, mut crossed) = (Vec3::ZERO, 0.0);
                for from in 0..8usize {
                    for axis in 0..3 {
                        let to = from | 1 << axis;
                        if to == from || (value(from) < 0.0) == (value(to) < 0.0) {
                            continue;
                        }
                        let part = value(from) / (value(from) - value(to));
                        let [from, to] = [from, to].map(|bits| {
                            let (x, y, z) = corner(bits);
                            place(x, y, z)
                        });
                        sum += from.lerp(to, part);
                        crossed += 1.0;
                    }
                }
                let mut spot = sum / crossed;
                for _ in 0..2 {
                    let off = distance(spot).clamp(-cell * 0.5, cell * 0.5);
                    spot -= slope(spot) * off;
                }
                known.insert(at(x, y, z), places.len() as u32);
                places.push(spot);
            }
        }
    }
    let mut triangles = Vec::new();
    for z in 1..deep - 1 {
        for y in 1..tall - 1 {
            for x in 1..wide - 1 {
                let is_in = far[at(x, y, z)] < 0.0;
                // The four cells around each edge that the surface goes through.
                let edges = [
                    (
                        at(x + 1, y, z),
                        [(0, 0, 0), (0, 1, 0), (0, 1, 1), (0, 0, 1)],
                    ),
                    (
                        at(x, y + 1, z),
                        [(0, 0, 0), (0, 0, 1), (1, 0, 1), (1, 0, 0)],
                    ),
                    (
                        at(x, y, z + 1),
                        [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)],
                    ),
                ];
                for (next, around) in edges {
                    if (far[next] < 0.0) == is_in {
                        continue;
                    }
                    let four = around.map(|(dx, dy, dz)| known.get(&at(x - dx, y - dy, z - dz)));
                    let [Some(&a), Some(&b), Some(&c), Some(&d)] = four else {
                        continue;
                    };
                    let [a, b, c, d] = if is_in { [a, b, c, d] } else { [d, c, b, a] };
                    // The shorter way across is flatter.
                    let long =
                        |a: u32, b: u32| places[a as usize].distance_squared(places[b as usize]);
                    if long(a, c) <= long(b, d) {
                        triangles.extend([[a, b, c], [a, c, d]]);
                    } else {
                        triangles.extend([[a, b, d], [b, c, d]]);
                    }
                }
            }
        }
    }
    let normals = places.iter().map(|at| slope(*at)).collect();
    Skinned {
        places,
        normals,
        triangles,
    }
}

/// From outside along a line to the first place of the surface.
pub fn touch(from: Vec3, way: Vec3, distance: impl Fn(Vec3) -> f32) -> Vec3 {
    let mut at = from;
    for _ in 0..60 {
        let far = distance(at);
        if far < 1e-4 {
            break;
        }
        at += way * far * 0.7;
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ball_is_closed_and_looks_outward() {
        let ball = wrap(Vec3::splat(-1.0), Vec3::splat(1.0), 0.2, |at| {
            at.length() - 0.8
        });
        let mut volume = 0.0;
        for three in &ball.triangles {
            let [a, b, c] = three.map(|index| ball.places[index as usize]);
            volume += a.cross(b).dot(c) / 6.0;
        }
        let whole = 4.0 / 3.0 * std::f32::consts::PI * 0.8f32.powi(3);
        assert!((volume / whole - 1.0).abs() < 0.08, "{volume} {whole}");
        let fits = |(at, normal): (&Vec3, &Vec3)| {
            (at.length() - 0.8).abs() < 0.01 && at.dot(*normal) > 0.7
        };
        assert!(ball.places.iter().zip(&ball.normals).all(fits));
    }
}
