//! A wooden sailing ship: a hull of planks pulled over cross sections, three
//! decks, masts with bent sails and ropes, cannons, lanterns and a flag.

use std::f32::consts::{PI, TAU};

use real_engine::prelude::*;

use crate::shape::{curve, matte, steps, Kit, Look, Skin};
use crate::Ship;
use real_engine::dice::Dice;

/// Where things are, in meters, with the water at zero.
struct Plan {
    half: f32,
    bow: f32,
    stern: f32,
    /// The keel is this deep.
    deep: f32,
    /// How high the decks are: in front, in the middle and at the back.
    decks: [f32; 3],
    /// Where the front deck ends and the back one begins.
    ends: [f32; 2],
    /// How high the walls around the decks are.
    wall: f32,
    /// How large everything is compared to a ship of usual size.
    size: f32,
}

impl Plan {
    fn of(ship: &Ship) -> Self {
        let l = ship.length;
        let size = l / 18.0;
        // People stay as tall as they are, so decks of small ships are closer.
        let step = (1.15 * size).clamp(0.6, 2.2);
        let main = 0.085 * l;
        Self {
            half: ship.width * 0.5,
            bow: -l * 0.5,
            stern: l * 0.5,
            deep: 0.085 * l,
            decks: [main + step * 0.75, main, main + step * 1.25],
            ends: [-l * 0.29, l * 0.24],
            wall: (0.62 * size).clamp(0.45, 1.1),
            size,
        }
    }

    fn part(&self, z: f32) -> f32 {
        (z - self.bow) / (self.stern - self.bow)
    }

    /// Half as wide as the hull is there at its widest.
    fn wide(&self, z: f32) -> f32 {
        let known = [
            (0.0, 0.03),
            (0.05, 0.27),
            (0.13, 0.57),
            (0.25, 0.85),
            (0.42, 1.0),
            (0.62, 0.99),
            (0.82, 0.88),
            (1.0, 0.72),
        ];
        self.half * curve(&known, self.part(z))
    }

    /// The upper edge of the hull without the steps of the decks.
    fn swing(&self, z: f32) -> f32 {
        let known = [
            (0.0, 1.0),
            (0.2, 0.42),
            (0.45, 0.0),
            (0.7, 0.10),
            (1.0, 0.62),
        ];
        curve(&known, self.part(z)) * 0.045 * (self.stern - self.bow)
    }

    fn deck(&self, z: f32) -> f32 {
        let which = if z < self.ends[0] {
            0
        } else if z > self.ends[1] {
            2
        } else {
            1
        };
        self.decks[which] + self.swing(z)
    }

    fn top(&self, z: f32) -> f32 {
        self.deck(z) + self.wall
    }

    /// The bow rises out of the water.
    fn keel(&self, z: f32) -> f32 {
        let known = [
            (0.0, 0.55),
            (0.05, -0.15),
            (0.12, -0.72),
            (0.22, -1.0),
            (0.85, -1.0),
            (1.0, -0.55),
        ];
        self.deep * curve(&known, self.part(z))
    }

    /// Half as wide as the hull is at a height.
    fn side(&self, z: f32, y: f32) -> f32 {
        let (keel, high) = (self.keel(z), self.decks[1] + self.swing(z));
        let up = ((y - keel) / (high - keel)).max(0.0);
        // Sharp in front and full in the middle.
        let sharp = curve(
            &[
                (0.0, 1.1),
                (0.2, 0.72),
                (0.4, 0.40),
                (0.8, 0.42),
                (1.0, 0.65),
            ],
            self.part(z),
        );
        let full = up.min(1.0).powf(sharp);
        // Above its widest line it leans in.
        let lean = (up - 0.85).max(0.0);
        self.wide(z) * (full - 0.10 * lean * lean).max(0.0)
    }
}

/// Every plank has a shade of its own.
fn plank(color: Vec3, row: usize, place: usize, seed: u32) -> Vec3 {
    let mixed = seed ^ (row as u32).wrapping_mul(7919) ^ (place as u32).wrapping_mul(104_729);
    let mut dice = Dice::new(mixed);
    dice.roll();
    color * dice.between(0.72, 1.22)
}

pub fn build(ship: &Ship, fine: bool) -> Kit {
    let mut kit = Kit::new(fine);
    let plan = Plan::of(ship);
    hull(&mut kit, ship, &plan);
    decks(&mut kit, ship, &plan);
    back(&mut kit, ship, &plan);
    guns(&mut kit, ship, &plan);
    rig(&mut kit, ship, &plan);
    helm(&mut kit, ship, &plan);
    front(&mut kit, ship, &plan);
    kit
}

/// Sections from the bow to the stern, with a pair where a deck ends.
fn sections(kit: &Kit, plan: &Plan) -> Vec<f32> {
    let mut all = steps(plan.bow, plan.stern, kit.many(54, 14));
    if kit.fine {
        all.extend([0.006, 0.014, 0.03].map(|part| plan.bow + part * (plan.stern - plan.bow)));
    }
    all.retain(|z| {
        plan.ends
            .iter()
            .all(|end| (z - end).abs() > 0.05 * plan.size)
    });
    all.extend(plan.ends.iter().flat_map(|end| [end - 0.012, end + 0.012]));
    all.sort_by(f32::total_cmp);
    all
}

