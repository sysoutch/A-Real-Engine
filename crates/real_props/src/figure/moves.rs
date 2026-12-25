//! How figures move. People share the movements of a file that was made by hand;
//! those of a crab are worked out here.

use std::f32::consts::{PI, TAU};

use real_engine::animation::{Interpolation, Keys, Track};
use real_engine::model::Model;
use real_engine::prelude::*;

use super::{crab, person};

/// Only bones and their movements. It looks to positive Z.
const MOVES: &[u8] = include_bytes!("moves.glb");

/// A track of turns, from one to the next.
fn turns(node: &str, times: &[f32], turns: impl Fn(f32) -> Quat) -> Track {
    let values = times.iter().map(|time| Vec4::from(turns(*time))).collect();
    Track {
        node: node.into(),
        rotation: Keys::new(times.to_vec(), values, Interpolation::Linear),
        ..Default::default()
    }
}

fn places(node: &str, times: &[f32], places: impl Fn(f32) -> Vec3) -> Track {
    let values = times.iter().map(|time| places(*time).extend(0.0)).collect();
    Track {
        node: node.into(),
        translation: Keys::new(times.to_vec(), values, Interpolation::Linear),
        ..Default::default()
    }
}

/// The movements of people whose hips are here, for figures this many times as
/// large as described.
pub fn person(scale: f32) -> Vec<(String, AnimationClip)> {
    let Ok(model) = Model::from_bytes(MOVES) else {
        return Vec::new();
    };
    let before = model.nodes[0].transform.translation;
    // The other hero was taller in its hips.
    let hips = Vec3::new(0.0, 0.720, 0.0);
    // Arms that go up go past the head, which is large.
    let aside = |node: &str, turn: Vec4| {
        let sign = match node {
            "Arm left" => 1.0,
            "Arm right" => -1.0,
            _ => return turn,
        };
        let turn = Quat::from_vec4(turn);
        let up = (turn * Vec3::NEG_Y).y.max(0.0);
        Vec4::from(Quat::from_rotation_z(sign * up * 0.62) * turn)
    };
    let around = |at: Vec4| Vec4::new(-at.x, at.y, -at.z, at.w);
    let mut all: Vec<(String, AnimationClip)> = Vec::new();
    for (name, clip) in model.animations {
        let mut tracks = Vec::new();
        for track in &clip.tracks {
            let turned = track.rotation.as_ref().and_then(|keys| {
                let values = keys
                    .values()
                    .iter()
                    .map(|value| aside(&track.node, around(*value)))
                    .collect();
                Keys::new(keys.times().to_vec(), values, keys.interpolation())
            });
            let moved = track.translation.as_ref().and_then(|keys| {
                let place = |value: &Vec4| {
                    let off = around(*value - before.extend(0.0)).truncate();
                    ((hips + off * (hips.y / before.y)) * scale).extend(0.0)
                };
                let values = keys.values().iter().map(place).collect();
                Keys::new(keys.times().to_vec(), values, keys.interpolation())
            });
            tracks.push(Track {
                node: track.node.clone(),
                translation: moved,
                rotation: turned,
                scale: None,
            });
        }
        all.push((name, AnimationClip::new(tracks)));
    }
    // At the wheel of a car: legs and arms to the front. The hands come together.
    let turned = |up: f32, aside: f32| {
        Quat::from_rotation_y(aside.to_radians()) * Quat::from_rotation_x(up.to_radians())
    };
    let mut sitting = vec![
        ("Leg left", turned(86.0, 0.0)),
        ("Leg right", turned(86.0, 0.0)),
        ("Foot left", turned(-30.0, 0.0)),
        ("Foot right", turned(-30.0, 0.0)),
    ];
    for (arm, hand, inward) in [
        ("Arm left", "Hand left", -1.0),
        ("Arm right", "Hand right", 1.0),
    ] {
        let upper = turned(62.0, 8.0 * inward);
        sitting.push((arm, upper));
        sitting.push((hand, upper.inverse() * turned(86.0, 32.0 * inward)));
    }
    let still = sitting
        .into_iter()
        .map(|(bone, turn)| turns(bone, &[0.0, 1.0], |_| turn));
    all.push(("Sit".into(), AnimationClip::new(still.collect())));
    // One arm waves, the rest stands.
    let times: Vec<f32> = (0..=16).map(|step| step as f32 / 16.0 * 1.2).collect();
    let up = |time: f32| {
        let wave = (time / 1.2 * TAU * 2.0).sin() * 0.32;
        (
            Quat::from_rotation_z(2.0),
            Quat::from_rotation_z(0.45 + wave),
        )
    };
    let head = |time: f32| Quat::from_rotation_z((time / 1.2 * TAU).sin() * 0.05 - 0.05);
    all.push((
        "Wave".into(),
        AnimationClip::new(vec![
            turns("Arm right", &times, |time| up(time).0),
            turns("Hand right", &times, |time| up(time).1),
            turns("Head", &times, head),
        ]),
    ));
    debug_assert!(all.iter().all(|(_, clip)| {
        let mut nodes = clip.tracks.iter();
        nodes.all(|track| person::BONES.contains(&track.node.as_str()))
    }));
    all
}

