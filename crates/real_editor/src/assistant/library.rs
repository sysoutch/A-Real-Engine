//! Tools for the asset library: looking for things in it and adding them.

use std::fmt::Write;

use serde_json::Value;

use super::tools::{text, vector, Answer, Context};
use super::Outcome;
use crate::editor::Editor;
use crate::library::{Added, Entry, Place, Shelf};
use crate::workspace::{Tab, Workspace};

/// More are only counted: whoever searches should use better words.
const MOST: usize = 40;

fn workspace_of(editor: &mut Editor) -> Result<&mut Workspace, String> {
    editor
        .workspace
        .as_mut()
        .ok_or("The project was closed".into())
}

/// Something to say as soon as the list of the library is here.
fn with_list(
    context: &mut Context,
    then: impl Fn(&mut Workspace) -> Result<String, String> + 'static,
) -> Answer {
    context.workspace()?.library.open();
    Ok(Outcome::When(Box::new(move |editor| {
        let workspace = match workspace_of(editor) {
            Ok(workspace) => workspace,
            Err(problem) => return Some(Err(problem)),
        };
        if workspace.library.is_looking() {
            return None;
        }
        if workspace.library.index.is_none() {
            let problem = workspace.library.problem().unwrap_or("It is not there");
            return Some(Err(format!("The library cannot be reached. {problem}")));
        }
        Some(then(workspace))
    })))
}

fn row(workspace: &Workspace, entry: &Entry) -> String {
    let card = &entry.card;
    let mut row = format!("- `{}` {}: {}", entry.id, card.name, card.about);
    if workspace.has_entry(entry) {
        write!(row, " In the project: `{}`.", entry.main()).ok();
    }
    row
}

pub fn search(context: &mut Context, arguments: &Value) -> Answer {
    let words = arguments.get("text").and_then(Value::as_str).unwrap_or("");
    let words = words.to_string();
    let shelf = match arguments.get("kind").and_then(Value::as_str) {
        None => Shelf::Everything,
        Some(name) => Shelf::from_name(name).ok_or_else(|| {
            let known: Vec<&str> = Shelf::all().map(Shelf::name).collect();
            format!("There is no kind `{name}`, only {}.", known.join(", "))
        })?,
    };
    with_list(context, move |workspace| {
        workspace.show = Some(Tab::Library);
        workspace.library.shown.shelf = shelf;
        workspace.library.shown.search = words.clone();
        workspace.library.shown.picked = None;
        let index = workspace.library.index.as_ref();
        let found = index.map_or(Vec::new(), |index| index.search(&words, shelf));
        if found.is_empty() {
            return Ok(
                "The library has nothing that fits. Try one word, or none for all of a kind."
                    .into(),
            );
        }
        let mut answer = String::new();
        for entry in found.iter().take(MOST) {
            writeln!(answer, "{}", row(workspace, entry)).ok();
        }
        if found.len() > MOST {
            let more = found.len() - MOST;
            writeln!(answer, "And {more} more. Say a kind or other words.").ok();
        }
        answer.push_str("Add one with library_add and its name in front.");
        Ok(answer)
    })
}

/// What was added, and how it is used.
fn told(workspace: &Workspace, added: &Added) -> String {
    let mut answer = match added.files.is_empty() {
        true => format!("{} was in the project already.", added.name),
        false => format!("Added {}: {}.", added.name, added.files.join(", ")),
    };
    match added.object {
        Some(id) => {
            let label = super::tools::label(workspace, id);
            write!(answer, " It stands in the scene as {label}.").ok();
        }
        None => {
            write!(answer, " Use it by its name, `{}`.", added.main).ok();
        }
    }
    let scripts = added.files.iter().filter(|file| file.ends_with(".lua"));
    let scripts: Vec<&str> = scripts.map(String::as_str).collect();
    if !scripts.is_empty() {
        let scripts = scripts.join(", ");
        write!(answer, " What can be set stands at the top of {scripts}.").ok();
    }
    answer
}

pub fn add(context: &mut Context, arguments: &Value) -> Answer {
    let id = text(arguments, "entry");
    let id = id.ok_or("Say which `entry`, by its name from library_search.")?;
    let id = id.to_string();
    let at = vector(arguments, "position")?;
    let only_files = arguments.get("place").and_then(Value::as_bool) == Some(false);
    let place = match at {
        _ if only_files => Place::Project,
        Some(at) => Place::At(at, None),
        None => Place::Scene,
    };
    let workspace = context.workspace()?;
    if workspace.play.is_some() {
        return Err("Stop the game first with game_stop.".into());
    }
    workspace.library.open();
    let mut asked = false;
    Ok(Outcome::When(Box::new(move |editor| {
        let workspace = match workspace_of(editor) {
            Ok(workspace) => workspace,
            Err(problem) => return Some(Err(problem)),
        };
        if workspace.library.is_looking() {
            return None;
        }
        if !asked {
            // Another one may still be on its way.
            if workspace.library.progress().is_some() {
                return None;
            }
            asked = true;
            if let Err(problem) = workspace.add_entry(&id, place) {
                return Some(Err(format!("{problem}. library_search tells the names.")));
            }
        }
        let added = workspace.library.added.clone()?;
        Some(added.map(|added| told(workspace, &added)))
    })))
}
