//! Every node there is. Those of the engine come by themselves from
//! [`ScriptApi`], the others are listed in `builtin.rs`.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use bevy_ecs::resource::Resource;

use super::builtin::{self, Op};
use super::graph::{shown_of, Graph, Input, Node, THEN};
use super::kind::{self, Kind, Names, Parameter, Type};
use crate::api::{self, Item, ScriptApi};
use crate::fields::Property;
use crate::js;

/// What a value socket has while nothing is typed in or connected.
#[derive(Debug, Clone, PartialEq)]
pub enum Usual {
    /// The object that the script belongs to.
    This,
    /// It can be left out.
    Nothing,
    /// It has to be filled in.
    Missing,
    Value(Input),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Socket {
    /// As in the file.
    pub name: String,
    /// As the editor shows it.
    pub label: String,
    pub kind: Kind,
    pub names: Names,
    pub usual: Usual,
}

impl Socket {
    pub fn new(name: impl Into<String>, kind: Kind) -> Self {
        let name = name.into();
        Self {
            label: readable(&name),
            name,
            kind,
            names: Names::None,
            usual: Usual::Nothing,
        }
    }

    pub(super) fn of_parameter(parameter: &Parameter) -> Self {
        let kind = parameter.kind.kind;
        let usual = match &parameter.usual {
            Some(text) => value_of(kind, text).map_or(Usual::Missing, Usual::Value),
            None if parameter.is_optional => Usual::Nothing,
            None if kind == Kind::Object => Usual::This,
            // An answer that was not given is no.
            None if kind == Kind::Flag => Usual::Value(Input::Flag(false)),
            None if kind == Kind::Number => Usual::Value(Input::Number(0.0)),
            None if kind == Kind::Place => Usual::Value(Input::Place(0.0, 0.0, 0.0)),
            None => match parameter.kind.choices.first() {
                Some(first) => Usual::Value(Input::Text(first.clone())),
                None => Usual::Missing,
            },
        };
        Self {
            usual,
            names: match parameter.kind.choices.is_empty() {
                true => Names::None,
                false => Names::Choices(parameter.kind.choices.clone()),
            },
            ..Self::new(parameter.name.clone(), kind)
        }
    }

    /// What it has without a wire: typed in, or the usual value.
    pub fn typed(&self, node: &Node) -> Option<Input> {
        match node.inputs.get(&self.name) {
            Some(Input::From(..)) => None,
            Some(value) => Some(value.clone()),
            None => match &self.usual {
                Usual::Value(value) => Some(value.clone()),
                _ => None,
            },
        }
    }
}

fn value_of(kind: Kind, text: &str) -> Option<Input> {
    Some(match kind {
        Kind::Number => Input::Number(text.parse().ok()?),
        Kind::Flag => Input::Flag(text == "true"),
        Kind::Place => Input::Place(0.0, 0.0, 0.0),
        _ => Input::Text(text.into()),
    })
}

/// How the values of the sockets become the arguments of a function.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Argument {
    One(usize),
    /// Options, by their names.
    Table(Vec<(String, usize)>),
}

/// How what a function gives becomes the values of a node.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Shape {
    Nothing,
    One,
    /// A table or nil: whether there was one, and these fields of it.
    Fields(Vec<String>),
}

#[derive(Clone)]
pub struct Definition {
    /// As in the file.
    pub kind: String,
    pub title: String,
    /// What it is listed under.
    pub group: Cow<'static, str>,
    pub help: String,
    pub inputs: Vec<Socket>,
    pub outputs: Vec<Socket>,
    /// The ways on. Empty for nodes that only give values.
    pub flows: Vec<String>,
    /// White wires lead into it. Events have none, and values neither.
    pub acts: bool,
    pub(crate) op: Op,
}

impl Definition {
    pub fn is_event(&self) -> bool {
        !self.acts && !self.flows.is_empty()
    }

    /// Only gives values, whenever another node needs them.
    pub fn is_value(&self) -> bool {
        !self.acts && self.flows.is_empty()
    }

    pub fn input(&self, name: &str) -> Option<&Socket> {
        self.inputs.iter().find(|socket| socket.name == name)
    }

