//! An island with a round road near the shore, and a bay for ships.

use std::f32::consts::{PI, TAU};

use bevy_ecs::prelude::*;
use real_engine::model::Model;
use real_engine::prelude::*;
use real_paths::{PathSide, Pathway, RoadLines};
use real_plants::Plant;

/// How high the island is where the road goes around.
pub const GROUND: f32 = 1.2;
/// Width of the square with the island in it.
const LAND: f32 = 200.0;
const ISLAND: Vec2 = Vec2::new(0.0, 38.0);
/// The middle of the road, and how wide it is.
const RING: f32 = 7.4;
const ROAD: f32 = 6.4;
const PIER: f32 = 15.0;
/// On a rock in the sea, behind the car and the ship.
const LIGHTHOUSE: Vec3 = Vec3::new(98.0, 3.2, -88.0);
/// Where the finely divided part of the sea is.
const BAY: Vec3 = Vec3::new(0.0, 0.0, -62.0);

fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let part = ((value - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// How far a place is from the shore, towards the middle of the island.
fn inland(x: f32, z: f32) -> f32 {
    let way = Vec2::new(x, z) - ISLAND;
    let angle = way.y.atan2(way.x);
    58.0 + (angle * 5.0 + 0.6).sin() * 1.8 + (angle * 9.0).sin() * 1.1 - way.length()
}

/// The middle of the road that leads inland from the ring.
fn way_out(z: f32) -> f32 {
    ((z - RING) * 0.06).sin() * 7.0
}

pub fn height(x: f32, z: f32) -> f32 {
    let shore = inland(x, z);
    if shore < 0.0 {
        return (shore * 0.24).max(-7.0);
    }
    let bumps = (x * 0.13 + 1.0).sin() * (z * 0.11).cos() + (x * 0.06 - z * 0.08).sin();
    let from_ring = Vec2::new(x, z).length();
    let hills = smooth(20.0, 52.0, from_ring) * smooth(3.0, 24.0, shore);
    let valley = 1.0 - 0.85 * smooth(14.0, 4.0, (x - way_out(z)).abs()) * smooth(0.0, 8.0, z);
    GROUND * smooth(0.0, 6.0, shore) + hills * valley * (7.0 + bumps * 3.2)
}

fn is_road(x: f32, z: f32, beyond: f32) -> bool {
    let half = ROAD * 0.5 + beyond;
    (Vec2::new(x, z).length() - RING).abs() < half
        || z > RING && (x - way_out(z)).abs() < half - 0.7
}

/// The ground seen from above: sand along the shore, and turf in two shades.
fn ground_picture() -> Image {
    const SIZE: u32 = 512;
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for row in 0..SIZE {
        for column in 0..SIZE {
            let place = |at: u32| ((at as f32 + 0.5) / SIZE as f32 - 0.5) * LAND;
            let (x, z) = (place(column), place(row));
            let patches = (x * 0.17).sin() * (z * 0.21 + 0.7).cos() + (x * 0.31 + z * 0.12).sin();
            let turf = Vec3::new(0.27, 0.43, 0.13);
            let dry = Vec3::new(0.52, 0.54, 0.17);
            let sand = Vec3::new(0.87, 0.77, 0.56);
            let turf = turf.lerp(dry, smooth(0.5, 1.7, patches) * 0.7);
            let color = sand.lerp(turf, smooth(3.8, 5.4, inland(x, z) + patches * 0.3));
            rgba.extend((color * 255.0).to_array().map(|part| part as u8));
            rgba.push(255);
        }
    }
    Image {
        width: SIZE,
        height: SIZE,
        rgba,
        nearest: false,
    }
}

/// Small random numbers that are the same each time.
struct Dice(u32);

impl Dice {
    fn from(&mut self, low: f32, high: f32) -> f32 {
        self.0 = (self.0.wrapping_mul(1_664_525)).wrapping_add(1_013_904_223);
        low + (self.0 >> 8) as f32 / (1 << 24) as f32 * (high - low)
    }
}

/// Boxes and round things in one mesh, each with its own color.
#[derive(Default)]
struct Pile(Mesh);

impl Pile {
    fn add(&mut self, mesh: Mesh, place: Transform, color: Vec4) {
        let first = self.0.vertices.len() as u32;
        let bytes = (color * 255.0).to_array().map(|part| part as u8);
        for mut vertex in mesh.vertices {
            let at = place.rotation * (Vec3::from(vertex.position) * place.scale);
            vertex.position = (at + place.translation).into();
            vertex.normal = (place.rotation * Vec3::from(vertex.normal)).into();
            vertex.color = bytes;
            self.0.vertices.push(vertex);
        }
        self.0
            .indices
            .extend(mesh.indices.iter().map(|index| index + first));
    }

    fn block(&mut self, at: Vec3, size: Vec3, turn: f32, color: Vec4) {
        let place = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn));
        self.add(Mesh::cuboid(size), place, color);
    }

    /// Round walls from one height and radius to the next, each in a color.
    fn turned(&mut self, middle: Vec3, sides: u32, rings: &[(f32, f32, Vec4)]) {
        let mut mesh = Mesh::default();
        let mut colors = Vec::new();
        for pair in rings.windows(2) {
            let [(low, wide, _), (high, narrow, color)] = [pair[0], pair[1]];
            let slope = Vec2::new(high - low, wide - narrow).normalize_or(Vec2::Y);
            let first = mesh.vertices.len() as u32;
            for side in 0..=sides {
                let (z, x) = (side as f32 / sides as f32 * TAU).sin_cos();
                let normal = Vec3::new(x * slope.x, slope.y, z * slope.x);
                for (y, radius) in [(low, wide), (high, narrow)] {
                    let at = middle + Vec3::new(x * radius, y, z * radius);
                    mesh.vertices
                        .push(real_engine::render::Vertex::new(at, normal, Vec2::ZERO));
                    colors.push((color * 255.0).to_array().map(|part| part as u8));
                }
                if side < sides {
                    let at = first + side * 2;
                    mesh.indices
                        .extend([at, at + 1, at + 2, at + 2, at + 1, at + 3]);
                }
            }
        }
        let first = self.0.vertices.len() as u32;
        for (mut vertex, color) in mesh.vertices.into_iter().zip(colors) {
            vertex.color = color;
            self.0.vertices.push(vertex);
        }
        self.0
            .indices
            .extend(mesh.indices.iter().map(|index| index + first));
    }
}

