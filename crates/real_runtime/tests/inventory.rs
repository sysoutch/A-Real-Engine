//! The inventory of the asset library, played without a window in Lua, TypeScript and C#. Its
//! files are in `games/tools/library/inventory`.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::Once;

use real_engine::input::TouchPhase;
use real_engine::prelude::*;
use real_script::{Data, Saves, ScriptEvent, ScriptEvents};
use real_ui::{UiElement, UiIcon, UiState, UiText, UiToggle};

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
        let is_script = record.target().starts_with("real_script");
        let is_wrong = record.level() <= log::Level::Warn;
        // The computer that tests this may have no speakers.
        if self.enabled(record.metadata())
            && (is_script || is_wrong)
            && record.target().starts_with("real_")
        {
            let mark = if is_wrong { "! " } else { "" };
            SAID.with(|said| said.borrow_mut().push(format!("{mark}{}", record.args())));
        }
    }
    fn flush(&self) {}
}

const FRAME: f32 = 1.0 / 60.0;
const HOME: &str = "library/inventory";

/// The script, and what `save_as` is called there.
const LANGUAGES: [(&str, &str); 3] = [
    ("library/inventory/inventory.lua", "save_as"),
    ("library/inventory/inventory.ts", "saveAs"),
    ("scripts/Inventory.cs", "SaveAs"),
];

const PLAYER: &str = r#"
local Player = {}
function Player:on_inventory(item, count) print(("%s %g"):format(item, count)) end
function Player:on_hold_item(item) print("holds " .. item) end
function Player:heal(amount, item) print(("heals %g with %s"):format(amount, item)) end
function Player:light(amount, item) print("lights " .. item) end
return Player
"#;

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../games/tools/library/inventory")
}

/// Everything of the entry as in a project, with a scene of these objects.
fn files(scene: &str) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    let mut add = |folder: PathBuf, inside: &str| {
        for file in std::fs::read_dir(folder).expect("the folder is there") {
            let file = file.unwrap();
            if file.file_type().unwrap().is_file() {
                let name = file.file_name().into_string().unwrap();
                let bytes = std::fs::read(file.path()).unwrap();
                files.push((format!("{inside}/{name}"), bytes));
            }
        }
    };
    add(folder(), HOME);
    add(folder().join("csharp"), "scripts");
    // The builder of the library copies its sounds from a game.
    let sound = folder().join("../../../glyph_mine/sounds/gem.wav");
    let sound = std::fs::read(sound).expect("the sound is there");
    for name in ["taken", "drop", "use"] {
        files.push((format!("{HOME}/{name}.wav"), sound.clone()));
    }
    let settings = r#"(name: "Test", main_scene: "scenes/main.scene.ron")"#;
    let scene = format!("(version: 1, entities: [{scene}])");
    for (name, text) in [
        ("project.ron", settings),
        ("scenes/main.scene.ron", &scene),
        ("scripts/player.lua", PLAYER),
    ] {
        files.push((name.into(), text.as_bytes().to_vec()));
    }
    files
}

const GROUND: &str = r#"(name: Some("Ground"), components: { "Transform": (translation: (0, -0.5, 0)),
    "Collider": (shape: Box(size: (100, 1, 100))) }),"#;

/// An inventory and a player with that component besides.
fn scene(script: &str, fields: &str, player: &str) -> String {
    format!(
        r#"{GROUND} (name: Some("Player"), components: {{ "Transform": (translation: (0, 1, 0)),
            "Scripts": [(file: "scripts/player.lua")], {player} }}),
        (name: Some("Inventory"), components: {{ "Transform": (),
            "Scripts": [(file: "{script}", values: {{ {fields} }})] }}),"#
    )
}

fn pickup(name: &str, model: &str, at: [f32; 3]) -> String {
    let [x, y, z] = at;
    format!(
        r#"(name: Some("{name}"), prefab: Some("{HOME}/{model}.prefab.ron"),
            components: {{ "Transform": (translation: ({x}, {y}, {z})) }}),"#
    )
}

struct Game {
    app: App,
    errors: Vec<String>,
}

