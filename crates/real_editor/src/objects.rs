//! Ready-made objects for the Create menu.

use real_engine::prelude::*;
use real_scene::{RawValue, Registry, Value};

use crate::document::Node;
use crate::interface::is_interface;

pub struct Template {
    pub group: &'static str,
    pub name: &'static str,
    /// Components as in a scene file. Missing fields get their defaults.
    parts: &'static [(&'static str, &'static str)],
}

const fn template(
    group: &'static str,
    name: &'static str,
    parts: &'static [(&'static str, &'static str)],
) -> Template {
    Template { group, name, parts }
}

const BALL: (&str, &str) = ("Collider", "(shape: Sphere(radius: 0.5))");
const BODY: (&str, &str) = ("RigidBody", "()");
const FLAT: (&str, &str) = ("Dimension", "D2");
const SPRITE: (&str, &str) = ("Sprite", "()");

/// A small gem, to begin with something that has colors.
const LETTER_PICTURE: &str = r#"(
    text: " *%#S+: \n%%%S*;;,\n:+?%+:. \n   +*.  ",
    colors: " 211133 \n00244555\n2223555 \n   245  ",
    palette: [(1.0, 0.72, 0.15, 1.0), (1.0, 0.86, 0.45, 1.0), (0.9, 0.5, 0.06, 1.0), (0.75, 0.36, 0.03, 1.0), (0.62, 0.27, 0.02, 1.0), (0.4, 0.15, 0.01, 1.0)],
    font: Some("monospace"),
    column: 0.5,
    size: 0.25,
    backing: (0.0, 0.0, 0.0, 1.0),
)"#;

/// The group of what lies along paths.
pub const PATH_EDGES: &str = "Path edges";

/// The group of trees and bushes.
pub const PLANTS: &str = "Plants";

/// The group of paths and roads that go along a few points on the ground.
pub const PATHS: &str = "Paths";

/// The group of cars and ships that are made from a few numbers.
pub const VEHICLES: &str = "Vehicles";

/// The group of things that are made from a few numbers, such as crates.
pub const THINGS: &str = "Things";

/// The group of people and animals that are made from a few numbers.
pub const FIGURES: &str = "Figures";

/// The group of square pieces of ground with a path on them.
pub const PATH_TILES: &str = "Path tiles";

/// The group of ground that can be dug. `ground.rs` makes what is in it.
pub const GROUND: &str = "Ground";

/// The group of rock that melts and the weapons for it.
pub const MELTING: &str = "Melting";

/// The group of figures that find their way, and what leads them.
pub const WALKING: &str = "Walking";

/// Where a weapon is, seen from the camera that holds it.
const IN_HAND: (&str, &str) = ("Transform", "(translation: (0.2, -0.17, -0.42))");

