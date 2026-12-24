//! Shows the water, snow and ice, and stylized grass shaders: grass that takes
//! its color from the ground and bends around a walker, trails in the snow,
//! foam along the shore, and the view from below the water.
//!
//! `-- --clip <folder>` saves the pictures of short films instead, all of
//! them or those named after the folder.
//!
//! `cargo run --example shaders` opens a window: WASD, Q/E and right mouse
//! button to fly, and the number keys jump to places worth seeing. L goes
//! through the quality levels, P through the looks and U through the skies, and
//! K switches between the stylized and the low-poly style. M is for the music.
//! `-- --shot <folder>` saves pictures instead, and `-- --time` prints what
//! each quality level costs.

use real_animation::AnimationPlayer;
use real_audio::{Audio, AudioSettings, Sound};
use real_engine::model::Model;
use real_engine::prelude::*;

#[path = "common/props.rs"]
mod props;
use props::{barrel_files, Shape};
use real_paths::{PathSide, Pathway};
use real_plants::Plant;

const LAKE: Vec2 = Vec2::new(0.0, 6.0);

/// A lake in the middle, meadow on the left, snowy hills on the right and behind.
fn ground(x: f32, z: f32) -> f32 {
    let bumps = (x * 0.31).sin() * (z * 0.27).cos() * 0.35;
    let hills = ((x - 6.0) * 0.12).clamp(0.0, 1.0) + ((-z - 6.0) * 0.08).clamp(0.0, 1.0);
    let ridges = (x * 0.42 + z * 0.2).sin() * 1.1 + (z * 0.55 - x * 0.13).cos() * 0.9;
    let shore = ((Vec2::new(x, z).distance(LAKE) - 6.0) * 0.28).clamp(-1.0, 0.45);
    shore * 2.0 + bumps + hills * (2.6 + ridges)
}

fn snowy(x: f32, z: f32) -> f32 {
    let edge = (x * 0.9).sin() * 0.8 + (z * 0.7).cos() * 0.8;
    ((x - 5.0 + edge) * 0.5).max((-z - 6.0 + edge) * 0.5)
}

/// Width of the ground, and of the picture that colors it.
const GROUND: f32 = 60.0;
/// How many triangles the ground has along a side in the low-poly style.
const SIDES: u32 = 42;
/// The middle and width of the polished floor.
const FLOOR: Vec2 = Vec2::new(-21.0, 18.5);
const FLOOR_WIDTH: f32 = 7.0;
/// Where the snow keeps trails.
const SNOW_FIELD: Vec2 = Vec2::new(14.0, 5.0);

/// The Z of the middle of the trodden path through the meadow.
fn path_middle(x: f32) -> f32 {
    12.0 + (x * 0.22).sin() * 2.2 + (x * 0.07).cos() * 1.5
}

/// How much a place belongs to that path, 0 to 1.
fn path(x: f32, z: f32) -> f32 {
    (1.0 - ((z - path_middle(x)).abs() - 0.75) / 0.4).clamp(0.0, 1.0)
}

/// From the middle of the path to the line along its edge.
const PATH_SIDE: f32 = 0.95;
/// What lies along the path, from one X to another. The first list is for the
/// side towards the lake.
const PATH_EDGES: [&[(PathEdge, f32, f32)]; 2] = [
    &[
        (PathEdge::Dirt, -30.0, -21.0),
        (PathEdge::Grass, -21.0, -17.0),
        (PathEdge::Stones, -17.0, -12.0),
        (PathEdge::Dirt, 1.0, 4.6),
        (PathEdge::Snow, 4.6, 12.0),
        (PathEdge::Ice, 12.0, 17.0),
        (PathEdge::Snow, 17.0, 30.0),
    ],
    &[
        (PathEdge::Grass, -30.0, -18.0),
        (PathEdge::Stones, -18.0, -12.0),
        (PathEdge::Stones, 1.0, 4.8),
        (PathEdge::Ice, 4.8, 9.0),
        (PathEdge::Snow, 9.0, 30.0),
    ],
];
/// What the path is made of, from one X to another. The snow covers the rest.
const PATHS: [(f32, f32, Road, PathSide, i32); 3] = [
    (-29.0, -11.0, Road::Earth, PathSide::None, 0),
    (0.0, 6.0, Road::Earth, PathSide::None, 0),
    (-12.0, 1.0, Road::Cobblestones, PathSide::Grass, 1),
];

/// How much a place belongs to a patch of dry, yellow meadow, 0 to 1.
fn dry(x: f32, z: f32) -> f32 {
    let patches =
        (x * 0.19 + 1.0).sin() * (z * 0.23 - 0.5).cos() + (x * 0.07 - z * 0.11).sin() * 0.6;
    ((patches - 0.25) * 2.5).clamp(0.0, 1.0)
}

/// The ground seen from above: soil, dry patches and a path. The terrain shows
/// it, and the grass takes its colors from it.
fn ground_picture() -> Image {
    const SIZE: u32 = 512;
    let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0) as u8;
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for row in 0..SIZE {
        for column in 0..SIZE {
            let x = (column as f32 + 0.5) / SIZE as f32 * GROUND - GROUND * 0.5;
            let z = (row as f32 + 0.5) / SIZE as f32 * GROUND - GROUND * 0.5;
            let soil = Vec3::new(0.24, 0.40, 0.12);
            let straw = Vec3::new(0.62, 0.52, 0.12);
            let earth = Vec3::new(0.42, 0.30, 0.17);
            let color = soil.lerp(straw, dry(x, z)).lerp(earth, path(x, z));
            rgba.extend([byte(color.x), byte(color.y), byte(color.z), 255]);
        }
    }
    Image {
        width: SIZE,
        height: SIZE,
        rgba,
        nearest: false,
    }
}