impl Game {
    fn new(scene: &str) -> Self {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| {
            log::set_logger(&Listener).expect("the only one");
            log::set_max_level(log::LevelFilter::Info);
        });
        SAID.with(|said| said.borrow_mut().clear());
        let mut app = App::new();
        real_runtime::add_files(&mut app, files(scene)).expect("the project opens");
        app.insert_resource(real_audio::Audio::silent());
        // Nothing goes onto the disk.
        app.insert_resource(Saves::new(None));
        let mut game = Self {
            app,
            errors: Vec::new(),
        };
        game.look(1280, 720);
        game
    }

    fn look(&mut self, width: u32, height: u32) {
        let mut window = self.app.world.resource_mut::<WindowState>();
        (window.width, window.height) = (width, height);
    }

    /// What was said meanwhile, in order of the letters. Mistakes end the test.
    fn play(&mut self, seconds: f32) -> Vec<String> {
        for _ in 0..(seconds / FRAME).round() as usize {
            self.app.tick(FRAME);
        }
        let mut said = SAID.with(|said| std::mem::take(&mut *said.borrow_mut()));
        let wrong = said.iter().filter(|line| line.starts_with("! "));
        self.errors.extend(wrong.cloned());
        assert!(self.errors.is_empty(), "{:#?}", self.errors);
        said.sort();
        said
    }

    fn rest(&mut self) -> Vec<String> {
        self.play(0.1)
    }

    fn all(&mut self, name: &str) -> Vec<Entity> {
        let mut all = self.app.world.query::<(Entity, &Name)>();
        let named = all.iter(&self.app.world);
        let found = named.filter(|(_, other)| other.as_str() == name);
        found.map(|(entity, _)| entity).collect()
    }

    fn find(&mut self, name: &str) -> Entity {
        let found = self.all(name);
        assert_eq!(found.len(), 1, "{name}");
        found[0]
    }

    fn inside(&self, parent: Entity, name: &str) -> Entity {
        let children = self.app.world.get::<Children>(parent).expect("has parts");
        let is_it = |child: &Entity| {
            let found = self.app.world.get::<Name>(*child);
            found.is_some_and(|found| found.as_str() == name)
        };
        let found = children.iter().find(is_it);
        found.unwrap_or_else(|| panic!("there is no {name}"))
    }

    fn cells(&mut self, list: &str) -> Vec<Entity> {
        let list = self.find(list);
        let children = self.app.world.get::<Children>(list);
        children.map_or(Vec::new(), |children| children.iter().collect())
    }

    /// The slots of the window, those of the quick bar first.
    fn slots(&mut self) -> Vec<Entity> {
        [self.cells("Quick slots"), self.cells("Slots")].concat()
    }

    fn text(&self, entity: Entity) -> String {
        self.app.world.get::<UiText>(entity).unwrap().text.clone()
    }

    fn shown(&self, cell: Entity) -> String {
        let icon = self.app.world.get::<UiIcon>(self.inside(cell, "Picture"));
        let count = self.text(self.inside(cell, "Count"));
        format!("{}{count}", icon.unwrap().name)
    }

    /// What the window shows, without the empty slots: `slot icon count`.
    fn content(&mut self) -> String {
        let cells = self.slots().into_iter().enumerate();
        let cells = cells.map(|(index, cell)| (index + 1, self.shown(cell)));
        let full = cells.filter(|(_, shown)| !shown.is_empty());
        let full: Vec<String> = full
            .map(|(slot, shown)| format!("{slot}:{shown}"))
            .collect();
        full.join(" ")
    }

    fn send(&mut self, name: &'static str, arguments: Vec<Data>) -> Vec<String> {
        let target = self.find("Inventory");
        let event = ScriptEvent {
            target,
            name,
            arguments,
        };
        self.app.world.resource_mut::<ScriptEvents>().0.push(event);
        self.rest()
    }

    fn add(&mut self, item: &str, count: f64) -> Vec<String> {
        self.send("add", vec![Data::from(item), Data::from(count)])
    }

    fn input(&mut self) -> Mut<'_, Input> {
        self.app.world.resource_mut::<Input>()
    }

    fn press(&mut self, key: KeyCode) -> Vec<String> {
        self.input().set_key(key, true);
        let mut said = self.play(FRAME);
        self.input().set_key(key, false);
        said.extend(self.rest());
        said
    }

    fn pad(&mut self, button: GamepadButton) -> Vec<String> {
        self.input().set_pad(button, true);
        let mut said = self.play(FRAME);
        self.input().set_pad(button, false);
        said.extend(self.rest());
        said
    }

    fn mouse_to(&mut self, entity: Entity) {
        let area = self.app.world.resource::<UiState>().area(entity);
        let at = area.expect("it is on the screen").center();
        self.input().cursor = at;
        self.play(FRAME * 3.0);
    }

    fn mouse(&mut self, button: MouseButton, down: bool) -> Vec<String> {
        self.input().set_mouse(button, down);
        self.play(FRAME * 2.0)
    }

    fn click(&mut self, entity: Entity) -> Vec<String> {
        self.mouse_to(entity);
        let mut said = self.mouse(MouseButton::Left, true);
        said.extend(self.mouse(MouseButton::Left, false));
        said.extend(self.rest());
        said
    }

    /// Comes down on the first, goes along the others and is lifted at the last one.
    fn finger(&mut self, way: &[Entity]) {
        let mut last = Vec2::ZERO;
        for (index, entity) in way.iter().enumerate() {
            last = self.middle(*entity);
            let phase = match index {
                0 => TouchPhase::Started,
                _ => TouchPhase::Moved,
            };
            self.input().set_touch(1, phase, last);
            self.play(FRAME * 3.0);
        }
        self.input().set_touch(1, TouchPhase::Ended, last);
        self.play(FRAME * 3.0);
    }

    fn middle(&self, entity: Entity) -> Vec2 {
        let area = self.app.world.resource::<UiState>().area(entity);
        area.expect("it is on the screen").center()
    }

    fn is_visible(&mut self, name: &str) -> bool {
        let entity = self.find(name);
        self.app.world.get::<UiElement>(entity).unwrap().visible
    }

    fn walk(&mut self, x: f32, z: f32) -> Vec<String> {
        let player = self.find("Player");
        let mut place = self.app.world.get_mut::<Transform>(player).unwrap();
        (place.translation.x, place.translation.z) = (x, z);
        self.play(0.3)
    }
}

