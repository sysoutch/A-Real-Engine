//! What hot weapons look like where they hit: sparks, flames, smoke, light and
//! glowing pieces.

use std::f32::consts::TAU;

use real_engine::prelude::*;
use real_particles::{
    Blend, Burst, Curve, EmitterSettings, ParticleEmitter, Picture, Shape, Space,
};
use real_physics::{Collider, RigidBody, Velocity};

/// A light that goes out and is gone.
#[derive(Component)]
pub(super) struct Flash {
    intensity: f32,
    seconds: f32,
    age: f32,
}

/// A hot piece of rock that cools down.
#[derive(Component)]
pub(super) struct Chunk {
    age: f32,
    life: f32,
}

/// So many pieces lie around at most.
const MOST_CHUNKS: usize = 60;
/// Seconds until a piece is dark.
const COOLS_IN: f32 = 3.5;
/// From white hot to cold.
const CHUNK_STEPS: usize = 10;

#[derive(Resource)]
struct Chunks([Handle<Material>; CHUNK_STEPS]);

/// How much of the particles a computer has to draw.
pub(crate) fn share(world: &World) -> f32 {
    match world.get_resource::<Quality>().map(|quality| quality.level) {
        Some(QualityLevel::Lowest) => 0.35,
        Some(QualityLevel::Low) => 0.5,
        Some(QualityLevel::Medium) => 0.75,
        _ => 1.0,
    }
}

/// Small random numbers, enough for effects.
#[derive(Resource, Default)]
pub(super) struct Luck(u32);

impl Luck {
    /// From 0 to 1.
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.next()
    }

    /// Somewhere in a ball around zero.
    pub fn ball(&mut self) -> Vec3 {
        let way = Vec3::new(
            self.between(-1.0, 1.0),
            self.between(-1.0, 1.0),
            self.between(-1.0, 1.0),
        );
        way.clamp_length_max(1.0)
    }
}

fn rgba(color: Vec3, opacity: f32) -> Vec4 {
    color.extend(opacity)
}

/// From one color to another, then gone.
fn fade(from: Vec3, to: Vec3, until: f32) -> Curve<Vec4> {
    Curve::new([
        (0.0, rgba(from, 1.0)),
        (until, rgba(from.lerp(to, until), 1.0)),
        (1.0, rgba(to, 0.0)),
    ])
}

const HOT: Vec3 = Vec3::new(1.0, 0.79, 0.32);
const RED: Vec3 = Vec3::new(1.0, 0.05, 0.003);

pub(super) fn sparks(rate: f32, angle: f32, speed: (f32, f32)) -> EmitterSettings {
    EmitterSettings {
        rate,
        autoplay: false,
        max_particles: 400,
        shape: Shape::Cone {
            angle,
            radius: 0.05,
        },
        lifetime: (0.25, 0.85).into(),
        speed: speed.into(),
        gravity: Vec3::new(0.0, -12.0, 0.0),
        size: (0.018, 0.045).into(),
        stretch: 0.045,
        color: fade(HOT, RED, 0.6),
        brightness: (1.5, 3.5).into(),
        blend: Blend::Additive,
        ..Default::default()
    }
}

pub(super) fn flames(rate: f32) -> EmitterSettings {
    let color = |r, g, b| Vec3::new(r, g, b);
    EmitterSettings {
        rate,
        autoplay: false,
        max_particles: 80,
        shape: Shape::Cone {
            angle: 1.1,
            radius: 0.1,
        },
        lifetime: (0.3, 0.6).into(),
        speed: (0.2, 0.9).into(),
        wind: Vec3::new(0.0, 1.7, 0.0),
        drag: 3.0,
        turbulence: 1.5,
        turbulence_size: 0.7,
        size: (0.18, 0.42).into(),
        size_curve: Curve::new([(0.0, 0.6), (0.3, 1.0), (1.0, 0.2)]),
        rotation: (0.0, TAU).into(),
        picture: Picture::Cloud,
        color: Curve::new([
            (0.0, rgba(color(1.0, 0.69, 0.26), 0.0)),
            (0.1, rgba(color(1.0, 0.5, 0.12), 0.7)),
            (0.4, rgba(color(1.0, 0.14, 0.008), 0.35)),
            (0.85, rgba(color(0.25, 0.014, 0.001), 0.0)),
        ]),
        blend: Blend::Additive,
        soft: 0.15,
        ..Default::default()
    }
}

