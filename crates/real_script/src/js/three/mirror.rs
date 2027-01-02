//! What smooth things mirror on pages for three.js: a small scene that a page bakes
//! with `PMREMGenerator`, or an image of the surroundings. It is blurred beforehand for
//! rough things, as three.js does it. `own_picture` in `lighting.wgsl` reads the image.

use std::f32::consts::{PI, TAU};

use super::*;

/// The sharp part of the image, which lies at its top.
const WIDTH: u32 = 256;
const HEIGHT: u32 = 128;
/// Below it, the same for five steps of roughness, each so many rows high.
const ROUGH: [f32; 5] = [0.2, 0.4, 0.6, 0.8, 1.0];
const ROWS: u32 = 64;
/// The blur is worked out for fewer places, which nobody can see.
const COARSE: u32 = 64;
const FINE: u32 = 128;
/// Light counts up to here, so that it fits into an image.
const BRIGHTEST: f32 = 48.0;
/// Larger scenes would take too long. They are mirrored as a few colors.
const MOST_TRIANGLES: usize = 4000;
/// Further away, `PMREMGenerator` sees nothing.
const FAR: f32 = 100.0;
/// Numbers for each thing of a baked scene, and for each light in it.
const THING: usize = 31;
const LIGHT: usize = 12;
/// Bits of a thing.
const BOTH_SIDES: u32 = 1;
const LIT: u32 = 2;
const PAINTED: u32 = 4;

struct Triangle<'a> {
    at: Vec3,
    sides: [Vec3; 2],
    thing: &'a Thing<'a>,
    uv: [Vec2; 3],
    paint: [Vec3; 3],
}

struct Thing<'a> {
    flags: u32,
    image: Option<&'a Image>,
    color: Vec3,
    glow: Vec3,
    uv: [f32; 6],
}

struct Lamp {
    kind: u32,
    color: Vec3,
    other: Vec3,
    at: Vec3,
    reach: f32,
    decay: f32,
}

impl Lamp {
    /// What falls onto a place that faces a direction.
    fn light(&self, place: Vec3, normal: Vec3) -> Vec3 {
        match self.kind {
            0 => self.color,
            1 => self.other.lerp(self.color, normal.dot(self.at) * 0.5 + 0.5),
            2 => self.color * normal.dot(self.at).max(0.0),
            _ => {
                let way = self.at - place;
                let far = way.length().max(0.01);
                let mut left = far.powf(-self.decay).min(100.0);
                if self.reach > 0.0 {
                    left *= (1.0 - (far / self.reach).powi(4)).clamp(0.0, 1.0).powi(2);
                }
                self.color * normal.dot(way / far).max(0.0) * left
            }
        }
    }
}

fn pixel(image: &Image, x: u32, y: u32) -> Vec3 {
    let at = ((y * image.width + x) * 4) as usize;
    let part = |c: usize| f32::from(image.rgba[at + c]) / 255.0;
    srgb(part(0), part(1), part(2)).truncate()
}

fn light_at(image: &Image, uv: Vec2) -> Vec3 {
    let wrapped = uv - uv.floor();
    let across = ((wrapped.x * image.width as f32) as u32).min(image.width - 1);
    let down = ((wrapped.y * image.height as f32) as u32).min(image.height - 1);
    pixel(image, across, down)
}

/// Where a place of the image looks to, as the sky of the engine has it.
fn way_of(x: u32, y: u32, width: u32, height: u32) -> Vec3 {
    let (down, flat) = ((y as f32 + 0.5) / height as f32 * PI).sin_cos();
    let (up, flat) = (flat, down);
    let (side, back) = (((x as f32 + 0.5) / width as f32 - 0.5) * TAU).sin_cos();
    Vec3::new(side * flat, up, -back * flat)
}

/// What a page baked, seen from one place.
struct Room<'a> {
    triangles: Vec<Triangle<'a>>,
    lamps: Vec<Lamp>,
    behind: Vec3,
    from: Vec3,
}

