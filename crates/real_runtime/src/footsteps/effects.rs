//! What footsteps look like: prints as thin pictures on the ground, and puffs.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use real_engine::prelude::*;
use real_engine::render::Vertex;
use real_particles::{presets, Burst, Curve, EmitterSettings, ParticleEmitter, Picture, Shape};

use super::ground::{Below, StepGround};
use super::FADES;

/// Prints that look the same share their material.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Look {
    /// In small steps, so that there are few of them.
    color: [u8; 3],
    alpha: u8,
    deep: bool,
}

impl Look {
    /// How a foot marks this ground, if it does. `wet` goes from 0 to 1.
    pub fn on(below: &Below, wet: f32) -> Option<Self> {
        let color = below.color;
        let (color, alpha, deep) = match below.kind {
            StepGround::Snow => (color * Vec3::new(0.26, 0.38, 0.62), 0.85, true),
            StepGround::Sand => (color * 0.3, 0.8, true),
            StepGround::Earth => (color * 0.18, 0.85, true),
            StepGround::Grass => (color * 0.12, 0.7, false),
            StepGround::Ice => (Vec3::new(0.10, 0.26, 0.40), 0.35, false),
            StepGround::Hard if wet > 0.0 => (color * 0.12, 0.75 * wet, false),
            StepGround::Hard | StepGround::Water => return None,
        };
        let steps = |part: f32| (part.clamp(0.0, 1.0).sqrt() * 24.0).round() as u8;
        Some(Self {
            color: color.to_array().map(steps),
            alpha: (alpha * 20.0) as u8,
            deep,
        })
    }
}

#[derive(Default)]
pub(super) struct Looks {
    made: Option<Made>,
    materials: HashMap<(Look, u32), Handle<Material>>,
}

#[derive(Clone, Copy)]
struct Made {
    soles: [Handle<Mesh>; 2],
    picture: Handle<Image>,
    bumps: Handle<Image>,
}

impl Looks {
    fn made(&mut self, world: &mut World) -> Made {
        *self.made.get_or_insert_with(|| {
            let mut meshes = world.resource_mut::<Assets<Mesh>>();
            let soles = [1.0, -1.0].map(|side| meshes.add(sole(side)));
            let mut images = world.resource_mut::<Assets<Image>>();
            let [picture, bumps] = pictures().map(|image| images.add(image));
            Made {
                soles,
                picture,
                bumps,
            }
        })
    }

    pub fn material(&mut self, world: &mut World, look: Look, faded: u32) -> Handle<Material> {
        let made = self.made(world);
        *self.materials.entry((look, faded)).or_insert_with(|| {
            let part = |byte: u8| (byte as f32 / 24.0).powi(2);
            let [r, g, b] = look.color.map(part);
            let left = 1.0 - faded as f32 / FADES as f32;
            let color = Vec4::new(r, g, b, look.alpha as f32 / 20.0 * left);
            let material = Material {
                texture: Some(made.picture),
                normal_texture: look.deep.then_some(made.bumps),
                transparency: Transparency::Blend,
                ..Material::lit(color).metallic_roughness(0.0, 0.95)
            };
            world.resource_mut::<Assets<Material>>().add(material)
        })
    }

    pub fn renderer(
        &mut self,
        world: &mut World,
        look: Look,
        faded: u32,
        left: bool,
    ) -> MeshRenderer {
        MeshRenderer {
            mesh: self.made(world).soles[left as usize],
            material: self.material(world, look, faded),
        }
    }
}