    pub fn output(&self, name: &str) -> Option<&Socket> {
        self.outputs.iter().find(|socket| socket.name == name)
    }
}

/// All nodes, by the names that files use.
#[derive(Resource, Clone, Default)]
pub struct Catalogue {
    all: BTreeMap<String, Arc<Definition>>,
}

/// The kinds of nodes that are about a variable or a function of the script.
pub const GET: &str = "get";
pub const SET: &str = "set";
pub const CHANGE: &str = "change";
pub const FIRE: &str = "fire";
pub const FUNCTION: &str = "function";
pub const CALL: &str = "call";
pub const GIVE_BACK: &str = "give back";

pub fn is_about_function(kind: &str) -> bool {
    matches!(kind, FUNCTION | CALL | GIVE_BACK)
}

pub fn is_about_variable(kind: &str) -> bool {
    matches!(kind, GET | SET | CHANGE | FIRE)
}

impl Catalogue {
    pub fn new(api: &ScriptApi) -> Self {
        let mut all = BTreeMap::new();
        for item in api.items() {
            if let Some(definition) = of_item(api, item) {
                all.insert(definition.kind.clone(), Arc::new(definition));
            }
        }
        for definition in builtin::all() {
            all.insert(definition.kind.clone(), Arc::new(definition));
        }
        Self { all }
    }

    pub fn get(&self, kind: &str) -> Option<&Arc<Definition>> {
        self.all.get(kind)
    }

    /// Everything but the nodes about variables and own functions.
    pub fn iter(&self) -> impl Iterator<Item = &Arc<Definition>> {
        self.all.values()
    }

    /// What a node is. Those about a variable or a function depend on it.
    pub fn define(&self, graph: &Graph, node: &Node) -> Result<Arc<Definition>, String> {
        if is_about_variable(&node.kind) {
            return of_variable(graph, node).map(Arc::new);
        }
        if is_about_function(&node.kind) {
            return of_function(graph, node).map(Arc::new);
        }
        let found = self.get(&node.kind).cloned();
        found.ok_or_else(|| format!("there is no node named `{}`", node.kind))
    }
}

fn of_variable(graph: &Graph, node: &Node) -> Result<Definition, String> {
    let variable = graph
        .variable(&node.of)
        .ok_or_else(|| format!("there is no variable named `{}`", node.of))?;
    let name = &variable.name;
    let value = || Socket {
        usual: match variable.kind {
            Kind::Any | Kind::Object | Kind::Event => Usual::Nothing,
            Kind::List | Kind::Table => Usual::Missing,
            _ => match &variable.usual {
                Some(usual) => Usual::Value(Input::of_property(usual)),
                None => Usual::Missing,
            },
        },
        ..Socket::new("value", variable.kind)
    };
    let output = Socket {
        label: name.clone(),
        ..Socket::new("value", variable.kind)
    };
    let (title, help, inputs, op) = match &*node.kind {
        GET => (name.clone(), "What the variable holds now", vec![], Op::Get),
        SET => (
            format!("Set {name}"),
            "Puts something else into the variable",
            vec![value()],
            Op::Set,
        ),
        FIRE => {
            if variable.kind != Kind::Event {
                return Err(format!("`{name}` is not an event"));
            }
            (
                format!("Fire {name}"),
                "Calls everything that was chosen for the event in the inspector. It gets the value, if there is one",
                vec![Socket::new("value", Kind::Any)],
                Op::Fire,
            )
        }
        _ => {
            if variable.kind != Kind::Number {
                return Err(format!("`{name}` is not a number, so nothing can be added"));
            }
            let by = Socket {
                usual: Usual::Value(Input::Number(1.0)),
                ..Socket::new("by", Kind::Number)
            };
            (
                format!("Add to {name}"),
                "Makes the number in the variable larger, or smaller with a number below zero",
                vec![by],
                Op::Change,
            )
        }
    };
    let acts = node.kind != GET;
    Ok(Definition {
        kind: node.kind.clone(),
        title,
        group: "Variables".into(),
        help: help.into(),
        inputs,
        outputs: if node.kind == FIRE {
            vec![]
        } else {
            vec![output]
        },
        flows: if acts { vec![THEN.into()] } else { vec![] },
        acts,
        op,
    })
}

