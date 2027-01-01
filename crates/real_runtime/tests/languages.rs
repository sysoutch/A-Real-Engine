//! Script functions of the whole engine do the same in Lua, JavaScript and C#.

use std::cell::RefCell;
use std::sync::Once;

use real_engine::prelude::*;
use real_scene::{Scene, Scenes};
use real_script::{ScriptEvent, ScriptEvents, ScriptFiles};

thread_local! {
    /// What was said in this test. Scripts run on the thread of the game.
    static SAID: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

struct Listener;

impl log::Log for Listener {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info
    }
    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) && record.target().starts_with("real_script") {
            let mark = if record.level() == log::Level::Error {
                "! "
            } else {
                ""
            };
            SAID.with(|said| said.borrow_mut().push(format!("{mark}{}", record.args())));
        }
    }
    fn flush(&self) {}
}

fn said() -> Vec<String> {
    SAID.with(|said| std::mem::take(&mut *said.borrow_mut()))
}

const FRAME: f32 = 1.0 / 60.0;

struct Game(App);

impl Game {
    /// A game with these scripts, or `None` without a .NET SDK.
    fn new(files: &[(&str, &str)], scene: &str) -> Option<Self> {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| {
            log::set_logger(&Listener).expect("the only one");
            log::set_max_level(log::LevelFilter::Info);
        });
        if !real_script::dotnet::can_compile() {
            eprintln!("skipped, because there is no .NET SDK");
            return None;
        }
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.add_plugin(real_runtime::plugin);
        let mut scripts = app.world.resource_mut::<ScriptFiles>();
        for (file, text) in files {
            scripts.set(format!("scripts/{file}"), *text);
        }
        let scene = Scene::from_ron(scene).expect("the scene is right");
        app.world
            .resource_mut::<Scenes>()
            .all
            .insert("scenes/Test.scene.ron".into(), scene);
        real_scene::change(&mut app.world, "scenes/Test.scene.ron").expect("the scene starts");
        said();
        Some(Self(app))
    }

    fn play(&mut self, seconds: f32) -> Vec<String> {
        for _ in 0..(seconds / FRAME).round() as usize {
            self.0.tick(FRAME);
        }
        said()
    }

    fn find(&mut self, name: &str) -> Entity {
        let mut all = self.0.world.query::<(Entity, &Name)>();
        let found = all
            .iter(&self.0.world)
            .find(|(_, other)| other.as_str() == name);
        found.unwrap_or_else(|| panic!("there is no {name}")).0
    }
}

