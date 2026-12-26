//! Measures how long the longest frame is when a game changes its whole look, the first
//! time and later ones: `cargo run --release -p real_demos --example switching`
//!
//! It plays Hybrid, which switches other worlds on for each look. In a browser the title of
//! the page is the result.

use real_demos::hybrid;
use real_engine::prelude::*;
use web_time::Instant;

/// How long the game is left alone first, and how long each look is shown, in seconds.
const START: f32 = 3.0;
const EACH: f32 = 0.7;
/// What is pressed, over and over: every look, and letters in a flat world.
const KEYS: [(KeyCode, &str); 8] = [
    (KeyCode::KeyL, "low poly"),
    (KeyCode::KeyL, "2D"),
    (KeyCode::KeyV, "from above"),
    (KeyCode::KeyL, "pixel art"),
    (KeyCode::KeyT, "letters"),
    (KeyCode::KeyL, "2D in 3D"),
    (KeyCode::KeyL, "pixel art in 3D"),
    (KeyCode::KeyL, "3D"),
];
const ROUNDS: usize = 2;

#[derive(Resource)]
struct Watch {
    last: Instant,
    frames: u32,
    time: f32,
    /// How long the game took to its first picture, in seconds.
    start: f32,
    calm: f32,
    /// The longest frame after each press, in milliseconds.
    longest: [f32; KEYS.len() * ROUNDS],
}

fn say(result: &str) {
    #[cfg(target_arch = "wasm32")]
    js_sys::eval(&format!("document.title = '{result}'")).ok();
    #[cfg(not(target_arch = "wasm32"))]
    println!("{result}");
}

fn watch(mut commands: Commands, mut watch: ResMut<Watch>, mut input: ResMut<Input>) {
    let frame = watch.last.elapsed().as_secs_f32();
    watch.last = Instant::now();
    watch.frames += 1;
    if watch.frames <= 2 {
        watch.start += frame;
        return;
    }
    watch.time += frame;
    let since = watch.time - START;
    if since < 0.0 {
        if watch.time > START * 0.5 {
            watch.calm = watch.calm.max(frame * 1000.0);
        }
        return;
    }
    let step = (since / EACH) as usize;
    let Some(longest) = watch.longest.get_mut(step) else {
        let [first, later] = [0, 1].map(|round| {
            let start = round * KEYS.len();
            let each = watch.longest[start..start + KEYS.len()].iter().zip(KEYS);
            let each = each.map(|(longest, (_, name))| format!("{name} {longest:.0}"));
            each.collect::<Vec<_>>().join(", ")
        });
        say(&format!(
            "first picture after {:.2} s, before {:.0} ms, first round: {first}, second round: {later}",
            watch.start, watch.calm
        ));
        commands.remove_resource::<Watch>();
        #[cfg(not(target_arch = "wasm32"))]
        std::process::exit(0);
        #[cfg(target_arch = "wasm32")]
        return;
    };
    *longest = longest.max(frame * 1000.0);
    let is_down = since - step as f32 * EACH < 0.1;
    for key in [KeyCode::KeyL, KeyCode::KeyV, KeyCode::KeyT] {
        input.set_key(key, is_down && KEYS[step % KEYS.len()].0 == key);
    }
}

fn main() {
    real_engine::show_log();
    let mut app = App::new();
    app.insert_resource(real_audio::Audio::silent());
    app.insert_resource(Watch {
        last: Instant::now(),
        frames: 0,
        time: 0.0,
        start: 0.0,
        calm: 0.0,
        longest: [0.0; KEYS.len() * ROUNDS],
    });
    hybrid::game(&mut app);
    app.add_systems(Stage::PreUpdate, watch.run_if(resource_exists::<Watch>));
    app.run().expect("the game runs");
}
