//! Measures how long the longest frame is when a game goes from an almost
//! empty scene to one with large models and pictures:
//! `cargo run --release -p real_runtime --example loading -- [at_once]`
//!
//! With `at_once` it loads as an engine without a background would: all files
//! before the first picture, and everything a scene shows with one picture. In
//! a browser add `?at_once` to the address. The title of the page is the result.

use real_engine::prelude::*;
use real_scene::Scenes;
use web_time::Instant;

/// When the game goes to the second scene, and how long it is watched after
/// that, in seconds.
const LEAVE_AFTER: f32 = 2.0;
const WATCH_FOR: f32 = 1.5;

const SETTINGS: &str = r#"(name: "Loading", main_scene: "scenes/first.scene.ron")"#;
const CAMERA: &str = r#"
    (components: {
        "Transform": (translation: (0, 5, 13), rotation: (-0.17, 0, 0, 0.985)),
        "Camera": (),
    }),
    (components: {
        "Transform": (translation: (0, 10, 0), rotation: (-0.4, 0.3, 0.1, 0.86)),
        "DirectionalLight": (intensity: 3),
    }),
    (components: {
        "Transform": (scale: (30, 1, 30)),
        "MeshRenderer": (mesh: "plane", material: "materials/floor.material.ron"),
    }),
"#;

macro_rules! files {
    ($($name:literal: $path:literal),* $(,)?) => {
        [$(($name, include_bytes!($path).as_slice())),*]
    };
}

const MODELS: [(&str, &[u8]); 10] = files![
    "pine": "../../real_engine/examples/landscape/pine.glb",
    "barrel": "../../real_engine/examples/landscape/barrel.glb",
    "bush": "../../real_engine/examples/landscape/bush.glb",
    "ice": "../../real_engine/examples/landscape/ice_block.glb",
    "trunk": "../../real_demos/models/trunk.glb",
    "window": "../../real_demos/models/window.glb",
    "ruin": "../../real_demos/models/ruin.glb",
    "brazier": "../../real_demos/models/brazier.glb",
    "crab": "../../real_demos/models/crab.glb",
    "door": "../../real_demos/models/door.glb",
];
const PICTURES: [(&str, &[u8]); 3] = files![
    "mountains": "../../real_demos/paintings/mountains.png",
    "fern": "../../real_demos/paintings/fern.png",
    "canopy": "../../real_demos/paintings/canopy.png",
];

fn project() -> Vec<(String, Vec<u8>)> {
    let scene = |objects: &str| format!("(version: 1, entities: [{CAMERA}{objects}])");
    let mut objects = String::new();
    let mut files = Vec::new();
    for (index, (name, bytes)) in MODELS.iter().enumerate() {
        let (x, z) = (index % 5 * 3, index / 5 * 4);
        objects += &format!(
            r#"(prefab: Some("models/{name}.glb"), components: {{
                "Transform": (translation: ({}, 0.5, {})),
            }}),"#,
            x as f32 - 6.0,
            z as f32 - 1.0,
        );
        files.push((format!("models/{name}.glb"), bytes.to_vec()));
    }
    for (index, (name, bytes)) in PICTURES.iter().enumerate() {
        objects += &format!(
            r#"(components: {{
                "Transform": (translation: ({}, 5, -8), scale: (5, 5, 0.1)),
                "MeshRenderer": (mesh: "cube", material: "materials/{name}.material.ron"),
            }}),"#,
            index as f32 * 6.0 - 6.0,
        );
        let material =
            format!(r#"(surface: Lit, color: (1, 1, 1, 1), texture: Some("images/{name}.png"))"#);
        files.push((format!("materials/{name}.material.ron"), material.into()));
        files.push((format!("images/{name}.png"), bytes.to_vec()));
    }
    let floor = "(surface: Lit, color: (0.3, 0.35, 0.3, 1))";
    files.push(("materials/floor.material.ron".into(), floor.into()));
    files.push(("project.ron".into(), SETTINGS.into()));
    files.push(("scenes/first.scene.ron".into(), scene("").into()));
    files.push(("scenes/second.scene.ron".into(), scene(&objects).into()));
    files
}

