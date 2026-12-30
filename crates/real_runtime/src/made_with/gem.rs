//! The engine's gem as a solid, for the start screen: polished gold or clear like glass. It is drawn here and not on the
//! graphics card, so that it looks the same in 2D games, in browsers and in the editor, and needs
//! nothing of the scene that loads behind it.

use real_engine::background;
use real_engine::prelude::*;

/// The shape is that of `tools/gem.mjs` of A-Real-Engine-Website: radius and height of the flat top
/// and of the widest ring, and how deep the point lies.
const SIDES: usize = 7;
const TOP: (f32, f32) = (0.58, 0.5);
const EDGE: (f32, f32) = (1.0, 0.08);
const POINT: f32 = -1.34;
const FACES: usize = 1 + 2 * SIDES;
/// How it is seen, in degrees.
const FROM_ABOVE: f32 = 24.0;
const TILT: f32 = -12.0;
/// The middle of what is seen of it, and how much of the picture half of it takes.
const MIDDLE: f32 = -0.25;
const REACH: f32 = 1.06;

/// How much slower light is in it than in air. Between glass (1.5) and diamond (2.4).
const DENSITY: f32 = 1.9;
/// How much of red, green and blue is lost on the way through. What is left is gold.
const LOST: Vec3 = Vec3::new(0.03, 0.34, 2.2);
/// What its faces throw back looks a little golden too, as it does in the logo.
const SHEEN: Vec3 = Vec3::new(1.15, 0.86, 0.50);
/// How often light is followed from wall to wall inside.
const BOUNCES: usize = 4;
/// So wide are the bright lines where two faces meet.
const SEAM: f32 = 0.014;
/// Pixels at the seams and at the outline are looked at this often in each direction.
const FINE: usize = 2;

/// What the gem is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finish {
    /// Clear and golden: light goes through it.
    Glass,
    /// Polished gold.
    Metal,
}

/// How much of red, green and blue polished gold throws back.
const GOLD: Vec3 = Vec3::new(1.0, 0.54, 0.085);
/// Its sides are a little rounded, so that what they mirror runs over them.
const BULGE: f32 = 0.62;
/// The bright edges of the metal are wider.
const BEVEL: f32 = 0.022;
/// A gleam runs over it: when it begins, how long it takes, in seconds, and how wide it is.
const GLEAM_AT: f32 = 0.55;
const GLEAM_TAKES: f32 = 0.85;
const GLEAM: f32 = 0.16;

/// A flat side: the points of the solid are where `normal * point <= far`.
#[derive(Clone, Copy)]
struct Face {
    normal: Vec3,
    far: f32,
    middle: Vec3,
}

/// The gem at one moment, turned by some radians.
pub struct Gem {
    faces: [Face; FACES],
}

impl Gem {
    pub fn new(turn: f32) -> Self {
        let step = std::f32::consts::TAU / SIDES as f32;
        let look = Quat::from_rotation_z(-TILT.to_radians())
            * Quat::from_rotation_x(FROM_ABOVE.to_radians())
            * Quat::from_rotation_y(turn);
        let corner = |(radius, height): (f32, f32), side: usize| {
            let (sin, cos) = (step * side as f32).sin_cos();
            Vec3::new(sin * radius, height, cos * radius)
        };
        let face = |a: Vec3, b: Vec3, c: Vec3| {
            let normal = (b - a).cross(c - a).normalize();
            // Outwards, away from a point inside.
            let normal = if normal.dot(a) < 0.0 { -normal } else { normal };
            Face {
                normal: look * normal,
                far: normal.dot(a),
                middle: look * ((a + b + c) / 3.0),
            }
        };
        let mut faces = [Face {
            normal: look * Vec3::Y,
            far: TOP.1,
            middle: look * Vec3::Y * TOP.1,
        }; FACES];
        for side in 0..SIDES {
            let (a, b) = (corner(EDGE, side), corner(EDGE, side + 1));
            faces[1 + side] = face(a, b, corner(TOP, side));
            faces[1 + SIDES + side] = face(a, b, Vec3::new(0.0, POINT, 0.0));
        }
        Self { faces }
    }

