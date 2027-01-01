//! Describes the functions of the engine to code editors, in TypeScript's
//! `.d.ts` format. The types are listed here, everything else comes from
//! [`ScriptApi`]. A test in `real_demos` finds functions without types.

use std::collections::BTreeMap;
use std::fmt::Write;

use real_engine::prelude::*;

use crate::api::{Item, Kind, ScriptApi};

/// What everything in `ScriptApi` takes and gives, under its name there.
const FUNCTIONS: &[(&str, &str)] = &[
    ("actions.controls", "(action: string, player?: number | null): { control: string; text: string; part?: string; schemes: string[]; changed: boolean }[]"),
    ("actions.devices", "(player?: number | null): { id: number; kind: string; name: string }[]"),
    ("actions.disable", "(map: string, player?: number | null): void"),
    ("actions.enable", "(map: string, player?: number | null): void"),
    ("actions.enable_action", "(action: string, on: boolean, player?: number | null): void"),
    ("actions.held", "(action: string, player?: number | null): boolean"),
    ("actions.is_enabled", "(map: string, player?: number | null): boolean"),
    ("actions.is_rebinding", "(): boolean"),
    ("actions.last_value", "(action: string, player?: number | null): number"),
    ("actions.last_vector", "(action: string, player?: number | null): Vector"),
    ("actions.leave", "(player: number): void"),
    ("actions.list", "(map?: string | null): { name: string; map: string; path: string; about: string; kind: string }[]"),
    ("actions.load", "(player?: number | null): void"),
    ("actions.pair", "(player: number, device: number): void"),
    ("actions.performed", "(action: string, player?: number | null): boolean"),
    ("actions.players", "(): number[]"),
    ("actions.pressed", "(action: string, player?: number | null): boolean"),
    ("actions.prompt", "(action: string, player?: number | null): string"),
    ("actions.rebind", "(action: string, options?: { part?: string; scheme?: string; player?: number; cancel?: string; seconds?: number; on_conflict?: string }): void"),
    ("actions.rebound", "(): { action: string; result: string; control: string; text: string; conflicts: string[] } | null"),
    ("actions.released", "(action: string, player?: number | null): boolean"),
    ("actions.report", "(control: string, value: number | boolean | Vector): void"),
    ("actions.reset", "(action?: string | null, player?: number | null): void"),
    ("actions.save", "(player?: number | null): void"),
    ("actions.scheme", "(player?: number | null): string | null"),
    ("actions.schemes", "(): string[]"),
    ("actions.sensitivity", "(action: string, player?: number | null): { amount: number; invert_x: boolean; invert_y: boolean }"),
    ("actions.set_control", "(action: string, control: string, options?: { part?: string; scheme?: string; player?: number }): void"),
    ("actions.set_enabled", "(on: boolean): void"),
    ("actions.set_scheme", "(scheme?: string | null, player?: number | null): void"),
    ("actions.set_sensitivity", "(action: string, amount?: number | null, options?: { invert_x?: boolean; invert_y?: boolean; player?: number }): void"),
    ("actions.start_joining", "(most?: number): void"),
    ("actions.stop_joining", "(): void"),
    ("actions.stop_rebinding", "(): void"),
    ("actions.switch_to", "(map: string, player?: number | null): void"),
    ("actions.value", "(action: string, player?: number | null): number"),
    ("actions.vector", "(action: string, player?: number | null): Vector"),
    ("audio.music", "(sound: string, options?: { volume?: number; fade?: number; loop?: boolean }): void"),
    ("audio.play", "(sound: string, options?: { volume?: number; pitch?: number; variation?: number; pan?: number; position?: Vector }): void"),
    ("audio.set_volume", "(group: \"music\" | \"effects\" | \"voice\" | \"interface\", volume: number): void"),
    ("audio.stop_music", "(fade?: number): void"),
    ("camera.draw", "(name: string): void"),
    ("camera.mouse", "(): Vector | null"),
    ("camera.pixels", "(): Vector"),
    ("camera.ray", "(pixels?: Vector): { origin: Vector; direction: Vector } | null"),
    ("display.full_screen", "(): boolean"),
    ("display.set_full_screen", "(on: boolean): void"),
    ("find", "(name: string): Entity | null"),
    ("find_all", "(name: string): Entity[]"),
    ("find_with", "(component: string): Entity[]"),
    ("input.axis", "(negative: Key, positive: Key): number"),
    ("input.cursor", "(): Vector"),
    ("input.direction", "(): Vector"),
    ("input.dragged", "(): Vector"),
    ("input.fix_mouse_jumps", "(on: boolean): void"),
    ("input.key", "(name: Key): boolean"),
    ("input.key_pressed", "(name: Key): boolean"),
    ("input.key_released", "(name: Key): boolean"),
    ("input.lock_mouse", "(locked: boolean): void"),
    ("input.mouse_locked", "(): boolean"),
    ("input.mouse", "(button: MouseButton): boolean"),
    ("input.mouse_moved", "(): Vector"),
    ("input.mouse_pressed", "(button: MouseButton): boolean"),
    ("input.mouse_released", "(button: MouseButton): boolean"),
    ("input.pad", "(button: PadButton): boolean"),
    ("input.pad_axis", "(axis: PadAxis): number"),
    ("input.pad_pressed", "(button: PadButton): boolean"),
    ("input.scroll", "(): number"),
    ("input.touch", "(): boolean"),
    ("loading.is_ready", "(name: string): boolean"),
    ("loading.progress", "(name?: string): number"),
    ("loading.start", "(name: string): void"),
    ("material.get", "(material: string, name: string): number | Vector | number[] | null"),
    ("material.set", "(material: string, name: string, value?: number | Vector | number[] | string | null): void"),
    ("melt.blast", "(place: Vector, radius: number, power?: number | null, toss?: Vector | null): boolean"),
    ("melt.gone", "(object: Entity): number"),
    ("melt.heat", "(place: Vector, radius: number, heat: number, to?: Vector | null, share?: number): boolean"),
    ("melt.is_hot", "(object?: Entity | null): boolean"),
    ("melt.ray", "(origin: Vector, direction: Vector, distance?: number | null): { object: Entity; point: Vector; normal: Vector; distance: number } | null"),
    ("melt.reset", "(object?: Entity | null): void"),
    ("melt.temperature", "(place: Vector): number"),
    ("particles.play", "(effect: string, place: Vector, options?: { scale?: number }): void"),
    ("nav.nearest", "(place: Vector, distance?: number | null, options?: { agent?: Entity; radius?: number; height?: number; step?: number }): Vector | null"),
    ("nav.path", "(from: Vector, to: Vector, options?: { agent?: Entity; radius?: number; height?: number; step?: number }): { points: Vector[]; length: number; complete: boolean } | null"),
    ("nav.random", "(place: Vector, distance?: number | null, options?: { agent?: Entity; radius?: number; height?: number; step?: number }): Vector | null"),
    ("nav.ray", "(from: Vector, to: Vector, options?: { agent?: Entity; radius?: number; height?: number; step?: number }): Vector | null"),
    ("nav.ready", "(): boolean"),
    ("net.address", "(): string"),
    ("net.code", "(): string"),
    ("net.host", "(options?: { name?: string; players?: number; lobby?: string; relay_only?: boolean }): void"),
    ("net.is_host", "(): boolean"),
    ("net.join", "(code?: string | null, options?: { name?: string; lobby?: string; relay_only?: boolean }): void"),
    ("net.kick", "(player: number, reason?: string): void"),
    ("net.leave", "(): void"),
    ("net.player", "(): number"),
    ("net.players", "(): { id: number; name: string; ping: number }[]"),
    ("net.set_open", "(open: boolean): void"),
    ("net.simulate", "(delay: number, jitter?: number, loss?: number): void"),
    ("net.state", "(): \"off\" | \"connecting\" | \"hosting\" | \"joined\""),
    ("physics.at", "(place: Vector): Entity[]"),
    ("physics.near", "(place: Vector, radius: number, ignore?: Entity | null): Entity[]"),
    ("physics.overlap", "(what: number | Vector, place: Vector, options?: { rotation?: Vector; mask?: number; sensors?: boolean; ignore?: Entity }): Entity[]"),
    ("physics.raycast", "(origin: Vector, direction: Vector, distance?: number | null, ignore?: Entity | null): { object: Entity; point: Vector; normal: Vector; distance: number } | null"),
    ("physics.raycast_all", "(origin: Vector, direction: Vector, options?: { distance?: number; mask?: number; sensors?: boolean; ignore?: Entity }): { object: Entity; collider: Entity; point: Vector; normal: Vector; distance: number }[]"),
    ("physics.set_gravity", "(gravity: Vector): void"),
    ("physics.sweep", "(what: number | Vector, place: Vector, direction: Vector, options?: { rotation?: Vector; distance?: number; mask?: number; sensors?: boolean; ignore?: Entity }): { object: Entity; collider: Entity; point: Vector; normal: Vector; distance: number } | null"),
    ("platform", "(): \"windows\" | \"macos\" | \"linux\" | \"android\" | \"ios\" | \"web\""),
    ("quality.auto", "(on: boolean): void"),
    ("quality.frame_limit", "(): number"),
    ("quality.get", "(): \"lowest\" | \"low\" | \"medium\" | \"high\" | \"ultra\""),
    ("quality.graphics", "(): string"),
    ("quality.graphics_choices", "(): string[]"),
    ("quality.is_auto", "(): boolean"),
    ("quality.is_resting", "(): boolean"),
    ("quality.part", "(part: QualityPart): QualityDetail"),
    ("quality.paused_frame_limit", "(): number"),
    ("quality.resolution", "(): number"),
    ("quality.set", "(name: \"lowest\" | \"low\" | \"medium\" | \"high\" | \"ultra\"): void"),
    ("quality.set_graphics", "(name: string): void"),
    ("quality.wanted_graphics", "(): string"),
    ("quality.set_frame_limit", "(most: number): void"),
    ("quality.set_part", "(part: QualityPart, name: QualityDetail | \"auto\"): void"),
    ("quality.set_paused_frame_limit", "(most: number): void"),
    ("quality.set_resolution", "(share: number): void"),
    ("quality.set_resting", "(on: boolean): void"),
    ("quality.set_wait_for_display", "(on: boolean): void"),
    ("quality.textures", "(size: \"auto\" | \"full\" | \"half\" | \"quarter\"): void"),
    ("quality.wait_for_display", "(): boolean"),
    ("quit", "(): void"),
    ("restart", "(): void"),
    ("save.read", "(name: string): any"),
    ("save.write", "(name: string, value: unknown): void"),
    ("scene.load", "(name: string): void"),
    ("scene.name", "(): string"),
    ("scene.names", "(): string[]"),
    ("scene.add", "(name: string, position?: Vector | null): Entity[]"),
    ("scene.restart", "(): void"),
    ("sky.set", "(name: string): void"),
    ("spawn", "(what: string | ({ name?: string } & Record<string, unknown>), position?: Vector | null, rotation?: Vector | null): Entity"),
    ("style.get", "(): \"stylized\" | \"low poly\" | \"pixel art\""),
    ("style.set", "(name: \"stylized\" | \"low poly\" | \"pixel art\"): void"),
    ("style.is_ascii", "(): boolean"),
    ("style.set_ascii", "(on: boolean): void"),
    ("style.is_fake_3d", "(): boolean"),
    ("style.set_fake_3d", "(on: boolean): void"),
    ("terrain.add", "(place: Vector, radius: number, kind?: \"auto\" | \"grass\" | \"sand\" | \"rock\" | \"earth\" | \"bare\", rough?: number): number"),
    ("terrain.changes", "(): string"),
    ("terrain.depth", "(place: Vector): number | null"),
    ("terrain.dig", "(place: Vector, radius: number, rough?: number): number"),
    ("terrain.flatten", "(place: Vector, radius: number, seconds?: number): void"),
    ("terrain.floor", "(place: Vector): number | null"),
    ("terrain.is_solid", "(place: Vector): boolean"),
    ("terrain.kind", "(place: Vector): \"auto\" | \"grass\" | \"sand\" | \"rock\" | \"earth\" | \"bare\" | null"),
    ("terrain.paint", "(place: Vector, radius: number, kind: \"auto\" | \"grass\" | \"sand\" | \"rock\" | \"earth\" | \"bare\"): void"),
    ("terrain.reset", "(): void"),
    ("terrain.restore", "(changes: string): void"),
    ("terrain.smooth", "(place: Vector, radius: number, seconds?: number): void"),
    ("terrain.tunnel", "(from: Vector, to: Vector, radius: number, rough?: number): number"),
    ("tiles.center", "(place: Vector): Vector | null"),
    ("tiles.changes", "(): string"),
    ("tiles.fill", "(from: Vector, to: Vector, tile: string | null, layer?: string): number"),
    ("tiles.find", "(tile: string, layer?: string): Vector[]"),
    ("tiles.get", "(place: Vector, layer?: string): string | null"),
    ("tiles.is_solid", "(place: Vector): boolean"),
    ("tiles.remove", "(place: Vector, radius?: number | null, layer?: string): number"),
    ("tiles.reset", "(): void"),
    ("tiles.restore", "(changes: string): void"),
    ("tiles.set", "(place: Vector, tile: string | null, layer?: string): boolean"),
    ("tiles.size", "(): Vector | null"),
    ("time.delta", "(): number"),
    ("time.now", "(): number"),
    ("time.set_speed", "(speed: number): void"),
    ("ui.focus", "(object?: Entity | null): void"),
    ("ui.hovered", "(): boolean"),
    ("ui.size", "(): Vector"),
    ("ui.theme", "(name?: string | null, changes?: Record<string, unknown>): void"),
    ("water.height", "(place: Vector): number | null"),
];

