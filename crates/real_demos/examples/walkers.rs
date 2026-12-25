//! A hundred figures find their way through a yard with walls, a bridge and a
//! door that opens and closes: `cargo run -p real_demos --example walkers`.
//! With `--measure`, it says how long the steps of the game take instead, and
//! `--shot <folder>` makes pictures.

use real_demos::launch;
use real_engine::prelude::*;
use real_engine::render::{Look as PictureLook, LookPreset};
use real_nav::{Goal, NavAgent, NavState};
use real_physics::{BodyKind, CharacterController, Collider, ColliderShape, RigidBody};

const HALF: usize = 50;
/// Where both sides gather, from the middle of the yard.
const GATHERS: f32 = 13.0;
/// How long the door stays as it is, in seconds.
const DOOR: f32 = 6.0;
const DOOR_WIDE: f32 = 4.0;

#[derive(Component)]
struct Walker {
    /// Its place on the left side and on the right side.
    places: [Vec3; 2],
}

#[derive(Component)]
struct Door;

/// Which side the figures go to, and since when.
#[derive(Resource)]
struct Round {
    swapped: bool,
    since: f32,
}

/// What kind of body the figures have.
#[derive(Resource, Clone, Copy, PartialEq, Debug)]
#[cfg_attr(target_arch = "wasm32", expect(dead_code))]
enum Bodies {
    None,
    Kinematic,
    Characters,
}

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::args().nth(1).as_deref() == Some("--measure") {
        return measure();
    }
    let pictures = [(0.5, "start"), (4.0, "meet"), (9.0, "door"), (16.0, "over")];
    let mut pictures = pictures.to_vec();
    if std::env::args().nth(5).as_deref() == Some("film") {
        // For the clip in the guide.
        let picture = |number: i32| {
            let name: &str = format!("{number:04}").leak();
            (0.5 + number as f32 / 30.0, name)
        };
        pictures = (0..390).map(picture).collect();
    }
    launch("A Real Engine: walkers", game, |_, _| {}, &pictures);
}

/// The longest and the usual step for every kind of body, with everything that
/// belongs to a game but drawing.
#[cfg(not(target_arch = "wasm32"))]
fn measure() {
    for bodies in [Bodies::None, Bodies::Kinematic, Bodies::Characters] {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.insert_resource(bodies);
        game(&mut app);
        let mut times = Vec::new();
        let mut furthest = 0;
        for _ in 0..60 * 25 {
            let start = std::time::Instant::now();
            app.tick(1.0 / 60.0);
            times.push(start.elapsed().as_secs_f32() * 1000.0);
            // The workers get the rest of the frame, as in a real game.
            std::thread::sleep(std::time::Duration::from_millis(1));
            let mut all = app.world.query::<&NavState>();
            let there = all.iter(&app.world).filter(|state| state.has_arrived());
            furthest = furthest.max(there.count());
        }
        // The first second loads everything.
        let mut times = times.split_off(60);
        times.sort_by(f32::total_cmp);
        let at = |part: f32| times[((times.len() - 1) as f32 * part) as usize];
        println!(
            "{bodies:?}: usually {:.2} ms, 99 of 100 below {:.2} ms, longest {:.2} ms; \
             {furthest} of {} arrived at once",
            at(0.5),
            at(0.99),
            at(1.0),
            HALF * 2
        );
    }
}

fn game(app: &mut App) {
    app.add_plugin(real_runtime::plugin);
    app.world.insert_resource(Round {
        swapped: false,
        since: 0.0,
    });
    if !app.world.contains_resource::<Bodies>() {
        app.world.insert_resource(Bodies::Kinematic);
    }
    app.add_systems(Stage::Startup, build);
    app.add_systems(Stage::Update, (send, open, see));
}

/// Boxes and balls of one color each.
struct Builder<'w, 's, 'a> {
    commands: &'a mut Commands<'w, 's>,
    meshes: &'a Assets<Mesh>,
    materials: &'a mut Assets<Material>,
}

