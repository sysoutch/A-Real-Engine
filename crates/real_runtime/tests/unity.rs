//! Ordinary scripts from Unity, saved into a project as they are, play in a
//! scene of this engine. They are in the folder next to this file.

use std::cell::RefCell;
use std::path::Path;
use std::sync::Once;

use real_engine::prelude::*;
use real_physics::Velocity;
use real_scene::{Prefabs, Scene, Scenes};
use real_script::{Property, ScriptEvent, ScriptEvents, ScriptFiles};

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
    /// A game with scripts from the folder `unity` and others, or `None`
    /// without a .NET SDK.
    fn new(files: &[&str], more: &[(&str, &str)], scene: &str) -> Option<Self> {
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
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/unity");
        let mut scripts = app.world.resource_mut::<ScriptFiles>();
        for file in files {
            let text = std::fs::read_to_string(folder.join(file)).expect(file);
            scripts.set(format!("scripts/{file}"), text);
        }
        for (file, text) in more {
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

    fn prefab(&mut self, name: &str, text: &str) {
        let scene = Scene::from_ron(text).expect(name);
        let mut prefabs = self.0.world.resource_mut::<Prefabs>();
        prefabs
            .0
            .insert(format!("prefabs/{name}.prefab.ron"), scene);
    }

    fn play(&mut self, seconds: f32) -> Vec<String> {
        for _ in 0..(seconds / FRAME).round() as usize {
            self.0.tick(FRAME);
        }
        said()
    }

    fn key(&mut self, key: KeyCode, down: bool) {
        self.0.world.resource_mut::<Input>().set_key(key, down);
    }

    fn find(&mut self, name: &str) -> Entity {
        let mut all = self.0.world.query::<(Entity, &Name)>();
        let found = all
            .iter(&self.0.world)
            .find(|(_, other)| other.as_str() == name);
        found.unwrap_or_else(|| panic!("there is no {name}")).0
    }

    fn place(&mut self, name: &str) -> Vec3 {
        let entity = self.find(name);
        self.0.world.get::<Transform>(entity).unwrap().translation
    }
}

const WORLD: &str = r#"(version: 1, entities: [
    (name: Some("Ground 1"), components: {
        "Transform": (translation: (0, -0.5, 0)),
        "Collider": (shape: Box(size: (60, 1, 60))),
    }),
    (name: Some("Player"), components: {
        "Transform": (translation: (0, 1.5, 0)),
        "RigidBody": (kind: Dynamic),
        "Collider": (shape: Box(size: (1, 1, 1)), friction: 0),
        "Scripts": [(file: "scripts/PlayerController.cs", values: {
            "speed": Number(4), "jumpForce": Number(50),
        })],
    }),
    (name: Some("Camera"), components: {
        "Camera": (),
        "Scripts": [(file: "scripts/CameraFollow.cs", values: { "target": Text("Player") })],
    }),
    (name: Some("Coin (3)"), components: {
        "Transform": (translation: (0, 0.5, -3)),
        "Collider": (shape: Box(size: (1, 1, 1)), sensor: true),
        "Scripts": [(file: "scripts/Pickup.cs", values: {
            "value": Number(5), "effect": Text("Glitter"),
        })],
    }),
])"#;