fn hull(kit: &mut Kit, ship: &Ship, plan: &Plan) {
    let along = sections(kit, plan);
    let wood = ship.wood_color;
    // Planks follow lines from the keel to the main deck, and above it.
    let below = kit.many(11, 5);
    let above = kit.many(4, 2);
    let planks = below + above;
    let lap = 0.022 * plan.size.min(1.5) * if kit.fine { 1.0 } else { 0.0 };
    // Each plank has two rows of places: its lower edge stands out.
    let rows = planks * 2 - 1;
    let height = |z: f32, line: f32| {
        let keel = plan.keel(z);
        let main = plan.decks[1] + plan.swing(z);
        if line <= below as f32 {
            keel + (main - keel) * line / below as f32
        } else {
            main + (plan.top(z) - main) * (line - below as f32) / above as f32
        }
    };
    let long = along.len() - 1;
    let inside = Vec3::new(0.0, plan.decks[1] * 0.4, 0.0);
    for sign in [-1.0, 1.0] {
        let place = |row: usize, column: usize| {
            let z = along[column];
            let (index, upper) = (row / 2, row % 2 == 1);
            let y = height(z, (index + upper as usize) as f32);
            let out = if upper { 0.0 } else { lap };
            Vec3::new((plan.side(z, y) + out) * sign, y, z)
        };
        let look = |row: usize, column: usize| -> Option<Look> {
            // The narrow faces below each edge lie in its shade.
            let index = row / 2;
            let z = (along[column] + along[column + 1]) * 0.5;
            let y = height(z, index as f32 + 0.5);
            let block = (column + index * 5) / kit_block(fine_of(long));
            let color = if row % 2 == 1 {
                wood * 0.35
            } else if y < 0.10 * plan.size {
                // Tar where it is in the water.
                plank(wood * Vec3::new(0.38, 0.36, 0.40), index, block, ship.seed)
            } else if index == below - 1 || index == below - 2 {
                plank(ship.accent, index, block, ship.seed)
            } else if index == below || index == below - 3 {
                plank(wood * 0.5, index, block, ship.seed)
            } else {
                plank(wood, index, block, ship.seed)
            };
            Some((Skin::Wood, color))
        };
        kit.sheet(rows, long, inside, place, look);

        // The inner side of the walls, and a rail on them.
        let thick = 0.09 * plan.size;
        let inner = |row: usize, column: usize| {
            let z = along[column];
            let y = [plan.deck(z) - 0.02, plan.top(z)][row];
            Vec3::new((plan.side(z, y) - thick).max(0.0) * sign, y, z)
        };
        let outside = Vec3::new(sign * plan.half * 20.0, plan.decks[1], 0.0);
        let look = |_: usize, column: usize| {
            Some((Skin::Planks, plank(wood * 0.8, 40, column / 4, ship.seed)))
        };
        kit.sheet(1, long, outside, inner, look);
        for (from, to) in [
            (plan.bow, plan.ends[0]),
            (plan.ends[0], plan.ends[1]),
            (plan.ends[1], plan.stern),
        ] {
            let line: Vec<f32> = steps(from + 0.02, to - 0.02, kit.many(12, 4));
            let place = |row: usize, column: usize| {
                let z = line[column];
                let y = plan.top(z);
                let x = plan.side(z, y) - thick * 0.5;
                let (out, up) = [(-1.0, -0.4), (-1.0, 0.7), (1.0, 0.7), (1.0, -0.4)][row];
                let (out, up) = (out * thick * 0.95, up * thick);
                Vec3::new((x + out).max(-thick) * sign, y + up, z)
            };
            let middle = (from + to) * 0.5;
            let y = plan.top(middle);
            let inside = Vec3::new(plan.side(middle, y) * sign, y - thick, middle);
            kit.sheet(3, line.len() - 1, inside, place, |_, _| {
                Some((Skin::Wood, wood * 0.42))
            });
        }
    }
    // The keel and the beam at the bow.
    let line: Vec<(Vec3, f32)> = steps(0.0, 1.0, kit.many(20, 8))
        .into_iter()
        .map(|part| {
            let z = plan.bow + part * (plan.stern - plan.bow);
            (Vec3::new(0.0, plan.keel(z), z), 0.09 * plan.size)
        })
        .collect();
    kit.tube(&line, 8, (Skin::Wood, wood * 0.3));
    let stem = [
        (
            Vec3::new(0.0, plan.keel(plan.bow), plan.bow),
            0.12 * plan.size,
        ),
        (
            Vec3::new(0.0, plan.top(plan.bow) * 0.75, plan.bow - 0.04 * plan.size),
            0.14 * plan.size,
        ),
        (
            Vec3::new(
                0.0,
                plan.top(plan.bow) + 0.10 * plan.size,
                plan.bow - 0.02 * plan.size,
            ),
            0.12 * plan.size,
        ),
    ];
    kit.tube(&stem, 8, (Skin::Wood, wood * 0.42));
}

/// How many sections one plank is long.
fn kit_block(fine: bool) -> usize {
    if fine {
        9
    } else {
        3
    }
}

fn fine_of(sections: usize) -> bool {
    sections > 30
}