impl Builder<'_, '_, '_> {
    fn paint(&mut self, color: Vec4) -> Handle<Material> {
        let material = Material::lit(color).metallic_roughness(0.0, 0.7);
        self.materials.add(material)
    }

    fn block(&mut self, material: Handle<Material>, place: Transform) -> Entity {
        let mesh = self.meshes.find("cube").expect("built in");
        let look = MeshRenderer { mesh, material };
        self.commands.spawn((look, place, Collider::default())).id()
    }

    fn walker(
        &mut self,
        material: Handle<Material>,
        skin: Handle<Material>,
        bodies: Bodies,
        places: [Vec3; 2],
    ) {
        let up = Vec3::Y * 0.75;
        let agent = NavAgent {
            speed: 3.4,
            radius: 0.32,
            height: 1.5,
            stop_distance: 0.15,
            ..Default::default()
        };
        let walker = (
            Transform::from_translation(places[0] + up),
            agent,
            Walker { places },
        );
        let walker = self.commands.spawn(walker).id();
        let mut walker = self.commands.entity(walker);
        let collider = Collider {
            shape: ColliderShape::Capsule {
                radius: 0.3,
                height: 1.5,
            },
            ..Default::default()
        };
        match bodies {
            Bodies::None => {}
            Bodies::Kinematic => {
                walker.insert((
                    collider,
                    RigidBody {
                        kind: BodyKind::Kinematic,
                        ..Default::default()
                    },
                ));
            }
            Bodies::Characters => {
                walker.insert((collider, CharacterController::default()));
            }
        }
        let mesh = |name| self.meshes.find(name).expect("built in");
        walker.with_children(|parts| {
            for (mesh, material, at, size) in [
                (
                    mesh("capsule"),
                    material,
                    [0.0, -0.2, 0.0],
                    [0.56, 0.55, 0.42],
                ),
                (mesh("sphere"), skin, [0.0, 0.52, 0.0], [0.42, 0.42, 0.42]),
                (mesh("cube"), material, [0.0, 0.62, -0.1], [0.44, 0.1, 0.5]),
            ] {
                let place = Transform::from_translation(at.into()).with_scale(size.into());
                parts.spawn((MeshRenderer { mesh, material }, place));
            }
        });
    }
}

