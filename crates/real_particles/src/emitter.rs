use std::f32::consts::TAU;

use bevy_ecs::prelude::*;
use real_engine::glam::{Mat3, Mat4, Vec3, Vec4};
use real_engine::prelude::{Billboard, Handle, Image, Transform};
use serde::{Deserialize, Serialize};

use crate::pictures::{ParticlePictures, KINDS};
use crate::settings::{Blend, EmitterSettings, Flipbook, FlipbookPlay, Shape, Space, Span};

const PREWARM_STEP: f32 = 1.0 / 30.0;

/// Emits particles in 2D or 3D. Only the settings are saved in scenes.
#[derive(Component, Debug, Clone, Default, Serialize, Deserialize)]
#[require(Transform)]
#[serde(transparent)]
pub struct ParticleEmitter {
    pub settings: EmitterSettings,
    /// `None` uses the picture in the settings.
    #[serde(skip)]
    pub image: Option<Handle<Image>>,
    #[serde(skip)]
    state: State,
}

#[derive(Debug, Clone, Default)]
struct State {
    /// False until the first frame, and after a restart.
    ready: bool,
    playing: bool,
    /// Whether emission has ever begun.
    started: bool,
    /// Seconds into the current cycle.
    time: f32,
    /// Fraction of a particle left over from the last frame.
    carry: f32,
    /// Seconds simulated, which moves the turbulence.
    clock: f32,
    origin: Option<Vec3>,
    random: Random,
    /// Oldest first. The order is kept, because it decides which particle is
    /// on top in 2D.
    particles: Vec<Particle>,
}

#[derive(Debug, Clone)]
struct Particle {
    /// In world or emitter space, depending on the settings.
    position: Vec3,
    velocity: Vec3,
    age: f32,
    lifetime: f32,
    size: f32,
    brightness: f32,
    rotation: f32,
    spin: f32,
    flutter: f32,
    /// Random, in 0..1.
    variation: f32,
}

impl From<EmitterSettings> for ParticleEmitter {
    fn from(settings: EmitterSettings) -> Self {
        Self::new(settings)
    }
}

impl ParticleEmitter {
    pub fn new(settings: EmitterSettings) -> Self {
        Self {
            settings,
            ..Self::default()
        }
    }

    pub fn with_image(mut self, image: Handle<Image>) -> Self {
        self.image = Some(image);
        self
    }

    /// Begins a new cycle and keeps the particles that are alive. Does nothing
    /// if the emitter is already playing.
    pub fn start(&mut self) {
        if !self.state.playing {
            self.state.playing = true;
            self.state.started = true;
            self.state.time = 0.0;
            self.state.carry = 0.0;
        }
    }

    /// Stops emitting. Particles that are alive finish normally.
    pub fn stop(&mut self) {
        self.state.playing = false;
        // Also cancels an autoplay that has not happened yet.
        self.state.started = true;
    }

    /// Removes all particles and plays from the beginning, with the same
    /// random numbers as the first time.
    pub fn restart(&mut self) {
        self.state.particles.clear();
        self.state = State {
            particles: std::mem::take(&mut self.state.particles),
            playing: true,
            started: true,
            ..State::default()
        };
    }

    pub fn is_playing(&self) -> bool {
        self.state.playing
    }

    /// Emission has ended and all particles are gone.
    pub fn is_finished(&self) -> bool {
        self.state.started && !self.state.playing && self.state.particles.is_empty()
    }

    pub fn particle_count(&self) -> usize {
        self.state.particles.len()
    }

    pub(crate) fn update(&mut self, delta: f32, placement: &Placement, entity_seed: u64) {
        if !self.state.ready {
            self.state.ready = true;
            self.state.random = Random(self.settings.seed.unwrap_or(entity_seed));
            if self.settings.autoplay && !self.state.started {
                self.start();
            }
            if self.state.playing {
                let steps = (self.settings.prewarm.clamp(0.0, 60.0) / PREWARM_STEP) as u32;
                for _ in 0..steps {
                    self.step(PREWARM_STEP, placement);
                }
            }
        }
        self.step(delta, placement);
    }

