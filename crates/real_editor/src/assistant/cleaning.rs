//! The tool that cleans up models and objects made from parts.

use std::fmt::Write;

use real_engine::clean::{CleanUp, Report};
use serde_json::Value;

use super::tools::{counted, done, find_all, label, text, Answer, Context};
use crate::clean::{in_short, Target};

pub(super) fn clean_up(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    workspace.refresh();
    let has_objects = arguments.get("objects").is_some();
    let target = match (text(arguments, "model"), has_objects) {
        (Some(name), false) => Target::File(super::prefabs::file(workspace, name)?),
        (None, true) => Target::Objects(find_all(workspace, arguments)?),
        _ => return Err("Give either `model` or `objects`.".into()),
    };
    let flag = |name: &str, usual: bool| match arguments.get(name) {
        None | Some(Value::Null) => Ok(usual),
        Some(value) => value
            .as_bool()
            .ok_or_else(|| format!("`{name}` must be true or false.")),
    };
    let usual = match flag("closed", false)? {
        true => CleanUp::exact(),
        false => CleanUp::light(),
    };
    let weld = match arguments.get("weld") {
        None | Some(Value::Null) => usual.weld,
        Some(value) => {
            let meters = value.as_f64().filter(|meters| (0.0..=1.0).contains(meters));
            meters.ok_or("`weld` must be a distance in meters, from 0 to 1.")? as f32
        }
    };
    let options = CleanUp {
        weld,
        inner: flag("inner", usual.inner)?,
        join: flag("join", usual.join)?,
        plain: flag("plain", usual.plain)?,
        cut: flag("cut", usual.cut)?,
        edges: flag("edges", usual.edges)?,
        turn: flag("turn", usual.turn)?,
        ..usual
    };
    let (only_look, also) = (flag("only_look", false)?, flag("also", true)?);
    let subject = workspace.to_clean(target)?;
    let plan = subject.plan(&workspace.live.app.world, options.join)?;
    let cleaned = plan.clean(&options);

    let mut text = format!("{}: {}.\n", subject.name, in_short(&cleaned.full));
    tell(&mut text, &cleaned.full, &options);
    if let Some(low) = &cleaned.low {
        let _ = writeln!(text, "Its low-poly version: {}.", in_short(low));
    }
    if plan.copies && options.join {
        text += "Most of it are copies of the same mesh, which are drawn together already. As one \
                 mesh they take more memory: better clean up a single copy and use it often.\n";
    }
    if plan.solid > 0 {
        let _ = writeln!(
            text,
            "{} stay without a mesh, as their colliders make them solid.",
            counted(plan.solid, "object")
        );
    }
    for (name, why) in &plan.stays {
        let _ = writeln!(text, "{name} stays an object of its own: {why}.");
    }
    if only_look {
        text += "Nothing was changed.";
        return done(text);
    }
    let written = workspace.use_cleaned(&subject, &plan, &cleaned, also)?;
    let _ = writeln!(text, "The meshes are in {}.", written.meshes);
    match (written.object, &written.prefab) {
        (Some(id), original) => {
            let _ = write!(text, "The clean object is {}.", label(workspace, id));
            if let Some(original) = original {
                let _ = write!(text, " What it was before is in {original}.");
            }
            text += " edit_undo brings the objects back.";
        }
        (None, Some(prefab)) => {
            let _ = write!(
                text,
                "The clean version is {prefab}, now used by {} of this scene. The original file \
                 stays, and has to: its materials are used.",
                counted(written.replaced, "object")
            );
        }
        (None, None) => {}
    }
    done(text)
}

fn tell(text: &mut String, report: &Report, options: &CleanUp) {
    let mut parts = Vec::new();
    for (count, what) in [
        (report.buried, "triangles were inside"),
        (report.useless, "were doubled, empty or crumbs"),
        (report.cut, "were cut"),
        (
            report.shortened,
            "were made shorter where they go on inside",
        ),
        (report.joints, "corners were put into an edge"),
        (report.turned, "parts were inside out"),
    ] {
        if count > 0 {
            parts.push(format!("{count} {what}"));
        }
    }
    if report.left_whole {
        parts.push("some faces stayed whole, because cutting needs many more triangles".into());
    }
    if !report.left_whole && (options.cut || options.edges) {
        parts.push(match report.open_edges {
            0 => "the shape is closed".into(),
            open => format!("{open} edges are open"),
        });
    }
    if !parts.is_empty() {
        let _ = writeln!(text, "{}.", parts.join(", "));
    }
}