#[test]
fn questions_copies_and_sounds_work_in_every_language() {
    let lua = r#"
        local Test = {}
        function Test:start()
            local ahead = vec(0, 0, -1)
            local hits = physics.raycast_all(vec(0, 0, 0), ahead)
            assert(#hits == 2 and hits[1].object == find("A") and hits[2].object.name == "B")
            assert(hits[1].normal.z == 1 and hits[1].collider == find("A"))
            assert(#physics.raycast_all(vec(0, 0, 0), ahead, { ignore = find("A"), distance = 11 }) == 1)
            assert(#physics.raycast_all(vec(0, 0, 0), ahead, { mask = 4294967294 }) == 0)
            local hit = physics.sweep(0.5, vec(0, 0, 0), ahead)
            assert(hit.object.name == "A" and math.abs(hit.distance - 4) < 0.05)
            assert(physics.sweep(vec(1, 1, 1), vec(3, 0, 0), ahead, { rotation = vec(0, 45, 0) }) == nil)
            local near = physics.overlap(vec(1, 1, 12), vec(0, 0, -5))
            assert(#near == 2, #near)
            assert(#find_with("Collider") == 2 and camera.pixels().x > 0)
            local a = find("A")
            local copy = a:copy(vec(9, 0, 0))
            assert(copy ~= a and copy.name == "A" and copy.position.x == 9 and #copy.children == 1)
            a.active = false
            assert(not a.active and find("Inside a") == copy.children[1])
            a.active = true
            assert(a.active and find("Speaker").playing == false)
            copy:destroy()
            print("lua is right")
        end
        return Test
    "#;
    let javascript = r#"
        export default class Test extends Script {
            start() {
                const ahead = vec(0, 0, -1);
                const check = (good, what) => { if (!good) throw new Error(what); };
                const hits = physics.raycastAll(vec(0, 0, 0), ahead);
                check(hits.length === 2 && hits[0].object === find("A") && hits[1].distance > 9, "raycast_all");
                const hit = physics.sweep(0.5, vec(0, 0, 0), ahead, { ignore: find("A") });
                check(hit.object.name === "B", "sweep");
                check(physics.overlap(1, vec(0, 0, -5), { sensors: false }).length === 1, "overlap");
                check(findWith("Collider").length === 2 && camera.pixels().y > 0, "find_with");
                const a = find("A");
                const copy = a.copy(vec(9, 0, 0), vec(0, 90, 0));
                check(copy.position.x === 9 && Math.abs(copy.rotation.y - 90) < 0.01, "copy");
                copy.destroy();
                a.active = false;
                check(!a.active && find("A") === copy, "active");
                a.active = true;
                find("Speaker").tune({ volume: 0.5, paused: true });
                check(!find("Speaker").playing, "tune");
                print("javascript is right");
            }
        }
    "#;
    let csharp = r#"
        public class Test : Script
        {
            public override void Start()
            {
                var ahead = new Vector(0, 0, -1);
                var hits = Physics.RaycastAll(Vector.Zero, ahead);
                var good = hits.Length == 2 && hits[0].Object == Find("A") && hits[0].Collider == Find("A");
                good &= Physics.Sweep(0.5f, Vector.Zero, ahead, ignore: Find("A"))?.Object.Name == "B";
                good &= Physics.Overlap(Vector.One, new Vector(0, 0, -5)).Length == 1;
                good &= Engine.FindWith("Collider").Length == 2 && Camera.Pixels().X > 0;
                var a = Find("A");
                var copy = a.Copy(new Vector(9, 0, 0));
                good &= copy.Position.X == 9 && copy.Children.Length == 1;
                copy.Destroy();
                a.Active = false;
                good &= !a.Active;
                a.Active = true;
                Find("Speaker").Tune(volume: 0.5f, paused: true);
                good &= !Find("Speaker").Playing;
                Print(good ? "csharp is right" : "csharp is wrong");
            }
        }
    "#;
    for (name, text) in [
        ("test.lua", lua),
        ("test.js", javascript),
        ("Test.cs", csharp),
    ] {
        let scene = r#"(version: 1, entities: [
            (name: Some("A"), components: {
                "Transform": (translation: (0, 0, -5)), "Collider": (shape: Box(size: (1, 1, 1))),
            }),
            (name: Some("Inside a"), parent: Some(0), components: { "Transform": () }),
            (name: Some("B"), components: {
                "Transform": (translation: (0, 0, -10)), "Collider": (shape: Box(size: (1, 1, 1))),
            }),
            (name: Some("Speaker"), components: { "AudioSource": (sound: "coin", paused: true) }),
            (name: Some("Test"), components: { "Transform": () }),
        ])"#;
        let Some(mut game) = Game::new(&[(name, text)], scene) else {
            return;
        };
        // Physics knows the colliders after its first step.
        game.play(0.1);
        let test = game.find("Test");
        let script = real_script::Script::new(format!("scripts/{name}"));
        let scripts = real_script::Scripts(vec![script]);
        game.0.world.entity_mut(test).insert(scripts);
        let language = name
            .replace("test.lua", "lua")
            .replace("test.js", "javascript");
        let language = language.replace("Test.cs", "csharp");
        assert_eq!(game.play(0.1), [format!("{language} is right")]);
    }
}

/// Scripts of objects that are not active rest, in every language.
#[test]
fn inactive_objects_rest_in_every_language() {
    let files = [
        ("count.lua", "local C = {} function C:update() print('x') end return C"),
        ("count.js", "export default class Count extends Script { update() { print('x') } }"),
        ("Count.cs", "public class Count : Script { public override void Update(float dt) => Print(\"x\"); }"),
        ("switch.lua", "local S = {} function S:off() find('Counter').active = false end
            function S:on() self.other.active = true end
            function S:start() self.other = find('Counter') end return S"),
    ];
    for file in ["count.lua", "count.js", "Count.cs"] {
        let scene = format!(
            r#"(version: 1, entities: [
            (name: Some("Counter"), components: {{ "Transform": () }}),
            (name: Some("Inside"), parent: Some(0), components: {{ "Scripts": [(file: "scripts/{file}")] }}),
            (name: Some("Switch"), components: {{ "Scripts": [(file: "scripts/switch.lua")] }}),
        ])"#
        );
        let Some(mut game) = Game::new(&files, &scene) else {
            return;
        };
        let send = |game: &mut Game, name: &'static str| {
            let target = game.find("Switch");
            let arguments = vec![];
            let event = ScriptEvent {
                target,
                name,
                arguments,
            };
            game.0.world.resource_mut::<ScriptEvents>().0.push(event);
            game.play(FRAME);
            game.play(FRAME * 3.0).len()
        };
        assert_eq!(game.play(FRAME * 3.0).len(), 3, "{file}");
        assert_eq!(send(&mut game, "off"), 0, "{file}");
        assert_eq!(send(&mut game, "on"), 3, "{file}");
    }
}

/// C# has the engine's own names only.
#[test]
fn scripts_for_other_engines_do_not_compile() {
    let script = "using UnityEngine;\npublic class Guest : MonoBehaviour { void Start() { } }";
    let scene = r#"(version: 1, entities: [
        (name: Some("Guest"), components: { "Scripts": [(file: "scripts/Guest.cs")] }),
    ])"#;
    let Some(mut game) = Game::new(&[("Guest.cs", script)], scene) else {
        return;
    };
    let told = game.play(0.1).join("\n");
    assert!(told.contains("! scripts/Guest.cs:1: "), "{told}");
    assert!(told.contains("CS0246"), "{told}");
}

