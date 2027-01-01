//! Airplanes: a lofted fuselage, wings with the outline of real ones, and parts
//! that move.
//!
//! All of a plane is measured along its length, from the nose at 0 to the tail
//! at 1. Its entity is on the ground below the point where its weight rests.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use real_engine::prelude::*;

use crate::shape::{curve, matte, steps, Kit, Look, Skin};
use crate::{Airplane, AirplaneKind, Stripes};

/// How the fuselage looks at one place along it: place, half its width, how far
/// it goes up and down from its axis, and how square it is. In lengths.
type Section = (f32, [f32; 4]);

/// How a wing is built. In lengths, but `span`, which is in meters.
#[derive(Clone, Copy)]
pub struct Wing {
    /// Half of it, and where it begins.
    span: f32,
    root: f32,
    /// Where its front edge is, and how far above the axis it is.
    at: [f32; 2],
    /// From front to back, at the root and at the tip.
    chord: [f32; 2],
    /// How far the tip is further back than the root, and further up.
    sweep: f32,
    rise: f32,
    thick: f32,
    /// Which parts of its length have flaps and ailerons.
    flap: Option<[f32; 2]>,
    aileron: Option<[f32; 2]>,
    round: bool,
}

pub struct Plan {
    long: f32,
    /// Where along the length the weight rests, and how high the axis is.
    rest: f32,
    axis: f32,
    body: &'static [Section],
    pub wings: Vec<Wing>,
    tail: Wing,
    /// The fin: like a wing that stands. Two of them on some jets.
    fin: Wing,
    fins: f32,
    /// Left main wheel and small wheel: across, along, in meters.
    main: [f32; 2],
    small: f32,
    pub radius: f32,
    pub small_radius: f32,
    pub tail_wheel: bool,
    /// How high the wheel at the tail is above the ground while the plane is level.
    small_lift: f32,
    /// The wheels go in.
    pub folds: bool,
    /// How long the propeller is, and how many blades it has.
    propeller: Option<(f32, usize)>,
    windows: Windows,
}

#[derive(Clone, Copy, PartialEq)]
enum Windows {
    /// Part of the fuselage: windshield and sides, by where they are.
    Cabin([f32; 5]),
    /// A glass bubble on top: from, to, and how high.
    Bubble([f32; 3]),
    /// A hole that one looks out of.
    Open([f32; 2]),
}

const TRAINER: &[Section] = &[
    (0.0, [0.036, 0.030, 0.040, 2.4]),
    (0.025, [0.055, 0.044, 0.056, 2.4]),
    (0.09, [0.066, 0.054, 0.068, 2.5]),
    (0.19, [0.072, 0.062, 0.076, 2.8]),
    (0.225, [0.074, 0.070, 0.078, 3.0]),
    (0.315, [0.077, 0.146, 0.080, 3.2]),
    (0.50, [0.076, 0.146, 0.079, 3.2]),
    (0.61, [0.062, 0.088, 0.064, 2.8]),
    (0.78, [0.038, 0.052, 0.036, 2.4]),
    (1.0, [0.010, 0.034, 0.006, 2.2]),
];
const STUNT: &[Section] = &[
    (0.0, [0.045, 0.045, 0.045, 2.0]),
    (0.025, [0.062, 0.060, 0.062, 2.0]),
    (0.10, [0.074, 0.070, 0.074, 2.1]),
    (0.22, [0.074, 0.072, 0.078, 2.2]),
    (0.45, [0.070, 0.074, 0.076, 2.2]),
    (0.65, [0.054, 0.068, 0.058, 2.2]),
    (0.85, [0.026, 0.044, 0.030, 2.1]),
    (1.0, [0.008, 0.026, 0.010, 2.0]),
];
const BIPLANE: &[Section] = &[
    (0.0, [0.062, 0.062, 0.062, 2.0]),
    (0.02, [0.084, 0.084, 0.084, 2.0]),
    (0.06, [0.090, 0.090, 0.090, 2.0]),
    (0.125, [0.088, 0.088, 0.088, 2.0]),
    (0.14, [0.076, 0.076, 0.080, 2.0]),
    (0.30, [0.074, 0.082, 0.084, 2.3]),
    (0.50, [0.068, 0.086, 0.080, 2.3]),
    (0.68, [0.050, 0.066, 0.056, 2.2]),
    (0.86, [0.028, 0.042, 0.026, 2.1]),
    (1.0, [0.008, 0.028, 0.006, 2.0]),
];
const JET: &[Section] = &[
    (0.0, [0.002, 0.002, 0.002, 2.0]),
    (0.02, [0.010, 0.010, 0.010, 2.0]),
    (0.08, [0.025, 0.025, 0.024, 2.0]),
    (0.18, [0.041, 0.044, 0.038, 2.1]),
    (0.32, [0.052, 0.058, 0.046, 2.3]),
    (0.50, [0.058, 0.062, 0.050, 2.4]),
    (0.72, [0.054, 0.058, 0.050, 2.2]),
    (0.88, [0.044, 0.048, 0.044, 2.0]),
    (0.95, [0.038, 0.040, 0.038, 2.0]),
];

/// Where along a wing the parts that move begin, from its front to its back.
const HINGE: f32 = 0.74;
/// The gap in front of them.
const GAP: f32 = 0.012;