    /// Where a straight view into the picture meets it: the face, the point, and how far the next seam is.
    fn meet(&self, x: f32, y: f32) -> Option<(usize, Vec3, f32)> {
        let (mut near, mut far, mut front) = (f32::MAX, f32::MIN, 0);
        // The view goes along -Z, so faces that look at us have a positive z.
        for (index, face) in self.faces.iter().enumerate() {
            let left = face.far - face.normal.x * x - face.normal.y * y;
            let Vec3 { z, .. } = face.normal;
            if z > 1e-4 {
                if left / z < near {
                    (near, front) = (left / z, index);
                }
            } else if z < -1e-4 {
                far = far.max(left / z);
            } else if left < 0.0 {
                return None;
            }
        }
        if near <= far {
            return None;
        }
        let point = Vec3::new(x, y, near);
        let others = self
            .faces
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != front);
        let seam = others.map(|(_, face)| face.far - face.normal.dot(point));
        Some((front, point, seam.fold(f32::MAX, f32::min)))
    }

    /// From a point inside to the wall that is hit first.
    fn wall(&self, from: Vec3, along: Vec3) -> (f32, Vec3) {
        let mut found = (f32::MAX, Vec3::Y);
        for face in &self.faces {
            let speed = face.normal.dot(along);
            if speed > 1e-5 {
                let way = (face.far - face.normal.dot(from)) / speed;
                if way < found.0 {
                    found = (way.max(0.0), face.normal);
                }
            }
        }
        found
    }

    /// The light that comes out of it towards us.
    fn light(&self, front: usize, point: Vec3, seam: f32) -> Vec3 {
        let view = Vec3::NEG_Z;
        let normal = self.faces[front].normal;
        let mirrored = reflected(-normal.dot(view));
        let mut seen = studio(view - 2.0 * view.dot(normal) * normal) * mirrored * SHEEN;
        let (mut at, mut left) = (point, Vec3::splat(1.0 - mirrored));
        let mut along = bent(view, normal, 1.0 / DENSITY).unwrap_or(view);
        for _ in 0..BOUNCES {
            let (way, wall) = self.wall(at, along);
            at += along * way;
            left *= (-LOST * way).exp();
            let mirrored = match bent(along, -wall, DENSITY) {
                Some(out) => {
                    let mirrored = reflected(out.dot(wall));
                    seen += left * studio(out) * (1.0 - mirrored);
                    mirrored
                }
                None => 1.0,
            };
            left *= mirrored;
            along -= 2.0 * along.dot(wall) * wall;
        }
        seen += left * AROUND;
        let line = 1.0 - (seam / SEAM).clamp(0.0, 1.0);
        seen + Vec3::new(1.0, 0.86, 0.55) * line * (0.10 + 0.35 * normal.dot(KEY).max(0.0))
    }

    /// The light that polished gold throws towards us, so many seconds after the start.
    fn gold(&self, front: usize, point: Vec3, seam: f32, seconds: f32) -> Vec3 {
        let Face { normal, middle, .. } = self.faces[front];
        let round = (normal + (point - middle) * BULGE).normalize();
        let along = Vec3::NEG_Z + 2.0 * round.z * round;
        let slant = (1.0 - round.z.clamp(0.0, 1.0)).powi(5);
        let mut seen = hall(along) * 1.1 * GOLD.lerp(Vec3::ONE, slant * 0.25);
        let line = 1.0 - (seam / BEVEL).clamp(0.0, 1.0);
        seen += Vec3::new(1.0, 0.84, 0.50) * line * (0.05 + 0.55 * normal.dot(KEY).max(0.0));
        // From the upper left to the lower right.
        let gone = (seconds - GLEAM_AT) / GLEAM_TAKES * 3.4 - 1.7;
        let far = (point.x * 0.85 - (point.y - MIDDLE) * 0.53 - gone) / GLEAM;
        seen + Vec3::new(1.1, 0.85, 0.42) * (-far * far).exp()
    }

    /// Which side is seen at a place from 0 to 1, and how bright it is as one color.
    pub fn side(&self, x: f32, y: f32) -> Option<(usize, f32)> {
        let place = |share: f32| (share * 2.0 - 1.0) * REACH;
        let (front, ..) = self.meet(place(x), MIDDLE - place(y))?;
        let bright = self.faces[front].normal.dot(KEY.normalize());
        Some((front, (0.45 + 0.55 * bright).clamp(0.0, 1.0)))
    }

    /// The gem in a square, with clear surroundings, so many seconds after the start.
    pub fn picture(&self, side: u32, finish: Finish, seconds: f32) -> Image {
        let count = side as usize;
        let look = |x: f32, y: f32| {
            let place = |pixel: f32| (pixel / side as f32 * 2.0 - 1.0) * REACH;
            self.meet(place(x), MIDDLE - place(y))
        };
        let met = background::each(count, |y| -> Vec<_> {
            let row = (0..count).map(|x| look(x as f32 + 0.5, y as f32 + 0.5));
            row.collect()
        });
        let front = |x: usize, y: usize| met[y][x].as_ref().map(|found| found.0);
        // At an edge there is more than one face in a pixel.
        let is_plain = |x: usize, y: usize| {
            let own = front(x, y);
            (x == 0 || front(x - 1, y) == own)
                && (x + 1 == count || front(x + 1, y) == own)
                && (y == 0 || front(x, y - 1) == own)
                && (y + 1 == count || front(x, y + 1) == own)
        };
        let light = |found: Option<(usize, Vec3, f32)>| {
            found.map(|(front, point, seam)| match finish {
                Finish::Glass => shown(self.light(front, point, seam)),
                Finish::Metal => shown(self.gold(front, point, seam, seconds)),
            })
        };
        let pixel = |x: usize, y: usize| -> [u8; 4] {
            let (mut sum, mut hits, mut looks) = (Vec3::ZERO, 0.0, 0.0);
            let mut add = |found: Option<Vec3>| {
                looks += 1.0;
                if let Some(color) = found {
                    sum += color;
                    hits += 1.0;
                }
            };
            if is_plain(x, y) {
                add(light(met[y][x]));
            } else {
                let inside = |part: usize| (part as f32 + 0.5) / FINE as f32;
                for part in 0..FINE * FINE {
                    let (right, down) = (inside(part % FINE), inside(part / FINE));
                    add(light(look(x as f32 + right, y as f32 + down)));
                }
            }
            let color = sum / f32::max(hits, 1.0);
            let share = [color.x, color.y, color.z, hits / looks];
            share.map(|part| (part * 255.0).round() as u8)
        };
        let rows = background::each(count, |y| -> Vec<u8> {
            (0..count).flat_map(|x| pixel(x, y)).collect()
        });
        Image {
            width: side,
            height: side,
            rgba: rows.concat(),
            nearest: false,
        }
    }
}

