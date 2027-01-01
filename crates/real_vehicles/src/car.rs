//! Cars. The body is one skin pulled over cross sections from front to back,
//! with round openings for the wheels, and the cabin is a second one over
//! outlines from the belt to the roof. Windows, lamps and doors are faces of
//! these skins with another cover, so nothing sticks out or gapes.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use real_engine::prelude::*;

use crate::shape::{curve, matte, steps, Dust, Kit, Look, Skin};
use crate::{Car, CarKind, Stripes};
use real_engine::dice::Dice;

/// Where things are, in meters. Z runs from the front, which is negative, to
/// the back.
pub struct Plan {
    pub half: f32,
    pub front: f32,
    pub back: f32,
    /// How high the lower edge of the body is.
    pub floor: f32,
    pub radius: f32,
    pub tire: f32,
    /// Where the front and the back wheels are.
    pub axles: [f32; 2],
    /// From the middle of the car to the middle of a wheel.
    pub track: f32,
    /// How high the body is, from front to back.
    top: Vec<(f32, f32)>,
    /// How wide it is from the middle, from front to back.
    side: Vec<(f32, f32)>,
    /// The middle of the front and the back are this round.
    round: f32,
    pub cabin: Option<Cabin>,
    /// An opening in the top: from, to, half as wide, and how low it reaches.
    hole: Option<[f32; 4]>,
    arches: bool,
}

pub struct Cabin {
    /// The front and the back of it at the belt.
    belt: [f32; 2],
    roof: [f32; 2],
    height: f32,
    wide: [f32; 2],
    /// Where the glass of the sides ends and where it is divided.
    glass: [f32; 2],
    posts: Vec<f32>,
    /// Closed behind the first post, for loads.
    closed: bool,
}

impl Plan {
    pub fn of(car: &Car) -> Self {
        let (l, w, h) = (car.length, car.width, car.height);
        let half = w * 0.5;
        let (front, back) = (-l * 0.5, l * 0.5);
        let z = |part: f32| front + l * part;
        let usual_radius = match car.kind {
            CarKind::Kart => h * 0.20,
            CarKind::Small => h * 0.215,
            CarKind::Sports => h * 0.275,
            CarKind::OffRoad => h * 0.235,
            CarKind::Pickup => h * 0.225,
            CarKind::Van => h * 0.165,
        };
        let radius = usual_radius * car.wheels;
        let tire = match car.kind {
            CarKind::Kart => w * 0.17,
            CarKind::Sports => w * 0.155,
            CarKind::OffRoad => w * 0.165,
            _ => w * 0.125,
        };
        let points = |all: &[(f32, f32)], size: f32| -> Vec<(f32, f32)> {
            all.iter()
                .map(|(at, value)| (z(*at), value * size))
                .collect()
        };
        let cabin = |belt: [f32; 2], roof: [f32; 2], wide: [f32; 2], glass: [f32; 2]| Cabin {
            belt: belt.map(z),
            roof: roof.map(z),
            height: h,
            wide: wide.map(|part| half * part),
            glass: glass.map(|part| h * part),
            posts: Vec::new(),
            closed: false,
        };
        let mut plan = Self {
            half,
            front,
            back,
            floor: radius * 0.72,
            radius,
            tire,
            axles: [z(0.19), z(0.80)],
            track: half - tire * 0.5 - 0.005,
            top: Vec::new(),
            side: points(
                &[
                    (0.0, 0.84),
                    (0.14, 0.98),
                    (0.5, 1.0),
                    (0.86, 0.98),
                    (1.0, 0.86),
                ],
                half,
            ),
            round: 0.16 * w,
            cabin: None,
            hole: None,
            arches: true,
        };
        match car.kind {
            CarKind::Kart => {
                plan.floor = radius * 0.42;
                plan.axles = [z(0.20), z(0.80)];
                plan.top = points(
                    &[
                        (0.0, 0.25),
                        (0.16, 0.34),
                        (0.34, 0.47),
                        (0.46, 0.45),
                        (0.70, 0.45),
                        (0.86, 0.52),
                        (1.0, 0.44),
                    ],
                    h,
                );
                // Narrow at the wheels and wide between them.
                let slim = 1.0 - (tire * 1.25 + 0.03) / half;
                plan.side = points(
                    &[
                        (0.0, slim * 1.1),
                        (0.08, slim),
                        (0.30, slim),
                        (0.40, 0.92),
                        (0.62, 0.92),
                        (0.70, slim),
                        (1.0, slim),
                    ],
                    half,
                );
                plan.round = 0.10 * w;
                plan.hole = Some([z(0.40), z(0.68), half * 0.42, plan.floor + 0.05]);
                plan.arches = false;
            }
            CarKind::Small => {
                plan.top = points(
                    &[
                        (0.0, 0.46),
                        (0.10, 0.55),
                        (0.27, 0.62),
                        (0.5, 0.64),
                        (0.9, 0.65),
                        (1.0, 0.60),
                    ],
                    h,
                );
                plan.round = 0.2 * w;
                let mut top = cabin([0.24, 0.965], [0.43, 0.86], [0.93, 0.74], [0.66, 0.90]);
                top.posts = vec![z(0.62)];
                plan.cabin = Some(top);
            }
            CarKind::Sports => {
                plan.axles = [z(0.20), z(0.79)];
                plan.floor = radius * 0.5;
                plan.top = points(
                    &[
                        (0.0, 0.42),
                        (0.10, 0.52),
                        (0.20, 0.635),
                        (0.36, 0.64),
                        (0.62, 0.70),
                        (0.80, 0.74),
                        (0.94, 0.73),
                        (1.0, 0.68),
                    ],
                    h,
                );
                plan.side = points(
                    &[
                        (0.0, 0.80),
                        (0.12, 0.97),
                        (0.22, 0.99),
                        (0.45, 0.93),
                        (0.66, 0.96),
                        (0.80, 1.0),
                        (0.93, 0.97),
                        (1.0, 0.86),
                    ],
                    half,
                );
                plan.round = 0.17 * w;
                let mut top = cabin([0.30, 0.88], [0.485, 0.645], [0.86, 0.62], [0.69, 0.93]);
                top.posts = vec![z(0.645)];
                plan.cabin = Some(top);
            }
            CarKind::OffRoad => {
                plan.floor = radius * 1.05;
                plan.axles = [z(0.18), z(0.79)];
                plan.top = points(
                    &[
                        (0.0, 0.55),
                        (0.06, 0.60),
                        (0.28, 0.625),
                        (0.6, 0.63),
                        (1.0, 0.63),
                    ],
                    h,
                );
                plan.side = points(&[(0.0, 0.94), (0.1, 0.98), (0.9, 0.98), (1.0, 0.95)], half);
                plan.round = 0.07 * w;
                let mut top = cabin([0.29, 0.985], [0.365, 0.955], [0.93, 0.82], [0.655, 0.92]);
                top.posts = vec![z(0.545), z(0.745)];
                plan.cabin = Some(top);
            }
            CarKind::Pickup => {
                plan.floor = radius * 0.95;
                plan.axles = [z(0.18), z(0.775)];
                plan.top = points(
                    &[
                        (0.0, 0.50),
                        (0.07, 0.565),
                        (0.26, 0.60),
                        (0.5, 0.61),
                        (1.0, 0.61),
                    ],
                    h,
                );
                plan.side = points(&[(0.0, 0.90), (0.1, 0.98), (0.9, 0.98), (1.0, 0.95)], half);
                plan.round = 0.09 * w;
                let mut top = cabin([0.25, 0.60], [0.365, 0.575], [0.93, 0.77], [0.64, 0.92]);
                top.posts = vec![z(0.455)];
                plan.cabin = Some(top);
                plan.hole = Some([z(0.625), z(0.965), half * 0.80, plan.radius * 1.25]);
            }
            CarKind::Van => {
                plan.axles = [z(0.17), z(0.78)];
                plan.top = points(
                    &[
                        (0.0, 0.36),
                        (0.05, 0.42),
                        (0.13, 0.50),
                        (0.3, 0.52),
                        (1.0, 0.52),
                    ],
                    h,
                );
                plan.side = points(
                    &[(0.0, 0.86), (0.08, 0.98), (0.92, 0.99), (1.0, 0.95)],
                    half,
                );
                plan.round = 0.12 * w;
                let mut top = cabin([0.09, 0.985], [0.22, 0.965], [0.97, 0.87], [0.545, 0.80]);
                top.posts = vec![z(0.42)];
                top.closed = true;
                plan.cabin = Some(top);
            }
        }
        plan
    }