/// Places worth looking from: a name, where the camera is and what it looks at.
/// The number keys jump to them, and `--shot` takes a picture from each.
const VIEWS: [(&str, Vec3, Vec3); 14] = [
    (
        "bending",
        Vec3::new(-13.5, 3.4, 14.4),
        Vec3::new(-13.5, 0.9, 9.8),
    ),
    (
        "ground",
        Vec3::new(-2.6, 2.0, 12.6),
        Vec3::new(-6.0, 0.3, 10.9),
    ),
    (
        "occlusion",
        Vec3::new(-8.6, 2.6, 8.6),
        Vec3::new(-10.5, 0.9, 6.0),
    ),
    (
        "trails",
        Vec3::new(11.5, 5.2, 12.5),
        Vec3::new(14.0, 1.6, 5.0),
    ),
    (
        "shore",
        Vec3::new(-6.4, 1.7, 10.6),
        Vec3::new(-3.4, 0.0, 7.4),
    ),
    (
        "under_water",
        Vec3::new(1.6, -0.9, 9.4),
        Vec3::new(-0.8, -0.6, 5.2),
    ),
    (
        "overview",
        Vec3::new(-7.0, 4.2, 17.0),
        Vec3::new(1.5, 0.6, 0.0),
    ),
    (
        "water",
        Vec3::new(-2.5, 1.5, 12.5),
        Vec3::new(1.0, 0.0, 4.0),
    ),
    (
        "snow_ice",
        Vec3::new(5.0, 3.6, 4.6),
        Vec3::new(8.6, 1.9, -1.0),
    ),
    (
        "mirror",
        Vec3::new(FLOOR.x + 6.0, 2.6, FLOOR.y + 5.5),
        Vec3::new(FLOOR.x, 1.0, FLOOR.y),
    ),
    // Blades and flowers in front of water, whose edges have to stay clean.
    (
        "edges",
        Vec3::new(-5.6, 1.9, 13.4),
        Vec3::new(-2.0, 0.1, 8.0),
    ),
    // The path and what lies along it, first in the meadow, then in the snow.
    (
        "path",
        Vec3::new(-13.0, 2.6, 13.6),
        Vec3::new(-6.0, 0.3, 11.2),
    ),
    (
        "snowy_path",
        Vec3::new(1.4, 3.2, 14.6),
        Vec3::new(9.0, 1.2, 13.2),
    ),
    // Low over the path, where its stones show their sides.
    (
        "stones",
        Vec3::new(-0.5, 0.95, 12.3),
        Vec3::new(-6.0, 0.35, 11.2),
    ),
];

/// Firs: (x, z, height, turn)
const FIRS: [(f32, f32, f32, f32); 9] = [
    (-21.0, 3.0, 5.2, 0.3),
    (-17.5, -1.5, 4.4, 1.9),
    (-24.0, 8.5, 6.0, 4.0),
    (-13.0, -5.0, 4.8, 2.6),
    (-6.5, -4.5, 5.5, 5.1),
    (-25.0, -3.0, 5.0, 0.9),
    (-3.5, 19.0, 4.6, 3.3),
    (-9.0, 21.5, 5.4, 1.2),
    (4.0, 20.0, 4.2, 5.7),
];

/// Barrels: (x, z, height, turn)
const BARRELS: [(f32, f32, f32, f32); 3] = [
    (-9.0, 7.6, 1.1, 0.4),
    (-8.7, 6.3, 1.1, 2.2),
    (-12.3, 5.4, 1.1, 4.4),
];

/// Wooden crates: (x, z, height above the ground, turn)
const CRATES: [(f32, f32, f32, f32); 4] = [
    (-11.2, 6.2, 0.0, 0.2),
    (-10.1, 6.5, 0.0, -0.3),
    (-10.7, 6.3, 1.0, 0.6),
    (-9.9, 5.3, 0.0, 1.0),
];

/// Blocks of ice in the snow: (x, z, size, turn)
const ICE_BLOCKS: [(f32, f32, Vec3, f32); 3] = [
    (8.6, -1.6, Vec3::new(1.7, 2.1, 1.6), 0.5),
    (6.9, -2.7, Vec3::new(1.25, 1.35, 1.25), 1.1),
    (9.9, -2.6, Vec3::new(1.0, 0.95, 1.0), 0.1),
];

/// Whether the widest bush would fit here without growing into a trunk, a
/// barrel or a crate.
fn room_for_bush(x: f32, z: f32) -> bool {
    const BUSH: f32 = 1.25;
    let props = FIRS
        .iter()
        .chain(&BARRELS)
        .map(|&(x, z, height, _)| (x, z, height * 0.12 + 0.35));
    let crates = CRATES.iter().map(|&(x, z, ..)| (x, z, 0.75));
    props
        .chain(crates)
        .all(|(px, pz, wide)| Vec2::new(x - px, z - pz).length() > BUSH + wide)
}

/// Bushes on dry meadow: (x, z, height, turn). Not where the walkers and
/// clips pass.
fn bushes() -> Vec<(f32, f32, f32, f32)> {
    let mut random = 23u32;
    let mut chance = move || {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (random >> 8) as f32 / (1 << 24) as f32
    };
    let mut bushes: Vec<(f32, f32, f32, f32)> = Vec::new();
    for _ in 0..90 {
        let (x, z) = ((chance() - 0.5) * 44.0, (chance() - 0.5) * 44.0);
        let (height, turn) = (0.75 + 0.55 * chance(), chance() * 6.3);
        let paved = (x - FLOOR.x).abs().max((z - FLOOR.y).abs()) < FLOOR_WIDTH * 0.5 + 1.0;
        let alone = |other: &(f32, f32, f32, f32)| {
            Vec2::new(x - other.0, z - other.1).length() > height + other.2 * 0.5
        };
        if ground(x, z) > 0.5
            && snowy(x, z) < -0.25
            && path(x, z) < 0.25
            && !paved
            && room_for_bush(x, z)
            // The walker's round.
            && Vec2::new(x + 13.5, z - 10.5).length() > 3.4
            && bushes.iter().all(alone)
        {
            bushes.push((x, z, height, turn));
        }
    }
    bushes
}

/// Both versions of a model stand the same way, so the low-poly one can take
/// the place of the full one from far away and on low quality.
fn stand(commands: &mut Commands, (full, low_poly): (Shape, Shape), place: Transform) {
    commands.spawn((
        MeshRenderer {
            mesh: full.mesh,
            material: full.material,
        },
        LowPoly {
            mesh: low_poly.mesh,
            material: low_poly.material,
            distance: 0.0,
        },
        full.transform(place),
    ));
}

