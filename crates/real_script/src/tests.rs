use std::cell::RefCell;
use std::sync::Mutex;

use super::*;

thread_local! {
    /// What was logged by this test, and by which object.
    static SAID: RefCell<Vec<(Option<Entity>, String)>> = const { RefCell::new(Vec::new()) };
}

/// Shows what scripts complain about when a test fails.
struct Said;

impl log::Log for Said {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        println!("{}: {}", record.level(), record.args());
        SAID.with_borrow_mut(|said| said.push((speaker(), record.args().to_string())));
    }

    fn flush(&self) {}
}

pub(crate) fn listen() {
    if log::set_logger(&Said).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
}

/// What scripts report through `note(…)`.
#[derive(Resource, Default)]
struct Notes(Mutex<Vec<String>>);

pub(crate) fn app(files: &[(&str, &str)]) -> App {
    let mut app = App::new();
    app.add_plugin(real_scene::plugin).add_plugin(plugin);
    app.insert_resource(Notes::default());
    app.world
        .resource_mut::<ScriptApi>()
        .function("note", "text", "For tests", |world, args| {
            let notes = world.resource::<Notes>();
            notes.0.lock().unwrap().push(args.text(0)?.into());
            Ok(())
        });
    for (name, text) in files {
        write(&mut app, name, text);
    }
    app
}

pub(crate) fn write(app: &mut App, name: &str, text: &str) {
    app.world.resource_mut::<ScriptFiles>().set(name, text);
}

pub(crate) fn add(app: &mut App, name: &str, file: &str) -> Entity {
    let scripts = Scripts(vec![Script::new(file)]);
    let name = Name::new(name.to_string());
    app.world.spawn((name, Transform::default(), scripts)).id()
}

pub(crate) fn notes(app: &mut App) -> Vec<String> {
    std::mem::take(&mut *app.world.resource::<Notes>().0.lock().unwrap())
}

pub(crate) fn x(app: &App, entity: Entity) -> f32 {
    app.world.get::<Transform>(entity).unwrap().translation.x
}

#[test]
fn scripts_move_objects_and_talk_to_each_other() {
    let mut app = app(&[
        (
            "scripts/mover.lua",
            r#"
            local util = require("util")
            local Mover = { speed = 2, path = {} }
            function Mover:start()
                self.path[1] = self.entity.name
                self:after(0.5, function() note("after " .. self.path[1]) end)
                self:task(function()
                    wait(0.25)
                    note("waited")
                end)
            end
            function Mover:update(dt)
                self.entity.position = self.entity.position + util.right * self.speed * dt
                if find("b") then find("b"):send("hello", self.entity) end
            end
            return Mover
            "#,
        ),
        ("scripts/util.lua", "return { right = vec(1, 0, 0) }"),
        (
            "scripts/other.lua",
            r#"
            local Other = {}
            function Other:hello(from)
                assert(from == find("a") and from:script("mover").speed == 4)
                note("hello")
                self.entity:destroy()
            end
            return Other
            "#,
        ),
    ]);
    let a = add(&mut app, "a", "scripts/mover.lua");
    app.world.get_mut::<Scripts>(a).unwrap().0[0]
        .values
        .insert("speed".into(), Property::Number(4.0));
    let b = add(&mut app, "b", "scripts/other.lua");
    app.tick(0.125);
    assert_eq!(notes(&mut app), ["hello"]);
    assert!(app.world.get_entity(b).is_err());
    for _ in 0..7 {
        app.tick(0.125);
    }
    assert_eq!(notes(&mut app), ["waited", "after a"]);
    assert_eq!(x(&app, a), 4.0);
}

