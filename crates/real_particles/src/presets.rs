//! Ready-made effects, sized for a world where one unit is a meter. Scale the
//! emitter's transform to resize them. For 2D, add
//! [`in_2d`](EmitterSettings::in_2d).

use std::f32::consts::{PI, TAU};

use real_engine::prelude::{srgb, Vec3, Vec4};

use crate::pictures::Picture;
use crate::settings::{Blend, Burst, Curve, EmitterSettings, Shape, Space};

/// A name and what makes its settings.
pub type Preset = (&'static str, fn() -> EmitterSettings);

/// Every preset with its name, for editors and menus.
pub const ALL: [Preset; 12] = [
    ("fire", fire),
    ("embers", embers),
    ("smoke", smoke),
    ("sparks", sparks),
    ("explosion", explosion),
    ("snow", snow),
    ("rain", rain),
    ("splash", splash),
    ("magic", magic),
    ("glitter", glitter),
    ("confetti", confetti),
    ("dust", dust),
];

fn color(r: f32, g: f32, b: f32, opacity: f32) -> Vec4 {
    srgb(r, g, b).truncate().extend(opacity)
}

/// A campfire.
pub fn fire() -> EmitterSettings {
    EmitterSettings {
        rate: 46.0,
        prewarm: 1.5,
        max_particles: 120,
        shape: Shape::Cone {
            angle: 0.12,
            radius: 0.2,
        },
        lifetime: (0.45, 1.05).into(),
        speed: (0.7, 1.5).into(),
        gravity: Vec3::new(0.0, 1.5, 0.0),
        drag: 0.8,
        turbulence: 0.9,
        turbulence_size: 0.8,
        size: (0.65, 1.2).into(),
        size_curve: Curve::new([(0.0, 0.55), (0.25, 1.0), (1.0, 0.45)]),
        rotation: (-0.28, 0.28).into(),
        spin: (-0.5, 0.5).into(),
        picture: Picture::Flame,
        mirror: true,
        color: Curve::new([
            (0.0, color(1.0, 0.78, 0.36, 0.0)),
            (0.12, color(1.0, 0.70, 0.26, 0.6)),
            (0.45, color(1.0, 0.42, 0.09, 0.5)),
            (0.8, color(0.85, 0.16, 0.03, 0.22)),
            (1.0, color(0.5, 0.05, 0.02, 0.0)),
        ]),
        brightness: (0.65, 1.0).into(),
        blend: Blend::Additive,
        soft: 0.25,
        ..Default::default()
    }
}

/// Glowing bits that a fire carries up.
pub fn embers() -> EmitterSettings {
    EmitterSettings {
        rate: 14.0,
        prewarm: 3.0,
        max_particles: 80,
        shape: Shape::Cone {
            angle: 0.35,
            radius: 0.25,
        },
        lifetime: (1.4, 3.2).into(),
        speed: (0.6, 1.8).into(),
        gravity: Vec3::new(0.0, 0.9, 0.0),
        drag: 0.9,
        wind: Vec3::new(0.25, 0.3, 0.0),
        turbulence: 2.4,
        turbulence_size: 0.9,
        size: (0.025, 0.06).into(),
        size_curve: Curve::new([(0.0, 1.0), (0.7, 0.7), (1.0, 0.0)]),
        color: Curve::new([
            (0.0, color(1.0, 0.85, 0.5, 1.0)),
            (0.4, color(1.0, 0.5, 0.12, 1.0)),
            (1.0, color(0.8, 0.12, 0.02, 0.6)),
        ]),
        blend: Blend::Additive,
        ..Default::default()
    }
}

/// A rising column.
pub fn smoke() -> EmitterSettings {
    EmitterSettings {
        rate: 26.0,
        prewarm: 5.0,
        max_particles: 160,
        shape: Shape::Cone {
            angle: 0.2,
            radius: 0.15,
        },
        lifetime: (2.8, 5.0).into(),
        speed: (0.8, 1.4).into(),
        drag: 0.8,
        wind: Vec3::new(0.2, 0.75, 0.0),
        turbulence: 0.6,
        turbulence_size: 1.2,
        size: (0.7, 1.2).into(),
        size_curve: Curve::new([(0.0, 0.35), (0.4, 1.1), (1.0, 2.1)]),
        rotation: (0.0, TAU).into(),
        spin: (-0.35, 0.35).into(),
        picture: Picture::Cloud,
        color: Curve::new([
            (0.0, color(0.40, 0.40, 0.42, 0.0)),
            (0.1, color(0.44, 0.44, 0.46, 0.75)),
            (0.5, color(0.58, 0.58, 0.60, 0.42)),
            (1.0, color(0.72, 0.72, 0.74, 0.0)),
        ]),
        brightness: (0.7, 1.1).into(),
        soft: 0.6,
        light: Curve::constant(1.0),
        ..Default::default()
    }
}

/// A fountain of hot metal, as from a grinder or a broken cable.
pub fn sparks() -> EmitterSettings {
    EmitterSettings {
        rate: 260.0,
        prewarm: 1.5,
        max_particles: 500,
        shape: Shape::Cone {
            angle: 0.5,
            radius: 0.02,
        },
        lifetime: (0.5, 1.4).into(),
        speed: (2.5, 6.5).into(),
        gravity: Vec3::new(0.0, -7.5, 0.0),
        drag: 0.5,
        size: (0.025, 0.055).into(),
        stretch: 0.06,
        size_curve: Curve::new([(0.0, 1.0), (0.6, 0.75), (1.0, 0.2)]),
        color: Curve::new([
            (0.0, color(1.0, 0.97, 0.80, 1.0)),
            (0.25, color(1.0, 0.82, 0.40, 1.0)),
            (0.65, color(1.0, 0.50, 0.12, 1.0)),
            (1.0, color(0.9, 0.20, 0.03, 0.0)),
        ]),
        blend: Blend::Additive,
        ..Default::default()
    }
}

/// A single fireball that cools into smoke, then despawns the entity.
pub fn explosion() -> EmitterSettings {
    EmitterSettings {
        rate: 0.0,
        bursts: vec![
            Burst {
                time: 0.0,
                count: 70,
            },
            Burst {
                time: 0.06,
                count: 40,
            },
        ],
        duration: 0.1,
        looping: false,
        despawn_when_finished: true,
        max_particles: 110,
        shape: Shape::Sphere { radius: 0.35 },
        lifetime: (0.7, 2.4).into(),
        speed: (0.6, 8.5).into(),
        drag: 4.8,
        wind: Vec3::new(0.0, 0.8, 0.0),
        turbulence: 2.2,
        turbulence_size: 0.9,
        size: (0.8, 1.7).into(),
        size_curve: Curve::new([(0.0, 0.3), (0.1, 1.0), (1.0, 1.7)]),
        rotation: (0.0, TAU).into(),
        spin: (-0.9, 0.9).into(),
        picture: Picture::Cloud,
        color: Curve::new([
            (0.0, color(1.0, 0.98, 0.86, 1.0)),
            (0.07, color(1.0, 0.86, 0.42, 1.0)),
            (0.17, color(1.0, 0.52, 0.12, 0.95)),
            (0.28, color(0.62, 0.20, 0.07, 0.85)),
            (0.42, color(0.27, 0.23, 0.22, 0.65)),
            (1.0, color(0.40, 0.39, 0.39, 0.0)),
        ]),
        brightness: (0.65, 1.1).into(),
        soft: 0.5,
        // Fire shines by itself, and the smoke it turns into does not.
        light: Curve::new([(0.2, 0.0), (0.42, 1.0)]),
        ..Default::default()
    }
}

/// Falls from a flat 12 by 12 area. Place the emitter above the view.
pub fn snow() -> EmitterSettings {
    EmitterSettings {
        rate: 90.0,
        prewarm: 8.0,
        max_particles: 900,
        shape: Shape::Box {
            size: Vec3::new(12.0, 0.5, 12.0),
        },
        lifetime: (7.0, 9.0).into(),
        speed: 0.0.into(),
        drag: 2.0,
        wind: Vec3::new(0.25, -0.9, 0.0),
        turbulence: 0.7,
        turbulence_size: 2.5,
        size: (0.05, 0.13).into(),
        color: Curve::new([
            (0.0, color(0.95, 0.97, 1.0, 0.0)),
            (0.08, color(0.95, 0.97, 1.0, 0.95)),
            (0.85, color(0.95, 0.97, 1.0, 0.95)),
            (1.0, color(0.95, 0.97, 1.0, 0.0)),
        ]),
        soft: 0.1,
        ..Default::default()
    }
}

/// Falls from a flat 12 by 12 area, 9 meters deep. Place the emitter that far
/// above the ground.
pub fn rain() -> EmitterSettings {
    EmitterSettings {
        rate: 700.0,
        prewarm: 1.2,
        max_particles: 900,
        shape: Shape::Box {
            size: Vec3::new(12.0, 0.5, 12.0),
        },
        lifetime: (0.75, 0.85).into(),
        speed: (-12.0, -10.5).into(),
        wind: Vec3::ZERO,
        size: (0.012, 0.02).into(),
        stretch: 0.045,
        color: Curve::constant(color(0.80, 0.88, 0.96, 0.42)),
        ..Default::default()
    }
}

/// Drops that jump out of water, then despawns the entity.
pub fn splash() -> EmitterSettings {
    EmitterSettings {
        rate: 0.0,
        bursts: vec![Burst {
            time: 0.0,
            count: 90,
        }],
        duration: 0.1,
        looping: false,
        despawn_when_finished: true,
        max_particles: 90,
        shape: Shape::Cone {
            angle: 0.55,
            radius: 0.3,
        },
        lifetime: (0.5, 1.1).into(),
        speed: (1.5, 5.5).into(),
        gravity: Vec3::new(0.0, -9.0, 0.0),
        drag: 0.4,
        size: (0.05, 0.16).into(),
        stretch: 0.03,
        size_curve: Curve::new([(0.0, 1.0), (1.0, 0.45)]),
        color: Curve::new([
            (0.0, color(0.94, 0.98, 1.0, 0.95)),
            (0.7, color(0.80, 0.93, 0.98, 0.8)),
            (1.0, color(0.75, 0.90, 0.96, 0.0)),
        ]),
        ..Default::default()
    }
}

/// Glowing motes that rise from a ring and follow the emitter.
pub fn magic() -> EmitterSettings {
    EmitterSettings {
        rate: 60.0,
        prewarm: 2.0,
        max_particles: 200,
        shape: Shape::Circle { radius: 0.7 },
        from_edge: true,
        space: Space::Local,
        lifetime: (1.2, 2.2).into(),
        speed: (-0.3, 0.1).into(),
        gravity: Vec3::new(0.0, 0.7, 0.0),
        drag: 0.5,
        turbulence: 0.9,
        turbulence_size: 1.0,
        size: (0.18, 0.48).into(),
        size_curve: Curve::new([(0.0, 0.0), (0.2, 1.0), (0.6, 0.7), (1.0, 0.0)]),
        picture: Picture::Star,
        color: Curve::new([
            (0.0, color(0.45, 0.95, 1.0, 1.0)),
            (0.4, color(0.45, 0.55, 1.0, 1.0)),
            (1.0, color(0.85, 0.25, 1.0, 0.6)),
        ]),
        blend: Blend::Additive,
        ..Default::default()
    }
}

/// Golden glints that pop up and fade, for something worth picking up.
pub fn glitter() -> EmitterSettings {
    EmitterSettings {
        rate: 0.0,
        bursts: vec![Burst {
            time: 0.0,
            count: 26,
        }],
        duration: 0.1,
        looping: false,
        despawn_when_finished: true,
        max_particles: 26,
        shape: Shape::Sphere { radius: 0.25 },
        lifetime: (0.45, 1.0).into(),
        speed: (1.0, 3.4).into(),
        gravity: Vec3::new(0.0, -1.2, 0.0),
        drag: 3.2,
        size: (0.2, 0.55).into(),
        size_curve: Curve::new([(0.0, 0.2), (0.2, 1.0), (0.5, 0.55), (0.7, 0.9), (1.0, 0.0)]),
        spin: (-1.2, 1.2).into(),
        picture: Picture::Star,
        color: Curve::new([
            (0.0, color(1.0, 0.97, 0.80, 1.0)),
            (0.5, color(1.0, 0.80, 0.30, 1.0)),
            (1.0, color(1.0, 0.55, 0.10, 0.4)),
        ]),
        blend: Blend::Additive,
        ..Default::default()
    }
}

/// Colored paper thrown into the air, for a win.
pub fn confetti() -> EmitterSettings {
    EmitterSettings {
        rate: 0.0,
        bursts: vec![Burst {
            time: 0.0,
            count: 90,
        }],
        duration: 0.1,
        looping: false,
        despawn_when_finished: true,
        max_particles: 90,
        shape: Shape::Cone {
            angle: 0.6,
            radius: 0.1,
        },
        lifetime: (2.2, 3.8).into(),
        speed: (3.0, 11.0).into(),
        gravity: Vec3::new(0.0, -4.0, 0.0),
        drag: 1.9,
        turbulence: 2.0,
        turbulence_size: 1.4,
        size: (0.09, 0.16).into(),
        rotation: (0.0, TAU).into(),
        spin: (-9.0, 9.0).into(),
        flutter: (4.0, 11.0).into(),
        picture: Picture::Paper,
        color: Curve::new([
            (0.0, Vec4::ONE),
            (0.85, Vec4::ONE),
            (1.0, Vec4::new(1.0, 1.0, 1.0, 0.0)),
        ]),
        tints: vec![
            color(0.95, 0.26, 0.30, 1.0),
            color(1.0, 0.76, 0.18, 1.0),
            color(0.25, 0.78, 0.46, 1.0),
            color(0.22, 0.58, 0.96, 1.0),
            color(0.78, 0.38, 0.92, 1.0),
        ],
        ..Default::default()
    }
}

/// A single puff, for footsteps and landings, then despawns the entity.
pub fn dust() -> EmitterSettings {
    EmitterSettings {
        rate: 0.0,
        bursts: vec![Burst {
            time: 0.0,
            count: 22,
        }],
        duration: 0.1,
        looping: false,
        despawn_when_finished: true,
        max_particles: 22,
        shape: Shape::Cone {
            angle: PI * 0.48,
            radius: 0.2,
        },
        lifetime: (0.6, 1.5).into(),
        speed: (0.6, 3.6).into(),
        drag: 4.0,
        wind: Vec3::new(0.0, 0.3, 0.0),
        size: (0.35, 0.8).into(),
        size_curve: Curve::new([(0.0, 0.4), (0.3, 1.0), (1.0, 1.7)]),
        rotation: (0.0, TAU).into(),
        spin: (-0.8, 0.8).into(),
        picture: Picture::Cloud,
        color: Curve::new([
            (0.0, color(0.74, 0.65, 0.52, 0.7)),
            (0.4, color(0.76, 0.68, 0.56, 0.42)),
            (1.0, color(0.80, 0.73, 0.62, 0.0)),
        ]),
        brightness: (0.75, 1.1).into(),
        soft: 0.3,
        light: Curve::constant(1.0),
        ..Default::default()
    }
}
