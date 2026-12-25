//! What lies or grows on things: patches of moss, rust and snow, grass that
//! hangs over an edge, tufts and flowers.

use std::f32::consts::TAU;

use real_engine::prelude::*;

use crate::shape::{noise, Shape, Skin};

/// Two layers of [`noise`], from about -1 to 1.
pub fn rough(at: Vec3) -> f32 {
    noise(at) * 0.68 + noise(at * 2.7 + Vec3::splat(5.3)) * 0.42
}

/// How a cover hangs over the edges of a block.
pub struct Cap {
    /// What it lies on: its middle, its width and its depth.
    pub at: Vec3,
    pub wide: Vec2,
    pub thick: f32,
    /// How far it hangs down, at least and at most.
    pub hangs: [f32; 2],
    /// How many times it hangs down around the block.
    pub drops: usize,
    /// How square it is. 2 is round.
    pub square: f32,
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

    /// Grass or snow on top of a block, which hangs over its edges.
    pub fn cap(&mut self, cap: Cap, skin: Skin, color: impl Fn(Vec3) -> Vec3) {
        let Cap {
            at,
            wide,
            thick,
            hangs,
            drops,
            square,
        } = cap;
        let drops = self.many(drops, drops * 3 / 5).max(3);
        let lengths: Vec<f32> = (0..drops).map(|_| self.dice.roll()).collect();
        let start = self.dice.between(0.0, 40.0);
        // The low-poly one is square, with a corner of its mesh at each of its own.
        let sides = self.many(drops * 4, (drops * 2).next_multiple_of(8));
        let square = if self.fine { square } else { 60.0 };
        let round = thick.min(wide.min_element() * 0.12);
        // Down to the edge, around it and along the side.
        let rows: &[(f32, f32)] = if self.fine {
            &[
                (0.0, 0.0),
                (0.16, 0.0),
                (0.32, 0.0),
                (0.48, 0.0),
                (0.64, 0.0),
                (0.78, 0.0),
                (0.89, 0.0),
                (0.96, 0.0),
                (1.0, 0.12),
                (1.0, 0.45),
                (1.0, 0.80),
                (1.0, 1.0),
                (0.985, 1.05),
            ]
        } else {
            &[(0.0, 0.0), (0.55, 0.0), (1.0, 0.0), (1.0, 1.0)]
        };
        let line: Vec<(f32, f32)> = (0..rows.len())
            .rev()
            .map(|row| (row as f32, if row == 0 { 0.0 } else { 1.0 }))
            .collect();
        let mark = self.mark(skin);
        let is_fine = self.fine;
        self.lathe(
            &line,
            sides,
            skin,
            |_, _| Vec3::ONE,
            |row, out| {
                let (part, down) = rows[row as usize];
                if part == 0.0 {
                    return at + Vec3::Y * thick * 1.02;
                }
                let turn = out.y.atan2(out.x).rem_euclid(TAU);
                let corner =
                    (out.x.abs().powf(square) + out.y.abs().powf(square)).powf(-1.0 / square);
                let out = out * corner;
                // Each drop is round at its end.
                let place = turn / TAU * drops as f32;
                let (own, across) = (place.floor() as usize % drops, place.fract() * 2.0 - 1.0);
                let tip = (1.0 - across * across).max(0.0).sqrt();
                let far = hangs[0] + (hangs[1] - hangs[0]) * lengths[own] * tip;
                let half = wide * 0.5;
                let bump = noise(
                    Vec3::new(out.x * half.x * part, start, out.y * half.y * part) * 1.7
                        / thick.max(0.15)
                        * 0.15,
                );
                let up = match is_fine {
                    true => thick * (1.0 + 0.10 * bump),
                    false => thick,
                };
                let swell = if is_fine {
                    round * (down * 2.6).min(1.0).sqrt()
                } else {
                    round * 0.6
                };
                let inward = if down > 1.0 { round * 1.1 } else { 0.0 };
                let half = half
                    + Vec2::splat(if down > 0.0 || part >= 1.0 {
                        swell - inward
                    } else {
                        0.0
                    });
                let flat = Vec3::new(out.x * half.x * part, 0.0, out.y * half.y * part);
                at + flat + Vec3::Y * (up * (1.0 - down * 0.35) - down * far)
            },
        );
        self.tint(skin, mark, |place, _, _| color(place));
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