    fn top(&self, z: f32) -> f32 {
        curve(&self.top, z)
    }

    fn side(&self, z: f32) -> f32 {
        curve(&self.side, z)
    }

    fn arch(&self) -> f32 {
        self.radius * 1.14
    }

    /// The lower edge of the body, which goes around the wheels.
    fn low(&self, z: f32) -> f32 {
        let round = self.arch();
        let over = |axle: &f32| {
            let away = (z - axle).abs();
            (away < round).then(|| self.radius + (round * round - away * away).sqrt())
        };
        let arch = self.axles.iter().find_map(over).filter(|_| self.arches);
        arch.map_or(self.floor, |arch| arch.max(self.floor))
    }

    /// Where the side is widest, and how far it is from there to the middle.
    fn side_at(&self, z: f32, y: f32) -> f32 {
        let waist = self.floor + (self.top(z) - self.floor) * 0.55;
        let away = (waist - y) / (waist - self.floor);
        let tuck = if away > 0.0 { 0.085 } else { 0.035 };
        self.side(z) * (1.0 - tuck * away * away)
    }
}

/// What the numbers of a car choose by its seed.
struct Taste {
    lamps_round: bool,
    slats: usize,
    exhausts: bool,
}

/// Everything but the wheels.
pub fn body(car: &Car, plan: &Plan, fine: bool) -> Kit {
    let mut kit = Kit::new(fine);
    kit.dust = Some(Dust {
        low: plan.floor,
        high: plan.floor + (plan.top(0.0) - plan.floor) * 0.55,
    });
    let mut dice = Dice::new(car.seed);
    let taste = Taste {
        lamps_round: match car.kind {
            CarKind::OffRoad => true,
            CarKind::Small => dice.roll() < 0.7,
            CarKind::Sports | CarKind::Van => dice.roll() < 0.3,
            _ => dice.roll() < 0.5,
        },
        slats: 3 + (dice.roll() * 4.0) as usize,
        exhausts: dice.roll() < 0.5,
    };
    shell(&mut kit, car, plan);
    if plan.arches {
        wells(&mut kit, car, plan);
    }
    if let Some(cabin) = &plan.cabin {
        greenhouse(&mut kit, car, plan, cabin);
        mirrors(&mut kit, car, plan, cabin);
    }
    face(&mut kit, car, plan, &taste);
    rear(&mut kit, car, plan, &taste);
    match car.kind {
        CarKind::Kart => kart(&mut kit, car, plan),
        CarKind::OffRoad => off_road(&mut kit, car, plan),
        CarKind::Pickup => roll_bar(&mut kit, plan),
        _ => {}
    }
    if car.spoiler {
        spoiler(&mut kit, car, plan);
    }
    if car.rack {
        rack(&mut kit, plan);
    }
    kit
}

/// How the end of the body is pulled in, from 0 at its tip to 1.
fn pulled(plan: &Plan, z: f32) -> f32 {
    let away = (z - plan.front).min(plan.back - z).max(0.0);
    let part = (away / plan.round).min(1.0);
    (1.0 - (1.0 - part) * (1.0 - part)).sqrt()
}

/// Lines on top of the body, from the shoulder to the middle.
#[derive(Clone, Copy, PartialEq)]
enum Line {
    /// A part of the way from the middle to the shoulder, or to the edge of
    /// the opening if there is one.
    Inner(f32),
    /// The edge of the opening.
    Edge,
    /// A part of the way from that edge to the shoulder.
    Outer(f32),
}

struct Shell<'a> {
    plan: &'a Plan,
    /// How many faces go up the side and around the shoulder.
    sides: usize,
    bends: usize,
    lines: Vec<Line>,
    shoulder: f32,
}

impl Shell<'_> {
    fn half(&self) -> usize {
        self.sides + self.bends + self.lines.len()
    }

    /// One half of a cross section: up the side, around the shoulder, and to
    /// the middle.
    fn place(&self, z: f32, index: usize) -> Vec2 {
        let plan = self.plan;
        let pull = pulled(plan, z);
        let (floor, top) = (plan.low(z), plan.top(z));
        // The ends get lower from above and higher from below.
        let middle = plan.floor + (top - plan.floor) * 0.45;
        let squeeze = |y: f32| middle + (y - middle) * (0.45 + 0.55 * pull);
        let narrow = 0.80 + 0.20 * pull;
        let shoulder = self.shoulder.min((top - floor) * 0.6).max(0.01);
        let edge = top - shoulder;
        if index < self.sides {
            let y = floor + (edge - floor) * index as f32 / self.sides as f32;
            return Vec2::new(plan.side_at(z, y) * narrow, squeeze(y));
        }
        let x = plan.side_at(z, edge);
        if index <= self.sides + self.bends {
            let turn = (index - self.sides) as f32 / self.bends as f32 * FRAC_PI_2;
            let x = x - shoulder * (1.0 - turn.cos());
            return Vec2::new(x * narrow, squeeze(edge + shoulder * turn.sin()));
        }
        let wide = (x - shoulder) * narrow;
        let hole = plan.hole.map_or(wide, |hole| hole[2].min(wide * 0.97));
        let out = match self.lines[index - self.sides - self.bends - 1] {
            Line::Inner(part) => hole * part,
            Line::Edge => hole,
            Line::Outer(part) => hole + (wide - hole) * part,
        };
        let part = out / wide.max(0.01);
        let crown = 0.035 * plan.half * (1.0 - part * part);
        Vec2::new(out, squeeze(top + crown))
    }
}

/// The places along the car where doors begin and end.
fn doors(car: &Car, plan: &Plan) -> Vec<f32> {
    let Some(cabin) = &plan.cabin else {
        return Vec::new();
    };
    let first = cabin.belt[0] + 0.10 * car.length * 0.3;
    let mut doors = vec![first.max(plan.axles[0] + plan.arch() + 0.03)];
    doors.extend(&cabin.posts);
    doors
}