/// A pier of planks on posts, from the beach out into the bay.
fn pier() -> Mesh {
    let mut pile = Pile::default();
    let mut dice = Dice(5);
    let woods = [0.44, 0.50, 0.40, 0.47].map(|part| srgb(part * 1.12, part * 0.86, part * 0.62));
    let dark = srgb(0.30, 0.22, 0.16);
    let (from, to, deck) = (-13.5, -31.0, GROUND + 0.18);
    let mut z = from;
    while z > to {
        let wide = 3.0 + dice.from(-0.1, 0.1);
        let wood = woods[dice.from(0.0, 3.99) as usize];
        let at = Vec3::new(PIER + dice.from(-0.05, 0.05), deck, z);
        pile.block(
            at,
            Vec3::new(wide, 0.09, 0.42),
            dice.from(-0.012, 0.012),
            wood,
        );
        z -= 0.46;
    }
    for side in [-1.25, 1.25] {
        let at = Vec3::new(PIER + side, deck - 0.17, (from + to) * 0.5);
        pile.block(at, Vec3::new(0.18, 0.24, from - to), 0.0, dark);
    }
    for step in 0..6 {
        let z = from - 1.2 - step as f32 * 3.15;
        for side in [-1.5, 1.5] {
            let top = deck + 0.62 + dice.from(-0.06, 0.06);
            let rings = [
                (-6.0, 0.15, dark),
                (top - 0.2, 0.14, dark),
                (top - 0.2, 0.17, srgb(0.86, 0.80, 0.66)),
                (top - 0.08, 0.17, srgb(0.86, 0.80, 0.66)),
                (top - 0.08, 0.14, dark),
                (top, 0.11, dark),
                (top, 0.0, dark),
            ];
            pile.turned(Vec3::new(PIER + side, 0.0, z), 9, &rings);
        }
    }
    pile.0
}

