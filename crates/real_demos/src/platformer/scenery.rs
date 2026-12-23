//! Everything around the level: what is behind and in front of it, the light,
//! and the time of the day.

use real_engine::prelude::*;
use real_particles::{
    presets, Blend, Curve, EmitterSettings, ParticleEmitter, Shape as From, Space,
};

use super::pictures::{add_pair, Picture, Pictures};
use super::{art, is_ground, LEVEL, VIEW_HEIGHT};

/// Moves with the camera: not at all at 0, and like something glued to it
/// at 1. Below 0 it is closer to the viewer than the level.
#[derive(Component)]
pub struct Backdrop {
    home: Vec3,
    follow: Vec2,
}

/// How the time of the day changes something that takes no light from lamps.
#[derive(Component, Clone, Copy)]
pub enum Tint {
    /// The upper part of the sky, and the part close to the ground.
    SkyAbove,
    SkyBelow,
    Sun,
    Stars,
    Clouds,
    /// So much of its color is that of the air in front of it.
    Far(f32),
    /// Mist in front of what is far away, and how thick it is.
    Mist(f32),
    Water,
    /// Dark leaves right in front of the viewer.
    Near,
}

/// Light that is only on when it gets dark.
#[derive(Component)]
pub struct Lamp {
    /// How bright it is by day, and at night.
    pub bright: (f32, f32),
    /// How much it flickers.
    pub flicker: f32,
}

#[derive(Component)]
pub struct SunLight;

#[derive(Component)]
pub struct SkyLight;

/// Pollen by day, fireflies at night.
#[derive(Component)]
pub struct Motes;

#[derive(Component)]
pub struct Flowing {
    speed: f32,
    /// Where it is when the water is calm.
    height: f32,
    swell: f32,
}

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Daytime {
    #[default]
    Day,
    Gray,
    Evening,
    Night,
}

impl Daytime {
    fn next(self) -> Self {
        match self {
            Self::Day => Self::Evening,
            Self::Evening => Self::Night,
            Self::Night | Self::Gray => Self::Day,
        }
    }
}

/// The sky that a page around the game laid over it.
#[derive(Resource, Default)]
pub struct PageSky(Option<SkyPreset>);

#[derive(Clone, Copy)]
struct Palette {
    above: Vec3,
    below: Vec3,
    sun: Vec3,
    /// How high the sun is in the picture.
    sun_height: f32,
    stars: f32,
    clouds: Vec3,
    /// The air, which everything far away takes on.
    air: Vec3,
    /// What is far away, before the air gets to it.
    far: Vec3,
    ambient: Vec3,
    light: Vec3,
    /// How far the sun is turned from shining straight down.
    turn: f32,
    dark: f32,
}

fn rgb(red: f32, green: f32, blue: f32) -> Vec3 {
    srgb(red, green, blue).truncate()
}

fn palette(time: Daytime) -> Palette {
    match time {
        Daytime::Day => Palette {
            above: rgb(0.20, 0.52, 0.90),
            below: rgb(0.80, 0.94, 0.98),
            sun: rgb(1.0, 0.97, 0.82),
            sun_height: 3.1,
            stars: 0.0,
            clouds: Vec3::ONE,
            air: rgb(0.66, 0.86, 0.97),
            far: Vec3::ONE,
            ambient: Vec3::new(0.36, 0.44, 0.60),
            light: Vec3::new(0.88, 0.78, 0.56),
            turn: 0.55,
            dark: 0.0,
        },
        Daytime::Gray => Palette {
            above: rgb(0.46, 0.56, 0.66),
            below: rgb(0.80, 0.85, 0.88),
            sun: rgb(0.86, 0.90, 0.92),
            sun_height: 3.1,
            stars: 0.0,
            clouds: rgb(0.78, 0.82, 0.87),
            air: rgb(0.70, 0.77, 0.82),
            far: rgb(0.82, 0.86, 0.90),
            ambient: Vec3::new(0.62, 0.67, 0.74),
            light: Vec3::new(0.16, 0.17, 0.18),
            turn: 0.2,
            dark: 0.25,
        },
        Daytime::Evening => Palette {
            above: rgb(0.32, 0.27, 0.58),
            below: rgb(1.0, 0.68, 0.42),
            sun: rgb(1.0, 0.78, 0.45),
            sun_height: 0.4,
            stars: 0.12,
            clouds: rgb(1.0, 0.70, 0.62),
            air: rgb(0.96, 0.62, 0.50),
            far: rgb(0.86, 0.62, 0.70),
            ambient: Vec3::new(0.30, 0.25, 0.42),
            light: Vec3::new(1.15, 0.58, 0.24),
            turn: 1.0,
            dark: 0.55,
        },
        Daytime::Night => Palette {
            above: rgb(0.035, 0.05, 0.17),
            below: rgb(0.14, 0.25, 0.46),
            sun: rgb(0.86, 0.92, 1.0),
            sun_height: 3.0,
            stars: 1.0,
            clouds: rgb(0.27, 0.34, 0.52),
            air: rgb(0.12, 0.21, 0.42),
            far: rgb(0.27, 0.34, 0.58),
            ambient: Vec3::new(0.055, 0.08, 0.20),
            light: Vec3::new(0.12, 0.20, 0.40),
            turn: 0.55,
            dark: 1.0,
        },
    }
}

