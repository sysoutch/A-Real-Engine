//! Tools for scripts made of nodes.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::sync::Arc;

use real_script::nodes::{
    definitions, mistakes, to_text, usual_of, Catalogue, Definition, Frame, Function, Graph, Input,
    Kind, Names, Node, NodeId, Socket, TextLanguage, Usual, Variable, EXAMPLE, HOW_TO, NODES_END,
    THEN,
};
use real_script::ScriptFiles;
use serde_json::{Map, Value};

use super::tools::{counted, done, need, text, Answer, Context};
use crate::nodes::{frame_around, players, read_markdown, tidy_graph, write_markdown};
use crate::workspace::{file_label, Workspace};

type Known = BTreeMap<NodeId, Arc<Definition>>;

/// Names that a call gave to its new nodes.
type NewNames = BTreeMap<String, NodeId>;

/// The file that is meant. Its folder and its ending can be left out.
fn file_of(workspace: &Workspace, name: &str) -> Result<String, String> {
    let files = workspace.live.app.world.resource::<ScriptFiles>();
    let names: Vec<&str> = files
        .names()
        .filter(|name| real_script::is_nodes(name))
        .collect();
    let is_meant = |file: &&&str| **file == name || file_label(file) == name;
    if let Some(found) = names.iter().find(is_meant) {
        return Ok(found.to_string());
    }
    let list = match names.is_empty() {
        true => "The project has none yet: give `create` as true to make it.".to_string(),
        false => format!(
            "There are: {}. Give `create` as true to make a new one.",
            names.join(", ")
        ),
    };
    Err(format!(
        "There is no script made of nodes named {name}. {list}"
    ))
}

fn write_input(input: &Input) -> String {
    match input {
        Input::Number(value) => format!("{value}"),
        Input::Text(value) => format!("{value:?}"),
        Input::Flag(value) => format!("{value}"),
        Input::Place(x, y, z) => format!("[{x}, {y}, {z}]"),
        Input::From(id, output) => format!("<- {id}.{output}"),
    }
}

fn write_socket(socket: &Socket) -> String {
    let mut words = format!("{}: {}", socket.name, socket.kind.name());
    if let Names::Choices(all) = &socket.names {
        let _ = write!(words, " ({})", all.join(" | "));
    }
    match &socket.usual {
        Usual::This => words += " = this object",
        Usual::Nothing => words += " (can be left out)",
        Usual::Missing => {}
        Usual::Value(value) => {
            let _ = write!(words, " = {}", write_input(value));
        }
    }
    words
}

fn write_definition(one: &Definition) -> String {
    let mut words = format!(
        "`{}`  {} [{}]. {}",
        one.kind, one.title, one.group, one.help
    );
    if !one.inputs.is_empty() {
        let inputs: Vec<String> = one.inputs.iter().map(write_socket).collect();
        let _ = write!(words, "\n    with  {}", inputs.join("; "));
    }
    if !one.outputs.is_empty() {
        let outputs = one.outputs.iter();
        let outputs: Vec<String> = outputs
            .map(|socket| format!("{}: {}", socket.name, socket.kind.name()))
            .collect();
        let _ = write!(words, "\n    gives {}", outputs.join("; "));
    }
    if one.flows != [THEN] && !one.flows.is_empty() {
        let _ = write!(words, "\n    next  {}", one.flows.join(", "));
    }
    words
}

pub fn catalog(context: &mut Context, arguments: &Value) -> Answer {
    let catalogue = context.workspace()?.node_catalogue();
    let search = text(arguments, "search").unwrap_or_default().to_lowercase();
    let group = text(arguments, "group").map(str::to_lowercase);
    if search.is_empty() && group.is_none() {
        let mut groups: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for one in catalogue.iter() {
            groups.entry(&one.group).or_default().push(&one.kind);
        }
        let mut answer = String::from(
            "All kinds of nodes, by their groups. Ask again with `group` or `search` to see what \
             they take and give.\n",
        );
        for (group, kinds) in groups {
            let _ = writeln!(answer, "{group}: {}", kinds.join(", "));
        }
        answer += "About variables, with the variable's name in `of`: get, set, change.\n\
                   About functions, with the function's name in `of`: function (where it begins), \
                   call, give back.";
        return done(answer);
    }
    let fits = |one: &Definition| {
        let all = format!("{} {} {}", one.kind, one.title, one.help).to_lowercase();
        let is_named = search.split_whitespace().all(|word| all.contains(word));
        let is_there = |group: &String| one.group.to_lowercase() == *group;
        is_named && group.as_ref().is_none_or(is_there)
    };
    let found = catalogue.iter().filter(|one| fits(one));
    let found: Vec<String> = found.map(|one| write_definition(one)).collect();
    match found.is_empty() {
        true => Err("No node is like that. Leave `search` and `group` out to see all.".into()),
        false => done(found.join("\n")),
    }
}