fn lighthouse(sides: u32) -> Mesh {
    let mut pile = Pile::default();
    let (white, red) = (srgb(0.95, 0.93, 0.88), srgb(0.80, 0.20, 0.15));
    let (dark, stone) = (srgb(0.17, 0.20, 0.24), srgb(0.58, 0.56, 0.52));
    let wide = |y: f32| 1.95 - y * 0.082;
    let mut rings = vec![
        (-2.0, 2.7, stone),
        (0.7, 2.6, stone),
        (0.7, 2.0, stone),
        (0.7, wide(0.7), white),
    ];
    for band in 1..=5 {
        let y = 0.7 + band as f32 * 2.0;
        rings.push((y, wide(y), if band % 2 == 0 { red } else { white }));
        // The next one starts sharply.
        rings.push((y, wide(y), white));
    }
    rings.extend([
        (10.7, 1.85, dark),
        (10.95, 1.85, dark),
        (10.95, 0.85, dark),
        (11.15, 0.85, dark),
        (12.5, 0.85, srgb(1.0, 0.90, 0.58)),
        (12.5, 1.15, red),
        (13.5, 0.12, red),
        (14.2, 0.05, dark),
        (14.2, 0.0, dark),
    ]);
    pile.turned(Vec3::ZERO, sides, &rings);
    for side in 0..12 {
        let (z, x) = (side as f32 / 12.0 * TAU).sin_cos();
        let at = Vec3::new(x * 1.72, 11.3, z * 1.72);
        pile.block(at, Vec3::new(0.06, 0.75, 0.06), 0.0, dark);
        let bar = Vec3::new(x * 1.72, 11.67, z * 1.72);
        let turn = -(side as f32 / 12.0 * TAU);
        pile.block(bar, Vec3::new(0.06, 0.06, 0.95), turn, dark);
        // Two posts between the panes.
        if side % 3 == 0 {
            let post = Vec3::new(x * 0.84, 11.82, z * 0.84);
            pile.block(post, Vec3::new(0.10, 1.4, 0.10), turn, dark);
        }
    }
    // The door and two windows, towards the road.
    for (y, high) in [(1.65, 1.9), (5.0, 0.9), (8.3, 0.8)] {
        let turn = 1.45;
        let away = Quat::from_rotation_y(turn) * Vec3::Z * (wide(y) - 0.02);
        let at = away + Vec3::Y * y;
        pile.block(at, Vec3::new(0.95, high, 0.18), turn, dark);
    }
    pile.0
}

/// A square of water that is finely divided near its middle and reaches to the
/// horizon.
fn sea(divisions: u32) -> Mesh {
    let mut mesh = Mesh::plane(2.0, divisions);
    for vertex in &mut mesh.vertices {
        for axis in [0, 2] {
            let part = vertex.position[axis];
            vertex.position[axis] = part * 48.0 + part.powi(7) * 620.0;
        }
    }
    mesh
}

type Look = (Handle<Mesh>, Handle<Material>);

fn read(world: &mut World, bytes: &[u8]) -> Look {
    let model = Model::from_bytes(bytes).expect("a model of the demo is damaged");
    let node = model.nodes.iter().find(|node| node.mesh.is_some());
    let node = node.expect("the model shows something");
    let (mesh, material) = (node.mesh.unwrap_or(0), node.material.unwrap_or(0));
    let mut material = model.materials[material].1.clone();
    let mut images = world.resource_mut::<Assets<Image>>();
    let mut picture =
        |index: Option<usize>| index.map(|index| images.add(model.images[index].1.clone()));
    material.material.texture = picture(material.texture);
    material.material.normal_texture = picture(material.normal_texture);
    let mesh = model.meshes[mesh].1.clone();
    let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
    let material = world
        .resource_mut::<Assets<Material>>()
        .add(material.material);
    (mesh, material)
}

