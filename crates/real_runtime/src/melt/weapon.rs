//! Weapons that melt what they hit: a beam of heat, a cutting laser, a cannon
//! with bolts of plasma, and charges of thermite that burn their way in.

use std::collections::HashMap;

use real_audio::{Audio, AudioSource, Falloff, Play, Sound, Synth, Wave};
use real_engine::cells::MeshPool;
use real_engine::prelude::*;
use real_engine::render::Vertex;
use real_engine::transform::world_matrix;
use real_melt::Heat;
use real_particles::{EmitterSettings, ParticleEmitter};
use real_physics::{Dimension, Physics, PhysicsFilter};
use real_script::camera_ray;
use real_ui::UiState;
use serde::{Deserialize, Serialize};

use super::effects::{self, Luck};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MeltWeaponKind {
    /// A wide beam that heats rock until it runs.
    #[default]
    HeatBeam,
    /// A thin beam that cuts deep.
    Laser,
    /// Bolts that blast a crater at once.
    Plasma,
    /// Charges that stick where they land and burn for some seconds.
    Thermite,
}

impl MeltWeaponKind {
    pub const ALL: [Self; 4] = [Self::HeatBeam, Self::Laser, Self::Plasma, Self::Thermite];

    /// Of its ready-made mesh and material.
    pub fn name(self) -> &'static str {
        match self {
            Self::HeatBeam => "heat beam",
            Self::Laser => "cutting laser",
            Self::Plasma => "plasma cannon",
            Self::Thermite => "thermite launcher",
        }
    }

    /// Where the ready-made mesh ends.
    pub fn muzzle(self) -> Vec3 {
        let front = match self {
            Self::HeatBeam => 0.172,
            Self::Laser => 0.25,
            Self::Plasma | Self::Thermite => 0.202,
        };
        Vec3::new(0.0, 0.0075, -front)
    }

    pub(super) fn color(self) -> Vec4 {
        match self {
            Self::HeatBeam => srgb(0.4, 0.7, 1.0),
            Self::Laser => srgb(1.0, 0.15, 0.1),
            Self::Plasma => srgb(0.55, 0.35, 1.0),
            Self::Thermite => srgb(1.0, 0.55, 0.15),
        }
    }

    fn beam(self) -> Option<Beam> {
        match self {
            Self::HeatBeam => Some(Beam {
                radius: 0.35,
                heat: 5.0,
                depth: 0.45,
                end: 0.4,
                rim: 0.35,
                wobble: 0.05,
                width: 0.07,
                wave: 0.03,
                light: (Vec3::new(1.0, 0.17, 0.02), 8.0),
                sparks: 90.0,
                flames: 45.0,
                smoke: 10.0,
            }),
            Self::Laser => Some(Beam {
                radius: 0.1,
                heat: 14.0,
                depth: 0.9,
                end: 0.75,
                rim: 0.15,
                wobble: 0.004,
                width: 0.022,
                wave: 0.0,
                light: (Vec3::new(1.0, 0.07, 0.03), 5.0),
                sparks: 180.0,
                flames: 12.0,
                smoke: 6.0,
            }),
            _ => None,
        }
    }

    /// Seconds from shot to shot.
    fn pause(self) -> f32 {
        match self {
            Self::Plasma => 0.35,
            _ => 0.7,
        }
    }
}

/// What makes one beam different from the other.
struct Beam {
    /// Of what gets hot, in meters.
    radius: f32,
    /// In one second.
    heat: f32,
    /// How far heat goes in.
    depth: f32,
    /// Share of the heat there.
    end: f32,
    /// Share of the heat around the way in.
    rim: f32,
    wobble: f32,
    width: f32,
    wave: f32,
    light: (Vec3, f32),
    sparks: f32,
    flames: f32,
    smoke: f32,
}

/// Where a weapon shoots.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Aim {
    /// At what is in the middle of the screen.
    #[default]
    View,
    /// At what is under the mouse or the finger.
    Mouse,
    /// Where the weapon itself looks, along its negative Z axis.
    Forward,
}