/// The whole script in short lines.
fn describe(graph: &Graph, catalogue: &Catalogue) -> String {
    let known = definitions(graph, catalogue);
    let mut words = String::new();
    for one in &graph.variables {
        let _ = write!(words, "variable {:?}: {}", one.name, one.kind.name());
        if let Some(first) = &one.usual {
            let _ = write!(words, " = {}", write_input(&Input::of_property(first)));
        }
        if one.shown {
            words += ", shown in the inspector";
        }
        words.push('\n');
    }
    for one in &graph.functions {
        let takes = one.takes.iter();
        let takes: Vec<String> = takes
            .map(|(name, kind)| format!("{name}: {}", kind.name()))
            .collect();
        let _ = write!(words, "function {:?}({})", one.name, takes.join(", "));
        if let Some(gives) = one.gives {
            let _ = write!(words, " gives {}", gives.name());
        }
        words.push('\n');
    }
    for (id, node) in &graph.nodes {
        let _ = write!(words, "{id}: `{}`", node.kind);
        if !node.of.is_empty() {
            let _ = write!(words, " of {:?}", node.of);
        }
        if let Some(known) = known.get(id) {
            if known.title.to_lowercase() != node.kind {
                let _ = write!(words, " ({})", known.title);
            }
        }
        for (name, input) in &node.inputs {
            let _ = write!(words, "  {name}: {}", write_input(input));
        }
        for (way, next) in &node.then {
            let _ = write!(words, "  {way} -> {next}");
        }
        words.push('\n');
    }
    for frame in &graph.frames {
        let _ = writeln!(words, "frame {:?}", frame.text);
    }
    words
}

/// What is wrong, for whoever has to correct it.
fn problems(graph: &Graph, catalogue: &Catalogue) -> String {
    let mut words = String::new();
    for one in mistakes(graph, catalogue) {
        let kind = if one.is_serious { "MISTAKE" } else { "hint" };
        let _ = write!(words, "{kind} at node {}", one.node);
        if let Some(socket) = &one.socket {
            let _ = write!(words, ", {socket}");
        }
        let _ = writeln!(words, ": {}", one.text);
    }
    words
}

fn read(workspace: &Workspace, file: &str) -> Result<Graph, String> {
    let files = workspace.live.app.world.resource::<ScriptFiles>();
    let text = files.text(file).ok_or("the file is gone")?;
    Graph::read(text).map_err(|problem| format!("{file} cannot be read: {problem}"))
}

pub fn get(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let file = file_of(workspace, need(arguments, "script")?)?;
    let catalogue = workspace.node_catalogue();
    let graph = read(workspace, &file)?;
    let language = match text(arguments, "as") {
        None | Some("nodes") => None,
        Some("markdown") => {
            let problems = problems(&graph, &catalogue);
            return done(write_markdown(&graph, &catalogue, &file) + &problems);
        }
        Some("lua") => Some(TextLanguage::Lua),
        Some("javascript") => Some(TextLanguage::JavaScript),
        Some(other) => return Err(format!("`as` cannot be {other}.")),
    };
    let mut answer = match language {
        Some(language) => to_text(&graph, &catalogue, &file_label(&file), language),
        None => format!("{file}\n{}", describe(&graph, &catalogue)),
    };
    answer += &problems(&graph, &catalogue);
    if let Some(play) = &mut workspace.play {
        let world = &mut play.live.app.world;
        for (object, name) in players(world, &file) {
            let _ = write!(answer, "In the running game, {name}:");
            let values = real_script::nodes::variables_of(world, object, &file);
            for (name, value) in values.unwrap_or_default() {
                let value = real_script::nodes::write_value(world, &value);
                let _ = write!(answer, " {name} = {value};");
            }
            if let Some(failure) = real_script::nodes::failure_of(world, object, &file) {
                let (node, text) = (failure.node, failure.text);
                let _ = write!(answer, " STOPPED at node {node}: {text}");
            }
            answer.push('\n');
        }
    }
    done(answer)
}