impl Plan {
    pub fn of(plane: &Airplane) -> Self {
        let long = plane.length;
        let half = plane.span * 0.5;
        let wing = Wing {
            span: half,
            root: 0.0,
            at: [0.30, 0.0],
            chord: [0.21, 0.17],
            sweep: 0.02,
            rise: 0.0,
            thick: 0.13,
            flap: Some([0.16, 0.52]),
            aileron: Some([0.56, 0.92]),
            round: true,
        };
        let tail = Wing {
            span: half * 0.36,
            at: [0.855, 0.020],
            chord: [0.125, 0.085],
            sweep: 0.03,
            thick: 0.09,
            flap: None,
            // The elevator.
            aileron: Some([0.10, 0.96]),
            ..wing
        };
        let fin = Wing {
            span: long * 0.17,
            at: [0.82, 0.0],
            chord: [0.165, 0.085],
            sweep: 0.075,
            aileron: Some([0.16, 0.94]),
            ..tail
        };
        match plane.kind {
            AirplaneKind::Trainer => Self {
                long,
                rest: 0.385,
                axis: long * 0.175,
                body: TRAINER,
                wings: vec![Wing {
                    at: [0.305, 0.141],
                    rise: 0.02,
                    ..wing
                }],
                tail,
                fin,
                fins: 0.0,
                main: [long * 0.155, 0.45],
                small: 0.10,
                radius: long * 0.036,
                small_radius: long * 0.032,
                tail_wheel: false,
                small_lift: 0.0,
                folds: false,
                propeller: Some((long * 0.135, 2)),
                windows: Windows::Cabin([0.225, 0.315, 0.40, 0.50, 0.61]),
            },
            AirplaneKind::Stunt => Self {
                long,
                rest: 0.35,
                axis: long * 0.195,
                body: STUNT,
                wings: vec![Wing {
                    at: [0.255, -0.045],
                    chord: [0.25, 0.14],
                    sweep: 0.045,
                    rise: 0.035,
                    round: false,
                    ..wing
                }],
                tail: Wing {
                    at: [0.85, 0.012],
                    round: false,
                    ..tail
                },
                fin: Wing {
                    chord: [0.18, 0.09],
                    round: false,
                    ..fin
                },
                fins: 0.0,
                main: [plane.span * 0.16, 0.41],
                small: 0.12,
                radius: long * 0.036,
                small_radius: long * 0.030,
                tail_wheel: false,
                small_lift: 0.0,
                folds: true,
                propeller: Some((long * 0.15, 3)),
                windows: Windows::Bubble([0.29, 0.60, 0.075]),
            },
            AirplaneKind::Biplane => Self {
                long,
                rest: 0.33,
                axis: long * 0.235,
                body: BIPLANE,
                wings: vec![
                    Wing {
                        at: [0.185, 0.205],
                        chord: [0.19, 0.18],
                        sweep: 0.0,
                        thick: 0.10,
                        flap: None,
                        aileron: Some([0.52, 0.90]),
                        ..wing
                    },
                    Wing {
                        span: half * 0.93,
                        at: [0.245, -0.052],
                        chord: [0.19, 0.18],
                        sweep: 0.0,
                        rise: 0.02,
                        thick: 0.10,
                        aileron: None,
                        flap: Some([0.18, 0.55]),
                        ..wing
                    },
                ],
                tail: Wing {
                    chord: [0.135, 0.10],
                    ..tail
                },
                fin: Wing {
                    span: long * 0.16,
                    ..fin
                },
                fins: 0.0,
                main: [long * 0.14, 0.255],
                small: 0.955,
                radius: long * 0.052,
                small_radius: long * 0.017,
                tail_wheel: true,
                small_lift: long * 0.105,
                folds: false,
                propeller: Some((long * 0.18, 2)),
                windows: Windows::Open([0.46, 0.565]),
            },
            AirplaneKind::Jet => Self {
                long,
                rest: 0.55,
                axis: long * 0.145,
                body: JET,
                wings: vec![Wing {
                    at: [0.40, -0.004],
                    chord: [0.36, 0.09],
                    sweep: 0.26,
                    rise: 0.0,
                    thick: 0.055,
                    flap: Some([0.24, 0.55]),
                    round: false,
                    ..wing
                }],
                tail: Wing {
                    span: half * 0.56,
                    at: [0.83, 0.0],
                    chord: [0.14, 0.055],
                    sweep: 0.10,
                    thick: 0.05,
                    round: false,
                    ..tail
                },
                fin: Wing {
                    span: long * 0.155,
                    at: [0.72, 0.03],
                    chord: [0.20, 0.07],
                    sweep: 0.135,
                    thick: 0.05,
                    round: false,
                    ..fin
                },
                fins: 0.045,
                main: [long * 0.075, 0.61],
                small: 0.24,
                radius: long * 0.029,
                small_radius: long * 0.023,
                tail_wheel: false,
                small_lift: 0.0,
                folds: true,
                propeller: None,
                windows: Windows::Bubble([0.17, 0.42, 0.045]),
            },
        }
    }

    fn z(&self, part: f32) -> f32 {
        (part - self.rest) * self.long
    }

    /// Half width, up, down and squareness of the fuselage there, in meters.
    fn section(&self, part: f32) -> [f32; 4] {
        let line = |which: usize| -> Vec<(f32, f32)> {
            let all = self.body.iter();
            all.map(|(at, sizes)| (*at, sizes[which])).collect()
        };
        let value = |which| curve(&line(which), part);
        let long = self.long;
        [value(0) * long, value(1) * long, value(2) * long, value(3)]
    }

    /// A place on the fuselage: `turn` is 0 on top and goes to the right.
    fn skin(&self, part: f32, turn: f32) -> Vec3 {
        let [wide, up, down, square] = self.section(part);
        let bend = |value: f32| value.signum() * value.abs().powf(2.0 / square);
        let high = bend(turn.cos());
        let tall = if high > 0.0 { up } else { down };
        Vec3::new(
            wide * bend(turn.sin()),
            self.axis + tall * high,
            self.z(part),
        )
    }

    /// Where the middle of each wheel is on the ground: left, right, small.
    pub fn wheels(&self) -> [Vec3; 3] {
        let [across, along] = self.main;
        [
            Vec3::new(-across, self.radius, self.z(along)),
            Vec3::new(across, self.radius, self.z(along)),
            Vec3::new(0.0, self.small_radius + self.small_lift, self.z(self.small)),
        ]
    }

    /// How a plane with a wheel at its tail stands: nose up, on all wheels.
    pub fn stands(&self) -> Transform {
        let [main, _, small] = self.wheels();
        let (long, high) = (small.z - main.z, self.small_lift);
        if high <= 0.0 {
            return Transform::default();
        }
        let turn = Quat::from_rotation_x((high / long).atan());
        // Around where the main wheels touch the ground.
        let foot = Vec3::new(0.0, 0.0, main.z);
        Transform::from_translation(foot - turn * foot).with_rotation(turn)
    }

    /// Where the propeller is.
    pub fn propeller(&self) -> Option<Vec3> {
        self.propeller
            .map(|_| Vec3::new(0.0, self.axis, self.z(0.0) - self.long * 0.012))
    }

    /// The seat of the pilot, and where they look from.
    pub fn seat(&self) -> Vec3 {
        let part = match self.windows {
            Windows::Cabin([_, front, ..]) => front + 0.05,
            Windows::Bubble([from, to, _]) => (from + to) * 0.5,
            Windows::Open([from, to]) => (from + to) * 0.5,
        };
        Vec3::new(0.0, self.axis, self.z(part))
    }
}

/// A place across a wing.
#[derive(Clone, Copy)]
struct Rib {
    /// The front edge, and which way the wing is thick.
    front: Vec3,
    up: Vec3,
    chord: f32,
    thick: f32,
}

impl Wing {
    /// `part` is 0 at the middle of the plane and 1 at the tip.
    fn rib(&self, plan: &Plan, part: f32, stands: bool) -> Rib {
        let long = plan.long;
        let [root, tip] = self.chord;
        let mut chord = root + (tip - root) * part;
        let mut front = self.at[0] + self.sweep * part;
        if self.round && part > 0.88 {
            // Around the tip.
            let left = (1.0 - ((part - 0.88) / 0.12).powi(2)).max(0.0).sqrt();
            let less = chord * (1.0 - left.max(0.12));
            front += less * 0.45;
            chord -= less;
        }
        let across = self.root + (self.span - self.root) * part;
        let high = plan.axis + (self.at[1] + self.rise * part) * long;
        let z = plan.z(front);
        let (front, up) = match stands {
            true => (Vec3::new(0.0, high + across, z), Vec3::X),
            false => (Vec3::new(across, high, z), Vec3::Y),
        };
        Rib {
            front,
            up,
            chord: chord * long,
            thick: self.thick * if part > 0.97 { 0.6 } else { 1.0 },
        }
    }