fn build(
    mut commands: Commands,
    meshes: Res<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
    bodies: Res<Bodies>,
) {
    let mut build = Builder {
        commands: &mut commands,
        meshes: &meshes,
        materials: &mut materials,
    };
    let floor = build.paint(srgb(0.50, 0.60, 0.42));
    let wall = build.paint(srgb(0.82, 0.76, 0.66));
    let wood = build.paint(srgb(0.60, 0.42, 0.26));
    let red = build.paint(srgb(0.86, 0.28, 0.22));
    let at = |x: f32, y: f32, z: f32, size: [f32; 3]| {
        Transform::from_xyz(x, y, z).with_scale(size.into())
    };
    build.block(floor, at(0.0, -0.5, 0.0, [40.0, 1.0, 26.0]));
    for (x, z, wide, deep) in [
        (0.0, 12.75, 40.0, 0.5),
        (0.0, -12.75, 40.0, 0.5),
        (19.75, 0.0, 0.5, 25.0),
        (-19.75, 0.0, 0.5, 25.0),
        // The wall in the middle, with the door and a gap.
        (0.0, -7.25, 0.8, 10.5),
        (0.0, 5.0, 0.8, 6.0),
        (0.0, 11.75, 0.8, 1.5),
        // Some more to walk around.
        (-7.0, 4.5, 0.6, 6.0),
        (7.0, 4.5, 0.6, 6.0),
        (-9.5, -1.5, 3.0, 0.6),
        (9.5, -1.5, 3.0, 0.6),
    ] {
        build.block(wall, at(x, 0.8, z, [wide, 1.6, deep]));
    }
    // A bridge over the wall.
    let (high, long, middle) = (2.3f32, 6.0f32, -8.0);
    build.block(wood, at(0.0, high - 0.1, middle, [5.0, 0.2, 3.4]));
    let turn = (high / long).atan();
    for side in [-1.0, 1.0] {
        let place = at(
            side * (2.5 + long * 0.5 - 0.1 * turn.sin()),
            high * 0.5 - 0.1 * turn.cos(),
            middle,
            [long.hypot(high), 0.2, 3.4],
        );
        let turned = place.with_rotation(Quat::from_rotation_z(-turn * side));
        build.block(wood, turned);
    }
    let door = build.block(red, at(0.0, 0.8, 0.0, [0.5, 1.6, DOOR_WIDE]));
    let kinematic = RigidBody {
        kind: BodyKind::Kinematic,
        ..Default::default()
    };
    build.commands.entity(door).insert((Door, kinematic));

    let skin = build.paint(srgb(0.95, 0.76, 0.60));
    let shirts = [srgb(0.16, 0.45, 0.95), srgb(0.98, 0.56, 0.14)];
    for (side, color) in shirts.into_iter().enumerate() {
        let shirt = build.paint(color);
        for index in 0..HALF {
            let (row, column) = (index % 10, index / 10);
            let place = Vec3::new(GATHERS + column as f32 * 1.1, 0.0, row as f32 * 1.1 - 5.0);
            let mirror = Vec3::new(-place.x, 0.0, place.z);
            let places = if side == 0 {
                [mirror, place]
            } else {
                [place, mirror]
            };
            build.walker(shirt, skin, *bodies, places);
        }
    }

    commands.insert_resource(Environment {
        sky: srgb(0.20, 0.46, 0.84),
        horizon: srgb(0.92, 0.86, 0.72),
        ambient: 0.45,
        fog_density: 0.0,
        shadow_distance: 60.0,
        look: PictureLook {
            saturation: 1.1,
            contrast: 1.12,
            ..PictureLook::preset(LookPreset::Natural)
        },
        ..Default::default()
    });
    commands.spawn((
        DirectionalLight::default(),
        Transform::default().with_rotation(Quat::from_euler(EulerRot::YXZ, 0.6, -0.95, 0.0)),
    ));
    commands.spawn((Camera::default(), Transform::default()));
}

/// Both sides change places, and again when nearly all are there.
fn send(
    time: Res<Time>,
    mut round: ResMut<Round>,
    mut walkers: Query<(&Walker, &mut NavState)>,
    mut begun: Local<bool>,
) {
    round.since += time.delta;
    let there = walkers.iter().filter(|(_, state)| state.has_arrived());
    let done = there.count() >= HALF * 2 - 3 && round.since > 2.0;
    if *begun && !done && round.since < 40.0 {
        return;
    }
    *begun = true;
    round.swapped = !round.swapped;
    round.since = 0.0;
    for (walker, mut state) in &mut walkers {
        state.walk_to(Goal::Place(walker.places[round.swapped as usize]));
    }
}

/// The door goes into the ground and comes up again.
fn open(time: Res<Time>, mut doors: Query<&mut Transform, With<Door>>) {
    let is_open = (time.elapsed as f32 / DOOR) as u32 % 2 == 1;
    let goal = if is_open { -0.85 } else { 0.8 };
    for mut place in &mut doors {
        let way = goal - place.translation.y;
        if way != 0.0 {
            place.translation.y += way.clamp(-2.0 * time.delta, 2.0 * time.delta);
        }
    }
}

/// The whole yard is in the picture, whatever shape the window has.
fn see(window: Res<WindowState>, mut cameras: Query<&mut Transform, With<Camera>>) {
    let wide = window.width.max(1) as f32 / window.height.max(1) as f32;
    let far = (1.6 / wide).max(1.0) * 27.0;
    for mut camera in &mut cameras {
        let place = Vec3::new(0.0, 0.86, 0.6) * far;
        *camera = Transform::from_translation(place).looking_at(Vec3::Z * 1.0, Vec3::Y);
    }
}
