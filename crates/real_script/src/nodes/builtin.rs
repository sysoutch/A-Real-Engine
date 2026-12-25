//! The nodes that do not come from the functions of the engine: events, what
//! decides about the way on, calculating, texts and lists.
//!
//! Sockets are written like the arguments of a function in TypeScript, and
//! `lua` and `js` say how the same looks as text.

use std::sync::Arc;

use real_engine::prelude::{Entity, World};

use super::catalogue::{Argument, Definition, Shape, Socket, Usual};
use super::graph::THEN;
use super::kind::{self, Names};
use super::{engine, math};
use crate::api;
use crate::data::Data;

/// When something begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Start,
    Frame,
    Step,
    /// A key was pressed.
    Key,
    /// Again and again.
    Every,
    /// The engine or another script calls this name.
    Named(&'static str),
    /// The name is typed into the node.
    Message,
}

/// What decides how it goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Branch,
    Sequence,
    Together,
    Repeat,
    While,
    ForEach,
    StopLoop,
    Once,
    Pause,
    Alternate,
    Wait,
    WaitUntil,
    Glide,
}

type OnWorld = fn(&mut World, Entity, &[Data]) -> Result<Vec<Data>, String>;

/// What a node does.
#[derive(Clone)]
pub enum Op {
    Event(Event),
    Flow(Flow),
    /// Something the engine offers to scripts.
    Api(Arc<api::Run>, Vec<Argument>, Shape),
    /// Only calculates, and leaves out what does not matter: the second part says
    /// which other socket is needed when the first one is true or not. So a
    /// value that is only there sometimes can stand behind its condition.
    Lazy(
        fn(&[Data]) -> Result<Data, String>,
        fn(bool) -> Option<usize>,
    ),
    /// Only calculates.
    Value(fn(&[Data]) -> Result<Data, String>),
    Values(fn(&[Data]) -> Result<Vec<Data>, String>),
    /// Asks or changes the world.
    World(OnWorld),
    This,
    Send,
    /// A variable of the scripts of another object.
    GetOf,
    SetOf,
    Get,
    Set,
    Change,
    Function,
    Call,
    GiveBack,
}

/// A node as text, with the names of its sockets in `{ }`.
pub struct Builtin {
    pub kind: &'static str,
    title: &'static str,
    group: &'static str,
    /// The sockets, as `(name: type): type`.
    signature: &'static str,
    help: &'static str,
    /// The ways on. Ends with `!` for events, which nothing leads into.
    flows: &'static str,
    op: Op,
    pub lua: &'static str,
    pub js: &'static str,
}