#[test]
fn a_player_walks_jumps_and_collects_and_a_camera_follows() {
    let files = ["PlayerController.cs", "CameraFollow.cs", "Pickup.cs"];
    let Some(mut game) = Game::new(&files, &[], WORLD) else {
        return;
    };
    game.prefab(
        "Glitter",
        r#"(version: 1, entities: [(name: Some("Glitter"))])"#,
    );
    assert_eq!(game.play(1.0), ["Landed on Ground 1 hard"]);
    // Ten behind the player is +10 in this engine.
    let camera = game.place("Camera");
    assert!(camera.distance(Vec3::new(0.0, 5.5, 10.0)) < 0.1, "{camera}");

    game.key(KeyCode::Space, true);
    let jump = game.play(0.3);
    assert_eq!(jump, ["Jumped from Ground 1", "Left Ground 1"]);
    game.key(KeyCode::Space, false);
    // [Range] does not let more than 10 through.
    let up = game.place("Player").y;
    assert!((2.0..4.0).contains(&up), "{up}");
    assert_eq!(game.play(3.0), ["Landed on Ground 1 hard"]);

    // W goes forward in Unity, which is where cameras look here, too.
    game.key(KeyCode::KeyW, true);
    assert_eq!(game.play(0.65), ["Score: 5", "Pickup gone"]);
    let ahead = game.place("Player").z;
    assert!((-3.0..-2.0).contains(&ahead), "{ahead}");
    game.find("Glitter");
    game.play(0.6);
    let mut names = game.0.world.query::<&Name>();
    let left: Vec<&str> = names.iter(&game.0.world).map(Name::as_str).collect();
    assert!(
        !left.contains(&"Glitter") && !left.contains(&"Coin (3)"),
        "{left:?}"
    );
    let camera = game.place("Camera");
    let player = game.place("Player");
    assert!(
        camera.z > player.z + 9.0 && camera.z < player.z + 11.0,
        "{camera} {player}"
    );
}

#[test]
fn a_spawner_waits_in_a_coroutine() {
    let scene = r#"(version: 1, entities: [
        (name: Some("Spawner"), components: {
            "Scripts": [(file: "scripts/Spawner.cs", values: {
                "enemyPrefab": Text("Enemy"), "spawnPoints": Text("Left, Right"), "interval": Number(0.2),
            })],
        }),
        (name: Some("Left"), components: { "Transform": (translation: (-4, 0, 2)) }),
        (name: Some("Right"), components: { "Transform": (translation: (4, 0, 2)) }),
    ])"#;
    let Some(mut game) = Game::new(&["Spawner.cs", "Enemy.cs"], &[], scene) else {
        return;
    };
    let enemy = r#"(version: 1, entities: [(name: Some("Enemy"), components: {
        "Scripts": [(file: "scripts/Enemy.cs")],
    })])"#;
    game.prefab("Enemy", enemy);
    assert_eq!(game.play(0.45), ["Get ready"]);
    assert_eq!(
        game.play(0.1),
        ["Enemy awake", "Enemy 1 has 2 and 1 are there"]
    );
    assert_eq!(game.place("Enemy 1"), Vec3::new(-4.0, 0.0, 2.0));
    assert_eq!(
        game.play(0.2),
        ["Enemy awake", "Enemy 2 has 2 and 2 are there"]
    );
    assert_eq!(game.place("Enemy 2"), Vec3::new(4.0, 0.0, 2.0));
    let rest = game.play(1.5);
    assert_eq!(
        rest,
        ["Enemy awake", "Enemy 3 has 2 and 3 are there", "Wave over"]
    );
}

#[test]
fn a_platformer_runs_and_jumps_in_2d() {
    let scene = r#"(version: 1, entities: [
        (name: Some("Camera"), components: { "Camera": (projection: Orthographic(height: 10)) }),
        (name: Some("Floor"), components: {
            "Transform": (translation: (0, -0.5, 0)),
            "Dimension": D2,
            "Collider": (shape: Box(size: (20, 1, 1))),
        }),
        (name: Some("Spikes"), components: {
            "Transform": (translation: (-6, 0.5, 0)),
            "Dimension": D2,
            "Collider": (shape: Box(size: (1, 1, 1)), sensor: true),
        }),
        (name: Some("Hero"), components: {
            "Transform": (translation: (0, 1, 5)),
            "Dimension": D2,
            "RigidBody": (kind: Dynamic, lock_rotation: (true, true, true)),
            "Collider": (shape: Box(size: (1, 1, 1)), friction: 0),
            "Sprite": (),
            "Scripts": [(file: "scripts/PlatformerPlayer.cs", values: { "groundCheck": Text("Feet") })],
        }),
        (name: Some("Feet"), parent: Some(3), components: { "Transform": (translation: (0, -0.5, 0)) }),
    ])"#;
    let Some(mut game) = Game::new(&["PlatformerPlayer.cs"], &[], scene) else {
        return;
    };
    assert_eq!(game.play(1.0), ["On Floor"]);
    game.key(KeyCode::Space, true);
    assert_eq!(game.play(0.3), ["Up, and the box says True"]);
    let place = game.place("Hero");
    assert!(place.y > 1.5 && place.z == 5.0, "{place}");
    game.play(1.5);
    game.key(KeyCode::ArrowLeft, true);
    game.play(0.5);
    let hero = game.find("Hero");
    assert!(game.0.world.get::<Sprite>(hero).unwrap().flip_x);
    let speed = game.0.world.get::<Velocity>(hero).unwrap().linear.x;
    assert!((speed + 6.0).abs() < 0.1, "{speed}");
    // The spikes start the scene again.
    assert_eq!(game.play(0.6), ["Ouch"]);
    game.key(KeyCode::ArrowLeft, false);
    game.play(1.0);
    assert!(game.place("Hero").x > -4.0);
}