#[test]
fn messages_know_the_object_that_they_are_from() {
    if !has_dotnet() {
        return;
    }
    listen();
    let mut app = app(&[
        ("scripts/a.lua", "local A = {}\nfunction A:start() print('lua') end\nfunction A:update() error('oh') end\nreturn A"),
        ("scripts/b.js", "export default class extends Script { start() { print('js'); console.warn('careful'); } update() { throw new Error('oh'); } }"),
        ("scripts/C.cs", "using RealEngine;\npublic class C : Script { public override void Start() => Print(\"c#\"); public override void Update(float delta) => throw new System.Exception(\"oh\"); }"),
    ]);
    let files = ["scripts/a.lua", "scripts/b.js", "scripts/C.cs"];
    let objects = files.map(|file| add(&mut app, "Speaker", file));
    // C# is compiled beside the game.
    for _ in 0..600 {
        app.tick(0.1);
        let said =
            SAID.with_borrow(|said| said.iter().filter(|(_, text)| text.contains("oh")).count());
        if said == files.len() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let said = SAID.take();
    let by = |object: Entity| -> Vec<&str> {
        let own = said.iter().filter(|(speaker, _)| *speaker == Some(object));
        own.map(|(_, text)| text.lines().next().unwrap_or(""))
            .collect()
    };
    let [lua, js, cs] = objects.map(by);
    assert!(
        lua[0] == "lua" && lua[1].contains("oh") && lua.len() == 2,
        "{lua:?}"
    );
    assert!(
        js[..2] == ["js", "careful"] && js[2].contains("oh"),
        "{js:?}"
    );
    assert!(cs[0] == "c#" && cs[1].contains("oh"), "{cs:?}");
}

#[test]
fn a_broken_script_stops_alone_until_it_is_fixed() {
    let good = "local G = {} function G:update(dt) \
        self.entity.position = self.entity.position + vec(1) end return G";
    let mut app = app(&[
        ("good.lua", good),
        (
            "bad.lua",
            "local B = { count = 0 } function B:update()\nself.count = self.count + 1\n\
             note('bad')\nself.nothing.x = 1 end return B",
        ),
        (
            "loop.lua",
            "local L = {} function L:update() while true do pcall(error) end end return L",
        ),
        ("syntax.lua", "local = 5"),
    ]);
    let before = add(&mut app, "before", "good.lua");
    for file in ["bad.lua", "loop.lua", "syntax.lua", "missing.lua"] {
        add(&mut app, file, file);
    }
    let after = add(&mut app, "after", "good.lua");
    for _ in 0..3 {
        app.tick(0.01);
    }
    assert_eq!((x(&app, before), x(&app, after)), (3.0, 3.0));
    assert_eq!(notes(&mut app), ["bad"]);

    // The object keeps its state, and what is wrong now does not replace it.
    let fixed = "local B = {} function B:update() note('count ' .. self.count) end return B";
    write(&mut app, "bad.lua", fixed);
    app.tick(0.01);
    write(&mut app, "bad.lua", "oops(");
    app.tick(0.01);
    assert_eq!(notes(&mut app), ["count 1", "count 1"]);
}

#[test]
fn mistakes_name_the_line_and_the_computer_is_out_of_reach() {
    let mut app = app(&[(
        "a.lua",
        r#"
        local A = {}
        function A:start()
            local function problem(run)
                local _, text = pcall(run)
                note(tostring(text))
            end
            problem(function() input.key("nothing") end)
            problem(function() self.entity.position = 5 end)
            problem(function() self.entity.spped = 5 end)
            problem(function() self.entity:turn() end)
            note(tostring(io or os or debug or load or package))
            note(tostring(vec(1, 2, 3) == vec(1, 2, 3)))
        end
        return A
        "#,
    )]);
    add(&mut app, "a", "a.lua");
    app.tick(0.01);
    assert_eq!(
        notes(&mut app),
        [
            "a.lua:8: there is no key named `nothing`",
            "a.lua:9: argument 1 should be a vector, not a number",
            "a.lua:10: objects have no `spped`. Keep your own values in self",
            "a.lua:11: argument 1 should be a vector, not nil",
            "nil",
            "true",
        ]
    );
}

#[test]
fn the_editor_sees_the_settings_of_a_script() {
    let text = "local A = { speed = 5, name = 'x', at = vec(1, 2), _private = 1, list = {} } \
        function A:update() end return A";
    let mut app = app(&[("a.lua", text), ("b.lua", "return 5")]);
    assert_eq!(
        properties(&mut app.world, "a.lua").unwrap(),
        [
            ("speed".into(), Property::Number(5.0)),
            ("name".into(), Property::Text("x".into())),
            ("at".into(), Property::Vector(Vec3::new(1.0, 2.0, 0.0))),
        ]
    );
    assert!(properties(&mut app.world, "b.lua").is_err());
    write(&mut app, "b.lua", "return { fast = true }");
    assert_eq!(
        properties(&mut app.world, "b.lua").unwrap(),
        [("fast".into(), Property::Bool(true))]
    );
}

#[test]
fn spawned_objects_can_be_used_at_once_and_scenes_can_change() {
    let mut app = app(&[
        (
            "maker.lua",
            r#"
            local M = {}
            function M:start()
                local new = spawn({ name = "new", Scripts = { { file = "made.lua" } } }, vec(3))
                new:script("made").size = 7
                assert(new:get("Transform").translation == vec(3))
                self:after(0.02, function() scene.load("two") end)
            end
            return M
            "#,
        ),
        (
            "made.lua",
            "local M = { size = 1 } function M:start() note('size ' .. self.size) end return M",
        ),
    ]);
    let two = r#"(version: 1, entities: [(name: Some("second"))])"#;
    let two = real_scene::Scene::from_ron(two).unwrap();
    let mut scenes = app.world.resource_mut::<real_scene::Scenes>();
    scenes.all.insert("scenes/two.scene.ron".into(), two);
    add(&mut app, "maker", "maker.lua");
    for _ in 0..4 {
        app.tick(0.01);
    }
    let names: Vec<String> = app
        .world
        .query::<&Name>()
        .iter(&app.world)
        .map(|name| name.to_string())
        .collect();
    assert_eq!(names, ["second"]);
    assert_eq!(notes(&mut app), ["size 7"]);
}

#[test]
fn a_scene_adds_another_one() {
    let mut app = app(&[
        (
            "adds.lua",
            r#"
            local A = {}
            function A:start()
                note(table.concat(scene.names(), " "))
                local kept = scene.add("room", vec(5, 0, 0))
                note(#kept .. " " .. kept[1].name .. " " .. kept[1].children[1].world_position.x)
                -- One that is only looked at never plays.
                for _, object in ipairs(scene.add("room")) do object:destroy() end
                note(tostring(pcall(scene.add, "attic")))
            end
            return A
            "#,
        ),
        (
            "lamp.lua",
            "local L = {} function L:start() note('lamp') end return L",
        ),
    ]);
    let room = r#"(version: 1, entities: [
        (name: Some("room"), components: {"Transform": (translation: (1, 0, 0))}),
        (name: Some("lamp"), parent: Some(0), components: {
            "Transform": (translation: (2, 0, 0)), "Scripts": [(file: "lamp.lua")],
        }),
        (name: Some("rug")),
    ])"#;
    let room = real_scene::Scene::from_ron(room).unwrap();
    let mut scenes = app.world.resource_mut::<real_scene::Scenes>();
    scenes.all.insert("scenes/room.scene.ron".into(), room);
    add(&mut app, "adds", "adds.lua");
    for _ in 0..3 {
        app.tick(0.01);
    }
    assert_eq!(
        notes(&mut app),
        ["scenes/room.scene.ron", "2 room 8.0", "false", "lamp"]
    );
}

