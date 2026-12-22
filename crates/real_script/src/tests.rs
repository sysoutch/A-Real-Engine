use std::sync::Mutex;

use super::*;

/// What scripts report through `note(…)`.
#[derive(Resource, Default)]
struct Notes(Mutex<Vec<String>>);

fn app(files: &[(&str, &str)]) -> App {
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

fn write(app: &mut App, name: &str, text: &str) {
    app.world.resource_mut::<ScriptFiles>().set(name, text);
}

fn add(app: &mut App, name: &str, file: &str) -> Entity {
    let scripts = Scripts(vec![Script::new(file)]);
    let name = Name::new(name.to_string());
    app.world.spawn((name, Transform::default(), scripts)).id()
}

fn notes(app: &mut App) -> Vec<String> {
    std::mem::take(&mut *app.world.resource::<Notes>().0.lock().unwrap())
}

fn x(app: &App, entity: Entity) -> f32 {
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