#[test]
fn most_of_what_scripts_ask_for_is_there() {
    let scene = r##"(version: 1, entities: [
        (name: Some("Camera"), components: { "Camera": () }),
        (name: Some("Checks"), components: {
            "Transform": (translation: (1, 0, -3)),
            "Scripts": [(file: "scripts/Checks.cs", values: {
                "mood": Text("Angry"), "tint": Text("#ff8800"), "stats.health": Number(9),
                "numbers": Text("1, 3, 5"), "words": Text("a | b c"), "key": Text("Q"),
                "place": Vector((1, 2, 3)), "turned": Vector((0, 90, 0)), "limited": Number(99),
                "child": Text("Child"), "clip": Text("coin"),
            })],
        }),
        (name: Some("Child"), parent: Some(1), components: { "Transform": (translation: (0, 1, -2)) }),
        (name: Some("Start button"), components: { "UiElement": (), "UiPanel": (), "UiButton": () }),
        (name: Some("Volume"), components: { "UiElement": (), "UiBar": (slider: true) }),
        (name: Some("Title"), components: { "UiElement": (), "UiText": (text: "Hello") }),
    ])"##;
    let Some(mut game) = Game::new(&["Checks.cs"], &[], scene) else {
        return;
    };
    let answer = game.play(1.0);
    assert_eq!(answer, ["all is right"]);
    let (button, slider) = (game.find("Start button"), game.find("Volume"));
    let mut events = game.0.world.resource_mut::<ScriptEvents>();
    events.0.push(ScriptEvent {
        target: button,
        name: "on_click",
        arguments: vec![button.into()],
    });
    events.0.push(ScriptEvent {
        target: slider,
        name: "on_change",
        arguments: vec![slider.into(), 0.4.into()],
    });
    assert_eq!(game.play(0.1), ["used start", "used slider 4.0"]);
}