#[test]
fn scripts_read_and_change_the_quality() {
    let mut app = app(&[(
        "q.lua",
        r#"
        local Q = {}
        function Q:start()
            note(quality.get() .. " " .. tostring(quality.is_auto()))
            quality.set("Low")
            quality.auto(true)
            note(quality.get() .. " " .. tostring(quality.is_auto()))
            local _, text = pcall(function() quality.set("best") end)
            note(tostring(text))
            local _, text = pcall(function() quality.auto("yes") end)
            note(tostring(text))
            note(quality.part("shadows"))
            quality.set_part("shadows", "ultra")
            note(quality.part("shadows"))
            quality.set_part("shadows", "auto")
            note(quality.part("shadows"))
            local _, text = pcall(quality.set_part, "glow", "medium")
            note(tostring(text))
            quality.auto(false)
            quality.set_part("resolution", "low")
            note(tostring(quality.resolution()))
            quality.auto(true)
        end
        return Q
        "#,
    )]);
    add(&mut app, "q", "q.lua");
    app.tick(0.01);
    assert_eq!(
        notes(&mut app),
        [
            "high false",
            "low true",
            "q.lua:8: there is no quality named `best`. Use lowest, low, medium, high or ultra",
            "q.lua:10: argument 1 should be true or false, not text",
            "low",
            "ultra",
            "low",
            "glow cannot be `medium`. Use auto, off, high",
            "0.5",
        ]
    );
    let quality = *app.world.resource::<Quality>();
    assert_eq!(quality.level, QualityLevel::Low);
    assert!(quality.auto_tune);
}

