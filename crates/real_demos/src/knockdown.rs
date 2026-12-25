//! A 3D playground: walk around, throw balls, blow up barrels.

use std::collections::VecDeque;

use bevy_ecs::prelude::*;
use real_audio::{Audio, AudioListener, Play, Sound, Synth};
use real_engine::model::Model;
use real_engine::prelude::*;
use real_engine::render::{Look as PictureLook, LookPreset};
use real_particles::{presets, ParticleEmitter};
use real_physics::prelude::*;
use real_plants::Plant;
use real_props::{Prop, PropKind};

const WALK_SPEED: f32 = 5.0;
const JUMP_SPEED: f32 = 4.6;
const THROW_SPEED: f32 = 24.0;
const MAX_BALLS: usize = 40;
const BLAST_RADIUS: f32 = 5.0;
const BLAST_SPEED: f32 = 13.0;
/// The paved square reaches this far from the center.
const PLAZA: f32 = 13.0;
/// The low walls around it stand here, and leave gaps to walk through.
const WALLS: f32 = 14.0;
/// Width of the land.
const LAND: f32 = 150.0;

#[derive(Component)]
struct Player;

/// Things that `R` puts back.
#[derive(Component)]
struct Loose;

#[derive(Component)]
struct Ball;

#[derive(Component)]
struct Barrel;

#[derive(Component)]
struct Flicker(f32);

/// A light that fades out and disappears.
#[derive(Component)]
struct Flash(f32);

/// Where the player looks, in radians.
#[derive(Resource, Default)]
pub struct Look {
    pub yaw: f32,
    pub pitch: f32,
}

#[derive(Resource, Default)]
struct Balls(VecDeque<Entity>);

/// A mesh with the material it wears.
type Look3d = (Handle<Mesh>, Handle<Material>);

#[derive(Resource, Clone)]
struct Kit {
    sphere: Handle<Mesh>,
    ball: Handle<Material>,
    ice: Handle<Material>,
    hit: Handle<Sound>,
    throw: Handle<Sound>,
    explosion: Handle<Sound>,
}