    /// The hinge of a part that moves, from its inner to its outer end.
    fn hinge(&self, plan: &Plan, [from, to]: [f32; 2], stands: bool) -> [Vec3; 2] {
        [from, to].map(|part| self.rib(plan, part, stands).at(HINGE, 0.0))
    }
}

impl Rib {
    fn at(&self, along: f32, high: f32) -> Vec3 {
        self.front + Vec3::Z * along * self.chord + self.up * high * self.chord
    }

    /// Half of how thick it is there, like on most wings that fly slowly.
    fn half(&self, along: f32) -> f32 {
        let x = along.clamp(0.0, 1.0);
        let shape = 0.2969 * x.sqrt() - 0.126 * x - 0.3516 * x * x + 0.2843 * x.powi(3)
            - 0.1036 * x.powi(4);
        (5.0 * self.thick * shape).max(0.003)
    }

    /// The outline between two places along it, over the top, around the front
    /// and back below.
    fn outline(&self, from: f32, to: f32, many: usize) -> Vec<Vec3> {
        let mut line = Vec::with_capacity(many * 2 + 1);
        for step in 0..=many * 2 {
            let turn = step as f32 / many as f32 - 1.0;
            // Closer together at the front, where it bends.
            let along = from + (to - from) * turn * turn;
            let mut half = self.half(along);
            if from > 0.0 && step == many {
                half = 0.0;
            }
            let side = if turn < 0.0 { 1.0 } else { -1.0 };
            let high = if step == many && from <= 0.0 {
                0.0
            } else {
                half * side
            };
            // A little higher in the middle.
            let bent = self.thick * 0.18 * (along * PI).sin();
            line.push(self.at(along, high + bent));
        }
        line
    }
}

/// A piece of a wing from rib to rib, between two places from front to back.
fn slab(kit: &mut Kit, ribs: &[Rib], [from, to]: [f32; 2], look: &dyn Fn(usize) -> Look) {
    let many = kit.many(8, 3);
    let lines: Vec<Vec<Vec3>> = ribs.iter().map(|rib| rib.outline(from, to, many)).collect();
    let (first, last) = (&lines[0], &lines[lines.len() - 1]);
    let middle = |line: &[Vec3]| line.iter().copied().sum::<Vec3>() / line.len() as f32;
    let inside = (middle(first) + middle(last)) * 0.5;
    let columns = many * 2;
    kit.sheet(
        lines.len() - 1,
        columns,
        inside,
        |row, column| lines[row][column],
        |row, _| Some(look(row)),
    );
    // Its back edge, where it is cut.
    kit.sheet(
        lines.len() - 1,
        1,
        inside,
        |row, column| lines[row][column * columns],
        |row, _| Some(look(row)),
    );
    for (line, row) in [(first, 0), (last, lines.len() - 2)] {
        let center = middle(line);
        kit.sheet(
            1,
            columns,
            inside,
            |ring, column| if ring == 0 { line[column] } else { center },
            |_, _| Some(look(row)),
        );
    }
}

/// How a plane is painted.
struct Paint {
    color: Vec3,
    accent: Vec3,
    stripes: Stripes,
}

impl Paint {
    fn wing(&self, part: f32) -> Look {
        let marked = match self.stripes {
            Stripes::None => false,
            Stripes::One => part > 0.90,
            Stripes::Two => (0.62..0.70).contains(&part) || (0.76..0.84).contains(&part),
        };
        (Skin::Paint, if marked { self.accent } else { self.color })
    }
}

/// Where a wing has ribs, so that stripes end where they should.
fn ribs_between(from: f32, to: f32, kit: &Kit) -> Vec<f32> {
    let mut all = steps(from, to, kit.many(6, 2));
    all.extend([0.62, 0.70, 0.76, 0.84, 0.88, 0.90]);
    if kit.fine {
        all.extend([0.92, 0.94, 0.96, 0.975, 0.99]);
    }
    all.retain(|part| (from..=to).contains(part));
    all.sort_by(f32::total_cmp);
    all.dedup_by(|a, b| (*a - *b).abs() < 0.004);
    all
}

/// Turns one half of a wing around to the left side.
fn mirrored(mut rib: Rib, left: bool) -> Rib {
    if left {
        rib.front.x = -rib.front.x;
    }
    rib
}

fn wing(kit: &mut Kit, plan: &Plan, wing: &Wing, paint: &Paint, stands: bool, left: bool) {
    // Pieces that end where something moves.
    let mut cuts = vec![0.0, 1.0];
    let moving: Vec<[f32; 2]> = [wing.flap, wing.aileron].into_iter().flatten().collect();
    cuts.extend(moving.iter().flatten());
    cuts.sort_by(f32::total_cmp);
    cuts.dedup();
    for pair in cuts.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let is_cut = moving.iter().any(|part| part[0] <= from && part[1] >= to);
        let places = ribs_between(from, to, kit);
        let ribs: Vec<Rib> = places
            .iter()
            .map(|part| mirrored(wing.rib(plan, *part, stands), left))
            .collect();
        let end = if is_cut { HINGE - GAP } else { 1.0 };
        let look = |row: usize| {
            let part = (places[row] + places[row + 1]) * 0.5;
            match stands {
                true if paint.stripes == Stripes::One && part > 0.72 => (Skin::Paint, paint.accent),
                true => (Skin::Paint, paint.color),
                false => paint.wing(part),
            }
        };
        slab(kit, &ribs, [0.0, end], &look);
    }
}

/// A flap, an aileron, an elevator or a rudder, around the inner end of its
/// hinge. Gives that end, and which way the hinge goes from there.
fn moving(
    kit: &mut Kit,
    plan: &Plan,
    wing: &Wing,
    part: [f32; 2],
    paint: &Paint,
    [stands, left]: [bool; 2],
) {
    let places = ribs_between(part[0] + 0.004, part[1] - 0.004, kit);
    let [inner, _] = wing.hinge(plan, part, stands);
    let inner = if left { inner.with_x(-inner.x) } else { inner };
    let ribs: Vec<Rib> = places
        .iter()
        .map(|at| {
            let mut rib = mirrored(wing.rib(plan, *at, stands), left);
            rib.front -= inner;
            rib
        })
        .collect();
    let color = if stands { paint.accent } else { paint.color };
    let look = |row: usize| match paint.wing((places[row] + places[row + 1]) * 0.5) {
        _ if stands => (Skin::Paint, color),
        look => look,
    };
    slab(kit, &ribs, [HINGE, 1.0], &look);
}

/// A part that moves around a hinge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moving {
    pub kind: MovingKind,
    wing: usize,
    part: [f32; 2],
    left: bool,
    /// Where it turns, and around what. Turning by a positive angle brings its
    /// back edge down, or that of a rudder to the right.
    pub at: Vec3,
    pub axis: Vec3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MovingKind {
    Flap,
    Aileron { left: bool },
    Elevator,
    Rudder,
}