    fn step(&mut self, delta: f32, placement: &Placement) {
        let Self {
            settings, state, ..
        } = self;
        let origin = placement.matrix.w_axis.truncate();
        let moved = origin - state.origin.replace(origin).unwrap_or(origin);
        if delta <= 0.0 {
            return;
        }

        state.clock += delta;
        let clock = state.clock;
        let forces = Forces::new(settings, placement);
        state.particles.retain_mut(|particle| {
            particle.age += delta;
            if particle.age >= particle.lifetime {
                return false;
            }
            forces.advance(particle, delta, clock);
            true
        });

        let rate = if settings.rate.is_finite() {
            settings.rate.max(0.0)
        } else {
            0.0
        };
        let duration = settings.duration.max(0.001);
        let mut remaining = delta;
        while state.playing && remaining > 0.0 {
            let start = state.time;
            let left = (duration - start).max(0.0);
            let completes = left <= remaining;
            let (step, end) = if completes {
                (left, duration)
            } else {
                (remaining, start + remaining)
            };

            // `late` is how long before the end of the frame a particle appears.
            // Spreading them out avoids clumps, most visibly on moving emitters.
            let spawn = |state: &mut State, late: f32| {
                if state.particles.len() >= settings.max_particles as usize {
                    return false;
                }
                let late = late.clamp(0.0, delta);
                let mut particle = create(settings, placement, &mut state.random);
                if settings.space == Space::World {
                    particle.position -= moved * (late / delta);
                }
                particle.age = late;
                if late < particle.lifetime {
                    forces.advance(&mut particle, late, clock);
                    state.particles.push(particle);
                }
                true
            };

            let total = state.carry + rate * step;
            for index in 1..=total as u32 {
                let after = (index as f32 - state.carry) / rate;
                if !spawn(state, remaining - after) {
                    break;
                }
            }
            state.carry = total.fract();
            for burst in &settings.bursts {
                if (start..end).contains(&burst.time) {
                    for _ in 0..burst.count {
                        if !spawn(state, remaining - (burst.time - start)) {
                            break;
                        }
                    }
                }
            }

            remaining -= step;
            state.time = end;
            if completes {
                state.time = 0.0;
                state.playing = settings.looping;
            }
        }
    }

    pub(crate) fn draw(
        &self,
        placement: &Placement,
        pictures: &ParticlePictures,
        billboards: &mut Vec<Billboard>,
    ) {
        let settings = &self.settings;
        let image = Some(self.image.unwrap_or(pictures.get(settings.picture)));
        // Pictures of our own may come in several kinds.
        let book = settings.flipbook.or_else(|| {
            let kinds = self.image.is_none() && settings.picture.has_kinds();
            kinds.then_some(Flipbook {
                columns: KINDS,
                rows: KINDS,
                play: FlipbookPlay::RandomFrame,
            })
        });
        let local = settings.space == Space::Local;
        let turn = if local && settings.flat {
            placement.axes.x_axis.y.atan2(placement.axes.x_axis.x)
        } else {
            0.0
        };
        let scale = if local { placement.scale } else { 1.0 };
        let scale_of_world = placement.scale;

        billboards.extend(self.state.particles.iter().filter_map(|particle| {
            let time = particle.age / particle.lifetime;
            let color = settings.color.sample(time).unwrap_or(Vec4::ONE);
            let size = particle.size * scale * settings.size_curve.sample(time).unwrap_or(1.0);
            if color.w <= 0.0 || size <= 0.0 {
                return None;
            }
            let mut position = particle.position;
            if local {
                position = placement.matrix.transform_point3(position);
            }
            if settings.flat {
                position.z = placement.matrix.w_axis.z;
            }
            let mut stretch = particle.velocity * settings.stretch;
            if local {
                stretch = placement.matrix.transform_vector3(stretch);
            }
            let mut region = book.map_or(Vec4::new(0.0, 0.0, 1.0, 1.0), |book| {
                region(&book, particle)
            });
            // Its own random number, spread out so that it has nothing to do
            // with the frame picked above.
            let pick = (particle.variation * 977.0).fract();
            if settings.mirror && pick < 0.5 {
                (region.x, region.z) = (region.z, region.x);
            }
            let mut color = color;
            if !settings.tints.is_empty() {
                let index = (pick * settings.tints.len() as f32) as usize;
                color *= settings.tints[index.min(settings.tints.len() - 1)];
            }
            Some(Billboard {
                position,
                size,
                // Paper seen from the side is thin.
                squeeze: match particle.flutter {
                    0.0 => 1.0,
                    speed => (particle.age * speed + pick * TAU).cos().abs().max(0.12),
                },
                stretch,
                rotation: particle.rotation + particle.spin * particle.age + turn,
                color: (color.truncate() * particle.brightness).extend(color.w),
                region,
                image,
                additive: settings.blend == Blend::Additive,
                soft: settings.soft * scale_of_world,
                lit: settings.light.sample(time).unwrap_or(0.0),
            })
        }));
    }
}

