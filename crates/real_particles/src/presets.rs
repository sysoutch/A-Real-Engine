//! Ready-made effects, sized for a world where one unit is a meter. Scale the
//! emitter's transform to resize them. For 2D, add
//! [`in_2d`](EmitterSettings::in_2d).

use real_engine::prelude::{srgb, Vec3, Vec4};

use crate::settings::{Blend, Burst, Curve, EmitterSettings, Shape, Space};

/// A name and what makes its settings.
pub type Preset = (&'static str, fn() -> EmitterSettings);

/// Every preset with its name, for editors and menus.
pub const ALL: [Preset; 7] = [
    ("fire", fire),
    ("smoke", smoke),
    ("sparks", sparks),
    ("explosion", explosion),
    ("snow", snow),
    ("magic", magic),
    ("dust", dust),
];

fn color(r: f32, g: f32, b: f32, opacity: f32) -> Vec4 {
    srgb(r, g, b).truncate().extend(opacity)
}

/// A campfire.
pub fn fire() -> EmitterSettings {
    EmitterSettings {
        rate: 110.0,
        prewarm: 1.5,
        max_particles: 250,
        shape: Shape::Cone {
            angle: 0.1,
            radius: 0.26,
        },
        lifetime: (0.5, 1.4).into(),
        speed: (1.0, 1.9).into(),
        gravity: Vec3::new(0.0, 2.0, 0.0),
        drag: 0.7,
        turbulence: 1.1,
        turbulence_size: 0.7,
        size: (0.32, 0.6).into(),
        size_curve: Curve::new([(0.0, 0.6), (0.15, 1.0), (1.0, 0.12)]),
        color: Curve::new([
            (0.0, color(1.0, 0.70, 0.30, 0.0)),
            (0.1, color(1.0, 0.66, 0.26, 0.45)),
            (0.45, color(1.0, 0.40, 0.09, 0.38)),
            (1.0, color(0.80, 0.12, 0.03, 0.0)),
        ]),
        brightness: (0.6, 1.0).into(),
        blend: Blend::Additive,
        ..Default::default()
    }
}

/// A rising column.
pub fn smoke() -> EmitterSettings {
    EmitterSettings {
        rate: 45.0,
        prewarm: 4.0,
        max_particles: 250,
        shape: Shape::Cone {
            angle: 0.2,
            radius: 0.15,
        },
        lifetime: (2.5, 4.5).into(),
        speed: (0.8, 1.4).into(),
        drag: 0.8,
        wind: Vec3::new(0.2, 0.75, 0.0),
        turbulence: 0.6,
        turbulence_size: 1.2,
        size: (0.45, 0.95).into(),
        size_curve: Curve::new([(0.0, 0.4), (1.0, 1.7)]),
        color: Curve::new([
            (0.0, color(0.38, 0.38, 0.41, 0.0)),
            (0.1, color(0.42, 0.42, 0.45, 0.6)),
            (0.5, color(0.54, 0.54, 0.57, 0.32)),
            (1.0, color(0.68, 0.68, 0.70, 0.0)),
        ]),
        brightness: (0.35, 1.3).into(),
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
        size: (0.03, 0.07).into(),
        stretch: 0.045,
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
        bursts: vec![Burst {
            time: 0.0,
            count: 220,
        }],
        duration: 0.1,
        looping: false,
        despawn_when_finished: true,
        max_particles: 220,
        shape: Shape::Sphere { radius: 0.3 },
        lifetime: (0.6, 1.9).into(),
        speed: (0.5, 7.5).into(),
        drag: 4.5,
        wind: Vec3::new(0.0, 0.7, 0.0),
        turbulence: 2.5,
        turbulence_size: 0.8,
        size: (0.35, 0.95).into(),
        size_curve: Curve::new([(0.0, 0.4), (0.12, 1.0), (1.0, 1.5)]),
        color: Curve::new([
            (0.0, color(1.0, 0.97, 0.80, 1.0)),
            (0.10, color(1.0, 0.80, 0.30, 0.95)),
            (0.24, color(0.98, 0.42, 0.08, 0.85)),
            (0.38, color(0.42, 0.19, 0.12, 0.6)),
            (0.55, color(0.24, 0.22, 0.22, 0.38)),
            (1.0, color(0.32, 0.31, 0.31, 0.0)),
        ]),
        brightness: (0.45, 1.15).into(),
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
        size: (0.10, 0.28).into(),
        size_curve: Curve::new([(0.0, 0.0), (0.2, 1.0), (0.6, 0.7), (1.0, 0.0)]),
        color: Curve::new([
            (0.0, color(0.45, 0.95, 1.0, 1.0)),
            (0.4, color(0.45, 0.55, 1.0, 1.0)),
            (1.0, color(0.85, 0.25, 1.0, 0.6)),
        ]),
        blend: Blend::Additive,
        ..Default::default()
    }
}

/// A single puff, for footsteps and landings, then despawns the entity.
pub fn dust() -> EmitterSettings {
    EmitterSettings {
        rate: 0.0,
        bursts: vec![Burst {
            time: 0.0,
            count: 45,
        }],
        duration: 0.1,
        looping: false,
        despawn_when_finished: true,
        max_particles: 45,
        shape: Shape::Cone {
            angle: 1.5,
            radius: 0.2,
        },
        lifetime: (0.6, 1.4).into(),
        speed: (0.6, 3.6).into(),
        drag: 4.0,
        wind: Vec3::new(0.0, 0.3, 0.0),
        size: (0.2, 0.5).into(),
        size_curve: Curve::new([(0.0, 0.5), (0.3, 1.0), (1.0, 1.6)]),
        color: Curve::new([
            (0.0, color(0.74, 0.65, 0.52, 0.6)),
            (0.4, color(0.76, 0.68, 0.56, 0.35)),
            (1.0, color(0.80, 0.73, 0.62, 0.0)),
        ]),
        brightness: (0.55, 1.1).into(),
        ..Default::default()
    }
}