/// Everything of a plane that turns on a hinge.
pub fn moving_parts(plan: &Plan) -> Vec<Moving> {
    let mut all = Vec::new();
    let mut add =
        |kind, index, wing: &Wing, part: [f32; 2], [stands, left]: [bool; 2], side: f32| {
            let mut ends = wing.hinge(plan, part, stands);
            if left {
                ends = ends.map(|end| end.with_x(-end.x));
            }
            let way = (ends[1] - ends[0]).normalize_or(Vec3::X);
            let axis = match (stands, left) {
                (true, _) => way,
                (_, true) => -way,
                (_, false) => way,
            };
            all.push(Moving {
                kind,
                wing: index,
                part,
                left,
                at: ends[0] + Vec3::X * side,
                axis,
            });
        };
    for (index, wing) in plan.wings.iter().enumerate() {
        for left in [true, false] {
            if let Some(part) = wing.flap {
                add(MovingKind::Flap, index, wing, part, [false, left], 0.0);
            }
            if let Some(part) = wing.aileron {
                add(
                    MovingKind::Aileron { left },
                    index,
                    wing,
                    part,
                    [false, left],
                    0.0,
                );
            }
        }
    }
    if let Some(part) = plan.tail.aileron {
        for left in [true, false] {
            add(
                MovingKind::Elevator,
                0,
                &plan.tail,
                part,
                [false, left],
                0.0,
            );
        }
    }
    if let Some(part) = plan.fin.aileron {
        for side in plan.fin_sides() {
            add(MovingKind::Rudder, 0, &plan.fin, part, [true, false], side);
        }
    }
    all
}

impl Plan {
    /// How far each fin is from the middle, in meters.
    fn fin_sides(&self) -> Vec<f32> {
        match self.fins {
            none if none <= 0.0 => vec![0.0],
            side => vec![-side * self.long, side * self.long],
        }
    }
}

/// Old airplanes are covered with cloth, others with plates.
fn kit_of(plane: &Airplane, fine: bool) -> Kit {
    Kit::new(fine).coated(match plane.kind {
        AirplaneKind::Biplane => Skin::Fabric,
        _ => Skin::Panel,
    })
}

fn paint_of(plane: &Airplane) -> Paint {
    Paint {
        color: plane.color,
        accent: plane.accent,
        stripes: plane.stripes,
    }
}

pub fn moving_kit(plane: &Airplane, plan: &Plan, part: &Moving, fine: bool) -> Kit {
    let mut kit = kit_of(plane, fine);
    let wing = match part.kind {
        MovingKind::Elevator => &plan.tail,
        MovingKind::Rudder => &plan.fin,
        _ => &plan.wings[part.wing],
    };
    let stands = part.kind == MovingKind::Rudder;
    let paint = paint_of(plane);
    moving(&mut kit, plan, wing, part.part, &paint, [stands, part.left]);
    kit
}

pub fn body(plane: &Airplane, plan: &Plan, fine: bool) -> Kit {
    let mut kit = kit_of(plane, fine);
    let paint = paint_of(plane);
    fuselage(&mut kit, plane, plan, &paint);
    for one in &plan.wings {
        for left in [true, false] {
            wing(&mut kit, plan, one, &paint, false, left);
        }
    }
    for left in [true, false] {
        wing(&mut kit, plan, &plan.tail, &paint, false, left);
    }
    for side in plan.fin_sides() {
        // The whole fin moves along with its plan.
        let mut one = kit_of(plane, fine);
        wing(&mut one, plan, &plan.fin, &paint, true, false);
        for (mesh, more) in kit.meshes.iter_mut().zip(one.meshes) {
            let first = mesh.vertices.len() as u32;
            mesh.vertices
                .extend(more.vertices.into_iter().map(|mut vertex| {
                    vertex.position[0] += side;
                    vertex
                }));
            mesh.indices
                .extend(more.indices.iter().map(|index| index + first));
        }
    }
    match plan.windows {
        Windows::Bubble(place) => bubble(&mut kit, plan, place, &paint),
        Windows::Open(place) => cockpit(&mut kit, plan, place, &paint),
        Windows::Cabin(_) => {}
    }
    match plane.kind {
        AirplaneKind::Trainer => trainer(&mut kit, plan, &paint),
        AirplaneKind::Stunt => stunt(&mut kit, plan),
        AirplaneKind::Biplane => biplane(&mut kit, plan, &paint),
        AirplaneKind::Jet => jet(&mut kit, plan, &paint),
    }
    lights(&mut kit, plan);
    kit
}

fn fuselage(kit: &mut Kit, plane: &Airplane, plan: &Plan, paint: &Paint) {
    let end = plan.body[plan.body.len() - 1].0;
    let columns = kit.many(28, 10);
    let mut rows: Vec<f32> = match kit.fine {
        true => steps(0.0, end, 40),
        false => plan.body.iter().map(|(at, _)| *at).collect(),
    };
    rows.extend(plan.body.iter().map(|(at, _)| *at));
    // Rows where windows begin and end, with the bars between them.
    const BAR: f32 = 0.006;
    let bars: Vec<f32> = match plan.windows {
        Windows::Cabin(at) => at.into(),
        Windows::Open(at) => at.into(),
        Windows::Bubble(_) => Vec::new(),
    };
    let is_cabin = matches!(plan.windows, Windows::Cabin(_));
    for bar in &bars {
        rows.retain(|row| (row - bar).abs() > BAR * 1.5);
        match is_cabin {
            true => rows.extend([bar - BAR, bar + BAR]),
            false => rows.push(*bar),
        }
    }
    // The cowling ends here.
    let nose = match plane.kind {
        AirplaneKind::Biplane => 0.14,
        AirplaneKind::Jet => 0.08,
        _ => 0.09,
    };
    rows.push(nose);
    rows.sort_by(f32::total_cmp);
    rows.dedup_by(|a, b| (*a - *b).abs() < 0.003);
    let turn = |column: usize| column as f32 / columns as f32 * TAU;
    // Counted from the top to either side.
    let from_top = |column: usize| column.min(columns - 1 - column);
    let share = |column: usize| (from_top(column) as f32 + 0.5) / columns as f32;
    let look = |row: usize, column: usize| -> Option<Look> {
        let at = (rows[row] + rows[row + 1]) * 0.5;
        let side = share(column);
        match plan.windows {
            Windows::Cabin([shield, front, post, back, rear]) => {
                let is_bar = bars.iter().any(|bar| (at - bar).abs() < BAR);
                let in_shield = at > shield && at < front && side < 0.22;
                let in_side = at > front && at < back && (0.10..0.215).contains(&side);
                let in_rear = at > back && at < rear && side < 0.17;
                let _ = post;
                if !is_bar && (in_shield || in_side || in_rear) {
                    return Some((Skin::Glass, Vec3::splat(0.05)));
                }
            }
            Windows::Open([from, to]) if at > from && at < to && side < 0.125 => return None,
            _ => {}
        }
        let marked = match paint.stripes {
            _ if at < nose => plane.kind != AirplaneKind::Jet || side < 0.25,
            Stripes::None => false,
            Stripes::One => (0.215..0.29).contains(&side),
            Stripes::Two => side > 0.29,
        };
        let color = if marked { paint.accent } else { paint.color };
        // The nose of a jet does not mirror, or its pilot would be blinded.
        if plane.kind == AirplaneKind::Jet && at < nose {
            return Some(matte(0.05));
        }
        // Around the engine is metal, also where the rest is cloth.
        if at < nose {
            return Some((Skin::Panel, color));
        }
        Some((Skin::Paint, color))
    };
    let middle = Vec3::new(0.0, plan.axis, plan.z(end * 0.5));
    kit.sheet(
        rows.len() - 1,
        columns,
        middle,
        |row, column| plan.skin(rows[row], turn(column)),
        look,
    );
    for (at, out) in [(0.0, Vec3::NEG_Z), (end, Vec3::Z)] {
        let center = Vec3::new(0.0, plan.axis, plan.z(at));
        let cover = match (plane.kind, at > 0.0) {
            (AirplaneKind::Jet, true) => continue,
            (AirplaneKind::Biplane, false) => matte(0.03),
            _ => (Skin::Paint, paint.accent),
        };
        kit.sheet(
            1,
            columns,
            center - out,
            |ring, column| {
                if ring == 0 {
                    plan.skin(at, turn(column))
                } else {
                    center
                }
            },
            |_, _| Some(cover),
        );
    }
}