/// Things that stand on the ground: what, where, on what height, how close to
/// the viewer, and whether it is mirrored.
const THINGS: [(&str, f32, f32, f32, bool); 32] = [
    ("tree", 1.2, 1.5, -12.0, false),
    ("hut", 6.9, 1.5, -10.0, false),
    ("barrel", 3.7, 1.5, 0.6, false),
    ("chest", 11.7, 1.5, 0.6, false),
    ("bush", 10.4, 1.5, -6.5, false),
    ("palm", 14.4, 1.5, -11.0, false),
    ("rock", 15.8, 1.5, 0.5, false),
    ("leafy", 19.2, 1.5, -13.0, false),
    ("bush", 20.6, 1.5, -6.5, true),
    ("ruin_back", 23.3, 2.5, -9.5, false),
    ("ruin", 25.4, 2.5, -8.0, false),
    ("rock", 22.4, 2.5, 0.5, true),
    ("palm_back", 27.6, 1.5, -12.0, false),
    ("bush", 29.7, 2.5, -6.0, false),
    ("pine", 32.1, 1.5, -13.0, false),
    ("leafy", 35.0, 1.5, -12.0, true),
    ("barrel", 34.9, 1.5, 0.5, false),
    ("barrel", 35.8, 1.5, 0.6, true),
    ("palm", 40.9, 1.5, -10.0, true),
    ("rock", 41.8, 1.5, 0.5, false),
    ("pine", 53.6, 2.5, -12.5, true),
    ("ruin", 54.7, 2.5, -9.0, true),
    ("tree", 58.2, 2.5, -13.0, true),
    ("chest", 57.6, 2.5, 0.6, false),
    ("bush", 10.7, 4.5, -6.0, false),
    ("rock", 12.7, 4.5, 0.5, true),
    ("bush", 16.0, 6.5, -6.0, true),
    ("ruin_back", 22.9, 6.5, -8.0, true),
    ("bush", 21.4, 6.5, -6.0, false),
    ("palm_back", 38.4, 6.5, -9.0, false),
    ("rock", 37.1, 6.5, 0.5, false),
    ("bush", 32.1, 4.5, -6.0, true),
];