#[test]
fn scripts_turn_the_whole_screen_on_and_off() {
    let mut app = app(&[(
        "scripts/screen.lua",
        r#"
        local Screen = {}
        function Screen:update(dt)
            note(tostring(display.full_screen()))
            if input.key_pressed("F11") then display.set_full_screen(not display.full_screen()) end
        end
        return Screen
        "#,
    )]);
    add(&mut app, "Screen", "scripts/screen.lua");
    app.tick(0.1);
    app.world
        .resource_mut::<Input>()
        .set_key(KeyCode::F11, true);
    app.tick(0.1);
    assert!(app.world.resource::<WindowState>().fullscreen);
    // The player left it.
    app.world.resource_mut::<WindowState>().fullscreen = false;
    app.tick(0.1);
    assert_eq!(notes(&mut app), ["false", "false", "false"]);
}

#[test]
fn scripts_read_and_change_the_style() {
    let mut app = app(&[(
        "s.lua",
        r#"
        local S = {}
        function S:start()
            note(style.get())
            style.set("low poly")
            note(style.get())
            local _, text = pcall(function() style.set("cubist") end)
            note(tostring(text))
            style.set_ascii(not style.is_ascii())
        end
        return S
        "#,
    )]);
    add(&mut app, "s", "s.lua");
    app.tick(0.01);
    assert_eq!(
        notes(&mut app),
        [
            "stylized",
            "low poly",
            "s.lua:7: there is no style named `cubist`. Use stylized, low poly or pixel art",
        ]
    );
    assert_eq!(*app.world.resource::<ArtStyle>(), ArtStyle::LowPoly);
    assert!(app.world.resource::<Ascii>().0);
}

#[test]
fn scripts_find_the_surface_of_water() {
    let mut app = app(&[(
        "w.lua",
        r#"
        local W = {}
        function W:start()
            local height = water.height(vec(1, 5, 1))
            note(tostring(height > 1.8 and height < 2.2))
            note(tostring(water.height(vec(50, 0, 0))))
        end
        return W
        "#,
    )]);
    let mesh = Mesh::plane(10.0, 2);
    let mesh = app.world.resource_mut::<Assets<Mesh>>().add(mesh);
    let water = Material::water();
    let material = app.world.resource_mut::<Assets<Material>>().add(water);
    let place = Transform::from_xyz(0.0, 2.0, 0.0);
    app.world.spawn((
        MeshRenderer { mesh, material },
        GlobalTransform(Mat4::from_translation(place.translation)),
        place,
    ));
    add(&mut app, "w", "w.lua");
    app.tick(0.01);
    assert_eq!(notes(&mut app), ["true", "nil"]);
}

/// Computers without .NET skip the tests of C#.
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
pub(crate) fn has_dotnet() -> bool {
    let found = dotnet::can_compile();
    if !found {
        eprintln!("skipped, because there is no .NET SDK");
    }
    found
}