/// A canopy of glass with a frame.
fn bubble(kit: &mut Kit, plan: &Plan, [from, to, high]: [f32; 3], paint: &Paint) {
    let (rows, columns) = (kit.many(20, 6), kit.many(16, 6));
    let [_, up, ..] = plan.section((from + to) * 0.5);
    let base = plan.axis + up * 0.62;
    let place = |row: usize, column: usize| {
        let along = row as f32 / rows as f32;
        // Steep in front, and long behind.
        let bend = along.powf(0.72);
        let tall = (bend * PI).sin().max(0.0).powf(0.62);
        let at = from + (to - from) * along;
        let [wide, up, ..] = plan.section(at);
        let turn = (column as f32 / columns as f32 - 0.5) * PI;
        let top = plan.axis + up * 0.98 - base + high * plan.long * tall;
        Vec3::new(
            turn.sin() * wide * (0.35 + 0.5 * tall),
            base + top * turn.cos().max(0.0).powf(0.8),
            plan.z(at),
        )
    };
    let frame = rows * 3 / 10;
    let inside = Vec3::new(0.0, base, plan.z((from + to) * 0.5));
    kit.sheet(rows, columns, inside, place, |row, column| {
        let is_frame = kit_frame(rows, row, frame) || column == 0 || column == columns - 1;
        Some(match is_frame {
            true => (Skin::Paint, paint.accent * 0.6),
            false => (Skin::Glass, Vec3::new(0.05, 0.07, 0.09)),
        })
    });
}

fn kit_frame(rows: usize, row: usize, frame: usize) -> bool {
    rows > 10 && row == frame
}

/// An open cockpit: a hole with a seat, a soft rim and a small windshield.
fn cockpit(kit: &mut Kit, plan: &Plan, [from, to]: [f32; 2], paint: &Paint) {
    let columns = kit.many(28, 10);
    // The hole is what the fuselage leaves out: this many columns to each side.
    let open = (0..columns / 2)
        .filter(|column| (*column as f32 + 0.5) / (columns as f32) < 0.125)
        .count();
    let edge = open as f32 / columns as f32 * TAU;
    let floor = plan.axis - plan.long * 0.05;
    let mut rim = Vec::new();
    let around = open * 2;
    for column in 0..=around {
        rim.push(plan.skin(from, -edge + edge * column as f32 / open as f32));
    }
    let long = kit.many(6, 2);
    for step in 1..long {
        rim.push(plan.skin(from + (to - from) * step as f32 / long as f32, edge));
    }
    for column in 0..=around {
        rim.push(plan.skin(to, edge - edge * column as f32 / open as f32));
    }
    for step in 1..long {
        rim.push(plan.skin(to + (from - to) * step as f32 / long as f32, -edge));
    }
    rim.push(rim[0]);
    let middle = rim.iter().copied().sum::<Vec3>() / rim.len() as f32;
    let dark = matte(0.035);
    for pair in rim.windows(2) {
        let corners = [pair[0], pair[1]];
        let center = (corners[0] + corners[1]) * 0.5;
        // It faces the pilot.
        let behind = center + (center - middle).with_y(0.0);
        let place = |row: usize, column: usize| {
            let top = corners[column];
            if row == 0 {
                top
            } else {
                top.with_y(floor)
            }
        };
        kit.sheet(
            1,
            1,
            behind.with_y((center.y + floor) * 0.5),
            place,
            |_, _| Some(dark),
        );
    }
    let count = rim.len() - 1;
    let below = middle.with_y(floor - 1.0);
    let place = |ring: usize, column: usize| match ring {
        0 => rim[column].with_y(floor),
        _ => middle.with_y(floor),
    };
    kit.sheet(1, count, below, place, |_, _| Some(dark));
    let soft = (Skin::Leather, Vec3::new(0.13, 0.058, 0.026));
    let line: Vec<(Vec3, f32)> = rim.iter().map(|at| (*at, plan.long * 0.0055)).collect();
    kit.tube(&line, 8, soft);
    // The seat, and the panel with the instruments.
    let seat = plan.z(to) - plan.long * 0.018;
    kit.block(
        Vec3::new(0.0, plan.axis + plan.long * 0.012, seat),
        Vec3::new(0.085, 0.105, 0.016) * plan.long,
        Quat::from_rotation_x(-0.15),
        (Skin::Quilt, soft.1),
    );
    let panel = plan.z(from) + plan.long * 0.008;
    kit.block(
        Vec3::new(0.0, plan.axis + plan.long * 0.035, panel),
        Vec3::new(0.095, 0.05, 0.008) * plan.long,
        Quat::IDENTITY,
        (Skin::Veneer, Vec3::new(0.19, 0.083, 0.036)),
    );
    for side in [-1.0, 0.0, 1.0] {
        let at = Vec3::new(
            side * plan.long * 0.027,
            plan.axis + plan.long * 0.038,
            panel + plan.long * 0.0045,
        );
        kit.plate(
            at,
            Vec3::Z,
            plan.long * 0.010,
            14,
            (Skin::Dial, Vec3::splat(0.8)),
        );
    }
    // A bent windshield.
    let (rows, columns) = (kit.many(4, 1), kit.many(10, 4));
    let foot = plan.skin(from, 0.0).y - plan.long * 0.012;
    let front = plan.z(from) - plan.long * 0.004;
    for (side, lift) in [(1.0, 0.0), (-1.0, 0.0012)] {
        let place = |row: usize, column: usize| {
            let up = row as f32 / rows as f32;
            let turn = (column as f32 / columns as f32 - 0.5) * 2.4;
            let wide = plan.long * (0.05 - 0.012 * up);
            Vec3::new(
                turn.sin() * wide,
                foot + up * plan.long * 0.055,
                front - turn.cos() * wide * 0.7 + up * plan.long * (0.022 + lift) + lift,
            )
        };
        let inside = Vec3::new(0.0, foot, front + side * plan.long);
        kit.sheet(rows, columns, inside, place, |_, _| {
            Some((Skin::Glass, Vec3::new(0.10, 0.13, 0.15)))
        });
    }
    // A padded head rest that goes over into the back.
    let (back, long) = (plan.skin(to, 0.0), plan.long);
    kit.ball(
        back + Vec3::new(0.0, -0.004, 0.05) * long,
        Vec3::new(0.024, 0.024, 0.07) * long,
        (Skin::Paint, paint.color),
    );
}