fn place_props(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
    mut images: ResMut<Assets<Image>>,
    mut simple: ResMut<SimpleMeshes>,
    mut clips: ResMut<Assets<AnimationClip>>,
    walkers: Query<Entity, With<Walker>>,
) {
    let models: [(&[u8], &[u8]); 3] = [
        barrel_files(),
        (
            include_bytes!("../../real_demos/models/crate.glb"),
            include_bytes!("../../real_demos/models/crate_low.glb"),
        ),
        (
            include_bytes!("landscape/ice_block.glb"),
            include_bytes!("landscape/ice_block_low.glb"),
        ),
    ];
    if let Ok(walker) = walkers.single() {
        spawn_walker(&mut commands, walker, &mut clips, |bytes| {
            Shape::read(bytes, &mut meshes, &mut materials, &mut images)
        });
    }
    let mut read = |(full, low_poly)| {
        let mut read = |bytes| Shape::read(bytes, &mut meshes, &mut materials, &mut images);
        (read(full), read(low_poly))
    };
    let [barrel, crate_model, ice] = models.map(&mut read);
    if let Some(material) = materials.get_mut(ice.0.material) {
        material.params.y = 0.12;
    }
    for (_, low_poly) in [barrel, crate_model, ice] {
        let faceted = meshes.get(low_poly.mesh).map(Mesh::faceted);
        simple.insert(low_poly.mesh, meshes.add(faceted.unwrap_or_default()));
    }
    for (index, (x, z, height, turn)) in FIRS.into_iter().enumerate() {
        // Three that differ, one of them slimmer.
        let kind = index as u32 % 3;
        let fir = Plant {
            seed: 1 + kind,
            height: 5.0,
            width: [3.2, 3.0, 2.6][kind as usize],
            trunk: 0.17,
            ..Plant::fir()
        };
        // Its roots reach into the ground, also on a slope.
        let place = Transform::from_xyz(x, ground(x, z) - 0.03, z)
            .with_rotation(Quat::from_rotation_y(turn))
            .with_scale(Vec3::splat(height * 1.12 / fir.height));
        commands.spawn((fir, place));
    }
    for (x, z, height, turn) in BARRELS {
        // A little into the ground, so nothing floats on a slope.
        let place = Transform::from_xyz(x, ground(x, z) - height * 0.04, z)
            .with_rotation(Quat::from_rotation_y(turn))
            .with_scale(Vec3::splat(height));
        stand(&mut commands, barrel, place);
    }
    for (x, z, up, turn) in CRATES {
        let place = Transform::from_xyz(x, ground(x, z) - 0.05 + up, z)
            .with_rotation(Quat::from_rotation_y(turn));
        stand(&mut commands, crate_model, place);
    }
    for (index, (x, z, height, turn)) in bushes().into_iter().enumerate() {
        let kind = index % 3;
        let bush = Plant {
            seed: 1 + kind as u32,
            blossoms: [0.0, 0.5, 0.0][kind],
            ..Plant::bush()
        };
        let place = Transform::from_xyz(x, ground(x, z) - 0.04, z)
            .with_rotation(Quat::from_rotation_y(turn))
            .with_scale(Vec3::splat(height));
        commands.spawn((bush, place));
    }
    for (x, z, size, turn) in ICE_BLOCKS {
        let place = Transform::from_xyz(x, ground(x, z) - size.y * 0.12, z)
            .with_scale(size)
            .with_rotation(Quat::from_euler(EulerRot::YXZ, turn, 0.06, 0.05));
        stand(&mut commands, ice, place);
    }
}

/// P goes on to the next look.
fn next_look(input: Res<Input>, mut environment: ResMut<Environment>) {
    if input.key_pressed(KeyCode::KeyP) {
        let looks = LookPreset::ALL;
        let current = environment.look.name();
        let index = looks.iter().position(|look| Some(*look) == current);
        let next = looks[index.map_or(0, |index| (index + 1) % looks.len())];
        environment.look = Look::preset(next);
    }
}

/// U goes on to the next ready-made sky.
fn next_sky(world: &mut World) {
    if world.resource::<Input>().key_pressed(KeyCode::KeyU) {
        let environment = world.resource::<Environment>();
        let index = SkyPreset::ALL.iter().position(|sky| sky.is_in(environment));
        let next = index.map_or(0, |index| (index + 1) % SkyPreset::ALL.len());
        SkyPreset::ALL[next].apply(world);
    }
}

/// K switches between the stylized and the low-poly style.
fn next_style(input: Res<Input>, mut style: ResMut<ArtStyle>) {
    if input.key_pressed(KeyCode::KeyK) {
        *style = style.other();
    }
}

/// L goes on to the next quality level: low, medium, high, ultra.
fn next_quality(input: Res<Input>, mut quality: ResMut<Quality>) {
    if input.key_pressed(KeyCode::KeyL) {
        let levels = QualityLevel::ALL;
        let index = levels.iter().position(|level| *level == quality.level);
        quality.level = levels[(index.unwrap_or(0) + 1) % levels.len()];
    }
}

fn red_pillar(materials: &mut Assets<Material>) -> Handle<Material> {
    materials.add(Material::lit(srgb(0.8, 0.15, 0.12)).metallic_roughness(0.0, 0.35))
}

/// Moves something in a loop over the ground.
#[derive(Component)]
struct Route {
    center: Vec2,
    reach: Vec2,
    /// Rounds per second, and where in the round it starts.
    speed: f32,
    start: f32,
    /// Height above the ground.
    lift: f32,
    on_snow: bool,
    /// Rides the waves instead of following the ground.
    swims: bool,
}

/// Spawns the figure of the presets with its bones, walking, inside `parent`.
/// Projects do this with a prefab; here it is done by hand, because an example
/// of the engine alone has none.
fn spawn_walker(
    commands: &mut Commands,
    parent: Entity,
    clips: &mut Assets<AnimationClip>,
    mut read: impl FnMut(&[u8]) -> Shape,
) {
    const FULL: &[u8] = include_bytes!("../../real_editor/templates/models/figure.glb");
    const LOW: &[u8] = include_bytes!("../../real_editor/templates/models/figure_low.glb");
    let (full, low_poly) = (read(FULL), read(LOW));
    let model = Model::from_bytes(FULL).expect("the figure is damaged");
    for (name, clip) in model.animations {
        clips.add_named(format!("figure.glb#{name}"), clip);
    }
    let root = commands
        .spawn((
            AnimationPlayer {
                clip: "Walk".into(),
                model: "figure.glb".into(),
                speed: 0.8,
                ..Default::default()
            },
            ChildOf(parent),
        ))
        .id();
    let mut nodes: Vec<Entity> = Vec::new();
    for node in model.nodes {
        let above = node.parent.map_or(root, |index| nodes[index]);
        let mut part = commands.spawn((Name::new(node.name), node.transform, ChildOf(above)));
        if node.mesh.is_some() {
            part.insert((
                MeshRenderer {
                    mesh: full.mesh,
                    material: full.material,
                },
                LowPoly {
                    mesh: low_poly.mesh,
                    material: low_poly.material,
                    distance: 0.0,
                },
            ));
        }
        nodes.push(part.id());
    }
}

/// Turns the walker to where it goes.
fn face_ahead(mut walkers: Query<(&Route, &mut Transform, &mut Walker)>) {
    for (route, mut transform, mut walker) in &mut walkers {
        let way = transform.translation - walker.0;
        walker.0 = transform.translation;
        if way.x.hypot(way.z) > 1e-4 && !route.swims {
            transform.rotation = Quat::from_rotation_y((-way.x).atan2(-way.z));
        }
    }
}

/// Where the walker was in the last frame.
#[derive(Component)]
struct Walker(Vec3);