/// Does the same with each language that this computer can play.
fn everywhere(test: impl Fn(&str, &str)) {
    for (script, save_as) in LANGUAGES {
        if script.ends_with(".cs") && !real_script::dotnet::can_compile() {
            eprintln!("C# is skipped, because there is no .NET SDK");
            continue;
        }
        eprintln!("{script}");
        test(script, save_as);
    }
}

#[test]
fn stacks_grow_move_split_and_are_used() {
    everywhere(|script, _| {
        let mut game = Game::new(&scene(script, "", ""));
        assert_eq!(game.rest(), [""; 0]);
        assert_eq!(game.slots().len(), 24);
        assert_eq!(game.cells("Bar slots").len(), 6);

        // Bread comes in tens.
        assert_eq!(game.add("Bread", 23.0), ["Bread 23", "holds Bread"]);
        assert_eq!(game.content(), "1:bread10 2:bread10 3:bread3");
        let small = game.cells("Bar slots");
        assert_eq!(game.shown(small[2]), "bread3");
        game.add("Bread", 4.0);
        assert_eq!(game.content(), "1:bread10 2:bread10 3:bread7");
        assert!(game.add("Cake", 1.0)[0].starts_with("There is no item `Cake`"));

        let numbers = |all: &[f64]| all.iter().map(|one| Data::from(*one)).collect::<Vec<_>>();
        // Onto the same item as far as there is room, the rest stays.
        game.send("move", numbers(&[1.0, 3.0]));
        assert_eq!(game.content(), "1:bread7 2:bread10 3:bread10");
        game.send("move", numbers(&[1.0, 9.0]));
        game.add("Old key", 1.0);
        assert_eq!(game.content(), "1:key 2:bread10 3:bread10 9:bread7");
        // Two items change places.
        game.send("move", numbers(&[1.0, 9.0]));
        assert_eq!(game.content(), "1:bread7 2:bread10 3:bread10 9:key");
        // What cannot be moved stays.
        for (from, to) in [(1.0, 1.0), (1.0, 25.0), (1.0, 0.0), (7.0, 1.0)] {
            game.send("move", numbers(&[from, to]));
        }
        assert_eq!(game.content(), "1:bread7 2:bread10 3:bread10 9:key");
        game.send("split", numbers(&[1.0]));
        game.send("split", numbers(&[9.0]));
        assert_eq!(
            game.content(),
            "1:bread4 2:bread10 3:bread10 4:bread3 9:key"
        );

        // All or nothing, and the last slots first.
        assert_eq!(
            game.send("remove", vec!["Bread".into(), 28.0.into()]),
            [""; 0]
        );
        let said = game.send("remove", vec!["Bread".into(), 5.0.into()]);
        assert_eq!(said, ["Bread 22"]);
        assert_eq!(game.content(), "1:bread4 2:bread10 3:bread8 9:key");

        let said = game.send("use", numbers(&[1.0]));
        assert_eq!(said, ["Bread 21", "heals 5 with Bread"]);
        assert_eq!(
            game.send("use", numbers(&[9.0])),
            [""; 0],
            "a key does nothing"
        );
        assert_eq!(
            game.send("use", numbers(&[20.0])),
            [""; 0],
            "nothing is there"
        );
        let said = game.send("clear", Vec::new());
        assert_eq!(said, ["Bread 0", "Old key 0", "holds "]);

        // More than there is room for.
        game.add("Torch", 23.0);
        assert_eq!(game.add("Bread", 15.0), ["Bread 10"]);
        game.send("split", numbers(&[24.0]));
        let note = game.find("Note");
        assert_eq!(game.text(note), "There is no empty slot");
        assert!(game.is_visible("Note"));
        game.play(2.0);
        assert!(!game.is_visible("Note"));
    });
}