#[test]
fn the_inspector_shows_the_fields_of_unity() {
    let files = ["PlayerController.cs", "Pickup.cs", "Checks.cs"];
    let Some(mut game) = Game::new(&files, &[], r#"(version: 1, entities: [])"#) else {
        return;
    };
    let mut fields = |file: &str| loop {
        match real_script::properties(&mut game.0.world, file) {
            Ok(fields) => break fields,
            Err(problem) if problem.contains("compiled") => {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Err(problem) => panic!("{problem}"),
        }
    };
    let named = |name: &str, value| (name.to_string(), value);
    // Private fields too, in the order of the file, but no hidden ones.
    assert_eq!(
        fields("scripts/PlayerController.cs"),
        [
            named("speed", Property::Number(5.0)),
            named("jumpForce", Property::Number(5.0)),
            named("groundMask", Property::Number(0.0)),
        ]
    );
    let text = |text: &str| Property::Text(text.into());
    assert_eq!(
        fields("scripts/Pickup.cs"),
        [
            named("value", Property::Number(1.0)),
            named("spinSpeed", Property::Number(90.0)),
            named("effect", text("")),
        ]
    );
    let all = fields("scripts/Checks.cs");
    let of = |name: &str| &all.iter().find(|(other, _)| other == name).expect(name).1;
    assert_eq!(of("mood"), &text("Calm"));
    assert_eq!(of("tint"), &text("#ffffff"));
    assert_eq!(of("stats.health"), &Property::Number(7.0));
}

#[test]
fn a_mistake_says_what_to_write_instead() {
    let script = r#"
using UnityEngine;
using UnityEngine.AI;
public class Walker : MonoBehaviour
{
    void Update()
    {
        GetComponent<Renderer>().material.color = Color.red;
        int layer = LayerMask.NameToLayer("Ground");
        transform.Wobble();
        var way = Time.deltaTime + Random.value;
    }
}
"#;
    let scene = r#"(version: 1, entities: [(name: Some("A"), components: {
        "Scripts": [(file: "scripts/Walker.cs")],
    })])"#;
    let Some(mut game) = Game::new(&[], &[("Walker.cs", script)], scene) else {
        return;
    };
    let problems = game.play(0.1);
    assert_eq!(problems.len(), 3, "{problems:#?}");
    let told = |line: u32, part: &str| {
        let start = format!("! scripts/Walker.cs:{line}: ");
        let found = problems
            .iter()
            .any(|one| one.starts_with(&start) && one.contains(part));
        assert!(found, "{start}{part} is not in {problems:#?}");
    };
    told(
        8,
        "A Real Engine has no `Material.color`. Materials are files",
    );
    told(9, "Layers have no names here");
    told(10, "the guide \"Scripts from Unity\" says what to use here");
}

#[test]
fn an_empty_field_and_a_wrong_name_are_reported() {
    let script = r#"using UnityEngine;
public class Aimer : MonoBehaviour
{
    [SerializeField] private Transform target;
    [SerializeField] private Rigidbody body;
    void OnTriggerEnter2D(Collider2D other) { }
    void OnGUI() { }
    void Update()
    {
        transform.LookAt(target.position);
    }
}
"#;
    let scene = r#"(version: 1, entities: [(name: Some("A"), components: {
        "Scripts": [(file: "scripts/Aimer.cs", values: { "body": Text("Nobody") })],
    })])"#;
    let Some(mut game) = Game::new(&[], &[("Aimer.cs", script)], scene) else {
        return;
    };
    let said = game.play(0.1);
    assert_eq!(said.len(), 3, "{said:#?}");
    assert!(
        said[0].starts_with("Warning: Aimer.OnGUI is never called"),
        "{said:#?}"
    );
    assert!(said[1].contains("`body` names `Nobody`"), "{said:#?}");
    let last = &said[2];
    assert!(last.starts_with("! scripts/Aimer.cs:10: "), "{last}");
    assert!(
        last.contains("These fields are empty: `target`, `body`"),
        "{last}"
    );
}

/// Files without `using UnityEngine;` mean the engine's own names, also next to
/// others that have it.
#[test]
fn both_kinds_of_scripts_live_in_one_game() {
    let native = r#"
public class Native : Script
{
    public float speed = 2;
    public override void Start() => Print($"native {Time.Delta() > 0} {Input.Key("a")} {Entity.Position}");
    public override void Update(float dt)
    {
        Entity.Position += Vector.Right * speed * dt;
        if (Find("Guest").Script<Guest>().Count == 3) Find("Guest").Send("Hello", Entity);
    }
}
"#;
    let guest = r#"// A comment first.
using System; using UnityEngine;
using UnityEngine.SceneManagement;
public class Guest : MonoBehaviour
{
    public int Count { get; private set; }
    void Update() { Count++; }
    void Hello(GameObject from)
    {
        Scene scene = SceneManager.GetActiveScene();
        Debug.Log($"{scene.name}: {from.name} {from.GetComponent<Native>().speed} {Time.time > 0} {Random.Range(1, 2)}");
    }
}
"#;
    let scene = r#"(version: 1, entities: [
        (name: Some("Host"), components: { "Scripts": [(file: "scripts/native.cs")] }),
        (name: Some("Guest"), components: { "Scripts": [(file: "scripts/Guest.cs")] }),
    ])"#;
    let files = [("native.cs", native), ("Guest.cs", guest)];
    let Some(mut game) = Game::new(&[], &files, scene) else {
        return;
    };
    let said = game.play(0.2);
    assert_eq!(said, ["native True False (0, 0, 0)", "Test: Host 2 True 1"]);
    assert!(game.place("Host").x > 0.3);
}