fn of_function(graph: &Graph, node: &Node) -> Result<Definition, String> {
    let function = graph
        .function(&node.of)
        .ok_or_else(|| format!("there is no function named `{}`", node.of))?;
    let name = &function.name;
    let takes = function.takes.iter().map(|(name, kind)| Socket {
        label: name.clone(),
        usual: match kind {
            Kind::Object => Usual::This,
            Kind::Any => Usual::Nothing,
            kind => super::graph::usual_of(*kind).map_or(Usual::Missing, |value| {
                Usual::Value(Input::of_property(&value))
            }),
        },
        ..Socket::new(name.clone(), *kind)
    });
    let gives = function.gives.map(|kind| Socket::new("result", kind));
    let (title, help, inputs, outputs, op) = match &*node.kind {
        FUNCTION => (
            name.clone(),
            "Begins when this function is called, here or with Send from another script",
            vec![],
            takes.collect(),
            Op::Function,
        ),
        CALL => (
            name.clone(),
            "Does what the function says, then goes on",
            takes.collect(),
            gives.into_iter().collect(),
            Op::Call,
        ),
        _ => {
            let value = gives.map(|socket| Socket {
                usual: Usual::Missing,
                ..socket
            });
            (
                format!("Give back from {name}"),
                "Ends the function, with this as its result",
                value.into_iter().collect(),
                vec![],
                Op::GiveBack,
            )
        }
    };
    Ok(Definition {
        kind: node.kind.clone(),
        title,
        group: "Functions".into(),
        help: help.into(),
        inputs,
        outputs,
        flows: match &*node.kind {
            GIVE_BACK => vec![],
            _ => vec![THEN.into()],
        },
        acts: node.kind != FUNCTION,
        op,
    })
}

/// "key_pressed" as "Key pressed".
pub fn readable(name: &str) -> String {
    let words = name.replace(['_', '.'], " ");
    let mut letters = words.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => words,
    }
}