#[test]
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
fn csharp_does_what_lua_does_and_both_talk_to_each_other() {
    if !has_dotnet() {
        return;
    }
    let mut app = app(&[
        (
            "scripts/big mover.cs",
            r#"
            public class BigMover : Script
            {
                public float speed = 2;
                public string title = "x";
                public Vector at = new(1, 2);
                public List<int> list = [];
                int hidden;

                public override void Start()
                {
                    After(0.5f, () => Call("note", "after " + Entity.Name));
                    Run(Steps());
                    Find("b").Send("Hello", Entity, 5.5);
                    Find("c").Script<Other>().Count += 2;
                    Find("c").Send("Greet", "hi");
                    var made = Spawn(new { name = "made", Scripts = new[] { new { file = "scripts/other.cs" } } }, new Vector(3, 0));
                    made.Script<Other>().Count = 7;
                    try { Input.Key("nothing"); }
                    catch (ScriptException problem) { Call("note", problem.Message); }
                    Quality.Set("medium");
                    Quality.Auto(true);
                    try { Quality.Set("best"); }
                    catch (ScriptException problem) { Call("note", problem.Message); }
                    Call("note", $"quality {Quality.Get()} {Quality.IsAuto()}");
                    Style.Set("low poly");
                    Call("note", $"style {Style.Get()}");
                }
                IEnumerator Steps()
                {
                    yield return 0.25f;
                    Call("note", "waited");
                }
                public override void Update(float dt) =>
                    Entity.Position += Vector.Right * speed * dt;
                void OnAnswer(string text, float number) => Call("note", $"{text} {number}");
            }
            "#,
        ),
        (
            "scripts/other.cs",
            r#"
            public class Other : Script
            {
                public int Count;
                public override void Start() => Call("note", $"{Entity} {Count} {Entity.Position.X}");
                void Greet(string text) => Call("note", text);
            }
            "#,
        ),
        (
            "scripts/b.lua",
            r#"
            local B = {}
            function B:hello(from, number)
                note("hello " .. number)
                from:send("on_answer", "yes", 1.5)
            end
            return B
            "#,
        ),
    ]);
    let a = add(&mut app, "a", "scripts/big mover.cs");
    app.world.get_mut::<Scripts>(a).unwrap().0[0]
        .values
        .insert("speed".into(), Property::Number(4.0));
    add(&mut app, "b", "scripts/b.lua");
    add(&mut app, "c", "scripts/other.cs");
    for _ in 0..8 {
        app.tick(0.125);
    }
    let mut notes = notes(&mut app);
    notes.sort();
    let mut wanted = [
        "after a",
        "c 2 0",
        "hello 5.5",
        "hi",
        "made 7 3",
        "quality medium True",
        "style low poly",
        "there is no key named `nothing`",
        "there is no quality named `best`. Use lowest, low, medium, high or ultra",
        "waited",
        "yes 1.5",
    ];
    wanted.sort();
    assert_eq!(notes, wanted);
    assert_eq!(x(&app, a), 4.0);
    assert_eq!(
        properties(&mut app.world, "scripts/big mover.cs").unwrap(),
        [
            ("speed".into(), Property::Number(2.0)),
            ("title".into(), Property::Text("x".into())),
            ("at".into(), Property::Vector(Vec3::new(1.0, 2.0, 0.0))),
        ]
    );
}

#[test]
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
fn csharp_keeps_its_state_when_it_changes_and_names_the_line_of_mistakes() {
    if !has_dotnet() {
        return;
    }
    let version = |usual: i32, update: &str| {
        format!(
            "public class Counter : Script {{
                class Bag {{ public List<Mode> modes = []; }}
                enum Mode {{ Calm, Wild }}
                static int all;
                public int step = {usual};
                public int kept = 1;
                int count;
                Bag bag = new();
                Counter self;
                public override void Start() {{ kept = 5; self = this; bag.modes.Add(Mode.Wild); }}
                public override void Reloaded() => Call(\"note\", $\"{{self == this}} {{bag.modes[0]}}\");
                public override void Update(float dt) {{
                    count++; all++;
                    {update}
                }}
            }}"
        )
    };
    let show = "Call(\"note\", $\"{count == all} {count > 2} {step} {kept}\");";
    let mut app = app(&[("counter.cs", &version(1, ""))]);
    add(&mut app, "a", "counter.cs");
    app.tick(0.01);
    app.tick(0.01);

    // What is wrong does not replace what works.
    let build = |app: &mut App, text: &str| {
        write(app, "counter.cs", text);
        dotnet::build(vec![("counter.cs".into(), text.into())]).result(true)
    };
    let problems = build(&mut app, &version(1, "oops")).unwrap().unwrap_err();
    assert!(problems[0].starts_with("counter.cs:14: "), "{problems:?}");
    app.tick(0.01);

    build(&mut app, &version(2, show)).unwrap().unwrap();
    app.tick(0.01);
    assert_eq!(notes(&mut app), ["True Wild", "True True 2 5"]);

    // A mistake only stops the script that made it.
    let wrong = "Call(\"note\", \"once\");\nEntity none = null; none.Destroy();";
    build(&mut app, &version(2, wrong)).unwrap().unwrap();
    app.tick(0.01);
    app.tick(0.01);
    assert_eq!(notes(&mut app), ["True Wild", "once"]);
}

#[test]
fn tweens_go_from_0_to_1_and_end() {
    let mut app = app(&[(
        "scripts/tween.lua",
        r#"
        local Tween = {}
        function Tween:start()
            self:tween(0.5, function(part)
                self.entity.position = vec(part * 10, 0, 0)
            end, { ease = "linear", done = function() note("done") end })
            for _, ease in ipairs({ "smooth", "in", "out", "back", "bounce" }) do
                local last
                self:tween(0.5, function(part) last = part end, {
                    ease = ease,
                    done = function() assert(last == 1) end,
                })
            end
            assert(not pcall(function() self:tween(1, print, { ease = "wrong" }) end))
        end
        return Tween
        "#,
    )]);
    let entity = add(&mut app, "Tween", "scripts/tween.lua");
    let places = [0; 6].map(|_| {
        app.tick(0.125);
        x(&app, entity)
    });
    assert!(places.is_sorted() && places.contains(&5.0), "{places:?}");
    assert_eq!(places[5], 10.0);
    assert_eq!(notes(&mut app), ["done"]);
}

