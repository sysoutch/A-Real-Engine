//! Levels painted with tiles: in scene files, solid, and for scripts.

use real_engine::prelude::*;
use real_physics::{Collider, ColliderShape, Dimension, PhysicsSet};
use real_scene::{find, name_of, Hint, Registry};
use real_script::{Args, Data, ScriptApi};
use real_tiles::{TileMap, TilePart, Tilemap};
use serde::{Deserialize, Serialize};

/// The map that comes with the engine, for a Tilemap that has none yet.
pub const BUILTIN_TILEMAP: &str = "empty map";
/// Larger holes would stop the game for too long.
const MOST_RADIUS: f32 = 200.0;

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct TilemapFile {
    map: String,
    color: Vec4,
    solid: bool,
    friction: f32,
}

impl Default for TilemapFile {
    fn default() -> Self {
        Self {
            map: BUILTIN_TILEMAP.into(),
            color: Vec4::ONE,
            solid: true,
            friction: Tilemap::FRICTION,
        }
    }
}

/// The colliders of slopes and of what one can jump through, below the block
/// that they belong to.
#[derive(Component)]
struct More(Vec<Entity>);

pub(crate) fn plugin(app: &mut App) {
    app.add_plugin(real_tiles::plugin);
    app.world
        .resource_mut::<Assets<TileMap>>()
        .add_named(BUILTIN_TILEMAP, TileMap::new("", 1.0));
    register(&mut app.world.resource_mut());
    functions(&mut app.world.resource_mut());
    app.add_systems(Stage::FixedPost, make_solid.before(PhysicsSet::Step));
}

fn register(registry: &mut Registry) {
    registry
        .register_as::<Tilemap, TilemapFile>(
            "Tilemap",
            |world, tilemap| {
                Ok(TilemapFile {
                    map: name_of(world, tilemap.map, "tilemap")?,
                    color: tilemap.color,
                    solid: tilemap.solid,
                    friction: tilemap.friction,
                })
            },
            |world, file| {
                Ok(Tilemap {
                    map: find::<TileMap>(world, &file.map, "tilemap")?,
                    color: file.color,
                    solid: file.solid,
                    friction: file.friction,
                })
            },
        )
        .hint("Tilemap.map", Hint::Tilemap)
        .hint("Tilemap.color", Hint::Color)
        .hint("Tilemap.friction", Hint::Range(0.0, 2.0));
}

/// Collisions follow whatever scripts change, also while the map is switched off.
#[allow(clippy::type_complexity)]
fn make_solid(
    mut commands: Commands,
    changed: Query<
        (Entity, &TilePart, Has<Collider>, Option<&More>),
        (Changed<TilePart>, Allow<Disabled>),
    >,
) {
    for (entity, part, is_solid, more) in &changed {
        for old in more.into_iter().flat_map(|more| &more.0) {
            commands.entity(*old).try_despawn();
        }
        let solids = &part.solids;
        let friction = part.friction;
        if solids.cells.is_empty() {
            if is_solid {
                commands.entity(entity).remove::<Collider>();
            }
        } else {
            let shape = ColliderShape::Cells {
                cells: solids.cells.clone(),
                border: solids.border.clone(),
                size: part.size,
            };
            let collider = Collider::new(shape).with_friction(friction);
            commands.entity(entity).insert((collider, Dimension::D2));
        }
        let mut others = Vec::new();
        if !solids.slopes.is_empty() {
            let slopes = solids.slopes.iter().map(|corners| {
                let corners = corners.iter().map(|at| (*at * part.size).extend(0.0));
                corners.collect()
            });
            others.push(Collider::new(ColliderShape::Parts {
                parts: slopes.collect(),
            }));
        }
        others.extend(solids.ledges.iter().map(|(low, high)| {
            let (low, high) = (*low * part.size, *high * part.size);
            Collider::rect(high - low)
                .with_offset(((low + high) * 0.5).extend(0.0))
                .as_one_way()
        }));
        let others = others.into_iter().map(|collider| {
            let collider = collider.with_friction(friction);
            let parts = (Generated, collider, Dimension::D2, ChildOf(entity));
            commands.spawn(parts).id()
        });
        let others: Vec<Entity> = others.collect();
        match others.is_empty() {
            true => commands.entity(entity).remove::<More>(),
            false => commands.entity(entity).insert(More(others)),
        };
    }
}

