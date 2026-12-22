//! Shows the water, snow and ice, and stylized grass shaders: grass that takes
//! its color from the ground and bends around a walker, trails in the snow,
//! foam along the shore, and the view from below the water.
//!
//! `cargo run --example shaders` opens a window: WASD, Q/E and right mouse
//! button to fly, and the number keys jump to places worth seeing. L swaps
//! the trees and barrels for their low-poly versions, and P goes through the
//! looks. `-- --shot <folder>` saves pictures instead.

use real_engine::model::Model;
use real_engine::prelude::*;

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
/// The middle and width of the polished floor.
const FLOOR: Vec2 = Vec2::new(-17.5, 15.5);
const FLOOR_WIDTH: f32 = 7.0;
/// Where the snow keeps trails.
const SNOW_FIELD: Vec2 = Vec2::new(14.0, 5.0);

/// How much a place belongs to the trodden path through the meadow, 0 to 1.
fn path(x: f32, z: f32) -> f32 {
    let middle = 12.0 + (x * 0.22).sin() * 2.2 + (x * 0.07).cos() * 1.5;
    (1.0 - ((z - middle).abs() - 0.5) / 0.9).clamp(0.0, 1.0)
}

/// How much a place belongs to a patch of dry, yellow meadow, 0 to 1.
fn dry(x: f32, z: f32) -> f32 {
    let patches =
        (x * 0.19 + 1.0).sin() * (z * 0.23 - 0.5).cos() + (x * 0.07 - z * 0.11).sin() * 0.6;
    ((patches - 0.25) * 2.5).clamp(0.0, 1.0)
}

/// The ground seen from above: soil, dry patches and a path. The terrain shows
/// it, and the grass takes its colors from it.
fn ground_picture() -> Image {
    const SIZE: u32 = 256;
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
const VIEWS: [(&str, Vec3, Vec3); 10] = [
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
        Vec3::new(-11.5, 2.6, 21.0),
        Vec3::new(-17.5, 1.0, 15.5),
    ),
];

/// A model in two versions: as it was made, and with few triangles. The L key
/// swaps all of them, which shows what an object replacer does.
#[derive(Component)]
struct Variants {
    full: Shape,
    low_poly: Shape,
    /// How large and where, without the shape's own offset.
    place: Transform,
}

/// What `F` and `L` show.
#[derive(Resource, Default)]
struct ShowLowPoly(bool);

/// The mesh and material of a model, and what it takes to stand it on the
/// ground with a height of one.
#[derive(Clone, Copy)]
struct Shape {
    mesh: Handle<Mesh>,
    material: Handle<Material>,
    /// Lowest point and height of the mesh.
    base: f32,
    height: f32,
}

impl Shape {
    /// Reads a model that is one piece, as generated models are.
    fn read(
        bytes: &[u8],
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<Material>,
        images: &mut Assets<Image>,
    ) -> Self {
        let model = Model::from_bytes(bytes).expect("a model of the example is damaged");
        let node = model.nodes.iter().find(|node| node.mesh.is_some());
        let node = node.expect("a model of the example has no mesh");
        let mesh = model.meshes[node.mesh.unwrap_or_default()].1.clone();
        let heights = mesh.vertices.iter().map(|vertex| vertex.position[1]);
        let (base, top) = heights.fold((f32::MAX, f32::MIN), |(low, high), y| {
            (low.min(y), high.max(y))
        });
        let mut material = Material::lit(Vec4::ONE);
        if let Some(found) = node.material.map(|index| &model.materials[index].1) {
            material = found.material.clone();
            material.texture = found
                .texture
                .map(|index| images.add(model.images[index].1.clone()));
        }
        // Painted wood and leaves are not shiny, whatever the file says.
        material.params.x = 0.0;
        material.params.y = material.params.y.max(0.75);
        Self {
            mesh: meshes.add(mesh),
            material: materials.add(material),
            base,
            height: (top - base).max(0.001),
        }
    }

    /// Where it has to be to stand at `place` with the height of its scale.
    fn transform(&self, place: Transform) -> Transform {
        let scale = place.scale / self.height;
        Transform {
            translation: place.translation - Vec3::Y * self.base * scale.y,
            scale,
            ..place
        }
    }
}