pub fn game(app: &mut App) {
    app.add_plugin(real_physics::plugin)
        .add_plugin(real_props::plugin)
        .add_plugin(real_particles::plugin)
        .add_plugin(real_audio::plugin)
        .insert_resource(Look::default())
        .insert_resource(Balls::default())
        .add_systems(Stage::Startup, (setup, build_props).chain())
        .add_systems(
            Stage::FixedUpdate,
            (walk, throw, hits, rebuild.pipe(build_again)).chain(),
        )
        .add_systems(Stage::Update, (look, style, flicker, fade_flashes));
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
    mut images: ResMut<Assets<Image>>,
    mut sounds: ResMut<Assets<Sound>>,
    mut simple: ResMut<SimpleMeshes>,
) {
    // Reads a model. Every part of it is a mesh with its own material.
    let mut read = |bytes: &[u8]| -> Vec<Look3d> {
        let model = Model::from_bytes(bytes).expect("a model of the demo is damaged");
        let parts = model.nodes.iter().filter_map(|node| {
            let mesh = model.meshes[node.mesh?].1.clone();
            let mut material = model.materials[node.material?].1.clone();
            let mut picture =
                |index: Option<usize>| index.map(|index| images.add(model.images[index].1.clone()));
            material.material.texture = picture(material.texture);
            material.material.normal_texture = picture(material.normal_texture);
            Some((meshes.add(mesh), materials.add(material.material)))
        });
        parts.collect()
    };
    let wall = read(include_bytes!("../models/wall.glb"));
    let kit = Kit {
        sphere: meshes.add(Mesh::sphere(0.5)),
        ball: materials.add(Material::lit(srgb(0.95, 0.42, 0.08)).metallic_roughness(0.0, 0.3)),
        ice: materials.add(Material::snow_ice()),
        hit: sounds.add(Synth::hit().into()),
        throw: sounds.add(
            Synth {
                seconds: 0.14,
                frequency: (420.0, 160.0),
                volume: 0.2,
                ..Synth::jump()
            }
            .into(),
        ),
        explosion: sounds.add(Synth::explosion().into()),
    };
    simple.insert(kit.sphere, meshes.add(Mesh::icosphere(0.5, 1).faceted()));
    commands.insert_resource(kit);
    // Late in the afternoon.
    commands.insert_resource(Environment {
        sky: srgb(0.20, 0.46, 0.84),
        horizon: srgb(0.90, 0.88, 0.80),
        ambient: 0.55,
        fog_density: 0.0035,
        shadow_distance: 24.0,
        look: PictureLook {
            temperature: 0.12,
            saturation: 1.2,
            contrast: 1.12,
            ..PictureLook::preset(LookPreset::Natural)
        },
        ..Default::default()
    });
    commands.spawn((
        DirectionalLight {
            color: Vec3::new(1.0, 0.86, 0.66),
            intensity: 2.9,
            ..Default::default()
        },
        Transform::default().looking_at(Vec3::new(-0.72, -0.62, -0.55), Vec3::Y),
    ));

    // The land. What is seen is also what carries things.
    let land = Mesh::terrain(LAND, 75, land_height);
    let corners = land.vertices.iter().map(|vertex| vertex.position.into());
    let triangles = land
        .indices
        .chunks(3)
        .map(|three| [three[0], three[1], three[2]]);
    commands.spawn((
        Collider::mesh(corners.collect(), triangles.collect()),
        MeshRenderer {
            mesh: meshes.add(land),
            material: materials
                .add(Material::lit(srgb(0.27, 0.40, 0.11)).metallic_roughness(0.0, 0.95)),
        },
    ));
    // The square lies on it like a slab.
    commands.spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        Collider::cuboid(Vec3::new(PLAZA * 2.0, 1.0, PLAZA * 2.0)),
    ));
    let (stones, bumps) = paving();
    let mut square = Mesh::plane(PLAZA * 2.0, 1);
    for vertex in &mut square.vertices {
        vertex.uv = vertex.uv.map(|part| part * PLAZA * 2.0 / PAVING);
    }
    commands.spawn(MeshRenderer {
        mesh: meshes.add(square),
        material: materials.add(Material {
            texture: Some(images.add(stones)),
            normal_texture: Some(images.add(bumps)),
            ..Material::lit(Vec4::ONE).metallic_roughness(0.0, 0.85)
        }),
    });
    let meadow = |x: f32, z: f32| (x.abs().max(z.abs()) > PLAZA + 0.05).then(|| land_height(x, z));
    let grass = meshes.add(Mesh::grass(62.0, 120_000, 0.45, meadow));
    simple.insert(grass, meshes.add(Mesh::tufts(62.0, 9_000, 0.6, meadow)));
    commands.spawn(MeshRenderer {
        mesh: grass,
        material: materials.add(Material {
            // White and yellow flowers, some of them.
            extra: Material::grass().extra.with_w(0.35),
            emissive: Vec3::new(1.0, 0.8, 0.35),
            ..Material::grass()
        }),
    });

    // Walls around the square, with a gap in the middle of every side.
    for side in 0..4 {
        let turn = Quat::from_rotation_y(side as f32 * std::f32::consts::FRAC_PI_2);
        for x in [-12.0, -8.0, -4.0, 4.0, 8.0, 12.0] {
            let place = Transform::from_translation(turn * Vec3::new(x, -0.05, -WALLS));
            stand(&mut commands, &wall, place.with_rotation(turn));
        }
    }
    // Trees and rocks, thicker towards the hills.
    let mut random = 7u32;
    let mut chance = move |low: f32, high: f32| {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        low + (random >> 8) as f32 / (1 << 24) as f32 * (high - low)
    };
    for index in 0..150u32 {
        let angle = chance(0.0, std::f32::consts::TAU);
        let far = 19.0 + 50.0 * chance(0.0, 1.0).powf(0.8);
        let (x, z) = (angle.cos() * far, angle.sin() * far);
        let place = Transform::from_xyz(x, land_height(x, z) - 0.05, z)
            .with_rotation(Quat::from_rotation_y(chance(0.0, 6.0)));
        if index % 9 == 0 {
            let rock = Prop {
                seed: 1 + index / 9 % 5,
                size: Vec3::new(1.1, 0.95, 1.05),
                ..usual(PropKind::Rock)
            };
            // Its foot is in the ground.
            let place = place.with_scale(Vec3::splat(chance(0.8, 2.2)));
            commands.spawn((
                rock,
                Transform {
                    translation: place.translation - Vec3::Y * 0.2,
                    ..place
                },
            ));
            continue;
        }
        // Mostly pines up on the hills, and one golden tree now and then.
        let kind = if far > 34.0 || index % 3 == 0 {
            0
        } else {
            1 + (index % 7 == 0) as usize
        };
        // A few that differ are enough: no two neighbours are the same.
        let fir = Plant {
            seed: 1 + index % 3,
            height: [4.4, 5.4, 4.9][(index % 3) as usize],
            ..Plant::fir()
        };
        let leafy = Plant {
            seed: 1 + index % 4,
            ..Plant::leafy()
        };
        let (plant, size) = match kind {
            0 => (fir, chance(1.5, 2.6)),
            1 => (leafy, chance(1.1, 1.6)),
            _ => {
                let gold = Plant {
                    seed: 4,
                    leaf_color: Vec3::new(0.85, 0.27, 0.02),
                    ..Plant::leafy()
                };
                (gold, chance(1.1, 1.6))
            }
        };
        commands.spawn((plant, place.with_scale(Vec3::splat(size))));
    }

    // Torches, each on a post.
    let post = (
        meshes.add(Mesh::cuboid(Vec3::new(0.42, 1.7, 0.42))),
        materials.add(Material::lit(srgb(0.46, 0.45, 0.43)).metallic_roughness(0.0, 0.9)),
    );
    for (index, (x, z)) in [(-7.5, -8.0), (7.5, -8.0)].into_iter().enumerate() {
        // Where the club ends, which leans away from its post.
        const FIRE: f32 = 1.88;
        let ahead = z + 0.44;
        stand(
            &mut commands,
            &[post],
            Transform::from_xyz(x, 0.85, z - 0.5),
        );
        let torch = Prop {
            size: Vec3::new(0.4, 0.95, 0.86),
            ..usual(PropKind::Torch)
        };
        let place = Transform::from_xyz(x, 0.93, z + 0.15)
            .with_rotation(Quat::from_rotation_y(std::f32::consts::PI));
        commands.spawn((torch, place));
        commands.spawn((
            Transform::from_xyz(x, 0.8, z - 0.5),
            Collider::cuboid(Vec3::new(0.5, 1.6, 0.5)),
        ));
        for effect in [presets::fire(), presets::embers()] {
            commands.spawn((
                Transform::from_xyz(x, FIRE, ahead),
                ParticleEmitter::new(effect),
            ));
        }
        commands.spawn((
            Flicker(index as f32 * 9.0),
            Transform::from_xyz(x, FIRE + 0.6, ahead),
            PointLight {
                color: Vec3::new(1.0, 0.55, 0.2),
                intensity: 8.0,
                range: 8.0,
            },
        ));
    }
    // Things cannot leave the square through the walls.
    for side in 0..4 {
        let turn = Quat::from_rotation_y(side as f32 * std::f32::consts::FRAC_PI_2);
        for x in [-8.0, 8.0] {
            commands.spawn((
                Transform::from_translation(turn * Vec3::new(x, 0.35, -WALLS)).with_rotation(turn),
                Collider::cuboid(Vec3::new(12.0, 0.75, 0.5)),
            ));
        }
    }

    let player = commands
        .spawn((
            Player,
            Transform::from_xyz(0.0, 0.95, 9.0),
            CharacterController::default(),
            Collider::capsule(0.35, 1.8),
        ))
        .id();
    let camera = commands
        .spawn((
            Camera::perspective(),
            AudioListener::three_d(),
            Transform::from_xyz(0.0, 0.7, 0.0),
            ChildOf(player),
        ))
        .id();
    // The aiming dot.
    commands.spawn((
        Transform::from_xyz(0.0, 0.0, -0.3),
        Sprite {
            size: Vec2::splat(0.0022),
            color: Vec4::new(1.0, 1.0, 1.0, 0.85),
            ..Default::default()
        },
        ChildOf(camera),
    ));
}