#[test]
fn keys_and_a_gamepad_use_the_quick_bar() {
    everywhere(|script, _| {
        let mut game = Game::new(&scene(script, "", ""));
        game.rest();
        game.add("Healing potion", 2.0);
        game.add("Torch", 1.0);
        let chosen = |game: &mut Game| {
            let cells = game.cells("Bar slots");
            let is_on = |cell: &Entity| game.app.world.get::<UiToggle>(*cell).unwrap().on;
            cells.iter().position(is_on).unwrap() + 1
        };
        assert_eq!(chosen(&mut game), 1);
        let said = game.press(KeyCode::Digit1);
        assert_eq!(said, ["Healing potion 1", "heals 25 with Healing potion"]);
        // A torch lasts.
        assert_eq!(game.press(KeyCode::Digit2), ["holds Torch", "lights Torch"]);
        assert_eq!(chosen(&mut game), 2);
        assert_eq!(game.press(KeyCode::Digit5), ["holds "]);
        game.input().add_pad(1, "Pad");
        assert_eq!(game.pad(GamepadButton::RightTrigger), [""; 0]);
        assert_eq!(chosen(&mut game), 6);
        game.pad(GamepadButton::RightTrigger);
        assert_eq!(chosen(&mut game), 1, "it goes around");
        game.pad(GamepadButton::LeftTrigger);
        assert_eq!(chosen(&mut game), 6);
        game.pad(GamepadButton::RightTrigger);
        let said = game.pad(GamepadButton::East);
        assert_eq!(
            said,
            ["Healing potion 0", "heals 25 with Healing potion", "holds "]
        );
        // Or with a click.
        let torch = game.cells("Bar slots")[1];
        assert_eq!(game.click(torch), ["holds Torch", "lights Torch"]);
    });
}