/// A strut with the outline of a drop, so that the wind goes around it.
fn strut(kit: &mut Kit, from: Vec3, to: Vec3, deep: f32, look: Look) {
    let columns = kit.many(10, 4);
    let side = (to - from).cross(Vec3::Z).normalize_or(Vec3::X);
    let place = |row: usize, column: usize| {
        let turn = column as f32 / columns as f32 * TAU;
        let middle = if row == 0 { from } else { to };
        middle + Vec3::Z * turn.cos() * deep * 0.5 + side * turn.sin() * deep * 0.17
    };
    kit.upright(1, columns, (from + to) * 0.5, place, |_, _| Some(look));
}

fn trainer(kit: &mut Kit, plan: &Plan, paint: &Paint) {
    let long = plan.long;
    let wing = plan.wings[0];
    let look = (Skin::Paint, paint.color);
    for side in [-1.0, 1.0] {
        let low = Vec3::new(side * long * 0.07, plan.axis - long * 0.05, plan.z(0.40));
        let rib = wing.rib(plan, 0.48, false);
        let mut high = rib.at(0.40, 0.0);
        high.x *= side;
        strut(kit, low, high, long * 0.022, look);
        // Exhaust pipes below the nose.
        let pipe = Vec3::new(side * long * 0.03, plan.axis - long * 0.06, plan.z(0.10));
        let end = pipe + Vec3::new(side * 0.01, -0.03, 0.02) * long;
        kit.tube(&[(pipe, long * 0.006), (end, long * 0.006)], 10, iron());
    }
    inlets(kit, plan);
    // A step, a door line and an antenna.
    let top = plan.skin(0.55, 0.0);
    let end = top + Vec3::new(0.0, 0.05, 0.03) * long;
    kit.tube(&[(top, 0.008), (end, 0.004)], 6, matte(0.05));
}

/// Two openings beside the propeller, which cool the engine.
fn inlets(kit: &mut Kit, plan: &Plan) {
    let long = plan.long;
    for side in [-1.0, 1.0] {
        let at = Vec3::new(side * long * 0.031, plan.axis + long * 0.004, plan.z(0.006));
        kit.ball(at, Vec3::new(0.015, 0.011, 0.008) * long, matte(0.015));
    }
}

fn stunt(kit: &mut Kit, plan: &Plan) {
    let long = plan.long;
    inlets(kit, plan);
    for side in [-1.0, 1.0] {
        for pipe in 0..3 {
            let at = 0.085 + pipe as f32 * 0.022;
            let foot = plan.skin(at, side * 1.45);
            let end = foot + Vec3::new(side * 0.012, -0.004, 0.018) * long;
            kit.tube(&[(foot, long * 0.0055), (end, long * 0.005)], 8, iron());
        }
    }
}

fn iron() -> Look {
    (Skin::Cast, Vec3::new(0.18, 0.155, 0.14))
}

fn steel() -> Look {
    (Skin::Metal, Vec3::splat(0.55))
}

fn biplane(kit: &mut Kit, plan: &Plan, paint: &Paint) {
    let long = plan.long;
    let [top, low] = [plan.wings[0], plan.wings[1]];
    let wood = (Skin::Veneer, paint.accent);
    let place = |wing: &Wing, part: f32, along: f32, side: f32| {
        let at = wing.rib(plan, part, false).at(along, 0.0);
        at.with_x(at.x * side)
    };
    for side in [-1.0, 1.0] {
        // Between the wings, and from the body to the upper one.
        for along in [0.14, 0.66] {
            let (foot, head) = (
                place(&low, 0.72, along, side),
                place(&top, 0.67, along, side),
            );
            strut(kit, foot, head, long * 0.017, wood);
            let foot = plan.skin(0.215 + along * 0.17, side * 0.75);
            strut(
                kit,
                foot,
                place(&top, 0.13, along, side),
                long * 0.013,
                wood,
            );
        }
        // Wires that hold it all together.
        let wire = long * if kit.fine { 0.0011 } else { 0.0016 };
        for along in [0.2, 0.6] {
            for (from, to) in [
                (
                    place(&low, 0.10, along, side),
                    place(&top, 0.66, along, side),
                ),
                (
                    place(&low, 0.71, along, side),
                    place(&top, 0.13, along, side),
                ),
            ] {
                kit.tube(&[(from, wire), (to, wire)], 5, steel());
            }
        }
        let foot = plan.skin(0.93, side * 0.35);
        let head = plan.tail.rib(plan, 0.55, false).at(0.35, 0.0);
        kit.tube(
            &[(foot, wire), (head.with_x(head.x * side), wire)],
            5,
            steel(),
        );
    }
    // The cylinders of its engine, in a star.
    let count = kit.many(9, 7);
    for cylinder in 0..count {
        let turn = cylinder as f32 / count as f32 * TAU;
        let out = Vec3::new(turn.sin(), turn.cos(), 0.0);
        let middle = Vec3::new(0.0, plan.axis, plan.z(0.0) - long * 0.004);
        let fins = kit.many(7, 2);
        let line: Vec<(f32, f32)> = (0..=fins * 2)
            .map(|step| {
                let up = long * (0.018 + 0.040 * step as f32 / (fins * 2) as f32);
                (up, long * if step % 2 == 0 { 0.0085 } else { 0.0115 })
            })
            .collect();
        kit.turned(middle, out, &line, kit.many(10, 5), |_| iron());
    }
    let hub = Vec3::new(0.0, plan.axis, plan.z(0.0) + long * 0.002);
    let line = [
        (0.0, long * 0.024),
        (long * 0.012, long * 0.022),
        (long * 0.018, long * 0.010),
    ];
    kit.turned(hub, Vec3::NEG_Z, &line, kit.many(16, 7), |_| steel());
    for side in [-1.0, 1.0] {
        let pipe = plan.skin(0.13, side * 2.4);
        let end = pipe + Vec3::new(side * 0.004, -0.014, 0.05) * long;
        kit.tube(&[(pipe, long * 0.008), (end, long * 0.008)], 10, iron());
    }
}