#[test]
fn a_character_controller_walks_with_its_own_gravity() {
    let script = r#"using UnityEngine;
public class Walker : MonoBehaviour
{
    public CharacterController controller;
    Vector3 velocity;
    void Start() { controller = GetComponent<CharacterController>(); }
    void Update()
    {
        if (controller.isGrounded && velocity.y < 0) velocity.y = -2f;
        Vector3 move = transform.right * Input.GetAxisRaw("Horizontal") + transform.forward * Input.GetAxisRaw("Vertical");
        controller.Move(move * 3f * Time.deltaTime);
        if (Input.GetButtonDown("Jump") && controller.isGrounded) velocity.y = Mathf.Sqrt(2f * -2f * -9.81f);
        velocity.y += -9.81f * Time.deltaTime;
        controller.Move(velocity * Time.deltaTime);
    }
}
"#;
    let scene = r#"(version: 1, entities: [
        (name: Some("Ground"), components: {
            "Transform": (translation: (0, -0.5, 0)), "Collider": (shape: Box(size: (60, 1, 60))),
        }),
        (name: Some("Walker"), components: {
            "Transform": (translation: (0, 2, 0)),
            "Collider": (shape: Capsule(radius: 0.4, height: 1.8)),
            "CharacterController": (),
            "Scripts": [(file: "scripts/Walker.cs")],
        }),
    ])"#;
    let Some(mut game) = Game::new(&[], &[("Walker.cs", script)], scene) else {
        return;
    };
    game.key(KeyCode::KeyW, true);
    let nothing: [&str; 0] = [];
    assert_eq!(game.play(1.0), nothing);
    game.key(KeyCode::KeyW, false);
    let place = game.place("Walker");
    assert!(
        (place.z + 3.0).abs() < 0.2 && (place.y - 0.9).abs() < 0.1,
        "{place}"
    );
    game.key(KeyCode::Space, true);
    let mut highest: f32 = 0.0;
    for _ in 0..60 {
        game.play(FRAME);
        highest = highest.max(game.place("Walker").y);
    }
    // It wanted two meters.
    assert!((2.6..3.1).contains(&highest), "{highest}");
}

/// Changing a script while the game runs keeps its values, its place in the
/// frame and what buttons call.
#[test]
fn a_new_version_goes_on_where_the_old_one_was() {
    let script = r#"using UnityEngine; using UnityEngine.UI;
public class Counter : MonoBehaviour
{
    [SerializeField] float step = 1;
    int count;
    [SerializeField] Transform other;
    void Start() { GetComponent<Button>().onClick.AddListener(Press); }
    void OnEnable() { Debug.Log("enabled " + count); }
    void Press() { count++; Debug.Log("one " + count + " " + step + " " + other.name); }
}
"#;
    let scene = r#"(version: 1, entities: [
        (name: Some("Button"), components: {
            "UiElement": (), "UiButton": (),
            "Scripts": [(file: "scripts/Counter.cs", values: { "other": Text("Other") })],
        }),
        (name: Some("Other")),
    ])"#;
    let Some(mut game) = Game::new(&[], &[("Counter.cs", script)], scene) else {
        return;
    };
    let press = |game: &mut Game| {
        let button = game.find("Button");
        let click = ScriptEvent {
            target: button,
            name: "on_click",
            arguments: vec![button.into()],
        };
        game.0.world.resource_mut::<ScriptEvents>().0.push(click);
        game.play(FRAME)
    };
    game.play(0.1);
    assert_eq!(press(&mut game), ["one 1 1 Other"]);
    let next = script
        .replace("\"one \"", "\"two \"")
        .replace("step = 1", "step = 5");
    game.0
        .world
        .resource_mut::<ScriptFiles>()
        .set("scripts/Counter.cs", next);
    let mut told = Vec::new();
    for _ in 0..400 {
        told.extend(game.play(FRAME));
        if !told.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    assert_eq!(told, ["enabled 1", "The C# scripts were loaded again"]);
    assert_eq!(press(&mut game), ["two 2 5 Other"]);
}

