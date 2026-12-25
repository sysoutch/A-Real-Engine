//! Scripts made of nodes as Markdown, which assistants and people can write
//! without knowing about nodes, wires and their places.
//!
//! Headings are frames, bullets are steps that happen one after the other, and
//! what stands further in happens inside. Values are written like formulas.
//! [`from_markdown`] makes a graph of it and [`to_markdown`] writes one.

mod parse;
mod read;
#[cfg(test)]
mod tests;
mod write;

use std::fmt::Write;

pub use self::read::{from_markdown, FromMarkdown, Problem};
pub use self::write::to_markdown;
use super::catalogue::{Catalogue, Definition, Usual};
use super::graph::{Input, NodeId, THEN};
use super::kind::{Kind, Names};

/// Nodes under one heading, which a frame stands around.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Section {
    pub title: String,
    /// One of the few colors of frames.
    pub color: u8,
    pub nodes: Vec<NodeId>,
}

/// What a heading says about the color of its frame, in the order of the colors.
const COLORS: [&str; 7] = [
    "gray", "blue", "green", "yellow", "orange", "pink", "purple",
];
const USUAL_COLOR: u8 = 1;
/// The headings that are no frames.
const VARIABLES: &str = "Variables";
const FUNCTIONS: &str = "Functions";
const STEPS: &str = "Steps";

/// Names that mean something of their own.
const RESERVED: &[&str] = &["true", "false", "nothing", "nil", "null", "this"];
/// Words that end a name, and with which none can begin.
const JOINING: &[&str] = &["and", "or", "not"];

/// The node behind a sign between two values, and its two sockets.
fn behind(sign: &str, a: Kind, b: Kind) -> Option<(&'static str, &'static str, &'static str)> {
    let has = |kind| a == kind || b == kind;
    let kind = match sign {
        "+" if has(Kind::Text) => "join",
        "+" if has(Kind::Place) => "add places",
        "+" => "add",
        "-" if has(Kind::Place) || (a, b) == (Kind::Object, Kind::Object) => "subtract places",
        "-" => "subtract",
        "*" if a == Kind::Place => return Some(("times place", "place", "by")),
        "*" if b == Kind::Place => return Some(("times place", "by", "place")),
        "*" => "multiply",
        "/" => "divide",
        "%" => "remainder",
        "==" => "equal",
        "!=" => "not equal",
        ">=" => "at least",
        "<=" => "at most",
        ">" => "greater",
        "<" => "less",
        "and" => "and",
        "or" => "or",
        _ => return None,
    };
    Some((kind, "a", "b"))
}

const SIGNS: [&str; 13] = [
    "+", "-", "*", "/", "%", "==", "!=", ">=", "<=", ">", "<", "and", "or",
];

/// How such a file is written, for an assistant that has never seen one.
pub const HOW_TO: &str = r##"# Rules

- `## Variables` lists what the script remembers for each object, as `- name: kind = first value`. Kinds: number, text, yes or no, place, object, list, table, anything. End it with `, shown` to show it in the inspector.
- `## Functions` lists parts that are used in several places, as `- name(by: number): number`. The kind at the end is what it gives back and can be left out.
- Every other `## Heading` is a title for the steps below it. `## Steps` has none.
- A bullet at the margin says when something begins, such as `on start`, `on frame`, `on touch`, `on key(key: "space")` or `function name`.
- The bullets inside of it are the steps, one after the other. Indent with two spaces.
- A step is a node with what goes into it: `audio.play(sound: "coin", volume: 0.5)`. What is left out has its usual value, and `object` means this object if left out.
- `if points >= 3` has the steps for yes inside of it, and for no below `- else`. The next step at the same level happens in both cases.
- `repeat(times: 3)`, `while(condition: …)`, `for each(list: …)` and `glide(seconds: 1)` do what is inside again and again. Then the next step at the same level follows.
- `sequence`, `together`, `alternate` and `pause between` have several ways on. Write each as a bullet with its name: `- first:`.
- `points = 0` puts a value into a variable, and `points += 1` adds to it.
- `enemy = spawn(prefab: "enemy")` gives the result of a step, or a value, a name for later. If a node gives several values, choose one: `hit.place`.
- A value with a name is worked out anew each time it is used. To remember what it was, put it into a variable.
- What an event or a loop gives has its own name inside of it: `seconds` in `on frame`, `other` in `on touch`, `number` in `repeat`.
- Values: `5`, `"text"`, `true`, a place `[x, y, z]`, `this`, a variable, or a node that gives a value. They can be calculated with `+ - * / %`, compared with `== != > < >= <=` and joined with `and or not`. `+` also joins texts.
- `other.position` reads a property of an object, `other.position = [0, 1, 0]` changes it, `other:destroy()` does something with it, and `place.x` is a part of a place.
- `call name(by: 3)` runs an own function, `give back(result: 5)` ends it. `send(object: other, message: "open")` calls a function of another object's scripts, in any language, and `on message(message: "open")` hears it.
- `go to name` leads to a step that has a name.
- Use only nodes that exist, with the names of their sockets.
"##;