fn jet(kit: &mut Kit, plan: &Plan, paint: &Paint) {
    let long = plan.long;
    // The air goes in at both sides, and the boxes go over into the wings.
    for side in [-1.0, 1.0] {
        let rows = kit.many(10, 4);
        let columns = kit.many(16, 8);
        let place = |row: usize, column: usize| {
            let along = row as f32 / rows as f32;
            let at = 0.32 + 0.42 * along;
            let turn = column as f32 / columns as f32 * TAU;
            let slim = 1.0 - smooth(along);
            let bend = |value: f32| value.signum() * value.abs().powf(0.55);
            let middle = plan.section(at)[0] * 0.92 + long * 0.012 * slim;
            // The upper lip is further ahead.
            let lip = if row == 0 { turn.cos() * 0.012 } else { 0.0 };
            Vec3::new(
                side * (middle + bend(turn.sin()) * long * (0.004 + 0.020 * slim)),
                plan.axis + long * 0.002 + bend(turn.cos()) * long * (0.014 + 0.022 * slim),
                plan.z(at - lip),
            )
        };
        let inside = Vec3::new(side * long * 0.06, plan.axis, plan.z(0.5));
        kit.sheet(rows, columns, inside, place, |_, _| {
            Some((Skin::Paint, paint.color))
        });
        let center = (0..columns).map(|column| place(0, column)).sum::<Vec3>() / columns as f32;
        let mouth = |ring: usize, column: usize| match ring {
            0 => place(0, column),
            1 => center + (place(0, column) - center) * 0.86,
            _ => center + Vec3::Z * long * 0.05,
        };
        kit.sheet(2, columns, center + Vec3::Z * long, mouth, |ring, _| {
            Some(if ring == 0 {
                (Skin::Paint, paint.accent)
            } else {
                matte(0.012)
            })
        });
    }
    // The nozzle: petals of dark metal, and a glow inside.
    let back = Vec3::new(0.0, plan.axis, plan.z(0.95));
    let line = [
        (0.0, long * 0.0385),
        (long * 0.030, long * 0.036),
        (long * 0.055, long * 0.030),
        (long * 0.053, long * 0.026),
        (long * 0.0, long * 0.024),
    ];
    kit.turned(back, Vec3::Z, &line[..3], kit.many(24, 10), |_| iron());
    let sides = kit.many(24, 10);
    let ring = |row: usize, column: usize| {
        let (along, radius) = line[row + 2];
        let turn = column as f32 / sides as f32 * TAU;
        back + Vec3::new(turn.cos() * radius, turn.sin() * radius, along)
    };
    // Seen from behind, looking in.
    kit.sheet(1, sides, back - Vec3::Z * long, ring, |_, _| Some(iron()));
    let deep = |row: usize, column: usize| {
        let turn = column as f32 / sides as f32 * TAU;
        let (along, radius) = [(0.053, 0.026), (0.012, 0.016), (0.012, 0.0)][row];
        back + Vec3::new(turn.cos() * radius, turn.sin() * radius, along) * long
    };
    kit.sheet(2, sides, back - Vec3::Z * long, deep, |row, _| {
        Some(match row {
            0 => matte(0.03),
            _ => (Skin::Candle, Vec3::new(1.0, 0.55, 0.25)),
        })
    });
    // A thin probe at the nose.
    let tip = Vec3::new(0.0, plan.axis, plan.z(0.01));
    let end = tip - Vec3::Z * long * 0.035;
    kit.tube(&[(tip, long * 0.0022), (end, long * 0.001)], 6, steel());
}

