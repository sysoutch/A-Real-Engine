//! Things that melt and the weapons for it: in scene files, solid, and for
//! scripts.

pub(crate) mod effects;
mod gun;
mod weapon;

use std::sync::Arc;

use real_audio::Sound;
use real_engine::prelude::*;
use real_melt::{Carved, Heat, MeltPart, Meltable, Shape};
use real_physics::{BodyKind, Collider, PhysicsSet, RigidBody};
use real_scene::{Hint, Registry};
use real_script::{map, Args, Data, ScriptApi};

use weapon::Working;
pub use weapon::{Aim, MeltWeapon, MeltWeaponKind, Target};

pub(crate) fn plugin(app: &mut App) {
    app.add_plugin(real_melt::plugin);
    app.add_plugin(weapon::plugin);
    register(&mut app.world.resource_mut());
    functions(&mut app.world.resource_mut());
    app.add_systems(Stage::FixedPost, make_solid.before(PhysicsSet::Step));
}

/// The four guns, with their materials and sounds.
pub(crate) fn add_builtin_assets(world: &mut World) {
    let image = world.resource_mut::<Assets<Image>>().add(gun::glow_image());
    for kind in MeltWeaponKind::ALL {
        let mesh = gun::gun(kind);
        world
            .resource_mut::<Assets<Mesh>>()
            .add_named(kind.name(), mesh);
        let mut material = Material::lit(Vec4::ONE);
        material.params = Vec4::new(0.35, 0.42, 1.0, 0.0);
        material.emissive = kind.color().truncate() * 1.7;
        material.emissive_texture = Some(image);
        world
            .resource_mut::<Assets<Material>>()
            .add_named(kind.name(), material);
    }
    let mut charge = Material::lit(srgb(0.25, 0.13, 0.06));
    charge.emissive = Vec3::new(3.0, 1.1, 0.2);
    world
        .resource_mut::<Assets<Material>>()
        .add_named("charge", charge);
    for (name, synth) in weapon::SOUNDS {
        world
            .resource_mut::<Assets<Sound>>()
            .add_named(name, synth.into());
    }
}

fn register(registry: &mut Registry) {
    registry
        .register::<Meltable>("Meltable")
        .register::<MeltWeapon>("MeltWeapon")
        .hint("Meltable.detail", Hint::Range(16.0, 128.0))
        .hint("Meltable.hardness", Hint::Range(0.1, 10.0))
        .hint("Meltable.cooling", Hint::Range(0.1, 5.0))
        .hint("Meltable.spreading", Hint::Range(0.0, 3.0))
        .hint("Meltable.dripping", Hint::Range(0.0, 3.0))
        .hint("Meltable.inside", Hint::Color)
        .hint("Meltable.glow", Hint::Range(0.0, 3.0))
        .hint("MeltWeapon.power", Hint::Range(0.1, 5.0))
        .hint("MeltWeapon.size", Hint::Range(0.2, 4.0))
        .hint("MeltWeapon.range", Hint::Range(1.0, 200.0))
        .hint("MeltWeapon.color", Hint::Color)
        .hint("MeltWeapon.volume", Hint::Range(0.0, 1.0));
}

/// What was solid before rock was gone, to be put back.
#[derive(Component)]
struct SetAside(Vec<(Entity, Collider)>);

/// All colliders that have the shape of something that melts.
fn colliders_of(world: &World, owner: Entity) -> Vec<(Entity, Collider)> {
    let mut found = Vec::new();
    let mut open = vec![owner];
    while let Some(entity) = open.pop() {
        let Ok(object) = world.get_entity(entity) else {
            continue;
        };
        let is_other = object.contains::<Meltable>() || object.contains::<RigidBody>();
        if entity != owner && (is_other || object.contains::<Generated>()) {
            continue;
        }
        if let Some(collider) = object.get::<Collider>().filter(|collider| !collider.sensor) {
            found.push((entity, collider.clone()));
        }
        open.extend(object.get::<Children>().into_iter().flatten().copied());
    }
    found
}

/// Whether it is moved by the physics. Such things keep their colliders: the
/// inside of a mesh is not solid, so it would fall through the ground.
fn is_moving(world: &World, entity: Entity) -> bool {
    let above = |entity: &Entity| world.get::<ChildOf>(*entity).map(ChildOf::parent);
    let mut chain = std::iter::successors(Some(entity), above);
    let body = chain.find_map(|entity| world.get::<RigidBody>(entity));
    body.is_some_and(|body| body.kind == BodyKind::Dynamic)
}