fn decks(kit: &mut Kit, ship: &Ship, plan: &Plan) {
    let light = ship.wood_color * 1.45 + Vec3::splat(0.03);
    let ways = [
        (plan.bow + 0.02, plan.ends[0]),
        plan.ends.into(),
        (plan.ends[1], plan.stern),
    ];
    for (which, (from, to)) in ways.into_iter().enumerate() {
        let long = steps(from, to, kit.many(14, 4));
        let across = kit.many(16, 6);
        let place = |row: usize, column: usize| {
            let z = long[row];
            let y = plan.decks[which] + plan.swing(z);
            let part = column as f32 / across as f32 * 2.0 - 1.0;
            Vec3::new(plan.side(z, y) * part, y, z)
        };
        let look = |row: usize, column: usize| {
            let color = plank(light, column + 60, (row + column * 3) / 5, ship.seed);
            Some((Skin::Planks, color))
        };
        let below = Vec3::Y * -50.0;
        kit.upright(long.len() - 1, across, below, place, look);
    }
    // The walls between the decks, with doors and stairs.
    for (which, end) in [(0, plan.ends[0]), (2, plan.ends[1])] {
        let (low, high) = (
            plan.decks[1] + plan.swing(end),
            plan.decks[which] + plan.swing(end),
        );
        // They look to the middle of the ship.
        let ahead = if which == 0 { 1.0 } else { -1.0 };
        let wide = plan.side(end, high) - 0.04 * plan.size;
        let columns = kit.many(16, 6);
        let place = |row: usize, column: usize| {
            let part = column as f32 / columns as f32 * 2.0 - 1.0;
            Vec3::new(wide * part, [low - 0.05, high][row], end + 0.015 * ahead)
        };
        let behind = Vec3::new(0.0, low, end - ahead * 50.0);
        let look = |_: usize, column: usize| {
            Some((
                Skin::Wood,
                plank(ship.wood_color * 0.75, 90, column, ship.seed),
            ))
        };
        kit.upright(1, columns, behind, place, look);
        let beam = Vec3::new(0.0, high, end + 0.03 * ahead);
        let size = Vec3::new(wide * 2.0, 0.10, 0.12) * Vec3::new(1.0, plan.size, plan.size);
        kit.block(
            beam,
            size,
            Quat::IDENTITY,
            (Skin::Wood, ship.wood_color * 0.45),
        );
        let tall = high - low;
        let door = Vec3::new(0.0, low + tall * 0.44, end + 0.04 * ahead);
        let size = Vec3::new(tall * 0.62, tall * 0.88, 0.06);
        kit.block(
            door,
            size + Vec3::new(0.12, 0.08, -0.02),
            Quat::IDENTITY,
            (Skin::Wood, ship.wood_color * 0.35),
        );
        kit.block(door, size, Quat::IDENTITY, (Skin::Wood, ship.accent * 0.8));
        let knob = door + Vec3::new(tall * 0.2, 0.0, 0.05 * ahead);
        kit.ball(knob, Vec3::splat(0.035 * plan.size.max(0.6)), gold());
        for sign in [-1.0, 1.0] {
            let count = 5;
            for step in 0..count {
                let part = (step as f32 + 0.5) / count as f32;
                let at = Vec3::new(
                    wide * 0.66 * sign,
                    low + tall * part,
                    end + ahead * tall * (1.0 - part) * 0.9,
                );
                let size = Vec3::new(wide * 0.34, 0.06 * plan.size, tall * 0.26);
                kit.block(at, size, Quat::IDENTITY, (Skin::Wood, light * 0.8));
            }
            for edge in [-1.0, 1.0] {
                let x = wide * 0.66 * sign + wide * 0.175 * edge;
                let line = [(low, tall * 0.98), (high, 0.02)]
                    .map(|(y, out)| (Vec3::new(x, y + 0.02, end + ahead * out), 0.045 * plan.size));
                kit.tube(&line, 6, (Skin::Wood, ship.wood_color * 0.45));
            }
        }
        // A rail with posts above.
        let rail = high + plan.wall * 0.95;
        for side in [-1.0, 1.0] {
            let ends = [0.10, 0.48].map(|part| wide * part * side);
            let line = ends.map(|x| (Vec3::new(x, rail, end - 0.06 * ahead), 0.045 * plan.size));
            kit.tube(&line, 8, (Skin::Wood, ship.wood_color * 0.42));
            for post in 0..4 {
                let x = ends[0] + (ends[1] - ends[0]) * post as f32 / 3.0;
                baluster(
                    kit,
                    Vec3::new(x, high, end - 0.06 * ahead),
                    rail - high,
                    ship.wood_color,
                );
            }
        }
        let line = [-0.10, 0.10].map(|part| {
            (
                Vec3::new(wide * part, rail, end - 0.06 * ahead),
                0.045 * plan.size,
            )
        });
        kit.tube(&line, 8, (Skin::Wood, ship.wood_color * 0.42));
    }
    // A hatch with a grating, and what stands around.
    let z = (plan.ends[0] + plan.ends[1]) * 0.5 + 0.055 * ship.length;
    let y = plan.deck(z);
    let wide = plan.half * 0.36;
    kit.block(
        Vec3::new(0.0, y + 0.06, z),
        Vec3::new(wide * 2.0, 0.16, wide * 1.6),
        Quat::IDENTITY,
        (Skin::Wood, ship.wood_color * 0.4),
    );
    kit.block(
        Vec3::new(0.0, y + 0.075, z),
        Vec3::new(wide * 1.7, 0.16, wide * 1.3),
        Quat::IDENTITY,
        matte(0.01),
    );
    for bar in 0..6 {
        let part = (bar as f32 + 0.5) / 6.0 - 0.5;
        let look = (Skin::Wood, ship.wood_color * 0.8);
        let at = Vec3::new(wide * 1.7 * part, y + 0.15, z);
        kit.block(at, Vec3::new(0.05, 0.04, wide * 1.32), Quat::IDENTITY, look);
        let at = Vec3::new(0.0, y + 0.155, z + wide * 1.3 * part);
        kit.block(at, Vec3::new(wide * 1.72, 0.04, 0.05), Quat::IDENTITY, look);
    }
    let mut dice = Dice::new(ship.seed ^ 31);
    for index in 0..5 {
        let sign = if index % 2 == 0 { -1.0 } else { 1.0 };
        let front = index < 3;
        let end = plan.ends[!front as usize];
        let ahead = if front { 1.0 } else { -1.0 };
        let tall = 0.62 * plan.size.clamp(0.6, 1.4);
        let z =
            end + ahead * (tall * (1.0 + (index / 2) as f32 * 0.9) + dice.between(0.0, 0.15) + 0.3);
        let z = z + ahead * (plan.decks[2] - plan.decks[1]) * 0.9;
        let y = plan.deck(z);
        let x = (plan.side(z, y) - tall * 0.65 - 0.08) * sign;
        if index % 3 == 2 {
            let turn = Quat::from_rotation_y(dice.about(0.3));
            crate_box(
                kit,
                Vec3::new(x, y + tall * 0.42, z),
                tall * 0.84,
                turn,
                ship.wood_color,
            );
        } else {
            barrel(kit, Vec3::new(x, y, z), tall, ship.wood_color);
        }
    }
}

fn gold() -> Look {
    (Skin::Metal, Vec3::new(0.85, 0.52, 0.12))
}

fn iron() -> Look {
    (Skin::Cast, Vec3::splat(0.09))
}

fn baluster(kit: &mut Kit, foot: Vec3, tall: f32, wood: Vec3) {
    let thick = 0.045 * tall / 0.6;
    let line = [
        (0.0, 1.0),
        (0.12, 1.0),
        (0.2, 0.5),
        (0.45, 1.15),
        (0.75, 0.5),
        (0.9, 1.0),
        (1.0, 1.0),
    ]
    .map(|(up, out)| (up * tall, out * thick));
    let sides = kit.many(8, 4);
    if kit.fine {
        kit.turned(foot, Vec3::Y, &line, sides, |_| (Skin::Wood, wood * 0.62));
    } else {
        kit.turned(foot, Vec3::Y, &[(0.0, thick), (tall, thick)], sides, |_| {
            (Skin::Wood, wood * 0.62)
        });
    }
}

fn barrel(kit: &mut Kit, foot: Vec3, tall: f32, wood: Vec3) {
    let round = |up: f32| tall * (0.30 + 0.09 * (up * PI).sin());
    let mut line = vec![(0.0, 0.0), (0.0, round(0.0))];
    for up in [0.10, 0.11, 0.19, 0.20, 0.5, 0.80, 0.81, 0.89, 0.90, 1.0] {
        let hoop = (0.105..0.195).contains(&up) || (0.805..0.895).contains(&up);
        line.push((up * tall, round(up) + if hoop { 0.008 } else { 0.0 }));
    }
    line.extend([
        (tall, round(1.0) * 0.88),
        (tall * 0.95, round(1.0) * 0.86),
        (tall * 0.95, 0.0),
    ]);
    let look = move |row: usize| match row {
        3 | 8 => iron(),
        _ => (Skin::Wood, wood * 0.95),
    };
    let sides = kit.many(16, 7);
    kit.turned(foot, Vec3::Y, &line, sides, look);
}