/// Fires at things that are [`Meltable`](real_melt::Meltable). It brings its
/// beam, light, sparks, smoke and sounds, but how it looks in the hand is up to
/// the mesh of its object.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct MeltWeapon {
    pub kind: MeltWeaponKind,
    /// Fires all the time while this is on. Scripts turn it on and off.
    pub firing: bool,
    /// The left mouse button and the right trigger of a gamepad fire too, but
    /// not while the mouse is over the interface. Fingers do not, so that they
    /// can look around: give them a button.
    pub on_click: bool,
    pub aim: Aim,
    /// How quickly things melt. 1 is usual.
    pub power: f32,
    /// How large holes get. 1 is usual.
    pub size: f32,
    /// In meters.
    pub range: f32,
    /// Of the beam. None is the one that belongs to the kind.
    pub color: Option<Vec4>,
    /// Where shots begin, seen from the object. None is the end of the
    /// ready-made mesh.
    pub muzzle: Option<Vec3>,
    /// Of its sounds, 0 for none.
    pub volume: f32,
}

impl Default for MeltWeapon {
    fn default() -> Self {
        Self {
            kind: MeltWeaponKind::HeatBeam,
            firing: false,
            on_click: true,
            aim: Aim::View,
            power: 1.0,
            size: 1.0,
            range: 80.0,
            color: None,
            muzzle: None,
            volume: 0.7,
        }
    }
}

impl MeltWeapon {
    fn color(&self) -> Vec3 {
        self.color.unwrap_or(self.kind.color()).truncate()
    }
}

/// What a shot met.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    pub at: Vec3,
    pub normal: Vec3,
    pub distance: f32,
    pub object: Option<Entity>,
    pub melts: bool,
}

/// What a weapon does right now. Not saved.
#[derive(Component, Default)]
pub(super) struct Working {
    /// What the parts were made for.
    made_for: Option<MeltWeapon>,
    parts: Option<Parts>,
    /// From 0 to 1, how much of the beam is there.
    fire: f32,
    wait: f32,
    /// Where scripts want it to shoot.
    pub aim_at: Option<Vec3>,
    /// Shots that scripts asked for.
    pub shots: u32,
    pub target: Option<Target>,
    /// Where the beam went in.
    rim: Option<Vec3>,
    impact: f32,
    kick: f32,
}

/// Objects below the weapon that show its beam.
struct Parts {
    beam: [(Entity, Option<Handle<Mesh>>); 2],
    muzzle_light: Entity,
    impact_light: Entity,
    emitters: [Entity; 3],
    sound: Entity,
}

/// Takes away what flies and burns, or it would melt the new rock.
pub(super) fn stop_shots(world: &mut World) {
    let mut shots = world.query_filtered::<Entity, Or<(With<Flying>, With<Burning>)>>();
    for shot in shots.iter(world).collect::<Vec<_>>() {
        world.try_despawn(shot).ok();
    }
}

/// A shot on its way.
#[derive(Component)]
pub(super) struct Flying {
    by: Entity,
    weapon: MeltWeapon,
    speed: Vec3,
    age: f32,
}

/// Thermite that burns.
#[derive(Component)]
pub(super) struct Burning {
    weapon: MeltWeapon,
    normal: Vec3,
    age: f32,
    emitters: [Entity; 3],
}

/// Materials of beams, by their color.
#[derive(Resource, Default)]
struct Beams(HashMap<[u32; 3], [Handle<Material>; 2]>);

/// The sounds that come with the engine.
pub(super) const SOUNDS: [(&str, Synth); 4] = [
    ("heat beam", noise(3200.0, 0.16)),
    (
        "cutting laser",
        Synth {
            wave: Wave::Triangle,
            frequency: (220.0, 220.0),
            volume: 0.22,
            ..noise(0.0, 0.0)
        },
    ),
    (
        "plasma shot",
        Synth {
            wave: Wave::Triangle,
            seconds: 0.28,
            frequency: (1300.0, 110.0),
            step: None,
            attack: 0.003,
            decay: 1.4,
            volume: 0.5,
        },
    ),
    (
        "thermite shot",
        Synth {
            wave: Wave::Boom,
            seconds: 0.35,
            frequency: (900.0, 160.0),
            step: None,
            attack: 0.003,
            decay: 2.2,
            volume: 0.55,
        },
    ),
];

/// One steady second, to be repeated.
const fn noise(frequency: f32, volume: f32) -> Synth {
    Synth {
        wave: Wave::Noise,
        seconds: 1.0,
        frequency: (frequency, frequency),
        step: None,
        attack: 0.0,
        decay: 0.0,
        volume,
    }
}

type Pool = MeshPool<MeltWeapon>;

pub(super) fn plugin(app: &mut App) {
    app.world.init_resource::<Pool>();
    app.world.init_resource::<Beams>();
    app.world.init_resource::<Luck>();
    app.add_systems(
        Stage::PostUpdate,
        (
            go_on.before(real_melt::MeltSet),
            crumble
                .after(real_melt::MeltSet)
                .before(EngineSet::Transforms),
            kick.after(EngineSet::Transforms),
        ),
    );
}