/// The models of the example. Browsers only get the low-poly ones, which are
/// a fiftieth of the size.
fn model_files() -> [(&'static [u8], &'static [u8]); 2] {
    macro_rules! pair {
        ($name:literal) => {{
            let low: &[u8] = include_bytes!(concat!("landscape/", $name, "_low.glb"));
            #[cfg(not(target_arch = "wasm32"))]
            let full: &[u8] = include_bytes!(concat!("landscape/", $name, ".glb"));
            #[cfg(target_arch = "wasm32")]
            let full = low;
            (full, low)
        }};
    }
    [pair!("pine"), pair!("barrel")]
}

/// (model, x, z, height, turn)
const PROPS: [(usize, f32, f32, f32, f32); 12] = [
    (0, -21.0, 3.0, 5.2, 0.3),
    (0, -17.5, -1.5, 4.4, 1.9),
    (0, -24.0, 8.5, 6.0, 4.0),
    (0, -13.0, -5.0, 4.8, 2.6),
    (0, -6.5, -4.5, 5.5, 5.1),
    (0, -25.0, -3.0, 5.0, 0.9),
    (0, -3.5, 19.0, 4.6, 3.3),
    (0, -9.0, 21.5, 5.4, 1.2),
    (0, 4.0, 20.0, 4.2, 5.7),
    (1, -9.0, 7.6, 1.1, 0.4),
    (1, -8.7, 6.3, 1.1, 2.2),
    (1, -12.3, 5.4, 1.1, 4.4),
];