fn id_of(graph: &Graph, names: &NewNames, key: &Value) -> Result<NodeId, String> {
    let key = match key {
        Value::Number(number) => number.to_string(),
        Value::String(text) => text.clone(),
        other => return Err(format!("{other} is no node.")),
    };
    let id = names.get(&key).copied().or_else(|| key.parse().ok());
    id.filter(|id| graph.nodes.contains_key(id))
        .ok_or_else(|| format!("There is no node {key}."))
}

fn kind_of(value: &Value) -> Result<Kind, String> {
    let name = value.as_str().unwrap_or_default().to_lowercase();
    Kind::from_name(&name).ok_or_else(|| {
        let names: Vec<&str> = Kind::ALL.iter().map(|kind| kind.name()).collect();
        format!("There is no kind {value}. Kinds: {}.", names.join(", "))
    })
}

fn input_of(
    graph: &Graph,
    names: &NewNames,
    known: &Known,
    value: &Value,
) -> Result<Input, String> {
    Ok(match value {
        Value::Bool(on) => Input::Flag(*on),
        Value::Number(number) => Input::Number(number.as_f64().unwrap_or_default()),
        Value::String(text) => Input::Text(text.clone()),
        Value::Array(parts) if (2..=3).contains(&parts.len()) => {
            let part = |index: usize| {
                let part = parts.get(index).map_or(Some(0.0), Value::as_f64);
                part.map(|part| part as f32)
                    .ok_or_else(|| format!("{value} is no place."))
            };
            Input::Place(part(0)?, part(1)?, part(2)?)
        }
        Value::Object(fields) => {
            let from = fields.get("from").ok_or_else(|| {
                format!("{value} is no value. A wire is {{\"from\": node, \"output\": \"name\"}}.")
            })?;
            let id = id_of(graph, names, from)?;
            let outputs = known.get(&id).map(|known| &*known.outputs);
            let outputs = outputs.unwrap_or_default();
            let output = match fields.get("output").and_then(Value::as_str) {
                Some(name) => outputs
                    .iter()
                    .find(|one| one.name == name || one.label == name),
                None if outputs.len() == 1 => outputs.first(),
                None => None,
            };
            let output = output.ok_or_else(|| {
                let names: Vec<&str> = outputs.iter().map(|one| &*one.name).collect();
                let names = names.join(", ");
                format!("Say which `output` of node {from} is meant. It has: {names}.")
            })?;
            Input::From(id, output.name.clone())
        }
        other => return Err(format!("{other} is no value for a socket.")),
    })
}

fn list<'a>(arguments: &'a Value, name: &str) -> Result<&'a [Value], String> {
    match arguments.get(name) {
        None | Some(Value::Null) => Ok(&[]),
        Some(Value::Array(all)) => Ok(all),
        Some(other) => Err(format!("`{name}` has to be a list, not {other}.")),
    }
}

fn is_removed(one: &Value) -> bool {
    one.get("remove") == Some(&Value::Bool(true))
}

fn change_variables(graph: &mut Graph, arguments: &Value) -> Result<(), String> {
    for one in list(arguments, "variables")? {
        let name = need(one, "name")?;
        if is_removed(one) {
            graph.variables.retain(|old| old.name != name);
            continue;
        }
        if graph.variable(name).is_none() {
            let kind = one.get("kind").map_or(Ok(Kind::Number), kind_of)?;
            graph.variables.push(Variable::new(name, kind));
        }
        let mut all = graph.variables.iter_mut();
        let variable = all.find(|old| old.name == name).expect("it was just added");
        if let Some(kind) = one.get("kind") {
            let kind = kind_of(kind)?;
            if kind != variable.kind {
                variable.kind = kind;
                variable.usual = usual_of(kind);
            }
        }
        if let Some(first) = one.get("first") {
            let nothing = (Graph::default(), NewNames::new(), Known::new());
            let input = input_of(&nothing.0, &nothing.1, &nothing.2, first)?;
            if input.data().map(|data| Kind::of(&data)) != Some(variable.kind) {
                let kind = variable.kind.name();
                return Err(format!(
                    "{first} cannot be the first value of {name}, whose kind is {kind}."
                ));
            }
            variable.usual = input.property();
        }
        if let Some(shown) = one.get("shown").and_then(Value::as_bool) {
            variable.shown = shown && usual_of(variable.kind).is_some();
        }
        if let Some(new) = text(one, "rename") {
            graph.rename(name, new, false);
        }
    }
    Ok(())
}

