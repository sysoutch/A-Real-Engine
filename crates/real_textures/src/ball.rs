//! Shows a texture on a ball, without a graphics card. The ball is really shaped by
//! the heights, so its outline shows them too.

use real_engine::glam::{Vec2, Vec3};

use crate::canvas::rows;
use crate::Drawn;

/// How a ball is shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ball {
    /// Width and height of the picture, in pixels.
    pub size: u32,
    /// How often the texture repeats from one side of the ball to the other.
    pub repeat: f32,
    /// Where the light comes from, with y up and z toward the viewer.
    pub light: Vec3,
    /// How far the heights stand out. 1 is true to size.
    pub relief: f32,
    /// How strongly glowing things shine.
    pub glow: f32,
}

impl Default for Ball {
    fn default() -> Self {
        Self {
            size: 384,
            repeat: 2.0,
            light: Vec3::new(-0.55, 0.70, 0.62),
            relief: 1.0,
            glow: 1.0,
        }
    }
}

impl Ball {
    /// Pixels stay squares only on a smooth ball.
    pub fn relief_of(look: crate::Look) -> f32 {
        match look {
            crate::Look::PixelArt => 0.0,
            _ => 1.0,
        }
    }
}

struct Reader<'a> {
    drawn: &'a Drawn,
    size: usize,
    /// The larger the ball is on screen, the less has to be skipped.
    smooth: bool,
}

impl Reader<'_> {
    fn four(&self, of: &[u8], at: Vec2) -> [f32; 3] {
        let size = self.size as i32;
        let place = at * size as f32 - 0.5;
        let low = place.floor();
        let part = if self.smooth {
            place - low
        } else {
            (place - low).round()
        };
        let read = |dx: i32, dy: i32, channel: usize| {
            let x = (low.x as i32 + dx).rem_euclid(size) as usize;
            let y = (low.y as i32 + dy).rem_euclid(size) as usize;
            of[(y * self.size + x) * 4 + channel] as f32
        };
        std::array::from_fn(|channel| {
            let top = read(0, 0, channel) * (1.0 - part.x) + read(1, 0, channel) * part.x;
            let bottom = read(0, 1, channel) * (1.0 - part.x) + read(1, 1, channel) * part.x;
            (top * (1.0 - part.y) + bottom * part.y) / 255.0
        })
    }

    fn height(&self, at: Vec2) -> f32 {
        let size = self.size as i32;
        let place = at * size as f32 - 0.5;
        let low = place.floor();
        let part = place - low;
        let read = |dx: i32, dy: i32| {
            let x = (low.x as i32 + dx).rem_euclid(size) as usize;
            let y = (low.y as i32 + dy).rem_euclid(size) as usize;
            self.drawn.height[(y * self.size + x) * 4] as f32
        };
        let top = read(0, 0) * (1.0 - part.x) + read(1, 0) * part.x;
        let bottom = read(0, 1) * (1.0 - part.x) + read(1, 1) * part.x;
        (top * (1.0 - part.y) + bottom * part.y) / 255.0
    }
}

/// Where a place of the ball lies on the texture. Seen from the middle outward, so that
/// nothing is squeezed at the poles.
fn laid(way: Vec3, repeat: f32) -> (Vec2, Vec3, Vec3) {
    let flat = Vec2::new(way.x, way.y);
    let out = flat.length();
    let angle = out.atan2(way.z);
    let (direction, stretch) = match out > 1e-5 {
        true => (flat / out, angle / out),
        false => (Vec2::X, 1.0),
    };
    let scale = repeat * 0.5 / std::f32::consts::FRAC_PI_2;
    let at = Vec2::new(direction.x, -direction.y) * angle * scale + 0.5;
    // Along the ball outward, and around its middle.
    let outward = Vec3::new(direction.x * way.z, direction.y * way.z, -out);
    let around = Vec3::new(-direction.y, direction.x, 0.0) * stretch;
    // Which way the texture's right and up go there.
    let right = outward * direction.x - around * direction.y;
    let up = outward * direction.y + around * direction.x;
    (at, right, up)
}

fn sky(way: Vec3) -> Vec3 {
    let up = way.y * 0.5 + 0.5;
    let ground = Vec3::new(0.16, 0.14, 0.13);
    let horizon = Vec3::new(0.62, 0.68, 0.76);
    let top = Vec3::new(0.30, 0.46, 0.74);
    match up < 0.5 {
        true => ground.lerp(horizon, (up * 2.0).powi(3)),
        false => horizon.lerp(top, up * 2.0 - 1.0),
    }
}

fn linear(color: [f32; 3]) -> Vec3 {
    Vec3::from(color).powf(2.2)
}

