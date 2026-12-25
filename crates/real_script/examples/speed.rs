//! Measures 1000 objects that each run a typical script, in Lua, JavaScript and made
//! of nodes, and one large script of 500 nodes next to the same in Lua:
//! `cargo run --release -p real_script --example speed`.

use std::time::Instant;

use real_engine::prelude::*;
use real_script::nodes::{mistakes, to_text, Catalogue, Graph, TextLanguage};
use real_script::{Script, ScriptApi, ScriptFiles, Scripts};

const OBJECTS: usize = 1000;
const FRAMES: u32 = 120;

const CIRCLE: &str = r#"(
    variables: [(name: "speed", kind: Number, usual: Some(Number(2.0)))],
    nodes: {
        1: (kind: "on frame", next: {"then": 2}),
        2: (kind: "move", with: {"by": From(3, "result")}),
        3: (kind: "times place", with: {"place": From(4, "result"), "by": From(9, "result")}),
        4: (kind: "normalized", with: {"place": From(5, "result")}),
        5: (kind: "place", with: {"x": From(6, "result"), "y": From(7, "x")}),
        6: (kind: "multiply", with: {"a": From(7, "y"), "b": Number(-1.0)}),
        7: (kind: "split place", with: {"place": From(8, "result")}),
        8: (kind: "object.position"),
        9: (kind: "multiply", with: {"a": From(1, "seconds"), "b": From(10, "value")}),
        10: (kind: "get", of: "speed"),
    },
)"#;

/// 100 times five nodes: something is worked out, compared and kept.
fn large() -> String {
    let mut nodes = String::from("1: (kind: \"on frame\", next: {\"then\": 2}),");
    for part in 0..100 {
        let id = 2 + part * 5;
        let [sum, times, get, more] = [1, 2, 3, 4].map(|step| id + step);
        let next = id + 5;
        let next = match part {
            99 => String::new(),
            _ => format!(", next: {{\"then\": {next}}}"),
        };
        nodes += &format!(
            r#"{id}: (kind: "set", of: "a", with: {{"value": From({sum}, "result")}}{next}),
            {sum}: (kind: "add", with: {{"a": From({times}, "result"), "b": From({more}, "result")}}),
            {times}: (kind: "multiply", with: {{"a": From({get}, "value"), "b": Number(0.5)}}),
            {get}: (kind: "get", of: "a"),
            {more}: (kind: "larger of", with: {{"a": From(1, "seconds"), "b": Number(1.0)}}),"#
        );
    }
    format!(
        "(variables: [(name: \"a\", kind: Number, usual: Some(Number(1.0)))], nodes: {{{nodes}}})"
    )
}

fn main() {
    let scripts = [
        (
            "one that does nothing",
            "s.lua",
            "local S = {} function S:update(dt) self.time = (self.time or 0) + dt end return S",
        ),
        (
            "one that moves in a circle",
            "s.lua",
            "local S = { speed = 2 } function S:update(dt)
                local entity = self.entity
                local place = entity.position
                local way = vec(-place.y, place.x):normalized()
                entity.position = place + way * self.speed * dt
            end return S",
        ),
        (
            "one that does nothing",
            "s.js",
            "export default class S extends Script {
                time = 0;
                update(dt) { this.time += dt; }
            }",
        ),
        (
            "one that moves in a circle",
            "s.js",
            "export default class S extends Script {
                speed = 2;
                update(dt) {
                    const { entity } = this;
                    const place = entity.position;
                    const way = vec(-place.y, place.x).normalized();
                    entity.position = place.plus(way.times(this.speed * dt));
                }
            }",
        ),
    ];
    let catalogue = Catalogue::new(&{
        let mut app = App::new();
        app.add_plugin(real_scene::plugin)
            .add_plugin(real_script::plugin);
        app.world.remove_resource::<ScriptApi>().unwrap()
    });
    let large = large();
    let same = |text: &str| {
        let graph = Graph::read(text).unwrap();
        for mistake in mistakes(&graph, &catalogue) {
            eprintln!("node {}: {}", mistake.node, mistake.text);
        }
        to_text(&graph, &catalogue, "s.nodes.ron", TextLanguage::Lua)
    };
    let (circle_lua, large_lua) = (same(CIRCLE), same(&large));
    let mut scripts = scripts.to_vec();
    scripts.push(("one that moves in a circle", "s.nodes.ron", CIRCLE));
    scripts.push(("the same nodes as Lua", "s.lua", &circle_lua));
    scripts.push(("500 nodes", "s.nodes.ron", &large));
    scripts.push(("the same 500 nodes as Lua", "s.lua", &large_lua));
    for (name, file, text) in scripts {
        let mut app = App::new();
        app.add_plugin(real_scene::plugin)
            .add_plugin(real_script::plugin);
        app.world.resource_mut::<ScriptFiles>().set(file, text);
        for index in 0..OBJECTS {
            app.world.spawn((
                Transform::from_xyz(1.0 + index as f32, 0.0, 0.0),
                Scripts(vec![Script::new(file)]),
            ));
        }
        app.tick(0.01);
        let start = Instant::now();
        for _ in 0..FRAMES {
            app.tick(0.01);
        }
        let each = start.elapsed().as_secs_f64() * 1000.0 / FRAMES as f64;
        println!("{OBJECTS} objects with {name}, {file}: {each:.2} ms per frame");
    }
}