fn change_functions(graph: &mut Graph, arguments: &Value) -> Result<(), String> {
    for one in list(arguments, "functions")? {
        let name = need(one, "name")?;
        if is_removed(one) {
            graph.functions.retain(|old| old.name != name);
            continue;
        }
        if graph.function(name).is_none() {
            graph.functions.push(Function {
                name: name.into(),
                ..Function::default()
            });
        }
        let mut all = graph.functions.iter_mut();
        let function = all.find(|old| old.name == name).expect("it was just added");
        if one.get("takes").is_some() {
            function.takes.clear();
            for take in list(one, "takes")? {
                let kind = take.get("kind").map_or(Ok(Kind::Any), kind_of)?;
                function.takes.push((need(take, "name")?.into(), kind));
            }
        }
        match one.get("gives") {
            None => {}
            Some(Value::Null) => function.gives = None,
            Some(kind) => function.gives = Some(kind_of(kind)?),
        }
        if let Some(new) = text(one, "rename") {
            graph.rename(name, new, true);
        }
    }
    Ok(())
}

/// Adds the nodes that are new, and changes what the others are about. Returns
/// the names of the new ones, and which nodes were given a place.
fn make_nodes(
    graph: &mut Graph,
    catalogue: &Catalogue,
    nodes: &Map<String, Value>,
) -> Result<(NewNames, BTreeSet<NodeId>), String> {
    let mut names = NewNames::new();
    let mut placed = BTreeSet::new();
    for (key, change) in nodes {
        let old = key.parse().ok();
        let old = old.filter(|id| graph.nodes.contains_key(id));
        let id = match old {
            Some(id) => id,
            None => {
                let kind = text(change, "kind").ok_or_else(|| {
                    format!("There is no node {key}. A new one needs its `kind`.")
                })?;
                let id = key.parse().unwrap_or_else(|_| graph.free_id());
                let node = Node {
                    kind: kind.into(),
                    ..Node::default()
                };
                graph.nodes.insert(id, node);
                names.insert(key.clone(), id);
                id
            }
        };
        let node = graph.nodes.get_mut(&id).expect("it is there");
        if let Some(kind) = text(change, "kind") {
            node.kind = kind.into();
        }
        if let Some(of) = text(change, "of") {
            node.of = of.into();
        }
        if let Some(Value::Array(at)) = change.get("at") {
            let part = |index: usize| at.get(index).and_then(Value::as_f64);
            node.at = (
                part(0).unwrap_or_default() as f32,
                part(1).unwrap_or_default() as f32,
            );
            placed.insert(id);
        }
        let node = node.clone();
        catalogue
            .define(graph, &node)
            .map_err(|problem| format!("Node {key}: {problem}. nodes_catalog lists all kinds."))?;
    }
    Ok((names, placed))
}

/// Fills in the sockets of a node, and says what comes after it.
fn connect(
    graph: &mut Graph,
    names: &NewNames,
    known: &Known,
    key: &str,
    change: &Value,
) -> Result<(), String> {
    let id = id_of(graph, names, &Value::String(key.into()))?;
    let definition = &known[&id];
    let wrong = |what: &str, name: &str, all: Vec<&str>| {
        let all = match all.is_empty() {
            true => "none".to_string(),
            false => all.join(", "),
        };
        let kind = &definition.kind;
        format!("Node {key} (`{kind}`) has no {what} `{name}`. It has: {all}.")
    };
    if let Some(Value::Object(with)) = change.get("with") {
        for (name, value) in with {
            let mut sockets = definition.inputs.iter();
            let socket = sockets.find(|one| one.name == *name || one.label == *name);
            let socket = socket.ok_or_else(|| {
                let all = definition.inputs.iter().map(|one| &*one.name);
                wrong("socket", name, all.collect())
            })?;
            let input = match value {
                Value::Null => None,
                value => {
                    let input = input_of(graph, names, known, value);
                    Some(input.map_err(|problem| format!("Node {key}, {name}: {problem}"))?)
                }
            };
            let node = graph.nodes.get_mut(&id).expect("it is there");
            match input {
                Some(input) => node.inputs.insert(socket.name.clone(), input),
                None => node.inputs.remove(&socket.name),
            };
        }
    }
    let ways = match change.get("next") {
        None => return Ok(()),
        Some(Value::Object(ways)) => ways.clone(),
        Some(value) => {
            let way = definition.flows.first().ok_or_else(|| {
                let kind = &definition.kind;
                format!("Nothing can come after node {key} (`{kind}`).")
            })?;
            Map::from_iter([(way.clone(), value.clone())])
        }
    };
    for (way, to) in ways {
        let flow = definition.flows.iter().find(|flow| **flow == way);
        let flow = flow.ok_or_else(|| {
            let all = definition.flows.iter().map(|way| &**way);
            wrong("way on", &way, all.collect())
        })?;
        let to = match to {
            Value::Null => None,
            to => {
                let to = id_of(graph, names, &to);
                Some(to.map_err(|problem| format!("Node {key}, {way}: {problem}"))?)
            }
        };
        let refused = to.and_then(|to| known.get(&to));
        if let Some(refused) = refused.filter(|known| !known.acts) {
            return Err(format!(
                "Node {key}, {way}: `{}` gives a value or begins on its own, so nothing leads to \
                 it. A value goes into `with`.",
                refused.kind
            ));
        }
        let node = graph.nodes.get_mut(&id).expect("it is there");
        match to {
            Some(to) => node.then.insert(flow.clone(), to),
            None => node.then.remove(flow),
        };
    }
    Ok(())
}