const PROPERTIES: &[(&str, &str)] = &[
    ("active", "boolean"),
    ("walking", "boolean"),
    ("arrived", "boolean"),
    ("way_left", "number"),
    ("car_speed", "number"),
    ("air_speed", "number"),
    ("climb", "number"),
    ("bank", "number"),
    ("stalled", "number"),
    ("animation", "string | null"),
    ("animations", "string[]"),
    ("children", "Entity[]"),
    ("choice", "number"),
    ("enabled", "boolean"),
    ("forward", "Vector"),
    ("grounded", "boolean"),
    ("swimming", "boolean"),
    ("climbing", "boolean"),
    ("riding", "Entity | null"),
    ("held", "boolean"),
    ("held_at", "Vector | null"),
    ("held_over", "Entity | null"),
    ("focused", "boolean"),
    ("hovered", "boolean"),
    ("icon", "string"),
    ("mass", "number | null"),
    ("name", "string"),
    ("on", "boolean"),
    ("opacity", "number"),
    ("parent", "Entity | null"),
    ("picture", "number"),
    ("playing", "boolean"),
    ("position", "Vector"),
    ("right", "Vector"),
    ("player", "number"),
    ("is_mine", "boolean"),
    ("rotation", "Vector"),
    ("scale", "Vector"),
    ("scroll", "number"),
    ("sliding", "number"),
    ("spin", "Vector"),
    ("text", "string"),
    ("up", "Vector"),
    ("value", "number"),
    ("velocity", "Vector"),
    ("visible", "boolean"),
    ("world_position", "Vector"),
    ("writing", "boolean"),
];