fn shell(kit: &mut Kit, car: &Car, plan: &Plan) {
    let round = plan.arch();
    // More sections where something ends.
    let mut wanted = steps(plan.front, plan.back, kit.many(44, 14));
    for end in [plan.front, plan.back] {
        let inward = -end.signum() * plan.round;
        let count = kit.many(7, 2);
        for part in 1..=count {
            let turn = part as f32 / count as f32 * FRAC_PI_2;
            wanted.push(end + inward * (1.0 - turn.cos()));
        }
    }
    let mut sure = Vec::new();
    if plan.arches {
        for axle in plan.axles {
            let count = kit.many(14, 6);
            for part in 0..=count {
                let turn = part as f32 / count as f32 * PI;
                sure.push(axle - turn.cos() * round * 0.9995);
            }
            sure.extend([axle - round * 1.004, axle + round * 1.004]);
        }
    }
    let seam = 0.007;
    let doors = if kit.fine {
        doors(car, plan)
    } else {
        Vec::new()
    };
    sure.extend(doors.iter().flat_map(|door| [door - seam, door + seam]));
    sure.extend(plan.hole.iter().flat_map(|hole| [hole[0], hole[1]]));
    // What is too close to a line that must be there goes.
    wanted.retain(|z| sure.iter().all(|line| (z - line).abs() > 0.012));
    let mut sections = [wanted, sure].concat();
    sections.sort_by(f32::total_cmp);
    sections.dedup_by(|a, b| (*a - *b).abs() < 1e-4);

    let inner: &[f32] = if kit.fine {
        &[0.88, 0.72, 0.55, 0.42, 0.29, 0.17, 0.08, 0.0]
    } else {
        &[0.88, 0.29, 0.08, 0.0]
    };
    let mut lines: Vec<Line> = inner.iter().map(|part| Line::Inner(*part)).collect();
    if plan.hole.is_some() {
        lines.splice(0..0, [Line::Outer(0.5), Line::Edge]);
    }
    let shell = Shell {
        plan,
        sides: kit.many(9, 3),
        bends: kit.many(6, 2),
        lines,
        shoulder: plan.half
            * if car.kind == CarKind::OffRoad {
                0.09
            } else {
                0.16
            },
    };
    let half = shell.half();
    let place = |row: usize, column: usize| {
        let z = sections[row];
        let (index, sign) = match column <= half {
            true => (column, -1.0),
            false => (2 * half - column, 1.0),
        };
        let at = shell.place(z, index);
        Vec3::new(at.x * sign, at.y, z)
    };
    let hidden = plan.cabin.as_ref().map(|cabin| cabin.belt);
    let on_top = shell.sides + shell.bends;
    let look = |row: usize, column: usize| -> Option<Look> {
        let z = (sections[row] + sections[row + 1]) * 0.5;
        let index = if column < half {
            column
        } else {
            2 * half - 1 - column
        };
        // The line on the inner side of this face.
        let line = index.checked_sub(on_top).map(|line| shell.lines[line]);
        let inner = matches!(line, Some(Line::Inner(_)));
        if let Some(hole) = plan.hole.filter(|_| inner) {
            if z > hole[0] && z < hole[1] {
                return None;
            }
        }
        // Below the cabin nobody sees it.
        if line.is_some() && hidden.is_some_and(|[from, to]| z > from + 0.3 && z < to - 0.3) {
            return Some(matte(0.02));
        }
        let is_seam = doors.iter().any(|door| (z - door).abs() < seam);
        if is_seam && index > 0 && index < on_top {
            return Some(matte(0.012));
        }
        let striped = match (car.stripes, line) {
            (Stripes::One, Some(Line::Inner(part))) => part < 0.28,
            (Stripes::Two, Some(Line::Inner(part))) => (0.07..0.28).contains(&part),
            _ => false,
        };
        if striped {
            return Some((Skin::Paint, car.accent));
        }
        // A darker sill, as cars have it.
        if index == 0 && plan.arches {
            return Some(matte(0.035));
        }
        Some((Skin::Paint, car.color))
    };
    let inside = Vec3::new(0.0, plan.floor * 1.5, 0.0);
    kit.sheet(sections.len() - 1, 2 * half, inside, place, look);

    // Front and back.
    for (z, row) in [(plan.front, 0), (plan.back, sections.len() - 1)] {
        let outline: Vec<Vec3> = (0..=2 * half).map(|column| place(row, column)).collect();
        let low = outline[0].y;
        let cap = |row: usize, column: usize| {
            let from = outline[column];
            from.lerp(from.with_y(low), row as f32 / 3.0)
        };
        let inside = Vec3::new(0.0, low, z * 0.5);
        kit.sheet(3, 2 * half, inside, cap, |_, _| {
            Some((Skin::Paint, car.color))
        });
    }

    // Below.
    let wide = plan.half * 0.62;
    let (from, to) = (plan.front + plan.round * 0.4, plan.back - plan.round * 0.4);
    let (low, above) = (plan.floor + 0.004, Vec3::Y * 5.0);
    let under = |row: usize, column: usize| Vec3::new([-wide, wide][column], low, [from, to][row]);
    kit.sheet(1, 1, above, under, |_, _| Some(matte(0.015)));
    if let Some(hole) = plan.hole {
        opening(kit, &shell, hole);
    }
}

/// Walls and a floor below an opening.
fn opening(kit: &mut Kit, shell: &Shell, [from, to, wide, low]: [f32; 4]) {
    let edge = shell.sides + shell.bends + 2;
    let long = steps(from, to, kit.many(10, 3));
    let look = matte(0.045);
    let middle = Vec3::new(0.0, low, (from + to) * 0.5);
    for sign in [-1.0, 1.0] {
        let wall = |row: usize, column: usize| {
            let rim = shell.place(long[column], edge);
            let high = if row == 0 { rim.y } else { low };
            Vec3::new(rim.x * sign, high, long[column])
        };
        let behind = middle + Vec3::X * sign * 9.0;
        kit.sheet(1, long.len() - 1, behind, wall, |_, _| Some(look));
        let z = if sign < 0.0 { from } else { to };
        let lines: Vec<f32> = (edge..shell.half())
            .chain([shell.half()])
            .map(|line| shell.place(z, line).x)
            .collect();
        for side in [-1.0, 1.0] {
            let end = |row: usize, column: usize| {
                let rim = shell.place(z, edge + column);
                let high = if row == 0 { rim.y } else { low };
                Vec3::new(lines[column] * side, high, z)
            };
            let behind = middle + Vec3::Z * sign * 9.0;
            kit.sheet(1, lines.len() - 1, behind, end, |_, _| Some(look));
        }
    }
    let floor = |row: usize, column: usize| Vec3::new([-wide, wide][column], low, [from, to][row]);
    kit.sheet(1, 1, middle - Vec3::Y * 9.0, floor, |_, _| {
        Some(matte(0.07))
    });
}

/// Dark rooms around the wheels, with a lip along their edge.
fn wells(kit: &mut Kit, car: &Car, plan: &Plan) {
    let round = plan.arch();
    let count = kit.many(16, 6);
    let wide_lip = matches!(car.kind, CarKind::OffRoad | CarKind::Pickup);
    for axle in plan.axles {
        for sign in [-1.0, 1.0] {
            let middle = Vec3::new(0.0, plan.radius, axle);
            // The arc over the wheel, and straight down at both ends.
            let arc = |column: usize| {
                if column == 0 || column == count + 2 {
                    let side = if column == 0 { -1.0 } else { 1.0 };
                    return Vec2::new(axle + side * round, plan.floor.min(plan.radius));
                }
                let turn = (column - 1) as f32 / count as f32 * PI;
                Vec2::new(axle - turn.cos() * round, plan.radius + turn.sin() * round)
            };
            let deep = plan.track - plan.tire * 0.75 - 0.06;
            let room = |row: usize, column: usize| {
                let at = arc(column);
                let x = if row == 0 {
                    plan.side_at(at.x, at.y)
                } else {
                    deep
                };
                Vec3::new(x * sign, at.y, at.x)
            };
            let dark = Some(matte(0.012));
            kit.sheet(1, count + 2, middle + Vec3::Y * 9.0, room, |_, _| dark);
            let wall = |row: usize, column: usize| {
                let at = arc(column);
                let y = if row == 0 {
                    at.y
                } else {
                    plan.floor.min(plan.radius)
                };
                Vec3::new(deep * sign, y, at.x)
            };
            kit.sheet(1, count + 2, Vec3::Y * plan.radius, wall, |_, _| dark);
            let thick = if wide_lip { 0.045 } else { 0.018 };
            let lip: Vec<(Vec3, f32)> = (1..=count + 1)
                .map(|column| {
                    let at = arc(column);
                    let x = plan.side_at(at.x, at.y) - thick * 0.25;
                    (Vec3::new(x * sign, at.y, at.x), thick)
                })
                .collect();
            let look = if wide_lip {
                matte(0.03)
            } else {
                (Skin::Paint, car.color)
            };
            kit.tube(&lip, 8, look);
        }
    }
}