/// Gives places to nodes that got none.
fn place(
    graph: &mut Graph,
    catalogue: &Catalogue,
    names: &NewNames,
    placed: &BTreeSet<NodeId>,
    wants_order: Option<bool>,
) {
    let is_new = names.len() == graph.nodes.len() && placed.is_empty();
    if wants_order.unwrap_or(is_new) {
        return tidy_graph(graph, catalogue, None);
    }
    let new = names.values().copied();
    let loose: BTreeSet<NodeId> = new.filter(|id| !placed.contains(id)).collect();
    if loose.is_empty() {
        return;
    }
    // Below everything else.
    let others = graph.nodes.iter().filter(|(id, _)| !loose.contains(id));
    let corner = others.fold((f32::MAX, 0.0f32), |(left, low), (_, node)| {
        (left.min(node.at.0), low.max(node.at.1 + 260.0))
    });
    let corner = if corner.0 == f32::MAX {
        (0.0, 0.0)
    } else {
        corner
    };
    for id in &loose {
        if let Some(node) = graph.nodes.get_mut(id) {
            node.at = corner;
        }
    }
    tidy_graph(graph, catalogue, Some(&loose));
}

fn change_frames(
    graph: &mut Graph,
    catalogue: &Catalogue,
    names: &NewNames,
    arguments: &Value,
) -> Result<(), String> {
    for one in list(arguments, "frames")? {
        let title = need(one, "text")?;
        graph.frames.retain(|frame| frame.text != title);
        if is_removed(one) {
            continue;
        }
        let ids = list(one, "nodes")?.iter();
        let ids: Result<BTreeSet<NodeId>, String> =
            ids.map(|key| id_of(graph, names, key)).collect();
        let ids = ids?;
        if ids.is_empty() {
            return Err(format!(
                "The frame {title:?} needs `nodes` to stand around."
            ));
        }
        let color = one.get("color").and_then(Value::as_u64).unwrap_or(1);
        graph.frames.push(Frame {
            text: title.into(),
            at: (0.0, 0.0),
            size: (0.0, 0.0),
            color: color.min(6) as u8,
        });
        frame_around(graph, catalogue, graph.frames.len() - 1, &ids);
    }
    Ok(())
}

/// Does everything that was asked for. Returns the names of the new nodes.
fn apply(graph: &mut Graph, catalogue: &Catalogue, arguments: &Value) -> Result<NewNames, String> {
    change_variables(graph, arguments)?;
    change_functions(graph, arguments)?;
    let removed = list(arguments, "remove")?.iter();
    let removed: Result<Vec<NodeId>, String> = removed
        .map(|key| id_of(graph, &NewNames::new(), key))
        .collect();
    graph.remove(&removed?);
    let nodes = match arguments.get("nodes") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(nodes)) => nodes.clone(),
        Some(_) => {
            return Err(
                "`nodes` has to be an object: names or numbers of nodes, and what they are.".into(),
            )
        }
    };
    // First all of them, so that they can be connected in any order.
    let (names, placed) = make_nodes(graph, catalogue, &nodes)?;
    let known = definitions(graph, catalogue);
    for (key, change) in &nodes {
        connect(graph, &names, &known, key, change)?;
    }
    let wants_order = arguments.get("tidy").and_then(Value::as_bool);
    place(graph, catalogue, &names, &placed, wants_order);
    change_frames(graph, catalogue, &names, arguments)?;
    Ok(names)
}