fn radius(args: Args, index: usize) -> Result<f32, String> {
    let radius = args.maybe_number(index)?.unwrap_or(0.0);
    match (0.0..=MOST_RADIUS).contains(&radius) {
        true => Ok(radius),
        false => Err(format!("the radius has to be from 0 to {MOST_RADIUS}")),
    }
}

fn functions(api: &mut ScriptApi) {
    api.function(
        "tiles.get",
        "place, [layer]",
        "The name of the tile of a Tilemap at a place, such as \"grass\" or \"slope, mirrored\", or nil. Without a layer it is the one in front",
        |world, args| real_tiles::get(world, args.vector(0)?, args.maybe_text(1)?),
    )
    .function(
        "tiles.set",
        "place, tile, [layer]",
        "Puts a tile there, by its name in the tileset. \"slope, mirrored\", \"slope, turned\" and \"slope, upside down\" turn it. Nil takes it away. Without a layer it goes into the one that figures stand on. Gives whether anything changed",
        |world, args| {
            let (place, tile) = (args.vector(0)?, args.maybe_text(1)?.unwrap_or_default());
            let layer = args.maybe_text(2)?;
            real_tiles::fill(world, place, place, tile, layer).map(|count| count > 0)
        },
    )
    .function(
        "tiles.fill",
        "from, to, tile, [layer]",
        "Puts a tile into every place between two corners. Nil takes them away. Gives how many changed",
        |world, args| {
            let (from, to) = (args.vector(0)?, args.vector(1)?);
            let tile = args.maybe_text(2)?.unwrap_or_default();
            let layer = args.maybe_text(3)?;
            real_tiles::fill(world, from, to, tile, layer).map(|count| count as f32)
        },
    )
    .function(
        "tiles.remove",
        "place, [radius], [layer]",
        "Takes away the tile there, or all whose middle is not farther away than the radius. Without a layer it is from all that figures touch. Gives how many went away",
        |world, args| {
            let layer = args.maybe_text(2)?;
            let count = real_tiles::remove(world, args.vector(0)?, radius(args, 1)?, layer);
            count.map(|count| count as f32)
        },
    )
    .function(
        "tiles.is_solid",
        "place",
        "Whether figures cannot go there because of a tile",
        |world, args| Ok(real_tiles::is_solid(world, args.vector(0)?)),
    )
    .function(
        "tiles.center",
        "place",
        "The middle of the tile at a place, also where none is, or nil without a Tilemap",
        |world, args| Ok(real_tiles::center(world, args.vector(0)?)),
    )
    .function(
        "tiles.size",
        "",
        "How wide and high a tile is in the world, or nil without a Tilemap",
        |world, _| Ok(real_tiles::size(world).map(|size| size.extend(0.0))),
    )
    .function(
        "tiles.find",
        "tile, [layer]",
        "The middle of every tile with this name, however it is turned. For coins, doors and enemies that are painted into the level",
        |world, args| {
            let found = real_tiles::find(world, args.text(0)?, args.maybe_text(1)?);
            Ok(Data::List(found.into_iter().map(Data::from).collect()))
        },
    )
    .function(
        "tiles.changes",
        "",
        "Everything that scripts changed about the tiles since the scene started, as text. Keep it with save.write",
        |world, _| Ok(real_tiles::changes(world)),
    )
    .function(
        "tiles.restore",
        "changes",
        "Brings back what tiles.changes gave",
        |world, args| real_tiles::restore(world, args.text(0)?),
    )
    .function(
        "tiles.reset",
        "",
        "Undoes everything that scripts changed about the tiles since the scene started",
        |world, _| {
            real_tiles::forget_changes(world);
            Ok(())
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use real_physics::{CharacterController, CharacterState, Velocity};

    const SET: &str = r#"(image: "t.png", tile: (8, 8), tiles: [
        (name: "grass", at: (0, 0), solid: Full),
        (name: "slope", at: (1, 0), solid: Slope(0.0, 1.0)),
        (name: "planks", at: (2, 0), solid: OneWay),
        (name: "coin", at: (3, 0)),
    ])"#;
    const MAP: &str = r##########################################"(tileset: "a.tileset.ron", tiles: {'#': "grass", '/': "slope", '\\': "slope, mirrored", '=': "planks", 'o': "coin"}, layers: [
        (name: "Ground", z: 0.0, at: (-4, 2), rows: [
            "               ==      ",
            "      o   /\\            #",
            "########################################",
        ]),
    ])"##########################################;

    /// A game from files, with a figure that stands at the left.
    fn game(name: &str, script: &str) -> (App, Entity) {
        let scene = r#"(version: 1, entities: [
            (name: Some("Level"), components: {"Tilemap": (map: "maps/a.tilemap.ron"), "Scripts": [(file: "FILE")]}),
        ])"#
        .replace("FILE", name);
        let mut picture = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(32, 8, image::Rgba([90, 200, 90, 255]))
            .write_to(&mut picture, image::ImageFormat::Png)
            .unwrap();
        let text = |name: &str, text: &str| (name.to_string(), text.as_bytes().to_vec());
        let files = vec![
            text("project.ron", "(main_scene: \"a.scene.ron\")"),
            text("a.scene.ron", &scene),
            text(name, script),
            text("a.tileset.ron", SET),
            text("maps/a.tilemap.ron", MAP),
            ("t.png".to_string(), picture.into_inner()),
        ];
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        crate::add_files(&mut app, files).unwrap();
        app.tick(1.0 / 60.0);
        let figure = (
            CharacterController::default(),
            Collider::capsule(0.3, 1.0),
            Dimension::D2,
            Transform::from_xyz(-3.0, 1.6, 0.0),
        );
        let figure = app.world.spawn(figure).id();
        (app, figure)
    }

    fn call(app: &mut App, name: &str, values: &[Data]) -> Data {
        let api = app.world.resource::<ScriptApi>().clone();
        let item = api.items().iter().find(|item| item.name == name);
        (item.expect(name).run)(&mut app.world, values).expect(name)
    }

    fn walk(app: &mut App, figure: Entity, speed: f32, seconds: f32) -> Vec3 {
        for _ in 0..(seconds * 60.0) as u32 {
            app.world.get_mut::<Velocity>(figure).unwrap().linear.x = speed;
            app.tick(1.0 / 60.0);
        }
        app.world.get::<Transform>(figure).unwrap().translation
    }

    #[test]
    fn figures_walk_on_tiles_and_scripts_break_them() {
        let (mut app, figure) = game("a.lua", "");
        // Along the ground, over the hill, up to the wall.
        let end = walk(&mut app, figure, 4.0, 7.0);
        assert!((end.y - 1.52).abs() < 0.05 && end.x > 19.0, "{end}");
        assert!(end.x < 20.0, "{end}");
        // The wall is gone, and it goes on.
        let wall = Vec3::new(end.x + 0.6, 1.5, 0.0);
        assert_eq!(call(&mut app, "tiles.get", &[wall.into()]), "grass".into());
        assert_eq!(
            call(&mut app, "tiles.is_solid", &[wall.into()]),
            true.into()
        );
        assert_eq!(call(&mut app, "tiles.remove", &[wall.into()]), 1.0.into());
        let end = walk(&mut app, figure, 4.0, 1.0);
        assert!(end.x > 21.0, "{end}");
        // Without ground it falls.
        let (a, b) = (Vec3::new(-9.0, 0.5, 0.0), Vec3::new(90.0, 0.5, 0.0));
        let saved = call(&mut app, "tiles.changes", &[]);
        call(&mut app, "tiles.fill", &[a.into(), b.into(), Data::Nil]);
        assert!(walk(&mut app, figure, 0.0, 1.0).y < -1.0);
        // Everything but the wall comes back, for what is kept in a saved game.
        call(&mut app, "tiles.restore", &[saved]);
        let ground = Vec3::new(0.5, 0.5, 0.0);
        assert_eq!(
            call(&mut app, "tiles.is_solid", &[ground.into()]),
            true.into()
        );
        assert_eq!(
            call(&mut app, "tiles.is_solid", &[wall.into()]),
            false.into()
        );
        call(&mut app, "tiles.reset", &[]);
        assert_eq!(
            call(&mut app, "tiles.is_solid", &[wall.into()]),
            true.into()
        );
    }

    #[test]
    fn ways_lead_around_tiles_and_through_gaps() {
        let (mut app, figure) = game("a.lua", "");
        app.world.despawn(figure);
        app.world.spawn((
            real_nav::NavAgent::default(),
            Dimension::D2,
            Transform::from_xyz(0.0, 3.0, 0.0),
        ));
        let length = |app: &mut App, from: Vec3, to: Vec3| {
            let ends = [Data::from(from), Data::from(to)];
            call(app, "nav.path", &ends);
            for _ in 0..90 {
                app.tick(1.0 / 60.0);
            }
            let Data::Map(way) = call(app, "nav.path", &ends) else {
                panic!("there is no ground");
            };
            assert_eq!(way.get("complete"), Some(&true.into()), "{way:?}");
            match way.get("length") {
                Some(Data::Number(length)) => *length,
                _ => panic!("{way:?}"),
            }
        };
        // The ground goes from -4 to 36, seen from above here.
        let (above, below) = (Vec3::new(0.5, 2.5, 0.0), Vec3::new(0.5, -1.5, 0.0));
        let around = length(&mut app, above, below);
        assert!(around > 9.0 && around < 14.0, "{around}");
        // Around the slopes, which are one hill from 6 to 8.
        let (left, right) = (Vec3::new(4.5, 1.6, 0.0), Vec3::new(9.5, 1.6, 0.0));
        let over = length(&mut app, left, right);
        assert!(over > 5.05 && over < 7.0, "{over}");
        // A gap that is wide enough for it.
        let (a, b) = (Vec3::new(-0.5, 0.5, 0.0), Vec3::new(1.5, 0.5, 0.0));
        call(&mut app, "tiles.fill", &[a.into(), b.into(), Data::Nil]);
        let through = length(&mut app, above, below);
        assert!((through - 4.0).abs() < 0.05, "{through}");
    }

    #[test]
    fn figures_jump_through_planks() {
        let (mut app, figure) = game("a.lua", "");
        app.world.get_mut::<Transform>(figure).unwrap().translation = Vec3::new(12.0, 1.6, 0.0);
        walk(&mut app, figure, 0.0, 0.2);
        app.world.get_mut::<Velocity>(figure).unwrap().linear.y = 8.0;
        let end = walk(&mut app, figure, 0.0, 1.5);
        assert!((end.y - 3.52).abs() < 0.05, "{end}");
        let mut settings = app.world.get_mut::<CharacterController>(figure).unwrap();
        settings.fall_through = true;
        let end = walk(&mut app, figure, 0.0, 1.0);
        assert!((end.y - 1.52).abs() < 0.05, "{end}");
        assert!(app.world.get::<CharacterState>(figure).unwrap().grounded);
    }

    #[test]
    fn scripts_of_all_languages_change_tiles() {
        let lua = r#"
            local Level = {}
            function Level:start()
                local coins = tiles.find("coin")
                assert(#coins == 1 and tiles.get(coins[1]) == "coin")
                assert(tiles.set(coins[1], nil) and not tiles.set(coins[1], nil))
                local at = tiles.center(vec(0.2, 5.9))
                assert(at.x == 0.5 and at.y == 5.5 and tiles.size().x == 1)
                assert(tiles.fill(at, at + vec(2, 1), "slope, mirrored", "Ground") == 6)
                assert(tiles.get(at) == "slope, mirrored" and tiles.get(coins[1]) == nil)
                assert(tiles.is_solid(vec(0.1, 5.1)) and not tiles.is_solid(vec(0.9, 5.9)))
                local ok, why = pcall(tiles.set, at, "lava")
                assert(not ok and tostring(why):find("grass, slope, planks, coin"))
                assert(tiles.remove(at, 1) == 3)
                self.entity.name = "all is well"
            end
            return Level"#;
        let script = |list: &str, text: &str| {
            let body = r#"
                const coins LIST = tiles.find("coin");
                const at = tiles.center(vec(0.2, 5.9));
                const right = [
                    coins.length === 1 && tiles.get(coins[0]) === "coin",
                    tiles.set(coins[0], null) && !tiles.set(coins[0], null),
                    at.x === 0.5 && at.y === 5.5 && tiles.size().x === 1,
                    tiles.fill(at, at.plus(vec(2, 1)), "slope, mirrored", "Ground") === 6,
                    tiles.get(at) === "slope, mirrored" && tiles.get(coins[0]) === null,
                    tiles.isSolid(vec(0.1, 5.1)) && !tiles.isSolid(vec(0.9, 5.9)),
                    tiles.remove(at, 1) === 3,
                ];
                let why TEXT = "";
                try { tiles.set(at, "lava"); } catch (error) { why = String(error); }
                right.push(why.includes("grass, slope, planks, coin"));
                this.entity.name = right.every(Boolean) ? "all is well" : right.join();"#;
            let body = body.replace("LIST", list).replace("TEXT", text);
            format!("export default class A extends Script {{ start() {{ {body} }} }}")
        };
        let csharp = r#"
            public class A : Script
            {
                public override void Start()
                {
                    var coins = Tiles.Find("coin");
                    var at = Tiles.Center(new(0.2f, 5.9f)).Value;
                    var why = "";
                    try { Tiles.Set(at, "lava"); }
                    catch (ScriptException problem) { why = problem.Message; }
                    bool[] right = [
                        coins.Length == 1 && Tiles.Get(coins[0]) == "coin",
                        Tiles.Set(coins[0], null) && !Tiles.Set(coins[0], null),
                        at.X == 0.5f && at.Y == 5.5f && Tiles.Size().Value.X == 1,
                        Tiles.Fill(at, at + new Vector(2, 1), "slope, mirrored", "Ground") == 6,
                        Tiles.Get(at) == "slope, mirrored" && Tiles.Get(coins[0]) == null,
                        Tiles.IsSolid(new(0.1f, 5.1f)) && !Tiles.IsSolid(new(0.9f, 5.9f)),
                        Tiles.Remove(at, 1) == 3,
                        why.Contains("grass, slope, planks, coin"),
                    ];
                    var changes = Tiles.Changes();
                    Tiles.Reset();
                    Tiles.Restore(changes);
                    Entity.Name = right.All(fine => fine) ? "all is well" : string.Join(",", right);
                }
            }"#;
        let mut languages = vec![
            ("a.lua", lua.to_string()),
            ("a.js", script("", "")),
            ("a.ts", script(": Vector[]", ": string")),
        ];
        let mut sdk = std::process::Command::new("dotnet");
        if sdk
            .arg("--version")
            .output()
            .is_ok_and(|output| output.status.success())
        {
            languages.push(("a.cs", csharp.into()));
        }
        for (file, text) in languages {
            let (mut app, _) = game(file, &text);
            for _ in 0..3 {
                app.tick(1.0 / 60.0);
            }
            let events = &app.world.resource::<real_script::ScriptEvents>().0;
            let events = format!("{events:?}");
            let mut names = app.world.query::<&Name>();
            let names: Vec<&str> = names.iter(&app.world).map(|name| name.as_str()).collect();
            assert!(names.contains(&"all is well"), "{file}: {names:?} {events}");
        }
    }
}