#[test]
fn everything_is_called_in_the_order_of_unity() {
    let wall = |number: u32, z: f32| {
        format!(
            r#"(name: Some("Wall {number}"), components: {{
                "Transform": (translation: (0, 0.5, {z})), "Collider": (shape: Box(size: (1, 1, 1))),
            }}),"#
        )
    };
    let scene = format!(
        r#"(version: 1, entities: [
        (name: Some("Order"), components: {{
            "Scripts": [(file: "scripts/Order.cs", values: {{
                "bulletPrefab": Text("Bullet"), "template": Text("Template"), "door": Text("Door"),
            }})],
        }}),
        {}{}
        (name: Some("Template"), components: {{
            "Transform": (translation: (9, 0, 9)),
            "Scripts": [(file: "scripts/Target.cs", values: {{ "points": Number(25) }})],
        }}),
        (name: Some("Door"), components: {{
            "Transform": (translation: (-9, 0, 0)), "Collider": (shape: Box(size: (1, 1, 1))),
        }}),
        (name: Some("Inside"), parent: Some(4), components: {{ "Scripts": [(file: "scripts/Target.cs")] }}),
    ])"#,
        wall(1, -5.0),
        wall(2, -10.0)
    );
    let Some(mut game) = Game::new(&["Order.cs", "Target.cs"], &[], &scene) else {
        return;
    };
    let bullet = r#"(version: 1, entities: [(name: Some("Bullet"), components: {
        "RigidBody": (kind: Dynamic, gravity_scale: 0), "Collider": (shape: Sphere(radius: 0.1)),
    })])"#;
    game.prefab("Bullet", bullet);
    assert_eq!(game.play(2.0), ["all is right"]);
    // The scene started again. The first one was kept, and the second went.
    let mut names = game.0.world.query::<&Name>();
    let names: Vec<&str> = names.iter(&game.0.world).map(Name::as_str).collect();
    let count = |name: &str| names.iter().filter(|other| **other == name).count();
    assert_eq!(
        (count("Order"), count("Door"), count("Template")),
        (1, 1, 1),
        "{names:?}"
    );
}

#[test]
fn triggers_and_the_mouse_reach_scripts() {
    let scene = r#"(version: 1, entities: [
        (name: Some("Camera"), components: { "Camera": (), "Transform": (translation: (0, 0, 10)) }),
        (name: Some("Zone"), components: {
            "Collider": (shape: Box(size: (2, 2, 2)), sensor: true),
            "Scripts": [(file: "scripts/Zone.cs")],
        }),
        (name: Some("Ball"), components: {
            "Transform": (translation: (0, 3, 0)),
            "RigidBody": (kind: Dynamic),
        }),
        (name: Some("Skin"), parent: Some(2), components: { "Collider": (shape: Sphere(radius: 0.5)) }),
    ])"#;
    let Some(mut game) = Game::new(&["Zone.cs"], &[], scene) else {
        return;
    };
    // The part of the object that touched, and the body it belongs to.
    assert_eq!(
        game.play(2.0),
        ["Zone in: Skin Ball", "Zone out: Skin stayed"]
    );
    let window = game.0.world.resource::<WindowState>();
    let middle = Vec2::new(window.width as f32, window.height as f32) / 2.0;
    game.0.world.resource_mut::<Input>().cursor = middle;
    assert_eq!(game.play(FRAME * 2.0), ["mouse over Zone"]);
    let mut button = |down| {
        game.0
            .world
            .resource_mut::<Input>()
            .set_mouse(MouseButton::Left, down)
    };
    button(true);
    let said = game.play(FRAME * 2.0);
    let at = format!("mouse down ({:.2}, {:.2}, 0.00)", middle.x, middle.y);
    assert_eq!(said, [at.as_str()]);
    game.0
        .world
        .resource_mut::<Input>()
        .set_mouse(MouseButton::Left, false);
    assert_eq!(game.play(FRAME * 2.0), ["mouse up"]);
    game.0.world.resource_mut::<Input>().cursor = Vec2::ZERO;
    assert_eq!(game.play(FRAME * 2.0), ["mouse gone"]);
}