/// What is solid follows the holes.
fn make_solid(world: &mut World) {
    let mut carved =
        world.query_filtered::<(Entity, &Meltable), (With<Carved>, Without<SetAside>)>();
    let new: Vec<Entity> = carved
        .iter(world)
        .filter(|(_, meltable)| meltable.solid)
        .map(|(entity, _)| entity)
        .collect();
    for owner in new {
        let colliders = match is_moving(world, owner) {
            true => Vec::new(),
            false => colliders_of(world, owner),
        };
        for (entity, _) in &colliders {
            world.entity_mut(*entity).remove::<Collider>();
        }
        world.entity_mut(owner).insert(SetAside(colliders));
    }

    let mut whole = world.query_filtered::<Entity, (With<SetAside>, Without<Carved>)>();
    let whole: Vec<Entity> = whole.iter(world).collect();
    for owner in whole {
        if let Some(SetAside(colliders)) = world.entity_mut(owner).take::<SetAside>() {
            for (entity, collider) in colliders {
                if let Ok(mut entity) = world.get_entity_mut(entity) {
                    entity.insert(collider);
                }
            }
        }
    }

    let now = world.resource::<Time>().elapsed;
    let is_old = |known: Option<&Followed>, part: &MeltPart| {
        known.is_none_or(|known| !Arc::ptr_eq(&known.0, &part.shape) && now - known.1 >= FOLLOWS)
    };
    let mut changed = world.query::<(Entity, &MeltPart, Option<&Followed>)>();
    let changed: Vec<(Entity, MeltPart)> = changed
        .iter(world)
        .filter(|(_, part, known)| is_old(*known, part))
        .map(|(entity, part, _)| (entity, part.clone()))
        .collect();
    for (entity, part) in changed {
        let owner = real_melt::owner_of(world, entity);
        let before = owner.and_then(|owner| world.get::<SetAside>(owner));
        let like = before.and_then(|before| before.0.first()).cloned();
        world
            .entity_mut(entity)
            .insert(Followed(part.shape.clone(), now));
        // What was not solid before stays so.
        let Some((_, like)) = like else {
            continue;
        };
        let points = part.shape.vertices.iter();
        let points = points.map(|vertex| vertex.position.into()).collect();
        let triangles = part.shape.indices.as_chunks::<3>().0.to_vec();
        let mut collider = Collider::mesh(points, triangles)
            .with_friction(like.friction)
            .with_restitution(like.restitution);
        collider.layers = like.layers;
        world.entity_mut(entity).insert(collider);
    }
}

/// The shape that the collider has, and since when.
#[derive(Component)]
struct Followed(Arc<Shape>, f64);

/// Seconds between two colliders of a block. Making them takes longer than
/// anything else about holes, and nobody falls that fast.
const FOLLOWS: f64 = 0.15;

/// More would stop the game for too long.
const MOST_RADIUS: f32 = 16.0;

fn radius(args: Args, index: usize) -> Result<f32, String> {
    let radius = args.number(index)?;
    match radius > 0.0 && radius <= MOST_RADIUS {
        true => Ok(radius),
        false => Err(format!(
            "the radius has to be above 0 and at most {MOST_RADIUS}"
        )),
    }
}

fn weapon_of(world: &World, args: Args) -> Result<Entity, String> {
    let entity = args
        .maybe_entity(0)?
        .ok_or("the first value has to be a weapon")?;
    match world.get::<MeltWeapon>(entity) {
        Some(_) => Ok(entity),
        None => Err("this object has no MeltWeapon".into()),
    }
}

/// What is remembered about a weapon between frames.
fn with_working<R>(world: &mut World, entity: Entity, work: impl FnOnce(&mut Working) -> R) -> R {
    let mut weapon = world.entity_mut(entity);
    if !weapon.contains::<Working>() {
        weapon.insert(Working::default());
    }
    work(&mut weapon.get_mut::<Working>().expect("was just added"))
}

fn found(target: Target) -> Data {
    map([
        ("object", target.object.map_or(Data::Nil, Data::Entity)),
        ("point", target.at.into()),
        ("normal", target.normal.into()),
        ("distance", target.distance.into()),
        ("melts", target.melts.into()),
    ])
}