fn follow_routes(time: Res<Time>, mut movers: Query<(&Route, &mut Transform)>) {
    for (route, mut transform) in &mut movers {
        let angle = (time.elapsed as f32 * route.speed + route.start) * std::f32::consts::TAU;
        // A figure of eight when it is longer than wide.
        let (x, z) = (angle.cos(), (angle * 2.0).sin() * 0.5 + angle.sin() * 0.5);
        let place = route.center + route.reach * Vec2::new(x, z);
        let mut y = ground(place.x, place.y);
        if route.on_snow {
            y += snowy(place.x, place.y).clamp(-0.3, 0.18);
        }
        if route.swims {
            y = Material::water().wave_height(place, time.elapsed as f32);
        }
        transform.translation = Vec3::new(place.x, y + route.lift, place.y);
    }
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
    mut images: ResMut<Assets<Image>>,
    mut environment: ResMut<Environment>,
    mut simple: ResMut<SimpleMeshes>,
) {
    // Shapes and what they are in the low-poly style.
    let mut both = |meshes: &mut Assets<Mesh>, full: Mesh, low_poly: Mesh| {
        let full = meshes.add(full);
        simple.insert(full, meshes.add(low_poly));
        full
    };
    SkyPreset::Fair.change(&mut environment);
    environment.ambient = 0.62;
    environment.trail_center = SNOW_FIELD;
    environment.trail_size = 32.0;
    commands.spawn((
        Camera::perspective(),
        Transform::from_xyz(-7.0, 4.2, 17.0).looking_at(Vec3::new(1.5, 0.6, 0.0), Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight::default(),
        Transform::default().looking_at(Vec3::new(-0.55, -0.62, -0.45), Vec3::Y),
    ));

    let picture = images.add(ground_picture());
    let mut soil = Material {
        texture: Some(picture),
        color: Vec4::ONE,
        ..Material::ground()
    };
    // Some puddles, which mirror what stands around them.
    soil.extra.x = 0.55;
    let soil = materials.add(soil);
    let snow = materials.add(Material::snow_ice());
    let water = materials.add(Material::water());
    let mut grass = Material::grass();
    grass.texture = Some(picture);
    // Mostly the color of the ground below, over a square as wide as the ground.
    grass.params.w = 0.8;
    grass.extra.z = GROUND;
    let grass = materials.add(grass);

    // The snow lies slightly above the soil, and sinks below it at its edge.
    commands.spawn(MeshRenderer {
        mesh: both(
            &mut meshes,
            Mesh::terrain(GROUND, 200, ground),
            Mesh::terrain(GROUND, SIDES, ground).faceted(),
        ),
        material: soil,
    });
    let snowfield = |x, z| ground(x, z) + snowy(x, z).clamp(-0.3, 0.18);
    commands.spawn(MeshRenderer {
        mesh: both(
            &mut meshes,
            Mesh::terrain(GROUND, 240, snowfield),
            Mesh::terrain(GROUND, SIDES, snowfield).faceted(),
        ),
        material: snow,
    });
    commands.spawn((
        MeshRenderer {
            mesh: both(&mut meshes, Mesh::plane(24.0, 160), Mesh::plane(24.0, 20)),
            material: water,
        },
        Transform::from_xyz(LAKE.x, 0.0, LAKE.y),
    ));
    for (from, to, surface, sides, layer) in PATHS {
        let count = (to - from) as u32;
        let points = (0..=count).map(|step| {
            let x = from + (to - from) * step as f32 / count as f32;
            Vec3::new(x, 0.0, path_middle(x))
        });
        commands.spawn(Pathway {
            width: PATH_SIDE * 2.0,
            surface,
            sides,
            layer,
            ..Pathway::new(points)
        });
    }
    for (side, pieces) in PATH_EDGES.into_iter().enumerate() {
        for &(kind, from, to) in pieces {
            let count = ((to - from) * 2.0) as u32;
            let mut line: Vec<Vec2> = (0..=count)
                .map(|step| {
                    let x = from + (to - from) * step as f32 / count as f32;
                    let far = if side == 0 { -PATH_SIDE } else { PATH_SIDE };
                    Vec2::new(x, path_middle(x) + far)
                })
                .collect();
            if side == 1 {
                // The path has to lie at the right hand.
                line.reverse();
            }
            let floor = |x: f32, z: f32| {
                let y = ground(x, z);
                let paved = (x - FLOOR.x).abs().max((z - FLOOR.y).abs()) < FLOOR_WIDTH * 0.5 + 0.3;
                let snow = snowy(x, z).clamp(-0.3, 0.18).max(0.0);
                (y > 0.0 && !paved).then_some(y + snow)
            };
            let material = match kind {
                PathEdge::Grass => grass,
                _ => materials.add(kind.material()),
            };
            commands.spawn(MeshRenderer {
                mesh: both(
                    &mut meshes,
                    Mesh::path_edge(kind, &line, floor),
                    Mesh::simple_path_edge(kind, &line, floor).faceted(),
                ),
                material,
            });
        }
    }

    // Grass and flowers must not grow through the bushes.
    let bushes = bushes();
    let meadow = |x: f32, z: f32| {
        let y = ground(x, z);
        let paved = (x - FLOOR.x).abs().max((z - FLOOR.y).abs()) < FLOOR_WIDTH * 0.5 + 0.3;
        // The edge of the path needs its place too.
        let off_path = (z - path_middle(x)).abs() > PATH_SIDE + 0.2;
        let bush = bushes
            .iter()
            .any(|bush| Vec2::new(x - bush.0, z - bush.1).length() < bush.2 * 0.55);
        (y > 0.35 && snowy(x, z) < -0.1 && off_path && !paved && !bush).then_some(y)
    };
    commands.spawn(MeshRenderer {
        mesh: both(
            &mut meshes,
            Mesh::grass(44.0, 90_000, 0.55, meadow),
            Mesh::tufts(44.0, 5_200, 0.6, |x, z| meadow(x, z).map(|y| y - 0.08)),
        ),
        material: grass,
    });

    // Ice boulders.
    let boulder = both(
        &mut meshes,
        Mesh::sphere(1.0),
        Mesh::icosphere(1.0, 1).faceted(),
    );
    let block = meshes.add(Mesh::cuboid(Vec3::ONE));
    for (mesh, x, z, scale, turn) in [
        (boulder, 7.5, 3.0, Vec3::new(1.3, 1.1, 1.2), 0.0),
        (boulder, 10.5, 0.5, Vec3::new(1.0, 1.6, 0.9), 0.6),
    ] {
        commands.spawn((
            MeshRenderer {
                mesh,
                material: snow,
            },
            Transform::from_xyz(x, ground(x, z) + scale.y * 0.4, z)
                .with_scale(scale)
                .with_rotation(Quat::from_euler(EulerRot::YXZ, turn, 0.12, 0.1)),
        ));
    }

    // Stones in the lake, which show the light that waves throw on its bed.
    let wood = materials.add(Material::lit(srgb(0.62, 0.44, 0.26)).metallic_roughness(0.0, 0.8));
    let stone = materials.add(Material::lit(srgb(0.52, 0.52, 0.55)).metallic_roughness(0.0, 0.9));
    for (x, z, size) in [
        (-1.5, 5.0, 0.9),
        (0.3, 4.2, 0.6),
        (1.2, 6.8, 1.1),
        (-0.6, 8.2, 0.5),
    ] {
        commands.spawn((
            MeshRenderer {
                mesh: boulder,
                material: stone,
            },
            Transform::from_xyz(x, ground(x, z) + size * 0.25, z).with_scale(Vec3::new(
                size,
                size * 0.7,
                size * 0.9,
            )),
        ));
    }

    // A polished floor with pillars on it, which it mirrors.
    let mut polished = Material::lit(srgb(0.16, 0.17, 0.2)).metallic_roughness(0.0, 0.08);
    polished.extra.x = 0.35;
    let polished = materials.add(polished);
    let brass = materials.add(Material::lit(srgb(0.9, 0.62, 0.25)).metallic_roughness(1.0, 0.3));
    let (floor_x, floor_z) = (FLOOR.x, FLOOR.y);
    let floor_y = ground(floor_x, floor_z) + 0.35;
    commands.spawn((
        MeshRenderer {
            mesh: block,
            material: polished,
        },
        // Deep enough to reach the ground where that lies lower.
        Transform::from_xyz(floor_x, floor_y - 0.8, floor_z).with_scale(Vec3::new(
            FLOOR_WIDTH,
            2.2,
            FLOOR_WIDTH,
        )),
    ));
    let pillar = meshes.add(Mesh::cylinder(0.3, 2.4));
    for (index, (x, z)) in [
        (-2.2, -2.2),
        (2.2, -2.2),
        (-2.2, 2.2),
        (2.2, 2.2),
        (0.0, 0.0),
    ]
    .into_iter()
    .enumerate()
    {
        let material = [wood, brass, red_pillar(&mut materials), stone, brass][index];
        commands.spawn((
            MeshRenderer {
                mesh: if index == 4 { boulder } else { pillar },
                material,
            },
            Transform::from_xyz(
                floor_x + x,
                floor_y + if index == 4 { 1.1 } else { 1.5 },
                floor_z + z,
            )
            .with_scale(if index == 4 {
                Vec3::splat(0.8)
            } else {
                Vec3::ONE
            }),
        ));
    }

    // A walker in the meadow, a buoy in the lake, and one of every kind of
    // trail in the snow.
    let red = materials.add(Material::lit(srgb(0.85, 0.22, 0.18)).metallic_roughness(0.0, 0.5));
    let ball = both(
        &mut meshes,
        Mesh::sphere(0.35),
        Mesh::icosphere(0.35, 1).faceted(),
    );
    commands.spawn((
        Walker(Vec3::ZERO),
        Transform::default(),
        Presence { radius: 1.3 },
        Route {
            center: Vec2::new(-13.5, 10.0),
            reach: Vec2::new(2.2, 1.2),
            speed: 0.07,
            start: 0.0,
            lift: 0.97,
            on_snow: false,
            swims: false,
        },
    ));
    commands.spawn((
        MeshRenderer {
            mesh: ball,
            material: red,
        },
        Presence { radius: 0.45 },
        Route {
            center: Vec2::new(-1.8, 9.0),
            reach: Vec2::new(1.2, 0.8),
            speed: 0.03,
            start: 0.3,
            lift: 0.05,
            on_snow: false,
            swims: true,
        },
    ));
    for (index, (kind, width)) in [
        (TrailKind::Footprints, 0.5),
        (TrailKind::Path, 0.7),
        (TrailKind::Skis, 0.45),
        (TrailKind::Treads, 1.1),
    ]
    .into_iter()
    .enumerate()
    {
        let row = index as f32;
        commands.spawn((
            MeshRenderer {
                mesh: ball,
                material: red,
            },
            SnowTrail {
                kind,
                width,
                ..Default::default()
            },
            Route {
                center: SNOW_FIELD + Vec2::new(-1.5 + row * 0.6, -2.4 + row * 2.3),
                reach: Vec2::new(4.6, 1.1),
                speed: 0.045,
                start: row * 0.19,
                lift: 0.3,
                on_snow: true,
                swims: false,
            },
        ));
    }
}

fn fly(
    time: Res<Time>,
    input: Res<Input>,
    mut window: ResMut<WindowState>,
    mut exit: ResMut<AppExit>,
    mut camera: Single<&mut Transform, With<Camera>>,
) {
    exit.0 |= input.key_pressed(KeyCode::Escape);
    let digits = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
        KeyCode::Digit0,
    ];
    for (key, (_, eye, target)) in digits.into_iter().zip(VIEWS) {
        if input.key_pressed(key) {
            **camera = Transform::from_translation(eye).looking_at(target, Vec3::Y);
        }
    }
    window.cursor_locked = input.mouse(MouseButton::Right);
    // A finger that is dragged turns the view, by a third of a circle from one
    // side of the picture to the other.
    let dragged = input.dragged() * 2.0 / window.width.max(1) as f32;
    let looked = match window.cursor_locked {
        true => input.mouse_delta * 0.002,
        false => dragged,
    };
    if looked != Vec2::ZERO {
        let (yaw, pitch, _) = camera.rotation.to_euler(EulerRot::YXZ);
        let pitch = (pitch - looked.y).clamp(-1.5, 1.5);
        camera.rotation = Quat::from_euler(EulerRot::YXZ, yaw - looked.x, pitch, 0.0);
    }
    let movement = camera.forward() * input.key_axis(KeyCode::KeyS, KeyCode::KeyW)
        + camera.right() * input.key_axis(KeyCode::KeyA, KeyCode::KeyD)
        + Vec3::Y * input.key_axis(KeyCode::KeyQ, KeyCode::KeyE);
    if movement != Vec3::ZERO {
        let place = camera.translation + movement.normalize_or_zero() * 8.0 * time.delta;
        // Neither into the ground nor beyond its edge.
        let edge = GROUND * 0.5 - 2.0;
        let (x, z) = (place.x.clamp(-edge, edge), place.z.clamp(-edge, edge));
        let lowest = ground(x, z) + 0.6;
        camera.translation = Vec3::new(x, place.y.clamp(lowest, lowest.max(20.0)), z);
    }
}