/// Where the emitter is in the world.
pub(crate) struct Placement {
    matrix: Mat4,
    /// The matrix without position and scale. Keeps mirroring.
    axes: Mat3,
    scale: f32,
}

impl Placement {
    pub fn new(matrix: Mat4, flat: bool) -> Self {
        let [x, y, z] = [matrix.x_axis, matrix.y_axis, matrix.z_axis].map(|axis| axis.truncate());
        Self {
            matrix,
            axes: Mat3::from_cols(
                x.normalize_or(Vec3::X),
                y.normalize_or(Vec3::Y),
                z.normalize_or(Vec3::Z),
            ),
            // 2D games rarely scale Z.
            scale: if flat {
                (x.length() + y.length()) / 2.0
            } else {
                (x.length() + y.length() + z.length()) / 3.0
            },
        }
    }
}

/// Everything that moves particles, converted to the space they live in.
struct Forces {
    acceleration: Vec3,
    wind: Vec3,
    drag: f32,
    turbulence: f32,
    frequency: f32,
    flat: bool,
}

impl Forces {
    fn new(settings: &EmitterSettings, placement: &Placement) -> Self {
        let (scale, convert) = match settings.space {
            Space::World => (
                placement.scale,
                Mat3::from_diagonal(Vec3::splat(placement.scale)),
            ),
            Space::Local => (1.0, placement.axes.transpose()),
        };
        Self {
            acceleration: convert * settings.gravity,
            wind: convert * settings.wind,
            drag: settings.drag,
            turbulence: settings.turbulence * scale,
            frequency: 1.0 / (settings.turbulence_size * scale).max(1e-4),
            flat: settings.flat,
        }
    }

    fn advance(&self, particle: &mut Particle, delta: f32, clock: f32) {
        let mut acceleration = self.acceleration;
        if self.turbulence != 0.0 {
            // Each component depends only on the other two axes. That makes
            // particles swirl instead of gathering in one place.
            let p = particle.position * self.frequency * TAU * 0.5;
            let t = clock * 0.9 + particle.variation;
            acceleration += self.turbulence
                * Vec3::new(
                    (p.y + t).sin() + (p.y * 2.3 - p.z * 1.7 - t * 1.4).sin() * 0.6,
                    (p.x * 1.2 - t).sin() + (p.z * 2.1 + p.x * 1.9 + t * 1.2).sin() * 0.6,
                    (p.x * 0.9 + t).cos() + (p.y * 1.8 + p.x * 2.2 - t).cos() * 0.6,
                );
        }
        let mut wind = self.wind;
        if self.flat {
            acceleration.z = 0.0;
            wind.z = 0.0;
        }

        if self.drag > 1e-3 {
            // The exact solution, so strong drag stays stable in long frames.
            let terminal = wind + acceleration / self.drag;
            let excess = particle.velocity - terminal;
            let decay = (-self.drag * delta).exp();
            particle.position += terminal * delta + excess * ((1.0 - decay) / self.drag);
            particle.velocity = terminal + excess * decay;
        } else {
            particle.position += (particle.velocity + acceleration * delta * 0.5) * delta;
            particle.velocity += acceleration * delta;
        }
    }
}