/// A flat piece one meter long whose toes point to -Z.
fn sole(side: f32) -> Mesh {
    let corner = |x: f32, z: f32| {
        let uv = Vec2::new(0.5 + x * side, z + 0.5);
        Vertex::new(Vec3::new(x * 0.5, 0.0, z), Vec3::Y, uv)
    };
    Mesh {
        vertices: vec![
            corner(-0.5, -0.5),
            corner(-0.5, 0.5),
            corner(0.5, 0.5),
            corner(0.5, -0.5),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
        ..Mesh::default()
    }
}

/// How deep a right shoe presses, from 0 to 1. X goes from -0.5 to 0.5 and Y
/// from the toes at 0 to the heel at 1.
fn depth(x: f32, y: f32) -> f32 {
    // The middle of a shoe bends inwards.
    let x = x + 0.05 * (y * PI).sin();
    let round = |middle: Vec2, size: Vec2| {
        let away = (Vec2::new(x, y) - middle) / size;
        (1.0 - away.length()) * size.min_element()
    };
    let front = round(Vec2::new(0.02, 0.30), Vec2::new(0.42, 0.31));
    let heel = round(Vec2::new(-0.02, 0.82), Vec2::new(0.36, 0.17));
    let middle = (0.27 - x.abs()).min(0.14 - (y - 0.62).abs());
    let inside = front.max(heel).max(middle - 0.03);
    let pressed = (inside / 0.07 + 0.35).clamp(0.0, 1.0);
    // Bars across the sole.
    let bars = 0.86 + 0.14 * (y * TAU * 9.0).sin();
    let is_middle = (y - 0.63).abs() < 0.07;
    pressed * bars * if is_middle { 0.8 } else { 1.0 }
}

/// The color with its shape, and the bumps for ground that gives way.
fn pictures() -> [Image; 2] {
    const WIDE: u32 = 64;
    const HIGH: u32 = 128;
    let at = |column: f32, row: f32| {
        let x = (column + 0.5) / WIDE as f32 - 0.5;
        depth(x * 1.05, (row + 0.5) / HIGH as f32)
    };
    let mut both = [Vec::new(), Vec::new()];
    for row in 0..HIGH {
        for column in 0..WIDE {
            let (x, y) = (column as f32, row as f32);
            let alpha = (at(x, y) * 255.0) as u8;
            both[0].extend([255, 255, 255, alpha]);
            // Deeper is darker, so the slope goes down into the print.
            let slope = Vec2::new(
                at(x + 1.0, y) - at(x - 1.0, y),
                at(x, y + 1.0) - at(x, y - 1.0),
            );
            let normal = Vec3::new(slope.x * 1.6, -slope.y * 1.6, 1.0).normalize();
            both[1].extend(
                (normal * 0.5 + 0.5)
                    .to_array()
                    .map(|part| (part * 255.0) as u8),
            );
            both[1].push(255);
        }
    }
    both.map(|rgba| Image {
        width: WIDE,
        height: HIGH,
        rgba,
        nearest: false,
    })
}

/// Throws up what lies on the ground. `strength` is about 1 for a landing, and
/// `speed` is where the feet go.
pub(crate) fn puff(world: &mut World, below: &Below, strength: f32, speed: Vec3, flat: bool) {
    let strength = strength * crate::melt::effects::share(world).max(0.5);
    if strength < 0.04 {
        return;
    }
    let count = |most: f32| (most * strength).round().max(1.0) as u32;
    let burst = |count: u32| {
        let burst = Burst { time: 0.0, count };
        (vec![burst], count)
    };
    let size = 0.5 + strength.min(1.2) * 0.4;
    let mut settings = match below.kind {
        StepGround::Hard | StepGround::Ice => return,
        StepGround::Water => {
            let (bursts, max_particles) = burst(count(26.0));
            EmitterSettings {
                bursts,
                max_particles,
                speed: (0.8, 1.6 + strength * 2.0).into(),
                size: (0.05, 0.13).into(),
                ..presets::splash()
            }
        }
        // Flat, bits of grass are lost in front of grass.
        StepGround::Grass if !flat => {
            let (bursts, max_particles) = burst(count(14.0));
            let own = below.color.max(Vec3::splat(0.02));
            EmitterSettings {
                bursts,
                max_particles,
                shape: Shape::Cone {
                    angle: 0.8,
                    radius: 0.16,
                },
                lifetime: (0.4, 0.9).into(),
                speed: (0.8, 2.6).into(),
                gravity: Vec3::new(0.0, -6.5, 0.0),
                drag: 1.6,
                size: (0.07, 0.14).into(),
                size_curve: Curve::new([(0.0, 1.0), (0.8, 0.9), (1.0, 0.0)]),
                spin: (-7.0, 7.0).into(),
                flutter: (3.0, 9.0).into(),
                picture: Picture::Paper,
                color: Curve::constant((own * 1.3).extend(1.0)),
                tints: vec![
                    Vec4::ONE,
                    Vec4::new(1.35, 1.2, 0.8, 1.0),
                    Vec4::new(0.7, 0.8, 0.7, 1.0),
                ],
                ..presets::dust()
            }
        }
        StepGround::Snow | StepGround::Sand | StepGround::Earth | StepGround::Grass => {
            let (bursts, max_particles) = burst(count(24.0));
            // What flies is dry, and lighter than the ground it comes from.
            let (color, alpha) = match below.kind {
                StepGround::Snow => (Vec3::new(0.80, 0.91, 1.0), 0.95),
                StepGround::Sand => (below.color * 1.3, 0.85),
                StepGround::Grass => (below.color.lerp(Vec3::new(1.0, 0.9, 0.62), 0.75), 0.7),
                _ => (below.color.lerp(Vec3::splat(0.35), 0.2) * 1.9, 0.8),
            };
            let color = color.min(Vec3::ONE);
            EmitterSettings {
                bursts,
                max_particles,
                color: Curve::new([
                    (0.0, color.extend(alpha)),
                    (0.4, color.extend(alpha * 0.6)),
                    (1.0, color.extend(0.0)),
                ]),
                ..presets::dust()
            }
        }
    };
    if flat {
        settings = settings.in_2d();
    } else {
        // It is thrown back a little.
        settings.wind -= speed * 0.12;
    }
    let scale = match below.kind {
        StepGround::Water => 1.0,
        StepGround::Grass if !flat => 1.0,
        _ => size,
    };
    // In 2D it is in front of the ground and behind the feet.
    let lift = if flat {
        Vec3::new(0.0, 0.03, -0.05)
    } else {
        Vec3::Y * 0.04
    };
    let place = Transform::from_translation(below.point + lift).with_scale(Vec3::splat(scale));
    world.spawn((ParticleEmitter::new(settings), place));
}