pub fn build(world: &mut World, pictures: &Pictures, camera: Entity) {
    let level = LEVEL[0].len() as f32;

    // The sky stays where it is in the picture.
    let fade = add_pair(world, art::fade());
    let sun = add_pair(world, art::sun());
    let stars = add_pair(world, art::stars());
    let in_sky = |image: Option<Picture>, size: Vec2, place: Vec3, tint: Tint| {
        let sprite = Sprite {
            image: image.map(|picture| picture.image),
            size,
            unlit: true,
            ..Default::default()
        };
        (
            sprite,
            Transform::from_translation(place),
            tint,
            ChildOf(camera),
        )
    };
    let wide = Vec2::new(80.0, VIEW_HEIGHT + 0.4);
    let back = |z: f32| Vec3::new(0.0, 0.0, z);
    world.spawn(in_sky(None, wide, back(-99.0), Tint::SkyAbove));
    let mut field = in_sky(
        Some(stars),
        Vec2::new(80.0, stars.size.y),
        Vec3::new(0.0, 1.6, -98.8),
        Tint::Stars,
    );
    field.0.region.z = 80.0 / stars.size.x;
    world.spawn(field);
    world.spawn(in_sky(Some(fade), wide, back(-98.6), Tint::SkyBelow));
    world.spawn(in_sky(
        Some(sun),
        Vec2::splat(9.0),
        Vec3::new(4.6, 3.1, -98.0),
        Tint::Sun,
    ));

    // What is far away moves with the camera, slower the nearer it is.
    let mut far = |sprite: Sprite, x: f32, bottom: f32, z: f32, follow: Vec2, tint: Tint| {
        let home = Vec3::new(x, bottom + sprite.size.y * 0.5, z);
        world.spawn((
            Backdrop { home, follow },
            Transform::from_translation(home),
            Sprite {
                unlit: true,
                ..sprite
            },
            tint,
        ));
    };
    let row = |picture: Picture, repeats: f32| Sprite {
        size: picture.size * Vec2::new(repeats, 1.0),
        region: Vec4::new(0.0, 0.002, repeats, 0.998),
        ..picture.sprite()
    };
    far(
        row(pictures.get("mountains"), 6.0),
        8.0,
        0.4,
        -90.0,
        Vec2::new(0.92, 0.75),
        Tint::Far(0.34),
    );
    far(
        row(pictures.get("hills"), 4.0),
        12.0,
        -7.0,
        -80.0,
        Vec2::new(0.74, 0.5),
        Tint::Far(0.46),
    );
    far(
        row(pictures.get("meadow"), 6.0),
        20.0,
        -2.9,
        -60.0,
        Vec2::new(0.45, 0.22),
        Tint::Far(0.10),
    );
    let mist = |height: f32| Sprite {
        size: Vec2::new(200.0, height),
        ..fade.sprite()
    };
    far(
        mist(6.0),
        20.0,
        0.6,
        -88.0,
        Vec2::new(0.9, 0.7),
        Tint::Mist(0.85),
    );
    far(
        mist(5.0),
        20.0,
        -0.4,
        -70.0,
        Vec2::new(0.6, 0.4),
        Tint::Mist(0.62),
    );
    // Trees behind the edge of the meadow, which hides where they end.
    for index in 0..12 {
        let wobble = (index as f32 * 2.3).sin();
        let name = ["leafy", "pine", "leafy", "palm_back"][index % 4];
        let mut sprite = pictures.get(name).sprite();
        sprite.flip_x = index % 3 == 1;
        far(
            sprite,
            index as f32 * 5.6 + 1.5 + wobble * 1.6,
            0.75 + 0.2 * wobble,
            -61.0 - index as f32 * 0.1,
            Vec2::new(0.48, 0.24),
            Tint::Far(0.26),
        );
    }
    // Leaves right in front of the camera. They pass faster than the level.
    for (x, flip) in [(-1.5, false), (27.0, true), (56.0, false), (84.0, true)] {
        let mut sprite = pictures.get("canopy").sprite();
        sprite.flip_x = flip;
        let bottom = 7.1;
        far(sprite, x, bottom, 40.0, Vec2::new(-0.42, 0.85), Tint::Near);
    }
    for (x, flip) in [(3.0, false), (22.5, true), (47.0, false), (66.0, true)] {
        let mut sprite = pictures.get("fern").sprite();
        sprite.flip_x = flip;
        far(sprite, x, -5.4, 41.0, Vec2::new(-0.5, 0.95), Tint::Near);
    }
    let clouds: Vec<Picture> = art::clouds()
        .into_iter()
        .map(|cloud| add_pair(world, cloud))
        .collect();
    let mut far = |sprite: Sprite, home: Vec3, follow: Vec2, tint: Tint| {
        world.spawn((
            Backdrop { home, follow },
            Transform::from_translation(home),
            sprite,
            tint,
        ));
    };
    for index in 0..14 {
        let near = index % 2 == 0;
        let wobble = (index as f32 * 2.3).sin();
        let mut sprite = clouds[index % 3].sprite();
        sprite.unlit = true;
        sprite.size *= if near { 2.0 } else { 1.0 };
        far(
            sprite,
            Vec3::new(
                index as f32 * 5.5 - 4.0 + wobble * 1.5,
                if near { 8.6 } else { 9.9 } + wobble * 0.7,
                if near { -92.0 } else { -95.0 },
            ),
            Vec2::new(if near { 0.86 } else { 0.94 }, 0.8),
            Tint::Clouds,
        );
    }

    // The sea lies behind and in front of the level.
    let water = add_pair(world, art::water());
    for (z, height, speed, swell) in [
        (-3.0, 0.42, 0.10, 0.05),
        (-2.0, 0.22, -0.07, 0.06),
        (14.0, -0.52, 0.13, 0.05),
    ] {
        let repeats = (level + 40.0) / water.size.x;
        world.spawn((
            Flowing {
                speed,
                height: height - water.size.y * 0.5,
                swell,
            },
            Transform::from_xyz(level * 0.5, 0.0, z),
            row(water, repeats),
            Tint::Water,
        ));
    }

    for (name, x, ground, z, flip) in THINGS {
        let picture = pictures.get(name);
        // Things behind the grass stand a little in it.
        let y = ground + picture.size.y * 0.5 + if z > 0.0 { 0.06 } else { 0.1 };
        world.spawn((
            Transform::from_xyz(x, y, z),
            Sprite {
                flip_x: flip,
                ..picture.sprite()
            },
        ));
    }

    // Light behind the window and the door of the hut.
    for (x, y, range, bright) in [(6.35, 3.0, 2.6, 1.5), (7.6, 2.4, 3.4, 0.9)] {
        world.spawn((
            Lamp {
                bright: (0.0, bright),
                flicker: 0.05,
            },
            Light2d {
                color: Vec3::new(1.0, 0.62, 0.26),
                range,
                height: 1.6,
                softness: 0.5,
                shadows: 0.6,
                ..Default::default()
            },
            Transform::from_xyz(x, y, -5.0),
        ));
    }
    world.spawn((
        SunLight,
        Light2d {
            kind: Light2dKind::Sun,
            height: 0.9,
            shadows: 0.88,
            softness: 0.9,
            shadow_length: 6.0,
            glow_depth: 2.6,
            ..Default::default()
        },
    ));
    world.spawn((
        SkyLight,
        Light2d {
            kind: Light2dKind::Surroundings,
            ..Default::default()
        },
    ));

    // What the light cannot get through.
    for row in 0..LEVEL.len() as i32 + 2 {
        let mut x = -12;
        while x < LEVEL[0].len() as i32 {
            let from = x;
            while x < LEVEL[0].len() as i32 && is_ground(row, x) {
                x += 1;
            }
            if x > from {
                let y = LEVEL.len() as f32 - 1.0 - row as f32;
                world.spawn((
                    Shadow2d {
                        size: Some(Vec2::new((x - from) as f32, 1.0)),
                        ..Default::default()
                    },
                    Transform::from_xyz((from + x - 1) as f32 * 0.5, y, 0.0),
                ));
            }
            x += 1;
        }
    }

    world.spawn((
        Motes,
        ParticleEmitter::new(motes(false)),
        Transform::from_xyz(0.0, -1.0, 45.0),
        ChildOf(camera),
    ));
}