/// The names of nodes whose names in code say too little, or not in a way that
/// everyone understands.
const TITLES: &[(&str, &str)] = &[
    ("audio.music", "Play music"),
    ("actions.controls", "Keys of an action"),
    ("actions.devices", "Connected devices"),
    ("actions.disable", "Turn a map of actions off"),
    ("actions.enable", "Turn a map of actions on"),
    ("actions.enable_action", "Turn an action on or off"),
    ("actions.held", "Action is used"),
    ("actions.is_enabled", "Map of actions is on"),
    ("actions.is_rebinding", "Waits for a new key"),
    ("actions.last_value", "Value of an action before"),
    ("actions.last_vector", "Direction of an action before"),
    ("actions.leave", "Player leaves"),
    ("actions.list", "All actions"),
    ("actions.load", "Bring back saved keys"),
    ("actions.pair", "Give a device to a player"),
    ("actions.performed", "Action was performed"),
    ("actions.players", "All players"),
    ("actions.pressed", "Action was pressed"),
    ("actions.prompt", "Text for an action"),
    ("actions.rebind", "Choose a new key"),
    ("actions.rebound", "The new key"),
    ("actions.released", "Action was let go"),
    ("actions.report", "Move a control"),
    ("actions.reset", "Usual keys again"),
    ("actions.save", "Save the keys"),
    ("actions.scheme", "Devices in use"),
    ("actions.schemes", "All control schemes"),
    ("actions.sensitivity", "Sensitivity of an action"),
    ("actions.set_control", "Set a key of an action"),
    ("actions.set_enabled", "Turn all actions on or off"),
    ("actions.set_scheme", "Set the control scheme"),
    ("actions.set_sensitivity", "Set sensitivity of an action"),
    ("actions.start_joining", "Let players join"),
    ("actions.stop_joining", "No more players join"),
    ("actions.stop_rebinding", "Stop choosing a key"),
    ("actions.switch_to", "Switch to a map of actions"),
    ("actions.value", "Value of an action"),
    ("actions.vector", "Direction of an action"),
    ("audio.play", "Play a sound"),
    ("audio.set_volume", "Set volume"),
    ("camera.mouse", "Mouse in the 2D world"),
    ("camera.pixels", "Size of the picture"),
    ("camera.ray", "Ray from the camera"),
    ("display.full_screen", "Is full screen"),
    ("display.set_full_screen", "Set full screen"),
    ("find", "Find an object"),
    ("find_all", "Find all objects"),
    ("find_with", "Find all with a component"),
    ("input.axis", "Axis from two keys"),
    ("input.cursor", "Mouse on the screen"),
    ("input.direction", "Direction from the player"),
    ("input.dragged", "Finger dragged"),
    ("input.key", "Key is down"),
    ("input.key_pressed", "Key was pressed"),
    ("input.key_released", "Key was let go"),
    ("input.lock_mouse", "Hold the mouse"),
    ("input.mouse", "Mouse button is down"),
    ("input.mouse_locked", "Mouse is held"),
    ("input.mouse_pressed", "Mouse button was pressed"),
    ("input.mouse_released", "Mouse button was let go"),
    ("input.pad", "Gamepad button is down"),
    ("input.pad_axis", "Gamepad stick"),
    ("input.pad_pressed", "Gamepad button was pressed"),
    ("input.scroll", "Mouse wheel"),
    ("input.touch", "Player uses fingers"),
    ("loading.is_ready", "Is loaded"),
    ("loading.progress", "How much is loaded"),
    ("loading.start", "Load early"),
    ("material.get", "Value of a material"),
    ("material.set", "Set value of a material"),
    ("particles.play", "Show particles"),
    ("physics.at", "Objects at a place"),
    ("physics.near", "Objects near a place"),
    ("physics.overlap", "Objects in a box or ball"),
    ("physics.raycast", "First thing in a direction"),
    ("physics.raycast_all", "Everything in a direction"),
    ("physics.set_gravity", "Set gravity"),
    ("physics.sweep", "Move a ball until it hits"),
    ("platform", "What it runs on"),
    ("quit", "End the game"),
    ("restart", "Start the game again"),
    ("save.read", "Read what was saved"),
    ("save.write", "Save a value"),
    ("scene.load", "Go to a scene"),
    ("scene.name", "Name of the scene"),
    ("scene.names", "Names of all scenes"),
    ("scene.add", "Add another scene"),
    ("scene.restart", "Start the scene again"),
    ("sky.set", "Set the sky"),
    ("spawn", "Add a prefab"),
    ("style.get", "Style of the game"),
    ("style.is_ascii", "Is shown as letters"),
    ("style.is_fake_3d", "Is shown as fake 3D"),
    ("style.set", "Set the style"),
    ("style.set_ascii", "Show as letters"),
    ("style.set_fake_3d", "Show as fake 3D"),
    ("time.delta", "Seconds of this frame"),
    ("time.now", "Seconds since the start"),
    ("time.set_speed", "Set speed of time"),
    ("ui.focus", "Choose a button"),
    ("ui.hovered", "Mouse is over the interface"),
    ("ui.size", "Size of the screen"),
    ("ui.theme", "Change the theme"),
    ("water.height", "Height of the water"),
    ("net.address", "Address of this computer"),
    ("net.code", "Code to join"),
    ("net.host", "Open the game for others"),
    ("net.is_host", "Is this the host"),
    ("net.join", "Join a game"),
    ("net.kick", "Send a player away"),
    ("net.leave", "Leave the game of others"),
    ("net.player", "Player at this computer"),
    ("net.players", "All players"),
    ("net.set_open", "Let others join or not"),
    ("net.simulate", "Simulate a bad network"),
    ("net.state", "State of the network game"),
    ("object:net_send", "Send to other computers"),
    ("object:share", "Share a value"),
    ("object:shared", "Shared value"),
    ("object.player", "Player it belongs to"),
    ("object.is_mine", "Is moved here"),
    ("nav.nearest", "Nearest place to stand"),
    ("nav.path", "Find a way"),
    ("nav.random", "Some place to walk to"),
    ("nav.ray", "Walk straight until a wall"),
    ("nav.ready", "Ways are worked out"),
    ("tiles.center", "Middle of a tile"),
    ("tiles.changes", "All changes to tiles"),
    ("tiles.fill", "Fill with tiles"),
    ("tiles.find", "Find tiles"),
    ("tiles.get", "Tile at a place"),
    ("tiles.is_solid", "Is there a solid tile"),
    ("tiles.remove", "Remove tiles"),
    ("tiles.reset", "Undo all changes to tiles"),
    ("tiles.restore", "Bring back changes to tiles"),
    ("tiles.set", "Put a tile"),
    ("tiles.size", "Size of a tile"),
    ("object:pause_walking", "Pause walking"),
    ("object:stop_walking", "Stop walking"),
    ("object:walk_state", "All about its walking"),
    ("object:walk_to", "Walk to"),
    ("object.arrived", "Has arrived"),
    ("object.walking", "Is walking"),
    ("object.way_left", "Meters left to walk"),
    ("object:animate", "Set value for animations"),
    ("object:copy", "Copy an object"),
    ("object:destroy", "Remove an object"),
    ("object:drive", "Drive a car"),
    ("object:emit", "Switch particles"),
    ("object:fade", "Fade"),
    ("object:fly", "Fly a plane"),
    ("object:get", "All of a component"),
    ("object:get_geometry", "Value of geometry nodes"),
    ("object:get_shader", "Value of a shader"),
    ("object:keep", "Keep in the next scene"),
    ("object:look_at", "Look at a place"),
    ("object:play", "Play an animation"),
    ("object:play_over", "Play an animation on top"),
    ("object:play_toward", "Play an animation toward a side"),
    ("object:push", "Push"),
    ("object:remove", "Remove a component"),
    ("object:set", "Change a component"),
    ("object:set_force", "Push all the time"),
    ("object:set_geometry", "Set value of geometry nodes"),
    ("object:set_shader", "Set value of a shader"),
    ("object:variable", "Variable of another"),
    ("object:set_variable", "Set variable of another"),
    ("object:stop_over", "Stop the animation on top"),
    ("object:teleport", "Put somewhere else"),
    ("object:trigger", "Trigger an animation"),
    ("object:tune", "Change its sound"),
    ("object:turn", "Turn"),
    ("object.animation", "Current animation"),
    ("object.animations", "Its animations"),
    ("object.children", "Objects inside"),
    ("object.forward", "Its forward"),
    ("object.right", "Its right"),
    ("object.up", "Its up"),
    ("object.grounded", "Stands on something"),
    ("object.swimming", "Swims"),
    ("object.climbing", "Climbs"),
    ("object.riding", "What it rides"),
    ("object:ride", "Ride an animal"),
    ("object:get_off", "Get off an animal"),
    ("object:hear_action", "Hear an action"),
    ("object:ignore_action", "No longer hear an action"),
    ("object:reach", "Hold on with a hand or foot"),
    ("object:let_go", "Let go"),
    ("object:watch", "Turn the head to"),
    ("object.held", "Is held down"),
    ("object.held_at", "Where it is held"),
    ("object.hovered", "Mouse is over it"),
    ("object.on", "Is switched on"),
    ("object.playing", "Makes a sound"),
    ("object.scroll", "Scrolled by"),
    ("object.spin", "Turning speed"),
    ("object.text", "Its text"),
    ("object.value", "Value of a bar"),
    ("object.writing", "Is written in"),
];

