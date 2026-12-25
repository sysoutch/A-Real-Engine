//! What the tires of a car leave behind: black marks and smoke on a road, tracks
//! and dust on softer ground, all in the colors of that ground.

use std::collections::{HashMap, VecDeque};

use real_engine::prelude::*;
use real_engine::render::Vertex;
use real_engine::transform::Generated;
use real_particles::{presets, Burst, Curve, EmitterSettings, ParticleEmitter};
use real_physics::{BodyKind, CarState, Dimension, PlaneState, RigidBody, Velocity, WheelState};
use serde::{Deserialize, Serialize};

use crate::footsteps::effects::puff;
use crate::footsteps::ground::{below, Below, Boxes, StepGround};

/// Leaves tire marks, tracks, smoke and dust behind an object with `CarPhysics`
/// or `PlanePhysics`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TireMarks {
    pub marks: bool,
    /// How much smoke and dust there is. Zero is none, 1 is usual.
    pub dust: f32,
    /// How wide a tire is, in meters.
    pub width: f32,
    /// Seconds until a mark is gone.
    pub lasts: f32,
}

impl Default for TireMarks {
    fn default() -> Self {
        Self {
            marks: true,
            dust: 1.0,
            width: 0.2,
            lasts: 20.0,
        }
    }
}

/// From one end of a piece of a mark to the other.
const PIECE: f32 = 0.3;
/// Longer ways are no driving.
const JUMP: f32 = 4.0;
/// Pieces that share a mesh, and how many meshes there are at most.
const SHARED: usize = 64;
const MOST: usize = 24;
/// Seconds between two looks at how old marks are.
const FADES: f32 = 0.25;
/// How far marks are above the ground.
const LIFT: f32 = 0.018;
/// Seconds between two looks at what the ground is, and between two puffs.
const LOOKS: f32 = 0.12;
const PUFFS: f32 = 0.07;
/// Tires that slide less leave nothing on a road.
const SLIDES: f32 = 0.2;

/// One end of a piece.
#[derive(Debug, Clone, Copy)]
struct End {
    sides: [Vec3; 2],
    normal: Vec3,
    color: Vec3,
    alpha: f32,
    /// How far along the mark, in meters.
    along: f32,
}

struct Piece {
    ends: [End; 2],
    age: f32,
    lasts: f32,
}

/// Marks that share a mesh.
struct Sheet {
    entity: Entity,
    mesh: Handle<Mesh>,
    pieces: Vec<Piece>,
    changed: bool,
}

/// What is known about a car.
#[derive(Default)]
struct Trail {
    /// Where the mark of each wheel goes on.
    ends: [Option<End>; 4],
    ground: Option<Below>,
    /// How far what is seen is above what the wheels stand on.
    above: f32,
    since_look: f32,
    since_puff: f32,
    turn: usize,
    seen: bool,
}

#[derive(Resource, Default)]
pub(crate) struct Tires {
    trails: HashMap<Entity, Trail>,
    sheets: VecDeque<Sheet>,
    /// Meshes of sheets that are gone, to be used again.
    spare: Vec<Handle<Mesh>>,
    boxes: Boxes,
    /// Lit, and for 2D games without light.
    materials: Option<[Handle<Material>; 2]>,
    since_fade: f32,
}

pub(crate) fn plugin(app: &mut App) {
    app.world.init_resource::<Tires>();
    app.add_systems(Stage::Update, (follow, show).chain());
}

struct Car {
    entity: Entity,
    marks: TireMarks,
    /// How much the tires slide, from 0 to 1.
    sliding: f32,
    wheels: [WheelState; 4],
    velocity: Vec3,
    flat: bool,
}