#[test]
fn the_window_works_with_the_mouse() {
    everywhere(|script, _| {
        let mut game = Game::new(&scene(script, "", ""));
        game.rest();
        game.add("Bread", 14.0);
        game.add("Old key", 1.0);
        assert!(!game.is_visible("Window"));
        let open = game.find("Open");
        game.click(open);
        assert!(game.is_visible("Window") && !game.is_visible("Bar"));
        let slots = game.slots();
        let (title, about) = (game.find("Item name"), game.find("About"));
        game.mouse_to(slots[10]);
        assert_eq!(game.text(title), "Nothing chosen");
        // Resting on something says what it is.
        game.mouse_to(slots[2]);
        assert_eq!(game.text(title), "Old key");
        assert_eq!(game.text(about), "It has to fit somewhere.");

        // Pulled along with the mouse.
        game.mouse_to(slots[0]);
        game.mouse(MouseButton::Left, true);
        assert!(!game.is_visible("Pulled"));
        game.mouse_to(slots[8]);
        assert!(game.is_visible("Pulled"));
        let pulled = game.find("Pulled");
        let state = game.app.world.resource::<UiState>();
        let (at, wanted) = (state.area(pulled).unwrap(), state.area(slots[8]).unwrap());
        assert!(
            (at.min - wanted.center()).length() < 60.0,
            "{at:?} {wanted:?}"
        );
        game.mouse(MouseButton::Left, false);
        game.rest();
        assert!(!game.is_visible("Pulled"));
        assert_eq!(game.content(), "2:bread4 3:key 9:bread10");
        // Let go beside the slots, it stays where it was.
        game.mouse_to(slots[1]);
        game.mouse(MouseButton::Left, true);
        game.mouse_to(title);
        game.mouse(MouseButton::Left, false);
        game.rest();
        assert_eq!(game.content(), "2:bread4 3:key 9:bread10");
        assert!(!game.is_visible("Pulled"));

        // One click for what, and one for where to.
        game.click(slots[1]);
        assert!(game.app.world.get::<UiToggle>(slots[1]).unwrap().on);
        game.click(slots[12]);
        assert_eq!(game.content(), "3:key 9:bread10 13:bread4");
        // Another item is looked at, and not put there.
        game.click(slots[2]);
        game.click(slots[8]);
        assert_eq!(game.text(title), "Bread");
        assert_eq!(game.content(), "3:key 9:bread10 13:bread4");
        game.click(slots[8]);
        // The buttons do something with what was chosen.
        game.click(slots[12]);
        assert_eq!(game.text(title), "Bread");
        let split = game.find("Split");
        game.click(split);
        assert_eq!(game.content(), "1:bread2 3:key 9:bread10 13:bread2");
        let use_it = game.find("Use");
        let said = game.click(use_it);
        assert_eq!(said, ["Bread 13", "heals 5 with Bread"]);
        let said = game.click(use_it);
        assert_eq!(said, ["Bread 12", "heals 5 with Bread"]);
        assert_eq!(game.content(), "1:bread2 3:key 9:bread10");
        assert_eq!(game.click(use_it), [""; 0], "nothing is chosen any more");
        // The right button splits, a number puts it into the quick bar.
        game.mouse_to(slots[8]);
        game.mouse(MouseButton::Right, true);
        game.mouse(MouseButton::Right, false);
        assert_eq!(game.content(), "1:bread2 2:bread5 3:key 9:bread5");
        game.press(KeyCode::Digit6);
        assert_eq!(game.content(), "1:bread2 2:bread5 3:key 6:bread5");
        game.click(slots[2]);
        let drop = game.find("Drop");
        assert_eq!(game.click(drop), ["Old key 0"]);
        assert_eq!(game.content(), "1:bread2 2:bread5 6:bread5");

        let close = game.find("Close");
        game.click(close);
        assert!(!game.is_visible("Window") && game.is_visible("Bar"));
    });
}

#[test]
fn the_window_works_with_a_finger() {
    for (width, height) in [(780, 1688), (1688, 780), (390, 844)] {
        everywhere(|script, _| pull_with_a_finger(script, width, height));
    }
}