/// What is said about some of them where the text for code would not help.
const HELPS: &[(&str, &str)] = &[
    (
        "camera.ray",
        "Where the look through a place on screen begins, and its direction. Under the mouse if no place is given",
    ),
    (
        "material.set",
        "Changes a value of a material's shader file for everything that has the material, until the game ends",
    ),
    (
        "physics.raycast",
        "The first thing that a straight line from a place hits. Found says whether there is anything",
    ),
    (
        "physics.set_gravity",
        "Normally Y is -9.81. All zero for a game that is seen from above",
    ),
    (
        "physics.sweep",
        "Moves a ball or a box, and gives the first thing it bumps into. What is the radius of a ball, or the size of a box",
    ),
    (
        "spawn",
        "Adds a prefab of the project to the game",
    ),
    (
        "nav.nearest",
        "The closest place where a figure can stand, at most Distance (5) meters away, or nothing. Agent is the object that shall walk there. Without one, Radius and Height say how large it is, and Step how high it climbs",
    ),
    (
        "nav.random",
        "Some place that can be reached from another one, at most Distance (10) meters away, or nothing. For figures that wander about. Agent is the object that shall walk there. Without one, Radius and Height say how large it is, and Step how high it climbs",
    ),
    (
        "nav.ray",
        "Walks straight from one place towards another, and gives where a wall or an edge stops it, or nothing if nothing does. Agent is the object that shall walk there. Without one, Radius and Height say how large it is, and Step how high it climbs",
    ),
    (
        "object:walk_to",
        "Walks to a place or after an object, around walls and other figures, and stops Distance meters before it. When it arrives then happens",
    ),
    (
        "object:stop_walking",
        "Ends what Walk to began",
    ),
    (
        "tiles.fill",
        "Puts a tile into every place between two corners, or takes them away without a tile. Gives how many changed",
    ),
    (
        "tiles.set",
        "Puts a tile there, by its name in the tileset. slope, mirrored and slope, turned and slope, upside down turn it. Without a tile it is taken away. Without a layer it goes into the one that figures stand on. Gives whether anything changed",
    ),
    (
        "tiles.changes",
        "Everything that scripts changed about the tiles since the scene started, as text. Keep it with Save a value",
    ),
    (
        "tiles.restore",
        "Brings back what All changes to tiles gave",
    ),
    (
        "ui.theme",
        "Changes the theme of the whole interface: Midnight, Daylight, Candy, Terminal, Parchment or Contrast",
    ),
    (
        "object.position",
        "Its place, seen from the object it is inside of. In the world if it is inside of none",
    ),
];