/// A script that shows most of the rules.
pub const EXAMPLE: &str = r##"# Door

## Variables
- needed: number = 3, shown
- coins: number = 0
- closed: place = [0, 0, 0]

## Opens once enough coins are found
- on message(message: "coin found")
  - coins += 1
  - if coins == needed
    - closed = this.position
    - audio.play(sound: "door")
    - glide(seconds: 1.5)
      - this.position = closed + [0, 3 * part, 0]
  - else
    - print(value: "Still missing: " + (needed - coins))
"##;

fn socket(socket: &super::Socket) -> String {
    let mut words = format!("{}: {}", socket.name, socket.kind.name());
    if let Names::Choices(all) = &socket.names {
        // Keys and the like are many, but nobody can guess them.
        let _ = write!(words, " ({})", all.join(" | "));
    }
    match &socket.usual {
        Usual::Missing => {}
        Usual::This => words += " = this",
        Usual::Nothing => words += "?",
        Usual::Value(value) => {
            let _ = write!(words, " = {}", literal(value).unwrap_or_default());
        }
    }
    words
}

/// A node in one line, with what it takes and gives.
fn line(one: &Definition) -> String {
    let inputs: Vec<String> = one.inputs.iter().map(socket).collect();
    let mut words = format!("- `{}({})`", one.kind, inputs.join(", "));
    let outputs = one.outputs.iter();
    let outputs: Vec<String> = match &*one.outputs {
        [only] => vec![only.kind.name().into()],
        _ => outputs
            .map(|one| format!("{}: {}", one.name, one.kind.name()))
            .collect(),
    };
    if !outputs.is_empty() {
        let _ = write!(words, " gives {}", outputs.join(", "));
    }
    if one.flows != [THEN] && !one.flows.is_empty() {
        let _ = write!(words, ", ways: {}", one.flows.join(", "));
    }
    if !one.help.is_empty() {
        let _ = write!(words, ". {}", one.help.replace('\n', " "));
    }
    words
}

/// Everything an assistant needs that is not connected to the editor: the rules,
/// an example, and all nodes. `wish` says what it should write.
pub fn instructions(catalogue: &Catalogue, example: &str) -> String {
    let mut text = String::from(
        "Write a script for a game made with A Real Engine, as Markdown in the format below. \
         The editor turns it into connected nodes. Answer with the Markdown only.\n\n",
    );
    text += HOW_TO;
    let _ = write!(
        text,
        "\n# Example\n\n```markdown\n{example}```\n\n# Nodes\n"
    );
    let mut groups: std::collections::BTreeMap<&str, Vec<&Definition>> = Default::default();
    for one in catalogue.iter() {
        groups.entry(&one.group).or_default().push(one);
    }
    for (group, mut all) in groups {
        all.sort_by_key(|one| super::usual_place(&one.kind));
        let _ = write!(text, "\n## {group}\n\n");
        for one in all {
            text += &line(one);
            text.push('\n');
        }
    }
    text
}

/// A text in quotes, as it can be read again.
fn quoted(text: &str) -> String {
    let mut words = String::from("\"");
    for letter in text.chars() {
        match letter {
            '"' => words += "\\\"",
            '\\' => words += "\\\\",
            '\n' => words += "\\n",
            '\t' => words += "\\t",
            '\r' => words += "\\r",
            letter => words.push(letter),
        }
    }
    words.push('"');
    words
}

/// Something that was typed in. `None` for wires.
fn literal(input: &Input) -> Option<String> {
    Some(match input {
        Input::Number(value) => format!("{value}"),
        Input::Text(text) => quoted(text),
        Input::Flag(value) => format!("{value}"),
        Input::Place(x, y, z) => format!("[{x}, {y}, {z}]"),
        Input::From(..) => return None,
    })
}