const METHODS: &[(&str, &str)] = &[
    ("animate", "(value: string, number: number | boolean): void"),
    ("destroy", "(): void"),
    ("hear_action", "(action?: string | null, player?: number | null): void"),
    ("ignore_action", "(action?: string | null): void"),
    ("walk_to", "(target: Vector | Entity, distance?: number): void"),
    ("stop_walking", "(): void"),
    ("pause_walking", "(on: boolean): void"),
    ("walk_state", "(): { walking: boolean; arrived: boolean; searching: boolean; reachable: boolean; paused: boolean; crossing: boolean; goal: Vector | null; left: number; velocity: Vector; points: Vector[] } | null"),
    ("drive", "(throttle: number, steer: number, handbrake?: boolean): void"),
    ("fly", "(throttle: number, pitch: number, roll: number, yaw?: number, flaps?: number, brake?: boolean): void"),
    ("emit", "(on: boolean): void"),
    ("copy", "(position?: Vector, rotation?: Vector): Entity"),
    ("tune", "(options: { volume?: number; pitch?: number; pan?: number; paused?: boolean; restart?: boolean }): void"),
    ("fade", "(opacity: number, seconds?: number): void"),
    ("get_geometry", "(name: string): any"),
    ("get_shader", "(name: string): number | Vector | number[] | null"),
    ("keep", "(): void"),
    ("look_at", "(place: Vector): void"),
    ("play", "(animation: string, options?: { fade?: number; speed?: number; loop?: boolean; restart?: boolean }): void"),
    ("play_over", "(animation: string, options?: { part?: string; fade?: number; speed?: number; loop?: boolean }): void"),
    ("play_toward", "(animation: string, x: number, y: number, options?: { speed?: number }): void"),
    ("reach", "(part: string, target: Vector | Entity, options?: { at?: Vector; strength?: number; fade?: number }): void"),
    ("let_go", "(part?: string): void"),
    ("watch", "(target?: Vector | Entity | null): void"),
    ("ride", "(animal: Entity): void"),
    ("get_off", "(): void"),
    ("net_send", "(name: string, value?: any, options?: { to?: number; quick?: boolean }): void"),
    ("share", "(name: string, value: any): void"),
    ("shared", "(name: string): any"),
    ("push", "(impulse: Vector): void"),
    ("set_force", "(force: Vector): void"),
    ("set_geometry", "(name: string, value?: number | string | boolean | Vector | Vector[] | null): void"),
    ("set_shader", "(name: string, value?: number | Vector | number[] | string | null): void"),
    ("set_variable", "(name: string, value?: any): void"),
    ("variable", "(name: string): any"),
    ("stop_over", "(): void"),
    ("teleport", "(place: Vector): void"),
    ("trigger", "(value: string): void"),
    ("turn", "(degrees: Vector): void"),
    ("get", "(component: string): any"),
    ("set", "(component: string, changes?: Record<string, unknown>): void"),
    ("remove", "(component: string): void"),
];

