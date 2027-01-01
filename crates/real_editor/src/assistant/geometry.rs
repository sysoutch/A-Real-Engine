//! Tools for models made of geometry nodes.

use std::fmt::Write;

use real_geometry::{
    from_markdown as read_markdown, instructions, mistakes, to_markdown, Cache, Graph, Mistake,
    Settings, Shape, GEOMETRY_END,
};
use real_runtime::AssetKind;
use serde_json::Value;

use super::tools::{counted, done, text, Answer, Context};
use crate::workspace::{file_label, Workspace};

const FOLDER: &str = "models";

fn files(workspace: &Workspace) -> Vec<String> {
    let all = workspace.assets.iter();
    all.filter(|(kind, _)| *kind == AssetKind::Geometry)
        .map(|(_, name)| name.clone())
        .collect()
}

/// The file that is meant. Its folder and its ending can be left out.
fn file_of(workspace: &Workspace, name: &str) -> Option<String> {
    let mut files = files(workspace).into_iter();
    files.find(|file| file == name || file_label(file) == name)
}

fn read(workspace: &Workspace, file: &str) -> Result<Graph, String> {
    let text = std::fs::read_to_string(workspace.project.path(file));
    Graph::read(&text.map_err(|error| error.to_string())?)
}

/// The mistakes as lines, with the kind of the node that each is about.
fn listed(graph: &Graph, found: &[Mistake]) -> String {
    let mut words = String::new();
    for one in found {
        let kind = if one.is_serious { "MISTAKE" } else { "hint" };
        let node = graph.nodes.get(&one.node);
        let node = node.map_or(String::new(), |node| format!(" in `{}`", node.kind));
        let _ = writeln!(words, "{kind}{node}: {}", one.text);
    }
    words
}

/// How large the model is, so that one can tell whether it is as meant.
fn size_of(shape: &Shape) -> String {
    let (low, high) = shape.bounds();
    let size = high - low;
    format!(
        "{}, {:.2} x {:.2} x {:.2} m, from {:.2} to {:.2} m high",
        counted(shape.triangle_count(), "triangle"),
        size.x,
        size.y,
        size.z,
        low.y,
        high.y
    )
}

fn build(graph: &Graph) -> Result<String, String> {
    let built = Cache::default().build(graph, &Settings::new());
    match built {
        Ok(shape) if shape.triangle_count() == 0 => Ok("The model is empty.\n".into()),
        Ok(shape) => Ok(format!("The model has {}.\n", size_of(&shape))),
        Err(found) => Err(listed(graph, &found)),
    }
}

/// Shows a graph as Markdown, or lists all of them.
pub fn get(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let files = files(workspace);
    let Some(wanted) = text(arguments, "file") else {
        return done(match files.is_empty() {
            true => "The project has no geometry nodes yet.".into(),
            false => files.join("\n"),
        });
    };
    let file = file_of(workspace, wanted).ok_or_else(|| match files.is_empty() {
        true => "The project has no geometry nodes yet.".to_string(),
        false => format!("There is no {wanted}. There are: {}.", files.join(", ")),
    })?;
    let graph = read(workspace, &file)?;
    let mut answer = to_markdown(&graph, &file_label(&file)).map_err(|circle| {
        let circle = circle.iter().filter_map(|id| graph.nodes.get(id));
        let circle: Vec<&str> = circle.map(|node| node.kind.as_str()).collect();
        format!("These nodes need each other: {}.", circle.join(", "))
    })?;
    answer += "\n";
    answer += &listed(&graph, &mistakes(&graph));
    answer += &build(&graph).unwrap_or_else(|problems| problems);
    done(answer)
}

/// Makes a graph out of Markdown, or gives it other nodes.
pub fn from_markdown(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let Some(markdown) = text(arguments, "markdown") else {
        return done(instructions(text(arguments, "wish").unwrap_or_default()));
    };
    let made = read_markdown(markdown).map_err(|problems| {
        let mut words = String::from("Nothing was made. These lines have to be corrected:\n");
        for one in problems {
            let _ = writeln!(words, "line {}: {}", one.line, one.text);
        }
        words + "Without `markdown` this tool answers with how it is written."
    })?;
    let found = mistakes(&made.graph);
    // Undo does not reach files, so a model that works is never lost to one
    // that does not.
    if found.iter().any(|one| one.is_serious) {
        let found = listed(&made.graph, &found);
        return Err(format!("Nothing was made.\n{found}"));
    }
    let size = build(&made.graph).map_err(|found| format!("Nothing was made.\n{found}"))?;

    let wanted = text(arguments, "file");
    let old = wanted.and_then(|name| file_of(workspace, name));
    let is_new = old.is_none();
    let file = match old {
        Some(file) => file,
        None => {
            let name = wanted
                .map(str::to_string)
                .or(made.name.map(|name| name.to_lowercase()));
            let name = name.ok_or("Say what the `file` is called, or begin with `# Name`.")?;
            let name = name.trim_end_matches(GEOMETRY_END);
            let name = name.trim_start_matches("models/").trim();
            if name.is_empty() || name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) {
                return Err(format!("A file cannot be called {name:?}."));
            }
            workspace.free_name(FOLDER, name, GEOMETRY_END)
        }
    };
    // With places, so that the graph can be read in the tab Nodes too.
    let graph = crate::nodes::tidy_model(made.graph.clone());
    if is_new {
        workspace.project.write(&file, graph.write())?;
        workspace.refresh();
    } else {
        workspace.change_model(&file, graph)?;
    }
    let verb = if is_new { "Made" } else { "Changed" };
    let mut answer = format!("{verb} {file}.\n{size}{}", listed(&made.graph, &found));
    if is_new {
        let _ = write!(
            answer,
            "It is not in the scene yet: give an object the component GeometryNodes as `(file: {file:?})`."
        );
    }
    done(answer)
}