fn motes(night: bool) -> EmitterSettings {
    let color = match night {
        true => Vec4::new(0.75, 1.0, 0.35, 1.0),
        false => Vec4::new(1.0, 0.95, 0.75, 0.5),
    };
    let gone = color.with_w(0.0);
    EmitterSettings {
        rate: if night { 5.0 } else { 7.0 },
        prewarm: 6.0,
        max_particles: 60,
        shape: From::Box {
            size: Vec3::new(24.0, 7.0, 0.0),
        },
        space: Space::World,
        lifetime: (3.0, 7.0).into(),
        speed: (0.05, 0.25).into(),
        wind: Vec3::new(if night { 0.0 } else { 0.35 }, 0.0, 0.0),
        drag: 0.3,
        turbulence: 0.7,
        turbulence_size: 1.6,
        size: if night { (0.10, 0.22) } else { (0.05, 0.13) }.into(),
        color: Curve::new([
            (0.0, gone),
            (0.25, color),
            (0.45, color * Vec4::new(1.0, 1.0, 1.0, 0.35)),
            (0.7, color),
            (1.0, gone),
        ]),
        blend: Blend::Additive,
        ..Default::default()
    }
    .in_2d()
}

/// A flame, small enough for a torch.
pub fn flame() -> EmitterSettings {
    EmitterSettings {
        size: (0.28, 0.5).into(),
        rate: 26.0,
        shape: From::Cone {
            angle: 0.1,
            radius: 0.05,
        },
        ..presets::fire()
    }
    .in_2d()
}