/// Draws the ball: `size` by `size` pixels of four bytes, see-through around it.
pub fn ball(drawn: &Drawn, how: &Ball) -> Vec<u8> {
    const STEPS: u32 = 22;
    let size = how.size.max(1) as usize;
    let reader = Reader {
        drawn,
        size: drawn.size as usize,
        smooth: drawn.size > 160,
    };
    let toward = how.light.normalize_or(Vec3::Z);
    // One width of the texture is this long on the ball.
    let wide = std::f32::consts::PI / how.repeat.max(0.1);
    let deep = (drawn.depth * how.relief * wide).min(0.30);
    let inside = 1.0 - deep;
    let radius_at =
        |point: Vec3| inside + deep * reader.height(laid(point.normalize(), how.repeat).0);
    // Room for a little shadow of light around it.
    let view = 1.03;
    let mut picture = vec![0u8; size * size * 4];
    let one = |place: Vec2| -> Option<Vec3> {
        let square = place.length_squared();
        if square >= 1.0 {
            return None;
        }
        // From the outer ball to the inner one, or out again on the other side.
        let from = (1.0 - square).sqrt();
        let to = (inside * inside - square).max(0.0).sqrt();
        let to = if to > 0.0 { to } else { -from };
        let mut before = from;
        let mut hit = None;
        for step in 1..=STEPS {
            let z = from + (to - from) * step as f32 / STEPS as f32;
            let point = place.extend(z);
            if point.length() <= radius_at(point) {
                hit = Some((before, z));
                break;
            }
            before = z;
        }
        let (mut out, mut into) = hit.or((square < inside * inside).then_some((before, to)))?;
        for _ in 0..5 {
            let middle = (out + into) * 0.5;
            let point = place.extend(middle);
            match point.length() <= radius_at(point) {
                true => into = middle,
                false => out = middle,
            }
        }
        let point = place.extend(into);
        let way = point.normalize();
        let (at, right, up) = laid(way, how.repeat);
        let bump = Vec3::from(reader.four(&drawn.normal, at)) * 2.0 - 1.0;
        let normal = (right * bump.x + up * bump.y + way * bump.z).normalize();
        let color = linear(reader.four(&drawn.color, at));
        let [shade, rough, metal] = reader.four(&drawn.surface, at);
        let rough = rough.clamp(0.04, 1.0);

        // Whether something nearby stands in the light.
        let mut lit: f32 = 1.0;
        if deep > 0.004 {
            for step in 1..=9 {
                let far = deep * 1.6 * (step as f32 / 9.0).powf(1.4);
                let there = point + way * 0.002 + toward * far;
                let over = radius_at(there) - there.length();
                lit = lit.min(1.0 - (over / (deep * 0.10)).clamp(0.0, 1.0));
            }
        }
        let facing =
            normal.dot(toward).max(0.0) * lit * way.dot(toward).mul_add(4.0, 0.6).clamp(0.0, 1.0);
        let sun = Vec3::new(1.0, 0.93, 0.82) * 3.1;
        let base = Vec3::splat(0.04).lerp(color, metal);
        let half = (toward + Vec3::Z).normalize();
        let spread = (rough * rough).powi(2);
        let tight = normal.dot(half).max(0.0).powi(2) * (spread - 1.0) + 1.0;
        let shine = spread / (std::f32::consts::PI * tight * tight) * 0.25;
        let slant = 1.0 - normal.z.max(0.0);
        let mirror =
            base + (Vec3::splat((1.0 - rough).max(0.04)) - base).max(Vec3::ZERO) * slant.powi(5);
        let seen = Vec3::new(
            2.0 * normal.z * normal.x,
            2.0 * normal.z * normal.y,
            2.0 * normal.z * normal.z - 1.0,
        );
        let around = sky(seen).lerp(sky(normal) * 0.8, rough);
        let matte = color * (1.0 - metal);
        let mut light = matte * sun * facing / std::f32::consts::PI * 1.35;
        light += (mirror * shine.min(24.0) * facing) * sun;
        light += matte * sky(normal) * 0.62 * shade;
        light += mirror * around * shade * (1.0 - rough * 0.45);
        if let Some(glow) = &drawn.glow {
            light += linear(reader.four(glow, at)) * 2.6 * how.glow;
        }
        // Bright light turns white slowly, as on film.
        let light = light * 1.05;
        let film = light * (light * 2.51 + 0.03) / (light * (light * 2.43 + 0.59) + 0.14);
        Some(film.clamp(Vec3::ZERO, Vec3::ONE))
    };
    rows(&mut picture, size * 4, |y, row| {
        for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (mut sum, mut count) = (Vec3::ZERO, 0.0);
            for (dx, dy) in [(0.27, 0.13), (0.87, 0.27), (0.13, 0.73), (0.73, 0.87)] {
                let place = Vec2::new(x as f32 + dx, y as f32 + dy) / size as f32 * 2.0 - 1.0;
                if let Some(color) = one(Vec2::new(place.x, -place.y) * view) {
                    sum += color;
                    count += 1.0;
                }
            }
            if count > 0.0 {
                let color = (sum / count).powf(1.0 / 2.2);
                for channel in 0..3 {
                    pixel[channel] = crate::byte(color[channel]);
                }
                pixel[3] = crate::byte(count / 4.0);
            }
        }
    });
    picture
}
