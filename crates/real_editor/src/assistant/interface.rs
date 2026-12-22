//! Tools for the layout of the game's interface. A part is placed with a
//! `UiElement`, whose lengths are in units of which the shorter side of the
//! screen has 720. The tools speak in pixels of a screen instead, and say
//! where each part ends up on it, which the component alone does not tell.

use std::collections::HashMap;
use std::fmt::Write;

use real_engine::prelude::*;
use real_ui::{Anchor, Area, UNITS};
use serde_json::Value;

use super::ron_text::fields;
use super::tools::{done, find, label, short, text, Answer, Context};
use crate::document::{Id, Node};
use crate::workspace::Workspace;

/// The screen that places are worked out for if none is given. Its shorter
/// side has as many pixels as units, so a pixel is a unit.
const SCREEN: (u32, u32) = (1280, 720);
/// How much of a text is shown in a list.
const TEXT_SHOWN: usize = 40;

const ANCHORS: [(&str, Anchor); 9] = [
    ("TopLeft", Anchor::TopLeft),
    ("Top", Anchor::Top),
    ("TopRight", Anchor::TopRight),
    ("Left", Anchor::Left),
    ("Center", Anchor::Center),
    ("Right", Anchor::Right),
    ("BottomLeft", Anchor::BottomLeft),
    ("Bottom", Anchor::Bottom),
    ("BottomRight", Anchor::BottomRight),
];

fn anchor_name(anchor: Anchor) -> &'static str {
    let found = ANCHORS.iter().find(|(_, known)| *known == anchor);
    found.map_or("Center", |(name, _)| name)
}

/// Two numbers of an argument, such as a position.
fn pair(arguments: &Value, name: &str) -> Result<Option<Vec2>, String> {
    let Some(value) = arguments.get(name).filter(|value| !value.is_null()) else {
        return Ok(None);
    };
    let numbers: Option<Vec<f32>> = value.as_array().and_then(|list| {
        let numbers = list.iter().map(|n| n.as_f64().map(|n| n as f32));
        numbers.collect()
    });
    match numbers.as_deref() {
        Some([x, y]) => Ok(Some(Vec2::new(*x, *y))),
        _ => Err(format!("`{name}` must be two numbers: [x, y].")),
    }
}

fn screen_of(arguments: &Value) -> Result<(u32, u32), String> {
    let Some(size) = pair(arguments, "screen")? else {
        return Ok(SCREEN);
    };
    if size.min_element() < 16.0 || size.max_element() > 16384.0 {
        return Err(
            "`screen` must be a width and a height in pixels, such as [1920, 1080].".into(),
        );
    }
    Ok((size.x.round() as u32, size.y.round() as u32))
}

/// Pixels per unit.
fn scale_of(screen: (u32, u32)) -> f32 {
    screen.0.min(screen.1) as f32 / UNITS
}

fn pair_text(pair: Vec2) -> String {
    format!("({}, {})", short(pair.x), short(pair.y))
}

/// What a part is: a text with its words, a button, a panel and so on.
fn kinds(node: &Node) -> String {
    let mut kinds = Vec::new();
    let has = |name: &str| node.components.contains_key(name);
    if has("UiButton") {
        kinds.push("Button".to_string());
    }
    if let Some(words) = node.components.get("UiText") {
        let all = fields(words.get_ron()).unwrap_or_default();
        let written = all.iter().find(|(name, _)| name == "text");
        let mut shown: String = written.map_or("", |(_, text)| text).into();
        if shown.chars().count() > TEXT_SHOWN {
            shown = shown.chars().take(TEXT_SHOWN).collect::<String>() + "…\"";
        }
        kinds.push(format!("Text {shown}"));
    }
    if has("UiIcon") {
        kinds.push("Icon".into());
    }
    if has("UiBar") {
        kinds.push("Bar".into());
    }
    if has("UiList") {
        kinds.push("List".into());
    }
    if has("UiPanel") && kinds.is_empty() {
        kinds.push("Panel".into());
    }
    kinds.join(", ")
}