fn main() {
    let mut app = App::new();
    app.add_plugin(real_paths::plugin);
    app.add_systems(Stage::Startup, (setup, place_props).chain());
    real_animation::plugin(&mut app);
    app.add_systems(
        Stage::Update,
        (
            (follow_routes, face_ahead).chain(),
            next_quality,
            next_look,
            next_style,
            next_sky,
        ),
    );

    #[cfg(not(target_arch = "wasm32"))]
    {
        let arguments: Vec<String> = std::env::args().collect();
        if arguments.get(1).map(String::as_str) == Some("--shot") {
            let folder = arguments.get(2).expect("--shot needs a folder");
            // A size such as 2000x1000 may follow; the usual one is 1280x720.
            let size = arguments.get(3).and_then(|text| {
                let (width, height) = text.split_once('x')?;
                Some((width.parse().ok()?, height.parse().ok()?))
            });
            // And after the size, the name of a single view.
            let only = arguments.get(4).map(String::as_str);
            save_pictures(app, folder, size.unwrap_or((1280, 720)), only);
            return;
        }
        if arguments.get(1).map(String::as_str) == Some("--time") {
            time_views(app);
            return;
        }
        if arguments.get(1).map(String::as_str) == Some("--clip") {
            let folder = arguments.get(2).expect("--clip needs a folder");
            // Names after the folder pick single clips.
            save_clips(app, folder, &arguments[3..]);
            return;
        }
    }
    app.insert_resource(WindowConfig {
        title: "A Real Engine: water, snow and ice, grass".into(),
        ..Default::default()
    });
    real_audio::plugin(&mut app);
    app.add_systems(Stage::Startup, play_music);
    app.add_systems(Stage::Update, (fly, switch_music));
    app.run().expect("the window closed with an error");
}