/// Where the largest lamp is.
const KEY: Vec3 = Vec3::new(-0.62, 0.70, 0.35);
/// The light that comes from everywhere.
const AROUND: Vec3 = Vec3::new(0.10, 0.085, 0.075);

/// What is around the gem: a dark room with soft lamps, which show in its faces.
fn studio(along: Vec3) -> Vec3 {
    let lamp = |place: Vec3, from: f32, to: f32| {
        let share = ((along.dot(place) - from) / (to - from)).clamp(0.0, 1.0);
        share * share * (3.0 - 2.0 * share)
    };
    let up = along.y * 0.5 + 0.5;
    AROUND
        + Vec3::new(0.50, 0.38, 0.24) * up * up
        + Vec3::new(3.4, 3.1, 2.7) * lamp(KEY, 0.80, 0.93)
        + Vec3::new(1.7, 1.5, 1.3) * lamp(Vec3::new(0.86, 0.22, -0.46), 0.80, 0.95)
        + Vec3::new(1.5, 1.2, 0.8) * lamp(Vec3::new(-0.35, -0.55, -0.76), 0.78, 0.96)
        + Vec3::new(1.6, 1.6, 1.6) * lamp(Vec3::new(0.40, 0.90, -0.17), 0.90, 0.97)
        + Vec3::new(1.2, 0.95, 0.6) * lamp(Vec3::new(0.30, -0.80, 0.52), 0.86, 0.97)
}

