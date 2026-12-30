//! Looking at the scene, playing the game, the console and taking steps back.

use super::{
    counted, dialog_name, done, find, need, number, place_text, short, text, vector, whole, Answer,
    Context,
};
use crate::alone::Room;
use crate::assistant::{sight, speed};
use crate::assistant::{Outcome, View};
use crate::console;
use crate::workspace::{Action, Tab};
use real_engine::input::{Input, MouseButton};
use real_engine::prelude::*;
use real_ui::{UiState, UiText};
use serde_json::Value;
use std::fmt::Write;
use std::time::{Duration, Instant};

pub(super) fn view_look(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let (_, yaw, pitch, distance) = workspace.camera.view();
    let target = vector(arguments, "target")?.unwrap_or_else(|| workspace.camera.focus());
    let yaw = number(arguments, "yaw").map_or(yaw, f32::to_radians);
    let pitch =
        number(arguments, "pitch").map_or(pitch, |pitch| pitch.clamp(-89.0, 89.0).to_radians());
    workspace.camera.turn_to(yaw, pitch);
    let wanted = number(arguments, "distance");
    let mut looked_at = None;
    match arguments.get("object").filter(|value| !value.is_null()) {
        Some(value) => {
            let id = find(workspace, value)?;
            looked_at = Some(id);
            workspace.selection = vec![id];
            workspace.material = None;
            workspace.run(Action::Focus);
            if let Some(distance) = wanted {
                let focus = workspace.camera.focus();
                workspace.camera.look_at(focus, distance / 3.0);
            }
        }
        None => workspace
            .camera
            .look_at(target, wanted.unwrap_or(distance) / 3.0),
    }
    if workspace.play.is_none() {
        workspace.show = Some(Tab::Scene);
    }
    let (position, yaw, pitch, distance) = workspace.camera.view();
    let mut text = format!(
        "The scene view looks at {} from {}, {} m away, yaw {} and pitch {} degrees.",
        place_text(workspace.camera.focus()),
        place_text(position),
        short(distance),
        short(yaw.to_degrees()),
        short(pitch.to_degrees()),
    );
    if let Some(blocked) = sight::check(workspace, looked_at) {
        let _ = write!(text, "\n{blocked}");
    }
    done(text)
}

pub(super) fn view_show(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let tab = match arguments.get("tab").and_then(Value::as_str) {
        Some(name) => {
            let mut all = Tab::ALL.into_iter();
            let found = all.find(|tab| format!("{tab:?}").eq_ignore_ascii_case(name));
            Some(found.ok_or_else(|| format!("There is no tab `{name}`."))?)
        }
        None => None,
    };
    let room = match arguments.get("room").and_then(Value::as_str) {
        Some("panel") => Some(Room::Panel),
        Some("window") => Some(Room::Window),
        Some("screen") => Some(Room::Screen),
        Some(other) => return Err(format!("`{other}` is not one of: panel, window, screen.")),
        None => None,
    };
    if let Some(shown) = arguments.get("interface").and_then(Value::as_bool) {
        workspace.interface_shown = Some(shown);
    }
    workspace.show = tab.or(workspace.show);
    if let Some(room) = room {
        workspace.give_room(room, tab);
    }
    let words = match workspace.alone.room {
        Room::Panel => "All panels show.",
        Room::Window => "It fills the window of the editor. The user leaves that with Shift+F11.",
        Room::Screen => "It covers the whole screen. The user leaves that with F11.",
    };
    done(words.to_string())
}

pub(super) fn view_picture(context: &mut Context, arguments: &Value) -> Answer {
    let view = match need(arguments, "view")? {
        "scene" => View::Scene,
        "game" => View::Game,
        "window" => View::Window,
        other => return Err(format!("`{other}` is not one of: scene, game, window.")),
    };
    if view != View::Window {
        context.workspace()?;
    }
    let size = whole(arguments, "width").zip(whole(arguments, "height"));
    Ok(Outcome::Picture(view, size))
}