fn greenhouse(kit: &mut Kit, car: &Car, plan: &Plan, cabin: &Cabin) {
    let base = plan.top(cabin.belt[0]).min(plan.top(cabin.belt[1])) - 0.05;
    let [glass_low, glass_high] = cabin.glass;
    let bend = 0.075 * cabin.height;
    let arc = kit.many(6, 2);
    let rim = 0.012;
    // From the belt up, and around the edge of the roof: height, how far in.
    let mut rows = vec![base, glass_low - rim, glass_low];
    rows.extend(
        steps(glass_low, glass_high, kit.many(5, 1))
            .into_iter()
            .skip(1),
    );
    rows.push(glass_high + rim);
    let straight = rows.len();
    let edge = cabin.height - bend;
    rows.retain(|y| *y <= edge + 1e-4 || *y <= glass_high + rim);
    let rows: Vec<(f32, f32)> = rows
        .into_iter()
        .map(|y| (y, 0.0))
        .chain((1..=arc).map(|step| {
            let turn = step as f32 / arc as f32 * FRAC_PI_2;
            let from = edge.max(glass_high + rim);
            let high = cabin.height - from;
            (from + high * turn.sin(), bend * 1.6 * (1.0 - turn.cos()))
        }))
        .collect();
    let up = |y: f32| {
        let part = ((y - base) / (cabin.height - base)).clamp(0.0, 1.0);
        // Glass is a little round.
        part - 0.16 * part * (1.0 - part)
    };
    let mix = |[low, high]: [f32; 2], part: f32| low + (high - low) * part;
    let size = |y: f32, inward: f32| {
        let part = up(y);
        (
            cabin.belt[0] + (cabin.roof[0] - cabin.belt[0]) * part + inward,
            cabin.belt[1] + (cabin.roof[1] - cabin.belt[1]) * part - inward,
            mix(cabin.wide, part) - inward,
        )
    };
    let corner = 0.10 * plan.half * 2.0;
    let corners = kit.many(5, 1);

    // Around: the front from its middle, a corner, the side, a corner, the back.
    #[derive(Clone, Copy)]
    enum Around {
        Front(f32),
        FirstCorner(f32),
        Side(f32),
        LastCorner(f32),
        Back(f32),
    }
    let mut around = Vec::new();
    let pillar = 0.985;
    let ends: &[f32] = if kit.fine {
        &[0.0, 0.3, 0.6, 0.85, 0.965, pillar]
    } else {
        &[0.0, pillar]
    };
    around.extend(ends.iter().map(|part| Around::Front(*part)));
    around.extend((0..=corners).map(|step| Around::FirstCorner(step as f32 / corners as f32)));
    let (front, back, _) = size((glass_low + glass_high) * 0.5, 0.0);
    let long = back - front - corner * 2.0;
    let posts: Vec<f32> = cabin
        .posts
        .iter()
        .map(|z| (z - front - corner) / long)
        .collect();
    let post = 0.035 / long;
    let mut sides = vec![0.012, 0.024, 0.976, 0.988];
    if kit.fine {
        sides.extend((1..12).map(|step| step as f32 / 12.0));
        sides.retain(|part| posts.iter().all(|at| (part - at).abs() > post * 1.5));
    }
    sides.extend(posts.iter().flat_map(|at| [at - post, at + post]));
    sides.retain(|part| (0.0..1.0).contains(part));
    sides.sort_by(f32::total_cmp);
    around.extend(sides.iter().map(|part| Around::Side(*part)));
    around.extend((0..=corners).map(|step| Around::LastCorner(step as f32 / corners as f32)));
    around.extend(ends.iter().rev().map(|part| Around::Back(*part)));

    let outline = |row: usize, at: Around| {
        let (y, inward) = rows[row];
        let (front, back, wide) = size(y, inward);
        let corner = corner.min(wide * 0.5);
        let (x, z) = match at {
            // Wind shields are bent.
            Around::Front(part) => ((wide - corner) * part, front),
            Around::FirstCorner(part) => {
                let turn = part * FRAC_PI_2;
                (
                    wide - corner + corner * turn.sin(),
                    front + corner * (1.0 - turn.cos()),
                )
            }
            Around::Side(part) => (wide, front + corner + (back - front - corner * 2.0) * part),
            Around::LastCorner(part) => {
                let turn = part * FRAC_PI_2;
                (
                    wide - corner + corner * turn.cos(),
                    back - corner * (1.0 - turn.sin()),
                )
            }
            Around::Back(part) => ((wide - corner) * part, back),
        };
        // The middle of the front and of the back stand out a little.
        let bow = 0.07 * plan.half * (1.0 - (x / wide) * (x / wide));
        let z = match at {
            Around::Front(_) | Around::FirstCorner(_) => z - bow,
            Around::Back(_) | Around::LastCorner(_) => z + bow,
            Around::Side(_) => z,
        };
        Vec3::new(x, y, z)
    };
    let paint = (Skin::Paint, car.color);
    let glass = (Skin::Glass, Vec3::new(0.075, 0.10, 0.125));
    let first_glass = 2;
    let last_glass = straight - 2;
    let look = |row: usize, column: usize| {
        if row + 1 < first_glass || row > last_glass {
            return Some(paint);
        }
        let is_rim = row + 1 == first_glass || row == last_glass;
        let kind = match (around[column], around[column + 1]) {
            (Around::Front(_), Around::Front(to)) => Some(to >= pillar),
            (Around::Back(_), Around::Back(_)) if cabin.closed => None,
            (Around::Back(from), Around::Back(_)) => Some(from >= pillar),
            (Around::Side(from), Around::Side(to)) => {
                let middle = (from + to) * 0.5;
                if cabin.closed && posts.first().is_some_and(|post| middle > *post) {
                    None
                } else {
                    let is_post = posts.iter().any(|at| (middle - at).abs() < post);
                    Some(is_post || to < 0.03 || from > 0.97)
                }
            }
            _ => None,
        };
        // Rubber around the glass.
        Some(match kind {
            None => paint,
            Some(rubber) if rubber || is_rim => matte(0.012),
            Some(_) => glass,
        })
    };
    let inside = Vec3::new(0.0, base, (cabin.roof[0] + cabin.roof[1]) * 0.5);
    for sign in [-1.0, 1.0] {
        let place = |row: usize, column: usize| {
            let at = outline(row, around[column]);
            at.with_x(at.x * sign)
        };
        kit.sheet(rows.len() - 1, around.len() - 1, inside, place, look);
    }

    // The roof closes what is left, with stripes along it.
    let (_, inward) = rows[rows.len() - 1];
    let (front, back, wide) = size(cabin.height, inward);
    let corner = corner.min(wide * 0.5);
    let mut long = steps(front, back, kit.many(12, 2));
    for part in 0..=corners {
        let turn = part as f32 / corners as f32 * FRAC_PI_2;
        let along = corner * (1.0 - turn.cos());
        long.extend([front + along, back - along]);
    }
    long.sort_by(f32::total_cmp);
    long.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    let across = [-1.0, -0.66, -0.33, -0.09, 0.09, 0.33, 0.66, 1.0];
    let place = |row: usize, column: usize| {
        let z = long[row];
        let away = (z - front).min(back - z).clamp(0.0, corner);
        let cut = corner
            - (corner * corner - (corner - away) * (corner - away))
                .max(0.0)
                .sqrt();
        let x = (wide - cut) * across[column];
        let bow = 0.07 * plan.half * (1.0 - (x / wide) * (x / wide));
        let along = (z - front) / (back - front) * 2.0 - 1.0;
        let crown = 0.03 * plan.half * (1.0 - along * along) * (1.0 - across[column].powi(2));
        Vec3::new(x, cabin.height + crown, z + bow * along)
    };
    let look = |_: usize, column: usize| {
        let striped = match car.stripes {
            Stripes::None => false,
            Stripes::One => (2..=4).contains(&column),
            Stripes::Two => column == 2 || column == 4,
        };
        Some((Skin::Paint, if striped { car.accent } else { car.color }))
    };
    kit.sheet(long.len() - 1, across.len() - 1, inside, place, look);
}