impl Room<'_> {
    fn look(&self, way: Vec3) -> Vec3 {
        let mut nearest = FAR;
        let mut found = None;
        for triangle in &self.triangles {
            // Möller and Trumbore.
            let [a, b] = triangle.sides;
            let cross = way.cross(b);
            let facing = a.dot(cross);
            let both = triangle.thing.flags & BOTH_SIDES != 0;
            if facing.abs() < 1e-9 || (facing < 0.0 && !both) {
                continue;
            }
            let from = self.from - triangle.at;
            let u = from.dot(cross) / facing;
            if !(0.0..=1.0).contains(&u) {
                continue;
            }
            let other = from.cross(a);
            let v = way.dot(other) / facing;
            let far = b.dot(other) / facing;
            if v < 0.0 || u + v > 1.0 || far <= 1e-3 || far >= nearest {
                continue;
            }
            nearest = far;
            found = Some((triangle, u, v));
        }
        let Some((triangle, u, v)) = found else {
            return self.behind;
        };
        let thing = triangle.thing;
        let parts = [1.0 - u - v, u, v];
        let mut color = thing.color;
        if thing.flags & PAINTED != 0 {
            color *= parts
                .iter()
                .zip(triangle.paint)
                .map(|(part, paint)| paint * *part)
                .sum::<Vec3>();
        }
        if let Some(image) = thing.image {
            let uv: Vec2 = parts
                .iter()
                .zip(triangle.uv)
                .map(|(part, uv)| uv * *part)
                .sum();
            let [x, y, left, top, slant_x, slant_y] = thing.uv;
            let uv = uv * Vec2::new(x, y) + Vec2::new(uv.y, uv.x) * Vec2::new(slant_x, slant_y);
            color *= light_at(image, uv + Vec2::new(left, top));
        }
        if thing.flags & LIT != 0 {
            let normal = triangle.sides[0]
                .cross(triangle.sides[1])
                .normalize_or_zero();
            let normal = if normal.dot(way) > 0.0 {
                -normal
            } else {
                normal
            };
            let place = self.from + way * nearest;
            let light: Vec3 = self
                .lamps
                .iter()
                .map(|lamp| lamp.light(place, normal))
                .sum();
            color *= light / PI;
        }
        color + thing.glow
    }
}

/// The same with every pixel as the middle of `by` times `by` others.
fn smaller(all: &[Vec3], width: u32, by: u32) -> Vec<Vec3> {
    let height = all.len() as u32 / width;
    let (across, down) = (width / by, height / by);
    let mut small = Vec::with_capacity((across * down) as usize);
    for y in 0..down {
        for x in 0..across {
            let rows = (0..by).flat_map(|j| (0..by).map(move |i| (i, j)));
            let sum: Vec3 = rows
                .map(|(i, j)| all[((y * by + j) * width + x * by + i) as usize])
                .sum();
            small.push(sum / (by * by) as f32);
        }
    }
    small
}

/// What a surface of some roughness mirrors into each direction (GGX).
fn blurred(source: &[Vec3], source_width: u32, rough: f32, width: u32) -> Vec<Vec3> {
    let height = source_width / 2;
    let from: Vec<(Vec3, f32, Vec3)> = (0..source.len() as u32)
        .map(|i| {
            let way = way_of(i % source_width, i / source_width, source_width, height);
            // Places near the poles are small.
            (
                way,
                (1.0 - way.y * way.y).max(0.0).sqrt(),
                source[i as usize],
            )
        })
        .collect();
    let sharp = rough.powi(4);
    let mut all = Vec::with_capacity((width * width / 2) as usize);
    for y in 0..width / 2 {
        for x in 0..width {
            let way = way_of(x, y, width, width / 2);
            let (mut sum, mut weights) = (Vec3::ZERO, 0.0);
            for (other, share, light) in &from {
                let toward = way.dot(*other);
                if toward <= 0.0 {
                    continue;
                }
                // The half way between both, squared.
                let half = (1.0 + toward) * 0.5;
                let width = half * (sharp - 1.0) + 1.0;
                let weight = toward * share * sharp / (width * width);
                sum += *light * weight;
                weights += weight;
            }
            all.push(sum / weights.max(1e-9));
        }
    }
    all
}

/// The bright parts are pressed together, which `own_picture` takes back.
fn write(rgba: &mut Vec<u8>, light: Vec3) {
    let light = light.clamp(Vec3::ZERO, Vec3::splat(BRIGHTEST));
    let stored = light / (light + Vec3::ONE);
    let byte = |part: f32| {
        let part = if part <= 0.003_130_8 {
            part * 12.92
        } else {
            1.055 * part.powf(1.0 / 2.4) - 0.055
        };
        (part * 255.0 + 0.5) as u8
    };
    rgba.extend([byte(stored.x), byte(stored.y), byte(stored.z), 255]);
}

/// Every pixel of a coarse image between its neighbors, for a place of a larger one.
fn between(all: &[Vec3], width: u32, across: f32, down: f32) -> Vec3 {
    let height = all.len() as u32 / width;
    let (x, y) = (
        across * width as f32 - 0.5,
        (down * height as f32 - 0.5).clamp(0.0, height as f32 - 1.0),
    );
    let (left, top) = (x.floor(), y.floor());
    let at = |x: f32, y: f32| {
        let x = (x as i32).rem_euclid(width as i32) as u32;
        all[((y as u32).min(height - 1) * width + x) as usize]
    };
    let upper = at(left, top).lerp(at(left + 1.0, top), x - left);
    let lower = at(left, top + 1.0).lerp(at(left + 1.0, top + 1.0), x - left);
    upper.lerp(lower, y - top)
}