/// How much of an area is on the screen.
fn outside(area: &Area, screen: (u32, u32)) -> Option<&'static str> {
    let (low, high) = (area.min, area.min + area.size);
    let size = Vec2::new(screen.0 as f32, screen.1 as f32);
    if high.cmple(Vec2::ZERO).any() || low.cmpge(size).any() {
        Some("outside the screen")
    } else if low.cmplt(Vec2::splat(-0.5)).any() || high.cmpgt(size + 0.5).any() {
        Some("partly outside the screen")
    } else {
        None
    }
}

/// One part with how it is placed and where that puts it.
fn row(workspace: &Workspace, id: Id, areas: &HashMap<Id, Area>, screen: (u32, u32)) -> String {
    let mut line = label(workspace, id);
    let Some(node) = workspace.document.get(id) else {
        return line;
    };
    let kinds = kinds(node);
    if !kinds.is_empty() {
        let _ = write!(line, "  {kinds}");
    }
    let Some(element) = workspace.element(id) else {
        return line + "  its UiElement is damaged";
    };
    let scale = scale_of(screen);
    // A list places what is inside it, and only a position moves it away.
    if !workspace.is_listed(id) {
        let _ = write!(
            line,
            "  anchor {}, position {}",
            anchor_name(element.anchor),
            pair_text(element.position * scale)
        );
    } else if element.position != Vec2::ZERO {
        let _ = write!(
            line,
            "  in its list, moved by {}",
            pair_text(element.position * scale)
        );
    } else {
        line += "  in its list";
    }
    if element.size != Vec2::ZERO {
        let _ = write!(line, ", size {}", pair_text(element.size * scale));
    }
    if element.fill != Vec2::ZERO {
        let _ = write!(line, ", fill {}", pair_text(element.fill));
    }
    if element.padding != Vec2::ZERO {
        let _ = write!(line, ", padding {}", pair_text(element.padding * scale));
    }
    if element.order != 0 {
        let _ = write!(line, ", order {}", element.order);
    }
    if element.opacity != 1.0 {
        let _ = write!(line, ", opacity {}", short(element.opacity));
    }
    if element.follow {
        line += ", follows its object in the world";
    }
    match areas.get(&id) {
        Some(area) => {
            let _ = write!(
                line,
                "  ->  on screen at {}, {} x {}",
                pair_text(area.min),
                short(area.size.x),
                short(area.size.y)
            );
            if let Some(problem) = outside(area, screen) {
                let _ = write!(line, ", {problem}");
            }
        }
        None if !element.visible => line += "  ->  hidden",
        None if element.follow => line += "  ->  not on screen now",
        None => line += "  ->  not shown, it is inside a hidden part",
    }
    line
}

fn about_screen(screen: (u32, u32)) -> String {
    let scale = scale_of(screen);
    let mut text = format!("a screen of {} x {} pixels", screen.0, screen.1);
    if (scale - 1.0).abs() > 1e-3 {
        let _ = write!(
            text,
            " (a unit of UiElement is {} pixels there)",
            short(scale)
        );
    }
    text
}

pub(super) fn get(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let screen = screen_of(arguments)?;
    let top = match arguments.get("under").filter(|value| !value.is_null()) {
        Some(value) => Some(find(workspace, value)?),
        None => None,
    };
    let areas = workspace.areas_on(screen);
    let document = &workspace.document;
    let tree = document.tree();
    let mut open: Vec<(Id, usize)> = match top {
        Some(id) => vec![(id, 0)],
        None => tree
            .get(&None)
            .into_iter()
            .flatten()
            .rev()
            .map(|&id| (id, 0))
            .collect(),
    };
    let mut lines = Vec::new();
    while let Some((id, depth)) = open.pop() {
        let shown = workspace.is_interface(id);
        // Parts can be inside objects of the world, such as a name above a
        // character. Those objects are not listed.
        let below = depth + usize::from(shown);
        let children = tree.get(&Some(id)).into_iter().flatten();
        open.extend(children.rev().map(|&child| (child, below)));
        if shown {
            let line = row(workspace, id, &areas, screen);
            lines.push(format!("{}{line}", "  ".repeat(depth)));
        }
    }
    if lines.is_empty() {
        return done(
            "There is no interface here yet. objects_create makes its parts: Text, Button, \
             Panel, Bar, Slider and List.",
        );
    }
    let now = if workspace.play.is_some() {
        "in the running game"
    } else {
        "of the scene"
    };
    let mut text = format!(
        "The interface {now} on {}. Positions and sizes are in pixels. A part without a \
         size is as large as its content, and so is a side with size 0. `on screen` is the \
         left top corner, then width x height.\n",
        about_screen(screen)
    );
    text += &lines.join("\n");
    done(text)
}