fn place_props(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
    mut images: ResMut<Assets<Image>>,
) {
    let shapes = model_files().map(|(full, low_poly)| {
        let mut read = |bytes| Shape::read(bytes, &mut meshes, &mut materials, &mut images);
        (read(full), read(low_poly))
    });
    for (model, x, z, height, turn) in PROPS {
        let (full, low_poly) = shapes[model];
        // A little into the ground, so nothing floats on a slope.
        let place = Transform::from_xyz(x, ground(x, z) - height * 0.04, z)
            .with_rotation(Quat::from_rotation_y(turn))
            .with_scale(Vec3::splat(height));
        commands.spawn((
            MeshRenderer {
                mesh: full.mesh,
                material: full.material,
            },
            full.transform(place),
            Variants {
                full,
                low_poly,
                place,
            },
        ));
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

/// L swaps every model for its low-poly version, and back.
fn swap_variants(
    input: Res<Input>,
    mut show: ResMut<ShowLowPoly>,
    mut props: Query<(&Variants, &mut MeshRenderer, &mut Transform)>,
) {
    if !input.key_pressed(KeyCode::KeyL) {
        return;
    }
    show.0 = !show.0;
    for (variants, mut renderer, mut transform) in &mut props {
        let shape = if show.0 {
            variants.low_poly
        } else {
            variants.full
        };
        renderer.mesh = shape.mesh;
        renderer.material = shape.material;
        *transform = shape.transform(variants.place);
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
    /// Stays at this height instead of following the ground.
    swims: bool,
}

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
            y = 0.0;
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
) {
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
        mesh: meshes.add(Mesh::terrain(GROUND, 200, ground)),
        material: soil,
    });
    commands.spawn(MeshRenderer {
        mesh: meshes.add(Mesh::terrain(GROUND, 240, |x, z| {
            ground(x, z) + snowy(x, z).clamp(-0.3, 0.18)
        })),
        material: snow,
    });
    commands.spawn((
        MeshRenderer {
            mesh: meshes.add(Mesh::plane(24.0, 160)),
            material: water,
        },
        Transform::from_xyz(LAKE.x, 0.0, LAKE.y),
    ));
    commands.spawn(MeshRenderer {
        mesh: meshes.add(Mesh::grass(44.0, 90_000, 0.55, |x, z| {
            let y = ground(x, z);
            let paved = (x - FLOOR.x).abs().max((z - FLOOR.y).abs()) < FLOOR_WIDTH * 0.5 + 0.3;
            (y > 0.35 && snowy(x, z) < -0.1 && path(x, z) < 0.6 && !paved).then_some(y)
        })),
        material: grass,
    });

    // Ice boulders.
    let boulder = meshes.add(Mesh::sphere(1.0));
    let block = meshes.add(Mesh::cuboid(Vec3::ONE));
    for (mesh, x, z, scale, turn) in [
        (boulder, 7.5, 3.0, Vec3::new(1.3, 1.1, 1.2), 0.0),
        (boulder, 10.5, 0.5, Vec3::new(1.0, 1.6, 0.9), 0.6),
        (block, 8.6, -1.6, Vec3::new(1.1, 3.4, 1.0), 0.5),
        (block, 7.2, -2.6, Vec3::new(0.8, 2.2, 0.9), 1.1),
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

    // Crates in the meadow and stones in the lake, which darken the corners
    // between them and show the light that waves throw on the lake bed.
    let wood = materials.add(Material::lit(srgb(0.62, 0.44, 0.26)).metallic_roughness(0.0, 0.8));
    let stone = materials.add(Material::lit(srgb(0.52, 0.52, 0.55)).metallic_roughness(0.0, 0.9));
    for (x, z, up, turn) in [
        (-11.2, 6.2, 0.0, 0.2),
        (-10.1, 6.5, 0.0, -0.3),
        (-10.7, 6.3, 1.0, 0.6),
        (-9.9, 5.3, 0.0, 1.0),
    ] {
        commands.spawn((
            MeshRenderer {
                mesh: block,
                material: wood,
            },
            Transform::from_xyz(x, ground(x, z) + 0.45 + up, z)
                .with_rotation(Quat::from_rotation_y(turn)),
        ));
    }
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
        Transform::from_xyz(floor_x, floor_y, floor_z).with_scale(Vec3::new(
            FLOOR_WIDTH,
            0.6,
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
    let body = meshes.add(Mesh::capsule(0.35, 1.5));
    let ball = meshes.add(Mesh::sphere(0.35));
    commands.spawn((
        MeshRenderer {
            mesh: body,
            material: red,
        },
        Presence { radius: 1.3 },
        Route {
            center: Vec2::new(-13.5, 10.0),
            reach: Vec2::new(2.2, 1.2),
            speed: 0.07,
            start: 0.0,
            lift: 0.75,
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
    if window.cursor_locked {
        let (yaw, pitch, _) = camera.rotation.to_euler(EulerRot::YXZ);
        let pitch = (pitch - input.mouse_delta.y * 0.002).clamp(-1.5, 1.5);
        camera.rotation =
            Quat::from_euler(EulerRot::YXZ, yaw - input.mouse_delta.x * 0.002, pitch, 0.0);
    }
    let movement = camera.forward() * input.key_axis(KeyCode::KeyS, KeyCode::KeyW)
        + camera.right() * input.key_axis(KeyCode::KeyA, KeyCode::KeyD)
        + Vec3::Y * input.key_axis(KeyCode::KeyQ, KeyCode::KeyE);
    camera.translation += movement.normalize_or_zero() * 8.0 * time.delta;
}

fn main() {
    let mut app = App::new();
    app.insert_resource(ShowLowPoly::default());
    app.add_systems(Stage::Startup, (setup, place_props));
    app.add_systems(Stage::Update, (follow_routes, swap_variants, next_look));

    #[cfg(not(target_arch = "wasm32"))]
    {
        let arguments: Vec<String> = std::env::args().collect();
        if arguments.get(1).map(String::as_str) == Some("--shot") {
            let folder = arguments.get(2).expect("--shot needs a folder");
            save_pictures(app, folder);
            return;
        }
    }
    app.insert_resource(WindowConfig {
        title: "A Real Engine: water, snow and ice, grass".into(),
        ..Default::default()
    });
    app.add_systems(Stage::Update, fly);
    app.run().expect("the window closed with an error");
}

#[cfg(not(target_arch = "wasm32"))]
fn save_pictures(mut app: App, folder: &str) {
    let mut renderer = pollster::block_on(real_engine::render::Renderer::headless(false))
        .expect("no graphics card available");
    // Long enough for the trails to show what they are.
    for _ in 0..360 {
        app.tick(0.05);
    }
    std::fs::create_dir_all(folder).expect("could not make the folder for the pictures");
    for (name, eye, target) in VIEWS {
        for _ in 0..20 {
            app.tick(0.05);
        }
        let mut cameras = app.world.query_filtered::<&mut Transform, With<Camera>>();
        for mut transform in cameras.iter_mut(&mut app.world) {
            *transform = Transform::from_translation(eye).looking_at(target, Vec3::Y);
        }
        app.tick(0.0);
        let picture = renderer
            .capture(&mut app.world, 1280, 720)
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
            .capture(&mut app.world, 1280, 720)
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
