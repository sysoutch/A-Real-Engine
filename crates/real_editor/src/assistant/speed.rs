//! How fast the game runs, and how fine it is drawn. An assistant cannot feel
//! that a game stutters, so it gets numbers.

use std::fmt::Write as _;

use real_engine::prelude::{Detail, FrameStats, Quality, QualityLevel, QualityPart, TextureSize};
use serde_json::Value;

use super::tools::{done, Answer, Context};
use crate::workspace::{Pace, Workspace};

/// Below this many pictures a second a game no longer feels smooth.
const SMOOTH: f32 = 50.0;
/// One picture that takes this long, in milliseconds, is seen as a jerk.
const JERK: f32 = 50.0;
/// The time there is for one of 60 pictures a second, in milliseconds.
const TIME: f32 = 1000.0 / 60.0;

fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1e6)
}

/// The numbers of the running game, for `game_status`.
pub fn report(workspace: &mut Workspace) -> String {
    let Some(play) = &workspace.play else {
        return String::new();
    };
    let mut text = pace(&play.pace);
    if let Some(stats) = play.live.app.world.get_resource::<FrameStats>() {
        if stats.passes > 0 {
            text += &drawn(stats);
        }
    }
    let quality = workspace.quality_shown();
    let _ = writeln!(
        text,
        "Quality: {}{}.",
        quality.level.name(),
        if quality.auto_tune { ", auto" } else { "" }
    );
    text
}

fn pace(pace: &Pace) -> String {
    let Some(found) = pace.summary() else {
        return "Speed: not known yet, let the game run for a moment.\n".into();
    };
    let mut text = format!(
        "Speed: {:.0} pictures a second in the editor (never more than the screen shows), the longest took {:.0} ms. \
         Scripts, physics and everything else but drawing take {:.1} ms of each, {:.1} ms at most.\n",
        found.rate, found.longest, found.work, found.most_work
    );
    if found.work > TIME * 0.5 {
        text += "That is much: look for scripts that search or spawn every frame, and for many bodies.\n";
    } else if found.rate < SMOOTH {
        text += "That is slow, and not because of scripts or physics: it is the drawing, or the \
                 editor is hidden or the computer is busy.\n";
    } else if found.longest > JERK {
        text += "One picture took long enough to be seen. The first moments after the start do not count.\n";
    }
    text
}

fn drawn(stats: &FrameStats) -> String {
    format!(
        "Drawn in the last picture: {} draw calls, {} triangles in view ({} with shadows and all \
         other passes), {} things left out because they are hidden. Preparing it took {:.1} ms. \
         On the graphics card: images {}, models {}.\n",
        stats.draws,
        stats.in_view,
        stats.triangles,
        stats.hidden,
        stats.prepare_ms,
        megabytes(stats.image_memory),
        megabytes(stats.mesh_memory)
    ) + &match stats.missing {
        0 => String::new(),
        count => format!(
            "{count} things are not in it yet, because their shaders, meshes or images are still made ready.\n"
        ),
    }
}

fn names<T: Copy>(all: &[T], name: impl Fn(T) -> &'static str) -> String {
    let names: Vec<_> = all.iter().map(|&one| name(one)).collect();
    names.join(", ")
}

/// A name among others, whatever its capitals.
fn named<T: Copy>(
    all: &[T],
    name: impl Fn(T) -> &'static str,
    wanted: &str,
    what: &str,
) -> Result<T, String> {
    let wanted = wanted.trim();
    let mut found = all.iter().copied();
    found
        .find(|&one| name(one).eq_ignore_ascii_case(wanted))
        .ok_or_else(|| format!("{what} cannot be `{wanted}`. Use {}.", names(all, name)))
}

fn change(quality: &mut Quality, arguments: &Value) -> Result<(), String> {
    let text = |name: &str| arguments.get(name).and_then(Value::as_str);
    if let Some(level) = text("level") {
        let all = &QualityLevel::ALL;
        quality.level = named(all, |level| level.name(), level, "The quality")?;
        // What auto did belongs to the level from before.
        quality.auto_resolution = 1.0;
    }
    if let Some(auto) = arguments.get("auto").and_then(Value::as_bool) {
        quality.auto_tune = auto;
    }
    if let Some(size) = text("textures") {
        quality.textures = named(&TextureSize::ALL, TextureSize::name, size, "`textures`")?;
    }
    let Some(parts) = arguments.get("parts").filter(|parts| !parts.is_null()) else {
        return Ok(());
    };
    let parts = parts
        .as_object()
        .ok_or("`parts` must be written like {\"shadows\": \"low\", \"water\": \"auto\"}.")?;
    for (part, detail) in parts {
        let part = part.replace('_', " ");
        let part = named(&QualityPart::ALL, QualityPart::name, &part, "A part")?;
        let detail = detail.as_str().unwrap_or_default();
        let detail = match detail.eq_ignore_ascii_case("auto") {
            true => None,
            false => Some(named(part.choices(), Detail::name, detail, part.name())?),
        };
        quality.set_part(part, detail);
    }
    Ok(())
}

pub fn quality_set(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let before = workspace.quality_shown();
    let mut quality = before;
    change(&mut quality, arguments)?;
    if quality != before {
        workspace.set_quality(quality);
    }
    let mut text = format!(
        "The scene and the game are shown with the quality {}, auto is {}, images on models: {}.\n",
        quality.level.name(),
        if quality.auto_tune { "on" } else { "off" },
        quality.textures.name()
    );
    for part in QualityPart::ALL {
        let own = match quality.own_part(part) {
            Some(_) => ", set on its own",
            None => "",
        };
        let _ = writeln!(
            text,
            "  {}: {}{own} ({})",
            part.name(),
            quality.part(part).name(),
            names(part.choices(), Detail::name)
        );
    }
    text += "This is a setting of the editor on this computer, and is not saved with the project. \
             Players choose their own: give them a settings menu with quality.set and \
             quality.set_part.";
    done(text)
}