fn follow(world: &mut World) {
    let delta = world.resource::<Time>().delta;
    if delta <= 0.0 {
        return;
    }
    let mut cars = world.query::<(Entity, &TireMarks, &CarState, &Velocity, Option<&Dimension>)>();
    let mut cars: Vec<Car> = cars
        .iter(world)
        .map(|(entity, marks, state, velocity, dimension)| Car {
            entity,
            marks: *marks,
            sliding: state.sliding,
            wheels: state.wheels,
            velocity: velocity.linear,
            flat: dimension == Some(&Dimension::D2),
        })
        .collect();
    let mut planes = world.query::<(
        Entity,
        &TireMarks,
        &PlaneState,
        &Velocity,
        Option<&Dimension>,
    )>();
    cars.extend(
        planes
            .iter(world)
            .map(|(entity, marks, state, velocity, dimension)| {
                // A plane has one wheel less, which touches nothing.
                let [left, right, small] = state.wheels;
                Car {
                    entity,
                    marks: *marks,
                    sliding: left.sliding.max(right.sliding),
                    wheels: [left, right, small, WheelState::default()],
                    velocity: velocity.linear,
                    flat: dimension == Some(&Dimension::D2),
                }
            }),
    );
    world.resource_scope(|world, mut tires: Mut<Tires>| {
        let tires = &mut *tires;
        for trail in tires.trails.values_mut() {
            trail.seen = false;
        }
        for car in cars {
            let mut trail = tires.trails.remove(&car.entity).unwrap_or_default();
            trail.seen = true;
            leave(world, tires, &car, &mut trail, delta);
            tires.trails.insert(car.entity, trail);
        }
        tires.trails.retain(|_, trail| trail.seen);
    });
}

/// Whether marks would stay behind when this moves on.
fn moves(world: &World, mut entity: Entity) -> bool {
    loop {
        if let Some(body) = world.get::<RigidBody>(entity) {
            return body.kind != BodyKind::Fixed;
        }
        match world.get::<ChildOf>(entity) {
            Some(parent) => entity = parent.parent(),
            None => return false,
        }
    }
}

fn leave(world: &mut World, tires: &mut Tires, car: &Car, trail: &mut Trail, delta: f32) {
    let speed = car.velocity.length();
    trail.since_look += delta;
    trail.since_puff += delta;
    if trail.since_look > LOOKS && speed > 0.5 {
        // One wheel after the other, because this looks at real triangles.
        trail.turn = (trail.turn + 1) % 4;
        let wheel = &car.wheels[trail.turn];
        if wheel.grounded {
            trail.since_look = 0.0;
            look(world, tires, car, wheel, trail);
        }
    }
    let Some(ground) = trail.ground else {
        return;
    };
    for (wheel, last) in car.wheels.iter().zip(&mut trail.ends) {
        let look = Look::of(&ground, wheel.sliding, speed);
        let stays = |on: Entity| !moves(world, on);
        let leaves =
            car.marks.marks && wheel.grounded && look.alpha > 0.0 && wheel.ground.is_none_or(stays);
        if !leaves {
            *last = None;
            continue;
        }
        let point = wheel.point + wheel.normal * (trail.above + LIFT);
        let way = car.velocity - wheel.normal * car.velocity.dot(wheel.normal);
        let side = way.cross(wheel.normal).normalize_or(Vec3::X) * car.marks.width * 0.5;
        let mut end = End {
            sides: [point - side, point + side],
            normal: wheel.normal,
            color: look.color,
            alpha: look.alpha,
            along: 0.0,
        };
        let before = match *last {
            Some(before) => before,
            None => {
                // It begins softly.
                end.alpha = 0.0;
                *last = Some(end);
                continue;
            }
        };
        let far = point.distance((before.sides[0] + before.sides[1]) * 0.5);
        if far < PIECE {
            continue;
        }
        end.along = before.along + far;
        *last = Some(end);
        if far < JUMP {
            tires.add(world, [before, end], car.marks.lasts, car.flat);
        }
    }

    let slides = car.sliding;
    if trail.since_puff < PUFFS
        || car.wheels.iter().all(|wheel| !wheel.grounded)
        || car.marks.dust <= 0.0
    {
        return;
    }
    trail.since_puff = 0.0;
    let fast = ((speed - 3.0) / 18.0).clamp(0.0, 1.0);
    let wheel = &car.wheels[2 + trail.turn % 2];
    trail.turn = (trail.turn + 1) % 4;
    if !wheel.grounded {
        return;
    }
    let point = wheel.point + wheel.normal * trail.above;
    match ground.kind {
        StepGround::Hard | StepGround::Ice => {
            let strength = (slides - 0.3).max(0.0) * car.marks.dust * fast.sqrt();
            smoke(world, point, strength, car.velocity, car.flat);
        }
        _ => {
            let strength = (fast * 0.25 + slides * fast * 0.6) * car.marks.dust;
            let here = Below { point, ..ground };
            puff(world, &here, strength, car.velocity * 0.4, car.flat);
        }
    }
}

