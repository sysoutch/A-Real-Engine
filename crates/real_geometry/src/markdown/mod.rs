//! A graph as Markdown, which people can read and assistants can write. It has
//! the same nodes as the file, but not where they lie in the editor: reading
//! it puts them in order. Titles and boxes around nodes are left out.

mod read;
mod write;

use std::fmt::Write;

use crate::catalogue::{Catalogue, Names, Socket, Usual, EACH};
use crate::graph::Graph;
use crate::reader::quote;
use crate::Input;

pub use read::from_markdown;
pub use write::to_markdown;

/// Something in the text that could not be read.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    /// Counted from 1.
    pub line: usize,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct FromMarkdown {
    /// Its first heading.
    pub name: Option<String>,
    pub graph: Graph,
}

/// The heading above the variables. Everything else is a step.
const VARIABLES: &str = "Variables";

const HOW_TO: &str = r##"# Rules

- `## Variables` lists what an object of a scene can set, as `- name: kind = first value`. Kinds: number, text, yes or no, place, curve. End it with `, shown` to show it in the inspector, or with `, shown: "What it is for"` to give it a tooltip there as well.
- `## Steps` lists the nodes, one to a line. `- post = box(size: [0.1, 1, 0.1])` gives the result of a node a name for the lines below it.
- `- result(shape: post)` is the finished model. Every graph has it exactly once.
- What is left out has its usual value. What has no usual value has to be given.
- Values: `5`, `"text"`, `true`, a place `[x, y, z]`, a color `"#8a5a2b"`, the name of a variable or of a line above, or another node: `paint(shape: box(), color: "#8a5a2b")`.
- If a node gives several values, choose one: `split place(place: size).x`.
- Numbers and places can be calculated with `+ - * /`, and the numbers of a place can be names too: `[length / 2, 0, 0]`.
- Sockets with a number, such as `shape_1`, `shape_2`, take any number of things.
- `each number` and the like also take a value that differs for every place, face or point it is used on: `push(shape: ground, by: noise at(size: 2, high: 0.5))`. It starts at `position`, `normal`, `place number`, `noise at` or `random each`, and can be calculated with. All other sockets need one value for everything.
- Such a value is worked out where it is used. To use the same one before and after copying or moving, keep it with `store` or `store on points` and read it with `stored number`.
- Meters and degrees. Y is up. Shapes are around their middle.
- The same seed always gives the same model. Give nodes different seeds, or they do the same.
- Use only nodes that exist, with the names of their sockets.
"##;

/// A graph that shows most of the rules.
pub const EXAMPLE: &str = r##"# Fence

## Variables
- path: curve = [[0, 0, 0], [4, 0, 1], [8, 0, 0]], shown: "Where the fence goes"
- height: number = 1.2, shown
- wood: text = "#8a5a2b", shown: "The color of the wood"

## Steps
- posts = points along(curve: path, apart: 1)
- post = bevel(shape: box(size: [0.12, height, 0.12]), width: 0.02)
- standing = put on ground(shape: post)
- uneven = vary points(points: posts, turn: [2, 8, 2], smallest: 0.95, largest: 1.05, seed: 3)
- upper = move curve(curve: path, move: [0, height * 0.8, 0])
- lower = move curve(curve: path, move: [0, height * 0.4, 0])
- rail = rectangle(width: 0.05, height: 0.12)
- all = join shapes(shape_1: place copies(points: uneven, shape_1: standing), shape_2: sweep(outline: rail, along: upper), shape_3: sweep(outline: rail, along: lower))
- result(shape: paint(shape: all, color: wood))
"##;

fn socket(socket: &Socket) -> String {
    let each = if socket.each { EACH } else { "" };
    let mut words = format!("{}: {each}{}", socket.name, socket.kind.name());
    if let Names::Choices(all) = &socket.names {
        let _ = write!(words, " ({})", all.join(" | "));
    }
    match &socket.usual {
        Usual::Missing => {}
        Usual::Nothing => words += "?",
        Usual::Here(source) => {
            let _ = write!(words, " = {}", source.name());
        }
        Usual::Value(value) => {
            let _ = write!(words, " = {}", literal(value).unwrap_or_default());
        }
    }
    words
}

/// Everything an assistant needs to write a graph: the rules, an example, and
/// all nodes. `wish` says what it should make.
pub fn instructions(wish: &str) -> String {
    let mut text = String::from("Write a 3D model as a graph of nodes, in Markdown.\n\n");
    if !wish.trim().is_empty() {
        let _ = write!(text, "What it should make: {}\n\n", wish.trim());
    }
    text += HOW_TO;
    let _ = write!(
        text,
        "\n# Example\n\n```markdown\n{EXAMPLE}```\n\n# Nodes\n"
    );
    let mut group = "";
    for one in Catalogue::get().iter() {
        if one.group != group {
            group = one.group;
            let _ = write!(text, "\n## {group}\n\n");
        }
        let inputs: Vec<String> = one.inputs.iter().chain(&one.many).map(socket).collect();
        let _ = write!(text, "- `{}({})`", one.kind, inputs.join(", "));
        let outputs: Vec<String> = match &*one.outputs {
            [only] => vec![only.kind.name().into()],
            all => all
                .iter()
                .map(|one| format!("{}: {}", one.name, one.kind.name()))
                .collect(),
        };
        if !outputs.is_empty() {
            let _ = write!(text, " gives {}", outputs.join(", "));
        }
        let _ = writeln!(text, ". {}", one.help);
    }
    text
}

/// Something that was typed in. `None` for wires.
fn literal(input: &Input) -> Option<String> {
    Some(match input {
        Input::Number(value) => format!("{value}"),
        Input::Text(text) => quote(text),
        Input::Flag(value) => format!("{value}"),
        Input::Place(x, y, z) => format!("[{x}, {y}, {z}]"),
        Input::From(..) => return None,
    })
}