pub(super) fn game_start(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    if workspace.play.is_some() {
        return done("The game is running already.");
    }
    if let Some(open) = workspace.prefab() {
        return Err(format!(
            "The prefab {} is being edited. Call prefab_close first, then the scene can be played.",
            open.name
        ));
    }
    if let Some(dialog) = &workspace.dialog {
        return Err(format!(
            "The editor asks the user first: {}.",
            dialog_name(dialog)
        ));
    }
    let company = &mut workspace.company;
    if let Some(players) = whole(arguments, "players") {
        company.players = (players as usize).clamp(1, crate::company::MOST_PLAYERS);
    }
    company.delay = number(arguments, "delay").unwrap_or(company.delay);
    company.jitter = number(arguments, "jitter").unwrap_or(company.jitter);
    company.loss = number(arguments, "loss").unwrap_or(company.loss);
    let wanted = company.players - 1;
    workspace.start();
    if workspace.company.windows() < wanted {
        workspace.stop();
        return Err("The windows of the other players did not open. console_read says why.".into());
    }
    // The user's mouse stays theirs while the assistant plays.
    workspace.game_focus = false;
    done("The game is running. console_read shows problems of scripts, view_picture with view \"game\" shows it, game_input presses keys, game_stop ends it.")
}

pub(super) fn game_stop(context: &mut Context, _: &Value) -> Answer {
    let workspace = context.workspace()?;
    if workspace.play.is_none() {
        return done("The game was not running.");
    }
    workspace.stop();
    context.state.held.clear();
    context.state.mouse = None;
    done("The game is stopped. The scene is as it was before.")
}

pub(super) fn game_status(context: &mut Context, _: &Value) -> Answer {
    let workspace = context.workspace()?;
    let Some(play) = &mut workspace.play else {
        return done("The game is not running. If it just ran, it ended by itself or crashed: see console_read.");
    };
    let world = &mut play.live.app.world;
    let seconds = world.resource::<Time>().elapsed;
    let mut text = format!(
        "The game is {} since {} seconds of its own time.\n",
        if play.paused { "paused" } else { "running" },
        short(seconds as f32)
    );
    // Only what is laid out: hidden parts, and parts inside hidden ones, have
    // no place on the screen.
    let mut texts = world.query::<(Entity, &UiText)>();
    let interface = world.resource::<UiState>();
    let shown: Vec<&str> = texts
        .iter(world)
        .filter(|(entity, _)| interface.area(*entity).is_some())
        .map(|(_, text)| text.text.as_str())
        .filter(|text| !text.trim().is_empty())
        .collect();
    if !shown.is_empty() {
        text += "Texts of its interface:\n";
        for line in shown.iter().take(60) {
            let _ = writeln!(text, "  {}", line.replace('\n', " / "));
        }
    }
    text += &speed::report(workspace);
    done(text)
}

pub(super) fn game_input(context: &mut Context, arguments: &Value) -> Answer {
    let seconds = number(arguments, "seconds")
        .unwrap_or(0.25)
        .clamp(0.02, 10.0);
    let names = arguments.get("keys").and_then(Value::as_array);
    let names = names.ok_or("`keys` must be a list of key names, such as [\"w\", \"space\"].")?;
    let mut keys = Vec::new();
    for name in names {
        keys.push(real_script::key_named(name.as_str().unwrap_or_default())?);
    }
    // Not through `workspace()`, which would borrow the keys held so far too.
    let play = context
        .editor
        .workspace
        .as_mut()
        .and_then(|w| w.play.as_mut());
    let Some(play) = play else {
        return Err("The game is not running. Call game_start first.".into());
    };
    let mut input = play.live.app.world.resource_mut::<Input>();
    let until = Instant::now() + Duration::from_secs_f32(seconds);
    for key in keys {
        input.set_key(key, true);
        context.state.held.push((key, until));
    }
    let names: Vec<&str> = names.iter().filter_map(Value::as_str).collect();
    Ok(Outcome::After(
        Duration::from_secs_f32(seconds + 0.05),
        format!("Held {} for {} seconds.", names.join(" + "), short(seconds)),
    ))
}