/// Legs that step aside one after the other, and claws that snap.
pub fn crab(scale: f32) -> Vec<(String, AnimationClip)> {
    let joints = crab::joints();
    let body = joints[0];
    let steps =
        |long: f32| -> Vec<f32> { (0..=20).map(|step| step as f32 / 20.0 * long).collect() };
    let mut all = Vec::new();
    for (name, long, walks) in [
        ("Idle", 2.0, 0.0f32),
        ("Walk", 0.7, 1.0),
        ("Snap", 0.6, 0.0),
    ] {
        let times = steps(long);
        let snaps = name == "Snap";
        let turn = |time: f32| time / long * TAU;
        let mut tracks = vec![places("Body", &times, |time| {
            let up = match walks > 0.0 {
                true => (turn(time) * 2.0).sin().abs() * 0.045,
                false => turn(time).sin() * 0.022,
            };
            (body + Vec3::Y * up) * scale
        })];
        for (side, sign) in [("left", -1.0f32), ("right", 1.0)] {
            tracks.push(turns(&format!("Arm {side}"), &times, |time| {
                let sway = (turn(time) + if sign > 0.0 { 0.9 } else { 0.0 }).sin();
                let lift = if snaps {
                    0.45 * (time / long * PI).sin()
                } else {
                    0.07 * sway
                };
                let forward = if snaps {
                    -0.5 * (time / long * PI).sin()
                } else {
                    0.0
                };
                Quat::from_rotation_x(forward) * Quat::from_rotation_z(sign * lift)
            }));
            tracks.push(turns(&format!("Pincer {side}"), &times, |time| {
                let open = match () {
                    _ if snaps => 0.55 * (time / long * TAU * 2.0).sin().max(-0.12),
                    _ => {
                        0.16 * (turn(time) * if walks > 0.0 { 1.0 } else { 2.0 })
                            .sin()
                            .max(0.0)
                    }
                };
                Quat::from_rotation_z(-sign * open)
            }));
            for leg in 0..3 {
                let start = leg as f32 * TAU / 3.0 + if sign > 0.0 { PI } else { 0.0 };
                let strong = if walks > 0.0 { 1.0 } else { 0.0 };
                tracks.push(turns(&format!("Leg {side} {}", leg + 1), &times, |time| {
                    let up = (turn(time) + start).sin().max(0.0) * 0.42 * strong;
                    let along = (turn(time) + start).cos() * 0.22 * strong;
                    let breath = turn(time).sin() * 0.022 * (1.0 - strong);
                    Quat::from_rotation_y(along * 0.4) * Quat::from_rotation_z(sign * (up + breath))
                }));
                tracks.push(turns(&format!("Foot {side} {}", leg + 1), &times, |time| {
                    let reach = (turn(time) + start).cos() * 0.34 * strong;
                    let breath = turn(time).sin() * 0.03 * (1.0 - strong);
                    Quat::from_rotation_z(sign * (reach * sign - breath))
                }));
            }
        }
        all.push((name.to_string(), AnimationClip::new(tracks)));
    }
    all
}