/// What the members of objects are listed under.
const MEMBERS: &[(&str, &[&str])] = &[
    (
        "Place and movement",
        &[
            "position",
            "world_position",
            "rotation",
            "scale",
            "forward",
            "right",
            "up",
            "turn",
            "look_at",
            "teleport",
            "swimming",
            "climbing",
            "riding",
            "ride",
            "get_off",
        ],
    ),
    (
        "Physics",
        &["velocity", "spin", "grounded", "mass", "push", "set_force"],
    ),
    (
        "Interface",
        &[
            "choice",
            "enabled",
            "focused",
            "held",
            "held_at",
            "held_over",
            "hovered",
            "icon",
            "on",
            "opacity",
            "scroll",
            "text",
            "value",
            "visible",
            "writing",
            "fade",
        ],
    ),
    (
        "Animation",
        &[
            "animation",
            "animations",
            "picture",
            "animate",
            "play",
            "play_over",
            "play_toward",
            "stop_over",
            "trigger",
            "reach",
            "let_go",
            "watch",
        ],
    ),
    ("Sound", &["playing", "tune"]),
    (
        "Finding a way",
        &[
            "arrived",
            "walking",
            "way_left",
            "pause_walking",
            "stop_walking",
            "walk_state",
            "walk_to",
        ],
    ),
    ("Particles", &["emit"]),
    ("Materials", &["get_shader", "set_shader"]),
    ("Geometry nodes", &["get_geometry", "set_geometry"]),
    ("Components", &["get", "set", "remove"]),
    (
        "Vehicles",
        &[
            "air_speed",
            "bank",
            "car_speed",
            "climb",
            "sliding",
            "stalled",
            "drive",
            "fly",
        ],
    ),
];

fn group_of(item: &Item) -> Cow<'static, str> {
    if item.kind != api::Kind::Function {
        let mut groups = MEMBERS.iter();
        let found = groups.find(|(_, names)| names.contains(&item.name));
        return found.map_or("Objects", |(group, _)| group).into();
    }
    let Some((group, _)) = item.name.split_once('.') else {
        return match item.name {
            "find" | "find_all" | "find_with" | "spawn" => "Objects".into(),
            _ => "Game".into(),
        };
    };
    match group {
        "audio" => "Sound".into(),
        "actions" => "Actions of the player".into(),
        "input" => "Player's input".into(),
        "material" => "Materials".into(),
        "ui" => "Interface".into(),
        "save" | "scene" | "loading" => "Scenes and saving".into(),
        "sky" | "style" | "water" => "Surroundings".into(),
        "quality" => "Quality of the picture".into(),
        "display" => "Screen".into(),
        "melt" => "Melting".into(),
        "terrain" => "Ground".into(),
        "nav" => "Finding a way".into(),
        "net" => "Playing over the network".into(),
        other => readable(other).into(),
    }
}