/// Puts a model with all its parts somewhere, as something to look at only.
fn stand(commands: &mut Commands, parts: &[Look3d], place: Transform) {
    for &(mesh, material) in parts {
        commands.spawn((place, MeshRenderer { mesh, material }));
    }
}

/// A flat meadow around the square that rises to hills.
fn land_height(x: f32, z: f32) -> f32 {
    let far = Vec2::new(x, z).length();
    let rise = ((far - 24.0) / 40.0).clamp(0.0, 1.0);
    let waves = (x * 0.09 + 1.0).sin() * (z * 0.08).cos() + (x * 0.05 - z * 0.06).sin();
    rise * rise * (9.0 + waves * 4.5) - 0.04
}

/// Width in meters of the piece of paving that repeats.
const PAVING: f32 = 6.5;

/// Worn stones in rows with moss between them: their colors and their bumps.
fn paving() -> (Image, Image) {
    const SIZE: usize = 1024;
    const ROWS: usize = 8;
    let hash = |a: usize, b: usize| {
        let mut n = (a as u32).wrapping_mul(374_761_393) ^ (b as u32).wrapping_mul(668_265_263);
        n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
        ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
    };
    // Smooth noise that repeats at the edges.
    let noise = |x: f32, y: f32, cells: usize| {
        let (x, y) = (x * cells as f32, y * cells as f32);
        let (column, row) = (x as usize, y as usize);
        let ease = |t: f32| t * t * (3.0 - 2.0 * t);
        let (u, v) = (ease(x.fract()), ease(y.fract()));
        let at = |c: usize, r: usize| hash((column + c) % cells + cells * 57, (row + r) % cells);
        let low = at(0, 0) + (at(1, 0) - at(0, 0)) * u;
        let high = at(0, 1) + (at(1, 1) - at(0, 1)) * u;
        low + (high - low) * v
    };
    // Where the stones of each row begin, over the width of the picture.
    let rows: Vec<Vec<f32>> = (0..ROWS)
        .map(|row| {
            let count = 5 + (hash(row, 91) * 2.99) as usize;
            let start = 0.5 * hash(row, 17) / count as f32;
            let begin = |index| (index as f32 + 0.45 * hash(row, index + 5)) / count as f32;
            (0..count).map(|index| start + begin(index)).collect()
        })
        .collect();
    let mut heights = vec![0.0f32; SIZE * SIZE];
    let mut rgba = Vec::with_capacity(SIZE * SIZE * 4);
    for (index, height) in heights.iter_mut().enumerate() {
        let (x, y) = (
            (index % SIZE) as f32 / SIZE as f32,
            (index / SIZE) as f32 / SIZE as f32,
        );
        // Wavy, so that no edge is quite straight.
        let bend = (noise(x, y, 24) - 0.5) * 0.008;
        let along = (y + bend).rem_euclid(1.0) * ROWS as f32;
        let row = along as usize % ROWS;
        let stones = &rows[row];
        let across = (x + bend).rem_euclid(1.0);
        let found = stones.iter().rposition(|begin| *begin <= across);
        let stone = found.unwrap_or(stones.len() - 1);
        let from = stones[stone] - if found.is_none() { 1.0 } else { 0.0 };
        let to = match stones.get(stone + 1).filter(|_| found.is_some()) {
            Some(next) => *next,
            None if found.is_none() => stones[0],
            None => stones[0] + 1.0,
        };
        // Distance to the edge of the stone in meters, with round corners.
        let edge = Vec2::new(
            (across - from).min(to - across) * PAVING,
            along.fract().min(1.0 - along.fract()) * PAVING / ROWS as f32,
        );
        let corner = 0.09;
        let inside = corner - (Vec2::splat(corner) - edge).max(Vec2::ZERO).length();
        let raised = ((inside - 0.012) / 0.035).clamp(0.0, 1.0);
        let rough = noise(x, y, 40) * 0.6 + noise(x, y, 150) * 0.4;
        *height = raised * raised * (3.0 - 2.0 * raised) + rough * 0.3;

        let shade = 0.80 + 0.3 * hash(stone + 40, row) + (rough - 0.5) * 0.22;
        let warm = hash(stone, row + 70);
        let stone_color = Vec3::new(0.60 + warm * 0.05, 0.57, 0.52 - warm * 0.05) * shade;
        let moss = Vec3::new(0.25, 0.30, 0.13) * (0.7 + 0.6 * rough);
        let dirt = Vec3::new(0.30, 0.25, 0.19) * (0.8 + 0.4 * rough);
        let joint = dirt.lerp(moss, ((noise(x, y, 7) - 0.35) * 4.0).clamp(0.0, 1.0));
        let color = joint.lerp(stone_color, raised);
        rgba.extend(
            color
                .to_array()
                .map(|part| (part.clamp(0.0, 1.0) * 255.0) as u8),
        );
        rgba.push(255);
    }
    let bumps = (0..SIZE * SIZE).flat_map(|index| {
        let (x, y) = (index % SIZE, index / SIZE);
        let at = |x: usize, y: usize| heights[y % SIZE * SIZE + x % SIZE];
        let slope = Vec3::new(
            at(x + SIZE - 1, y) - at(x + 1, y),
            at(x, y + 1) - at(x, y + SIZE - 1),
            1.6,
        );
        let way = (slope.normalize() * 0.5 + 0.5) * 255.0;
        [way.x as u8, way.y as u8, way.z as u8, 255]
    });
    let image = |rgba| Image {
        width: SIZE as u32,
        height: SIZE as u32,
        rgba,
        nearest: false,
    };
    (image(rgba), image(bumps.collect()))
}