/// Finds out what a wheel stands on.
fn look(world: &mut World, tires: &mut Tires, car: &Car, wheel: &WheelState, trail: &mut Trail) {
    let found = match car.flat {
        // Seen from above there is only the picture of the ground.
        true => None,
        false => below(world, &mut tires.boxes, wheel.point, car.entity),
    };
    trail.above = match &found {
        Some(found) if found.kind != StepGround::Water => {
            (found.point - wheel.point).dot(wheel.normal).max(0.0)
        }
        _ => 0.0,
    };
    trail.ground = Some(found.unwrap_or(Below {
        entity: car.entity,
        kind: StepGround::Hard,
        color: Vec3::splat(0.2),
        point: wheel.point,
        normal: wheel.normal,
        deep: false,
    }));
}

/// How a mark looks.
struct Look {
    color: Vec3,
    alpha: f32,
}

impl Look {
    fn of(ground: &Below, sliding: f32, speed: f32) -> Self {
        let color = ground.color;
        // Soft ground shows where a tire rolled, and more where it slid.
        let rolls = |rolled: f32, slid: f32| match speed > 0.3 {
            true => rolled + (slid - rolled) * sliding,
            false => 0.0,
        };
        let slid = ((sliding - SLIDES) / (1.0 - SLIDES)).clamp(0.0, 1.0);
        let (color, alpha) = match ground.kind {
            StepGround::Hard => (Vec3::splat(0.008), slid * 0.72),
            StepGround::Ice => (Vec3::new(0.75, 0.88, 1.0), slid * 0.35),
            StepGround::Snow => (color * Vec3::new(0.30, 0.42, 0.64), rolls(0.6, 0.85)),
            StepGround::Sand => (color * 0.34, rolls(0.5, 0.75)),
            StepGround::Earth => (color * 0.22, rolls(0.5, 0.8)),
            // Worn grass shows the earth.
            StepGround::Grass => (Vec3::new(0.045, 0.028, 0.012), rolls(0.28, 0.8)),
            StepGround::Water => (color, 0.0),
        };
        Self { color, alpha }
    }
}

impl Tires {
    fn material(&mut self, world: &mut World, flat: bool) -> Handle<Material> {
        let made = *self.materials.get_or_insert_with(|| {
            let picture = world.resource_mut::<Assets<Image>>().add(tread());
            let lit = Material {
                texture: Some(picture),
                transparency: Transparency::Blend,
                ..Material::lit(Vec4::ONE).metallic_roughness(0.0, 0.9)
            };
            let plain = Material {
                texture: Some(picture),
                transparency: Transparency::Blend,
                unlit: true,
                ..Material::lit(Vec4::ONE)
            };
            let mut materials = world.resource_mut::<Assets<Material>>();
            [materials.add(lit), materials.add(plain)]
        });
        made[flat as usize]
    }

    fn add(&mut self, world: &mut World, ends: [End; 2], lasts: f32, flat: bool) {
        // A scene that was closed took its marks along.
        let is_full = self.sheets.back().is_none_or(|sheet| {
            sheet.pieces.len() >= SHARED || world.get_entity(sheet.entity).is_err()
        });
        if is_full {
            let material = self.material(world, flat);
            let mesh = self.spare.pop();
            let mesh =
                mesh.unwrap_or_else(|| world.resource_mut::<Assets<Mesh>>().add(Mesh::default()));
            let shown = world.spawn((
                Generated,
                MeshRenderer { mesh, material },
                // The same in every look.
                LowPoly {
                    mesh,
                    material,
                    distance: 0.0,
                },
                NoShadow,
                Transform::default(),
            ));
            self.sheets.push_back(Sheet {
                entity: shown.id(),
                mesh,
                pieces: Vec::with_capacity(SHARED),
                changed: true,
            });
            if self.sheets.len() > MOST {
                if let Some(oldest) = self.sheets.pop_front() {
                    self.spare.push(oldest.remove(world));
                }
            }
        }
        if let Some(sheet) = self.sheets.back_mut() {
            sheet.changed = true;
            sheet.pieces.push(Piece {
                ends,
                age: 0.0,
                lasts: lasts.max(0.1),
            });
        }
    }
}