fn mirrors(kit: &mut Kit, car: &Car, plan: &Plan, cabin: &Cabin) {
    let z = cabin.belt[0] + (cabin.roof[0] - cabin.belt[0]) * 0.30 + 0.12;
    let y = cabin.glass[0] + 0.05;
    for sign in [-1.0, 1.0] {
        let x = plan.half * cabin.wide[0];
        let at = Vec3::new((x + 0.13) * sign, y + 0.05, z);
        kit.tube(
            &[(Vec3::new((x - 0.05) * sign, y, z), 0.02), (at, 0.02)],
            6,
            matte(0.03),
        );
        kit.ball(at, Vec3::new(0.095, 0.065, 0.055), (Skin::Paint, car.color));
        let glass = at + Vec3::Z * 0.035;
        kit.ball(
            glass,
            Vec3::new(0.08, 0.052, 0.028),
            (Skin::Metal, Vec3::splat(0.75)),
        );
        // Handles.
        for door in doors(car, plan).iter().skip(1).take(2) {
            let at = Vec3::new(0.0, plan.top(*door) - plan.half * 0.20, door - 0.13);
            let x = plan.side_at(at.z, at.y) + 0.006;
            let size = Vec3::new(0.028, 0.028, 0.15);
            kit.block(
                at.with_x(x * sign),
                size,
                Quat::IDENTITY,
                (Skin::Metal, Vec3::splat(0.55)),
            );
        }
    }
}

/// Lamps, grille, bumper and number plate.
fn face(kit: &mut Kit, car: &Car, plan: &Plan, taste: &Taste) {
    if car.kind == CarKind::Kart {
        return;
    }
    let z = plan.front;
    let (low, high) = (plan.floor, plan.top(z));
    let tall = high - low;
    // The front face is this wide and high.
    let wide = plan.side(z) * 0.80;
    let y = low + tall * 0.60;
    let chrome = (Skin::Metal, Vec3::splat(0.75));
    let lamp = (Skin::Lamp, Vec3::new(1.0, 0.96, 0.86));
    let x = wide * 0.76;
    for sign in [-1.0, 1.0] {
        let at = Vec3::new(x * sign, y, z);
        if taste.lamps_round {
            let radius = (tall * 0.21).min(0.125);
            let line = [
                (-0.05, radius * 1.18),
                (0.02, radius * 1.18),
                (0.03, radius * 1.05),
                (0.012, radius),
            ];
            let sides = kit.many(20, 8);
            kit.turned(at, Vec3::NEG_Z, &line, sides, |_| chrome);
            kit.ball(at, Vec3::new(radius, radius, 0.035), lamp);
        } else {
            let size = Vec3::new(wide * 0.42, tall * 0.17, 0.05);
            kit.block(
                at,
                size + Vec3::new(0.03, 0.03, -0.02),
                Quat::IDENTITY,
                matte(0.015),
            );
            kit.block(at, size, Quat::IDENTITY, (Skin::LampBar, lamp.1));
        }
        // Turn signals.
        let size = Vec3::new(wide * 0.2, 0.035, 0.03);
        let at = Vec3::new(x * sign, low + tall * 0.33, z - 0.004);
        kit.block(
            at,
            size,
            Quat::IDENTITY,
            (Skin::Paint, Vec3::new(0.9, 0.28, 0.02)),
        );
    }
    let room = wide * 0.86;
    let grille = Vec3::new(room, tall * 0.24, 0.03);
    let at = Vec3::new(0.0, y - tall * 0.03, z);
    kit.block(at, grille, Quat::IDENTITY, matte(0.012));
    // A mesh behind the slats, seen from the front.
    let (right, up) = (Vec3::NEG_X * grille.x * 0.49, Vec3::Y * grille.y * 0.48);
    // Its holes are in the picture, which the plain version does not have.
    let light = if kit.fine { 0.35 } else { 0.012 };
    let mesh = (Skin::Grille, Vec3::splat(light));
    kit.sign(at - Vec3::Z * (grille.z * 0.5 + 0.002), right, up, mesh);
    for slat in 0..taste.slats {
        let part = (slat as f32 + 0.5) / taste.slats as f32 - 0.5;
        let (at, size) = if car.kind == CarKind::OffRoad {
            let step = grille.x / taste.slats as f32;
            (
                at + Vec3::X * part * grille.x,
                Vec3::new(step * 0.45, grille.y * 1.05, 0.045),
            )
        } else {
            let step = grille.y / taste.slats as f32;
            (
                at + Vec3::Y * part * grille.y,
                Vec3::new(grille.x * 1.02, step * 0.32, 0.045),
            )
        };
        let look = if car.kind == CarKind::OffRoad {
            (Skin::Paint, car.color)
        } else {
            chrome
        };
        kit.block(at, size, Quat::IDENTITY, look);
    }
    bumper(kit, car, plan, plan.front);
    let out = bumper_size(car) + 0.033;
    plate(
        kit,
        Vec3::new(0.0, low + tall * 0.18, plan.front - out),
        -1.0,
    );
}

/// A number plate that looks along Z, or against it.
fn plate(kit: &mut Kit, at: Vec3, out: f32) {
    let white = Vec3::splat(0.75);
    let size = Vec3::new(0.40, 0.10, 0.014);
    kit.block(at, size, Quat::IDENTITY, (Skin::Matte, white * 0.5));
    let (right, up) = (Vec3::X * out * 0.2, Vec3::Y * 0.05);
    let front = at + Vec3::Z * out * (size.z * 0.5 + 0.001);
    kit.sign(front, right, up, (Skin::NumberPlate, white));
}

/// Half as thick as a bumper is.
fn bumper_size(car: &Car) -> f32 {
    match car.kind {
        CarKind::Sports => 0.05,
        _ => 0.075,
    }
}