/// The usual thing of a kind, without a collider: what can be hit has one of its
/// own here.
fn usual(kind: PropKind) -> Prop {
    Prop {
        solid: false,
        ..Prop::of(kind)
    }
}

/// Something that can be knocked over, with its middle at `transform`.
fn spawn_loose(commands: &mut Commands, collider: Collider, transform: Transform) -> Entity {
    let body = RigidBody::dynamic();
    commands
        .spawn((Loose, transform, body, collider.with_friction(0.6)))
        .id()
}

/// Shows a thing around the middle of `parent`.
fn dress(commands: &mut Commands, parent: Entity, prop: Prop) {
    let place = Transform::from_xyz(0.0, -prop.size.y * 0.5, 0.0);
    commands.spawn((prop, place, ChildOf(parent)));
}

fn build_props(mut commands: Commands, kit: Res<Kit>) {
    let commands = &mut commands;
    // The same thing in three shades of wood, with other boards.
    let wooden = |kind, size: Vec3, number: usize| {
        let usual = usual(kind);
        Prop {
            size,
            seed: 1 + number as u32 % 3,
            color: usual.color * [1.0, 0.8, 1.15][number % 3],
            ..usual
        }
    };
    // A wall of chests.
    let size = Vec3::new(0.6, 0.5, 0.5);
    for row in 0..7 {
        for column in 0..8 {
            let shift = if row % 2 == 0 { 0.0 } else { 0.18 };
            let place = Transform::from_xyz(
                (column as f32 - 3.5) * 0.61 + shift - 0.09,
                0.25 + row as f32 * 0.5,
                -3.0,
            )
            // Their locks are at negative Z, and the player is at the other side.
            .with_rotation(Quat::from_rotation_y(std::f32::consts::PI));
            let shape = Collider::cuboid(size).with_density(0.4);
            let chest = spawn_loose(commands, shape, place);
            let number = row * 2 + column * 5 + row * column;
            dress(commands, chest, wooden(PropKind::Chest, size, number));
        }
    }
    // A pyramid of crates.
    for row in 0..4 {
        for column in 0..4 - row {
            let x = -6.5 + column as f32 * 0.72 + row as f32 * 0.36;
            let place = Transform::from_xyz(x, 0.35 + row as f32 * 0.7, -1.5);
            let size = Vec3::splat(0.7);
            let shape = Collider::cuboid(size).with_density(0.4);
            let one = spawn_loose(commands, shape, place);
            dress(
                commands,
                one,
                wooden(PropKind::Crate, size, row * 2 + column),
            );
        }
    }
    // Dominoes in a curve, each turned to face along it.
    for index in 0..14 {
        let along = index as f32 * 0.42;
        let place = Transform::from_xyz(4.2 + (along * 0.55).sin() * 1.6, 0.5, 3.0 - along)
            .with_rotation(Quat::from_rotation_y(-((along * 0.55).cos() * 0.88).atan()));
        let shape = Collider::cuboid(Vec3::new(0.55, 1.0, 0.12)).with_density(0.5);
        let domino = Prop {
            parts: 1 + index % 6,
            bands: 1 + index * 5 % 6,
            ..usual(PropKind::Domino)
        };
        let one = spawn_loose(commands, shape, place);
        dress(commands, one, domino);
    }
    // Ice boulders.
    for (x, z, size) in [(-3.4, 1.6, 1.0), (7.0, -4.0, 1.3)] {
        let place = Transform::from_xyz(x, size * 0.5, z).with_scale(Vec3::splat(size));
        let shape = Collider::sphere(0.5).with_density(0.9);
        let boulder = spawn_loose(commands, shape, place);
        commands.entity(boulder).insert(MeshRenderer {
            mesh: kit.sphere,
            material: kit.ice,
        });
    }
    // Barrels.
    let rim = (0..24).map(|index| {
        let angle = (index / 2) as f32 / 12.0 * std::f32::consts::TAU;
        let height = if index % 2 == 0 { -0.5 } else { 0.5 };
        Vec3::new(angle.cos() * 0.337, height, angle.sin() * 0.337)
    });
    let shape = Collider::convex(rim.collect()).with_density(0.4);
    for (index, (x, z)) in [(1.2, -4.3), (-3.6, -3.5), (6.3, -1.0)]
        .into_iter()
        .enumerate()
    {
        let place =
            Transform::from_xyz(x, 0.5, z).with_rotation(Quat::from_rotation_y(index as f32 * 1.7));
        let barrel = spawn_loose(commands, shape.clone(), place);
        commands.entity(barrel).insert(Barrel);
        let drum = Prop {
            size: Vec3::new(0.68, 1.0, 0.68),
            seed: 1 + index as u32,
            ..usual(PropKind::Drum)
        };
        dress(commands, barrel, drum);
    }
}