pub(super) fn game_click(context: &mut Context, arguments: &Value) -> Answer {
    let seconds = number(arguments, "seconds")
        .unwrap_or(0.1)
        .clamp(0.02, 10.0);
    // Not through `workspace()`, which would borrow what is held so far too.
    let workspace = context.editor.workspace.as_mut();
    let workspace = workspace.ok_or("No project is open.")?;
    let wanted = arguments.get("button").filter(|value| !value.is_null());
    let named = wanted.and_then(|value| find(workspace, value).ok());
    let Some(play) = &mut workspace.play else {
        return Err("The game is not running. Call game_start first.".into());
    };
    let by_name = named.and_then(|id| play.live.entity(id));
    let world = &mut play.live.app.world;
    let mut texts = world.query::<(Entity, &UiText)>();
    let interface = world.resource::<UiState>();
    let (place, what) = match (arguments.get("at"), wanted) {
        (Some(Value::Array(point)), _) => {
            let numbers: Vec<f32> = point
                .iter()
                .filter_map(Value::as_f64)
                .map(|n| n as f32)
                .collect();
            let [x, y] = numbers[..] else {
                return Err("`at` must be two numbers: [x, y].".into());
            };
            (Vec2::new(x, y), "there".to_string())
        }
        (_, Some(value)) => {
            let text = value.as_str().unwrap_or_default();
            let shown: Vec<(Entity, &str)> = texts
                .iter(world)
                .filter(|(entity, _)| interface.area(*entity).is_some())
                .map(|(entity, text)| (entity, text.text.as_str()))
                .collect();
            let by_text = shown
                .iter()
                .find(|(_, shown)| shown.trim().eq_ignore_ascii_case(text.trim()));
            let entity = by_text.map(|(entity, _)| *entity).or(by_name);
            let Some(area) = entity.and_then(|entity| interface.area(entity)) else {
                let texts: Vec<&str> = shown
                    .iter()
                    .map(|(_, text)| *text)
                    .filter(|text| !text.trim().is_empty())
                    .collect();
                return Err(format!(
                    "Nothing on screen is called {value}. The interface shows these texts: {}.",
                    texts.join(", ")
                ));
            };
            (area.center(), value.to_string())
        }
        _ => return Err("Say what to click: `button`, or a point with `at`.".into()),
    };
    let mut input = world.resource_mut::<Input>();
    input.cursor = place;
    input.set_mouse(MouseButton::Left, true);
    context.state.mouse = Some(Instant::now() + Duration::from_secs_f32(seconds));
    Ok(Outcome::After(
        Duration::from_secs_f32(seconds + 0.15),
        format!(
            "Clicked {what} at ({}, {}).",
            short(place.x),
            short(place.y)
        ),
    ))
}

pub(super) fn console_read(_: &mut Context, arguments: &Value) -> Answer {
    let count = whole(arguments, "count").unwrap_or(40).clamp(1, 500) as usize;
    let least = match text(arguments, "level") {
        Some("errors") => log::Level::Error,
        Some("warnings") => log::Level::Warn,
        _ => log::Level::Trace,
    };
    // Everything is read, so that the wanted kind is not pushed out by others.
    let libraries = arguments.get("libraries").and_then(Value::as_bool) == Some(true);
    let all = console::recent_about(usize::MAX, libraries);
    let fitting: Vec<_> = all.iter().filter(|(level, ..)| *level <= least).collect();
    let from = fitting.len().saturating_sub(count);
    let mut text = String::new();
    for (level, message, times, object) in &fitting[from..] {
        let kind = match level {
            log::Level::Error => "error",
            log::Level::Warn => "warning",
            _ => "info",
        };
        let _ = write!(text, "{kind}: {message}");
        if *times > 1 {
            let _ = write!(text, "  ({times} times)");
        }
        if let Some(object) = object {
            let _ = write!(text, "  [{object}]");
        }
        text += "\n";
    }
    if text.is_empty() {
        text = "The console has no such messages.".into();
    }
    if arguments.get("clear").and_then(Value::as_bool) == Some(true) {
        console::clear();
    }
    done(text)
}

pub(super) fn edit_undo(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let steps = whole(arguments, "steps").unwrap_or(1).clamp(1, 100);
    let mut taken = 0;
    while taken < steps && workspace.can_undo() {
        workspace.undo();
        taken += 1;
    }
    done(format!(
        "Took back {}. {} has {} now.",
        counted(taken as usize, "step"),
        workspace.open_name(),
        counted(workspace.document.ids().len(), "object"),
    ))
}

pub(super) fn edit_redo(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let steps = whole(arguments, "steps").unwrap_or(1).clamp(1, 100);
    let mut done_again = 0;
    while done_again < steps && workspace.can_redo() {
        workspace.redo();
        done_again += 1;
    }
    done(format!(
        "Did {} again. {} has {} now.",
        counted(done_again as usize, "step"),
        workspace.open_name(),
        counted(workspace.document.ids().len(), "object"),
    ))
}

pub(super) fn say(context: &mut Context, arguments: &Value) -> Answer {
    let line = need(arguments, "text")?;
    context.workspace()?.say(line);
    done(line)
}