#[derive(Resource)]
struct Watch {
    /// When the program started, and how long it took to the first frame.
    started: Instant,
    start: f32,
    last: Instant,
    /// Seconds since the first frame.
    time: f32,
    /// The longest frames in the first scene and from when the second one was
    /// wanted, in milliseconds. The first few do not count.
    calm: f32,
    longest: f32,
    frames: u32,
    came: Option<f32>,
    asked: bool,
    /// When frames took long, and how long, in seconds and milliseconds.
    slow: Vec<(f32, f32)>,
}

/// Frames that take longer than this are listed, in milliseconds.
const SLOW: f32 = 30.0;

fn at_once() -> bool {
    #[cfg(target_arch = "wasm32")]
    return js_sys::eval("location.search.includes('at_once')").is_ok_and(|yes| yes.is_truthy());
    #[cfg(not(target_arch = "wasm32"))]
    std::env::args().any(|word| word == "at_once")
}

fn say(result: &str) {
    #[cfg(target_arch = "wasm32")]
    js_sys::eval(&format!("document.title = '{result}'")).ok();
    #[cfg(not(target_arch = "wasm32"))]
    println!("{result}");
}

fn begin(world: &mut World) {
    if at_once() {
        world.remove_resource::<Uploads>();
    }
}

fn watch(world: &mut World) {
    let mut watch = world.resource_mut::<Watch>();
    let now = Instant::now();
    let frame = now.duration_since(watch.last).as_secs_f32();
    watch.last = now;
    watch.frames += 1;
    if watch.frames == 1 {
        watch.start = now.duration_since(watch.started).as_secs_f32();
        return;
    }
    watch.time += frame;
    let (time, asked) = (watch.time, watch.asked);
    if frame * 1000.0 > SLOW {
        watch.slow.push((time, frame * 1000.0));
    }
    if asked {
        watch.longest = watch.longest.max(frame * 1000.0);
    } else if time > LEAVE_AFTER * 0.5 {
        watch.calm = watch.calm.max(frame * 1000.0);
    }
    if time > LEAVE_AFTER && !asked {
        watch.asked = true;
        real_scene::change_when_ready(world, "scenes/second.scene.ron").unwrap();
    }
    let is_second = world.resource::<Scenes>().current.contains("second");
    let mut watch = world.resource_mut::<Watch>();
    if is_second && watch.came.is_none() {
        watch.came = Some(time);
    }
    let Some(came) = watch.came.filter(|came| time > came + WATCH_FOR) else {
        return;
    };
    let slow = watch.slow.iter();
    let slow = slow.map(|(time, frame)| format!("{frame:.0} ms at {time:.2} s"));
    let slow = slow.collect::<Vec<_>>().join(", ");
    let result = format!(
        "first frame after {:.2} s, longest before {:.1} ms, longest while loading {:.1} ms, \
         scene at {came:.2} s, slow: {slow}",
        watch.start, watch.calm, watch.longest
    );
    say(&result);
    // It stays on the page for a picture.
    world.remove_resource::<Watch>();
    #[cfg(not(target_arch = "wasm32"))]
    std::process::exit(0);
}

fn main() {
    real_engine::show_log();
    let started = Instant::now();
    let mut app = App::new();
    real_runtime::add_files(&mut app, project()).expect("the project is complete");
    app.insert_resource(Watch {
        started,
        start: 0.0,
        last: started,
        time: 0.0,
        calm: 0.0,
        longest: 0.0,
        frames: 0,
        came: None,
        asked: false,
        slow: Vec::new(),
    });
    app.add_systems(Stage::Startup, begin);
    app.add_systems(Stage::Update, watch.run_if(resource_exists::<Watch>));
    app.run().expect("the game runs");
}