fn walk(
    input: Res<Input>,
    look: Res<Look>,
    mut players: Query<(&mut Velocity, &CharacterState), With<Player>>,
) {
    let right =
        input.key_axis(KeyCode::KeyA, KeyCode::KeyD) + input.pad_axis(GamepadAxis::LeftStickX);
    let back =
        input.key_axis(KeyCode::KeyW, KeyCode::KeyS) - input.pad_axis(GamepadAxis::LeftStickY);
    let direction = Quat::from_rotation_y(look.yaw) * Vec3::new(right, 0.0, back);
    let wanted = direction.clamp_length_max(1.0) * WALK_SPEED;
    for (mut velocity, state) in &mut players {
        velocity.linear.x = wanted.x;
        velocity.linear.z = wanted.z;
        let jump = input.key_pressed(KeyCode::Space) || input.pad_pressed(GamepadButton::South);
        if state.grounded && jump {
            velocity.linear.y = JUMP_SPEED;
        }
    }
}

/// K switches between the stylized and the low-poly style.
fn style(input: Res<Input>, mut style: ResMut<ArtStyle>) {
    if input.key_pressed(KeyCode::KeyK) {
        *style = style.other();
    }
}

fn look(
    time: Res<Time>,
    input: Res<Input>,
    mut look: ResMut<Look>,
    mut window: ResMut<WindowState>,
    mut exit: ResMut<AppExit>,
    mut camera: Single<&mut Transform, With<Camera>>,
) {
    // Escape first frees the mouse, then closes the game.
    if input.key_pressed(KeyCode::Escape) {
        exit.0 = !window.cursor_locked;
        window.cursor_locked = false;
    }
    if input.mouse_pressed(MouseButton::Left) {
        window.cursor_locked = true;
    }
    if window.cursor_locked {
        look.yaw -= input.mouse_delta.x * 0.0022;
        look.pitch -= input.mouse_delta.y * 0.0022;
    }
    look.yaw -= input.pad_axis(GamepadAxis::RightStickX) * 2.6 * time.delta;
    look.pitch += input.pad_axis(GamepadAxis::RightStickY) * 2.0 * time.delta;
    look.pitch = look.pitch.clamp(-1.5, 1.5);
    camera.rotation = Quat::from_euler(EulerRot::YXZ, look.yaw, look.pitch, 0.0);
}