fn bumper(kit: &mut Kit, car: &Car, plan: &Plan, z: f32) {
    let away = z.signum();
    let wide = plan.side(z);
    let y = plan.floor + (plan.top(z) - plan.floor) * 0.17;
    let line = [
        (0.99, -plan.round * 1.1),
        (0.93, -plan.round * 0.42),
        (0.72, -0.01),
        (0.35, 0.02),
        (0.0, 0.025),
    ];
    let half = line.iter().map(|(x, out)| (*x, *out));
    let other = line.iter().rev().skip(1).map(|(x, out)| (-*x, *out));
    let thick = bumper_size(car);
    let line: Vec<(Vec3, f32)> = half
        .chain(other)
        .map(|(x, out)| (Vec3::new(x * wide, y, z + out * away), thick))
        .collect();
    let look = match car.kind {
        CarKind::Sports => (Skin::Paint, car.color * 0.6),
        CarKind::Small | CarKind::Pickup => (Skin::Metal, Vec3::splat(0.7)),
        _ => matte(0.035),
    };
    kit.tube(&line, 12, look);
}

fn rear(kit: &mut Kit, car: &Car, plan: &Plan, taste: &Taste) {
    if car.kind == CarKind::Kart {
        return;
    }
    let z = plan.back;
    let (low, high) = (plan.floor, plan.top(z));
    let tall = high - low;
    let wide = plan.side(z) * 0.80;
    let red = (Skin::RearLamp, Vec3::ONE);
    let upright = matches!(car.kind, CarKind::Van | CarKind::Pickup | CarKind::OffRoad);
    for sign in [-1.0, 1.0] {
        let y = low + tall * 0.62;
        let size = match upright {
            true => Vec3::new(0.10, tall * 0.32, 0.05),
            false => Vec3::new(wide * 0.42, tall * 0.15, 0.05),
        };
        let x = if upright { wide * 0.92 } else { wide * 0.74 };
        let at = Vec3::new(x * sign, y, z);
        kit.block(
            at,
            size + Vec3::new(0.025, 0.025, -0.02),
            Quat::IDENTITY,
            matte(0.015),
        );
        kit.block(at, size, Quat::IDENTITY, (Skin::RearLampBar, red.1));
        if taste.exhausts || sign > 0.0 {
            let at = Vec3::new(wide * 0.62 * sign, low + 0.02, z - 0.10);
            let sides = kit.many(14, 6);
            let line = [(0.0, 0.04), (0.16, 0.04), (0.165, 0.034), (0.10, 0.032)];
            let dark = |row: usize| {
                if row < 2 {
                    (Skin::Metal, Vec3::splat(0.6))
                } else {
                    matte(0.01)
                }
            };
            kit.turned(at, Vec3::Z, &line, sides, dark);
        }
    }
    bumper(kit, car, plan, plan.back);
    plate(kit, Vec3::new(0.0, low + tall * 0.50, z + 0.012), 1.0);
}

/// Seat, engine, bars and the column of the steering wheel.
fn kart(kit: &mut Kit, car: &Car, plan: &Plan) {
    let [from, to, wide, low] = plan.hole.unwrap_or_default();
    let steel = (Skin::Metal, Vec3::splat(0.6));
    let high = car.height;
    // A bent shell to sit in: from its front edge over the floor up the back.
    let seat = [
        (to - 0.42, low + 0.13),
        (to - 0.25, low + 0.07),
        (to - 0.10, low + 0.09),
        (to - 0.02, low + 0.22),
        (to + 0.05, low + 0.42),
        (to + 0.09, low + 0.58),
    ];
    let rows = kit.many(15, 5);
    let columns = kit.many(10, 4);
    let leather = (Skin::Quilt, Vec3::splat(0.045));
    for (thick, look) in [(0.0, leather), (0.035, (Skin::Paint, car.accent))] {
        let place = |row: usize, column: usize| {
            let at = row as f32 / rows as f32 * 5.0;
            let points: Vec<(f32, f32)> = (0..6).map(|step| (step as f32, seat[step].0)).collect();
            let heights: Vec<(f32, f32)> = (0..6).map(|step| (step as f32, seat[step].1)).collect();
            let across = column as f32 / columns as f32 * 2.0 - 1.0;
            // The sides come up around whoever sits in it.
            let up = across.abs().powi(3) * 0.12;
            let lean = (at / 5.0).powi(2);
            let narrow = 1.0 - 0.25 * lean * lean;
            Vec3::new(
                across * (wide * 0.82 + thick) * narrow,
                curve(&heights, at) + up * (1.0 - lean) - thick * (1.0 - lean),
                curve(&points, at) - up * lean + thick * lean,
            )
        };
        let middle = match thick > 0.0 {
            true => Vec3::new(0.0, low + 0.7, to - 0.45),
            false => Vec3::new(0.0, low - 5.0, to + 5.0),
        };
        kit.sheet(rows, columns, middle, place, |_, _| Some(look));
    }
    // The hoop behind the head.
    let base = plan.top(to + 0.1);
    let hoop: Vec<(Vec3, f32)> = steps(0.0, std::f32::consts::PI, kit.many(24, 8))
        .into_iter()
        .map(|turn| {
            // Fuller than a circle.
            let (x, y) = (-turn.cos(), turn.sin().max(0.0).powf(0.55));
            let x = x.signum() * x.abs().powf(0.7) * 0.8 * wide;
            let y = base - 0.04 + (high - base) * y;
            (Vec3::new(x, y, to + 0.17), 0.022)
        })
        .collect();
    kit.tube(&hoop, 10, steel);
    // The engine with its fins, and two pipes.
    let engine = Vec3::new(0.0, plan.top(to + 0.3) + 0.06, to + 0.36);
    kit.block(
        engine,
        Vec3::new(wide * 1.3, 0.20, 0.26),
        Quat::IDENTITY,
        (Skin::Cast, Vec3::splat(0.22)),
    );
    for fin in 0..5 {
        let at = engine + Vec3::Y * (0.08 + fin as f32 * 0.03);
        kit.block(
            at,
            Vec3::new(wide * 0.95, 0.012, 0.22),
            Quat::IDENTITY,
            (Skin::Cast, Vec3::splat(0.55)),
        );
    }
    for sign in [-1.0, 1.0] {
        let line = [
            (engine + Vec3::new(wide * 0.55 * sign, 0.02, 0.05), 0.026),
            (engine + Vec3::new(wide * 0.85 * sign, 0.02, 0.14), 0.026),
            (engine + Vec3::new(wide * 0.88 * sign, 0.09, 0.26), 0.030),
            (engine + Vec3::new(wide * 0.88 * sign, 0.16, 0.36), 0.036),
        ];
        kit.tube(&line, 10, steel);
        // Lamps on the nose.
        let at = Vec3::new(
            plan.side(plan.front) * 0.42 * sign,
            plan.top(plan.front) * 0.80,
            plan.front - 0.01,
        );
        kit.ball(
            at,
            Vec3::new(0.055, 0.045, 0.03),
            (Skin::Lamp, Vec3::new(1.0, 0.96, 0.86)),
        );
        let at = Vec3::new(
            plan.side(plan.back) * 0.62 * sign,
            plan.top(plan.back) * 0.78,
            plan.back + 0.005,
        );
        kit.ball(
            at,
            Vec3::new(0.05, 0.035, 0.025),
            (Skin::RearLamp, Vec3::ONE),
        );
        // What holds the wheels.
        for axle in plan.axles {
            let inner = Vec3::new(plan.side(axle) * 0.8 * sign, plan.radius, axle);
            kit.tube(
                &[(inner, 0.022), (inner.with_x(plan.track * sign), 0.022)],
                8,
                steel,
            );
            let front = inner + Vec3::new(0.0, 0.02, -0.12);
            let to = inner.with_x((plan.track - plan.tire * 0.4) * sign);
            kit.tube(&[(front, 0.014), (to, 0.014)], 6, steel);
        }
    }
    // Bars at the front and the back.
    for (z, out) in [(plan.front, -1.0), (plan.back, 1.0)] {
        let y = plan.radius * 0.85;
        let reach = plan.side(z) * 1.25;
        let line = [
            (-1.0, -0.10),
            (-0.92, 0.03),
            (-0.6, 0.075),
            (0.6, 0.075),
            (0.92, 0.03),
            (1.0, -0.10),
        ]
        .map(|(x, away)| (Vec3::new(x * reach, y, z + away * out), 0.026));
        kit.tube(&line, 10, matte(0.03));
    }
    // The column.
    let (hub, turn) = steering_place(car, plan);
    let down = turn * Vec3::NEG_Z;
    kit.tube(&[(hub, 0.016), (hub + down * 0.45, 0.018)], 8, steel);
    let _ = from;
    // A round field for a number on the nose.
    let z = plan.front + (plan.axles[0] - plan.front) * 0.9;
    let rise = (plan.top(z + 0.06) - plan.top(z - 0.06)) / 0.12;
    let out = Vec3::new(0.0, 1.0, -rise).normalize();
    let at = Vec3::new(0.0, plan.top(z) + 0.035 * plan.half, z) + out * 0.006;
    // Read from in front of it.
    let up = Vec3::X.cross(out).normalize_or(Vec3::Y);
    kit.front = [Vec3::NEG_X, if up.z < 0.0 { -up } else { up }];
    kit.plate(at, out, wide * 0.36, 24, (Skin::Number, Vec3::splat(0.8)));
    kit.front = [Vec3::X, Vec3::Y];
}