/// A model of geometry nodes takes new values, and tells them.
#[test]
fn values_of_geometry_nodes_change_in_every_language() {
    const FENCE: &str = "
## Variables
- height: number = 1
- wood: text = \"#8a5a2b\"
- open: yes or no = false
- size: place = [1, 1, 1]
- path: curve = [[0, 0, 0], [1, 0, 0]]

## Steps
- post = box(size: size * height)
- result(shape: paint(shape: join shapes(shape_1: post, shape_2: tube(curve: path)), color: wood))
";
    let lua = r##"
        local T = {}
        function T:start()
            local fence = find("Fence")
            assert(fence:get_geometry("height") == 3 and fence:get_geometry("open") == false)
            fence:set_geometry("height", 2)
            fence:set_geometry("wood", "#ffffff")
            fence:set_geometry("open", true)
            fence:set_geometry("size", vec(1, 2, 1))
            fence:set_geometry("path", { vec(0, 0, 0), vec(0, 0, 5) })
            assert(fence:get_geometry("height") == 2 and fence:get_geometry("open"))
            assert(fence:get_geometry("size").y == 2 and fence:get_geometry("path")[2].z == 5)
            fence:set_geometry("wood")
            assert(fence:get_geometry("wood") == "#8a5a2b")
            local function wrong(what, ...)
                local good, error = pcall(fence.set_geometry, fence, ...)
                assert(not good and tostring(error):find(what, 1, true), tostring(error))
            end
            wrong("there is no variable `hight`, only `height`", "hight", 1)
            wrong("`height`: this value has to be a number, not text", "height", "2")
            wrong("`height`: this value has to be a number, not a number without an end", "height", 1 / 0)
            wrong("`path`: this value has to be a list of vectors", "path", { 1, 2 })
            assert(not pcall(self.entity.get_geometry, self.entity, "height"))
            print("right")
        end
        return T
    "##;
    let typescript = r##"
        export default class T extends Script {
            start() {
                const fence = find("Fence")!;
                if (fence.getGeometry("height") !== 3) throw new Error("before");
                fence.setGeometry("height", 2);
                fence.setGeometry("wood", "#ffffff");
                fence.setGeometry("open", true);
                fence.setGeometry("size", vec(1, 2, 1));
                fence.setGeometry("path", [vec(0, 0, 0), vec(0, 0, 5)]);
                fence.setGeometry("wood");
                const path: Vector[] = fence.getGeometry("path");
                if (path.length !== 2 || path[1].z !== 5) throw new Error("path");
                if (fence.getGeometry("wood") !== "#8a5a2b") throw new Error("wood");
                print("right");
            }
        }
    "##;
    let csharp = r##"
        public class T : Script
        {
            public override void Start()
            {
                var fence = Find("Fence");
                var good = fence.GetGeometry("height").Number == 3;
                fence.SetGeometry("height", 2);
                fence.SetGeometry("wood", "#ffffff");
                fence.SetGeometry("open", true);
                fence.SetGeometry("size", new Vector(1, 2, 1));
                fence.SetGeometry("path", new[] { Vector.Zero, new Vector(0, 0, 5) });
                fence.SetGeometry("wood");
                good &= fence.GetGeometry("open").Bool && fence.GetGeometry("size").Vector.Y == 2;
                good &= fence.GetGeometry("path")[1].Vector.Z == 5 && fence.GetGeometry("wood").Text == "#8a5a2b";
                Print(good ? "right" : "wrong");
            }
        }
    "##;
    let steps = "
## Steps
- on start
  - fence = find(name: \"Fence\")
  - fence:set_geometry(name: \"height\", value: 2)
  - fence:set_geometry(name: \"open\", value: true)
  - fence:set_geometry(name: \"size\", value: [1, 2, 1])
  - fence:set_geometry(name: \"path\", value: list([0, 0, 0], [0, 0, 5]))
  - print(value: \"right\")
";
    let catalogue = {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.add_plugin(real_runtime::plugin);
        real_script::nodes::Catalogue::new(app.world.resource::<real_script::ScriptApi>())
    };
    let steps = real_script::nodes::from_markdown(steps, &catalogue).unwrap();
    let steps = steps.graph.write();
    for (name, text) in [
        ("t.lua", lua),
        ("t.ts", typescript),
        ("T.cs", csharp),
        ("t.nodes.ron", &*steps),
    ] {
        let scene = r#"(version: 1, entities: [
            (name: Some("Fence"), components: {
                "GeometryNodes": (file: "fence.geometry.ron", settings: {"height": Number(3.0)}),
            }),
            (name: Some("Test"), components: { "Transform": () }),
        ])"#;
        let Some(mut game) = Game::new(&[(name, text)], scene) else {
            return;
        };
        let world = &mut game.0.world;
        let graph = real_geometry::from_markdown(FENCE).unwrap().graph;
        let mut graphs = world.resource_mut::<Assets<real_geometry::Graph>>();
        graphs.add_named("fence.geometry.ron", graph);
        game.play(0.1);
        let (test, fence) = (game.find("Test"), game.find("Fence"));
        let script = real_script::Script::new(format!("scripts/{name}"));
        let scripts = real_script::Scripts(vec![script]);
        game.0.world.entity_mut(test).insert(scripts);
        assert_eq!(game.play(0.1), ["right"], "{name}");
        // And the model is another one: 2 by 4 by 2 meters, with a tube of 5.
        let world = &game.0.world;
        let parts = world.get::<Children>(fence).unwrap();
        let shown = world.get::<MeshRenderer>(parts[0]).unwrap();
        let mesh = world.resource::<Assets<Mesh>>().get(shown.mesh).unwrap();
        let most = |axis: usize| {
            let places = mesh.vertices.iter().map(|vertex| vertex.position[axis]);
            places.fold(0.0_f32, f32::max)
        };
        assert!((most(1) - 2.0).abs() < 0.01, "{name}: {}", most(1));
        assert!((most(2) - 5.0).abs() < 0.01, "{name}: {}", most(2));
    }
}