/// "key_pressed" is `keyPressed` in JavaScript.
pub(crate) fn camel_case(name: &str) -> String {
    let mut parts = name.split('_');
    let mut result = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let mut letters = part.chars();
        if let Some(first) = letters.next() {
            result.extend(first.to_uppercase());
            result += letters.as_str();
        }
    }
    result
}

fn table(kind: Kind) -> &'static [(&'static str, &'static str)] {
    match kind {
        Kind::Function => FUNCTIONS,
        Kind::Method => METHODS,
        Kind::Get | Kind::Set => PROPERTIES,
    }
}

fn known_type(item: &Item) -> Option<&'static str> {
    let mut table = table(item.kind).iter();
    table
        .find(|(name, _)| *name == item.name)
        .map(|(_, signature)| *signature)
}

/// The type of an item. Functions that a game adds have none in the list, and
/// take anything.
pub(crate) fn type_of(item: &Item) -> String {
    if let Some(known) = known_type(item) {
        return known.into();
    }
    if item.kind == Kind::Get {
        return "any".into();
    }
    let parameters = item.parameters.split(',').map(str::trim);
    let parameters = parameters.filter(|name| !name.is_empty()).map(|name| {
        let bare = name.trim_matches(['[', ']']);
        let bare = bare.replace(|c: char| !c.is_ascii_alphanumeric(), "_");
        let optional = if name.starts_with('[') { "?" } else { "" };
        format!("{bare}{optional}: any")
    });
    format!("({}): any", parameters.collect::<Vec<_>>().join(", "))
}