/// How loud the music is.
const MUSIC: f32 = 0.6;

fn play_music(
    mut sounds: ResMut<Assets<Sound>>,
    mut audio: ResMut<Audio>,
    mut settings: ResMut<AudioSettings>,
) {
    let music = Sound::streamed(&include_bytes!("landscape/music.ogg")[..]);
    audio.play_music(sounds.add(music.expect("the music is complete")), 3.0);
    settings.music = MUSIC;
}

fn switch_music(input: Res<Input>, mut settings: ResMut<AudioSettings>) {
    if input.key_pressed(KeyCode::KeyM) {
        settings.music = MUSIC - settings.music;
    }
}

/// Pictures a second in a clip, and the size of each.
#[cfg(not(target_arch = "wasm32"))]
const CLIP_RATE: u32 = 30;
#[cfg(not(target_arch = "wasm32"))]
const CLIP_SIZE: (u32, u32) = (1920, 1080);

#[cfg(not(target_arch = "wasm32"))]
const WIDE_CLIP_SIZE: (u32, u32) = (1920, 720);
#[cfg(not(target_arch = "wasm32"))]
const CLIP_SKIES: [SkyPreset; 5] = [
    SkyPreset::Fair,
    SkyPreset::GoldenHour,
    SkyPreset::Sunset,
    SkyPreset::Night,
    SkyPreset::Aurora,
];