/// Makes the image, and gives the colors that stand for all of it and light things.
fn made(look: impl Fn(Vec3) -> Vec3) -> (Image, [Vec3; 3]) {
    let places = (0..HEIGHT).flat_map(|y| (0..WIDTH).map(move |x| (x, y)));
    let sharp: Vec<Vec3> = places
        .map(|(x, y)| look(way_of(x, y, WIDTH, HEIGHT)).clamp(Vec3::ZERO, Vec3::splat(BRIGHTEST)))
        .collect();
    let mut rgba = Vec::with_capacity((WIDTH * (HEIGHT + ROWS * 5) * 4) as usize);
    for light in &sharp {
        write(&mut rgba, *light);
    }
    let fine = smaller(&sharp, WIDTH, WIDTH / FINE);
    let coarse = smaller(&fine, FINE, FINE / COARSE);
    let mut last = Vec::new();
    for rough in ROUGH {
        let all = match rough < 0.3 {
            true => blurred(&fine, FINE, rough, FINE),
            false => blurred(&coarse, COARSE, rough, COARSE),
        };
        let width = if rough < 0.3 { FINE } else { COARSE };
        for y in 0..ROWS {
            for x in 0..WIDTH {
                let (across, down) = (
                    (x as f32 + 0.5) / WIDTH as f32,
                    (y as f32 + 0.5) / ROWS as f32,
                );
                write(&mut rgba, between(&all, width, across, down));
            }
        }
        last = all;
    }
    let row = |y: u32| {
        let first = (y * COARSE) as usize;
        last[first..first + COARSE as usize].iter().sum::<Vec3>() / COARSE as f32
    };
    let colors = [row(0), row(COARSE / 4), row(COARSE / 2 - 1)];
    let image = Image {
        width: WIDTH,
        height: HEIGHT + ROWS * ROUGH.len() as u32,
        rgba,
        nearest: false,
    };
    (image, colors)
}

fn triangles_of<'a>(mesh: &Mesh, matrix: Mat4, thing: &'a Thing<'a>, all: &mut Vec<Triangle<'a>>) {
    let corner = |index: u32| {
        let vertex = mesh.vertices.get(index as usize)?;
        let place = matrix.transform_point3(vertex.position.into());
        let paint = Vec3::from_slice(&vertex.color.map(|part| f32::from(part) / 255.0));
        Some((place, Vec2::from(vertex.uv), paint))
    };
    let is_mirrored = matrix.determinant() < 0.0;
    for three in mesh.indices.as_chunks::<3>().0 {
        let (Some(a), Some(mut b), Some(mut c)) =
            (corner(three[0]), corner(three[1]), corner(three[2]))
        else {
            continue;
        };
        if is_mirrored {
            std::mem::swap(&mut b, &mut c);
        }
        all.push(Triangle {
            at: a.0,
            sides: [b.0 - a.0, c.0 - a.0],
            thing,
            uv: [a.1, b.1, c.1],
            paint: [a.2, b.2, c.2],
        });
    }
}