/// What polished metal mirrors: bright softboxes above, a dark line at the height of the eyes and a
/// warm floor. The hard change between them is what looks like metal.
fn hall(along: Vec3) -> Vec3 {
    let ease = |from: f32, to: f32, value: f32| {
        let share = ((value - from) / (to - from)).clamp(0.0, 1.0);
        share * share * (3.0 - 2.0 * share)
    };
    let up = along.y;
    let floor = Vec3::new(0.50, 0.36, 0.24) * ease(-0.30, -0.95, up);
    let wall = Vec3::splat(0.42) * ease(-0.02, 0.10, up) * (1.0 - 0.75 * ease(0.10, 0.85, up));
    let lamp = Vec3::splat(1.5) * ease(0.72, 0.97, along.dot(KEY.normalize()));
    let strip = Vec3::splat(0.9) * ease(0.90, 0.97, along.dot(Vec3::new(0.85, 0.40, 0.34)));
    let above = Vec3::splat(0.55) * ease(0.80, 0.98, along.dot(Vec3::new(0.10, 0.99, -0.10)));
    let low =
        Vec3::new(0.75, 0.6, 0.45) * ease(0.86, 0.99, along.dot(Vec3::new(0.35, -0.80, 0.49)));
    Vec3::new(0.05, 0.035, 0.03) + floor + wall + lamp + strip + above + low
}

/// How much a face throws back. `slant` is 1 for a straight look at it.
fn reflected(slant: f32) -> f32 {
    let straight = ((DENSITY - 1.0) / (DENSITY + 1.0)).powi(2);
    straight + (1.0 - straight) * (1.0 - slant.clamp(0.0, 1.0)).powi(5)
}

/// The way of light behind a face, or none if all of it stays inside.
fn bent(along: Vec3, normal: Vec3, ratio: f32) -> Option<Vec3> {
    let slant = -normal.dot(along);
    let rest = 1.0 - ratio * ratio * (1.0 - slant * slant);
    (rest >= 0.0).then(|| along * ratio + normal * (ratio * slant - rest.sqrt()))
}

/// Light as a color of the screen, from 0 to 1. Bright light gets paler instead of clipping.
fn shown(light: Vec3) -> Vec3 {
    let toned = Vec3::ONE - (-light * 2.3).exp();
    toned.powf(1.0 / 2.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gem_is_golden_in_the_middle_and_clear_around() {
        for turn in [0.0, 0.4, 2.0] {
            let picture = Gem::new(turn).picture(48, Finish::Glass, 0.0);
            let pixel = |x: usize, y: usize| &picture.rgba[(y * 48 + x) * 4..][..4];
            let middle = pixel(24, 22);
            assert_eq!(middle[3], 255);
            assert!(middle[0] > middle[2], "more red than blue: {middle:?}");
            for corner in [(0, 0), (47, 0), (0, 47), (47, 47)] {
                assert_eq!(pixel(corner.0, corner.1)[3], 0);
            }
        }
    }

    #[test]
    fn nothing_of_it_is_cut_off() {
        for step in 0..12 {
            let picture = Gem::new(step as f32 * 0.075).picture(64, Finish::Metal, 0.0);
            for at in 0..64 {
                for (x, y) in [(at, 0), (at, 63), (0, at), (63, at)] {
                    assert_eq!(picture.rgba[(y * 64 + x) * 4 + 3], 0, "{x}, {y}");
                }
            }
        }
    }
}