pub fn setup(world: &mut World) {
    let mut environment = Environment {
        fog_density: 0.0016,
        shadow_distance: 34.0,
        ..Default::default()
    };
    environment.look = real_engine::render::Look {
        saturation: 1.12,
        temperature: 0.06,
        contrast: 1.08,
        ..real_engine::render::Look::preset(LookPreset::Natural)
    };
    world.insert_resource(environment);
    world.spawn((
        DirectionalLight::default(),
        Transform::default().looking_at(Vec3::new(0.62, -0.7, -0.55), Vec3::Y),
    ));
    SkyPreset::Fair.apply(world);

    // Shapes, and what they are in the low-poly style.
    let both = |world: &mut World, full: Mesh, simple: Mesh| {
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let (full, simple) = (meshes.add(full), meshes.add(simple));
        world.resource_mut::<SimpleMeshes>().insert(full, simple);
        full
    };
    let paint = |world: &mut World, material: Material| {
        world.resource_mut::<Assets<Material>>().add(material)
    };

    let picture = world.resource_mut::<Assets<Image>>().add(ground_picture());
    let soil = Material {
        texture: Some(picture),
        color: Vec4::ONE,
        ..Material::ground()
    };
    let material = paint(world, soil);
    let mesh = both(
        world,
        Mesh::terrain(LAND, 150, height),
        Mesh::terrain(LAND, 80, height).faceted(),
    );
    world.spawn((Name::new("Island"), MeshRenderer { mesh, material }));

    let mut grass = Material::grass();
    grass.texture = Some(picture);
    grass.params.w = 0.75;
    grass.extra.z = LAND;
    let material = paint(world, grass);
    let meadow = |x: f32, z: f32| {
        let on_pier = (x - PIER).abs() < 2.4 && z < -10.5;
        let grows = inland(x, z) > 4.8 && !is_road(x, z, 0.45) && !on_pier;
        grows.then(|| height(x, z))
    };
    let mesh = both(
        world,
        Mesh::grass(64.0, 110_000, 0.42, meadow),
        Mesh::tufts(64.0, 7_000, 0.5, |x, z| meadow(x, z).map(|y| y - 0.06)),
    );
    world.spawn((Name::new("Grass"), MeshRenderer { mesh, material }));

    let ring = (0..16).map(|step| {
        let (z, x) = (step as f32 / 16.0 * TAU).sin_cos();
        Vec3::new(x * RING, GROUND, z * RING)
    });
    let road = Pathway {
        width: ROAD,
        surface: Road::Asphalt,
        sides: PathSide::Stones,
        ..Default::default()
    };
    world.spawn(Pathway {
        points: ring.collect(),
        lines: RoadLines::Middle,
        closed: true,
        layer: 1,
        ..road.clone()
    });
    let out = (0..12).map(|step| {
        let z = RING + 1.0 + step as f32 * 5.0;
        Vec3::new(way_out(z), height(way_out(z), z), z)
    });
    world.spawn(Pathway {
        points: out.collect(),
        width: ROAD - 1.4,
        ..road
    });

    let mut water = Material::water();
    water.params.x = 0.16;
    let material = paint(world, water);
    let mesh = both(world, sea(190), sea(70));
    let place = Transform::from_translation(BAY);
    world.spawn((Name::new("Sea"), MeshRenderer { mesh, material }, place));

    let wood = paint(
        world,
        Material::lit(Vec4::ONE).metallic_roughness(0.0, 0.85),
    );
    let walls = paint(world, Material::lit(Vec4::ONE).metallic_roughness(0.0, 0.6));
    let mesh = world.resource_mut::<Assets<Mesh>>().add(pier());
    world.spawn(MeshRenderer {
        mesh,
        material: wood,
    });
    let mesh = both(world, lighthouse(32), lighthouse(9).faceted());
    let place = Transform::from_translation(LIGHTHOUSE)
        .with_scale(Vec3::splat(1.35))
        .with_rotation(Quat::from_rotation_y(2.2));
    world.spawn((
        MeshRenderer {
            mesh,
            material: walls,
        },
        place,
    ));

    rocks_and_islands(world, both);
    plants(world);
    goods(world);
}