fn go_on(world: &mut World) {
    let delta = world.resource::<Time>().delta;
    let mut all = world.query::<(Entity, &MeltWeapon)>();
    let weapons: Vec<_> = all
        .iter(world)
        .map(|(entity, weapon)| (entity, *weapon))
        .collect();
    for owner in world.resource::<Pool>().owners() {
        if world.get::<MeltWeapon>(owner).is_none() {
            Pool::release(world, owner);
            let left = world.get_entity_mut(owner).ok();
            if let Some(working) = left.and_then(|mut left| left.take::<Working>()) {
                remove(world, working.parts);
            }
        }
    }
    for (entity, weapon) in weapons {
        // Taken out while it is worked on.
        let mut working = world
            .entity_mut(entity)
            .take::<Working>()
            .unwrap_or_default();
        working.go_on(world, entity, &weapon, delta);
        world.entity_mut(entity).insert(working);
    }
    fly(world, delta);
    burn(world, delta);
    effects::go_on(world, delta);
}

/// What lost its hold falls down as hot pieces.
fn crumble(world: &mut World) {
    let crumbs = std::mem::take(&mut world.resource_mut::<real_melt::Crumbs>().0);
    // A few of them stand for all.
    let step = crumbs.len().div_ceil(6).max(1);
    for at in crumbs.into_iter().step_by(step) {
        effects::chunks(world, at, Vec3::Y * 0.8, 0.06, 1.0);
    }
}

/// Whether the player holds the trigger.
fn is_pulled(world: &World, weapon: &MeltWeapon) -> bool {
    if weapon.firing {
        return true;
    }
    let Some(input) = world.get_resource::<Input>().filter(|_| weapon.on_click) else {
        return false;
    };
    let is_over = world.get_resource::<UiState>().is_some_and(|ui| ui.over);
    let clicks = input.mouse(MouseButton::Left) && !input.touch && !is_over;
    clicks || input.pad(GamepadButton::RightTrigger2)
}

/// Whether something belongs to the one who shoots.
fn is_own(world: &World, weapon: Entity, hit: Entity) -> bool {
    let above = |entity: &Entity| world.get::<ChildOf>(*entity).map(ChildOf::parent);
    let mut chain = std::iter::successors(Some(weapon), above);
    chain.any(|entity| entity == hit) || is_below(world, hit, weapon)
}

fn is_below(world: &World, entity: Entity, top: Entity) -> bool {
    let above = |entity: &Entity| world.get::<ChildOf>(*entity).map(ChildOf::parent);
    std::iter::successors(Some(entity), above).any(|entity| entity == top)
}

/// The first solid thing in this direction, through the holes of what melted.
pub(super) fn trace(
    world: &mut World,
    by: Entity,
    from: Vec3,
    way: Vec3,
    range: f32,
) -> Option<Target> {
    let way = way.try_normalize()?;
    let rock = real_melt::ray(world, from, way, range).map(|found| Target {
        at: found.at,
        normal: found.normal,
        distance: found.distance,
        object: Some(found.entity),
        melts: true,
    });
    let far = rock.map_or(range, |rock| rock.distance);
    let filter = PhysicsFilter::mask(!effects::CHUNK_LAYER);
    let hits = world
        .resource::<Physics>()
        .raycast_all(Dimension::D3, from, way, far, filter);
    let other = hits.into_iter().find(|hit| {
        // Without a normal the ray starts inside of it.
        hit.normal != Vec3::ZERO
            && !is_own(world, by, hit.entity)
            && real_melt::owner_of(world, hit.entity).is_none()
    });
    let other = other.map(|hit| Target {
        at: hit.point,
        normal: hit.normal,
        distance: hit.distance,
        object: Some(
            world
                .resource::<Physics>()
                .body_of(hit.entity)
                .unwrap_or(hit.entity),
        ),
        melts: false,
    });
    other.or(rock)
}