fn smooth(part: f32) -> f32 {
    let part = part.clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// Red on the left, green on the right and white at the tail, as on every plane.
fn lights(kit: &mut Kit, plan: &Plan) {
    let size = Vec3::new(0.7, 0.6, 1.2) * plan.long * 0.0065;
    let tip = plan.wings[0].rib(plan, 0.985, false);
    let at = tip.at(0.30, 0.0);
    kit.ball(at.with_x(-at.x), size, (Skin::RearLamp, Vec3::ONE));
    kit.ball(at, size, (Skin::Candle, Vec3::new(0.05, 1.0, 0.25)));
}

/// The propeller around its middle. It looks to negative Z.
pub fn propeller(plane: &Airplane, plan: &Plan, fine: bool) -> Kit {
    let mut kit = Kit::new(fine);
    let Some((radius, blades)) = plan.propeller else {
        return kit;
    };
    let long = plan.long;
    let hub = long
        * if plane.kind == AirplaneKind::Biplane {
            0.017
        } else {
            0.030
        };
    let is_wood = plane.kind == AirplaneKind::Biplane;
    let cover = if is_wood { Skin::Veneer } else { Skin::Paint };
    let paint = (cover, plane.accent);
    let round: Vec<(f32, f32)> = (0..=kit.many(8, 3))
        .map(|step| {
            let turn = step as f32 / kit.many(8, 3) as f32 * FRAC_PI_2;
            (turn.sin() * hub * 1.7 - hub * 0.3, turn.cos() * hub)
        })
        .collect();
    let sides = kit.many(20, 8);
    kit.turned(Vec3::ZERO, Vec3::NEG_Z, &round, sides, |_| paint);
    for blade in 0..blades {
        let turn = Quat::from_rotation_z(blade as f32 / blades as f32 * TAU);
        let (rows, columns) = (kit.many(14, 5), kit.many(10, 4));
        let place = |row: usize, column: usize| {
            let along = row as f32 / rows as f32;
            let out = hub * 0.5 + (radius - hub * 0.5) * along;
            // Widest at two thirds, with a round tip.
            let tip = (1.0 - ((along - 0.86) / 0.14).max(0.0).powi(2))
                .max(0.0)
                .sqrt();
            let wide = radius * (0.045 + 0.075 * (along * 2.3).sin().max(0.0)) * tip.max(0.05);
            let thick = radius * (0.030 - 0.022 * along) * tip.max(0.2);
            // Steeper at the hub, where it moves slower.
            let twist = Quat::from_rotation_y(0.95 - 0.68 * along);
            let around = column as f32 / columns as f32 * TAU;
            let flat = Vec3::new(around.cos() * wide, 0.0, around.sin() * thick);
            turn * (twist * flat + Vec3::Y * out)
        };
        let inside = turn * Vec3::Y * radius * 0.5;
        kit.upright(rows, columns, inside, place, |row, _| {
            let is_tip = row as f32 / rows as f32 > 0.88;
            Some(match (is_tip, is_wood) {
                (true, _) => (cover, Vec3::new(0.85, 0.55, 0.05)),
                (_, true) => (Skin::Veneer, Vec3::new(0.27, 0.107, 0.034)),
                _ => matte(0.035),
            })
        });
    }
    kit
}

/// What a quick propeller looks like.
pub fn blur(plan: &Plan, fine: bool) -> Kit {
    let mut kit = Kit::new(fine);
    if let Some((radius, _)) = plan.propeller {
        let look = (Skin::Blur, Vec3::splat(0.75));
        let sides = 40;
        let place = |ring: usize, column: usize| {
            let turn = column as f32 / sides as f32 * TAU;
            let out = radius * [0.12, 0.6, 0.98][ring];
            Vec3::new(turn.cos() * out, turn.sin() * out, 0.0)
        };
        kit.sheet(2, sides, Vec3::Z, place, |_, _| Some(look));
    }
    kit
}

/// What holds a wheel, around the place where it folds in. Gives nothing where
/// the wheel is at the end of the body.
pub fn leg(plane: &Airplane, plan: &Plan, index: usize, fine: bool) -> Kit {
    let mut kit = Kit::new(fine).coated(Skin::Panel);
    let long = plan.long;
    let wheel = plan.wheels()[index];
    let hinge = leg_hinge(plan, index);
    let to = wheel - hinge;
    let radius = if index == 2 {
        plan.small_radius
    } else {
        plan.radius
    };
    let paint = (Skin::Paint, plane.color);
    if index == 2 && plan.tail_wheel {
        let line = [
            (Vec3::ZERO, long * 0.006),
            (to + Vec3::Y * radius, long * 0.004),
        ];
        kit.tube(&line, 8, iron());
        fork(&mut kit, to, radius, radius * 0.45);
        return kit;
    }
    if index < 2 && !plan.folds {
        // One bent blade from the body, and a cover over the wheel.
        let side = to.x.signum();
        let axle = to - Vec3::X * side * radius * 0.40;
        strut(&mut kit, Vec3::ZERO, axle, long * 0.026, paint);
        spat(&mut kit, to, radius, (Skin::Paint, plane.accent));
        return kit;
    }
    let knee = to + Vec3::Y * radius * 1.25;
    let line = [
        (Vec3::ZERO, long * 0.009),
        (knee.lerp(Vec3::ZERO, 0.35), long * 0.009),
    ];
    kit.tube(&line, 10, (Skin::Paint, Vec3::splat(0.75)));
    let line = [
        (knee.lerp(Vec3::ZERO, 0.35), long * 0.006),
        (knee, long * 0.006),
    ];
    kit.tube(&line, 10, steel());
    fork(&mut kit, to, radius, radius * 0.36);
    if index == 2 && !plan.folds {
        spat(&mut kit, to, radius, (Skin::Paint, plane.accent));
    }
    kit
}

/// Holds a wheel from both sides.
fn fork(kit: &mut Kit, wheel: Vec3, radius: f32, half: f32) {
    let top = wheel + Vec3::Y * radius * 1.25;
    let thin = radius * 0.11;
    let across = Vec3::X * (half + thin);
    let line = [(top - across, thin), (top + across, thin)];
    kit.tube(&line, 8, steel());
    for side in [-1.0, 1.0] {
        let line = [(top + across * side, thin), (wheel + across * side, thin)];
        kit.tube(&line, 8, steel());
    }
}

/// A cover like a drop around the upper part of a wheel.
fn spat(kit: &mut Kit, wheel: Vec3, radius: f32, look: Look) {
    let (rows, columns) = (kit.many(16, 6), kit.many(14, 6));
    let place = |row: usize, column: usize| {
        let along = row as f32 / rows as f32;
        let fat = (along * PI).sin().max(0.0).powf(0.55) * (1.0 - 0.45 * along);
        let turn = column as f32 / columns as f32 * TAU;
        let high = turn.cos() * radius * 1.35 * fat;
        Vec3::new(
            wheel.x + turn.sin() * radius * 0.66 * fat,
            // Open below, where the wheel looks out.
            (wheel.y + radius * 0.22 + high).max(wheel.y - radius * 0.52),
            wheel.z + (along * 3.7 - 1.45) * radius,
        )
    };
    let inside = wheel + Vec3::new(0.0, 0.2, 0.2) * radius;
    kit.sheet(rows, columns, inside, place, |_, _| Some(look));
}

/// Where a leg begins.
pub fn leg_hinge(plan: &Plan, index: usize) -> Vec3 {
    let wheel = plan.wheels()[index];
    let long = plan.long;
    if index == 2 {
        let at = plan.small;
        let [_, _, down, _] = plan.section(at);
        return Vec3::new(0.0, plan.axis - down * 0.8, wheel.z);
    }
    let side = wheel.x.signum();
    match plan.folds {
        // Out of the wing, or of the body of a jet.
        true if plan.propeller.is_some() => {
            let wing = plan.wings[0];
            let rib = wing.rib(plan, wheel.x.abs() / wing.span, false);
            Vec3::new(wheel.x, rib.front.y, wheel.z)
        }
        true => Vec3::new(side * long * 0.045, plan.axis - long * 0.03, wheel.z),
        false => Vec3::new(
            side * long * 0.05,
            plan.axis - long * 0.066,
            wheel.z - long * 0.03,
        ),
    }
}

/// A wheel around its middle, which rolls around X.
pub fn wheel(plan: &Plan, small: bool, fine: bool) -> Kit {
    let mut kit = Kit::new(fine);
    let radius = if small {
        plan.small_radius
    } else {
        plan.radius
    };
    let half = radius * 0.32;
    let sides = kit.many(24, 10);
    let tire = [
        (-half * 0.8, radius * 0.56),
        (-half, radius * 0.76),
        (-half * 0.72, radius * 0.95),
        (0.0, radius),
        (half * 0.72, radius * 0.95),
        (half, radius * 0.76),
        (half * 0.8, radius * 0.56),
    ];
    kit.turned(Vec3::ZERO, Vec3::X, &tire, sides, |row| match row {
        2 | 3 => (Skin::Tread, Vec3::splat(0.030)),
        _ => (Skin::SideWall, Vec3::splat(0.030)),
    });
    let rim = [
        (-half * 0.75, 0.0),
        (-half * 0.95, radius * 0.18),
        (-half * 0.55, radius * 0.30),
        (-half * 0.78, radius * 0.58),
        (half * 0.78, radius * 0.58),
        (half * 0.55, radius * 0.30),
        (half * 0.95, radius * 0.18),
        (half * 0.75, 0.0),
    ];
    let metal = (Skin::Brushed, Vec3::splat(0.62));
    kit.turned(Vec3::ZERO, Vec3::X, &rim, sides, |_| metal);
    // Bolts, so that one sees it roll.
    if kit.fine {
        for bolt in 0..5 {
            let turn = bolt as f32 / 5.0 * TAU;
            for side in [-1.0, 1.0] {
                let at = Vec3::new(
                    side * half * 0.70,
                    turn.cos() * radius * 0.42,
                    turn.sin() * radius * 0.42,
                );
                kit.ball(at, Vec3::splat(radius * 0.05), iron());
            }
        }
    }
    kit
}

/// Boxes that stop what runs into it: size and middle. The first is the body
/// around the place where the weight rests, then come the tail and the wings.
pub fn solid(plane: &Airplane) -> Vec<(Vec3, Vec3)> {
    let plan = Plan::of(plane);
    let long = plan.long;
    let boxed = |from: f32, to: f32| {
        let [wide, up, down, _] = plan.section((from + to) * 0.5);
        (
            Vec3::new(wide * 1.8, up + down, long * (to - from)),
            Vec3::new(
                0.0,
                plan.axis + (up - down) * 0.5,
                plan.z((from + to) * 0.5),
            ),
        )
    };
    let half = plan.rest.min(0.98 - plan.rest) - 0.01;
    let ends = plan.rest + half;
    let mut all = vec![boxed(plan.rest - half, ends)];
    if ends < 0.9 {
        all.push(boxed(ends, 0.97));
    }
    for wing in &plan.wings {
        let rib = wing.rib(&plan, 0.4, false);
        all.push((
            Vec3::new(plane.span * 0.94, long * 0.025, rib.chord),
            Vec3::new(0.0, rib.front.y, rib.front.z + rib.chord * 0.5),
        ));
    }
    all
}