fn crate_box(kit: &mut Kit, middle: Vec3, size: f32, turn: Quat, wood: Vec3) {
    kit.block(
        middle,
        Vec3::splat(size * 0.93),
        turn,
        (Skin::Wood, wood * 1.1),
    );
    let half = size * 0.46;
    for (long, a, b) in [
        (Vec3::X, Vec3::Y, Vec3::Z),
        (Vec3::Y, Vec3::Z, Vec3::X),
        (Vec3::Z, Vec3::X, Vec3::Y),
    ] {
        for (one, two) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
            let at = turn * ((a * one + b * two) * half);
            let bar = long * size + (a + b) * size * 0.14;
            kit.block(middle + at, bar, turn, (Skin::Wood, wood * 0.6));
        }
    }
}

/// The flat stern with its windows, a gallery and lanterns.
fn back(kit: &mut Kit, ship: &Ship, plan: &Plan) {
    let z = plan.stern;
    let (low, high) = (plan.keel(z), plan.top(z));
    let rows = kit.many(14, 6);
    let columns = kit.many(12, 6);
    let place = |row: usize, column: usize| {
        let y = low + (high - low) * row as f32 / rows as f32;
        let part = column as f32 / columns as f32 * 2.0 - 1.0;
        Vec3::new((plan.side(z, y) + 0.012) * part, y, z + 0.004)
    };
    let look = |row: usize, column: usize| {
        let y = low + (high - low) * (row as f32 + 0.5) / rows as f32;
        let color = if y < 0.1 * plan.size {
            ship.wood_color * Vec3::new(0.38, 0.36, 0.40)
        } else {
            ship.wood_color * 0.8
        };
        Some((Skin::Planks, plank(color, row + 120, column / 3, ship.seed)))
    };
    kit.sheet(rows, columns, Vec3::Y * plan.decks[1], place, look);
    // Its inner side above the deck.
    let deck = plan.deck(z);
    let inner = |row: usize, column: usize| {
        let y = [deck, high][row];
        let part = column as f32 / columns as f32 * 2.0 - 1.0;
        Vec3::new((plan.side(z, y) - 0.05) * part, y, z - 0.09 * plan.size)
    };
    let look = Some((Skin::Wood, ship.wood_color * 0.7));
    kit.sheet(1, columns, Vec3::Z * z * 9.0, inner, |_, _| look);
    let wide = plan.side(z, high);
    let rail = Vec3::new(0.0, high + 0.03 * plan.size, z - 0.045 * plan.size);
    let size = Vec3::new(wide * 2.0 + 0.1, 0.11 * plan.size, 0.19 * plan.size);
    kit.block(
        rail,
        size,
        Quat::IDENTITY,
        (Skin::Wood, ship.wood_color * 0.42),
    );

    // Windows of the captain between two golden bands.
    let tall = plan.decks[2] - plan.decks[1];
    let y = plan.decks[1] + plan.swing(z) + tall * 0.40;
    let wide = plan.side(z, y);
    for (up, look) in [(-0.44, gold()), (0.46, gold())] {
        let at = Vec3::new(0.0, y + tall * up, z + 0.05);
        let size = Vec3::new(wide * 2.0 + 0.06, tall * 0.07, 0.12);
        kit.block(at, size, Quat::IDENTITY, look);
    }
    let count = 5;
    let pane = Vec3::new(wide * 1.7 / count as f32 * 0.78, tall * 0.62, 0.05);
    for index in 0..count {
        let x = ((index as f32 + 0.5) / count as f32 - 0.5) * wide * 1.8;
        let at = Vec3::new(x, y, z + 0.03);
        kit.block(
            at,
            pane + Vec3::new(0.07, 0.07, 0.0),
            Quat::IDENTITY,
            (Skin::Wood, ship.wood_color * 0.3),
        );
        kit.block(
            at + Vec3::Z * 0.02,
            pane,
            Quat::IDENTITY,
            (Skin::Candle, Vec3::new(0.55, 0.26, 0.07)),
        );
        let bar = (Skin::Wood, ship.wood_color * 0.35);
        kit.block(
            at + Vec3::Z * 0.04,
            Vec3::new(0.025, pane.y, 0.03),
            Quat::IDENTITY,
            bar,
        );
        for up in [-0.17, 0.17] {
            let at = at + Vec3::new(0.0, pane.y * up, 0.04);
            kit.block(at, Vec3::new(pane.x, 0.025, 0.03), Quat::IDENTITY, bar);
        }
    }
    // The rudder.
    let at = Vec3::new(
        0.0,
        (low - plan.deep * 0.3 + plan.decks[1]) * 0.5,
        z + 0.16 * plan.size,
    );
    let size = Vec3::new(
        0.12 * plan.size,
        plan.decks[1] - low + plan.deep * 0.4,
        0.42 * plan.size,
    );
    kit.block(
        at,
        size,
        Quat::IDENTITY,
        (Skin::Wood, ship.wood_color * 0.3),
    );
    for x in [-0.72, 0.0, 0.72] {
        let foot = Vec3::new(plan.side(z, high) * x, high + 0.08 * plan.size, z + 0.02);
        let lift = plan.size * if x == 0.0 { 0.5 } else { 0.3 };
        lantern(kit, foot, lift, 0.34 * plan.size);
    }
}

fn lantern(kit: &mut Kit, foot: Vec3, lift: f32, tall: f32) {
    let at = foot + Vec3::Y * lift;
    kit.tube(&[(foot - Vec3::Y * 0.05, 0.022), (at, 0.022)], 6, iron());
    let sides = kit.many(8, 6);
    let line = [(0.0, 0.0), (0.0, 0.26), (0.10, 0.30), (0.12, 0.24)]
        .map(|(up, out)| (up * tall, out * tall));
    kit.turned(at, Vec3::Y, &line, sides, |_| gold());
    let glass = [(0.12, 0.22), (0.68, 0.30), (0.70, 0.0)].map(|(up, out)| (up * tall, out * tall));
    kit.turned(at, Vec3::Y, &glass, sides, |_| {
        (Skin::Candle, Vec3::new(0.7, 0.36, 0.10))
    });
    let hat = [
        (0.68, 0.36),
        (0.74, 0.34),
        (0.94, 0.08),
        (1.05, 0.05),
        (1.1, 0.0),
    ]
    .map(|(up, out)| (up * tall, out * tall));
    kit.turned(at, Vec3::Y, &hat, sides, |_| gold());
}