/// In the lowest part of the shell of a kart.
pub fn seat(car: &Car, plan: &Plan) -> Option<Vec3> {
    let [_, to, _, low] = plan.hole.filter(|_| car.kind == CarKind::Kart)?;
    Some(Vec3::new(0.0, low + 0.08, to - 0.22))
}

/// Where the steering wheel is and how it is turned, for cars without a roof.
pub fn steering_place(car: &Car, plan: &Plan) -> (Vec3, Quat) {
    let [from, ..] = plan.hole.unwrap_or_default();
    let at = Vec3::new(
        0.0,
        plan.top(from) + car.height * 0.13,
        from + car.length * 0.03,
    );
    (at, Quat::from_rotation_x(-0.55))
}

/// It lies around its own Z axis, which points to the driver.
pub fn steering(fine: bool) -> Kit {
    let mut kit = Kit::new(fine);
    let count = kit.many(24, 8);
    let ring: Vec<(Vec3, f32)> = (0..=count)
        .map(|step| {
            let turn = step as f32 / count as f32 * TAU;
            (Vec3::new(turn.cos(), turn.sin(), 0.0) * 0.135, 0.016)
        })
        .collect();
    kit.tube(&ring, 10, (Skin::Leather, Vec3::splat(0.035)));
    kit.ball(Vec3::ZERO, Vec3::new(0.035, 0.035, 0.018), matte(0.03));
    for turn in [0.0, PI, -FRAC_PI_2] {
        let out = Vec3::new(turn.cos(), turn.sin(), 0.0);
        let turn = Quat::from_rotation_z(turn);
        let size = Vec3::new(0.12, 0.022, 0.008);
        kit.block(out * 0.075, size, turn, (Skin::Brushed, Vec3::splat(0.6)));
    }
    kit
}

fn off_road(kit: &mut Kit, car: &Car, plan: &Plan) {
    // The spare wheel at the back.
    let at = Vec3::new(
        0.0,
        plan.floor + (car.height - plan.floor) * 0.42,
        plan.back + plan.tire * 0.52,
    );
    let turn = Quat::from_rotation_y(-FRAC_PI_2);
    wheel_at(kit, car, plan, at, turn, 0.92);
    // A bar in front with two lamps.
    let (y, z) = (plan.floor, plan.front - 0.10);
    let high = plan.top(plan.front) - plan.floor;
    let wide = plan.half * 0.52;
    let bar = [
        (-1.0, 0.05, 0.08),
        (-1.0, 0.62, 0.0),
        (-0.86, 0.80, 0.0),
        (0.86, 0.80, 0.0),
        (1.0, 0.62, 0.0),
        (1.0, 0.05, 0.08),
    ]
    .map(|(x, up, back)| (Vec3::new(x * wide, y + up * high, z + back), 0.028));
    kit.tube(&bar, 10, matte(0.03));
    // Steps along the sides.
    for sign in [-1.0, 1.0] {
        let y = plan.floor - 0.03;
        let ends = [
            plan.axles[0] + plan.arch() * 1.05,
            plan.axles[1] - plan.arch() * 1.05,
        ];
        let line = ends.map(|z| (Vec3::new(plan.half * 0.95 * sign, y, z), 0.035));
        kit.tube(&line, 10, matte(0.03));
    }
}

fn roll_bar(kit: &mut Kit, plan: &Plan) {
    let ([from, _, wide, _], Some(cabin)) = (plan.hole.unwrap_or_default(), &plan.cabin) else {
        return;
    };
    let (z, low) = (from + 0.10, plan.top(from));
    let high = cabin.height * 0.93;
    let bar = [
        (-1.0, 0.0),
        (-0.98, 0.72),
        (-0.84, 1.0),
        (0.84, 1.0),
        (0.98, 0.72),
        (1.0, 0.0),
    ]
    .map(|(x, up)| (Vec3::new(x * wide * 0.98, low + (high - low) * up, z), 0.03));
    kit.tube(&bar, 10, matte(0.025));
    for sign in [-1.0, 1.0] {
        let from = Vec3::new(wide * 0.92 * sign, low + (high - low) * 0.80, z);
        let to = Vec3::new(wide * 0.98 * sign, low, z + 0.55);
        kit.tube(&[(from, 0.024), (to, 0.024)], 8, matte(0.025));
        let lamp = Vec3::new(wide * 0.45 * sign, high + 0.07, z);
        kit.ball(lamp, Vec3::new(0.075, 0.075, 0.05), matte(0.03));
        let glass = Vec3::new(0.062, 0.062, 0.03);
        kit.ball(
            lamp - Vec3::Z * 0.035,
            glass,
            (Skin::Lamp, Vec3::new(1.0, 0.96, 0.86)),
        );
    }
}

fn spoiler(kit: &mut Kit, car: &Car, plan: &Plan) {
    let (z, wide) = (plan.back - 0.09, plan.half * 0.92);
    let on_roof = matches!(car.kind, CarKind::Small | CarKind::Van | CarKind::OffRoad);
    let cabin = plan.cabin.as_ref().filter(|_| on_roof);
    let (low, z, wide) = match cabin {
        Some(cabin) => (
            cabin.height - 0.05,
            cabin.roof[1] - 0.02,
            plan.half * cabin.wide[1],
        ),
        None => (plan.top(z), z, wide),
    };
    let high = low + if on_roof { 0.13 } else { 0.24 };
    // Like the wing of an airplane, upside down.
    let count = kit.many(14, 6);
    let long = 0.30;
    let place = |row: usize, column: usize| {
        let turn = column as f32 / count as f32 * TAU;
        let along = -turn.cos() * 0.5;
        let thick = 0.09 * turn.sin() * (1.0 - (along + 0.5) * 0.7);
        let x = (row as f32 * 2.0 - 1.0) * wide;
        let lift = 0.16 * (along + 0.3);
        Vec3::new(x, high + (thick + lift) * long, z + along * long)
    };
    let paint = (Skin::Paint, car.accent);
    kit.sheet(1, count, Vec3::new(0.0, high, z), place, |_, _| Some(paint));
    for sign in [-1.0, 1.0] {
        let end = Vec3::new(wide * sign, high + 0.01, z);
        kit.block(
            end,
            Vec3::new(0.022, 0.13, long * 1.1),
            Quat::IDENTITY,
            paint,
        );
        let foot = Vec3::new(wide * 0.62 * sign, (low + high) * 0.5 - 0.01, z);
        let size = Vec3::new(0.03, high - low + 0.05, 0.12);
        kit.block(foot, size, Quat::from_rotation_x(0.2), matte(0.03));
    }
}