/// The file with this name, made if there is none yet. Also tells whether it is
/// new.
fn file_or_new(workspace: &mut Workspace, wanted: &str) -> Result<(String, bool), String> {
    if let Ok(file) = file_of(workspace, wanted) {
        return Ok((file, false));
    }
    let name = wanted.trim_end_matches(NODES_END);
    let name = name.trim_start_matches("scripts/");
    let file = workspace.free_name("scripts", name, NODES_END);
    workspace.project.write(&file, Graph::default().write())?;
    workspace.refresh();
    Ok((file, true))
}

const NOT_ADDED: &str = "It belongs to no object yet: add it with object_change and `scripts`.";

/// Makes a script out of Markdown, or gives it other nodes.
pub fn from_markdown(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let Some(markdown) = text(arguments, "markdown") else {
        return done(format!("{HOW_TO}\n# Example\n\n{EXAMPLE}"));
    };
    let catalogue = workspace.node_catalogue();
    let made = read_markdown(markdown, &catalogue).map_err(|problems| {
        let mut words = String::from("Nothing was made. These lines have to be corrected:\n");
        for one in problems {
            let _ = writeln!(words, "line {}: {}", one.line, one.text);
        }
        words + "Without `markdown` this tool answers with how it is written."
    })?;
    let wanted = text(arguments, "script").or(made.name.as_deref());
    let wanted = wanted.ok_or("Say what the `script` is called, or begin with `# Name`.")?;
    let (file, is_new) = file_or_new(workspace, &wanted.to_lowercase())?;
    let (nodes, wires) = (made.graph.nodes.len(), made.graph.wires().len());
    let wrong = mistakes(&made.graph, &catalogue);
    workspace.change_nodes(&file, |graph| {
        *graph = made.graph;
        Ok(())
    })?;
    workspace.open_nodes(&file);
    let mut answer = format!(
        "{} {file}: {}, {}.\n",
        if is_new { "Made" } else { "Changed" },
        counted(nodes, "node"),
        counted(wires, "wire")
    );
    for one in &wrong {
        let kind = if one.is_serious { "MISTAKE" } else { "hint" };
        let line = made.lines.get(&one.node).copied().unwrap_or_default();
        let _ = writeln!(answer, "{kind} in line {line}: {}", one.text);
    }
    if wrong.is_empty() {
        answer += "No mistakes.\n";
    }
    if is_new {
        answer += NOT_ADDED;
    }
    done(answer)
}

pub fn change(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let wanted = need(arguments, "script")?;
    let catalogue = workspace.node_catalogue();
    let may_create = arguments.get("create") == Some(&Value::Bool(true));
    let mut is_new = false;
    let file = match file_of(workspace, wanted) {
        Ok(file) => file,
        Err(_) if may_create => {
            // Nothing is left behind if the change does not work.
            apply(&mut Graph::default(), &catalogue, arguments)
                .map_err(|problem| format!("Nothing was made. {problem}"))?;
            is_new = true;
            file_or_new(workspace, wanted)?.0
        }
        Err(problem) => return Err(problem),
    };
    let names = workspace
        .change_nodes(&file, |graph| apply(graph, &catalogue, arguments))
        .map_err(|problem| format!("Nothing was changed. {problem}"))?;
    workspace.open_nodes(&file);
    let graph = read(workspace, &file)?;
    let mut answer = format!(
        "{} {file}: {}, {}.\n",
        if is_new { "Made" } else { "Changed" },
        counted(graph.nodes.len(), "node"),
        counted(graph.wires().len(), "wire")
    );
    let named = names.iter();
    let named = named.filter(|(name, _)| name.parse::<NodeId>().is_err());
    let named: Vec<String> = named.map(|(name, id)| format!("{name} = {id}")).collect();
    if !named.is_empty() {
        let named = named.join(", ");
        let _ = writeln!(answer, "The new nodes have these numbers: {named}.");
    }
    let problems = problems(&graph, &catalogue);
    match problems.is_empty() {
        true => answer += "No mistakes.",
        false => answer += &problems,
    }
    if is_new {
        answer.push('\n');
        answer += NOT_ADDED;
    }
    done(answer)
}