fn guns(kit: &mut Kit, ship: &Ship, plan: &Plan) {
    let count = ship.cannons;
    let from = plan.ends[0] + 0.05 * ship.length;
    let to = plan.ends[1] + 0.10 * ship.length;
    let size = (0.46 * plan.size).min((to - from) / count.max(1) as f32 * 0.55);
    for index in 0..count {
        let part = (index as f32 + 0.5) / count as f32;
        let z = from + (to - from) * part;
        // Just below the painted band.
        let main = plan.decks[1] + plan.swing(z);
        let y = main - (main - plan.keel(z)) * 0.215;
        for sign in [-1.0, 1.0] {
            let x = plan.side(z, y);
            let at = Vec3::new(x * sign, y, z);
            let edge = Vec3::new(0.10, size * 1.16, size * 1.16);
            kit.block(
                at,
                edge,
                Quat::IDENTITY,
                (Skin::Wood, ship.wood_color * 0.35),
            );
            let hole = Vec3::new(0.13, size * 0.9, size * 0.9);
            kit.block(at, hole, Quat::IDENTITY, matte(0.008));
            // Its lid is held open.
            let lid = at + Vec3::new(size * 0.38 * sign, size * 0.78, 0.0);
            let turn = Quat::from_rotation_z(-0.45 * sign);
            kit.block(
                lid,
                Vec3::new(size * 0.9, 0.05, size * 0.95),
                turn,
                (Skin::Wood, ship.accent * 0.9),
            );
            let out = Vec3::new(sign, 0.04, 0.0).normalize();
            let line = [
                (-0.2, 0.25),
                (0.72, 0.20),
                (0.74, 0.25),
                (0.82, 0.27),
                (0.92, 0.25),
                (0.93, 0.15),
                (0.6, 0.14),
            ]
            .map(|(along, radius)| (along * size, radius * size));
            let sides = kit.many(16, 7);
            kit.turned(at, out, &line, sides, |row| {
                if row < 5 {
                    iron()
                } else {
                    matte(0.004)
                }
            });
        }
    }
}

struct Mast {
    foot: Vec3,
    tall: f32,
    thick: f32,
    /// How many sails there are, one above the other.
    sails: usize,
}

fn masts(ship: &Ship, plan: &Plan) -> Vec<Mast> {
    let l = ship.length;
    let mast = |part: f32, tall: f32, sails: usize| {
        let z = plan.bow + l * part;
        Mast {
            foot: Vec3::new(0.0, plan.deck(z), z),
            tall: tall * l,
            thick: 0.0125 * l,
            sails,
        }
    };
    match ship.masts {
        1 => vec![mast(0.44, 0.80, 2)],
        2 => vec![mast(0.27, 0.72, 2), mast(0.60, 0.82, 2)],
        _ => vec![
            mast(0.23, 0.68, 2),
            mast(0.50, 0.84, 3),
            mast(0.79, 0.50, 1),
        ],
    }
}

/// How sails are bent by the wind, from 0 at their edges to 1.
fn belly(across: f32, down: f32) -> f32 {
    (1.0 - across * across) * (down * PI * 0.82 + 0.12).sin().max(0.0)
}