fn create(settings: &EmitterSettings, placement: &Placement, random: &mut Random) -> Particle {
    let (mut position, mut velocity) =
        sample_shape(settings.shape, settings.from_edge, settings.flat, random);
    velocity *= random.span(settings.speed);
    let mut size = random.span(settings.size);
    if settings.space == Space::World {
        position = placement.matrix.transform_point3(position);
        velocity = placement.axes * velocity * placement.scale;
        size *= placement.scale;
        if settings.flat {
            position.z = placement.matrix.w_axis.z;
            velocity.z = 0.0;
        }
    }
    Particle {
        position,
        velocity,
        age: 0.0,
        lifetime: random.span(settings.lifetime),
        size,
        brightness: random.span(settings.brightness),
        rotation: random.span(settings.rotation),
        spin: random.span(settings.spin),
        variation: random.unit(),
        flutter: match settings.flutter.max > 0.0 {
            true => random.span(settings.flutter),
            false => 0.0,
        },
    }
}

/// Returns the position and direction of a new particle in emitter space.
fn sample_shape(shape: Shape, from_edge: bool, flat: bool, random: &mut Random) -> (Vec3, Vec3) {
    let on_circle = |random: &mut Random| {
        let (sin, cos) = (random.unit() * TAU).sin_cos();
        if flat {
            Vec3::new(cos, sin, 0.0)
        } else {
            Vec3::new(cos, 0.0, sin)
        }
    };
    let on_sphere = |random: &mut Random| {
        if flat {
            return on_circle(random);
        }
        let y = random.unit() * 2.0 - 1.0;
        let (sin, cos) = (random.unit() * TAU).sin_cos();
        let side = (1.0 - y * y).sqrt();
        Vec3::new(cos * side, y, sin * side)
    };
    // The roots spread particles evenly over the area or volume.
    let distance = |random: &mut Random, dimensions: f32| {
        if from_edge {
            1.0
        } else {
            random.unit().powf(1.0 / dimensions)
        }
    };

    match shape {
        Shape::Point => (Vec3::ZERO, on_sphere(random)),
        Shape::Circle { radius } => {
            let direction = on_circle(random);
            (direction * radius * distance(random, 2.0), direction)
        }
        Shape::Sphere { radius } => {
            let direction = on_sphere(random);
            let dimensions = if flat { 2.0 } else { 3.0 };
            (direction * radius * distance(random, dimensions), direction)
        }
        Shape::Box { size } => {
            let mut position =
                (Vec3::new(random.unit(), random.unit(), random.unit()) - 0.5) * size;
            if flat {
                position.z = 0.0;
            }
            (position, Vec3::Y)
        }
        Shape::Cone { angle, radius } => {
            if flat {
                let side = if from_edge {
                    (random.unit() - 0.5).signum()
                } else {
                    random.unit() * 2.0 - 1.0
                };
                let (sin, cos) = ((random.unit() * 2.0 - 1.0) * angle).sin_cos();
                return (Vec3::X * side * radius, Vec3::new(sin, cos, 0.0));
            }
            let base = on_circle(random) * radius * distance(random, 2.0);
            let y = 1.0 - random.unit() * (1.0 - angle.cos());
            let side = (1.0 - y * y).max(0.0).sqrt();
            (base, on_circle(random) * side + Vec3::Y * y)
        }
    }
}

fn region(book: &Flipbook, particle: &Particle) -> Vec4 {
    let (columns, rows) = (book.columns.max(1), book.rows.max(1));
    let count = columns * rows;
    let frame = match book.play {
        FlipbookPlay::OverLifetime => particle.age / particle.lifetime * count as f32,
        FlipbookPlay::Loop(speed) => (particle.age * speed).rem_euclid(count as f32),
        FlipbookPlay::RandomFrame => particle.variation * count as f32,
    };
    let frame = (frame as u32).min(count - 1);
    let (x, y) = ((frame % columns) as f32, (frame / columns) as f32);
    let (width, height) = (1.0 / columns as f32, 1.0 / rows as f32);
    Vec4::new(x * width, y * height, (x + 1.0) * width, (y + 1.0) * height)
}

/// SplitMix64: small, fast, and the same on every platform.
#[derive(Debug, Clone, Default)]
struct Random(u64);

impl Random {
    /// 0 up to, but not including, 1.
    fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut bits = self.0;
        bits = (bits ^ (bits >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        bits = (bits ^ (bits >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        bits ^= bits >> 31;
        (bits >> 40) as f32 / (1u64 << 24) as f32
    }

    fn span(&mut self, span: Span) -> f32 {
        span.min + (span.max - span.min) * self.unit()
    }
}