/// Whether a function that gives something only looks. The others are steps of
/// their own, which is also right for one that nobody thought of.
fn only_looks(item: &Item) -> bool {
    if item.kind == api::Kind::Get || item.name == "physics.sweep" {
        return true;
    }
    // Looks only, but is far too much work to do again for each wire.
    if item.name == "nav.path" {
        return false;
    }
    let first = item.help.split([' ', ',']).next().unwrap_or_default();
    [
        "Whether",
        "How",
        "The",
        "A",
        "An",
        "Where",
        "What",
        "Seconds",
        "Everything",
        "-1",
    ]
    .contains(&first)
}

/// The help for people who do not write code.
fn plain(help: &str) -> String {
    let words = help
        .replace(" or nil", " or nothing")
        .replace("nil", "nothing")
        .replace(": a table with", ":")
        .replace('`', "");
    // Calls in Lua are left out, with what introduces them.
    match words.split_once(": object:") {
        Some((before, _)) => before.into(),
        None => words,
    }
}

fn names_of(item: &Item, socket: &str) -> Names {
    match (item.name, socket) {
        ("audio.music" | "audio.play", "sound") => Names::Sound,
        ("spawn", "what") => Names::Prefab,
        ("scene.load" | "loading.start" | "loading.is_ready" | "loading.progress", "name") => {
            Names::Scene
        }
        ("find" | "find_all", "name") => Names::Object,
        ("sky.set", "name") => Names::Choices(kind::read_type("Sky").unwrap_or_default().choices),
        ("play" | "play_over", "animation") => Names::Animation,
        ("icon", _) => Names::Icon,
        (_, "component") => Names::Component,
        (_, "effect") => Names::Effect,
        (_, "material") => Names::Material,
        _ => Names::None,
    }
}

/// What an event has to give to an item of the engine, if it can use it at all:
/// nothing, or one value that can be typed in. Questions are of no use there.
pub(crate) fn wanted_by(item: &Item) -> Option<Option<Property>> {
    let signature = js::type_of(item);
    let parameters = match item.kind {
        api::Kind::Set => return shown_of(kind::read_type(&signature)?.kind).map(Some),
        api::Kind::Method => {
            let (parameters, result) = kind::read_signature(&signature)?;
            (result.is_void || !only_looks(item)).then_some(parameters)?
        }
        _ => return None,
    };
    let needed = parameters.iter().filter(|one| !one.is_optional).count();
    match parameters.first() {
        None => Some(None),
        Some(first) if needed <= 1 => match shown_of(first.kind.kind) {
            Some(usual) => Some(Some(usual)),
            None => (needed == 0).then_some(None),
        },
        Some(_) => None,
    }
}