/// The help of an item, with the names that things have in JavaScript.
fn help(item: &Item) -> String {
    match (item.kind, item.name) {
        (Kind::Function, "spawn") => {
            return "Adds an object: the name of a prefab, or its components, such as \
                    `spawn({ name: \"Box\", MeshRenderer: {} }, vec(0, 5, 0))`"
                .into()
        }
        (Kind::Method, "set") => {
            return "Changes some settings of a component, and adds it if it is missing: \
                    `object.set(\"PointLight\", { intensity: 5 })`"
                .into()
        }
        _ => {}
    }
    let text = item
        .help
        .replace("nil", "null")
        .replace("a table with", "something with")
        .replace("as a table", "as an object of JavaScript")
        .replace("*/", "* /");
    // Names of functions are in ` `, and so are values such as `"left x"`.
    let parts = text.split('`').enumerate().map(|(index, part)| {
        let is_name = index % 2 == 1 && !part.contains(['"', ' ']);
        if is_name {
            camel_case(part)
        } else {
            part.to_string()
        }
    });
    parts.collect::<Vec<_>>().join("`")
}

/// Whether the engine's own list has a type for everything. For tests.
pub fn without_types(api: &ScriptApi) -> Vec<&'static str> {
    let unknown = |item: &&Item| known_type(item).is_none();
    api.items()
        .iter()
        .filter(unknown)
        .map(|item| item.name)
        .collect()
}

fn choices(text: &mut String, name: &str, about: &str, names: &[&str]) {
    let names: Vec<String> = names.iter().map(|name| format!("{name:?}")).collect();
    let names = names.join(" | ");
    writeln!(text, "/** {about} */\ndeclare type {name} = {names};\n").expect(NEVER_FAILS);
}

const NEVER_FAILS: &str = "writing to text never fails";

