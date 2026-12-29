//! Tools for animations: which ones a model or a sprite has, and playing one
//! in the scene view to look at it.
//!
//! Playing only changes the world on screen, not the scene. So nothing has to
//! be remembered to end it: the object gets back what the scene says.

use std::fmt::Write;

use real_animation::{AnimationPlayer, AnimationStates, Playback, SpriteAnimation, SpritePlayback};
use real_engine::prelude::*;
use real_scene::{Prefabs, RawValue};
use serde_json::Value;

use super::tools::{done, find, label, number, short, text, Answer, Context};
use crate::document::Id;
use crate::workspace::{Tab, Workspace};

/// The components that decide what an object plays.
const PARTS: [&str; 3] = ["AnimationPlayer", "AnimationStates", "SpriteAnimation"];

/// The animations of a model file, with their length in seconds.
pub(super) fn clips_of(world: &World, model: &str) -> Vec<(String, f32)> {
    let clips = world.resource::<Assets<AnimationClip>>();
    let start = format!("{model}#");
    let mut found: Vec<(String, f32)> = clips
        .names()
        .into_iter()
        .filter_map(|full| {
            let name = full.strip_prefix(&start)?;
            let clip = clips.get(clips.find(full)?)?;
            Some((name.to_string(), clip.duration))
        })
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

fn seconds(length: f32) -> String {
    format!("{} s", short(length))
}

/// A component as the scene has it: the object's own, or the one of the
/// prefab or model it is made from.
fn saved(workspace: &Workspace, id: Id, name: &str) -> Option<Box<RawValue>> {
    let node = workspace.document.get(id)?;
    if let Some(own) = node.components.get(name) {
        return Some(own.clone());
    }
    let prefabs = &workspace.live.app.world.resource::<Prefabs>().0;
    let first = prefabs.get(node.prefab.as_ref()?)?.entities.first()?;
    first.components.get(name).cloned()
}

fn how(looping: bool, speed: f32) -> String {
    let mut text = String::from(if looping { "repeating" } else { "once" });
    if speed != 1.0 {
        let _ = write!(text, ", at speed {}", short(speed));
    }
    text
}

fn all_models(workspace: &mut Workspace) -> Answer {
    let world = &workspace.live.app.world;
    let clips = world.resource::<Assets<AnimationClip>>();
    let mut files: Vec<&str> = clips
        .names()
        .into_iter()
        .filter_map(|full| full.split_once('#').map(|(file, _)| file))
        .collect();
    files.sort_unstable();
    files.dedup();
    if files.is_empty() {
        return done(
            "No model of the project has animations. They come with model files (.glb) that \
             were made with some. Sprites with pictures in rows use the component \
             SpriteAnimation.",
        );
    }
    let mut text = String::from("Animations of the project's models:\n");
    for file in files {
        let clips: Vec<String> = clips_of(world, file)
            .into_iter()
            .map(|(name, length)| format!("{name} ({})", seconds(length)))
            .collect();
        let _ = writeln!(text, "  {file}: {}", clips.join(", "));
    }
    text += "Place a model with objects_create and `prefab`. animation_play shows one on an \
             object.";
    done(text)
}

pub(super) fn get(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let Some(object) = arguments.get("object").filter(|value| !value.is_null()) else {
        return all_models(workspace);
    };
    let id = find(workspace, object)?;
    if workspace.play.is_none() {
        workspace.live.follow(&workspace.document);
    }
    let mut text = label(workspace, id) + "\n";
    let starts: Option<AnimationPlayer> =
        saved(workspace, id, "AnimationPlayer").and_then(|text| text.into_rust().ok());
    let rules: Option<AnimationStates> =
        saved(workspace, id, "AnimationStates").and_then(|text| text.into_rust().ok());
    let playing = workspace.play.is_some();
    let live = workspace.shown();
    let entity = live.entity(id).ok_or("the object is not in the world")?;
    let world = &live.app.world;
    let player = world.get::<AnimationPlayer>(entity);
    let sprite = world.get::<SpriteAnimation>(entity);
    if player.is_none() && sprite.is_none() {
        return Err(format!(
            "{} has no animations: it has neither an AnimationPlayer nor a SpriteAnimation. \
             A model that was made with animations gets an AnimationPlayer by itself when it \
             is placed. animation_get without an object lists the models that have some.",
            text.trim_end()
        ));
    }
    if let Some(player) = player {
        let clips = clips_of(world, &player.model);
        let _ = writeln!(text, "Animations of {}:", player.model);
        for (name, length) in &clips {
            let _ = writeln!(text, "  {name}  {}", seconds(*length));
        }
        if clips.is_empty() {
            text += "  none\n";
        }
        match starts.as_ref().filter(|starts| !starts.clip.is_empty()) {
            Some(starts) => {
                let _ = writeln!(
                    text,
                    "Starts in the game with: {}, {}",
                    starts.clip,
                    how(starts.looping, starts.speed)
                );
            }
            None => text += "Starts in the game with: none, it stands still\n",
        }
        // Not those on screen: playing one animation takes the rules away.
        if let Some(states) = &rules {
            let names: Vec<&str> = states.states.iter().map(|s| s.name.as_str()).collect();
            if !names.is_empty() {
                let _ = writeln!(
                    text,
                    "It has rules (AnimationStates) that switch between: {}. They decide what \
                     plays in the game.",
                    names.join(", ")
                );
            }
        }
        let current = world.get::<Playback>(entity).and_then(Playback::current);
        let _ = writeln!(
            text,
            "Shown {} now: {}",
            if playing {
                "in the game"
            } else {
                "in the editor"
            },
            current.unwrap_or("none")
        );
    }
    if let Some(sprite) = sprite {
        let _ = writeln!(
            text,
            "Its image has {} columns and {} rows of pictures. Animations:",
            sprite.columns, sprite.rows
        );
        for clip in &sprite.clips {
            let _ = writeln!(
                text,
                "  {}  pictures {} to {}, {} a second, {}{}",
                clip.name,
                clip.first,
                clip.first + clip.count.saturating_sub(1),
                short(clip.pictures_per_second),
                if clip.looping { "repeating" } else { "once" },
                if clip.mirrored { ", mirrored" } else { "" }
            );
        }
        let _ = writeln!(
            text,
            "Shown now: {}",
            if sprite.clip.is_empty() {
                "none"
            } else {
                &sprite.clip
            }
        );
    }
    text += "animation_play shows one in the scene view.";
    done(text)
}

/// Gives the object on screen back what the scene says, and says which
/// animation that is.
fn restore(workspace: &mut Workspace, id: Id, entity: Entity) -> Option<String> {
    let registry = workspace.registry();
    let mut starts = None;
    for name in PARTS {
        let Some(part) = saved(workspace, id, name) else {
            continue;
        };
        let world = &mut workspace.live.app.world;
        if let Err(problem) = registry.insert(world, entity, name, &part) {
            log::warn!("{name}: {problem}");
        }
        match name {
            "AnimationPlayer" => {
                starts = part.into_rust::<AnimationPlayer>().ok().map(|p| p.clip);
            }
            "SpriteAnimation" => {
                starts = part.into_rust::<SpriteAnimation>().ok().map(|s| s.clip);
            }
            _ => {}
        }
    }
    begin_again(&mut workspace.live.app.world, entity);
    starts.filter(|clip| !clip.is_empty())
}

fn begin_again(world: &mut World, entity: Entity) {
    if let Some(mut playback) = world.get_mut::<Playback>(entity) {
        playback.restart();
    }
    if let Some(mut playback) = world.get_mut::<SpritePlayback>(entity) {
        playback.restart();
    }
}

fn keep_in_scene<T: serde::Serialize>(
    workspace: &mut Workspace,
    id: Id,
    name: &str,
    part: &T,
) -> Result<(), String> {
    let written = RawValue::from_rust(part).map_err(|error| error.to_string())?;
    workspace.document.edit(id, |node| {
        node.components.insert(name.into(), written);
    });
    Ok(())
}

pub(super) fn play(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let id = find(workspace, arguments.get("object").unwrap_or(&Value::Null))?;
    workspace.live.follow(&workspace.document);
    let name = label(workspace, id);
    let entity = workspace.live.entity(id);
    let entity = entity.ok_or("the object is not in the world")?;
    let Some(wanted) = text(arguments, "clip").filter(|clip| !clip.is_empty()) else {
        return done(match restore(workspace, id, entity) {
            Some(clip) => format!("{name} shows what the scene says again: {clip}."),
            None => format!("{name} shows what the scene says again: no animation."),
        });
    };
    let speed = number(arguments, "speed");
    if speed.is_some_and(|speed| !(-10.0..=10.0).contains(&speed)) {
        return Err("`speed` must be between -10 and 10. 1 is normal.".into());
    }
    let looping = arguments.get("looping").and_then(Value::as_bool);
    let keep = arguments.get("keep").and_then(Value::as_bool) == Some(true);
    let at = number(arguments, "at");
    if at.is_some() && (speed.is_some() || looping.is_some() || keep) {
        return Err(
            "`at` stops the animation to look at one moment. Leave out `speed`, `looping` and `keep`."
                .into(),
        );
    }
    let check = |length: f32| match at {
        Some(at) if !(0.0..=length).contains(&at) => Err(format!(
            "`at` must be between 0 and {}, the length of {wanted}.",
            short(length)
        )),
        _ => Ok(()),
    };
    let world = &mut workspace.live.app.world;
    let mut rules = false;
    let playing;
    if let Some(mut player) = world.get::<AnimationPlayer>(entity).cloned() {
        let clips = clips_of(world, &player.model);
        let found = clips
            .iter()
            .find(|(known, _)| known.eq_ignore_ascii_case(wanted));
        let (clip, length) = found.cloned().ok_or_else(|| {
            let names: Vec<&str> = clips.iter().map(|(name, _)| name.as_str()).collect();
            match names.is_empty() {
                true => format!("{} has no animations.", player.model),
                false => format!(
                    "{name} has no animation `{wanted}`. It has: {}.",
                    names.join(", ")
                ),
            }
        })?;
        check(length)?;
        player.clip = clip.clone();
        player.speed = speed.unwrap_or(1.0);
        // The last moment of one that repeats would be its first.
        player.looping = looping.unwrap_or(at.is_none());
        player.paused = at.is_some();
        playing = format!(
            "{clip} ({}, {})",
            seconds(length),
            how(player.looping, player.speed)
        );
        // Rules would switch away from it at once.
        rules = world.get::<AnimationStates>(entity).is_some();
        let mut shown = world.entity_mut(entity);
        shown.remove::<AnimationStates>();
        shown.insert(player.clone());
        if keep {
            keep_in_scene(workspace, id, "AnimationPlayer", &player)?;
        }
    } else if let Some(mut sprite) = world.get::<SpriteAnimation>(entity).cloned() {
        let found = sprite
            .clips
            .iter()
            .find(|clip| clip.name.eq_ignore_ascii_case(wanted));
        let clip = found.cloned().ok_or_else(|| {
            let names: Vec<&str> = sprite.clips.iter().map(|c| c.name.as_str()).collect();
            format!(
                "{name} has no animation `{wanted}`. Its SpriteAnimation has: {}.",
                names.join(", ")
            )
        })?;
        check(clip.count as f32 / clip.pictures_per_second.max(1e-3))?;
        sprite.clip = clip.name.clone();
        sprite.speed = speed.unwrap_or(1.0);
        sprite.paused = at.is_some();
        playing = format!(
            "{} ({} pictures, {} a second)",
            clip.name,
            clip.count,
            short(clip.pictures_per_second * sprite.speed)
        );
        world.entity_mut(entity).insert(sprite.clone());
        if keep {
            keep_in_scene(workspace, id, "SpriteAnimation", &sprite)?;
        }
    } else {
        return Err(format!(
            "{name} has no animations: it has neither an AnimationPlayer nor a \
             SpriteAnimation. animation_get without an object lists the models that have some."
        ));
    }
    let world = &mut workspace.live.app.world;
    begin_again(world, entity);
    if let Some(at) = at {
        if let Some(mut playback) = world.get_mut::<Playback>(entity) {
            playback.show_moment(at);
        }
        if let Some(mut playback) = world.get_mut::<SpritePlayback>(entity) {
            playback.show_moment(at);
        }
    }
    // Models only move in the scene view while this is on.
    workspace.animate = true;
    workspace.select(id, false);
    workspace.show = Some(Tab::Scene);
    if let Some(at) = at {
        return done(format!(
            "{name} stands still in the scene view, {} into {wanted}. view_picture shows this \
             moment. The scene is unchanged: animation_play without `clip` ends it.",
            seconds(at)
        ));
    }
    let mut answer = format!(
        "{name} plays {playing} in the scene view. Take pictures with view_picture to see \
         it: each one catches another moment, and `at` stops at one you choose."
    );
    answer += match keep {
        true => " The scene now starts with it.",
        false => {
            " This is only shown: the scene is unchanged. `keep` true makes it what the \
             object starts with, animation_play without `clip` ends it."
        }
    };
    if rules {
        answer += " In the game its rules (AnimationStates) decide what plays.";
    }
    done(answer)
}