/// `gray` is how bright it is, `size` how large in the end.
pub(super) fn smoke(rate: f32, gray: f32, size: f32) -> EmitterSettings {
    let color = Vec3::splat(gray);
    EmitterSettings {
        rate,
        autoplay: false,
        max_particles: 70,
        shape: Shape::Sphere { radius: 0.12 },
        lifetime: (1.8, 3.4).into(),
        speed: (0.1, 0.4).into(),
        wind: Vec3::new(0.18, 1.1, 0.0),
        drag: 2.0,
        turbulence: 0.5,
        size: (size * 0.35, size * 0.7).into(),
        size_curve: Curve::new([(0.0, 0.5), (1.0, 2.6)]),
        rotation: (0.0, TAU).into(),
        spin: (-0.5, 0.5).into(),
        picture: Picture::Cloud,
        color: Curve::new([
            (0.0, rgba(color, 0.0)),
            (0.15, rgba(color, 0.5)),
            (1.0, rgba(color * 1.4, 0.0)),
        ]),
        brightness: (0.7, 1.1).into(),
        soft: 0.4,
        light: Curve::constant(0.8),
        ..Default::default()
    }
}

/// A ball of light that stays where its object is.
pub(super) fn glow(color: Vec3, size: f32, bright: f32) -> EmitterSettings {
    EmitterSettings {
        rate: 50.0,
        prewarm: 0.1,
        max_particles: 12,
        space: Space::Local,
        lifetime: 0.09.into(),
        speed: 0.0.into(),
        size: (size * 0.8, size * 1.15).into(),
        rotation: (0.0, TAU).into(),
        color: Curve::new([
            (0.0, rgba(color, 0.0)),
            (0.3, rgba(color, 0.5)),
            (1.0, rgba(color, 0.0)),
        ]),
        brightness: bright.into(),
        blend: Blend::Additive,
        ..Default::default()
    }
}

/// What something fast leaves behind in the air for a moment.
pub(super) fn trail(color: Vec3, size: f32, seconds: f32) -> EmitterSettings {
    EmitterSettings {
        rate: 260.0,
        max_particles: 90,
        lifetime: seconds.into(),
        speed: 0.0.into(),
        size: size.into(),
        size_curve: Curve::new([(0.0, 1.0), (1.0, 0.1)]),
        color: fade(color, color, 0.3),
        blend: Blend::Additive,
        ..Default::default()
    }
}

/// Shows an effect once. `scale` makes all of it larger, its speed too.
fn once(
    world: &mut World,
    at: Vec3,
    up: Vec3,
    scale: f32,
    mut settings: EmitterSettings,
    count: f32,
) {
    settings.rate = 0.0;
    settings.autoplay = true;
    settings.duration = 0.1;
    settings.bursts = vec![Burst {
        time: 0.0,
        count: (count.round() as u32).max(1),
    }];
    let place = Transform {
        translation: at,
        rotation: turn_to(up),
        scale: Vec3::splat(scale),
    };
    world.spawn((place, ParticleEmitter::new(settings.once())));
}

/// Turns up into this direction.
pub(super) fn turn_to(way: Vec3) -> Quat {
    Quat::from_rotation_arc(Vec3::Y, way.normalize_or(Vec3::Y))
}

pub(super) fn flash(
    world: &mut World,
    at: Vec3,
    color: Vec3,
    intensity: f32,
    range: f32,
    seconds: f32,
) {
    world.spawn((
        Transform::from_translation(at),
        PointLight {
            color,
            intensity,
            range,
        },
        Flash {
            intensity,
            seconds,
            age: 0.0,
        },
    ));
}

/// Flash, fireball, sparks, smoke and hot pieces.
pub(super) fn blast(world: &mut World, at: Vec3, normal: Vec3, color: Vec3, scale: f32) {
    let share = share(world);
    let warm = color.lerp(Vec3::new(1.0, 0.32, 0.07), 0.5);
    flash(
        world,
        at + normal * 0.5 * scale,
        warm,
        40.0 * scale,
        9.0 * scale,
        0.5,
    );

    let core = EmitterSettings {
        lifetime: (0.08, 0.18).into(),
        speed: (0.0, 0.5).into(),
        size: (1.2, 2.0).into(),
        color: fade(color.lerp(Vec3::ONE, 0.4), color, 0.2),
        brightness: 2.0.into(),
        blend: Blend::Additive,
        soft: 0.3,
        ..Default::default()
    };
    once(world, at, normal, scale, core, 5.0);

    let fire = EmitterSettings {
        shape: Shape::Cone {
            angle: 1.3,
            radius: 0.15,
        },
        lifetime: (0.35, 0.8).into(),
        speed: (1.0, 4.0).into(),
        drag: 1.5,
        gravity: Vec3::new(0.0, 2.9, 0.0),
        size: (0.5, 1.2).into(),
        size_curve: Curve::new([(0.0, 0.5), (0.3, 1.0), (1.0, 1.4)]),
        rotation: (0.0, TAU).into(),
        spin: (-1.0, 1.0).into(),
        picture: Picture::Cloud,
        color: Curve::new([
            (0.0, rgba(Vec3::new(1.0, 0.6, 0.21), 0.9)),
            (0.3, rgba(Vec3::new(1.0, 0.2, 0.02), 0.6)),
            (1.0, rgba(Vec3::new(0.3, 0.008, 0.001), 0.0)),
        ]),
        brightness: (0.9, 1.6).into(),
        blend: Blend::Additive,
        soft: 0.3,
        ..Default::default()
    };
    once(world, at, normal, scale, fire, 18.0 * share);

    let bits = EmitterSettings {
        lifetime: (0.4, 1.3).into(),
        gravity: Vec3::new(0.0, -13.7, 0.0),
        ..sparks(0.0, 1.3, (4.0, 14.0))
    };
    once(world, at, normal, scale, bits, 90.0 * share);

    let cloud = EmitterSettings {
        lifetime: (2.0, 4.0).into(),
        speed: (0.5, 1.5).into(),
        shape: Shape::Cone {
            angle: 1.3,
            radius: 0.15,
        },
        ..smoke(0.0, 0.06, 1.6)
    };
    once(world, at, normal, scale, cloud, 10.0 * share);

    chunks(
        world,
        at + normal * 0.15 * scale,
        normal * 6.0 * scale,
        0.07 * scale,
        8.0 * share,
    );
}