fn throw(
    mut commands: Commands,
    input: Res<Input>,
    look: Res<Look>,
    kit: Res<Kit>,
    mut balls: ResMut<Balls>,
    mut audio: ResMut<Audio>,
    player: Single<(&Transform, &Velocity), With<Player>>,
) {
    let pressed =
        input.mouse_pressed(MouseButton::Left) || input.pad_pressed(GamepadButton::RightTrigger2);
    if !pressed {
        return;
    }
    let (transform, velocity) = *player;
    let aim = Quat::from_euler(EulerRot::YXZ, look.yaw, look.pitch, 0.0) * Vec3::NEG_Z;
    let position = transform.translation + Vec3::Y * 0.7 + aim * 0.7;
    let ball = commands
        .spawn((
            Ball,
            Transform::from_translation(position).with_scale(Vec3::splat(0.36)),
            MeshRenderer {
                mesh: kit.sphere,
                material: kit.ball,
            },
            RigidBody::dynamic().with_ccd(),
            Collider::sphere(0.5)
                .with_density(5.0)
                .with_restitution(0.3),
            Velocity::linear(aim * THROW_SPEED + velocity.linear * 0.5),
        ))
        .id();
    balls.0.push_back(ball);
    if balls.0.len() > MAX_BALLS {
        if let Some(oldest) = balls.0.pop_front() {
            commands.entity(oldest).try_despawn();
        }
    }
    audio.play_with(
        kit.throw,
        Play {
            pitch_variation: 0.1,
            ..Default::default()
        },
    );
}

