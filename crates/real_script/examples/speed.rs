//! Measures 1000 objects that each run a typical script, in Lua and JavaScript:
//! `cargo run --release -p real_script --example speed`.

use std::time::Instant;

use real_engine::prelude::*;
use real_script::{Script, ScriptFiles, Scripts};

const OBJECTS: usize = 1000;
const FRAMES: u32 = 120;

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