fn functions(api: &mut ScriptApi) {
    api.function(
        "melt.heat",
        "place, radius, heat, [to]",
        "Heats everything Meltable around a place, or along a line to a second place. Rock softens at 1.5 and nothing gets hotter than 3. For something that goes on, multiply the heat with the seconds that passed. Gives whether anything was there",
        |world, args| {
            let from = args.vector(0)?;
            let heat = Heat {
                to: args.maybe_vector(3)?.unwrap_or(from),
                ..Heat::ball(from, radius(args, 1)?, args.number(2)?)
            };
            Ok(real_melt::heat(world, &heat))
        },
    )
    .function(
        "melt.blast",
        "place, radius, [power]",
        "Cuts a glowing crater into everything Meltable around a place at once. Gives whether anything was there",
        |world, args| {
            let power = args.maybe_number(2)?.unwrap_or(1.0);
            Ok(weapon::blast_rock(world, args.vector(0)?, radius(args, 1)?, power))
        },
    )
    .function(
        "melt.ray",
        "origin, direction, [distance]",
        "The first Meltable thing in a direction, seen through its holes, or nil: a table with `object`, `point`, `normal` and `distance`",
        |world, args| {
            let distance = args.maybe_number(2)?.unwrap_or(1000.0);
            let hit = real_melt::ray(world, args.vector(0)?, args.vector(1)?, distance);
            Ok(hit.map(|hit| {
                map([
                    ("object", hit.entity.into()),
                    ("point", hit.at.into()),
                    ("normal", hit.normal.into()),
                    ("distance", hit.distance.into()),
                ])
            }))
        },
    )
    .function(
        "melt.temperature",
        "place",
        "How hot a Meltable thing is at a place: 0 is cold, rock softens at 1.5, 3 is white hot",
        |world, args| Ok(real_melt::temperature(world, args.vector(0)?)),
    )
    .function(
        "melt.gone",
        "object",
        "How much of a Meltable object is gone, from 0 to 1",
        |world, args| {
            let entity = args.maybe_entity(0)?.ok_or("the first value has to be an object")?;
            Ok(real_melt::gone(world, entity))
        },
    )
    .function(
        "melt.is_hot",
        "[object]",
        "Whether an object still glows somewhere, or anything at all",
        |world, args| {
            let entity = args.maybe_entity(0)?;
            Ok(real_melt::is_hot(world, entity))
        },
    )
    .function(
        "melt.reset",
        "[object]",
        "Makes an object whole and cold again, or everything",
        |world, args| {
            let entity = args.maybe_entity(0)?;
            real_melt::restore(world, entity);
            if entity.is_none() {
                weapon::stop_shots(world);
            }
            Ok(())
        },
    )
    .function(
        "melt.fire",
        "weapon",
        "Lets an object with a MeltWeapon shoot once",
        |world, args| {
            let entity = weapon_of(world, args)?;
            with_working(world, entity, |working| working.shots = (working.shots + 1).min(4));
            Ok(())
        },
    )
    .function(
        "melt.hold",
        "weapon, on",
        "Holds the trigger of an object with a MeltWeapon, or lets it go. The same as its setting `firing`",
        |world, args| {
            let entity = weapon_of(world, args)?;
            let on = args.flag(1)?;
            if let Some(mut weapon) = world.get_mut::<MeltWeapon>(entity) {
                weapon.firing = on;
            }
            Ok(())
        },
    )
    .function(
        "melt.aim",
        "weapon, [place]",
        "Lets a weapon shoot at a place, for enemies and machines. Without a place it aims by its own setting again",
        |world, args| {
            let entity = weapon_of(world, args)?;
            let place = args.maybe_vector(1)?;
            with_working(world, entity, |working| working.aim_at = place);
            Ok(())
        },
    )
    .function(
        "melt.target",
        "weapon",
        "What a weapon that fires hits right now, or nil: a table with `object`, `point`, `normal`, `distance` and `melts`, which is true for something Meltable",
        |world, args| {
            let entity = weapon_of(world, args)?;
            Ok(with_working(world, entity, |working| working.target).map(found))
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use real_scene::Scene;

    fn game(scene: &str) -> App {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.add_plugin(crate::plugin);
        let scene = Scene::from_ron(scene).unwrap();
        real_scene::spawn(&mut app.world, &scene).unwrap();
        app.tick(1.0 / 60.0);
        app
    }

    fn call(app: &mut App, name: &str, values: &[Data]) -> Data {
        let api = app.world.resource::<ScriptApi>().clone();
        let item = api.items().iter().find(|item| item.name == name);
        (item.expect(name).run)(&mut app.world, values).expect(name)
    }

    fn wait(app: &mut App, seconds: f32) {
        for _ in 0..(seconds * 60.0) as u32 {
            app.tick(1.0 / 60.0);
        }
    }

    fn named(app: &mut App, name: &str) -> Entity {
        let mut all = app.world.query::<(Entity, &Name)>();
        let mut all = all.iter(&app.world);
        all.find(|(_, own)| own.as_str() == name).expect(name).0
    }

    #[test]
    fn things_fall_through_melted_holes() {
        let mut app = game(
            r#"(version: 1, entities: [
                (name: Some("Floor"), components: {
                    "Transform": (scale: (4.0, 0.5, 4.0)),
                    "MeshRenderer": (), "Collider": (), "Meltable": (),
                }),
                (name: Some("Ball"), components: {
                    "Transform": (translation: (0.0, 1.0, 0.0)),
                    "RigidBody": (), "Collider": (shape: Sphere(radius: 0.3)),
                }),
            ])"#,
        );
        let ball = named(&mut app, "Ball");
        let floor = named(&mut app, "Floor");
        let height = |app: &App| app.world.get::<Transform>(ball).unwrap().translation.y;
        // Long enough to fall asleep.
        wait(&mut app, 4.0);
        assert!((height(&app) - 0.55).abs() < 0.05, "{}", height(&app));

        // A hole beside it changes nothing.
        let blast = |app: &mut App, x: f32| {
            let place = Vec3::new(x, 0.2, 0.0);
            let was_there = call(app, "melt.blast", &[place.into(), 1.6.into(), 2.0.into()]);
            assert_eq!(was_there, Data::Bool(true));
        };
        blast(&mut app, 1.9);
        wait(&mut app, 2.0);
        assert!(app.world.get::<Collider>(floor).is_none());
        assert!(height(&app) > 0.4, "{}", height(&app));
        blast(&mut app, 0.0);
        wait(&mut app, 2.0);
        assert!(height(&app) < -2.0, "{}", height(&app));

        call(&mut app, "melt.reset", &[]);
        wait(&mut app, 0.1);
        assert!(app.world.get::<Collider>(floor).is_some());
        assert_eq!(call(&mut app, "melt.gone", &[floor.into()]), 0.0.into());
    }

    #[test]
    fn colliders_made_from_meshes_follow_too() {
        let mut app = game(
            r#"(version: 1, entities: [(name: Some("Rock"), components: {
                "MeshRenderer": (mesh: "rock"), "MeshCollider": (), "Meltable": (),
            })])"#,
        );
        let rock = named(&mut app, "Rock");
        wait(&mut app, 0.1);
        assert!(app.world.get::<Collider>(rock).is_some());
        let place = Vec3::new(0.0, 0.7, 0.0);
        let was_there = call(&mut app, "melt.blast", &[place.into(), 0.5.into()]);
        assert_eq!(was_there, Data::Bool(true));
        let count = |app: &mut App| {
            app.world
                .query_filtered::<&Collider, Without<RigidBody>>()
                .iter(&app.world)
                .count()
        };
        // Shapes are made by other threads, which a test must not outrun.
        for _ in 0..200 {
            wait(&mut app, 0.1);
            if app.world.get::<Carved>(rock).is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        wait(&mut app, 0.1);
        // Not one for the whole rock next to those of its parts.
        assert!(app.world.get::<Collider>(rock).is_none());
        assert!(count(&mut app) > 0);
        call(&mut app, "melt.reset", &[rock.into()]);
        wait(&mut app, 0.1);
        assert!(app.world.get::<Collider>(rock).is_some());
        assert_eq!(count(&mut app), 1);
    }

    #[test]
    fn every_weapon_melts_rock() {
        for kind in ["HeatBeam", "Laser", "Plasma", "Thermite"] {
            let mut app = game(&format!(
                r#"(version: 1, entities: [
                    (name: Some("Camera"), components: {{"Camera": ()}}),
                    (name: Some("Gun"), parent: Some(0), components: {{
                        "Transform": (translation: (0.2, -0.2, -0.5)),
                        "MeltWeapon": (kind: {kind}),
                    }}),
                    (name: Some("Rock"), components: {{
                        "Transform": (translation: (0.0, 0.0, -6.0)),
                        "MeshRenderer": (mesh: "sphere"), "Collider": (shape: Sphere(radius: 0.5)),
                        "Meltable": (detail: 40),
                    }}),
                ])"#
            ));
            let (gun, rock) = (named(&mut app, "Gun"), named(&mut app, "Rock"));
            wait(&mut app, 0.5);
            assert_eq!(call(&mut app, "melt.gone", &[rock.into()]), 0.0.into());
            call(&mut app, "melt.hold", &[gun.into(), true.into()]);
            wait(&mut app, 2.5);
            let target = call(&mut app, "melt.target", &[gun.into()]);
            call(&mut app, "melt.hold", &[gun.into(), false.into()]);
            wait(&mut app, 2.0);
            let Data::Number(gone) = call(&mut app, "melt.gone", &[rock.into()]) else {
                panic!("no number");
            };
            println!("{kind}: {:.0} % gone, then {target:?}", gone * 100.0);
            assert!(gone > 0.004, "{kind} {gone}");

            // Whole again, and no shot that still burns changes that.
            call(&mut app, "melt.fire", &[gun.into()]);
            wait(&mut app, 0.7);
            call(&mut app, "melt.reset", &[]);
            wait(&mut app, 2.0);
            let gone = call(&mut app, "melt.gone", &[rock.into()]);
            assert_eq!(gone, 0.0.into(), "{kind}");

            // Nothing is left of it once the weapon is gone.
            app.world.despawn(gun);
            wait(&mut app, 14.0);
            assert!(app
                .world
                .query::<&PointLight>()
                .iter(&app.world)
                .next()
                .is_none());
        }
    }

    /// The same script in all languages: shoots, looks what it hits, and stops.
    #[test]
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    fn scripts_shoot_in_every_language() {
        use real_script::{Script, ScriptFiles, Scripts};
        let lua = r#"
            local Gunner = {}
            function Gunner:start()
                self.rock = find("Rock")
                melt.hold(self.entity, true)
            end
            function Gunner:update(dt)
                local hit = melt.target(self.entity)
                if hit and hit.melts and hit.object == self.rock and melt.gone(self.rock) > 0.004 then
                    melt.hold(self.entity, false)
                    assert(melt.is_hot(self.rock) and melt.temperature(hit.point) > 0)
                    melt.reset(self.rock)
                    self.entity.name = "done " .. melt.gone(self.rock)
                end
            end
            return Gunner
        "#;
        let ts = r#"
            export default class Gunner extends Script {
                rock: Entity | null = null;
                start(): void {
                    this.rock = find("Rock");
                    melt.hold(this.entity, true);
                }
                update(dt: number): void {
                    const hit = melt.target(this.entity);
                    if (!hit || !hit.melts || hit.object !== this.rock || melt.gone(this.rock) <= 0.004) return;
                    melt.hold(this.entity, false);
                    if (!melt.isHot(this.rock) || melt.temperature(hit.point) <= 0) throw new Error("cold");
                    melt.reset(this.rock);
                    this.entity.name = "done " + melt.gone(this.rock);
                }
            }
        "#;
        let cs = r#"
            public class Gunner : Script
            {
                Entity rock;
                public override void Start()
                {
                    rock = Find("Rock");
                    Melt.Hold(Entity, true);
                }
                public override void Update(float dt)
                {
                    var hit = Melt.Target(Entity);
                    if (hit == null || !hit.Melts || hit.Object != rock || Melt.Gone(rock) <= 0.004f) return;
                    Melt.Hold(Entity, false);
                    if (!Melt.IsHot(rock) || Melt.Temperature(hit.Point) <= 0) throw new Exception("cold");
                    Melt.Reset(rock);
                    Entity.Name = "done " + Melt.Gone(rock);
                }
            }
        "#;
        for (file, text) in [("gunner.lua", lua), ("gunner.ts", ts), ("gunner.cs", cs)] {
            if file.ends_with(".cs") && !real_script::dotnet::can_compile() {
                eprintln!("C# skipped, because there is no .NET SDK");
                continue;
            }
            let mut app = game(
                r#"(version: 1, entities: [
                    (name: Some("Gun"), components: {"MeltWeapon": (aim: Forward)}),
                    (name: Some("Rock"), components: {
                        "Transform": (translation: (0.0, 0.0, -6.0)),
                        "MeshRenderer": (mesh: "sphere"), "Collider": (shape: Sphere(radius: 0.5)),
                        "Meltable": (detail: 40),
                    }),
                ])"#,
            );
            let gun = named(&mut app, "Gun");
            wait(&mut app, 0.5);
            app.world.resource_mut::<ScriptFiles>().set(file, text);
            let scripts = Scripts(vec![Script::new(file)]);
            app.world.entity_mut(gun).insert(scripts);
            wait(&mut app, 5.0);
            // Lua writes 0.0.
            let name = app.world.get::<Name>(gun).unwrap().as_str();
            assert!(["done 0", "done 0.0"].contains(&name), "{file}: {name}");
        }
    }
}