/// What the layer is made of can be used without it, in every language.
#[test]
fn every_language_has_the_functions_behind_it() {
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
        let Some(mut game) = Game::new(&[], &[(name, text)], scene) else {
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
        let Some(mut game) = Game::new(&[], &files, &scene) else {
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

#[test]
fn menus_sounds_and_animations_work() {
    let scene = r#"(version: 1, entities: [
        (name: Some("Menu"), components: {
            "UiElement": (), "UiButton": (),
            "Scripts": [(file: "scripts/Menu.cs", values: {
                "toggle": Text("Sound"), "dropdown": Text("Quality"), "field": Text("Player name"),
                "bar": Text("Health"), "panel": Text("Panel"), "clip": Text("coin"),
                "animator": Text("Hero"), "smoke": Text("Smoke"),
            })],
        }),
        (name: Some("Sound"), components: { "UiElement": (), "UiToggle": () }),
        (name: Some("Quality"), components: { "UiElement": (), "UiChoice": () }),
        (name: Some("Player name"), components: { "UiElement": (), "UiField": () }),
        (name: Some("Health"), components: { "UiElement": (), "UiBar": () }),
        (name: Some("Panel"), components: { "UiElement": (), "UiPanel": () }),
        (name: Some("Hero"), components: { "Transform": (), "AnimationStates": () }),
        (name: Some("Smoke"), components: { "Transform": (), "ParticleEmitter": () }),
    ])"#;
    let Some(mut game) = Game::new(&["Menu.cs"], &[], scene) else {
        return;
    };
    std::thread::sleep(std::time::Duration::from_millis(20));
    let mut told = game.play(FRAME * 3.0);
    std::thread::sleep(std::time::Duration::from_millis(20));
    told.extend(game.play(FRAME * 5.0));
    assert_eq!(told, ["all is right"]);
    let smoke = game.find("Smoke");
    let smoke = game.0.world.get::<real_particles::ParticleEmitter>(smoke);
    assert!(!smoke.unwrap().is_playing());
    let menu = game.find("Menu");
    let sound = game.find("Sound");
    let quality = game.find("Quality");
    let field = game.find("Player name");
    for (target, name, value) in [
        (menu, "on_click", None),
        (sound, "on_toggle", Some(real_script::Data::Bool(false))),
        (quality, "on_choose", Some(1.0.into())),
        (field, "on_submit", Some("Kim".into())),
    ] {
        let mut arguments = vec![target.into()];
        arguments.extend(value);
        let event = ScriptEvent {
            target,
            name,
            arguments,
        };
        game.0.world.resource_mut::<ScriptEvents>().0.push(event);
    }
    let told = game.play(FRAME * 2.0);
    assert_eq!(told, ["clicked", "toggle False", "choice 1", "text Kim"]);
}

/// The script in our notes has to work as well.
#[test]
fn the_script_in_the_notes_plays() {
    let guide =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../memory-bank/scripts-from-unity.md");
    let guide = std::fs::read_to_string(guide).expect("the notes are there");
    let (_, script) = guide.split_once("```csharp").expect("it has a script");
    let (script, _) = script.split_once("```").expect("the script has an end");
    let Some(mut game) = Game::new(&[], &[("PlayerController.cs", script)], WORLD_OF_GUIDE) else {
        return;
    };
    let nothing: [&str; 0] = [];
    assert_eq!(game.play(1.0), nothing);
    game.key(KeyCode::Space, true);
    game.key(KeyCode::KeyD, true);
    assert_eq!(game.play(0.4), nothing);
    let place = game.place("Player");
    assert!(place.y > 1.2 && place.x > 0.8, "{place}");
}

const WORLD_OF_GUIDE: &str = r#"(version: 1, entities: [
    (name: Some("Ground"), components: {
        "Transform": (translation: (0, -0.5, 0)), "Collider": (shape: Box(size: (60, 1, 60))),
    }),
    (name: Some("Player"), components: {
        "Transform": (translation: (0, 0.5, 0)), "RigidBody": (kind: Dynamic),
        "Collider": (shape: Box(size: (1, 1, 1)), friction: 0),
        "Scripts": [(file: "scripts/PlayerController.cs")],
    }),
])"#;

