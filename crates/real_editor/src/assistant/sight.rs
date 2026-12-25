//! Whether something stands between the scene view's camera and what it
//! looks at. An assistant only sees pictures, and one that shows mostly a
//! tree tells it little, so `view_look` says who is in the way and from where
//! the view is free.

use real_engine::prelude::*;

use super::tools::{label, short};
use crate::camera::Ray;
use crate::document::Id;
use crate::overlay::{bodies, Bounds};
use crate::workspace::Workspace;

/// How much of an object's box is looked at, from its middle towards its
/// corners. The corners themselves are mostly air.
const INNER: f32 = 0.5;
/// What ends this close in front of the point does not count as in the way.
const NEAR: f32 = 0.05;
/// The same, as a part of the way.
const NEAR_PART: f32 = 0.02;
/// Other directions to try, as degrees to turn to the side.
const TURNS: [f32; 7] = [90.0, -90.0, 180.0, 45.0, -45.0, 135.0, -135.0];
/// A pitch that looks over most things, in degrees.
const STEEP: f32 = -60.0;
/// How many objects in the way are named.
const NAMED: usize = 3;

fn forward(yaw: f32, pitch: f32) -> Vec3 {
    Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0) * Vec3::NEG_Z
}

/// Degrees between -180 and 180.
fn turned(radians: f32) -> f32 {
    (radians.to_degrees() + 180.0).rem_euclid(360.0) - 180.0
}

/// What was found: who is in the way of how many lines of sight, how many
/// lines there are, and a direction from which none is blocked.
struct Found {
    by: Vec<(Id, usize)>,
    blocked: usize,
    lines: usize,
    free: Option<(f32, f32)>,
}

fn look(workspace: &mut Workspace, target: Option<Id>) -> Option<Found> {
    let (eye, yaw, pitch, distance) = workspace.camera.view();
    let focus = workspace.camera.focus();
    let Workspace {
        picker,
        live,
        play,
        document,
        ..
    } = workspace;
    let live = match play {
        Some(play) => &mut play.live,
        None => {
            // What this call changed is not in the world yet.
            live.follow(document);
            real_terrain::refresh(&mut live.app.world, None);
            real_paths::refresh(&mut live.app.world);
            real_tiles::refresh(&mut live.app.world);
            live.app.update_transforms();
            live
        }
    };
    let all = bodies(live);
    let live = &*live;
    let world = &live.app.world;

    // Lines of sight go to the middle of the object and into its box.
    let mut points = vec![focus];
    if let Some(entity) = target.and_then(|id| live.entity(id)) {
        let place = world.get::<GlobalTransform>(entity).map(|place| place.0);
        match (picker.whole(world, entity), place) {
            (Some(bounds), Some(place)) => {
                let middle = (bounds.min + bounds.max) * 0.5;
                let half = (bounds.max - bounds.min) * 0.5 * INNER;
                let inner = Bounds {
                    min: middle - half,
                    max: middle + half,
                };
                points = vec![place.transform_point3(middle)];
                points.extend(inner.corners(place));
            }
            (None, Some(place)) => points = vec![place.w_axis.truncate()],
            _ => {}
        }
    }
    points.retain(|point| point.is_finite());

    let mut others = Vec::new();
    for (entity, matrix) in all {
        let Some(id) = live.id_of(entity) else {
            continue;
        };
        let own = target.is_some_and(|target| document.is_within(id, &[target]));
        if !own && picker.bounds(world, entity).is_some() {
            others.push((entity, matrix, id));
        }
    }
    // For every blocked line, who it meets first.
    let mut blockers = |eye: Vec3| -> Vec<Id> {
        let mut first = Vec::new();
        for &point in &points {
            let way = point - eye;
            let length = way.length();
            if length < 1e-3 {
                continue;
            }
            let ray = Ray {
                origin: eye,
                direction: way / length,
            };
            let reach = length - NEAR - length * NEAR_PART;
            let met = others.iter().filter_map(|&(entity, matrix, id)| {
                let far = picker.distance(world, entity, matrix, &ray)?;
                (far < reach).then_some((far, id))
            });
            first.extend(met.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, id)| id));
        }
        first
    };

    let met = blockers(eye);
    if met.is_empty() {
        return None;
    }
    let mut by: Vec<(Id, usize)> = Vec::new();
    for id in &met {
        match by.iter_mut().find(|(known, _)| known == id) {
            Some((_, count)) => *count += 1,
            None => by.push((*id, 1)),
        }
    }
    by.sort_by_key(|(_, count)| std::cmp::Reverse(*count));

    // The same distance from the sides, then from higher up.
    let level = TURNS.map(|turn| (yaw + turn.to_radians(), pitch));
    let steep = STEEP.to_radians();
    let higher = std::iter::once((yaw, steep))
        .chain(TURNS.map(|turn| (yaw + turn.to_radians(), steep)))
        .filter(|_| pitch > steep + 0.1);
    let free = level.into_iter().chain(higher).find(|&(yaw, pitch)| {
        let eye = focus - forward(yaw, pitch) * distance;
        blockers(eye).is_empty()
    });
    Some(Found {
        by,
        blocked: met.len(),
        lines: points.len(),
        free,
    })
}

/// A line about what is in the way of the scene view's camera, and where to
/// look from instead. `None` if the view is free. `target` is the object
/// that is looked at; without one, the point the camera turns around is.
pub fn check(workspace: &mut Workspace, target: Option<Id>) -> Option<String> {
    // Without depth there is no in front and behind.
    if workspace.camera.two_d {
        return None;
    }
    let pitch_now = workspace.camera.view().2;
    let found = look(workspace, target)?;
    let names: Vec<String> = found
        .by
        .iter()
        .take(NAMED)
        .map(|&(id, _)| label(workspace, id))
        .collect();
    let mut who = names.join(" and ");
    if found.by.len() > NAMED {
        who += &format!(" and {} more", found.by.len() - NAMED);
    }
    let stand = if found.by.len() == 1 {
        "stands"
    } else {
        "stand"
    };
    let mut text = match target {
        Some(target) => {
            let how = if found.blocked == found.lines {
                "hidden"
            } else if found.blocked * 2 > found.lines {
                "mostly hidden"
            } else {
                "partly hidden"
            };
            let mut text = format!(
                "But {who} {stand} in between: {} is {how} from here",
                label(workspace, target)
            );
            // An object without a body is one point.
            if found.lines > 1 {
                text += &format!(
                    " ({} of {} lines of sight are blocked)",
                    found.blocked, found.lines
                );
            }
            text + "."
        }
        None => format!("But {who} {stand} between the camera and that point."),
    };
    text += &match found.free {
        Some((yaw, pitch)) if (pitch - pitch_now).abs() > 0.01 => format!(
            " The view is free with yaw {} and pitch {}.",
            short(turned(yaw)),
            short(pitch.to_degrees())
        ),
        Some((yaw, _)) => format!(" The view is free with yaw {}.", short(turned(yaw))),
        None => " No other direction is free at this distance: try a smaller `distance`, or \
                 look at the picture to see what shows."
            .into(),
    };
    Some(text)
}