impl Working {
    fn go_on(&mut self, world: &mut World, entity: Entity, weapon: &MeltWeapon, delta: f32) {
        let matrix = world_matrix(world, entity);
        let muzzle = matrix.transform_point3(weapon.muzzle.unwrap_or(weapon.kind.muzzle()));
        let is_on = is_pulled(world, weapon) && delta > 0.0;

        // What it points at.
        let (from, way) = match (self.aim_at, weapon.aim) {
            (Some(at), _) => (muzzle, at - muzzle),
            (None, Aim::Forward) => (muzzle, matrix.transform_vector3(Vec3::NEG_Z)),
            (None, aim) => {
                let window = world.resource::<WindowState>();
                let middle = Vec2::new(window.width as f32, window.height as f32) * 0.5;
                let cursor = world.get_resource::<Input>().map(|input| input.cursor);
                let point = match aim {
                    Aim::Mouse => cursor.unwrap_or(middle),
                    _ => middle,
                };
                let ray = camera_ray(world, point);
                ray.unwrap_or((muzzle, matrix.transform_vector3(Vec3::NEG_Z)))
            }
        };
        let way = way.normalize_or(Vec3::NEG_Z);
        let is_busy = is_on || self.fire > 0.0 || self.shots > 0;
        self.target = match is_busy {
            true => trace(world, entity, from, way, weapon.range),
            false => None,
        };
        let end = self
            .target
            .map_or(from + way * weapon.range, |target| target.at);

        if self.made_for.is_some_and(|made| looks_other(&made, weapon)) {
            remove(world, self.parts.take());
            Pool::release(world, entity);
            self.fire = 0.0;
        }
        self.made_for = Some(*weapon);
        self.wait = (self.wait - delta).max(0.0);
        self.kick = (self.kick - delta * 0.6).max(0.0);
        match weapon.kind.beam() {
            Some(beam) => {
                let is_on = is_on || std::mem::take(&mut self.shots) > 0;
                let quick = if is_on { 12.0 } else { -6.0 };
                self.fire = (self.fire + delta * quick).clamp(0.0, 1.0);
                if let Some(target) = self.target.filter(|target| is_on && target.melts) {
                    self.melt(world, weapon, &beam, target.at, way, delta);
                }
                if self.fire > 0.0 || self.impact > 0.0 || self.parts.is_some() {
                    self.show(world, entity, weapon, &beam, [muzzle, end], is_on, delta);
                }
            }
            None => {
                let asked = self.shots > 0;
                if (is_on && self.wait <= 0.0) || asked {
                    self.shots = self.shots.saturating_sub(1);
                    self.wait = weapon.kind.pause();
                    self.kick = 0.045;
                    shoot(world, entity, weapon, muzzle, end, way);
                }
            }
        }
    }