/// Impact sounds, and barrels that explode when a ball hits them.
fn hits(
    mut commands: Commands,
    mut collisions: MessageReader<CollisionStarted>,
    kit: Res<Kit>,
    mut audio: ResMut<Audio>,
    balls: Query<(), With<Ball>>,
    barrels: Query<&Transform, With<Barrel>>,
    mut bodies: Query<(&Transform, &RigidBody, &mut Velocity)>,
) {
    let mut exploding: Vec<Entity> = Vec::new();
    for collision in collisions.read() {
        let mut speed: f32 = 0.0;
        let mut place = Vec3::ZERO;
        for (one, other) in [(collision.a, collision.b), (collision.b, collision.a)] {
            if let Ok((transform, _, velocity)) = bodies.get(one) {
                if velocity.linear.length() > speed {
                    speed = velocity.linear.length();
                    place = transform.translation;
                }
            }
            if barrels.contains(one) && balls.contains(other) && !exploding.contains(&one) {
                exploding.push(one);
            }
        }
        if speed > 2.0 {
            audio.play_with(
                kit.hit,
                Play {
                    volume: (speed / 20.0).min(0.7),
                    pitch_variation: 0.25,
                    ..Play::at(place)
                },
            );
        }
    }

    // Barrels close to an explosion go off too.
    let mut next = 0;
    while let Some(center) = exploding
        .get(next)
        .and_then(|barrel| barrels.get(*barrel).ok())
        .map(|transform| transform.translation)
    {
        commands.entity(exploding[next]).try_despawn();
        next += 1;
        for (transform, body, mut velocity) in &mut bodies {
            let offset = transform.translation - center;
            let distance = offset.length();
            if body.kind == BodyKind::Dynamic && distance < BLAST_RADIUS {
                let strength = BLAST_SPEED * (1.0 - distance / BLAST_RADIUS);
                let push = (offset.normalize_or(Vec3::Y) + Vec3::Y * 0.5) * strength;
                velocity.linear += push;
                velocity.angular += Vec3::new(push.z, 0.0, -push.x) * 0.6;
            }
        }
        commands.spawn((
            Transform::from_translation(center),
            ParticleEmitter::new(presets::explosion()),
        ));
        commands.spawn((
            Transform::from_translation(center),
            ParticleEmitter::new(presets::sparks().once()),
        ));
        commands.spawn((
            Flash(1.0),
            Transform::from_translation(center + Vec3::Y * 0.6),
            PointLight {
                color: Vec3::new(1.0, 0.6, 0.25),
                intensity: 0.0,
                range: 14.0,
            },
        ));
        // One bang for a whole chain: the same sound at the same moment would
        // only add up to a louder one.
        if next == 1 {
            audio.play_with(kit.explosion, Play::at(center));
        }
    }
}