/// `prefer_unity` in `dotnet.rs` has to know every name that means two things.
#[test]
fn all_names_that_mean_two_things_are_known() {
    let script = r#"
using System.Reflection;
public class Names : Script
{
    static IEnumerable<string> In(Assembly library, params string[] places) => library.GetExportedTypes()
        .Where(type => places.Contains(type.Namespace) && !type.IsNested).Select(type => type.Name.Split('`')[0]);
    public override void Start()
    {
        var engine = typeof(Entity).Assembly;
        // What every script of a game sees without asking for it.
        var seen = In(engine, "RealEngine").ToHashSet();
        foreach (var library in new[] { typeof(object), typeof(List<int>), typeof(Enumerable), typeof(HashSet<int>), typeof(Console) })
            seen.UnionWith(In(library.Assembly, "System", "System.Collections.Generic", "System.Linq"));
        foreach (var place in engine.GetExportedTypes().Select(type => type.Namespace).Distinct().Order())
            if (place != "RealEngine" && place != "RealEngine.Internal")
                Print(place + ": " + string.Join(" ", In(engine, place).Where(seen.Contains).Distinct().Order()));
    }
}
"#;
    let scene = r#"(version: 1, entities: [(name: Some("A"), components: {
        "Scripts": [(file: "scripts/Names.cs")],
    })])"#;
    let Some(mut game) = Game::new(&[], &[("Names.cs", script)], scene) else {
        return;
    };
    let mut told = game.play(FRAME * 2.0);
    told.retain(|line| !line.ends_with(": "));
    let known = [
        "UnityEngine: Camera Input Material Object Physics Random Ray Terrain Time",
        "UnityEngine.SceneManagement: Scene",
    ];
    assert_eq!(told, known);
}

#[test]
fn a_hunter_patrols_and_chases_around_walls() {
    let scene = r#"(version: 1, entities: [
        (name: Some("Ground"), components: {
            "Transform": (translation: (0, -0.5, 0)), "Collider": (shape: Box(size: (24, 1, 24))),
        }),
        (name: Some("Wall"), components: {
            "Transform": (translation: (0, 1, 2)), "Collider": (shape: Box(size: (1, 2, 16))),
        }),
        (name: Some("Player"), components: { "Transform": (translation: (6, 1, 0)) }),
        (name: Some("A"), components: { "Transform": (translation: (-5, 0, 6)) }),
        (name: Some("B"), components: { "Transform": (translation: (5, 0, 6)) }),
        (name: Some("Hunter"), components: {
            "Transform": (translation: (-5, 1, 0)),
            "Collider": (shape: Capsule(radius: 0.5, height: 2)),
            "RigidBody": (kind: Kinematic),
            "NavAgent": (),
            "Scripts": [(file: "scripts/Hunter.cs", values: {
                "player": Text("Player"), "waypoints": Text("A, B"),
            })],
        }),
    ])"#;
    let Some(mut game) = Game::new(&["Hunter.cs"], &[], scene) else {
        return;
    };
    let told = game.play(14.0);
    assert_eq!(
        told,
        [
            "ground at 0.0",
            "PathComplete True True True",
            "blocked True",
            "reached A",
            "reached B",
            "caught, PathComplete",
            "rests True",
        ]
    );
    let place = game.place("Hunter");
    assert!((place.y - 1.0).abs() < 0.05, "{place}");
}