/// A short film: its name, its length in seconds, and where the camera is and
/// what it looks at for a time from 0 to 1.
#[cfg(not(target_arch = "wasm32"))]
type Clip = (&'static str, f32, fn(f32) -> (Vec3, Vec3));

/// Slow at both ends, so the camera starts and stops softly.
#[cfg(not(target_arch = "wasm32"))]
fn ease(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

#[cfg(not(target_arch = "wasm32"))]
const CLIPS: [Clip; 7] = [
    // Around the lake, over the meadow.
    ("landscape", 8.0, |t| {
        let angle = 2.55 - ease(t) * 0.8;
        let eye = Vec3::new(
            LAKE.x + angle.cos() * 12.5,
            4.8 - t * 0.9,
            LAKE.y + angle.sin() * 12.5,
        );
        (eye, Vec3::new(1.5, 0.4, 3.0))
    }),
    // The walker pushes through the grass.
    ("grass", 6.0, |t| {
        (
            Vec3::new(-13.5 + (t - 0.5) * 1.4, 3.0, 14.4),
            Vec3::new(-13.5, 0.9, 9.8),
        )
    }),
    // Four things leave four kinds of trail.
    ("trails", 7.0, |t| {
        (
            Vec3::new(11.8 - ease(t) * 2.0, 5.4, 12.6),
            Vec3::new(14.0, 1.6, 5.0),
        )
    }),
    // From the shore down below the surface. It nearly stops while the water
    // line goes up the picture, so there is time to see both sides of it.
    // Below, `save_clips` turns the camera to the ball that swims above.
    ("under_water", 14.0, |t| {
        let part = |from: f32, to: f32| ease(((t - from) / (to - from)).clamp(0.0, 1.0));
        let slowly = ((t - 0.28) / 0.34).clamp(0.0, 1.0);
        let height = 1.5 - 1.42 * part(0.0, 0.34) - 0.16 * slowly - 0.8 * part(0.56, 0.9);
        let eye = Vec3::new(2.4 - t * 0.9, height, 10.4 - t);
        let look = -0.4 + 0.4 * part(0.05, 0.34);
        (eye, Vec3::new(-0.8, look, 5.2))
    }),
    // Around the polished floor.
    ("mirror", 7.0, |t| {
        let angle = 1.15 + ease(t) * 1.1;
        let eye = Vec3::new(
            FLOOR.x + angle.cos() * 8.0,
            3.1,
            FLOOR.y + angle.sin() * 8.0,
        );
        (eye, Vec3::new(FLOOR.x, 1.3, FLOOR.y))
    }),
    // One view in every look; the looks change in `save_clips`.
    ("looks", 9.0, |_| {
        (Vec3::new(-7.0, 4.2, 17.0), Vec3::new(1.5, 0.6, 0.0))
    }),
    // One slow turn under several skies, which change in `save_clips`.
    ("skies", 10.0, |t| {
        let eye = Vec3::new(-14.0 + t * 2.0, 4.6, 15.0);
        (eye, Vec3::new(-1.0 + t * 2.0, 5.2, 0.0))
    }),
];

/// Everything at its best, for pictures and clips.
#[cfg(not(target_arch = "wasm32"))]
fn best_quality(app: &mut App) {
    app.world.resource_mut::<Quality>().level = QualityLevel::Ultra;
    let mut environment = app.world.resource_mut::<Environment>();
    environment.shadow_resolution = 8192;
    environment.look.bloom = environment.look.bloom.max(0.3);
}

/// Saves every picture of every clip as `<folder>/<clip>/0001.png` and so on.
/// A tool such as ffmpeg turns them into films.
#[cfg(not(target_arch = "wasm32"))]
fn save_clips(mut app: App, folder: &str, only: &[String]) {
    let mut renderer = pollster::block_on(real_engine::render::Renderer::headless(false))
        .expect("no graphics card available");
    app.tick(0.0);
    best_quality(&mut app);
    app.world.resource_mut::<Environment>().look = Look::preset(LookPreset::Natural);
    let step = 1.0 / CLIP_RATE as f32;
    // Long enough for the trails to show what they are.
    for _ in 0..360 {
        app.tick(0.05);
    }
    for (name, seconds, path) in CLIPS {
        if !only.is_empty() && !only.iter().any(|wanted| wanted == name) {
            continue;
        }
        let into = format!("{folder}/{name}");
        std::fs::create_dir_all(&into).expect("could not make the folder for a clip");
        let count = (seconds * CLIP_RATE as f32) as u32;
        for frame in 0..count {
            let t = frame as f32 / (count - 1).max(1) as f32;
            if name == "looks" {
                let looks = LookPreset::ALL;
                let look = looks[((t * looks.len() as f32) as usize).min(looks.len() - 1)];
                app.world.resource_mut::<Environment>().look = Look::preset(look);
            }
            if name == "skies" {
                let at = ((t * CLIP_SKIES.len() as f32) as usize).min(CLIP_SKIES.len() - 1);
                CLIP_SKIES[at].apply(&mut app.world);
            }
            let (width, height) = match name {
                "skies" => WIDE_CLIP_SIZE,
                _ => CLIP_SIZE,
            };
            let (mut eye, mut target) = path(t);
            if name == "under_water" {
                // The camera rides the waves, so that they do not slap over it.
                let time = app.world.resource::<Time>().elapsed as f32 + step;
                let near = 1.0 - ease(((eye.y.abs() - 0.1) / 0.5).clamp(0.0, 1.0));
                eye.y += Material::water().wave_height(Vec2::new(eye.x, eye.z), time) * near;
                let mut balls = app.world.query::<(&Route, &Transform)>();
                let ball = balls.iter(&app.world).find(|(route, _)| route.swims);
                let turn = ease(((t - 0.1) / 0.75).clamp(0.0, 1.0));
                target = target.lerp(ball.expect("a ball swims").1.translation, turn);
            }
            let mut cameras = app.world.query_filtered::<&mut Transform, With<Camera>>();
            for mut transform in cameras.iter_mut(&mut app.world) {
                *transform = Transform::from_translation(eye).looking_at(target, Vec3::Y);
            }
            app.tick(step);
            let picture = renderer
                .capture(&mut app.world, width, height)
                .expect("could not read the picture back");
            image::save_buffer(
                format!("{into}/{:04}.png", frame + 1),
                &picture.rgba,
                picture.width,
                picture.height,
                image::ColorType::Rgba8,
            )
            .expect("could not save a picture");
        }
        println!("saved {count} pictures to {into}");
        app.world.resource_mut::<Environment>().look = Look::preset(LookPreset::Natural);
        best_quality(&mut app);
    }
}

/// Every ready-made sky, once towards the sun and once away from it.
#[cfg(not(target_arch = "wasm32"))]
fn save_skies(
    app: &mut App,
    renderer: &mut real_engine::render::Renderer,
    folder: &str,
    (width, height): (u32, u32),
) {
    for sky in SkyPreset::ALL {
        sky.apply(&mut app.world);
        for (side, eye, target) in [
            ("", Vec3::new(-14.0, 5.0, 15.0), Vec3::new(0.0, 5.6, 0.0)),
            ("_sun", Vec3::new(2.0, 2.2, -13.0), Vec3::ZERO),
        ] {
            let mut target = target;
            if !side.is_empty() {
                let mut suns = app.world.query::<(&DirectionalLight, &Transform)>();
                let (_, sun) = suns.single(&app.world).expect("there is one sun");
                let to_sun = sun.rotation * Vec3::Z;
                target = eye + Vec3::new(to_sun.x, 0.3 + to_sun.y * 0.45, to_sun.z);
            }
            let mut cameras = app.world.query_filtered::<&mut Transform, With<Camera>>();
            for mut transform in cameras.iter_mut(&mut app.world) {
                *transform = Transform::from_translation(eye).looking_at(target, Vec3::Y);
            }
            app.tick(0.02);
            let picture = renderer
                .capture(&mut app.world, width, height)
                .expect("could not read the picture back");
            let name = sky.name().to_lowercase().replace(' ', "_");
            image::save_buffer(
                format!("{folder}/{name}{side}.png"),
                &picture.rgba,
                width,
                height,
                image::ColorType::Rgba8,
            )
            .expect("could not save a picture");
        }
    }
}

/// For behind the text at the top of the website: a name, the sky, where the
/// camera is and what it looks at. What matters stands at the right.
#[cfg(not(target_arch = "wasm32"))]
const HEROES: [(&str, SkyPreset, Vec3, Vec3); 2] = [
    (
        "sunset",
        SkyPreset::Sunset,
        Vec3::new(-12.4, 2.3, 13.2),
        Vec3::new(-11.7, 2.9, 0.0),
    ),
    (
        "aurora",
        SkyPreset::Aurora,
        Vec3::new(-10.0, 3.2, 16.0),
        Vec3::new(-5.6, 5.6, 0.0),
    ),
];

#[cfg(not(target_arch = "wasm32"))]
fn save_heroes(
    app: &mut App,
    renderer: &mut real_engine::render::Renderer,
    folder: &str,
    (width, height): (u32, u32),
) {
    // Nobody walks through these pictures.
    let mut walkers = app.world.query::<(&mut Route, &Presence)>();
    for (mut route, _) in walkers.iter_mut(&mut app.world) {
        if !route.swims {
            route.center = Vec2::new(-8.0, 24.0);
            route.reach = Vec2::ZERO;
        }
    }
    for _ in 0..60 {
        app.tick(0.05);
    }
    for (name, sky, eye, target) in HEROES {
        sky.apply(&mut app.world);
        let mut cameras = app.world.query_filtered::<&mut Transform, With<Camera>>();
        for mut transform in cameras.iter_mut(&mut app.world) {
            *transform = Transform::from_translation(eye).looking_at(target, Vec3::Y);
        }
        app.tick(0.02);
        let picture = renderer
            .capture(&mut app.world, width, height)
            .expect("could not read the picture back");
        image::save_buffer(
            format!("{folder}/{name}.png"),
            &picture.rgba,
            width,
            height,
            image::ColorType::Rgba8,
        )
        .expect("could not save a picture");
    }
}

/// What a few views cost on every quality level.
#[cfg(not(target_arch = "wasm32"))]
fn time_views(mut app: App) {
    const SIZE: (u32, u32) = (1920, 1080);
    let mut renderer = pollster::block_on(real_engine::render::Renderer::headless(false))
        .expect("no graphics card available");
    app.tick(0.0);
    println!(
        "{:<8} {:<10} {:>8} {:>12} {:>7}",
        "", "", "ms", "triangles", "draws"
    );
    for level in QualityLevel::ALL {
        app.world.resource_mut::<Quality>().level = level;
        for (name, eye, target) in ["bending", "overview", "edges", "path"]
            .into_iter()
            .filter_map(|wanted| VIEWS.into_iter().find(|view| view.0 == wanted))
        {
            let mut cameras = app.world.query_filtered::<&mut Transform, With<Camera>>();
            for mut transform in cameras.iter_mut(&mut app.world) {
                *transform = Transform::from_translation(eye).looking_at(target, Vec3::Y);
            }
            app.tick(0.0);
            // The best of a few rounds, because other programs run too.
            let times = (0..4).map(|_| renderer.time_frames(&mut app.world, SIZE, 30));
            let time = times.fold(f32::MAX, f32::min);
            let stats = *app.world.resource::<FrameStats>();
            println!(
                "{:<8} {name:<10} {time:>8.2} {:>12} {:>7}",
                level.name(),
                stats.triangles,
                stats.draws
            );
        }
    }
    // What mirror images cost: none, of the screen, and of the surroundings.
    let views = ["mirror", "water", "overview"].map(|name| VIEWS.into_iter().find(|v| v.0 == name));
    for detail in [Detail::Off, Detail::Medium, Detail::High, Detail::Ultra] {
        let mut quality = app.world.resource_mut::<Quality>();
        quality.level = QualityLevel::High;
        quality.set_part(QualityPart::Reflections, Some(detail));
        for (name, eye, target) in views.into_iter().flatten() {
            let mut cameras = app.world.query_filtered::<&mut Transform, With<Camera>>();
            for mut transform in cameras.iter_mut(&mut app.world) {
                *transform = Transform::from_translation(eye).looking_at(target, Vec3::Y);
            }
            app.tick(0.0);
            let times = (0..4).map(|_| renderer.time_frames(&mut app.world, SIZE, 30));
            let time = times.fold(f32::MAX, f32::min);
            println!("reflections {:<8} {name:<10} {time:>8.2}", detail.name());
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn save_pictures(mut app: App, folder: &str, (width, height): (u32, u32), only: Option<&str>) {
    let mut renderer = pollster::block_on(real_engine::render::Renderer::headless(false))
        .expect("no graphics card available");
    // Long enough for the trails to show what they are.
    app.tick(0.0);
    best_quality(&mut app);
    for _ in 0..360 {
        app.tick(0.05);
    }
    std::fs::create_dir_all(folder).expect("could not make the folder for the pictures");
    // The picture at the top of the website, with nothing but trees and
    // meadow at its left, where the text stands.
    let website = (
        "website",
        Vec3::new(-14.0, 3.9, 14.6),
        Vec3::new(-10.8, 0.8, 0.0),
    );
    if only == Some("skies") {
        save_skies(&mut app, &mut renderer, folder, (width, height));
        return;
    }
    if only == Some("hero") {
        save_heroes(&mut app, &mut renderer, folder, (width, height));
        return;
    }
    let views = VIEWS.into_iter().chain([website]);
    for (name, eye, target) in views.filter(|view| only.is_none_or(|only| only == view.0)) {
        if name == website.0 {
            // Nobody walks through this picture.
            let mut walkers = app.world.query::<(&mut Route, &Presence)>();
            for (mut route, _) in walkers.iter_mut(&mut app.world) {
                if !route.swims {
                    route.center = Vec2::new(-8.0, 24.0);
                    route.reach = Vec2::ZERO;
                }
            }
        }
        for _ in 0..20 {
            app.tick(0.05);
        }
        let mut cameras = app.world.query_filtered::<&mut Transform, With<Camera>>();
        for mut transform in cameras.iter_mut(&mut app.world) {
            *transform = Transform::from_translation(eye).looking_at(target, Vec3::Y);
        }
        // The same moment in both styles.
        for style in ArtStyle::ALL {
            *app.world.resource_mut::<ArtStyle>() = style;
            app.tick(0.0);
            let picture = renderer
                .capture(&mut app.world, width, height)
                .expect("could not read the picture back");
            let low = if style == ArtStyle::LowPoly {
                "_low_poly"
            } else {
                ""
            };
            let path = format!("{folder}/{name}{low}.png");
            image::save_buffer(
                &path,
                &picture.rgba,
                picture.width,
                picture.height,
                image::ColorType::Rgba8,
            )
            .expect("could not save the picture");
            println!("saved {path}");
        }
    }
    if only.is_some() {
        return;
    }
    *app.world.resource_mut::<ArtStyle>() = ArtStyle::Stylized;

    // With the camera half in the water, at three heights around the surface.
    for (name, level, up) in [
        ("waterline_above", 0.22, -0.05),
        ("waterline", 0.02, -0.05),
        ("waterline_below", -0.16, -0.05),
        // Looking down at the ground, away from the sun, and up to it.
        ("waterline_down", 0.03, -2.2),
        ("under_water_down", -0.5, -4.0),
        ("under_water_up", -0.9, 3.0),
    ] {
        let eye = Vec3::new(1.6, level, 9.4);
        let mut cameras = app.world.query_filtered::<&mut Transform, With<Camera>>();
        for mut transform in cameras.iter_mut(&mut app.world) {
            *transform = Transform::from_translation(eye)
                .looking_at(Vec3::new(-0.8, level + up, 5.2), Vec3::Y);
        }
        app.tick(0.0);
        let picture = renderer
            .capture(&mut app.world, width, height)
            .expect("could not read the picture back");
        let path = format!("{folder}/{name}.png");
        image::save_buffer(
            &path,
            &picture.rgba,
            picture.width,
            picture.height,
            image::ColorType::Rgba8,
        )
        .expect("could not save the picture");
        println!("saved {path}");
    }

    // The same view on every quality level.
    for level in QualityLevel::ALL {
        app.world.resource_mut::<Quality>().level = level;
        let (_, eye, target) = VIEWS[6];
        let mut cameras = app.world.query_filtered::<&mut Transform, With<Camera>>();
        for mut transform in cameras.iter_mut(&mut app.world) {
            *transform = Transform::from_translation(eye).looking_at(target, Vec3::Y);
        }
        app.tick(0.0);
        let picture = renderer
            .capture(&mut app.world, width, height)
            .expect("could not read the picture back");
        let path = format!("{folder}/quality_{level:?}.png").to_lowercase();
        image::save_buffer(
            &path,
            &picture.rgba,
            picture.width,
            picture.height,
            image::ColorType::Rgba8,
        )
        .expect("could not save the picture");
        println!("saved {path}");
    }
    best_quality(&mut app);

    // The same view in every look.
    let (_, eye, target) = VIEWS[6];
    let mut cameras = app.world.query_filtered::<&mut Transform, With<Camera>>();
    for mut transform in cameras.iter_mut(&mut app.world) {
        *transform = Transform::from_translation(eye).looking_at(target, Vec3::Y);
    }
    for preset in LookPreset::ALL {
        app.world.resource_mut::<Environment>().look = Look::preset(preset);
        app.tick(0.0);
        let picture = renderer
            .capture(&mut app.world, width, height)
            .expect("could not read the picture back");
        let path = format!("{folder}/look_{preset:?}.png").to_lowercase();
        image::save_buffer(
            &path,
            &picture.rgba,
            picture.width,
            picture.height,
            image::ColorType::Rgba8,
        )
        .expect("could not save the picture");
        println!("saved {path}");
    }
}