pub const TEMPLATES: &[Template] = &[
    template("", "Empty", &[]),
    template(
        "3D",
        "Cube",
        &[("MeshRenderer", "()"), ("Collider", "()")],
    ),
    template(
        "3D",
        "Sphere",
        &[("MeshRenderer", r#"(mesh: "sphere")"#), BALL],
    ),
    template("3D", "Cylinder", &[("MeshRenderer", r#"(mesh: "cylinder")"#)]),
    template(
        "3D",
        "Capsule",
        &[
            ("MeshRenderer", r#"(mesh: "capsule")"#),
            ("Collider", "(shape: Capsule(radius: 0.5, height: 2.0))"),
        ],
    ),
    template("3D", "Ring", &[("MeshRenderer", r#"(mesh: "ring")"#)]),
    template("3D", "Plane", &[("MeshRenderer", r#"(mesh: "plane")"#)]),
    template(
        "3D",
        "Water",
        &[("MeshRenderer", r#"(mesh: "water plane", material: "water")"#)],
    ),
    template(
        "3D",
        "Grass",
        &[("MeshRenderer", r#"(mesh: "grass patch", material: "grass")"#)],
    ),
    template(
        "3D",
        "Grass tufts",
        &[("MeshRenderer", r#"(mesh: "grass tufts", material: "grass")"#)],
    ),
    template(PLANTS, "Fir", &[("Plant", "(kind: Fir)")]),
    template(PLANTS, "Snowy fir", &[("Plant", "(kind: Fir, seed: 2, snow: 0.75)")]),
    template(PLANTS, "Tree", &[("Plant", "(kind: Leafy)")]),
    template(
        PLANTS,
        "Autumn tree",
        &[("Plant", "(kind: Leafy, seed: 4, leaf_color: (0.85, 0.27, 0.02))")],
    ),
    template(
        PLANTS,
        "Blossoming tree",
        &[("Plant", "(kind: Leafy, seed: 2, leaf_color: (0.86, 0.36, 0.46), blossoms: 0.6)")],
    ),
    template(PLANTS, "Bush", &[("Plant", "(kind: Bush)")]),
    template(GROUND, "Flat ground", &[("Terrain", "()")]),
    template(GROUND, "Hills", &[("Terrain", "()")]),
    template(GROUND, "Cliffs and river", &[("Terrain", "()")]),
    template(GROUND, "Rock arch and tunnels", &[("Terrain", "()")]),
    template(
        MELTING,
        "Meltable rock",
        &[
            ("MeshRenderer", r#"(mesh: "rock", material: "rock")"#),
            ("MeshCollider", "()"),
            ("Meltable", "()"),
            ("Transform", "(scale: (2.0, 2.0, 2.0))"),
        ],
    ),
    template(
        MELTING,
        "Heat beam",
        &[
            ("MeltWeapon", "(kind: HeatBeam)"),
            ("MeshRenderer", r#"(mesh: "heat beam", material: "heat beam")"#),
            IN_HAND,
        ],
    ),
    template(
        MELTING,
        "Cutting laser",
        &[
            ("MeltWeapon", "(kind: Laser)"),
            ("MeshRenderer", r#"(mesh: "cutting laser", material: "cutting laser")"#),
            IN_HAND,
        ],
    ),
    template(
        MELTING,
        "Plasma cannon",
        &[
            ("MeltWeapon", "(kind: Plasma)"),
            ("MeshRenderer", r#"(mesh: "plasma cannon", material: "plasma cannon")"#),
            IN_HAND,
        ],
    ),
    template(
        MELTING,
        "Thermite launcher",
        &[
            ("MeltWeapon", "(kind: Thermite)"),
            ("MeshRenderer", r#"(mesh: "thermite launcher", material: "thermite launcher")"#),
            IN_HAND,
        ],
    ),
    template(THINGS, "Crate", &[("Prop", "(kind: Crate)")]),
    template(THINGS, "Chest", &[("Prop", "(kind: Chest)")]),
    template(THINGS, "Barrel", &[("Prop", "(kind: Barrel)")]),
    template(THINGS, "Metal drum", &[("Prop", "(kind: Drum)")]),
    template(THINGS, "Rock", &[("Prop", "(kind: Rock)")]),
    template(THINGS, "Grass block", &[("Prop", "(kind: Block)")]),
    template(THINGS, "Snow block", &[("Prop", "(kind: Block, top: Snow)")]),
    template(THINGS, "Sand block", &[("Prop", "(kind: Block, top: Sand)")]),
    template(THINGS, "Mossy block", &[("Prop", "(kind: Block, top: Moss, moss: 0.9)")]),
    template(THINGS, "Paved block", &[("Prop", "(kind: Block, top: Slabs)")]),
    template(THINGS, "Planked block", &[("Prop", "(kind: Block, top: Planks)")]),
    template(THINGS, "Lava block", &[("Prop", "(kind: Block, top: Lava, moss: 0.0)")]),
    template(THINGS, "Leafy block", &[("Prop", "(kind: Block, body: Stone, top: Leaves)")]),
    template(THINGS, "Earth platform", &[("Prop", "(kind: Block, body: Earth, litter: Flowers)")]),
    template(THINGS, "Stone platform", &[("Prop", "(kind: Block, body: Stone, top: Moss, litter: Mushrooms, moss: 0.7)")]),
    template(THINGS, "Wooden platform", &[("Prop", "(kind: Block, body: Wood, top: Planks, moss: 0.0)")]),
    template(THINGS, "Ice block", &[("Prop", "(kind: IceBlock)")]),
    template(THINGS, "Coin", &[("Prop", "(kind: Coin)")]),
    template(THINGS, "Torch", &[("Prop", "(kind: Torch)")]),
    template(THINGS, "Fire bowl", &[("Prop", "(kind: Brazier)")]),
    template(THINGS, "Door", &[("Prop", "(kind: Door)")]),
    template(THINGS, "Window", &[("Prop", "(kind: Window)")]),
    template(THINGS, "Spikes", &[("Prop", "(kind: Spikes)")]),
    template(THINGS, "Ruin", &[("Prop", "(kind: Ruin)")]),
    template(THINGS, "Bare tree", &[("Prop", "(kind: Trunk)")]),
    template(THINGS, "Raft", &[("Prop", "(kind: Raft)")]),
    template(THINGS, "Jetty", &[("Prop", "(kind: Jetty)")]),
    template(THINGS, "Domino", &[("Prop", "(kind: Domino)")]),
    template(FIGURES, "Person", &[("Figure", "()"), ("AnimationPlayer", "(model: \"Person\", clip: \"Idle\")")]),
    template(FIGURES, "Explorer", &[("Figure", "(hair_color: (0.42, 0.115, 0.020), hat: Goggles, shirt: (0.66, 0.58, 0.44), vest: true, vest_color: (0.170, 0.035, 0.150), scarf: true, trousers: (0.030, 0.130, 0.135), shoes: (0.110, 0.055, 0.035), boots: true, bag: Satchel, bag_color: (0.330, 0.150, 0.055), eyes: (0.045, 0.250, 0.085), freckles: true)"), ("AnimationPlayer", "(model: \"Person\", clip: \"Idle\")")]),
    template(FIGURES, "Hiker", &[("Figure", "(hair: Short, hat: None, shirt: (0.06, 0.26, 0.07), sleeves: true, bag: Backpack, bag_color: (0.33, 0.15, 0.055), boots: true, seed: 2)"), ("AnimationPlayer", "(model: \"Person\", clip: \"Idle\")")]),
    template(FIGURES, "Farmer", &[("Figure", "(hair: Tail, hat: Straw, hat_color: (0.80, 0.56, 0.20), color: (0.24, 0.10, 0.055), hair_color: (0.012, 0.009, 0.010), shirt: (0.80, 0.70, 0.50), sleeves: true, vest: true, bag: Satchel, width: 0.95)"), ("AnimationPlayer", "(model: \"Person\", clip: \"Idle\")")]),
    template(FIGURES, "Wizard", &[("Figure", "(hair: Long, hat: Pointed, hat_color: (0.24, 0.05, 0.30), color: (0.88, 0.58, 0.44), hair_color: (0.80, 0.70, 0.50), shirt: (0.24, 0.05, 0.30), sleeves: true)"), ("AnimationPlayer", "(model: \"Person\", clip: \"Idle\")")]),
    template(FIGURES, "Strong person", &[("Figure", "(hair: None, hat: None, color: (0.24, 0.10, 0.055), shirt: (0.60, 0.05, 0.04), sleeves: false, width: 1.35)"), ("AnimationPlayer", "(model: \"Person\", clip: \"Idle\")")]),
    template(FIGURES, "Child", &[("Figure", "(height: 1.2, head: 1.25, hair: Curly, hat: None, color: (0.88, 0.58, 0.44), hair_color: (0.72, 0.42, 0.10), shirt: (0.86, 0.52, 0.035), sleeves: false, scarf: true, scarf_color: (0.05, 0.22, 0.45), freckles: true)"), ("AnimationPlayer", "(model: \"Person\", clip: \"Idle\")")]),
    template(FIGURES, "Crab", &[("Figure", "(kind: Crab)"), ("AnimationPlayer", "(model: \"Crab\", clip: \"Idle\")")]),
    template(FIGURES, "Horse", &[("Figure", "(kind: Horse, height: 2.3, color: (0.34, 0.13, 0.045), accent: (0.84, 0.80, 0.72), hair_color: (0.04, 0.02, 0.014), vest: false)"), ("AnimationPlayer", "(model: \"Horse\", clip: \"Idle\")")]),
    template(FIGURES, "Horse to ride", &[("Figure", "(kind: Horse, height: 2.3, color: (0.34, 0.13, 0.045), accent: (0.84, 0.80, 0.72), hair_color: (0.04, 0.02, 0.014), vest: true, vest_color: (0.26, 0.095, 0.035), scarf_color: (0.085, 0.13, 0.36))"), ("AnimationPlayer", "(model: \"Horse\")"), ("AnimationStates", "(states: [(name: \"Idle\"), (name: \"Move\", clips: [(clip: \"Walk\", at: 1.3), (clip: \"Trot\", at: 4), (clip: \"Gallop\", at: 9)]), (name: \"Jump\", looping: false)], transitions: [(from: \"\", to: \"Jump\", when: [(value: \"grounded\", is: Below(0.5))], fade: 0.12), (from: \"Jump\", to: \"Move\", when: [(value: \"grounded\", is: Above(0.5))], fade: 0.15), (from: \"Idle\", to: \"Move\", when: [(value: \"speed\", is: Above(0.2))], fade: 0.25), (from: \"Move\", to: \"Idle\", when: [(value: \"speed\", is: Below(0.2))], fade: 0.3)])"), ("Mount", "()"), ("CharacterController", "()"), ("Collider", "(shape: Capsule(radius: 0.5, height: 1.9), offset: (0, 0.95, 0))")]),
    template(FIGURES, "Spiky ball", &[("Figure", "(kind: Chaser)")]),
    template(
        WALKING,
        "Walking figure",
        &[
            ("MeshRenderer", r#"(mesh: "capsule")"#),
            ("Collider", "(shape: Capsule(radius: 0.5, height: 2.0))"),
            ("CharacterController", "()"),
            ("NavAgent", "()"),
        ],
    ),
    template(
        WALKING,
        "Walking figure (2D)",
        &[
            SPRITE,
            FLAT,
            BALL,
            ("RigidBody", "(gravity_scale: 0.0, lock_rotation: (false, false, true))"),
            ("NavAgent", "(turning: 0.0)"),
        ],
    ),
    template(WALKING, "Jump", &[("NavLink", "()")]),
    template(
        WALKING,
        "Ladder",
        &[("NavLink", "(kind: Climb, to: (0.0, 3.0, -1.0))")],
    ),
    template(WALKING, "No-go area", &[("NavObstacle", "(size: (3.0, 2.0, 3.0))")]),
    template(VEHICLES, "Go-kart", &[("Car", "(kind: Kart)")]),
    template(VEHICLES, "Small car", &[("Car", "(kind: Small)")]),
    template(VEHICLES, "Sports car", &[("Car", "(kind: Sports)")]),
    template(VEHICLES, "Off-roader", &[("Car", "(kind: OffRoad)")]),
    template(VEHICLES, "Pickup", &[("Car", "(kind: Pickup)")]),
    template(VEHICLES, "Van", &[("Car", "(kind: Van)")]),
    template(VEHICLES, "Airplane", &[("Airplane", "(kind: Trainer)")]),
    template(VEHICLES, "Stunt plane", &[("Airplane", "(kind: Stunt)")]),
    template(VEHICLES, "Biplane", &[("Airplane", "(kind: Biplane)")]),
    template(VEHICLES, "Jet", &[("Airplane", "(kind: Jet)")]),
    template(VEHICLES, "Pirate ship", &[("Ship", "()")]),
    template(
        VEHICLES,
        "Sailing ship",
        &[("Ship", "(pirate: false, seed: 4, accent: (0.03, 0.10, 0.30))")],
    ),
    template(
        VEHICLES,
        "Sloop",
        &[(
            "Ship",
            "(pirate: false, seed: 2, length: 9.0, width: 3.0, masts: 1, cannons: 0, accent: (0.75, 0.75, 0.72))",
        )],
    ),
    template(PATHS, "Footpath", &[("Pathway", "()")]),
    template(
        PATHS,
        "Cobbled path",
        &[("Pathway", "(surface: Cobblestones, width: 2.4, sides: Stones)")],
    ),
    template(PATHS, "Gravel path", &[("Pathway", "(surface: Gravel, sides: Cobblestones)")]),
    template(PATHS, "Sandy path", &[("Pathway", "(surface: Sand, sides: Stones)")]),
    template(PATHS, "Snowy path", &[("Pathway", "(surface: Snow, sides: Snow)")]),
    template(
        PATHS,
        "Road",
        &[("Pathway", "(surface: Asphalt, width: 6.0, lines: MiddleAndSides)")],
    ),
    template(PATHS, "Pavement", &[("Pathway", "(surface: Concrete, width: 3.0)")]),
    template(
        PATH_TILES,
        "Straight path",
        &[("MeshRenderer", r#"(mesh: "ground tile", material: "path")"#)],
    ),
    template(
        PATH_TILES,
        "Path bend",
        &[("MeshRenderer", r#"(mesh: "ground tile", material: "path bend")"#)],
    ),
    template(
        PATH_TILES,
        "Path crossing",
        &[("MeshRenderer", r#"(mesh: "ground tile", material: "path crossing")"#)],
    ),
    template(
        PATH_TILES,
        "Railway track",
        &[("MeshRenderer", r#"(mesh: "railway", material: "railway")"#)],
    ),
    template(
        PATH_TILES,
        "Railway bend",
        &[("MeshRenderer", r#"(mesh: "railway bend", material: "railway")"#)],
    ),
    template(
        PATH_EDGES,
        "Stones",
        &[("MeshRenderer", r#"(mesh: "path stones", material: "stone and dirt")"#)],
    ),
    template(
        PATH_EDGES,
        "Cobblestones",
        &[("MeshRenderer", r#"(mesh: "path cobblestones", material: "stone and dirt")"#)],
    ),
    template(
        PATH_EDGES,
        "Long grass",
        &[("MeshRenderer", r#"(mesh: "path grass", material: "grass")"#)],
    ),
    template(
        PATH_EDGES,
        "Dirt bank",
        &[("MeshRenderer", r#"(mesh: "path dirt", material: "stone and dirt")"#)],
    ),
    template(
        PATH_EDGES,
        "Snow bank",
        &[("MeshRenderer", r#"(mesh: "path snow", material: "snow")"#)],
    ),
    template(
        PATH_EDGES,
        "Ice",
        &[("MeshRenderer", r#"(mesh: "path ice", material: "ice")"#)],
    ),
    template("2D", "Sprite", &[SPRITE]),
    template("2D", "Tilemap", &[("Tilemap", "()")]),
    template("2D", "Text (2D)", &[("Text2d", "()")]),
    template("2D", "Letter picture", &[("Text2d", LETTER_PICTURE)]),
    template("2D", "Solid block", &[SPRITE, FLAT, ("Collider", "()"), ("Shadow2d", "()")]),
    template("Physics", "Falling box", &[
        ("MeshRenderer", "()"),
        ("Collider", "()"),
        BODY,
    ]),
    template("Physics", "Falling ball", &[
        ("MeshRenderer", r#"(mesh: "sphere")"#),
        BALL,
        BODY,
    ]),
    template("Physics", "Falling block (2D)", &[
        SPRITE,
        FLAT,
        ("Collider", "()"),
        ("Shadow2d", "()"),
        BODY,
    ]),
    template("Light", "Sun", &[
        ("DirectionalLight", "()"),
        ("Transform", "(rotation: (-0.42, 0.28, 0.14, 0.85))"),
    ]),
    template("Light", "Point light", &[("PointLight", "()")]),
    template("Light", "Spotlight", &[
        ("PointLight", "(intensity: 40.0, range: 20.0)"),
        ("SpotCone", "()"),
        // Straight down.
        ("Transform", "(rotation: (-0.707, 0.0, 0.0, 0.707))"),
    ]),
    template("Light", "Lamp (2D)", &[("Light2d", "()")]),
    template("Light", "Sun (2D)", &[
        ("Light2d", "(kind: Sun, softness: 0.8, shadow_length: 6.0)"),
        ("Transform", "(rotation: (0.0, 0.0, 0.26, 0.966))"),
    ]),
    template("Light", "Surroundings (2D)", &[(
        "Light2d",
        "(kind: Surroundings, color: (0.6, 0.7, 1.0), intensity: 0.4)",
    )]),
    template("Camera", "3D camera", &[
        ("Camera", "()"),
        ("AudioListener", "(ignore_z: false, pan_strength: 0.8)"),
    ]),
    template("Camera", "2D camera", &[
        (
            "Camera",
            "(projection: Orthographic(height: 10.0), sky: false, clear: Some((0.05, 0.1, 0.18, 1.0)))",
        ),
        ("AudioListener", "(ignore_z: true, pan_strength: 0.8)"),
    ]),
    template("Camera", "Camera for a screen", &[("CameraPicture", "()")]),
    template("Camera", "Screen", &[(
        "Sprite",
        r#"(image: Some("camera:Picture"), size: (3.2, 1.8), unlit: true)"#,
    )]),
    template("Sound", "Sound", &[("AudioSource", "()")]),
    template("Interface", "Text", &[("UiElement", "()"), ("UiText", "()")]),
    template("Interface", "Icon", &[("UiElement", "()"), ("UiIcon", "()")]),
    template("Interface", "Panel", &[
        ("UiElement", "(size: (400.0, 300.0))"),
        ("UiPanel", "()"),
    ]),
    template("Interface", "Image", &[
        ("UiElement", "(size: (200.0, 200.0))"),
        ("UiPanel", "(color: (1.0, 1.0, 1.0, 1.0), corner: 0.0)"),
    ]),
    template("Interface", "Button", &[
        ("UiElement", "(size: (240.0, 64.0))"),
        ("UiPanel", "(color: (0.03, 0.16, 0.5, 1.0), corner: 12.0)"),
        ("UiText", r#"(text: "Button")"#),
        ("UiButton", "()"),
    ]),
    template("Interface", "Bar", &[
        ("UiElement", "(size: (300.0, 28.0), padding: (4.0, 4.0))"),
        ("UiPanel", "()"),
        ("UiBar", "()"),
    ]),
    template("Interface", "Slider", &[
        ("UiElement", "(size: (300.0, 16.0))"),
        ("UiPanel", "(color: (0.1, 0.1, 0.12, 1.0))"),
        ("UiBar", "(color: (0.05, 0.25, 0.8, 1.0), slider: true)"),
    ]),
    template("Interface", "List", &[
        ("UiElement", "(padding: (24.0, 24.0))"),
        ("UiPanel", "()"),
        ("UiList", "()"),
    ]),
];

pub fn find(name: &str) -> &'static Template {
    TEMPLATES
        .iter()
        .find(|template| template.name == name)
        .expect("a known template")
}

impl Template {
    pub fn node(&self, registry: &Registry) -> Node {
        let mut node = Node {
            name: self.name.into(),
            ..Default::default()
        };
        for (name, text) in self.parts {
            let part = RawValue::from_ron(text)
                .map_err(|error| error.to_string())
                .and_then(|text| registry.open(name, text))
                // Closing it again writes all fields.
                .and_then(|(value, _)| registry.close(name, &value));
            match part {
                Ok(part) => {
                    node.components.insert(name.to_string(), part);
                }
                Err(error) => log::error!("{}: `{name}`: {error}", self.name),
            }
        }
        if is_interface(&node) {
            return node;
        }
        // A quaternion written by hand is never exactly normalized.
        if let Some(mut transform) = node.transform() {
            transform.rotation = transform.rotation.normalize();
            node.set_transform(&transform);
        }
        node
    }
}

/// One of the ready-made particle effects.
pub fn effect(registry: &Registry, name: &str, two_d: bool) -> Option<Node> {
    let (_, make) = real_particles::presets::ALL
        .iter()
        .find(|(known, _)| *known == name)?;
    let mut settings = make();
    settings.flat = two_d;
    // It would remove itself, which makes no sense for something placed by hand.
    settings.despawn_when_finished = false;
    let (settings, _) = Value::describe(&settings).ok()?;
    let value = Value::Struct("ParticleEmitter", vec![("settings", settings)]);
    let mut node = Node {
        name: name.into(),
        ..Default::default()
    };
    node.set_transform(&Transform::default());
    node.components.insert(
        "ParticleEmitter".into(),
        registry.close("ParticleEmitter", &value).ok()?,
    );
    Some(node)
}