fn rocks_and_islands(world: &mut World, both: impl Fn(&mut World, Mesh, Mesh) -> Handle<Mesh>) {
    let stone = Material {
        color: srgb(0.60, 0.57, 0.52),
        ..Material::rock()
    };
    let stone = world.resource_mut::<Assets<Material>>().add(stone);
    let shapes = [3, 8, 21].map(|seed| {
        let size = Vec3::new(1.0, 0.8, 1.0);
        both(
            world,
            Mesh::rock(size, seed, 4),
            Mesh::rock(size, seed, 2).faceted(),
        )
    });
    // Along the shore, below the lighthouse, and far away at the horizon.
    for (index, (x, z, size)) in [
        (0.0, 0.0, Vec3::new(15.0, 8.0, 13.0)),
        (-9.0, 3.0, Vec3::new(7.0, 5.0, 8.0)),
        (8.0, 5.0, Vec3::new(8.0, 6.0, 6.0)),
        (3.0, -9.0, Vec3::new(9.0, 6.5, 6.0)),
        (-15.0, 6.0, Vec3::splat(3.0)),
    ]
    .into_iter()
    .enumerate()
    {
        let place = Transform::from_xyz(LIGHTHOUSE.x + x, -1.8, LIGHTHOUSE.z + z)
            .with_rotation(Quat::from_rotation_y(index as f32 * 2.1))
            .with_scale(size);
        let mesh = shapes[index % 3];
        world.spawn((
            MeshRenderer {
                mesh,
                material: stone,
            },
            place,
        ));
    }
    let near = [
        (-14.5, -17.5, 1.7),
        (-17.6, -16.0, 2.6),
        (-16.4, -19.4, 1.2),
        (22.6, -14.4, 2.1),
        (25.0, -13.0, 3.1),
        (7.6, -20.6, 1.0),
        (12.4, 12.6, 1.3),
        (-12.8, 9.6, 1.1),
    ];
    for (index, (x, z, size)) in near.into_iter().enumerate() {
        let place = Transform::from_xyz(x, height(x, z) - size * 0.16, z)
            .with_rotation(Quat::from_rotation_y(index as f32 * 1.7))
            .with_scale(Vec3::splat(size));
        let mesh = shapes[index % 3];
        world.spawn((
            MeshRenderer {
                mesh,
                material: stone,
            },
            place,
        ));
    }
    let far = [
        (-210.0, -330.0, Vec3::new(120.0, 46.0, 60.0)),
        (-120.0, -360.0, Vec3::new(70.0, 24.0, 40.0)),
        (150.0, -300.0, Vec3::new(90.0, 38.0, 60.0)),
        (235.0, -270.0, Vec3::new(110.0, 60.0, 80.0)),
        (330.0, -90.0, Vec3::new(120.0, 50.0, 90.0)),
        (-330.0, -120.0, Vec3::new(130.0, 56.0, 90.0)),
    ];
    let green = Material {
        color: srgb(0.42, 0.50, 0.36),
        ..Material::rock()
    };
    let green = world.resource_mut::<Assets<Material>>().add(green);
    for (index, (x, z, size)) in far.into_iter().enumerate() {
        let place = Transform::from_xyz(x, -4.0, z)
            .with_rotation(Quat::from_rotation_y(index as f32 * 0.9))
            .with_scale(size);
        let mesh = shapes[index % 3];
        world.spawn((
            MeshRenderer {
                mesh,
                material: green,
            },
            place,
        ));
    }
}