fn rig(kit: &mut Kit, ship: &Ship, plan: &Plan) {
    let rope = (Skin::Rope, Vec3::new(0.085, 0.066, 0.045));
    let thin = 0.018 * plan.size.clamp(0.6, 2.0);
    let masts = masts(ship, plan);
    let main = masts
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.tall.total_cmp(&b.1.tall))
        .map(|(at, _)| at);
    let wood = (Skin::Wood, ship.wood_color * 0.75);
    let mut tops = Vec::new();
    for (index, mast) in masts.iter().enumerate() {
        let up = |part: f32| mast.foot + Vec3::Y * mast.tall * part;
        let line = [(-0.05, 1.0), (0.5, 0.82), (0.98, 0.42), (1.0, 0.0)]
            .map(|(at, thick)| (up(at), mast.thick * thick));
        kit.tube(&line, 12, wood);
        for band in [0.05, 0.30, 0.55] {
            let at = up(band);
            kit.tube(
                &[
                    (at, mast.thick * 1.04),
                    (at + Vec3::Y * mast.thick * 0.7, mast.thick * 1.04),
                ],
                12,
                iron(),
            );
        }
        kit.ball(up(1.0), Vec3::splat(mast.thick * 0.7), gold());
        tops.push(up(0.97));

        // The lookout.
        let nest = up(0.69);
        if mast.sails > 1 {
            let size = mast.thick * 3.4;
            let line = [
                (-0.5, 0.3),
                (0.0, 0.92),
                (0.95, 1.12),
                (1.0, 1.12),
                (1.0, 1.0),
                (0.1, 0.84),
                (0.1, 0.0),
            ]
            .map(|(up, out)| (up * size, out * size));
            let sides = kit.many(16, 8);
            let look = |row: usize| {
                (
                    Skin::Wood,
                    ship.wood_color * if row == 2 || row == 3 { 0.42 } else { 0.85 },
                )
            };
            kit.turned(nest, Vec3::Y, &line, sides, look);
        }

        // Ropes with steps from the walls up to the lookout.
        let z = mast.foot.z;
        for sign in [-1.0, 1.0] {
            let top = up(0.66) + Vec3::X * mast.thick * sign;
            let ends: Vec<Vec3> = (0..5)
                .map(|step| {
                    let z = z + (step as f32 * 0.036 - 0.03) * ship.length;
                    let z = z.min(plan.stern - 0.1);
                    let y = plan.top(z);
                    Vec3::new((plan.side(z, y) - 0.02) * sign, y, z)
                })
                .collect();
            for end in &ends {
                kit.tube(&[(*end, thin), (top, thin)], 5, rope);
            }
            let count = kit.many(13, 5);
            for step in 1..count {
                let part = step as f32 / count as f32 * 0.93;
                let ends = [ends[0], ends[4]].map(|end| (end.lerp(top, part), thin * 0.7));
                kit.tube(&ends, 4, rope);
            }
        }

        // The sails, each on a beam, between the lowest and the highest place.
        let (low, high) = if mast.sails == 1 {
            (0.30, 0.86)
        } else {
            (0.22, 0.95)
        };
        let spread = ship.width * if mast.sails == 1 { 0.52 } else { 0.80 } * mast.tall
            / (0.82 * ship.length);
        let mut top = high;
        for sail in 0..mast.sails {
            let left = (mast.sails - sail) as f32;
            // Lower ones are taller.
            let tall = (top - low) / left * (0.86 + 0.14 * sail as f32 / mast.sails.max(2) as f32);
            let narrow = 1.0 - 0.17 * (mast.sails - 1 - sail) as f32;
            let half = spread * narrow;
            let out = Vec3::NEG_Z * mast.thick * 1.7;
            let beam = up(top) + out;
            let ends = [(-1.12, 0.35), (-0.5, 0.75), (0.5, 0.75), (1.12, 0.35)]
                .map(|(x, thick)| (beam + Vec3::X * half * x, mast.thick * thick));
            kit.tube(&ends, 10, (Skin::Wood, ship.wood_color * 0.55));
            let drop = tall * mast.tall * 0.90;
            let shown = index == 0 && sail + 1 == mast.sails;
            cloth(kit, ship, beam, half, drop, shown && ship.pirate);
            // Ropes that hold its lower corners.
            if ship.sails > 0.3 {
                for sign in [-1.0, 1.0] {
                    let corner = beam + Vec3::new(half * 1.02 * sign, -drop * ship.sails, 0.0);
                    let z = (mast.foot.z + 0.05 * ship.length).min(plan.stern - 0.2);
                    let y = plan.top(z);
                    let end = match sail + 1 == mast.sails {
                        true => Vec3::new((plan.side(z, y) - 0.03) * sign, y, z),
                        false => corner - Vec3::Y * drop * 0.14,
                    };
                    kit.tube(&[(corner, thin * 0.8), (end, thin * 0.8)], 4, rope);
                }
            }
            top -= tall;
        }
        if index + 1 == masts.len() || Some(index) == main {
            flag(
                kit,
                ship,
                up(1.0) - Vec3::Y * mast.tall * 0.012,
                plan.size * if Some(index) == main { 1.0 } else { 0.55 },
            );
        }
    }
    // Ropes from mast to mast, and to the spar at the bow.
    let spar = [plan.bow + 0.03 * ship.length, plan.bow - 0.17 * ship.length];
    let foot = Vec3::new(0.0, plan.deck(plan.bow) + 0.15 * plan.size, spar[0]);
    let tip = Vec3::new(0.0, plan.top(plan.bow) + 0.075 * ship.length, spar[1]);
    let thick = 0.0095 * ship.length;
    kit.tube(
        &[
            (foot, thick),
            (foot.lerp(tip, 0.6), thick * 0.8),
            (tip, thick * 0.35),
            (tip, 0.0),
        ],
        10,
        wood,
    );
    let mut before = tip;
    for top in &tops {
        kit.tube(&[(before, thin), (*top, thin)], 5, rope);
        before = *top;
    }
    let end = Vec3::new(0.0, plan.top(plan.stern), plan.stern - 0.1);
    kit.tube(&[(before, thin), (end, thin)], 5, rope);
    if ship.sails > 0.05 {
        // Two sails with three corners in front.
        for (at, reach) in [(0.97, 0.80), (0.55, 0.62)] {
            let low = foot.lerp(tip, at) + Vec3::Y * 0.1 * plan.size;
            let mast = &masts[0];
            let high = mast.foot + Vec3::Y * mast.tall * reach;
            let high = low.lerp(high, 0.35 + 0.5 * ship.sails);
            let corner = foot.lerp(tip, at - 0.52) + Vec3::Y * 0.55 * plan.size;
            let count = kit.many(10, 4);
            let place = |row: usize, column: usize| {
                let (down, along) = (row as f32 / count as f32, column as f32 / count as f32);
                let front = high.lerp(low, down);
                let back = high.lerp(corner, down);
                let bow = (along * PI).sin() * (down * PI * 0.9).sin() * 0.45 * plan.size;
                front.lerp(back, along) + Vec3::X * bow
            };
            let look = |row: usize, _: usize| {
                let shade = if row % 3 == 2 { 0.90 } else { 1.0 };
                Some((Skin::Cloth, ship.sail_color * shade))
            };
            kit.sheet(count, count, Vec3::NEG_X * 9.0, place, look);
        }
    }
}

/// A sail with four corners that hangs from a beam, filled by wind from behind.
fn cloth(kit: &mut Kit, ship: &Ship, beam: Vec3, half: f32, drop: f32, skull: bool) {
    let down_to = drop * ship.sails;
    let rolled = 1.0 - ship.sails;
    if ship.sails > 0.03 {
        let (rows, columns) = (kit.many(16, 5), kit.many(18, 6));
        let deep = half.min(down_to) * 0.62;
        let place = |across: f32, down: f32| {
            let wide = half * (0.96 + 0.08 * down);
            // The lower edge is cut round.
            let cut = 0.09 * down * down * (1.0 - across * across) * down_to;
            beam + Vec3::new(
                across * wide,
                cut - down * down_to,
                -belly(across, down) * deep,
            )
        };
        let grid = |row: usize, column: usize| {
            let across = column as f32 / columns as f32 * 2.0 - 1.0;
            place(across, row as f32 / rows as f32)
        };
        let look = |row: usize, column: usize| {
            // Seams between the pieces of cloth.
            let seam = column.is_multiple_of(3) || row + 1 == rows;
            let shade = if seam && kit_is_fine(columns) {
                0.88
            } else {
                1.0
            };
            let pieces = Dice::new((column / 3) as u32 ^ ship.seed).roll() * 0.06 + 0.97;
            Some((Skin::Cloth, ship.sail_color * shade * pieces))
        };
        let behind = beam + Vec3::Z * 9.0;
        kit.sheet(rows, columns, behind, grid, look);
        if skull && ship.sails > 0.6 {
            // It lies on the cloth, on both sides.
            let size = (half * 0.52).min(down_to * 0.36);
            for lift in [-0.03, 0.03] {
                let sign = |row: usize, column: usize| {
                    let x = (column as f32 / columns as f32 * 2.0 - 1.0) * size / half;
                    let y = 0.47 + (row as f32 / rows as f32 * 2.0 - 1.0) * size / down_to;
                    place(x, y) + Vec3::Z * lift
                };
                let color = Some((Skin::Skull, Vec3::splat(0.022)));
                kit.sheet(rows, columns, behind, sign, |_, _| color);
            }
        }
    }
    if rolled > 0.03 {
        let thick = 0.035 * drop * rolled.sqrt() + 0.02;
        let count = kit.many(12, 5);
        let line: Vec<(Vec3, f32)> = (0..=count)
            .map(|step| {
                let x = step as f32 / count as f32 * 2.0 - 1.0;
                let round = if step % 2 == 0 { 0.75 } else { 1.0 };
                let round = if step == 0 || step == count {
                    0.2
                } else {
                    round
                };
                (
                    beam + Vec3::new(x * half * 0.97, -thick * 0.9, -thick * 0.3),
                    thick * round,
                )
            })
            .collect();
        kit.tube(&line, 10, (Skin::Cloth, ship.sail_color * 0.92));
    }
}

