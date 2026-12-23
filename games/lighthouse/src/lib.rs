//! The Rust part of the project in the guide `docs/rust.md`. A test keeps the
//! guide and this file the same.

use real_engine::prelude::*;
use real_engine::render::Vertex;
use real_scene::{spawn_one, Registry, SceneEntity, Scenes};
use real_script::ScriptApi;
use serde::{Deserialize, Serialize};

/// Everything this game adds to the engine.
pub fn game(app: &mut App) {
    app.world
        .resource_mut::<Registry>()
        .register::<Flock>("Flock");
    add_functions(&mut app.world.resource_mut());
    app.add_systems(Stage::FixedUpdate, (hatch, fly).chain())
        .add_systems(Stage::Update, drop_crate);
}

/// Gulls that circle around this object.
#[derive(Component, Clone, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct Flock {
    pub birds: u32,
    pub speed: f32,
    pub radius: f32,
}

impl Default for Flock {
    fn default() -> Self {
        Self {
            birds: 150,
            speed: 6.0,
            radius: 9.0,
        }
    }
}

#[derive(Component)]
struct Bird {
    velocity: Vec3,
}

/// Makes the birds of every new flock.
fn hatch(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
    flocks: Query<(Entity, &Flock), Added<Flock>>,
) {
    for (entity, flock) in &flocks {
        let mut white = Material::lit(srgb(0.96, 0.97, 1.0));
        white.double_sided = true;
        white.emissive = Vec3::splat(0.12); // not too dark from below
        let look = MeshRenderer {
            mesh: meshes.add(gull()),
            material: materials.add(white),
        };
        for number in 0..flock.birds {
            // Spread around the circle, a little higher and lower.
            let turn = Quat::from_rotation_y(number as f32 * 2.4);
            let height = (number as f32 * 1.7).sin() * 2.0;
            commands.spawn((
                look,
                Transform::from_translation(turn * Vec3::new(flock.radius, height, 0.0)),
                Bird {
                    velocity: turn * Vec3::NEG_Z * flock.speed,
                },
                ChildOf(entity),
            ));
        }
    }
}

/// Two wings that point up a little, flying towards -Z.
fn gull() -> Mesh {
    let mut mesh = Mesh::default();
    for side in [-1.0, 1.0] {
        let corners = [
            Vec3::new(0.0, 0.0, -0.2),
            Vec3::new(0.0, 0.0, 0.16),
            Vec3::new(side * 0.25, 0.12, 0.02),
            Vec3::new(side * 0.25, 0.12, -0.12),
            Vec3::new(side * 0.62, 0.05, 0.12),
        ];
        let first = mesh.vertices.len() as u32;
        let vertex = |corner| Vertex::new(corner, Vec3::Y, Vec2::ZERO);
        mesh.vertices.extend(corners.map(vertex));
        mesh.indices
            .extend([0, 1, 2, 0, 2, 3, 3, 2, 4].map(|corner| first + corner));
    }
    mesh
}

/// Birds look at all others of their flock: they keep some distance, fly where
/// their neighbors fly, and stay near the circle.
fn fly(
    time: Res<Time>,
    flocks: Query<(&Flock, &Children)>,
    mut birds: Query<(&mut Transform, &mut Bird)>,
) {
    for (flock, children) in &flocks {
        let others: Vec<(Vec3, Vec3)> = birds
            .iter_many(children)
            .flatten()
            .map(|(transform, bird)| (transform.translation, bird.velocity))
            .collect();
        for child in children {
            let Ok((mut transform, mut bird)) = birds.get_mut(*child) else {
                continue;
            };
            let here = transform.translation;
            let mut apart = Vec3::ZERO;
            let mut together = Vec3::ZERO;
            for (there, velocity) in &others {
                let away = here - *there;
                let distance = away.length();
                if distance > 0.0 && distance < 1.5 {
                    apart += away / distance * (1.5 - distance);
                }
                if distance < 3.0 {
                    together += *velocity;
                }
            }
            let outward = here.with_y(0.0).normalize_or(Vec3::X);
            let around = Vec3::Y.cross(outward);
            let back = outward * flock.radius - here;
            let wish = apart * 4.0 + together.normalize_or_zero() + around + back * 0.5;

            let velocity = bird.velocity + wish * flock.speed * time.fixed_delta;
            bird.velocity = velocity.clamp_length(flock.speed * 0.7, flock.speed * 2.0);
            transform.translation += bird.velocity * time.fixed_delta;
            let ahead = transform.translation + bird.velocity;
            *transform = transform.looking_at(ahead, Vec3::Y);
            // The wings beat, each bird at its own moment.
            let beat = time.elapsed as f32 * 9.0 + here.x + here.z;
            transform.scale.y = beat.sin();
        }
    }
}

fn add_functions(api: &mut ScriptApi) {
    api.function(
        "birds.scare",
        "place, [distance]",
        "Birds near a place fly away from it. Returns how many",
        |world, args| {
            let place = args.vector(0)?;
            let reach = args.maybe_number(1)?.unwrap_or(10.0);
            let mut scared = 0.0;
            let mut birds = world.query::<(&GlobalTransform, &mut Bird)>();
            for (transform, mut bird) in birds.iter_mut(world) {
                let away = transform.translation() - place;
                if away.length() < reach {
                    bird.velocity += away.normalize_or(Vec3::Y) * 25.0;
                    scared += 1.0;
                }
            }
            Ok(scared)
        },
    );
}

/// The C key lets a crate fall from the sky, made from a prefab of the editor.
fn drop_crate(input: Res<Input>, mut commands: Commands, mut count: Local<u32>) {
    if !input.key_pressed(KeyCode::KeyC) {
        return;
    }
    *count += 1;
    let angle = *count as f32 * 2.4;
    let place = Vec3::new(angle.sin() * 3.5, 9.0, angle.cos() * 3.5);
    commands.queue(move |world: &mut World| {
        let supplies = SceneEntity {
            prefab: Some("prefabs/crate.prefab.ron".into()),
            ..Default::default()
        };
        match spawn_one(world, &supplies) {
            Ok(entity) => {
                world
                    .entity_mut(entity)
                    .insert(Transform::from_translation(place));
            }
            Err(error) => eprintln!("no crate: {error}"),
        }
    });
}

/// Adds the game to a project that was opened.
pub fn with_game(mut app: App) -> Result<App, String> {
    game(&mut app);
    // The first scene was made before the program knew `Flock`, so make it again.
    let scene = app.world.resource::<Scenes>().current.clone();
    real_scene::change(&mut app.world, &scene).map_err(|error| error.to_string())?;
    Ok(app)
}