    /// Heats the place that the beam meets, and the edge of the hole that it
    /// went in by, so that the glow comes out of it.
    fn melt(
        &mut self,
        world: &mut World,
        weapon: &MeltWeapon,
        beam: &Beam,
        at: Vec3,
        way: Vec3,
        delta: f32,
    ) {
        let radius = beam.radius * weapon.size.max(0.05);
        let heat = beam.heat * weapon.power.max(0.0) * delta;
        let away = world.resource_mut::<Luck>().ball() * beam.wobble * weapon.size;
        let line = Heat {
            from: at + away - way * radius * 0.3,
            to: at + away + way * beam.depth * weapon.size,
            radius,
            heat,
            end: beam.end,
            melt: 0.0,
        };
        real_melt::heat(world, &line);
        let is_same = |rim: &Vec3| {
            let offset = at - *rim;
            (offset - way * offset.dot(way)).length() < radius * 0.8 && offset.dot(way) > -radius
        };
        let rim = *self.rim.insert(self.rim.filter(is_same).unwrap_or(at));
        if rim.distance(at) > radius * 0.5 {
            let edge = Heat {
                from: rim - way * radius * 0.3,
                to: at,
                radius: radius * 1.3,
                heat: heat * beam.rim,
                end: 1.0,
                melt: 0.0,
            };
            real_melt::heat(world, &edge);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn show(
        &mut self,
        world: &mut World,
        entity: Entity,
        weapon: &MeltWeapon,
        beam: &Beam,
        [from, to]: [Vec3; 2],
        is_on: bool,
        delta: f32,
    ) {
        if self.parts.is_none() {
            self.parts = Some(make_parts(world, entity, weapon, beam));
        }
        let Some(parts) = &mut self.parts else {
            return;
        };
        let time = world.resource::<Time>().elapsed as f32;
        let (tremble, shine) = {
            let mut luck = world.resource_mut::<Luck>();
            (luck.between(1.0, 1.35), luck.between(0.85, 1.2))
        };
        let into = world_matrix(world, entity).inverse();
        let place = |world: &mut World, part: Entity, at: Vec3, up: Vec3| {
            let there = Mat4::from_rotation_translation(effects::turn_to(up), at);
            let (scale, rotation, translation) = (into * there).to_scale_rotation_translation();
            if let Some(mut own) = world.get_mut::<Transform>(part) {
                *own = Transform {
                    translation,
                    rotation,
                    scale,
                };
            }
        };

        // The beam is a mesh in the space of the weapon.
        let eye = camera_ray(world, Vec2::ZERO).map_or(from + Vec3::Y, |(eye, _)| eye);
        let widths = [1.0 * weapon.size.sqrt(), 3.2 * weapon.size.sqrt() * tremble];
        for ((part, mesh), width) in parts.beam.iter_mut().zip(widths) {
            if self.fire <= 0.0 {
                Pool::give_back(world, entity, mesh);
                world.entity_mut(*part).remove::<MeshRenderer>();
                continue;
            }
            let shape = beam_mesh(
                [from, to],
                beam.width * width * self.fire,
                beam.wave,
                time,
                eye,
                into,
            );
            let was = *mesh;
            Pool::put(world, entity, mesh, shape);
            if was != *mesh {
                if let Some(mesh) = *mesh {
                    let index = (width > widths[0]) as usize;
                    let material = beam_materials(world, weapon.color())[index];
                    world
                        .entity_mut(*part)
                        .insert(MeshRenderer { mesh, material });
                }
            }
        }

        let hit = self.target.filter(|_| is_on);
        let wanted = if hit.is_some() {
            beam.light.1 * shine
        } else {
            0.0
        };
        self.impact += (wanted - self.impact).clamp(-40.0 * delta, 40.0 * delta);
        set_light(world, parts.impact_light, self.impact);
        set_light(world, parts.muzzle_light, 2.0 * self.fire * tremble);
        place(world, parts.muzzle_light, from, Vec3::Y);
        if let Some(hit) = hit {
            place(
                world,
                parts.impact_light,
                hit.at + hit.normal * 0.35,
                Vec3::Y,
            );
        }
        for (index, part) in parts.emitters.into_iter().enumerate() {
            if let Some(hit) = hit {
                let at = hit.at + hit.normal * [0.03, 0.05, 0.1][index];
                place(world, part, at, hit.normal);
            }
            if let Some(mut emitter) = world.get_mut::<ParticleEmitter>(part) {
                match hit.is_some() {
                    true => emitter.start(),
                    false => emitter.stop(),
                }
            }
        }
        if let Some(mut sound) = world.get_mut::<AudioSource>(parts.sound) {
            sound.paused = self.fire <= 0.0;
            sound.volume = weapon.volume * self.fire;
        }
        if is_on {
            self.kick = 0.004 * tremble;
        }
    }
}

/// Whether its parts have to be made anew.
fn looks_other(a: &MeltWeapon, b: &MeltWeapon) -> bool {
    (a.kind, a.color, a.size) != (b.kind, b.color, b.size)
}

fn remove(world: &mut World, parts: Option<Parts>) {
    let Some(parts) = parts else {
        return;
    };
    let beams = parts.beam.map(|(entity, _)| entity);
    let rest = [parts.muzzle_light, parts.impact_light, parts.sound];
    for part in beams.into_iter().chain(rest).chain(parts.emitters) {
        world.try_despawn(part).ok();
    }
}

fn set_light(world: &mut World, part: Entity, intensity: f32) {
    if let Some(mut light) = world.get_mut::<PointLight>(part) {
        light.intensity = intensity;
    }
}

fn make_parts(world: &mut World, entity: Entity, weapon: &MeltWeapon, beam: &Beam) -> Parts {
    world.resource_mut::<Pool>().add_owner(entity);
    let share = effects::share(world);
    let size = weapon.size.max(0.05).sqrt();
    let emitters = [
        effects::sparks(beam.sparks * share, 0.95, (2.0, 7.0)),
        effects::flames(beam.flames * share),
        effects::smoke(beam.smoke * share, 0.07, 0.9 * size),
    ];
    let part = |world: &mut World| {
        let below = (Generated, Transform::default(), ChildOf(entity));
        world.spawn(below).id()
    };
    let light = |world: &mut World, color: Vec3, range: f32| {
        let light = PointLight {
            color,
            intensity: 0.0,
            range,
        };
        let entity = part(world);
        world.entity_mut(entity).insert(light);
        entity
    };
    let sound = part(world);
    if let Some(noise) = world.resource::<Assets<Sound>>().find(weapon.kind.name()) {
        let mut source = AudioSource::new(noise);
        (source.looping, source.paused, source.volume) = (true, true, 0.0);
        source.falloff = Some(Falloff::default());
        if weapon.volume > 0.0 {
            world.entity_mut(sound).insert(source);
        }
    }
    Parts {
        beam: [(part(world), None), (part(world), None)],
        muzzle_light: light(world, weapon.color(), 3.0),
        impact_light: light(world, beam.light.0, 6.0 * size),
        emitters: emitters.map(|settings| {
            let entity = part(world);
            world
                .entity_mut(entity)
                .insert(ParticleEmitter::new(settings));
            entity
        }),
        sound,
    }
}

/// The core and the light around it.
fn beam_materials(world: &mut World, color: Vec3) -> [Handle<Material>; 2] {
    let key = color.to_array().map(f32::to_bits);
    if let Some(known) = world.resource::<Beams>().0.get(&key) {
        return *known;
    }
    let mut materials = world.resource_mut::<Assets<Material>>();
    let looks = [
        (color.lerp(Vec3::ONE, 0.55) * 5.0, 0.95),
        (color * 1.3, 0.6),
    ];
    let made = looks.map(|(light, opacity)| {
        let mut material = Material::lit(Vec4::new(0.0, 0.0, 0.0, opacity));
        material.emissive = light;
        // As rough as can be, so it mirrors nothing.
        material.params = Vec4::new(0.0, 1.0, 1.0, 0.0);
        material.transparency = Transparency::Blend;
        materials.add(material)
    });
    world.resource_mut::<Beams>().0.insert(key, made);
    made
}

/// A beam that waves a little between its ends: a band that is turned to the
/// eye and fades to both sides, so that it looks round and soft.
fn beam_mesh(
    [from, to]: [Vec3; 2],
    width: f32,
    wave: f32,
    time: f32,
    eye: Vec3,
    into: Mat4,
) -> Mesh {
    const STEPS: usize = 16;
    /// Across: how far from the middle, and how much of it is there.
    const ACROSS: [(f32, f32); 5] = [
        (-0.5, 0.0),
        (-0.22, 0.6),
        (0.0, 1.0),
        (0.22, 0.6),
        (0.5, 0.0),
    ];
    let way = to - from;
    let (side, up) = way.normalize_or(Vec3::NEG_Z).any_orthonormal_pair();
    let far = way.length();
    let mut mesh = Mesh::default();
    for step in 0..STEPS {
        let along = step as f32 / (STEPS - 1) as f32;
        let high = (along * std::f32::consts::PI).sin() * wave * far.min(10.0) * 0.1;
        let moved =
            side * (along * 23.0 - time * 40.0).sin() + up * (along * 17.0 - time * 33.0).cos();
        let middle = from + way * along + moved * high;
        let seen = (eye - middle).normalize_or(up);
        let right = way.cross(seen).normalize_or(side);
        // Thinner where it comes out, which is close to the eye.
        let start = (along * far / 1.5).min(1.0);
        let wide = width * (0.3 + 0.7 * start * (2.0 - start));
        let normal = into.transform_vector3(seen).normalize_or(Vec3::Y);
        let first = mesh.vertices.len() as u32;
        for (place, share) in ACROSS {
            let at = into.transform_point3(middle + right * place * wide);
            let mut vertex = Vertex::new(at, normal, Vec2::ZERO);
            vertex.color = [255, 255, 255, (share * 255.0) as u8];
            mesh.vertices.push(vertex);
        }
        if step > 0 {
            let across = ACROSS.len() as u32;
            for corner in first..first + across - 1 {
                let before = corner - across;
                mesh.indices
                    .extend([before, before + 1, corner + 1, before, corner + 1, corner]);
            }
        }
    }
    mesh
}

/// Plays a sound at a place.
pub(super) fn play(world: &mut World, name: &str, at: Vec3, volume: f32, pitch: f32) {
    let sound = world.resource::<Assets<Sound>>().find(name);
    let (Some(sound), true) = (sound, volume > 0.0) else {
        return;
    };
    let options = Play {
        volume,
        pitch,
        pitch_variation: 0.08,
        position: Some(at),
        ..Default::default()
    };
    if let Some(mut audio) = world.get_resource_mut::<Audio>() {
        audio.play_with(sound, options);
    }
}

fn emitter(world: &mut World, owner: Entity, mut settings: EmitterSettings) -> Entity {
    settings.autoplay = true;
    let below = (
        Transform::default(),
        ParticleEmitter::new(settings),
        ChildOf(owner),
    );
    world.spawn(below).id()
}

/// Sends a bolt or a charge on its way.
fn shoot(world: &mut World, by: Entity, weapon: &MeltWeapon, from: Vec3, to: Vec3, way: Vec3) {
    let color = weapon.color();
    let size = weapon.size.max(0.05);
    let share = effects::share(world);
    let place = Transform::from_translation(from);
    let straight = (to - from).normalize_or(way);
    if weapon.kind == MeltWeaponKind::Plasma {
        effects::flash(world, from, color, 6.0, 3.0, 0.12);
        play(world, "plasma shot", from, weapon.volume, 1.0);
        let light = PointLight {
            color,
            intensity: 5.0,
            range: 4.0,
        };
        let flying = Flying {
            by,
            weapon: *weapon,
            speed: straight * 55.0,
            age: 0.0,
        };
        let bolt = world.spawn((place, light, flying)).id();
        emitter(
            world,
            bolt,
            effects::glow(color.lerp(Vec3::ONE, 0.25), 0.42 * size, 3.0),
        );
        let mut trail = effects::trail(color, 0.24 * size, 0.14);
        trail.rate *= share;
        emitter(world, bolt, trail);
        return;
    }
    play(world, "thermite shot", from, weapon.volume, 1.2);
    effects::flash(world, from, Vec3::new(1.0, 0.5, 0.2), 4.0, 2.5, 0.1);
    let light = PointLight {
        color: Vec3::new(1.0, 0.45, 0.17),
        intensity: 3.0,
        range: 3.0,
    };
    // A little up, as something heavy is thrown.
    let speed = (straight + Vec3::Y * 0.08).normalize() * 22.0;
    let flying = Flying {
        by,
        weapon: *weapon,
        speed,
        age: 0.0,
    };
    let charge = world.spawn((place, light, flying)).id();
    let shapes = world.resource::<Assets<Mesh>>();
    let mesh = shapes.find("cylinder");
    let material = world.resource::<Assets<Material>>().find("charge");
    if let (Some(mesh), Some(material)) = (mesh, material) {
        let place = Transform::default().with_scale(Vec3::new(0.09, 0.07, 0.09) * size);
        world.spawn((place, MeshRenderer { mesh, material }, ChildOf(charge)));
    }
    emitter(
        world,
        charge,
        effects::glow(Vec3::new(1.0, 0.52, 0.13), 0.26 * size, 2.0),
    );
    let mut trail = effects::trail(Vec3::new(1.0, 0.21, 0.02), 0.09 * size, 0.25);
    trail.rate *= share;
    emitter(world, charge, trail);
}

/// How long shots fly at most, in seconds.
const FLIES: f32 = 8.0;

fn fly(world: &mut World, delta: f32) {
    if delta <= 0.0 {
        return;
    }
    let mut all = world.query::<(Entity, &Flying, &Transform)>();
    let shots: Vec<_> = all
        .iter(world)
        .map(|(entity, shot, place)| (entity, shot.by, shot.weapon, shot.speed, place.translation))
        .collect();
    for (entity, by, weapon, mut speed, at) in shots {
        if weapon.kind == MeltWeaponKind::Thermite {
            speed += Vec3::Y * -9.81 * 0.6 * delta;
        }
        let step = speed * delta;
        if let Some(target) = trace(world, by, at, step, step.length()) {
            match weapon.kind {
                MeltWeaponKind::Thermite => land(world, entity, weapon, target),
                _ => {
                    strike(world, &weapon, target, speed.normalize_or(Vec3::NEG_Y));
                    world.try_despawn(entity).ok();
                }
            }
            continue;
        }
        let mut shot = world.entity_mut(entity);
        if let Some(mut place) = shot.get_mut::<Transform>() {
            place.translation = at + step;
        }
        let Some(mut flying) = shot.get_mut::<Flying>() else {
            continue;
        };
        flying.speed = speed;
        flying.age += delta;
        if flying.age > FLIES || flying.age * speed.length() > weapon.range * 3.0 {
            shot.despawn();
        }
    }
}

/// A bolt of plasma arrives.
fn strike(world: &mut World, weapon: &MeltWeapon, target: Target, way: Vec3) {
    let radius = 0.75 * weapon.size.max(0.05);
    if target.melts {
        blast_rock(world, target.at + way * radius * 0.25, radius, weapon.power);
    }
    let scale = weapon.size.max(0.05).sqrt();
    effects::blast(world, target.at, target.normal, weapon.color(), scale);
    play(world, "explosion", target.at, weapon.volume, 1.25);
}

/// Cuts a crater at once, and leaves it glowing.
pub(super) fn blast_rock(world: &mut World, at: Vec3, radius: f32, power: f32) -> bool {
    let heat = Heat {
        melt: 1.3 * power.max(0.0),
        ..Heat::ball(at, radius, 3.0 * power.max(0.0))
    };
    real_melt::heat(world, &heat)
}

/// How long thermite burns, and how long its light and smoke need to go.
const BURNS: f32 = 6.0;
const DIES_DOWN: f32 = 4.0;

/// A charge of thermite sticks and catches fire.
fn land(world: &mut World, entity: Entity, weapon: MeltWeapon, target: Target) {
    let share = effects::share(world);
    let size = weapon.size.max(0.05).sqrt();
    world.entity_mut(entity).despawn_related::<Children>();
    let white = Vec3::new(1.0, 0.69, 0.38);
    let bits = EmitterSettings {
        lifetime: (0.4, 1.1).into(),
        ..effects::sparks(220.0 * share, 0.6, (2.0, 7.0))
    };
    let emitters = [
        emitter(world, entity, bits),
        emitter(world, entity, effects::glow(white, 0.55 * size, 4.0)),
        emitter(world, entity, effects::smoke(14.0 * share, 0.4, 0.9 * size)),
    ];
    let light = PointLight {
        color: Vec3::new(1.0, 0.45, 0.17),
        intensity: 9.0,
        range: 7.0,
    };
    let burning = Burning {
        weapon,
        normal: target.normal,
        age: 0.0,
        emitters,
    };
    let place = Transform {
        translation: target.at + target.normal * 0.03,
        rotation: effects::turn_to(target.normal),
        ..Default::default()
    };
    if let Some(noise) = world.resource::<Assets<Sound>>().find("heat beam") {
        let mut source = AudioSource::new(noise);
        (source.looping, source.volume, source.pitch) = (true, weapon.volume * 0.8, 1.5);
        source.falloff = Some(Falloff::default());
        if weapon.volume > 0.0 {
            world.entity_mut(entity).insert(source);
        }
    }
    let flash = target.at + target.normal * 0.3;
    effects::flash(world, flash, Vec3::new(1.0, 0.45, 0.13), 15.0, 5.0, 0.25);
    world
        .entity_mut(entity)
        .remove::<Flying>()
        .insert((burning, light, place));
}

fn burn(world: &mut World, delta: f32) {
    if delta <= 0.0 {
        return;
    }
    let mut all = world.query::<(Entity, &mut Burning, &Transform)>();
    let mut fires = Vec::new();
    for (entity, mut fire, place) in all.iter_mut(world) {
        fire.age += delta;
        fires.push((
            entity,
            fire.weapon,
            fire.normal,
            fire.age,
            fire.emitters,
            place.translation,
        ));
    }
    for (entity, weapon, normal, age, emitters, at) in fires {
        if age > BURNS + DIES_DOWN {
            world.try_despawn(entity).ok();
            continue;
        }
        let shine = world.resource_mut::<Luck>().between(0.75, 1.25);
        let left = (1.0 - (age - BURNS).max(0.0) / 1.5).max(0.0);
        set_light(world, entity, 9.0 * left * left * shine);
        if let Some(mut sound) = world.get_mut::<AudioSource>(entity) {
            sound.volume = weapon.volume * 0.8 * left;
            sound.paused = left <= 0.0;
        }
        if age >= BURNS {
            for part in emitters {
                if let Some(mut emitter) = world.get_mut::<ParticleEmitter>(part) {
                    emitter.stop();
                }
            }
            continue;
        }
        let radius = 0.4 * weapon.size.max(0.05);
        let heat = Heat {
            from: at + normal * 0.05,
            to: at - normal * radius * 1.2,
            radius,
            heat: 3.5 * weapon.power.max(0.0) * delta,
            end: 0.5,
            melt: 0.0,
        };
        if !real_melt::heat(world, &heat) {
            continue;
        }
        // Sinks into what is already gone below it.
        let below = real_melt::ray(world, at + normal * 0.05, -normal, 0.16);
        if below.is_none() {
            if let Some(mut place) = world.get_mut::<Transform>(entity) {
                place.translation -= normal * 0.25 * delta;
            }
        }
    }
}

/// Weapons move back a little with every shot. Only in the picture: where they
/// are belongs to the game.
fn kick(mut weapons: Query<(&Working, &mut GlobalTransform)>) {
    for (working, mut place) in &mut weapons {
        if working.kick > 0.0 {
            let back = Vec3::new(0.0, working.kick * 0.3, working.kick);
            place.0 *= Mat4::from_translation(back);
        }
    }
}
