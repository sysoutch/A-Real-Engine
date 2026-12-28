//! What lies or grows on things: patches of moss, rust and snow, grass that
//! hangs over an edge, tufts and flowers.

use std::f32::consts::TAU;

use real_engine::prelude::*;
use real_engine::render::Vertex;

use crate::shape::{bytes, noise, Shape, Skin};

/// Two layers of [`noise`], from about -1 to 1.
pub fn rough(at: Vec3) -> f32 {
    noise(at) * 0.68 + noise(at * 2.7 + Vec3::splat(5.3)) * 0.42
}

impl Shape {
    /// Where the next vertex of a skin will be, for [`Self::tint`].
    pub fn mark(&self, skin: Skin) -> usize {
        self.meshes[skin as usize].vertices.len()
    }

    /// Changes the colors of what was built since `mark`, by place, direction
    /// and the color so far.
    pub fn tint(&mut self, skin: Skin, mark: usize, paint: impl Fn(Vec3, Vec3, Vec3) -> Vec3) {
        for vertex in &mut self.meshes[skin as usize].vertices[mark..] {
            let [r, g, b, _] = vertex.color.map(|part| part as f32 / 255.0);
            let color = paint(
                vertex.position.into(),
                vertex.normal.into(),
                Vec3::new(r, g, b),
            );
            let color = color.clamp(Vec3::ZERO, Vec3::ONE) * 255.0;
            let [r, g, b] = color.to_array().map(|part| (part + 0.5) as u8);
            vertex.color = [r, g, b, 255];
        }
    }

    /// Lets green grow on stone where it faces up and here and there.
    pub fn grow_moss(&mut self, skin: Skin, mark: usize, much: f32, moss: Vec3, size: f32) {
        if much <= 0.0 {
            return;
        }
        let start = self.dice.between(0.0, 60.0);
        self.tint(skin, mark, |at, normal, color| {
            let spots = rough(at * 2.6 / size + Vec3::splat(start));
            let green = spots * 1.5 + normal.y * 0.80 - 1.40 + much * 1.5;
            let light = 0.85 + 0.35 * noise(at * 9.0 / size);
            // A clear edge with a little shade below it, as painted ones have.
            let shade = 1.0 - 0.45 * (1.0 - (green + 0.04).abs() * 9.0).max(0.0);
            color.lerp(moss * light, (green * 9.0).clamp(0.0, 1.0)) * shade
        });
    }

    /// Rain and years leave dark and washed out places on a wall.
    pub fn stain(&mut self, skin: Skin, much: f32) {
        let start = Vec3::splat(self.dice.between(0.0, 60.0));
        // Streaks run down.
        let streaks = Vec3::new(1.6, 0.45, 1.6);
        self.tint(skin, 0, |at, _, color| {
            color * (1.0 + rough(at * streaks + start) * much * 0.42)
        });
    }

    /// A flat blob with an uneven outline. `surface` says where a place of it
    /// comes, from the middle to about 1 away, and how high: 0 lies on the thing
    /// and 1 is the top of the blob.
    pub fn patch(
        &mut self,
        uneven: f32,
        detail: usize,
        skin: Skin,
        color: Vec3,
        surface: impl Fn(Vec2, f32) -> Vec3,
    ) {
        let waves: [(f32, f32, f32); 4] = [2.0, 3.0, 5.0, 7.0].map(|times| {
            let strong = uneven * self.dice.between(0.35, 1.0) / (times * 0.5);
            (times, strong, self.dice.between(0.0, TAU))
        });
        let outline = |out: Vec2| {
            let turn = out.y.atan2(out.x);
            let wave =
                |(times, strong, start): &(f32, f32, f32)| strong * (turn * times + start).sin();
            1.0 + waves.iter().map(wave).sum::<f32>()
        };
        let step = 0.02;
        let middle = surface(Vec2::ZERO, 0.0);
        let [x, y, up] = [
            surface(Vec2::X * step, 0.0) - middle,
            surface(Vec2::Y * step, 0.0) - middle,
            surface(Vec2::ZERO, 1.0) - middle,
        ];
        let flip = if x.cross(up).dot(y) < 0.0 { -1.0 } else { 1.0 };
        let fine = [
            (-0.2, 1.0),
            (0.5, 0.99),
            (0.88, 0.93),
            (1.0, 0.80),
            (1.0, 0.45),
            (1.0, 0.0),
        ];
        let plain = [(0.0, 1.0), (1.0, 0.75), (1.0, 0.0)];
        let line: &[(f32, f32)] = if self.fine { &fine } else { &plain };
        self.lathe(
            line,
            detail,
            skin,
            |_, _| color,
            |up, out| surface(Vec2::new(out.x, out.y * flip) * outline(out), up),
        );
    }