fn pull_with_a_finger(script: &str, width: u32, height: u32) {
    let mut game = Game::new(&scene(script, "", ""));
    game.look(width, height);
    game.rest();
    game.add("Bread", 10.0);
    game.add("Old key", 1.0);
    game.send("open", Vec::new());
    let slots = game.slots();
    let title = game.find("Item name");
    for (slot, item) in [(0, "Bread"), (1, "Old key")] {
        game.finger(&[slots[slot]]);
        assert_eq!(game.text(title), item);
    }
    assert_eq!(game.content(), "1:bread10 2:key");
    assert!(game.is_visible("Finger help") && !game.is_visible("Help 1"));
    // Pulled onto something else, both change places.
    game.finger(&[slots[1], slots[0]]);
    assert_eq!(game.content(), "1:key 2:bread10");
    game.finger(&[slots[1], slots[9]]);
    assert_eq!(game.content(), "1:key 10:bread10");
    game.finger(&[slots[9], title]);
    assert_eq!(game.content(), "1:key 10:bread10");
    // A picture of it goes along, above the finger.
    let (from, to) = (game.middle(slots[9]), game.middle(slots[3]));
    game.input().set_touch(1, TouchPhase::Started, from);
    game.play(FRAME * 3.0);
    assert!(!game.is_visible("Pulled"));
    game.input().set_touch(1, TouchPhase::Moved, to);
    game.play(FRAME * 3.0);
    assert!(game.is_visible("Pulled"));
    let picture = game.find("Pulled");
    let seen = game.middle(picture);
    assert!((seen.x - to.x).abs() < 3.0, "{seen} is not above {to}");
    assert!(
        (20.0..200.0).contains(&(to.y - seen.y)),
        "{seen} is not above {to}"
    );
    game.input().set_touch(1, TouchPhase::Ended, to);
    game.play(FRAME * 3.0);
    assert!(!game.is_visible("Pulled"));
    assert_eq!(game.content(), "1:key 4:bread10");
}

#[test]
fn the_window_works_with_keys_and_a_gamepad() {
    everywhere(|script, _| {
        let mut game = Game::new(&scene(script, "", ""));
        game.app.world.resource_mut::<WindowState>().cursor_locked = true;
        game.rest();
        game.add("Bread", 14.0);
        let locked = |game: &Game| game.app.world.resource::<WindowState>().cursor_locked;
        game.press(KeyCode::KeyI);
        assert!(game.is_visible("Window"));
        assert!(!locked(&game), "the mouse is free for the window");
        // Numbers do not use anything meanwhile.
        game.input().cursor = Vec2::ZERO;
        let slots = game.slots();
        let focused = |game: &Game| game.app.world.resource::<UiState>().focused;
        for _ in 0..12 {
            if focused(&game) == Some(slots[0]) {
                break;
            }
            game.press(KeyCode::ArrowDown);
        }
        assert_eq!(focused(&game), Some(slots[0]));
        assert_eq!(
            game.press(KeyCode::KeyF),
            ["Bread 13", "heals 5 with Bread"]
        );
        game.press(KeyCode::KeyX);
        assert_eq!(game.content(), "1:bread5 2:bread4 3:bread4");
        // Enter chooses, arrows go on, Enter puts it there.
        game.press(KeyCode::Enter);
        game.press(KeyCode::ArrowRight);
        assert_eq!(focused(&game), Some(slots[1]));
        game.press(KeyCode::Enter);
        assert_eq!(game.content(), "2:bread9 3:bread4");
        assert_eq!(game.press(KeyCode::KeyQ), ["Bread 4"]);
        assert_eq!(game.content(), "3:bread4");
        game.press(KeyCode::Escape);
        assert!(!game.is_visible("Window"));
        assert!(locked(&game), "the camera has the mouse again");

        game.input().add_pad(1, "Pad");
        game.pad(GamepadButton::RightThumb);
        assert!(game.is_visible("Window"));
        // It begins at the first slot, and the quick bar is below.
        assert_eq!(focused(&game), Some(slots[6]));
        for _ in 0..3 {
            game.pad(GamepadButton::DPadDown);
        }
        assert_eq!(focused(&game), Some(slots[0]));
        for _ in 0..2 {
            game.pad(GamepadButton::DPadRight);
        }
        assert_eq!(focused(&game), Some(slots[2]));
        assert_eq!(
            game.pad(GamepadButton::North),
            ["Bread 3", "heals 5 with Bread"]
        );
        game.pad(GamepadButton::West);
        assert_eq!(game.content(), "1:bread 3:bread2");
        let help = game.find("Help 3");
        let words = ["Key", "What"].map(|name| game.text(game.inside(help, name)));
        assert_eq!(words, ["RT", "Drop"]);
        // B only closes, it does not use what is in the quick bar too.
        assert_eq!(game.pad(GamepadButton::East), [""; 0]);
        assert!(!game.is_visible("Window"));
        game.press(KeyCode::KeyI);
        game.press(KeyCode::KeyI);
        assert!(!game.is_visible("Window"));
    });
}