type PropOrBall = Or<(With<Loose>, With<Ball>)>;

fn rebuild(
    mut commands: Commands,
    input: Res<Input>,
    mut balls: ResMut<Balls>,
    props: Query<Entity, PropOrBall>,
) -> bool {
    let wanted = input.key_pressed(KeyCode::KeyR);
    if wanted {
        balls.0.clear();
        for prop in &props {
            commands.entity(prop).despawn();
        }
    }
    wanted
}

fn build_again(In(wanted): In<bool>, commands: Commands, kit: Res<Kit>) {
    if wanted {
        build_props(commands, kit);
    }
}

fn flicker(time: Res<Time>, mut lights: Query<(&Flicker, &mut PointLight)>) {
    for (flicker, mut light) in &mut lights {
        let t = time.elapsed as f32 * 7.0 + flicker.0;
        light.intensity = 8.0 + (t.sin() + (t * 2.3).sin() * 0.6 + (t * 5.1).sin() * 0.3) * 1.3;
    }
}

fn fade_flashes(
    mut commands: Commands,
    time: Res<Time>,
    mut flashes: Query<(Entity, &mut Flash, &mut PointLight)>,
) {
    for (entity, mut flash, mut light) in &mut flashes {
        light.intensity = 160.0 * flash.0 * flash.0;
        flash.0 -= time.delta * 2.2;
        if flash.0 <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

/// Throws at the wall, the dominoes, the pyramid and a barrel.
pub fn bot(world: &mut World, time: f32) {
    // (time, yaw, pitch)
    const THROWS: [(f32, f32, f32); 8] = [
        (1.0, 0.0, 0.0),
        (1.2, 0.06, -0.02),
        (1.4, -0.05, 0.02),
        (2.0, -0.62, -0.06),
        (2.4, 0.50, -0.02),
        (2.95, 0.28, 0.02),
        (3.8, 0.0, -0.02),
        (4.0, -0.1, -0.05),
    ];
    let next = THROWS.iter().find(|throw| throw.0 + 0.05 > time);
    let (at, yaw, pitch) = next.copied().unwrap_or((f32::MAX, 0.0, -0.06));
    let blend = 0.35;
    let mut look = world.resource_mut::<Look>();
    if at - time < 0.35 || at == f32::MAX {
        look.yaw += (yaw - look.yaw) * blend;
        look.pitch += (pitch - look.pitch) * blend;
    }
    let click = (0.0..0.05).contains(&(time - at));
    world
        .resource_mut::<Input>()
        .set_mouse(MouseButton::Left, click);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn standing(app: &mut App) -> (usize, usize) {
        let props = app
            .world
            .query_filtered::<&Transform, With<Loose>>()
            .iter(&app.world)
            .filter(|transform| transform.translation.y > 1.7)
            .count();
        let barrels = app
            .world
            .query_filtered::<(), With<Barrel>>()
            .iter(&app.world)
            .count();
        (props, barrels)
    }

    #[test]
    fn balls_knock_things_over_and_barrels_explode() {
        let mut app = App::new();
        app.insert_resource(Audio::silent());
        game(&mut app);
        crate::play(&mut app, |_, _| {}, 0.9, |_| false);
        let (tall, barrels) = standing(&mut app);
        assert!(tall > 20, "the wall fell over by itself: {tall}");
        crate::play(&mut app, bot, 6.0, |_| false);
        let (tall_after, barrels_after) = standing(&mut app);
        assert!(tall_after < tall / 2, "{tall_after} of {tall} still up");
        assert!(barrels_after < barrels, "no barrel exploded");
    }
}
