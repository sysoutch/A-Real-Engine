//! Ground that players can dig in: in scene files, solid, and for scripts.

use real_engine::glam::UVec3;
use real_engine::prelude::*;
use real_physics::{Collider, PhysicsSet};
use real_scene::{find, name_of, Hint, Registry};
use real_script::{Args, ScriptApi};
use real_terrain::{Brush, Form, Layer, Start, Terrain, TerrainPart, Tool, Volume};
use serde::{Deserialize, Serialize};

/// The ground that comes with the engine.
pub const BUILTIN_TERRAIN: &str = "flat ground";

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct TerrainFile {
    ground: String,
    material: String,
    grass: Option<String>,
    grass_height: f32,
    grass_amount: f32,
    solid: bool,
    friction: f32,
}

impl Default for TerrainFile {
    fn default() -> Self {
        Self {
            ground: BUILTIN_TERRAIN.into(),
            material: "terrain".into(),
            grass: Some("grass".into()),
            grass_height: Terrain::GRASS_HEIGHT,
            grass_amount: Terrain::GRASS_AMOUNT,
            solid: true,
            friction: Terrain::FRICTION,
        }
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.add_plugin(real_terrain::plugin);
    let ground = real_terrain::make(&Start {
        size: UVec3::splat(2),
        ..Default::default()
    });
    app.world
        .resource_mut::<Assets<Volume>>()
        .add_named(BUILTIN_TERRAIN, ground);
    register(&mut app.world.resource_mut());
    functions(&mut app.world.resource_mut());
    app.add_systems(Stage::FixedPost, make_solid.before(PhysicsSet::Step));
}

fn register(registry: &mut Registry) {
    registry
        .register_as::<Terrain, TerrainFile>(
            "Terrain",
            |world, terrain| {
                Ok(TerrainFile {
                    ground: name_of(world, terrain.volume, "ground")?,
                    material: name_of(world, terrain.material, "material")?,
                    grass: terrain
                        .grass
                        .map(|grass| name_of(world, grass, "material"))
                        .transpose()?,
                    grass_height: terrain.grass_height,
                    grass_amount: terrain.grass_amount,
                    solid: terrain.solid,
                    friction: terrain.friction,
                })
            },
            |world, file| {
                Ok(Terrain {
                    volume: find::<Volume>(world, &file.ground, "ground")?,
                    material: find::<Material>(world, &file.material, "material")?,
                    grass: file
                        .grass
                        .map(|name| find::<Material>(world, &name, "material"))
                        .transpose()?,
                    grass_height: file.grass_height,
                    grass_amount: file.grass_amount,
                    solid: file.solid,
                    friction: file.friction,
                })
            },
        )
        .hint("Terrain.ground", Hint::Terrain)
        .hint("Terrain.material", Hint::Material)
        .hint("Terrain.grass", Hint::Material)
        .hint("Terrain.grass_height", Hint::Range(0.1, 1.5))
        .hint("Terrain.grass_amount", Hint::Range(0.0, 150.0))
        .hint("Terrain.friction", Hint::Range(0.0, 2.0));
}

/// Collisions follow whatever is dug, also while the ground is switched off.
#[allow(clippy::type_complexity)]
fn make_solid(
    mut commands: Commands,
    changed: Query<(Entity, &TerrainPart, Has<Collider>), (Changed<TerrainPart>, Allow<Disabled>)>,
) {
    for (entity, part, is_solid) in &changed {
        if !part.solid || part.shape.is_empty() {
            if is_solid {
                commands.entity(entity).remove::<Collider>();
            }
            continue;
        }
        let points = part.shape.vertices.iter();
        let points = points.map(|vertex| vertex.position.into()).collect();
        let triangles = part.shape.indices.as_chunks::<3>().0.to_vec();
        let collider = Collider::mesh(points, triangles).with_friction(part.friction);
        commands.entity(entity).insert(collider);
    }
}

fn layer(args: Args, index: usize) -> Result<Option<Layer>, String> {
    let Some(name) = args.maybe_text(index)? else {
        return Ok(None);
    };
    let known = Layer::from_name(name);
    known.map(Some).ok_or_else(|| {
        let names = Layer::ALL.map(Layer::name).join(", ");
        format!("there is no kind of ground called `{name}`, only {names}")
    })
}

fn radius(args: Args, index: usize) -> Result<f32, String> {
    let radius = args.number(index)?;
    match radius > 0.0 && radius <= MOST_RADIUS {
        true => Ok(radius),
        false => Err(format!(
            "the radius has to be above 0 and at most {MOST_RADIUS}"
        )),
    }
}

/// Larger holes would stop the game for too long.
const MOST_RADIUS: f32 = 32.0;

fn soft_brush(world: &mut World, args: Args, tool: Tool) -> Result<(), String> {
    let at = args.vector(0)?;
    let brush = Brush {
        tool,
        at,
        radius: radius(args, 1)?,
        strength: 1.0,
        layer: Layer::Auto,
        level: at.y,
    };
    let seconds = args.maybe_number(2)?.unwrap_or(0.25).clamp(0.0, 2.0);
    real_terrain::brush(world, &brush, seconds);
    Ok(())
}

fn functions(api: &mut ScriptApi) {
    api.function(
        "terrain.dig",
        "place, radius, [rough]",
        "Digs a ball out of the ground of a Terrain. `rough`, 0 to 1, makes the walls uneven. Gives how many cubic meters went away, 0 when nothing was there",
        |world, args| {
            let ball = Form::Ball { at: args.vector(0)?, radius: radius(args, 1)? };
            let rough = args.maybe_number(2)?.unwrap_or(0.4);
            Ok(real_terrain::dig(world, &ball, rough))
        },
    )
    .function(
        "terrain.tunnel",
        "from, to, radius, [rough]",
        "Digs a round tunnel between two places. Gives how many cubic meters went away",
        |world, args| {
            let (from, to) = (args.vector(0)?, args.vector(1)?);
            if from.distance(to) > 200.0 {
                return Err("a tunnel can be 200 meters long at most".into());
            }
            let tunnel = Form::Tunnel { from, to, radius: radius(args, 2)? };
            let rough = args.maybe_number(3)?.unwrap_or(0.4);
            Ok(real_terrain::dig(world, &tunnel, rough))
        },
    )
    .function(
        "terrain.add",
        "place, radius, [kind], [rough]",
        "Adds a ball of ground. `kind` is \"auto\", \"grass\", \"sand\", \"rock\", \"earth\" or \"bare\". Gives how many cubic meters were added",
        |world, args| {
            let ball = Form::Ball { at: args.vector(0)?, radius: radius(args, 1)? };
            let layer = layer(args, 2)?.unwrap_or(Layer::Earth);
            let rough = args.maybe_number(3)?.unwrap_or(0.4);
            Ok(real_terrain::add(world, &ball, rough, layer))
        },
    )
    .function(
        "terrain.paint",
        "place, radius, kind",
        "Changes what the ground around a place is made of, without its shape. \"auto\" lets height and slope decide again",
        |world, args| {
            let (at, radius) = (args.vector(0)?, radius(args, 1)?);
            real_terrain::paint(world, at, radius, layer(args, 2)?.unwrap_or_default());
            Ok(())
        },
    )
    .function(
        "terrain.smooth",
        "place, radius, [seconds]",
        "Takes bumps and edges away, as a brush does that is held there for some seconds (0.25)",
        |world, args| soft_brush(world, args, Tool::Smooth),
    )
    .function(
        "terrain.flatten",
        "place, radius, [seconds]",
        "Brings the ground around a place to its height, as a brush does that is held there for some seconds (0.25)",
        |world, args| soft_brush(world, args, Tool::Flatten),
    )
    .function(
        "terrain.is_solid",
        "place",
        "Whether a place is inside the ground",
        |world, args| Ok(real_terrain::is_solid(world, args.vector(0)?)),
    )
    .function(
        "terrain.depth",
        "place",
        "How many meters a place is inside the ground, negative outside, or nil without a Terrain. Only exact close to the surface",
        |world, args| Ok(real_terrain::depth_at(world, args.vector(0)?)),
    )
    .function(
        "terrain.kind",
        "place",
        "What the ground is painted with there: \"auto\", \"grass\", \"sand\", \"rock\", \"earth\" or \"bare\" for what was dug free. Nil where no ground is",
        |world, args| {
            let layer = real_terrain::layer_at(world, args.vector(0)?);
            Ok(layer.map(|layer| layer.name().to_string()))
        },
    )
    .function(
        "terrain.floor",
        "place",
        "The height of the first floor below a place, also inside of caves, or nil",
        |world, args| Ok(real_terrain::floor_below(world, args.vector(0)?)),
    )
    .function(
        "terrain.changes",
        "",
        "Everything that was dug, added and painted since the scene started, as text. Keep it with save.write",
        |world, _| Ok(real_terrain::changes(world)),
    )
    .function(
        "terrain.restore",
        "changes",
        "Brings back what terrain.changes gave",
        |world, args| real_terrain::restore(world, args.text(0)?),
    )
    .function(
        "terrain.reset",
        "",
        "Undoes everything that was dug, added and painted since the scene started",
        |world, _| {
            real_terrain::forget_changes(world);
            Ok(())
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use real_physics::RigidBody;
    use real_scene::Scene;

    fn game() -> App {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.add_plugin(crate::plugin);
        app
    }

    fn call(app: &mut App, name: &str, values: &[real_script::Data]) -> real_script::Data {
        let api = app.world.resource::<ScriptApi>().clone();
        let item = api.items().iter().find(|item| item.name == name);
        (item.expect(name).run)(&mut app.world, values).expect(name)
    }

    fn wait(app: &mut App, seconds: f32) {
        for _ in 0..(seconds * 60.0) as u32 {
            app.tick(1.0 / 60.0);
        }
    }

    #[test]
    fn things_stand_on_the_ground_and_fall_into_holes() {
        let mut app = game();
        let scene =
            r#"(version: 1, entities: [(name: Some("Ground"), components: {"Terrain": ()})])"#;
        let scene = Scene::from_ron(scene).unwrap();
        real_scene::spawn(&mut app.world, &scene).unwrap();
        app.tick(1.0 / 60.0);
        let crate_box = (RigidBody::default(), Collider::cuboid(Vec3::ONE));
        let place = Transform::from_xyz(1.0, 2.0, 1.0);
        let body = app.world.spawn((crate_box, place)).id();
        // Long enough to fall asleep.
        wait(&mut app, 5.0);
        let height = |app: &App| app.world.get::<Transform>(body).unwrap().translation.y;
        assert!((height(&app) - 0.5).abs() < 0.1, "{}", height(&app));

        let place = Vec3::new(1.0, 0.0, 1.0);
        let amount = call(
            &mut app,
            "terrain.dig",
            &[place.into(), 3.0.into(), 0.0.into()],
        );
        assert!(matches!(amount, real_script::Data::Number(amount) if amount > 30.0));
        wait(&mut app, 3.0);
        assert!(height(&app) < -1.8, "{}", height(&app));

        // The hole comes back from a saved game.
        let saved = call(&mut app, "terrain.changes", &[]);
        call(&mut app, "terrain.reset", &[]);
        assert!(real_terrain::is_solid(&mut app.world, place - Vec3::Y));
        call(&mut app, "terrain.restore", &[saved]);
        assert!(!real_terrain::is_solid(&mut app.world, place - Vec3::Y));
    }
}