fn sorted(api: &ScriptApi, kind: Kind) -> Vec<&Item> {
    let mut items: Vec<&Item> = api
        .items()
        .iter()
        .filter(|item| item.kind == kind)
        .collect();
    items.sort_by_key(|item| item.name);
    items
}

fn is_writable(api: &ScriptApi, name: &str) -> bool {
    let mut items = api.items().iter();
    items.any(|item| item.kind == Kind::Set && item.name == name)
}

/// What a code editor has to know to suggest the engine's functions in
/// JavaScript and TypeScript, as the content of a `.d.ts` file.
pub fn type_definitions(api: &ScriptApi) -> String {
    let mut text = String::from(
        "// The functions of A Real Engine for JavaScript and TypeScript. Code editors read\n\
         // this file, the engine does not. It is written anew by the engine's editor.\n\n",
    );
    choices(
        &mut text,
        "Key",
        "A key of the keyboard.",
        real_engine::names::KEYS,
    );
    choices(
        &mut text,
        "MouseButton",
        "A mouse button.",
        real_engine::names::MOUSE_BUTTONS,
    );
    choices(
        &mut text,
        "PadButton",
        "A button of a gamepad.",
        real_engine::names::PAD_BUTTONS,
    );
    choices(
        &mut text,
        "PadAxis",
        "A stick of a gamepad.",
        real_engine::names::PAD_AXES,
    );
    let parts = QualityPart::ALL.map(QualityPart::name);
    choices(&mut text, "QualityPart", "A part of the picture.", &parts);
    let details = ["off", "low", "medium", "high", "ultra"];
    choices(&mut text, "QualityDetail", "How fine a part is.", &details);
    text += include_str!("../../javascript/base.d.ts");

    text += "\n/** An object of the game. */\ndeclare class Entity {\n  private constructor();\n";
    for item in sorted(api, Kind::Get) {
        let read_only = match is_writable(api, item.name) {
            true => "",
            false => "readonly ",
        };
        let (name, kind) = (camel_case(item.name), type_of(item));
        writeln!(
            text,
            "  /** {} */\n  {read_only}{name}: {kind};",
            help(item)
        )
        .expect(NEVER_FAILS);
    }
    for item in sorted(api, Kind::Method) {
        let (name, kind) = (camel_case(item.name), type_of(item));
        writeln!(text, "  /** {} */\n  {name}{kind};", help(item)).expect(NEVER_FAILS);
    }
    text += include_str!("../../javascript/entity.d.ts");
    text += "}\n";

    let mut groups: BTreeMap<&str, Vec<&Item>> = BTreeMap::new();
    for item in sorted(api, Kind::Function) {
        match item.name.split_once('.') {
            Some((group, _)) => groups.entry(group).or_default().push(item),
            None => {
                let (name, kind) = (camel_case(item.name), type_of(item));
                writeln!(
                    text,
                    "\n/** {} */\ndeclare function {name}{kind};",
                    help(item)
                )
                .expect(NEVER_FAILS);
            }
        }
    }
    for (group, items) in groups {
        writeln!(text, "\ndeclare const {}: {{", camel_case(group)).expect(NEVER_FAILS);
        for item in items {
            let name = item.name.split_once('.').map_or("", |(_, name)| name);
            let (name, kind) = (camel_case(name), type_of(item));
            writeln!(text, "  /** {} */\n  {name}{kind};", help(item)).expect(NEVER_FAILS);
        }
        text += "};\n";
    }
    text
}

/// Every function with its types, without explanations. For the documentation.
pub fn signatures(api: &ScriptApi) -> String {
    let mut text = String::new();
    let mut functions = sorted(api, Kind::Function);
    functions.sort_by_key(|item| (item.name.contains('.'), item.name));
    for item in functions {
        writeln!(text, "{}{}", camel_case(item.name), type_of(item)).expect(NEVER_FAILS);
    }
    text.push('\n');
    for item in sorted(api, Kind::Get) {
        let note = match is_writable(api, item.name) {
            true => "",
            false => " // read only",
        };
        let (name, kind) = (camel_case(item.name), type_of(item));
        writeln!(text, "object.{name}: {kind}{note}").expect(NEVER_FAILS);
    }
    text.push('\n');
    for item in sorted(api, Kind::Method) {
        writeln!(text, "object.{}{}", camel_case(item.name), type_of(item)).expect(NEVER_FAILS);
    }
    text
}