    /// A place where the paint has come off down to the metal. It lies on the wall, but light
    /// falls on it as into a hollow: the edge of the paint leans inward, and the metal is
    /// flat. `surface` gives a place of it, from the middle to about 1 away, where the
    /// wall faces there, and the color of its paint.
    pub fn bare_spot(
        &mut self,
        uneven: f32,
        detail: usize,
        metal: Vec3,
        surface: impl Fn(Vec2) -> (Vec3, Vec3, Vec3),
    ) {
        /// How far out, how much the edge leans inward, and how much of the paint's color
        /// is left there. From the paint to the metal.
        const EDGE: [(f32, f32, f32); 4] = [
            (1.17, 0.0, 1.0),
            (1.12, 1.1, 0.9),
            (1.04, 1.5, 0.45),
            (1.0, 0.7, 0.25),
        ];
        let waves: [(f32, f32, f32); 4] = [2.0, 3.0, 5.0, 7.0].map(|times| {
            let strong = uneven * self.dice.between(0.35, 1.0) / (times * 0.5);
            (times, strong, self.dice.between(0.0, TAU))
        });
        let shift = Vec2::new(self.dice.roll(), self.dice.roll());
        let (middle, facing, _) = surface(Vec2::ZERO);
        let push = |shape: &mut Self, skin: Skin, at: Vec3, normal: Vec3, color: Vec3| {
            let uv = shift + Vec2::new(at.x + at.z, at.y);
            let mut vertex = Vertex::new(at, normal, uv);
            vertex.color = bytes(color);
            let vertices = &mut shape.meshes[skin as usize].vertices;
            vertices.push(vertex);
            vertices.len() as u32 - 1
        };
        let place = |side: usize, far: f32| {
            let turn = (side % detail) as f32 / detail as f32 * TAU;
            let wave =
                |(times, strong, start): &(f32, f32, f32)| strong * (turn * times + start).sin();
            let far = far * (1.0 + waves.iter().map(wave).sum::<f32>());
            surface(Vec2::from_angle(turn) * far)
        };
        // Whether the sides go around to the left, seen from outside.
        let [a, b] = [place(0, 1.0).0, place(detail / 4, 1.0).0];
        let left = (a - middle).cross(b - middle).dot(facing) > 0.0;
        let quad = |shape: &mut Self, skin: Skin, [a, b, c]: [u32; 3]| {
            let indices = &mut shape.meshes[skin as usize].indices;
            indices.extend(if left { [a, b, c] } else { [a, c, b] });
        };
        let mut rings = Vec::new();
        for (far, leans, left_over) in EDGE {
            let ring: Vec<u32> = (0..detail)
                .map(|side| {
                    let (at, normal, paint) = place(side, far);
                    let inward = (middle - at).normalize_or_zero();
                    let normal = (normal + inward * leans).normalize_or(normal);
                    push(self, Skin::Paint, at, normal, paint * left_over)
                })
                .collect();
            rings.push(ring);
        }
        for pair in rings.windows(2) {
            for side in 0..detail {
                let next = (side + 1) % detail;
                let [outer, inner] = [&pair[0], &pair[1]];
                quad(self, Skin::Paint, [outer[side], outer[next], inner[next]]);
                quad(self, Skin::Paint, [outer[side], inner[next], inner[side]]);
            }
        }
        // The metal, in rings, so that it is as round as the wall behind it.
        let core = push(self, Skin::Iron, middle, facing, metal);
        let rings = [(0.34, 1.0), (0.67, 1.0), (1.0, 0.8)].map(|(far, light)| {
            let ring = (0..detail).map(|side| {
                let (at, normal, _) = place(side, far);
                push(self, Skin::Iron, at, normal, metal * light)
            });
            ring.collect::<Vec<u32>>()
        });
        for side in 0..detail {
            let next = (side + 1) % detail;
            quad(self, Skin::Iron, [core, rings[0][side], rings[0][next]]);
            for pair in rings.windows(2) {
                let [inner, outer] = [&pair[0], &pair[1]];
                quad(self, Skin::Iron, [outer[side], outer[next], inner[next]]);
                quad(self, Skin::Iron, [outer[side], inner[next], inner[side]]);
            }
        }
    }

    /// A few blades of grass.
    pub fn tuft(&mut self, at: Vec3, tall: f32, color: Vec3) {
        let blades = self.many(6, 4);
        for blade in 0..blades {
            let turn = (blade as f32 + self.dice.roll()) / blades as f32 * TAU;
            let out = Vec3::new(turn.cos(), 0.0, turn.sin());
            let long = tall * self.dice.between(0.6, 1.0);
            let lean = self.dice.between(0.25, 0.65) * long;
            let foot = at + out * tall * 0.10;
            let line = [
                (foot, tall * 0.075),
                (
                    foot + out * lean * 0.35 + Vec3::Y * long * 0.6,
                    tall * 0.055,
                ),
                (foot + out * lean + Vec3::Y * long, tall * 0.004),
            ];
            let light = self.dice.between(0.8, 1.35);
            self.tube(&line, 3, Skin::Soft, |row| {
                color * light * if row == 0 { 0.8 } else { 1.25 }
            });
        }
    }

    /// A blossom with five petals, which looks along `out`.
    pub fn blossom(&mut self, at: Vec3, out: Vec3, wide: f32, color: Vec3) {
        let turn = Quat::from_rotation_arc(Vec3::Y, out.normalize());
        let sides = self.many(20, 10);
        let line = [
            (-0.05, 0.0),
            (0.10, 0.55),
            (0.22, 1.0),
            (0.20, 0.55),
            (0.04, 0.0),
        ];
        self.lathe(
            &line,
            sides,
            Skin::Soft,
            |row, _| color * [0.7, 0.85, 1.1, 0.8][row],
            |up, out| {
                let petal = out.y.atan2(out.x) * 2.5;
                let far = if out.length() > 0.8 {
                    0.62 + 0.38 * petal.sin().abs().sqrt()
                } else {
                    0.8
                };
                at + turn * (Vec3::new(out.x * far, up, out.y * far) * wide)
            },
        );
        let detail = self.many(4, 3);
        let middle = at + turn * Vec3::Y * wide * 0.12;
        self.ball(
            middle,
            Vec3::splat(wide * 0.24),
            detail,
            Skin::Soft,
            Vec3::new(0.9, 0.52, 0.03),
        );
    }
}