pub fn choose_daytime(
    input: Res<Input>,
    environment: Res<Environment>,
    mut page: ResMut<PageSky>,
    mut daytime: ResMut<Daytime>,
) {
    if input.key_pressed(KeyCode::KeyN) {
        *daytime = daytime.next();
    }
    let laid = SkyPreset::ALL
        .into_iter()
        .find(|sky| sky.is_in(&environment));
    if page.0 != laid {
        page.0 = laid;
        *daytime = match laid {
            Some(SkyPreset::Overcast | SkyPreset::Storm) => Daytime::Gray,
            Some(SkyPreset::GoldenHour | SkyPreset::Sunset | SkyPreset::Candy) => Daytime::Evening,
            Some(SkyPreset::Clear | SkyPreset::Fair) | None => Daytime::Day,
            Some(_) => Daytime::Night,
        };
    }
}

#[allow(clippy::type_complexity)]
pub fn paint_daytime(
    daytime: Res<Daytime>,
    mut tinted: Query<(&Tint, &mut Sprite, &mut Transform), Without<SunLight>>,
    mut suns: Query<(&mut Light2d, &mut Transform), (With<SunLight>, Without<SkyLight>)>,
    mut skies: Query<&mut Light2d, (With<SkyLight>, Without<SunLight>)>,
    mut emitters: Query<&mut ParticleEmitter, With<Motes>>,
) {
    if !daytime.is_changed() {
        return;
    }
    let now = palette(*daytime);
    for (tint, mut sprite, mut place) in &mut tinted {
        sprite.color = match *tint {
            Tint::SkyAbove => now.above.extend(1.0),
            Tint::SkyBelow => now.below.extend(1.0),
            Tint::Sun => {
                place.translation.y = now.sun_height;
                now.sun.extend(1.0)
            }
            Tint::Stars => Vec4::new(1.0, 1.0, 1.0, now.stars),
            Tint::Clouds => now.clouds.extend(1.0),
            Tint::Far(amount) => now.far.lerp(now.air, amount).extend(1.0),
            Tint::Mist(amount) => now.air.extend(amount),
            Tint::Water => Vec4::ONE,
            Tint::Near => (now.ambient + now.light * 0.6).extend(1.0),
        };
    }
    for (mut light, mut place) in &mut suns {
        light.color = now.light;
        place.rotation = Quat::from_rotation_z(now.turn);
    }
    for mut light in &mut skies {
        light.color = now.ambient;
    }
    for mut emitter in &mut emitters {
        *emitter = ParticleEmitter::new(motes(now.dark > 0.5));
    }
}

pub fn light_lamps(
    time: Res<Time>,
    daytime: Res<Daytime>,
    mut lamps: Query<(&Lamp, &mut Light2d, &GlobalTransform)>,
) {
    let dark = palette(*daytime).dark;
    let now = time.elapsed as f32;
    for (lamp, mut light, place) in &mut lamps {
        let shift = place.translation().x * 3.7;
        let waves = (now * 9.0 + shift).sin() * 0.5
            + (now * 14.3 + shift * 2.0).sin() * 0.3
            + (now * 23.0).sin() * 0.2;
        let bright = lamp.bright.0 + (lamp.bright.1 - lamp.bright.0) * dark;
        light.intensity = bright * (1.0 + waves * lamp.flicker);
    }
}

pub fn move_backdrop(
    camera: Single<&Transform, (With<Camera>, Without<Backdrop>)>,
    mut parts: Query<(&Backdrop, &mut Transform)>,
) {
    // Heights are given for a camera that looks at the start.
    let moved = camera.translation.truncate() - Vec2::new(0.0, 4.5);
    for (part, mut transform) in &mut parts {
        let shift = moved * part.follow;
        transform.translation = part.home + shift.extend(0.0);
    }
}

pub fn flow(time: Res<Time>, mut waters: Query<(&Flowing, &mut Transform, &mut Sprite)>) {
    let now = time.elapsed as f32;
    for (water, mut transform, mut sprite) in &mut waters {
        transform.translation.y =
            water.height + (now * 1.3 + water.speed * 40.0).sin() * water.swell;
        let wide = sprite.region.z - sprite.region.x;
        sprite.region.x = (now * water.speed).rem_euclid(1.0);
        sprite.region.z = sprite.region.x + wide;
    }
}