#[test]
fn values_are_kept_for_the_next_time() {
    let folder = std::env::temp_dir().join(format!("real_saves_{}", std::process::id()));
    let play = |code: &str| {
        let script = format!("local Test = {{}}\nfunction Test:start()\n{code}\nend\nreturn Test");
        let mut app = app(&[("scripts/test.lua", &script)]);
        let store = real_scene::SaveStore::new(&folder);
        app.insert_resource(crate::Saves::new(Some(store)));
        add(&mut app, "Test", "scripts/test.lua");
        app.tick(0.01);
        notes(&mut app)
    };
    let first = r#"
        assert(save.read("best") == nil)
        save.write("best", 12.5)
        save.write("place", { at = vec(1, 2, 3), done = { true, "Größe" } })
        note(tostring(save.read("best")))
        assert(not pcall(save.write, "me", self.entity))
        assert(not pcall(save.write, "../outside", 1))
    "#;
    assert_eq!(play(first), ["12.5"]);
    let second = r#"
        local place = save.read("place")
        note(save.read("best") .. " " .. place.at.z .. " " .. place.done[2])
        save.write("best", nil)
    "#;
    assert_eq!(play(second), ["12.5 3.0 Größe"]);
    assert_eq!(play("note(tostring(save.read('best')))"), ["nil"]);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn scripts_change_the_values_of_shader_files() {
    let mut app = app(&[(
        "scripts/glass.lua",
        r##"
        local Glass = {}
        function Glass:start()
            self.entity:set_shader("fill", 0.25)
            self.entity:set_shader("tint", "#ff0000")
            self.entity:set_shader("way", {1, 2})
            note("fill " .. self.entity:get_shader("fill"))
            note("tint " .. #self.entity:get_shader("tint"))
            material.set("glass", "fill", 0.75)
            note("material " .. material.get("glass", "fill"))
            self.entity:set_shader("fill")
            note("again " .. self.entity:get_shader("fill"))
            for _, wrong in ipairs({
                function() self.entity:set_shader("full", 1) end,
                function() self.entity:set_shader("fill", "red") end,
                function() material.set("stone", "fill", 1) end,
            }) do
                local _, problem = pcall(wrong)
                note(tostring(problem))
            end
        end
        return Glass
        "##,
    )]);
    let world = &mut app.world;
    let shader = Shader::new(
        "value fill: f32 = 0.5;\nvalue tint: color;\nvalue way: vec2;\n\
         fn surface(at: Place, look: Look) -> Look { return look; }",
    );
    assert_eq!(shader.problem, None);
    let shader = world.resource_mut::<Assets<Shader>>().add(shader);
    let material = Material {
        shader: Some(shader),
        ..Material::lit(Vec4::ONE)
    };
    let mut materials = world.resource_mut::<Assets<Material>>();
    let material = materials.add_named("materials/glass.material.ron", material);
    let mesh = world
        .resource_mut::<Assets<Mesh>>()
        .add(Mesh::cuboid(Vec3::ONE));
    let glass = add(&mut app, "Glass", "scripts/glass.lua");
    // The mesh is inside, as in a model.
    let part = app
        .world
        .spawn((MeshRenderer { mesh, material }, ChildOf(glass)))
        .id();
    app.tick(0.1);
    let notes = notes(&mut app);
    assert_eq!(
        notes[..4],
        ["fill 0.25", "tint 4", "material 0.75", "again 0.75"]
    );
    assert!(notes[4].contains("only `fill`, `tint`, `way`"), "{notes:?}");
    assert!(notes[5].contains("a number, not text"), "{notes:?}");
    assert!(notes[6].contains("no material named `stone`"), "{notes:?}");
    let values = &app.world.get::<ShaderValues>(part).unwrap().0;
    assert_eq!(values["way"].numbers(), [1.0, 2.0]);
    assert_eq!(values["tint"].numbers(), [1.0, 0.0, 0.0, 1.0]);
    assert!(!values.contains_key("fill"));
}