/// Hot pieces that fly off, fall down and cool.
pub(super) fn chunks(world: &mut World, at: Vec3, way: Vec3, size: f32, count: f32) {
    let there = world.query::<&Chunk>().iter(world).count();
    let count = (count.round() as usize).min(MOST_CHUNKS.saturating_sub(there));
    if count == 0 {
        return;
    }
    let materials = chunk_materials(world);
    let shapes = world.resource::<Assets<Mesh>>();
    let Some(mesh) = shapes.find("rock").or_else(|| shapes.find("cube")) else {
        return;
    };
    for _ in 0..count {
        let mut luck = world.resource_mut::<Luck>();
        let wide = size * luck.between(0.5, 1.4);
        let scale = Vec3::new(1.0, luck.between(0.5, 1.0), luck.between(0.6, 1.2)) * wide;
        let speed = way.length().max(0.5);
        let way = (way / speed + Vec3::Y * 0.7 + luck.ball() * 0.9).normalize_or(Vec3::Y);
        let place = Transform {
            translation: at + luck.ball() * 0.1,
            rotation: Quat::from_scaled_axis(luck.ball() * 3.0),
            scale,
        };
        let velocity = Velocity {
            linear: way * speed * luck.between(0.4, 1.0),
            angular: luck.ball() * 15.0,
        };
        let life = luck.between(5.0, 8.0);
        world.spawn((
            place,
            velocity,
            RigidBody::dynamic(),
            Collider::cuboid(Vec3::splat(0.9)).with_layers(CHUNK_LAYER, !CHUNK_LAYER),
            MeshRenderer {
                mesh,
                material: materials[0],
            },
            Chunk { age: 0.0, life },
        ));
    }
}

/// Pieces do not push each other, which would cost much for so little.
pub(super) const CHUNK_LAYER: u32 = 1 << 31;

fn chunk_materials(world: &mut World) -> [Handle<Material>; CHUNK_STEPS] {
    if let Some(known) = world.get_resource::<Chunks>() {
        return known.0;
    }
    let made = std::array::from_fn(|step| {
        let heat = 1.0 - step as f32 / (CHUNK_STEPS - 1) as f32;
        let mut material = Material::lit(srgb(0.24, 0.22, 0.21));
        let glow = Vec3::new(0.3, 0.004, 0.0).lerp(Vec3::new(3.2, 0.8, 0.12), heat * heat);
        material.emissive = glow * heat;
        world.resource_mut::<Assets<Material>>().add(material)
    });
    world.insert_resource(Chunks(made));
    made
}

/// Lets flashes go out and pieces cool down.
pub(super) fn go_on(world: &mut World, delta: f32) {
    let mut done = Vec::new();
    let mut flashes = world.query::<(Entity, &mut Flash, &mut PointLight)>();
    for (entity, mut flash, mut light) in flashes.iter_mut(world) {
        flash.age += delta / flash.seconds;
        light.intensity = flash.intensity * (1.0 - flash.age).max(0.0).powi(2);
        if flash.age >= 1.0 {
            done.push(entity);
        }
    }
    if let Some(materials) = world.get_resource::<Chunks>().map(|chunks| chunks.0) {
        let mut pieces = world.query::<(Entity, &mut Chunk, &mut MeshRenderer, &mut Transform)>();
        for (entity, mut chunk, mut renderer, mut place) in pieces.iter_mut(world) {
            chunk.age += delta;
            let step = (chunk.age / COOLS_IN * CHUNK_STEPS as f32) as usize;
            let material = materials[step.min(CHUNK_STEPS - 1)];
            if renderer.material != material {
                renderer.material = material;
            }
            // Gets small at the end instead of vanishing.
            if chunk.age > chunk.life {
                place.scale *= 1.0 - (delta * 6.0).min(0.9);
            }
            if chunk.age > chunk.life + 0.6 {
                done.push(entity);
            }
        }
    }
    for entity in done {
        world.try_despawn(entity).ok();
    }
}