fn kit_is_fine(columns: usize) -> bool {
    columns > 10
}

fn flag(kit: &mut Kit, ship: &Ship, top: Vec3, size: f32) {
    let (long, tall) = (1.75 * size, 1.1 * size);
    let top = top + Vec3::Y * tall * 1.02;
    let pole = top - Vec3::Y * tall * 1.05;
    kit.tube(
        &[
            (pole, 0.03 * size),
            (top + Vec3::Y * 0.06, 0.03 * size),
            (top + Vec3::Y * 0.08, 0.0),
        ],
        6,
        (Skin::Wood, ship.wood_color * 0.6),
    );
    let (rows, columns) = (kit.many(8, 3), kit.many(18, 6));
    let place = |x: f32, y: f32| {
        // Waves that grow to its free end, blown to the front as the sails are.
        let wave = (x * 7.5 - y * 1.3).sin() * 0.13 * size * x.sqrt();
        top + Vec3::new(wave, -y * tall - x * x * 0.10 * size, -x * long)
    };
    let grid =
        |row: usize, column: usize| place(column as f32 / columns as f32, row as f32 / rows as f32);
    let color = if ship.pirate {
        Vec3::splat(0.014)
    } else {
        ship.accent
    };
    let behind = top + Vec3::X * 9.0;
    kit.sheet(rows, columns, behind, grid, |_, _| {
        Some((Skin::Flag, color))
    });
    if ship.pirate {
        for lift in [-0.012, 0.012] {
            let sign = |row: usize, column: usize| {
                let x = 0.5 + (column as f32 / columns as f32 - 0.5) * tall * 0.86 / long;
                let y = 0.5 + (row as f32 / rows as f32 - 0.5) * 0.86;
                place(x, y) + Vec3::X * lift
            };
            let white = Some((Skin::Skull, Vec3::splat(0.80)));
            kit.sheet(rows, columns, behind, sign, |_, _| white);
        }
    }
}

/// How high the middle of the wheel is above the deck, for a usual ship.
const HELM: f32 = 0.95;

/// The middle of the wheel to steer with, behind the last mast, and its size.
fn helm_place(ship: &Ship, plan: &Plan) -> (Vec3, f32) {
    let z = plan.bow + 0.87 * ship.length;
    let size = plan.size.clamp(0.6, 1.3);
    (Vec3::new(0.0, plan.deck(z) + HELM * size, z), size)
}

/// Where someone who steers stands, the middle of the wheel, and how large it is.
pub fn at_helm(ship: &Ship) -> (Vec3, Vec3, f32) {
    let plan = Plan::of(ship);
    let (wheel, size) = helm_place(ship, &plan);
    let z = wheel.z + 0.40 * size;
    (Vec3::new(0.0, plan.deck(z), z), wheel, size)
}

/// The wheel to steer with.
fn helm(kit: &mut Kit, ship: &Ship, plan: &Plan) {
    let (at, size) = helm_place(ship, plan);
    let wood = (Skin::Wood, ship.wood_color * 0.6);
    let foot = at + Vec3::new(0.0, -0.48 * size, -0.14 * size);
    kit.block(
        foot,
        Vec3::new(0.22, 0.98, 0.18) * size,
        Quat::IDENTITY,
        wood,
    );
    let count = kit.many(24, 8);
    for (radius, thick) in [(0.42, 0.034), (0.17, 0.03)] {
        let ring: Vec<(Vec3, f32)> = (0..=count)
            .map(|step| {
                let turn = step as f32 / count as f32 * TAU;
                (
                    at + Vec3::new(turn.cos(), turn.sin(), 0.0) * radius * size,
                    thick * size,
                )
            })
            .collect();
        kit.tube(&ring, 8, (Skin::Wood, ship.wood_color * 0.9));
    }
    for spoke in 0..8 {
        let turn = spoke as f32 / 8.0 * TAU;
        let out = Vec3::new(turn.cos(), turn.sin(), 0.0) * size;
        let line = [
            (0.0, 0.016),
            (0.42, 0.018),
            (0.50, 0.026),
            (0.60, 0.016),
            (0.60, 0.0),
        ]
        .map(|(along, thick)| (at + out * along, thick * size));
        kit.tube(&line, 6, (Skin::Wood, ship.wood_color * 0.9));
    }
    kit.ball(at, Vec3::new(0.07, 0.07, 0.05) * size, gold());
}

/// A golden figure at the bow, and the anchors.
fn front(kit: &mut Kit, ship: &Ship, plan: &Plan) {
    let size = plan.size;
    let at = Vec3::new(
        0.0,
        plan.top(plan.bow) - 0.30 * size,
        plan.bow - 0.14 * size,
    );
    let lean = [
        (-0.62, 0.10, 0.03),
        (-0.30, 0.02, 0.10),
        (0.0, -0.08, 0.15),
        (0.26, -0.20, 0.12),
        (0.36, -0.26, 0.06),
    ]
    .map(|(up, out, thick)| (at + Vec3::new(0.0, up, out) * size, thick * size));
    kit.tube(&lean, 10, gold());
    kit.ball(
        at + Vec3::new(0.0, 0.46, -0.32) * size,
        Vec3::new(0.10, 0.12, 0.12) * size,
        gold(),
    );
    let z = plan.bow + 0.10 * ship.length;
    for sign in [-1.0, 1.0] {
        let y = plan.decks[1] + plan.swing(z) - 0.1 * size;
        let x = plan.side(z, y) + 0.10 * size;
        let top = Vec3::new(x * sign, y, z);
        let low = top - Vec3::Y * 0.95 * size;
        kit.tube(&[(top, 0.035 * size), (low, 0.045 * size)], 8, iron());
        let bar = Vec3::Z * 0.27 * size;
        kit.tube(
            &[(top - bar, 0.03 * size), (top + bar, 0.03 * size)],
            8,
            (Skin::Wood, ship.wood_color * 0.5),
        );
        let count = kit.many(10, 4);
        let hook: Vec<(Vec3, f32)> = (0..=count)
            .map(|step| {
                let part = step as f32 / count as f32 * 2.0 - 1.0;
                let turn = part * 1.15;
                let at = low + Vec3::new(0.0, 0.40 - 0.40 * turn.cos(), 0.40 * turn.sin()) * size;
                (at, (0.05 - 0.03 * part.abs()) * size)
            })
            .collect();
        kit.tube(&hook, 8, iron());
        let rope = [
            (top, 0.02 * size),
            (
                Vec3::new((x - 0.12 * size) * sign, plan.top(z), z + 0.2 * size),
                0.02 * size,
            ),
        ];
        kit.tube(&rope, 5, (Skin::Rope, Vec3::new(0.085, 0.066, 0.045)));
    }
}

