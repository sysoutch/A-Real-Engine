//! Plays a project whose script is a page for three.js, without a window: presses
//! keys, moves the mouse and takes pictures at the given times.
//!
//! `cargo run --release -p real_demos --example three_play -- <project folder> <picture folder> "<what to do>" [size]`
//!
//! What to do is a list of `second:action`, in the order of time. The clock only
//! begins when the page draws its first picture, because some load for long:
//! `1:+KeyW 2:-KeyW 2:+Left 2.5:-Left 3:look=200,-20 3.5:shot=after 4:end`.
//! `look` moves the mouse by so many pixels, a bit in each picture until the next
//! action. `count` begins to measure how long steps take, without the loading before.
//! `draw` draws every step from then on, as a window does, and tells what that takes the processor and the graphics card.
//! `shot` saves a picture under that name. `at=640,360` puts the mouse there.
//!
//! Two players of a game over the network fit into one program, which plays them in
//! turn: behind the size follow a second project and what to do in it.

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    // As much as the editor and the player have, because pages call deeply.
    const STACK: usize = 16 << 20;
    let run = std::thread::Builder::new().stack_size(STACK);
    let done = run.spawn(native::run).expect("no thread").join();
    if done.is_err() {
        std::process::exit(1);
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::path::Path;
    use std::time::{Duration, Instant};

    use real_engine::prelude::*;
    use real_engine::render::Renderer;

    const STEP: f32 = 1.0 / 60.0;
    /// Pictures while a page loads are only drawn now and then.
    const LOADING_STEPS: u32 = 600;

    enum Action {
        Key(KeyCode, bool),
        Mouse(MouseButton, bool),
        Look(Vec2),
        At(Vec2),
        Shot(String),
        Count,
        Draw,
        End,
    }

    fn key(name: &str) -> Option<KeyCode> {
        use KeyCode::*;
        const KEYS: [KeyCode; 46] = [
            KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN,
            KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ, Digit0, Digit1,
            Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Space, Enter,
            ShiftLeft, Escape, Backspace, Tab, ArrowUp, ArrowDown, ArrowLeft, ArrowRight,
        ];
        KEYS.into_iter().find(|key| format!("{key:?}") == name)
    }

    fn action(text: &str) -> Option<Action> {
        if text == "end" {
            return Some(Action::End);
        }
        if text == "count" {
            return Some(Action::Count);
        }
        if text == "draw" {
            return Some(Action::Draw);
        }
        if let Some(name) = text.strip_prefix("shot=") {
            return Some(Action::Shot(name.into()));
        }
        if let Some((x, y)) = text.strip_prefix("look=").and_then(|by| by.split_once(',')) {
            return Some(Action::Look(Vec2::new(x.parse().ok()?, y.parse().ok()?)));
        }
        if let Some((x, y)) = text.strip_prefix("at=").and_then(|to| to.split_once(',')) {
            return Some(Action::At(Vec2::new(x.parse().ok()?, y.parse().ok()?)));
        }
        let (name, down) = match text.strip_prefix('+') {
            Some(name) => (name, true),
            None => (text.strip_prefix('-')?, false),
        };
        Some(match name {
            "Left" => Action::Mouse(MouseButton::Left, down),
            "Right" => Action::Mouse(MouseButton::Right, down),
            _ => Action::Key(key(name)?, down),
        })
    }

    fn actions(text: &str) -> Vec<(f32, Action)> {
        let one = |word: &str| {
            let (at, what) = word.split_once(':')?;
            Some((at.parse().ok()?, action(what)?))
        };
        let words = text.split_whitespace();
        words
            .map(|word| one(word).unwrap_or_else(|| panic!("what is {word:?}?")))
            .collect()
    }

    fn collect(folder: &Path, below: &str, files: &mut Vec<(String, Vec<u8>)>) {
        for entry in std::fs::read_dir(folder).expect("no such folder").flatten() {
            let name = format!("{below}{}", entry.file_name().to_string_lossy());
            match entry.path().is_dir() {
                true => collect(&entry.path(), &format!("{name}/"), files),
                false => files.push((name, std::fs::read(entry.path()).unwrap_or_default())),
            }
        }
    }

    fn step(app: &mut App) {
        app.tick(STEP);
        // Nobody else holds the mouse for the page.
        let mut window = app.world.resource_mut::<WindowState>();
        window.cursor_held = window.cursor_locked;
    }

    fn shoot(app: &mut App, renderer: &mut Renderer, size: (u32, u32), path: &Path) {
        let mut shown = None;
        // What was drawn into textures shows up one picture later.
        for _ in 0..2 {
            shown = Some(renderer.capture(&mut app.world, size.0, size.1));
        }
        let shown = shown.unwrap().expect("could not draw the page");
        let kind = image::ColorType::Rgba8;
        image::save_buffer(path, &shown.rgba, shown.width, shown.height, kind)
            .expect("could not save the picture");
        println!("saved {}", path.display());
    }

    /// One player with a program of its own to play.
    struct Player {
        app: App,
        renderer: Renderer,
        size: (u32, u32),
        plays: Vec<(f32, Action)>,
        next: usize,
        time: f32,
        look: Vec2,
        /// When each step was, in seconds, and how long it took, in milliseconds.
        took: Vec<(f32, f32)>,
        draws: bool,
        /// The same for drawing them, for the processor and for the graphics card.
        drawn: [Vec<(f32, f32)>; 2],
    }

    impl Player {
        fn new(project: &str, plays: &str, size: (u32, u32)) -> Self {
            let mut app = App::new();
            app.insert_resource(real_audio::Audio::silent());
            let mut files = Vec::new();
            collect(Path::new(project), "", &mut files);
            real_runtime::add_files(&mut app, files).expect("the files belong together");
            let renderer =
                pollster::block_on(Renderer::headless(false)).expect("no graphics card available");
            let mut window = app.world.resource_mut::<WindowState>();
            (window.width, window.height) = size;
            app.world.resource_mut::<Quality>().level = QualityLevel::High;
            Self {
                app,
                renderer,
                size,
                plays: actions(plays),
                next: 0,
                time: 0.0,
                look: Vec2::ZERO,
                took: Vec::new(),
                draws: false,
                drawn: Default::default(),
            }
        }

        fn load(&mut self) {
            let begin = Instant::now();
            for at in 0..LOADING_STEPS {
                let one = Instant::now();
                step(&mut self.app);
                if one.elapsed().as_secs_f32() > 0.5 {
                    println!("step {at} took {:.1} s", one.elapsed().as_secs_f32());
                }
                let mut meshes = self.app.world.query::<&MeshRenderer>();
                if meshes.iter(&self.app.world).next().is_some() {
                    break;
                }
            }
            println!("began after {:.1} s", begin.elapsed().as_secs_f32());
        }

        /// Does what is due and then one step. False at the end.
        fn play(&mut self, pictures: &Path) -> bool {
            while let Some((at, action)) = self.plays.get(self.next) {
                if self.time < *at {
                    break;
                }
                self.next += 1;
                self.look = Vec2::ZERO;
                let mut input = self.app.world.resource_mut::<Input>();
                match action {
                    Action::Key(key, down) => input.set_key(*key, *down),
                    Action::Mouse(button, down) => input.set_mouse(*button, *down),
                    Action::At(place) => input.cursor = *place,
                    Action::Look(by) => {
                        let until = self.plays.get(self.next).map_or(*at, |next| next.0);
                        self.look = *by / ((until - at) / STEP).max(1.0);
                    }
                    Action::Shot(name) => {
                        let path = pictures.join(format!("{name}.png"));
                        shoot(&mut self.app, &mut self.renderer, self.size, &path);
                    }
                    Action::Count => {
                        self.took.clear();
                        self.drawn.iter_mut().for_each(Vec::clear);
                    }
                    Action::Draw => self.draws = true,
                    Action::End => return false,
                }
            }
            if self.next == self.plays.len() {
                return false;
            }
            self.app.world.resource_mut::<Input>().mouse_delta += self.look;
            let begin = Instant::now();
            step(&mut self.app);
            let took = begin.elapsed().as_secs_f32() * 1e3;
            self.took.push((self.time, took));
            if self.draws {
                let world = &mut self.app.world;
                let (processor, card) = self.renderer.draw_timed(world, self.size);
                self.drawn[0].push((self.time, processor));
                self.drawn[1].push((self.time, card));
            }
            self.time += STEP;
            true
        }

        fn tell(&mut self) {
            tell("steps", &mut self.took);
            let [processor, card] = &mut self.drawn;
            tell("pictures on the processor", processor);
            tell("pictures on the graphics card", card);
        }
    }

    /// How long something took that was done again and again: when, in seconds, and how many milliseconds.
    fn tell(what: &str, took: &mut [(f32, f32)]) {
        if took.is_empty() {
            return;
        }
        took.sort_by(|a, b| a.1.total_cmp(&b.1));
        let one = |share: f32| took[((took.len() - 1) as f32 * share) as usize].1;
        println!(
            "{} {what}, half of them within {:.1} ms, most within {:.1} ms, slowest {:.0} ms",
            took.len(),
            one(0.5),
            one(0.95),
            one(1.0)
        );
        // One slow step among fast ones is seen as a hitch, and no average shows it.
        let slower = |than: f32| took.iter().filter(|(_, ms)| *ms > than).count();
        println!(
            "hitches: {} longer than 17 ms, {} than 25 ms, {} than 33 ms",
            slower(17.0),
            slower(25.0),
            slower(33.0)
        );
        let slowest = took.iter().rev().take(8);
        let slowest: Vec<_> = slowest
            .map(|(at, ms)| format!("{ms:.0} at {at:.1} s"))
            .collect();
        println!("slowest: {}", slowest.join(", "));
    }

    pub fn run() {
        real_engine::show_log();
        let arguments: Vec<String> = std::env::args().skip(1).collect();
        let [project, pictures, plays, rest @ ..] = &arguments[..] else {
            panic!("this needs a project, a folder for pictures and what to do");
        };
        let size = rest.first().and_then(|size| size.split_once('x'));
        let size = size.and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
        let size = size.unwrap_or((1280, 720));
        std::fs::create_dir_all(pictures).expect("could not make the folder");

        let mut players = vec![Player::new(project, plays, size)];
        if let Some([project, plays]) = rest.get(1..3) {
            players.push(Player::new(project, plays, size));
        }
        players.iter_mut().for_each(Player::load);
        // Others are on the network with them, so time passes as fast as outside.
        let together = players.len() > 1;
        loop {
            let begin = Instant::now();
            let mut go_on = false;
            for player in &mut players {
                go_on |= player.play(Path::new(pictures));
            }
            if !go_on {
                break;
            }
            if together {
                let rest = Duration::from_secs_f32(STEP).saturating_sub(begin.elapsed());
                std::thread::sleep(rest);
            }
        }
        players.iter_mut().for_each(Player::tell);
    }
}