impl Sheet {
    fn remove(self, world: &mut World) -> Handle<Mesh> {
        world.try_despawn(self.entity).ok();
        self.mesh
    }

    fn mesh(&self) -> Mesh {
        let mut mesh = Mesh::default();
        for piece in &self.pieces {
            // It stays for a while before it fades.
            let left = ((1.0 - piece.age / piece.lasts) * 2.0).clamp(0.0, 1.0);
            let first = mesh.vertices.len() as u32;
            for end in &piece.ends {
                let [r, g, b] = end.color.to_array().map(byte);
                for (side, place) in end.sides.into_iter().enumerate() {
                    let uv = Vec2::new(side as f32, end.along);
                    mesh.vertices.push(Vertex {
                        color: [r, g, b, byte(end.alpha * left)],
                        ..Vertex::new(place, end.normal, uv)
                    });
                }
            }
            mesh.indices
                .extend([0, 1, 2, 1, 3, 2].map(|corner| first + corner));
        }
        mesh
    }
}

fn byte(part: f32) -> u8 {
    (part.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Lets marks fade, and shows new ones.
fn show(world: &mut World) {
    let delta = world.resource::<Time>().delta;
    world.resource_scope(|world, mut tires: Mut<Tires>| {
        let tires = &mut *tires;
        tires.since_fade += delta;
        let fades = tires.since_fade > FADES;
        if fades {
            tires.since_fade = 0.0;
        }
        for sheet in &mut tires.sheets {
            for piece in &mut sheet.pieces {
                piece.age += delta;
                sheet.changed |= fades && piece.age > piece.lasts * 0.5;
            }
        }
        // The oldest are in front.
        while let Some(sheet) = tires.sheets.pop_front() {
            let is_gone = sheet.pieces.iter().all(|piece| piece.age > piece.lasts)
                || world.get_entity(sheet.entity).is_err();
            if !is_gone {
                tires.sheets.push_front(sheet);
                break;
            }
            tires.spare.push(sheet.remove(world));
        }
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        for sheet in &mut tires.sheets {
            if std::mem::take(&mut sheet.changed) {
                if let Some(mesh) = meshes.get_mut(sheet.mesh) {
                    *mesh = sheet.mesh();
                }
            }
        }
    });
}

/// Streaks along a tire with soft edges.
fn tread() -> Image {
    const SIZE: u32 = 32;
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for row in 0..SIZE {
        for column in 0..SIZE {
            let across = (column as f32 + 0.5) / SIZE as f32;
            let edge = (across.min(1.0 - across) * 7.0).min(1.0);
            // The grooves of the tire, and rough ground.
            let groove = if column % 8 == 4 { 0.55 } else { 1.0 };
            let rough = (row * 7 + column * 13 + row * column) % 11;
            let alpha = edge * groove * (0.86 + 0.014 * rough as f32);
            rgba.extend([255, 255, 255, byte(alpha)]);
        }
    }
    Image {
        width: SIZE,
        height: SIZE,
        rgba,
        nearest: false,
    }
}

/// From rubber that gets hot.
fn smoke(world: &mut World, point: Vec3, strength: f32, way: Vec3, flat: bool) {
    let strength = strength * crate::melt::effects::share(world).max(0.5);
    let count = (strength * 9.0).round() as u32;
    if count == 0 {
        return;
    }
    let color = Vec3::splat(0.78);
    let mut settings = EmitterSettings {
        bursts: vec![Burst { time: 0.0, count }],
        max_particles: count,
        lifetime: (0.7, 1.7).into(),
        speed: (0.2, 1.2).into(),
        color: Curve::new([
            (0.0, color.extend(0.0)),
            (0.15, color.extend(0.34)),
            (1.0, color.extend(0.0)),
        ]),
        ..presets::dust()
    };
    let lift = match flat {
        true => {
            settings = settings.in_2d();
            Vec3::ZERO
        }
        false => {
            settings.wind += way * 0.12 + Vec3::Y * 0.3;
            Vec3::Y * 0.1
        }
    };
    let scale = if flat { 0.6 } else { 1.0 };
    world.spawn((
        ParticleEmitter::new(settings),
        Transform::from_translation(point + lift).with_scale(Vec3::splat(scale)),
    ));
}