/// Bars on the roof with a box and a bag.
fn rack(kit: &mut Kit, plan: &Plan) {
    let Some(cabin) = &plan.cabin else {
        return;
    };
    let y = cabin.height + 0.09;
    let wide = plan.half * cabin.wide[1] * 0.86;
    let (from, to) = (cabin.roof[0] + 0.10, cabin.roof[1] - 0.12);
    let steel = matte(0.03);
    for sign in [-1.0, 1.0] {
        let line = [
            (from, -0.09),
            (from + 0.05, 0.0),
            (to - 0.05, 0.0),
            (to, -0.09),
        ]
        .map(|(z, up)| (Vec3::new(wide * sign, y + up, z), 0.02));
        kit.tube(&line, 8, steel);
    }
    let count = 4;
    for bar in 0..count {
        let z = from + 0.12 + (to - from - 0.24) * bar as f32 / (count - 1) as f32;
        let line = [-wide, wide].map(|x| (Vec3::new(x, y, z), 0.016));
        kit.tube(&line, 6, steel);
    }
    let long = to - from;
    let leather = (Skin::Leather, Vec3::new(0.20, 0.085, 0.032));
    let case = Vec3::new(wide * 1.15, 0.20, long * 0.36);
    let at = Vec3::new(-wide * 0.25, y + 0.115, from + long * 0.32);
    kit.block(at, case, Quat::from_rotation_y(0.05), leather);
    for sign in [-1.0, 1.0] {
        let strap = Vec3::new(0.035, 0.212, case.z * 1.02);
        kit.block(
            at + Vec3::X * case.x * 0.28 * sign,
            strap,
            Quat::from_rotation_y(0.05),
            (Skin::Strap, Vec3::splat(0.05)),
        );
    }
    let roll = Vec3::new(wide * 0.1, y + 0.12, from + long * 0.70);
    let across = Vec3::X * wide * 0.72;
    let green = (Skin::Strap, Vec3::new(0.075, 0.16, 0.06));
    let line = [
        (roll - across, 0.02),
        (roll - across * 0.99, 0.10),
        (roll + across * 0.99, 0.10),
        (roll + across, 0.02),
    ];
    kit.tube(&line, 14, green);
}

/// A wheel around the X axis, whose outer side looks along positive X.
pub fn wheel(car: &Car, plan: &Plan, fine: bool) -> Kit {
    let mut kit = Kit::new(fine);
    wheel_at(&mut kit, car, plan, Vec3::ZERO, Quat::IDENTITY, 1.0);
    kit
}

fn wheel_at(kit: &mut Kit, car: &Car, plan: &Plan, at: Vec3, turn: Quat, scale: f32) {
    let mut dice = Dice::new(car.seed ^ 77);
    let (radius, half) = (plan.radius * scale, plan.tire * 0.5 * scale);
    let sides = kit.many(32, 12);
    let axis = turn * Vec3::X;
    let slim = car.kind == CarKind::Sports;
    // How much of the wheel is rim.
    let rim = radius
        * if slim {
            0.72
        } else if car.kind == CarKind::Kart {
            0.52
        } else {
            0.62
        };
    let mut tire = vec![
        (-half * 0.86, rim * 0.96),
        (-half * 0.98, rim * 1.05),
        (-half, (rim + radius) * 0.5),
        (-half * 0.90, radius * 0.955),
        (-half * 0.72, radius * 0.995),
    ];
    if kit.fine {
        let groove = radius * 0.035;
        for middle in [-0.36, 0.0, 0.36] {
            tire.extend([
                (half * (middle - 0.05), radius),
                (half * (middle - 0.045), radius - groove),
                (half * (middle + 0.045), radius - groove),
                (half * (middle + 0.05), radius),
            ]);
        }
    }
    let other: Vec<(f32, f32)> = tire[..5].iter().rev().map(|(x, out)| (-x, *out)).collect();
    tire.extend(other);
    // The side walls end where the tread begins.
    let tread = 3..tire.len() - 4;
    let rubber = |row: usize| match tread.contains(&row) {
        true => (Skin::Tread, Vec3::new(0.030, 0.029, 0.027)),
        false => (Skin::SideWall, Vec3::splat(0.030)),
    };
    kit.turned(at, axis, &tire, sides, rubber);
    // Blocks of rubber for rough ground.
    if matches!(car.kind, CarKind::OffRoad | CarKind::Pickup) && kit.fine {
        let count = 22;
        for step in 0..count {
            for (sign, shift) in [(-1.0, 0.0), (1.0, 0.5)] {
                let around = Quat::from_rotation_x((step as f32 + shift) / count as f32 * TAU);
                let place = around * Vec3::new(half * 0.62 * sign, radius * 1.0, 0.0);
                let size = Vec3::new(half * 0.72, radius * 0.055, radius * 0.15);
                kit.block(at + turn * place, size, turn * around, matte(0.02));
            }
        }
    }
    let metal = match car.kind {
        CarKind::Kart => (Skin::Paint, car.accent),
        CarKind::OffRoad => (Skin::Cast, Vec3::splat(0.14)),
        _ => (Skin::Brushed, Vec3::splat(0.66)),
    };
    // The bowl, seen from outside: over its edge and in.
    let bowl = [
        (half * 0.78, rim * 1.02),
        (half * 0.98, rim * 1.01),
        (half * 0.98, rim * 0.94),
        (half * 0.50, rim * 0.88),
    ];
    kit.bowl(at, axis, &bowl, sides, metal);
    kit.plate(at + axis * half * 0.48, axis, rim * 0.90, 24, matte(0.02));
    kit.plate(at - axis * half * 0.80, -axis, rim * 0.98, 24, matte(0.02));
    let disc = |kit: &mut Kit, x: f32, out: f32, look: Look| {
        kit.plate(at + axis * half * x, axis, rim * out, 24, look);
    };
    disc(kit, 0.52, 0.60, (Skin::Brushed, Vec3::splat(0.35)));
    let count = match car.kind {
        CarKind::Sports => 5 + (dice.roll() * 3.0) as usize * 2,
        CarKind::Van | CarKind::Small => 4 + (dice.roll() * 5.0) as usize,
        _ => 5 + (dice.roll() * 2.0) as usize,
    };
    let thick = rim * if count > 7 { 0.13 } else { 0.22 };
    for step in 0..count {
        let around = Quat::from_rotation_x(step as f32 / count as f32 * TAU);
        let place = around * Vec3::new(half * 0.74, rim * 0.52, 0.0);
        let size = Vec3::new(half * 0.24, rim * 0.92, thick);
        kit.block(at + turn * place, size, turn * around, metal);
    }
    let hub = Vec3::new(half * 0.26, rim * 0.24, rim * 0.24);
    let hub = if turn == Quat::IDENTITY {
        hub
    } else {
        Vec3::new(hub.y, hub.y, hub.x)
    };
    let look = if car.kind == CarKind::Kart {
        (Skin::Metal, Vec3::splat(0.6))
    } else {
        metal
    };
    kit.ball(at + axis * half * 0.78, hub, look);
}