/// Bakes a scene of a page (`things` and `lamps`), or an image of the surroundings (`image`,
/// which three.js lays around by other rules than the engine, or a cube).
pub(super) fn mirror(world: &mut World, fields: &Fields) -> Result<Data, String> {
    let id = fields.id("id").ok_or("this needs an id")?;
    let image_of = |shown: &Shown, id: f32| shown.images.get(&(id as u32)).copied();
    let (image, [above, middle, below]) = if let Some(from) = fields.id("image") {
        let handle = image_of(&shown(world), from as f32);
        let images = world.resource::<Assets<Image>>();
        let Some(source) = handle
            .and_then(|handle| images.get(handle))
            .filter(|image| !image.is_empty())
        else {
            return Ok(Data::Nil);
        };
        let is_cube = fields.flag("cube");
        made(|way| {
            let turn = if is_cube {
                way.x.atan2(-way.z)
            } else {
                way.z.atan2(way.x)
            };
            light_at(
                source,
                Vec2::new(
                    turn / TAU + 0.5,
                    (way.y.clamp(-1.0, 1.0).acos() / PI).min(0.9999),
                ),
            )
        })
    } else {
        let numbers = fields.numbers("things");
        let handles: Vec<_> = {
            let shown = shown(world);
            let each = numbers.as_chunks::<THING>().0.iter();
            each.map(|n| {
                (
                    shown.meshes.get(&(n[0] as u32)).copied(),
                    image_of(&shown, n[1]),
                )
            })
            .collect()
        };
        let (meshes, images) = (
            world.resource::<Assets<Mesh>>(),
            world.resource::<Assets<Image>>(),
        );
        let things: Vec<Thing> = numbers
            .as_chunks::<THING>()
            .0
            .iter()
            .zip(&handles)
            .map(|(n, (_, image))| Thing {
                flags: n[2] as u32,
                image: image
                    .and_then(|image| images.get(image))
                    .filter(|image| !image.is_empty()),
                color: Vec3::from_slice(&n[3..]),
                glow: Vec3::from_slice(&n[6..]),
                uv: std::array::from_fn(|i| n[9 + i]),
            })
            .collect();
        let mut triangles = Vec::new();
        for ((n, (mesh, _)), thing) in numbers
            .as_chunks::<THING>()
            .0
            .iter()
            .zip(&handles)
            .zip(&things)
        {
            if let Some(mesh) = mesh.and_then(|mesh| meshes.get(mesh)) {
                triangles_of(mesh, Mat4::from_cols_slice(&n[15..]), thing, &mut triangles);
            }
            if triangles.len() > MOST_TRIANGLES {
                return Ok(Data::Nil);
            }
        }
        let lamps = fields.numbers("lamps");
        let lamps = lamps.as_chunks::<LIGHT>().0.iter().map(|n| Lamp {
            kind: n[0] as u32,
            color: Vec3::from_slice(&n[1..]),
            other: Vec3::from_slice(&n[4..]),
            at: Vec3::from_slice(&n[7..]),
            reach: n[10],
            decay: n[11],
        });
        let room = Room {
            triangles,
            lamps: lamps.collect(),
            behind: fields.vector("behind"),
            from: fields.vector("from"),
        };
        made(|way| room.look(way))
    };
    asset(world, images, id, image);
    Ok(map([
        ("above", Data::Vector(above)),
        ("middle", Data::Vector(middle)),
        ("below", Data::Vector(below)),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rough_things_mirror_the_same_light_but_blurred() {
        // White above, nothing below, and a bright lamp straight ahead.
        let (image, [above, middle, below]) = made(|way| match way.y > 0.0 {
            _ if way.z < -0.98 => Vec3::splat(8.0),
            true => Vec3::ONE,
            false => Vec3::ZERO,
        });
        assert!(
            above.x > 0.8 && below.x < 0.5 && middle.x > below.x,
            "{above} {middle} {below}"
        );
        let read = |x: u32, y: u32| {
            let part = pixel(&image, x, y).x;
            part / (1.0 - part)
        };
        let ahead = WIDTH / 2;
        assert!((read(ahead, HEIGHT / 2) - 8.0).abs() < 0.6);
        assert!((read(0, 10) - 1.0).abs() < 0.02);
        // Each step of roughness spreads the lamp further.
        let steps: Vec<f32> = (0..5)
            .map(|step| read(ahead, HEIGHT + step * ROWS + ROWS / 2))
            .collect();
        assert!(steps.windows(2).all(|two| two[1] < two[0]), "{steps:?}");
    }

    #[test]
    fn a_room_is_seen_from_its_middle() {
        let plain = Thing {
            flags: 0,
            image: None,
            color: Vec3::X,
            glow: Vec3::ZERO,
            uv: [1.0, 1.0, 0.0, 0.0, 0.0, 0.0],
        };
        let lit = Thing {
            flags: LIT,
            color: Vec3::ONE,
            ..plain
        };
        let mut triangles = Vec::new();
        let cube = Mesh::cuboid(Vec3::ONE);
        triangles_of(
            &cube,
            Mat4::from_translation(Vec3::new(5.0, 0.0, 0.0)),
            &plain,
            &mut triangles,
        );
        triangles_of(
            &cube,
            Mat4::from_translation(Vec3::new(-5.0, 0.0, 0.0)),
            &lit,
            &mut triangles,
        );
        // The sides of a box are not seen from inside.
        triangles_of(
            &cube,
            Mat4::from_scale(Vec3::splat(20.0)),
            &plain,
            &mut triangles,
        );
        let lamp = Lamp {
            kind: 3,
            color: Vec3::splat(PI * 4.5 * 4.5),
            other: Vec3::ZERO,
            at: Vec3::ZERO,
            reach: 0.0,
            decay: 2.0,
        };
        let room = Room {
            triangles,
            lamps: vec![lamp],
            behind: Vec3::Y,
            from: Vec3::ZERO,
        };
        assert_eq!(room.look(Vec3::X), Vec3::X);
        assert!((room.look(Vec3::NEG_X) - Vec3::ONE).length() < 0.01);
        assert_eq!(room.look(Vec3::Z), Vec3::Y);
    }
}