fn plants(world: &mut World) {
    let mut dice = Dice(77);
    let mut taken: Vec<(Vec2, f32)> = Vec::new();
    for index in 0..190u32 {
        let (angle, far) = (dice.from(0.0, TAU), dice.from(0.0, 1.0).sqrt() * 54.0);
        let place = ISLAND + Vec2::from_angle(angle) * far;
        let (x, z) = place.into();
        let from_ring = place.length();
        let bush = index % 4 == 0;
        // The bay and the ship stay in view, and the camera has room.
        let is_free = if bush { 13.0 } else { 19.0 } < from_ring
            && (bush || z > -2.0 || x.abs() > 27.0)
            && inland(x, z) > 6.5
            && !is_road(x, z, if bush { 1.4 } else { 2.6 });
        let room = if bush { 1.1 } else { 2.3 };
        let near = |(other, wide): &(Vec2, f32)| other.distance(place) < room + wide;
        if !is_free || taken.iter().any(near) {
            continue;
        }
        taken.push((place, room));
        let (plant, size) = if bush {
            let plant = Plant {
                seed: 1 + index % 3,
                blossoms: [0.5, 0.0, 0.3][(index / 4 % 3) as usize],
                ..Plant::bush()
            };
            (plant, dice.from(0.8, 1.4))
        } else if height(x, z) > 4.2 || index % 3 == 0 {
            let plant = Plant {
                seed: 1 + index % 3,
                height: [4.4, 5.4, 4.9][(index % 3) as usize],
                ..Plant::fir()
            };
            (plant, dice.from(1.2, 2.0))
        } else {
            let plant = Plant {
                seed: 1 + index % 3,
                ..Plant::leafy()
            };
            (plant, dice.from(1.1, 1.6))
        };
        let place = Transform::from_xyz(x, height(x, z) - 0.05, z)
            .with_rotation(Quat::from_rotation_y(dice.from(0.0, TAU)))
            .with_scale(Vec3::splat(size));
        world.spawn((plant, place));
    }
    // Low ones in the middle of the ring, which the camera looks over.
    for (index, (x, z, size)) in [(0.3, 0.2, 0.6), (-1.0, 0.7, 0.45), (0.9, -0.8, 0.4)]
        .into_iter()
        .enumerate()
    {
        let bush = Plant {
            seed: 1 + index as u32,
            blossoms: 0.6,
            blossom_color: [
                Vec3::new(0.95, 0.42, 0.55),
                Vec3::new(1.0, 0.75, 0.2),
                Vec3::new(0.9, 0.9, 0.95),
            ][index],
            ..Plant::bush()
        };
        let place = Transform::from_xyz(x, GROUND - 0.04, z).with_scale(Vec3::splat(size));
        world.spawn((bush, place));
    }
}

/// Crates and barrels that wait at the pier.
fn goods(world: &mut World) {
    let full = read(world, include_bytes!("../../models/crate.glb"));
    let low = read(world, include_bytes!("../../models/crate_low.glb"));
    let crates = (full, low);
    let full = read(world, include_bytes!("../../models/drum.glb"));
    let low = read(world, include_bytes!("../../models/drum_low.glb"));
    let drums = (full, low);
    let deck = GROUND + 0.22;
    for ((full, low), at, turn, size) in [
        // Their middle is what is placed, not their bottom.
        (crates, Vec3::new(PIER + 0.8, deck + 0.35, -20.0), 0.2, 1.0),
        (
            crates,
            Vec3::new(PIER + 0.85, deck + 0.35, -20.85),
            -0.1,
            1.0,
        ),
        (
            crates,
            Vec3::new(PIER + 0.8, deck + 0.98, -20.42),
            0.5,
            0.85,
        ),
        (drums, Vec3::new(PIER - 0.95, deck + 0.5, -24.6), 0.4, 1.0),
        (drums, Vec3::new(PIER - 0.85, deck + 0.5, -25.5), 1.9, 1.0),
        (
            crates,
            Vec3::new(PIER + 3.1, GROUND + 0.385, -11.6),
            0.4,
            1.1,
        ),
        (drums, Vec3::new(PIER + 2.9, GROUND + 0.5, -10.2), 2.7, 1.0),
        (drums, Vec3::new(PIER + 3.8, GROUND + 0.5, -10.0), PI, 1.0),
    ] {
        world.spawn((
            MeshRenderer {
                mesh: full.0,
                material: full.1,
            },
            LowPoly {
                mesh: low.0,
                material: low.1,
                distance: 0.0,
            },
            Transform::from_translation(at)
                .with_rotation(Quat::from_rotation_y(turn))
                .with_scale(Vec3::splat(size)),
        ));
    }
}