#[test]
fn things_are_taken_dropped_and_saved() {
    everywhere(|script, save_as| {
        let around = [
            pickup("Breads", "bread", [10.0, 0.0, 0.0]),
            pickup("Torches", "torch", [20.0, 0.0, 0.0]),
        ]
        .concat();
        let fields = format!(r#""{save_as}": Text("bag")"#);
        let scene = scene(script, &fields, "") + &around;
        let mut game = Game::new(&scene);
        assert_eq!(game.play(0.5), [""; 0]);
        assert_eq!(game.walk(9.5, 0.0), ["Bread 2", "holds Bread"]);
        assert!(game.all("Breads").is_empty());
        let note = game.find("Note");
        assert_eq!(game.text(note), "+2  Bread");
        // Dropped in front, and not taken again before the player went away.
        assert_eq!(game.send("drop", vec![1.0.into(), 1.0.into()]), ["Bread 1"]);
        assert_eq!(game.play(1.0), [""; 0]);
        let dropped = game.find("dropped 1");
        let place = game
            .app
            .world
            .get::<Transform>(dropped)
            .unwrap()
            .translation;
        assert!(
            (place - Vec3::new(9.5, 0.0, -1.2)).length() < 0.1,
            "{place}"
        );

        // The next time, everything is as it was.
        let read = |game: &mut Game| game.app.world.resource_mut::<Saves>().read("bag").unwrap();
        let saved = read(&mut game);
        let again = |saved: &Data| {
            let mut game = Game::new(&scene);
            let mut saves = game.app.world.resource_mut::<Saves>();
            saves.write("bag", saved).unwrap();
            game
        };
        let mut game = again(&saved);
        assert_eq!(game.play(0.5), ["Bread 1", "holds Bread"]);
        assert!(game.all("Breads").is_empty(), "it was taken before");
        assert_eq!(game.all("Torches").len(), 1);
        assert_eq!(game.walk(9.5, -1.0), ["Bread 2"]);
        assert!(game.all("dropped 1").is_empty());
        let saved = read(&mut game);
        let mut game = again(&saved);
        assert_eq!(game.play(0.5), ["Bread 2", "holds Bread"]);
        assert!(game.all("dropped 1").is_empty() && game.all("Breads").is_empty());

        // A new game.
        game.send("clear", Vec::new());
        let saved = read(&mut game);
        let mut game = again(&saved);
        assert_eq!(game.play(0.5), [""; 0]);
        assert_eq!(game.all("Breads").len(), 1);
    });
}

#[test]
fn what_does_not_fit_stays() {
    everywhere(|script, _| {
        let slots = if script.ends_with(".cs") {
            "Slots"
        } else {
            "slots"
        };
        let fields = format!(r#""{slots}": Number(1)"#);
        let scene = scene(script, &fields, "") + &pickup("Breads", "bread", [10.0, 0.0, 0.0]);
        let mut game = Game::new(&scene);
        game.rest();
        assert_eq!(game.slots().len(), 1);
        game.add("Bread", 9.0);
        assert_eq!(game.walk(9.5, 0.0), ["Bread 10"]);
        assert_eq!(game.all("Breads").len(), 1, "one is left");
        assert_eq!(
            game.press(KeyCode::Digit1),
            ["Bread 9", "heals 5 with Bread"]
        );
        assert_eq!(
            game.play(0.5),
            [""; 0],
            "the player has to come back for it"
        );
        game.walk(0.0, 0.0);
        assert_eq!(game.walk(9.5, 0.0), ["Bread 10"]);
        assert!(game.all("Breads").is_empty());
    });
}

#[test]
fn it_works_in_2d() {
    everywhere(|script, _| {
        let scene =
            scene(script, "", r#""Dimension": D2,"#) + &pickup("Herbs", "herb", [10.0, 1.0, 0.0]);
        let mut game = Game::new(&scene);
        game.play(0.5);
        let sign = game.find("Sign");
        assert_eq!(game.app.world.get::<UiIcon>(sign).unwrap().name, "plant");
        assert_eq!(game.walk(9.5, 0.0), ["Herb 3", "holds Herb"]);
        assert!(game.all("Sign").is_empty());
        assert_eq!(game.send("drop", vec![1.0.into()]), ["Herb 0", "holds "]);
        assert_eq!(game.all("Sign").len(), 1);
    });
}

/// In every window, each part is where it can be seen or scrolled to.
#[test]
fn the_window_fits_on_every_screen() {
    everywhere(|script, _| {
        let mut game = Game::new(&scene(script, "", ""));
        game.rest();
        game.add("Bread", 14.0);
        for (width, height) in [
            (1920, 1080),
            (1280, 720),
            (1024, 768),
            (2560, 1080),
            (390, 844),
            (844, 390),
        ] {
            game.look(width, height);
            game.rest();
            let what = format!("{width}x{height}");
            let bar = game.find("Bar");
            let screen = Vec2::new(width as f32, height as f32);
            let area = |game: &Game, entity| {
                let area = game.app.world.resource::<UiState>().area(entity);
                area.unwrap_or_else(|| panic!("{what}: not shown"))
            };
            let on_screen = |area: real_ui::Area| {
                let end = area.min + area.size;
                area.min.min_element() >= 0.0 && end.x <= screen.x && end.y <= screen.y
            };
            assert!(on_screen(area(&game, bar)), "{what}");
            game.send("open", Vec::new());
            let window = game.find("Window");
            let window = area(&game, window);
            assert!(on_screen(window), "{what}: {window:?}");
            let slots = game.slots();
            for (index, cell) in slots.iter().enumerate() {
                let cell = area(&game, *cell);
                let end = cell.min.x + cell.size.x;
                assert!(cell.min.x > window.min.x && end < window.min.x + window.size.x);
                for other in &slots[index + 1..] {
                    let other = area(&game, *other);
                    let apart = (cell.center() - other.center()).abs() / cell.size;
                    assert!(apart.max_element() >= 1.0, "{what}: slots cover each other");
                }
            }
            // What was chosen does not cover the slots, and all of it is inside its frame.
            let details = game.find("Details");
            let frame = area(&game, details);
            let left = game.find("Left");
            let left = area(&game, left);
            let apart = (frame.center() - left.center()).abs() * 2.0 - frame.size - left.size;
            assert!(apart.max_element() >= 0.0, "{what}: {frame:?} {left:?}");
            for name in ["Item picture", "Item name", "About", "Use", "Split", "Drop"] {
                let part = game.find(name);
                let part = area(&game, part);
                let (end, most) = (part.min + part.size, frame.min + frame.size);
                assert!(
                    part.min.cmpge(frame.min).all() && end.cmple(most + 0.5).all(),
                    "{what}: {name} {part:?} in {frame:?}"
                );
            }
            let help = game.find("Help");
            let help = area(&game, help);
            assert!(
                help.min.y + help.size.y <= left.min.y + left.size.y + 0.5
                    && help.size.x <= left.size.x + 0.5,
                "{what}: {help:?} {left:?}"
            );
            game.send("close", Vec::new());
        }
    });
}

/// The two prefabs that people add, with what lies around in them.
#[test]
fn the_prefabs_bring_things_to_try() {
    // Named as the editor does it.
    for (name, object) in [
        ("inventory", "Inventory"),
        ("inventory-typescript", "inventory-typescript"),
    ] {
        let scene = format!(
            r#"{GROUND} (name: Some("Player"), components: {{ "Transform": (translation: (0, 1, 9)),
                "Scripts": [(file: "scripts/player.lua")] }}),
            (name: Some("{object}"), prefab: Some("{HOME}/{name}.prefab.ron"), components: {{ "Transform": () }}),"#
        );
        let mut game = Game::new(&scene);
        assert_eq!(game.play(0.5), [""; 0]);
        let mut said = Vec::new();
        for x in [-1.4, 0.0, 1.4] {
            for z in [0.0, 1.0] {
                said.extend(game.walk(x, z));
            }
        }
        for item in [
            "Healing potion 2",
            "Bread 2",
            "Herb 3",
            "Log 4",
            "Torch 1",
            "Old key 1",
        ] {
            assert!(said.iter().any(|line| line == item), "{item}: {said:?}");
        }
        game.app
            .world
            .resource_mut::<Input>()
            .set_key(KeyCode::KeyI, true);
        game.rest();
        assert!(game.is_visible("Window"));
    }
}