fn of_item(api: &ScriptApi, item: &Item) -> Option<Definition> {
    let base = match item.kind {
        api::Kind::Function => item.name.to_string(),
        api::Kind::Method => format!("object:{}", item.name),
        api::Kind::Get | api::Kind::Set => format!("object.{}", item.name),
    };
    let known = TITLES.iter().find(|(name, _)| *name == base);
    let title = match known {
        Some((_, title)) => title.to_string(),
        // The last part alone is often not clear: "Terrain: dig".
        None => match item.name.split_once('.') {
            Some((group, name)) => format!("{}: {}", readable(group), name.replace('_', " ")),
            None => readable(item.name),
        },
    };
    let signature = js::type_of(item);
    let object = Socket {
        usual: Usual::This,
        ..Socket::new("object", Kind::Object)
    };
    let mut definition = Definition {
        kind: base.clone(),
        title,
        group: group_of(item),
        help: HELPS
            .iter()
            .find(|(name, _)| *name == base)
            .map_or_else(|| plain(item.help), |(_, help)| help.to_string()),
        inputs: Vec::new(),
        outputs: Vec::new(),
        flows: Vec::new(),
        acts: false,
        op: Op::Get,
    };
    let is_property = matches!(item.kind, api::Kind::Get | api::Kind::Set);
    let (parameters, result) = match is_property {
        true => (Vec::new(), kind::read_type(&signature)?),
        false => kind::read_signature(&signature)?,
    };
    if item.kind != api::Kind::Function {
        definition.inputs.push(object);
    }
    let mut arguments: Vec<Argument> = (0..definition.inputs.len()).map(Argument::One).collect();
    if item.kind == api::Kind::Set {
        let parameter = Parameter {
            name: "value".into(),
            kind: result,
            ..Parameter::default()
        };
        definition.kind = format!("set {base}");
        definition.title = match known {
            Some((_, title)) => format!("Set {}", lower(title)),
            None => format!("Set {}", item.name.replace('_', " ")),
        };
        let mut getters = api.items().iter();
        let getter = getters.find(|other| other.kind == api::Kind::Get && other.name == item.name);
        definition.help = getter.map_or(String::new(), |getter| plain(getter.help));
        let mut socket = Socket::of_parameter(&parameter);
        socket.names = names_of(item, "value");
        if item.name == "parent" {
            // Nothing means that it belongs to no other object.
            socket.usual = Usual::Nothing;
        }
        if item.name == "scale" {
            socket.usual = Usual::Value(Input::Place(1.0, 1.0, 1.0));
        }
        if socket.kind == Kind::Text {
            socket.usual = Usual::Value(Input::Text(String::new()));
        }
        definition.inputs.push(socket);
        arguments.push(Argument::One(1));
        definition.acts = true;
        definition.flows.push(THEN.into());
        definition.op = Op::Api(item.run.clone(), arguments, Shape::Nothing);
        return Some(definition);
    }
    for parameter in &parameters {
        if parameter.kind.fields.is_empty() {
            let mut socket = Socket::of_parameter(parameter);
            let is_text = socket.name == "text" || (&*base, &*socket.name) == ("spawn", "what");
            if socket.kind == Kind::Any && is_text {
                // Functions of a game have no types, and nobody types in a
                // table of components.
                socket.kind = Kind::Text;
            }
            if socket.names == Names::None {
                socket.names = names_of(item, &parameter.name);
            }
            arguments.push(Argument::One(definition.inputs.len()));
            definition.inputs.push(socket);
            continue;
        }
        // Every option gets a socket of its own.
        let mut table = Vec::new();
        for field in &parameter.kind.fields {
            table.push((field.name.clone(), definition.inputs.len()));
            let mut socket = Socket::of_parameter(field);
            socket.usual = Usual::Nothing;
            if definition.input(&socket.name).is_some() {
                socket.name = format!("{}.{}", parameter.name, field.name);
            }
            definition.inputs.push(socket);
        }
        arguments.push(Argument::Table(table));
    }
    let shape = outputs(item, &result, &mut definition.outputs);
    // Both know the variables of the script that is running as well.
    match &*base {
        "object:variable" => {
            definition.op = Op::GetOf;
            return Some(definition);
        }
        "object:set_variable" => {
            definition.op = Op::SetOf;
            definition.acts = true;
            definition.flows.push(THEN.into());
            return Some(definition);
        }
        _ => {}
    }
    if shape == Shape::Nothing || !only_looks(item) {
        definition.acts = true;
        definition.flows.push(THEN.into());
    }
    definition.op = Op::Api(item.run.clone(), arguments, shape);
    Some(definition)
}

fn outputs(item: &Item, result: &Type, outputs: &mut Vec<Socket>) -> Shape {
    if result.is_void {
        return Shape::Nothing;
    }
    if result.fields.is_empty() {
        let label = match item.kind {
            api::Kind::Get => readable(item.name),
            _ => readable(result.kind.name()),
        };
        outputs.push(Socket {
            label,
            ..Socket::new("result", result.kind)
        });
        return Shape::One;
    }
    outputs.push(Socket::new("found", Kind::Flag));
    for field in &result.fields {
        outputs.push(Socket::new(field.name.clone(), field.kind.kind));
    }
    Shape::Fields(result.fields.iter().map(|f| f.name.clone()).collect())
}

fn lower(title: &str) -> String {
    let mut letters = title.chars();
    match letters.next() {
        Some(first) => first.to_lowercase().chain(letters).collect(),
        None => String::new(),
    }
}