/// The hull and the decks alone, to stand on and run into.
pub fn solid(ship: &Ship) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let plan = Plan::of(ship);
    let mut along = steps(plan.bow, plan.stern, 14);
    along.retain(|z| plan.ends.iter().all(|end| (z - end).abs() > 0.1));
    along.extend(plan.ends.iter().flat_map(|end| [end - 0.02, end + 0.02]));
    along.sort_by(f32::total_cmp);
    let mut places = Vec::new();
    let mut faces = Vec::new();
    // From the keel up to the edge, over it, down to the deck and across.
    let rim = |z: f32| {
        let (keel, deck, top) = (plan.keel(z), plan.deck(z), plan.top(z));
        let wide = |y: f32| plan.side(z, y);
        let middle = (keel + deck) * 0.5;
        let half = [
            Vec2::new(0.0, keel),
            Vec2::new(wide(middle), middle),
            Vec2::new(wide(top), top),
            Vec2::new((wide(top) - 0.12).max(0.0), top),
            Vec2::new((wide(deck) - 0.12).max(0.0), deck),
        ];
        let other = half.iter().rev().map(|at| Vec2::new(-at.x, at.y));
        half.into_iter().chain(other).collect::<Vec<_>>()
    };
    let count = rim(0.0).len() as u32;
    for z in &along {
        places.extend(rim(*z).into_iter().map(|at| at.extend(*z)));
    }
    for row in 0..along.len() as u32 - 1 {
        for column in 0..count - 1 {
            let a = row * count + column;
            let (b, c, d) = (a + 1, a + count + 1, a + count);
            faces.extend([[a, b, c], [a, c, d]]);
        }
    }
    for end in [0, along.len() as u32 - 1] {
        let first = end * count;
        faces.extend((1..count - 1).map(|corner| [first, first + corner, first + corner + 1]));
    }
    // Stairs, as slopes.
    for (which, end) in [(0, plan.ends[0]), (2, plan.ends[1])] {
        let (low, high) = (
            plan.decks[1] + plan.swing(end),
            plan.decks[which] + plan.swing(end),
        );
        let ahead = if which == 0 { 1.0 } else { -1.0 };
        let wide = plan.side(end, high) - 0.04 * plan.size;
        for sign in [-1.0, 1.0] {
            let first = places.len() as u32;
            for (x, y, out) in [
                (0.49, high, 0.0),
                (0.83, high, 0.0),
                (0.83, low, 1.05),
                (0.49, low, 1.05),
            ] {
                places.push(Vec3::new(
                    wide * x * sign,
                    y,
                    end + ahead * out * (high - low),
                ));
            }
            faces.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
        }
    }
    (places, faces)
}

/// A skull over crossed bones, white with holes around it.
pub fn skull() -> Image {
    const SIZE: u32 = 256;
    let circle = |at: Vec2, middle: Vec2, size: Vec2| 1.0 - ((at - middle) / size).length();
    let bar = |at: Vec2, from: Vec2, to: Vec2, thick: f32| {
        let along = to - from;
        let part = ((at - from).dot(along) / along.length_squared()).clamp(0.0, 1.0);
        1.0 - at.distance(from + along * part) / thick
    };
    let shape = |at: Vec2| -> f32 {
        // The same on both sides.
        let half = Vec2::new(at.x.abs(), at.y);
        let head = circle(half, Vec2::new(0.0, -0.22), Vec2::new(0.46, 0.42));
        let cheeks = circle(half, Vec2::new(0.20, 0.06), Vec2::new(0.20, 0.17));
        let jaw = 1.0 - (half.x / 0.235).max((half.y - 0.17).abs() / 0.17);
        let mut bone = head.max(cheeks).max(jaw * 0.6);
        let eye = circle(half, Vec2::new(0.185, -0.14), Vec2::new(0.135, 0.145));
        let nose = circle(half, Vec2::new(0.035, 0.05), Vec2::new(0.045, 0.085));
        let gap = |x: f32| 1.0 - ((half.x - x).abs() / 0.012).max((half.y - 0.25).abs() / 0.10);
        let holes = eye.max(nose).max(gap(0.0)).max(gap(0.085)).max(gap(0.165));
        bone = bone.min(-holes);
        // Bones cross below, with a gap around the skull.
        let mut cross = f32::NEG_INFINITY;
        for side in [-1.0, 1.0] {
            let (from, to) = (Vec2::new(-0.72 * side, 0.36), Vec2::new(0.72 * side, 0.84));
            cross = cross.max(bar(at, from, to, 0.062));
            for (end, way) in [(from, -1.0), (to, 1.0)] {
                for knob in [
                    Vec2::new(0.05 * way * side, -0.075),
                    Vec2::new(-0.01 * way * side, 0.075),
                ] {
                    cross = cross.max(circle(at, end + knob, Vec2::splat(0.085)));
                }
            }
        }
        let near = head.max(cheeks).max(jaw * 0.6) + 0.16;
        bone.max(cross.min(-near))
    };
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let at = (Vec2::new(x as f32, y as f32) + 0.5) / SIZE as f32 * 2.0 - 1.0;
            let alpha = (shape(at) * 9.0 + 0.5).clamp(0.0, 1.0);
            rgba.extend([255, 255, 255, (alpha * 255.0) as u8]);
        }
    }
    Image {
        width: SIZE,
        height: SIZE,
        rgba,
        nearest: false,
    }
}