/// A node that only gives a value.
const fn value(
    (kind, title, group): (&'static str, &'static str, &'static str),
    signature: &'static str,
    help: &'static str,
    op: Op,
    lua: &'static str,
    js: &'static str,
) -> Builtin {
    Builtin {
        kind,
        title,
        group,
        signature,
        help,
        flows: "",
        op,
        lua,
        js,
    }
}

const fn event(
    kind: &'static str,
    title: &'static str,
    signature: &'static str,
    help: &'static str,
    event: Event,
) -> Builtin {
    Builtin {
        kind,
        title,
        group: "Events",
        signature,
        help,
        flows: "then!",
        op: Op::Event(event),
        lua: "",
        js: "",
    }
}

const fn flow(
    kind: &'static str,
    title: &'static str,
    signature: &'static str,
    help: &'static str,
    flows: &'static str,
    flow: Flow,
) -> Builtin {
    Builtin {
        kind,
        title,
        group: "Flow",
        signature,
        help,
        flows,
        op: Op::Flow(flow),
        lua: "",
        js: "",
    }
}

/// A step that needs the engine.
const fn step(
    (kind, title, group): (&'static str, &'static str, &'static str),
    signature: &'static str,
    help: &'static str,
    op: Op,
    lua: &'static str,
    js: &'static str,
) -> Builtin {
    Builtin {
        kind,
        title,
        group,
        signature,
        help,
        flows: THEN,
        op,
        lua,
        js,
    }
}

const LOGIC: &str = "Logic";
const MATHS: &str = "Maths";
const PLACES: &str = "Places";
const TEXTS: &str = "Text";
const LISTS: &str = "Lists";
const OBJECTS: &str = "Objects";
const VALUES: &str = "Values";
const MOVING: &str = "Place and movement";
const COMPONENTS: &str = "Components";

#[rustfmt::skip]
pub const ALL: &[Builtin] = &[
    event("on start", "When it starts", "(): void",
        "Once, before the first frame", Event::Start),
    event("on frame", "Every frame", "(): { seconds: number }",
        "For each picture, with the seconds since the last one. Multiply speeds with them", Event::Frame),
    event("on step", "Every physics step", "(): { seconds: number }",
        "60 times a second, before things with physics move. Move them here", Event::Step),
    event("on key", "When a key is pressed", "(key: Key = space): void",
        "At the moment a key goes down", Event::Key),
    event("every", "Again and again", "(seconds: number = 1): void",
        "Each time this many seconds have passed", Event::Every),
    event("on touch", "When touched", "(): { other: Entity }",
        "Something started touching this object, or went into its sensor", Event::Named("on_touch")),
    event("on leave", "When let go", "(): { other: Entity }",
        "Something stopped touching this object, or left its sensor", Event::Named("on_leave")),
    event("on click", "When a button is clicked", "(): { button: Entity }",
        "A button of the interface was pressed: this object, or one inside of it", Event::Named("on_click")),
    event("on message", "When told", "(message: string): { first: any; second: any; third: any }",
        "Another script, in any language, sent this message with Send", Event::Message),
    event("on animation end", "When an animation ends", "(): { name: string }",
        "An animation that does not repeat is over, here or inside of this object", Event::Named("on_animation_end")),
    event("on arrive", "When it arrives", "(): void",
        "This object came to the goal that Walk to gave it", Event::Named("on_arrive")),
    event("on change", "When a slider moves", "(): { bar: Entity; value: number }",
        "The player moved a slider: this object, or one inside of it", Event::Named("on_change")),
    event("on toggle", "When a switch is turned", "(): { part: Entity; on: boolean }",
        "The player turned a switch, a checkbox or a tab on or off", Event::Named("on_toggle")),
    event("on choose", "When an option is chosen", "(): { part: Entity; index: number; text: string }",
        "The player chose another option of a choice, counted from 0", Event::Named("on_choose")),
    event("on type", "When something is typed", "(): { field: Entity; text: string }",
        "The player changed what is written in a text field", Event::Named("on_type")),
    event("on submit", "When Enter is pressed in a field", "(): { field: Entity; text: string }",
        "The player ended writing with Enter", Event::Named("on_submit")),
    event("on close", "When a window closes", "(): { window: Entity }",
        "A window of the interface was closed", Event::Named("on_close")),

    flow("branch", "If", "(condition: boolean): void",
        "Goes on in one of two ways", "yes|no", Flow::Branch),
    flow("sequence", "One after the other", "(): void",
        "Does the first way to its end, then the second, then the third", "first|second|third", Flow::Sequence),
    flow("together", "At the same time", "(): void",
        "Begins all ways at once. One that waits does not hold up the others", "first|second|third", Flow::Together),
    flow("repeat", "Repeat", "(times: number = 3): { number: number }",
        "Does something several times. The number counts from 1", "each|done", Flow::Repeat),
    flow("while", "Repeat while", "(condition: boolean): void",
        "Does something again as long as the condition is true. Needs a Wait inside if that takes longer than a moment", "each|done", Flow::While),
    flow("for each", "For each in a list", "(list: List): { item: any; number: number }",
        "Does something with everything in a list. The number counts from 1", "each|done", Flow::ForEach),
    flow("stop loop", "Stop repeating", "(): void",
        "Leaves the loop it is in, which goes on with its way done", "", Flow::StopLoop),
    flow("once", "Only once", "(): void",
        "Goes on the first time only", "then", Flow::Once),
    flow("pause between", "Not too often", "(seconds: number = 0.5): void",
        "Goes on only if this many seconds have passed since the last time. For shots and jumps", "then|too soon", Flow::Pause),
    flow("alternate", "Take turns", "(): void",
        "Goes one way the first time, the other way the next time", "one|other", Flow::Alternate),
    flow("wait", "Wait", "(seconds: number = 1): void",
        "Goes on after some time. Everything else runs meanwhile", "then", Flow::Wait),
    flow("wait until", "Wait until", "(condition: boolean): void",
        "Looks at the condition in every frame and goes on once it is true", "then", Flow::WaitUntil),
    flow("glide", "Change smoothly", "(seconds: number = 1, ease: Ease = smooth): { part: number }",
        "Takes the way each in every frame, with a part that goes from 0 to 1, then the way done", "each|done", Flow::Glide),

    value(("and", "And", LOGIC), "(a: boolean, b: boolean): boolean", "Whether both are true",
        Op::Lazy(math::and, |first| first.then_some(1)), "({a} and {b})", "({a} && {b})"),
    value(("or", "Or", LOGIC), "(a: boolean, b: boolean): boolean", "Whether at least one is true",
        Op::Lazy(math::or, |first| (!first).then_some(1)), "({a} or {b})", "({a} || {b})"),
    value(("not", "Not", LOGIC), "(a: boolean): boolean", "Turns yes into no, and no into yes",
        Op::Value(math::not), "(not {a})", "(!{a})"),
    value(("equal", "Is the same", LOGIC), "(a: any, b: any): boolean", "Whether two values are the same",
        Op::Value(math::equal), "({a} == {b})", "same({a}, {b})"),
    value(("not equal", "Is different", LOGIC), "(a: any, b: any): boolean", "Whether two values are not the same",
        Op::Value(math::not_equal), "({a} ~= {b})", "(!same({a}, {b}))"),
    value(("greater", "Is greater", LOGIC), "(a: number, b: number): boolean", "Whether A is greater than B",
        Op::Value(math::greater), "({a} > {b})", "({a} > {b})"),
    value(("less", "Is less", LOGIC), "(a: number, b: number): boolean", "Whether A is less than B",
        Op::Value(math::less), "({a} < {b})", "({a} < {b})"),
    value(("at least", "Is at least", LOGIC), "(a: number, b: number): boolean", "Whether A is B or greater",
        Op::Value(math::at_least), "({a} >= {b})", "({a} >= {b})"),
    value(("at most", "Is at most", LOGIC), "(a: number, b: number): boolean", "Whether A is B or less",
        Op::Value(math::at_most), "({a} <= {b})", "({a} <= {b})"),
    value(("exists", "Is there", LOGIC), "(value?: any): boolean", "Whether there is something at all: an object that is still in the game, or any other value",
        Op::World(engine::exists), "exists({value})", "exists({value})"),
    value(("pick", "Pick one of two", LOGIC), "(condition: boolean, yes?: any, no?: any): any", "One value if the condition is true, the other if not",
        Op::Lazy(math::pick, |first| Some(if first { 1 } else { 2 })), "pick({condition}, {yes}, {no})", "({condition} ? {yes} : {no})"),

    value(("number", "Number", VALUES), "(value: number): number", "A number to use in several places",
        Op::Value(math::same_value), "{value}", "{value}"),
    value(("text", "Text", VALUES), "(value: string = ): string", "A text to use in several places",
        Op::Value(math::same_value), "{value}", "{value}"),
    value(("flag", "Yes or no", VALUES), "(value: boolean): boolean", "Yes or no, to use in several places",
        Op::Value(math::same_value), "{value}", "{value}"),
    value(("color", "Color", VALUES), "(color: string = #ffffff, opacity: number = 1): List", "A color for the settings of components: red, green, blue and how solid it is",
        Op::Value(math::color), "color({color}, {opacity})", "color({color}, {opacity})"),

    value(("add", "Add", MATHS), "(a: number, b: number): number", "A plus B",
        Op::Value(math::add), "({a} + {b})", "({a} + {b})"),
    value(("subtract", "Subtract", MATHS), "(a: number, b: number): number", "A minus B",
        Op::Value(math::subtract), "({a} - {b})", "({a} - {b})"),
    value(("multiply", "Multiply", MATHS), "(a: number, b: number = 1): number", "A times B",
        Op::Value(math::multiply), "({a} * {b})", "({a} * {b})"),
    value(("divide", "Divide", MATHS), "(a: number, b: number = 1): number", "A divided by B",
        Op::Value(math::divide), "({a} / {b})", "({a} / {b})"),
    value(("remainder", "Remainder", MATHS), "(a: number, b: number = 2): number", "What is left of A after dividing it by B, never below zero if B is not",
        Op::Value(math::remainder), "({a} % {b})", "remainder({a}, {b})"),
    value(("power", "Power", MATHS), "(a: number, b: number = 2): number", "A times itself, B times",
        Op::Value(math::power), "({a} ^ {b})", "({a} ** {b})"),
    value(("root", "Square root", MATHS), "(a: number): number", "The number that gives A when multiplied by itself",
        Op::Value(math::root), "math.sqrt({a})", "Math.sqrt({a})"),
    value(("absolute", "Without its sign", MATHS), "(a: number): number", "How far a number is from zero",
        Op::Value(math::absolute), "math.abs({a})", "Math.abs({a})"),
    value(("sign", "Sign", MATHS), "(a: number): number", "-1 below zero, 1 above it, and 0 for zero",
        Op::Value(math::sign), "sign({a})", "Math.sign({a})"),
    value(("smaller of", "Smaller of two", MATHS), "(a: number, b: number): number", "The smaller of two numbers",
        Op::Value(math::smaller), "math.min({a}, {b})", "Math.min({a}, {b})"),
    value(("larger of", "Larger of two", MATHS), "(a: number, b: number): number", "The larger of two numbers",
        Op::Value(math::larger), "math.max({a}, {b})", "Math.max({a}, {b})"),
    value(("limit", "Keep between", MATHS), "(value: number, low: number = 0, high: number = 1): number", "The number, but not below or above these two",
        Op::Value(math::limit), "math.max({low}, math.min({high}, {value}))", "Math.max({low}, Math.min({high}, {value}))"),
    value(("round", "Round", MATHS), "(a: number): number", "The nearest whole number",
        Op::Value(math::round), "math.floor({a} + 0.5)", "Math.floor({a} + 0.5)"),
    value(("round down", "Round down", MATHS), "(a: number): number", "The next whole number below",
        Op::Value(math::round_down), "math.floor({a})", "Math.floor({a})"),
    value(("round up", "Round up", MATHS), "(a: number): number", "The next whole number above",
        Op::Value(math::round_up), "math.ceil({a})", "Math.ceil({a})"),
    value(("mix", "Between two numbers", MATHS), "(a: number, b: number = 1, part: number = 0.5): number", "A at part 0, B at part 1, and what lies between",
        Op::Value(math::mix), "mix({a}, {b}, {part})", "mix({a}, {b}, {part})"),
    value(("change range", "Change the range", MATHS), "(value: number, low: number = 0, high: number = 1, new_low: number = 0, new_high: number = 100): number", "Turns a number between low and high into one that lies in the same way between two others",
        Op::Value(math::change_range), "change_range({value}, {low}, {high}, {new_low}, {new_high})", "changeRange({value}, {low}, {high}, {new_low}, {new_high})"),
    value(("sine", "Wave (sine)", MATHS), "(degrees: number): number", "Swings between -1 and 1 while the degrees go from 0 to 360. For everything that goes up and down",
        Op::Value(math::sine), "math.sin(math.rad({degrees}))", "Math.sin({degrees} * Math.PI / 180)"),
    value(("cosine", "Wave (cosine)", MATHS), "(degrees: number): number", "The same as sine, but it starts at 1",
        Op::Value(math::cosine), "math.cos(math.rad({degrees}))", "Math.cos({degrees} * Math.PI / 180)"),
    value(("angle", "Angle of a direction", MATHS), "(x: number, y: number): number", "The degrees of a direction, from X towards Y",
        Op::Value(math::angle), "math.deg(math.atan({y}, {x}))", "(Math.atan2({y}, {x}) * 180 / Math.PI)"),
    value(("random", "Random number", MATHS), "(low: number = 0, high: number = 1): number", "Any number between these two, another one each time",
        Op::Value(math::random), "({low} + math.random() * ({high} - {low}))", "({low} + Math.random() * ({high} - {low}))"),
    value(("random whole", "Random whole number", MATHS), "(low: number = 1, high: number = 6): number", "Like a die: a whole number, these two included",
        Op::Value(math::random_whole), "math.random({low}, {high})", "({low} + Math.floor(Math.random() * ({high} - {low} + 1)))"),
    value(("chance", "Chance", MATHS), "(part: number = 0.5): boolean", "Yes by chance: never at 0, half of the time at 0.5, always at 1",
        Op::Value(math::chance), "(math.random() < {part})", "(Math.random() < {part})"),

    value(("place", "Make a place", PLACES), "(x: number, y: number, z: number): Vector", "Three numbers as a place, a direction, a size or a speed",
        Op::Value(math::place), "vec({x}, {y}, {z})", "vec({x}, {y}, {z})"),
    value(("split place", "Split a place", PLACES), "(place: Vector): { x: number; y: number; z: number }", "The three numbers of a place",
        Op::Values(math::split_place), "{place}", "{place}"),
    value(("change place", "Change a part of a place", PLACES), "(place: Vector, x?: number, y?: number, z?: number): Vector", "The same place, with the numbers that are given instead of its own",
        Op::Value(math::change_place), "change_place({place}, {x}, {y}, {z})", "changePlace({place}, {x}, {y}, {z})"),
    value(("add places", "Add places", PLACES), "(a: Vector, b: Vector): Vector", "A plus B, part by part",
        Op::Value(math::add_places), "({a} + {b})", "{a}.plus({b})"),
    value(("subtract places", "Subtract places", PLACES), "(a: Vector, b: Vector): Vector", "A minus B: the way from B to A",
        Op::Value(math::subtract_places), "({a} - {b})", "{a}.minus({b})"),
    value(("times place", "Place times a number", PLACES), "(place: Vector, by: number = 1): Vector", "Makes a direction or a speed longer or shorter",
        Op::Value(math::times_place), "({place} * {by})", "{place}.times({by})"),
    value(("length", "Length", PLACES), "(place: Vector): number", "How long a direction is, or how fast a speed",
        Op::Value(math::length), "{place}:length()", "{place}.length()"),
    value(("normalized", "Only the direction", PLACES), "(place: Vector): Vector", "The same direction with a length of 1",
        Op::Value(math::normalized), "{place}:normalized()", "{place}.normalized()"),
    value(("limited", "Not longer than", PLACES), "(place: Vector, longest: number = 1): Vector", "The same direction, but not longer than this",
        Op::Value(math::limited), "{place}:limited({longest})", "{place}.limited({longest})"),
    value(("distance", "Distance", PLACES), "(a: Vector, b: Vector): number", "How far two places or objects are from each other",
        Op::Value(math::distance), "{a}:distance({b})", "{a}.distance({b})"),
    value(("mix places", "Between two places", PLACES), "(a: Vector, b: Vector, part: number = 0.5): Vector", "A at part 0, B at part 1, and what lies between",
        Op::Value(math::mix_places), "{a}:lerp({b}, {part})", "{a}.lerp({b}, {part})"),
    value(("towards", "A step towards", PLACES), "(from: Vector, to: Vector, step: number = 0.1): Vector", "From one place towards another, but never past it",
        Op::Value(math::towards), "towards({from}, {to}, {step})", "towards({from}, {to}, {step})"),
    value(("dot", "Same direction", PLACES), "(a: Vector, b: Vector): number", "Above zero if two directions point the same way, below if they point against each other",
        Op::Value(math::dot), "{a}:dot({b})", "{a}.dot({b})"),
    value(("cross", "Across both", PLACES), "(a: Vector, b: Vector): Vector", "The direction that stands upright on two others",
        Op::Value(math::cross), "{a}:cross({b})", "{a}.cross({b})"),

    value(("join", "Join texts", TEXTS), "(a: string = , b: string = , c: string = ): string", "Writes texts one after the other. Numbers become text by themselves",
        Op::Value(math::join), "({a} .. {b} .. {c})", "({a} + {b} + {c})"),
    value(("number text", "Number as text", TEXTS), "(number: number, decimals: number = 0): string", "A number with exactly so many decimals",
        Op::Value(math::number_text), "number_text({number}, {decimals})", "numberText({number}, {decimals})"),
    value(("text number", "Text as number", TEXTS), "(text: string): number | null", "The number that is written in a text, or nothing",
        Op::Value(math::text_number), "tonumber({text})", "textNumber({text})"),
    value(("text length", "Length of a text", TEXTS), "(text: string = ): number", "How many letters a text has",
        Op::Value(math::text_length), "utf8.len({text})", "[...{text}].length"),
    value(("contains", "Text contains", TEXTS), "(text: string = , part: string = ): boolean", "Whether a text is found inside another one",
        Op::Value(math::contains), "({text}:find({part}, 1, true) ~= nil)", "{text}.includes({part})"),
    value(("large letters", "In large letters", TEXTS), "(text: string = ): string", "The text in capital letters",
        Op::Value(math::large_letters), "{text}:upper()", "{text}.toUpperCase()"),

    value(("list", "Make a list", LISTS), "(first?: any, second?: any, third?: any, fourth?: any): List", "A list of what is connected",
        Op::Value(math::list), "list({first}, {second}, {third}, {fourth})", "list({first}, {second}, {third}, {fourth})"),
    value(("count", "How many", LISTS), "(list: List): number", "How many things are in a list",
        Op::Value(math::count), "#{list}", "{list}.length"),
    value(("item", "One of a list", LISTS), "(list: List, number: number = 1): any", "What is at a place in the list, counted from 1, or nothing",
        Op::Value(math::item), "{list}[{number}]", "({list}[{number} - 1] ?? null)"),
    value(("random item", "Any of a list", LISTS), "(list: List): any", "Something of the list by chance, or nothing if it is empty",
        Op::Value(math::random_item), "random_item({list})", "randomItem({list})"),
    value(("in list", "Is in a list", LISTS), "(list: List, item: any): boolean", "Whether something is in the list",
        Op::Value(math::in_list), "in_list({list}, {item})", "inList({list}, {item})"),
    value(("with item", "List with one more", LISTS), "(list: List, item: any): List", "The list with something added at its end. Put it into a variable to keep it",
        Op::Value(math::with_item), "with_item({list}, {item})", "[...{list}, {item}]"),
    value(("without item", "List without", LISTS), "(list: List, item: any): List", "The list without something that is in it. Put it into a variable to keep it",
        Op::Value(math::without_item), "without_item({list}, {item})", "{list}.filter((one) => !same(one, {item}))"),
    value(("field", "Part of a table", LISTS), "(table: Table, name: string): any", "What a table holds under a name, or nothing",
        Op::Value(math::field), "{table}[{name}]", "({table}[{name}] ?? null)"),
    value(("with field", "Table with", LISTS), "(table?: Table, name: string, value?: any): Table", "The table with something under a name. Without a table, a new one",
        Op::Value(math::with_field), "with_field({table}, {name}, {value})", "({ ...{table}, [{name}]: {value} })"),

    value(("this", "This object", OBJECTS), "(): Entity", "The object that the script belongs to",
        Op::This, "self.entity", "this.entity"),
    step(("move", "Move", MOVING), "(object: Entity, by: Vector): void",
        "Changes the place of an object by a little. For steady movement, multiply a speed with the seconds of the frame",
        Op::World(engine::move_by), "{object}.position = {object}.position + {by}", "{object}.position = {object}.position.plus({by});"),
    step(("move towards", "Move towards", MOVING), "(object: Entity, place: Vector, step: number = 0.1): void",
        "Brings an object closer to a place in the world, but never past it",
        Op::World(engine::move_towards), "{object}.world_position = towards({object}.world_position, {place}, {step})", "{object}.worldPosition = towards({object}.worldPosition, {place}, {step});"),
    step(("send", "Send a message", OBJECTS), "(object: Entity, message: string, first?: any, second?: any, third?: any): void",
        "Tells all scripts of an object, whatever language they are written in: it calls their function with this name",
        Op::Send, "{object}:send({message}, {first}, {second}, {third})", "{object}.send({message}, {first}, {second}, {third});"),
    step(("print", "Write to the console", "Game"), "(value?: any): void",
        "Shows a value in the console of the editor, for finding mistakes",
        Op::World(engine::print), "print({value})", "print({value});"),
    value(("component value", "Setting of a component", COMPONENTS), "(object: Entity, component: string, setting: string): any",
        "One setting from the inspector. A setting inside of another one has a dot: projection.height",
        Op::World(engine::component_value), "component_value({object}, {component}, {setting})", "componentValue({object}, {component}, {setting})"),
    step(("set component value", "Change a setting", COMPONENTS), "(object: Entity, component: string, setting: string, value?: any): void",
        "Changes one setting of a component, and adds the component if it is missing",
        Op::World(engine::set_component_value), "set_component_value({object}, {component}, {setting}, {value})", "setComponentValue({object}, {component}, {setting}, {value});"),
];

pub fn find(kind: &str) -> Option<&'static Builtin> {
    ALL.iter().find(|one| one.kind == kind)
}

/// Where a node stands among those that are written here. They are in the order
/// in which they are needed.
pub fn usual_place(kind: &str) -> usize {
    let place = ALL.iter().position(|one| one.kind == kind);
    place.unwrap_or(ALL.len())
}

pub fn all() -> impl Iterator<Item = Definition> {
    ALL.iter().map(define)
}

fn define(from: &Builtin) -> Definition {
    let (parameters, result) =
        kind::read_signature(from.signature).expect("a test reads all signatures");
    let inputs = parameters.iter().map(|parameter| {
        let mut socket = Socket::of_parameter(parameter);
        if socket.name == "component" {
            socket.names = Names::Component;
        }
        if socket.name == "condition" {
            // Nothing decided is worth a word.
            socket.usual = Usual::Missing;
        }
        socket
    });
    let outputs = match (result.is_void, result.fields.is_empty()) {
        (true, _) => Vec::new(),
        (false, true) => {
            let mut output = Socket::new("result", result.kind);
            output.label = super::catalogue::readable(match result.kind {
                kind::Kind::Any => "value",
                kind => kind.name(),
            });
            vec![output]
        }
        (false, false) => {
            let fields = result.fields.iter();
            fields
                .map(|field| Socket::new(field.name.clone(), field.kind.kind))
                .collect()
        }
    };
    let flows = from.flows.trim_end_matches('!');
    let is_step = matches!(from.op, Op::Flow(_));
    Definition {
        kind: from.kind.into(),
        title: from.title.into(),
        group: from.group.into(),
        help: from.help.into(),
        inputs: inputs.collect(),
        outputs,
        flows: flows
            .split('|')
            .filter(|name| !name.is_empty())
            .map(String::from)
            .collect(),
        acts: !from.flows.ends_with('!') && (is_step || !from.flows.is_empty()),
        op: from.op.clone(),
    }
}