fn change(
    workspace: &mut Workspace,
    id: Id,
    arguments: &Value,
    screen: (u32, u32),
) -> Result<(), String> {
    if !workspace.is_interface(id) {
        return Err(format!(
            "{} is not a part of the interface. An object of the world is placed with \
             object_change.",
            label(workspace, id)
        ));
    }
    let mut element = workspace.element(id).ok_or("its UiElement is damaged")?;
    let scale = scale_of(screen);
    if let Some(wanted) = text(arguments, "anchor") {
        let found = ANCHORS
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(wanted));
        element.anchor = found.map(|(_, anchor)| *anchor).ok_or_else(|| {
            let names: Vec<&str> = ANCHORS.iter().map(|(name, _)| *name).collect();
            format!(
                "`{wanted}` is not an anchor. It is one of: {}.",
                names.join(", ")
            )
        })?;
    }
    let position = pair(arguments, "position")?;
    let at = pair(arguments, "at")?;
    if position.is_some() && at.is_some() {
        return Err("Give `position` or `at`, not both.".into());
    }
    if let Some(position) = position {
        element.position = position / scale;
    }
    if let Some(size) = pair(arguments, "size")? {
        if size.min_element() < 0.0 {
            return Err("`size` cannot be negative. 0 is as large as the content.".into());
        }
        element.size = size / scale;
    }
    if let Some(fill) = pair(arguments, "fill")? {
        element.fill = fill;
    }
    if let Some(padding) = pair(arguments, "padding")? {
        element.padding = padding / scale;
    }
    if let Some(visible) = arguments.get("visible").and_then(Value::as_bool) {
        element.visible = visible;
    }
    if let Some(opacity) = arguments.get("opacity").and_then(Value::as_f64) {
        element.opacity = (opacity as f32).clamp(0.0, 1.0);
    }
    if let Some(order) = arguments.get("order").and_then(Value::as_i64) {
        element.order = order as i32;
    }
    workspace.set_element(id, &element);
    if let Some(at) = at {
        // Everything else is set first, because the anchor and the size
        // decide where a position leads.
        let areas = workspace.areas_on(screen);
        let area = areas.get(&id).ok_or(
            "it is not shown, so `at` cannot be worked out. Make it and what it is inside of \
             visible first, or give `position`.",
        )?;
        element.position += (at - area.min) / scale;
        workspace.set_element(id, &element);
    }
    Ok(())
}

pub(super) fn set(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let screen = screen_of(arguments)?;
    let id = find(workspace, arguments.get("object").unwrap_or(&Value::Null))?;
    let before = workspace.document.clone();
    if let Err(problem) = change(workspace, id, arguments, screen) {
        workspace.document = before;
        return Err(format!("Nothing was changed. {problem}"));
    }
    workspace.select(id, false);
    if workspace.play.is_none() {
        workspace.show = Some(crate::workspace::Tab::Game);
    }
    let areas = workspace.areas_on(screen);
    let mut text = format!(
        "On {}:\n{}",
        about_screen(screen),
        row(workspace, id, &areas, screen)
    );
    if workspace.is_listed(id) {
        text += "\nA list decides where it is. Its position only moves it from there; its \
                 place in the list is its `order`.";
    }
    done(text)
}
