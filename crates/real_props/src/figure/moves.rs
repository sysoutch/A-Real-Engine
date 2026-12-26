//! How figures move. People share the movements of a file that was made by hand;
//! those of a crab are worked out here.

use std::f32::consts::{PI, TAU};

use real_engine::animation::{Interpolation, Keys, Track};
use real_engine::model::Model;
use real_engine::prelude::*;

use super::{crab, horse, person};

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
    all.extend(in_water(scale));
    all.push(("Climb".into(), climb(scale)));
    all.push(("Ride".into(), ride(scale)));
    debug_assert!(all.iter().all(|(_, clip)| {
        let mut nodes = clip.tracks.iter();
        nodes.all(|track| person::BONES.contains(&track.node.as_str()))
    }));
    all
}

/// Moments from the beginning to the end of a movement that lasts so long.
fn moments(long: f32) -> Vec<f32> {
    (0..=24).map(|step| step as f32 / 24.0 * long).collect()
}

const SIDES: [(&str, f32); 2] = [("left", -1.0), ("right", 1.0)];

/// Crawling along the surface, and floating upright. The surface is at the shoulders of
/// someone who stands.
fn in_water(scale: f32) -> Vec<(String, AnimationClip)> {
    const LONG: f32 = 1.2;
    let times = moments(LONG);
    let turn = |time: f32| time / LONG * TAU;
    // Lies on the front and rolls from side to side with the arms.
    let mut swim = vec![
        turns("Hips", &times, |time| {
            Quat::from_rotation_x(-1.42) * Quat::from_rotation_y(turn(time).sin() * 0.26)
        }),
        places("Hips", &times, |time| {
            Vec3::new(0.0, 1.36 + (turn(time) * 2.0).sin() * 0.02, 0.28) * scale
        }),
        turns("Head", &times, |time| {
            Quat::from_rotation_y(-turn(time).sin() * 0.2) * Quat::from_rotation_x(0.95)
        }),
    ];
    for (side, sign) in SIDES {
        let start = if sign > 0.0 { PI } else { 0.0 };
        // Under the body it pulls, and above the water it comes back with a bent elbow.
        let angle = move |time: f32| PI - turn(time) - start;
        swim.push(turns(&format!("Arm {side}"), &times, move |time| {
            let up = (-angle(time).cos()).max(0.0);
            Quat::from_rotation_z(sign * (0.12 + up * 0.5)) * Quat::from_rotation_x(angle(time))
        }));
        swim.push(turns(&format!("Hand {side}"), &times, move |time| {
            Quat::from_rotation_x(0.25 + (-angle(time).sin()).max(0.0) * 1.1)
        }));
        let kick = move |time: f32| (turn(time) * 3.0 + start).sin();
        swim.push(turns(&format!("Leg {side}"), &times, move |time| {
            Quat::from_rotation_x(kick(time) * 0.24)
        }));
        swim.push(turns(&format!("Foot {side}"), &times, move |time| {
            Quat::from_rotation_x(-0.2 - (kick(time) * 0.5 + 0.5) * 0.35)
        }));
    }

    const SLOW: f32 = 2.4;
    let times = moments(SLOW);
    let turn = |time: f32| time / SLOW * TAU;
    let mut float = vec![
        turns("Hips", &times, |_| Quat::from_rotation_x(-0.18)),
        places("Hips", &times, |time| {
            Vec3::new(0.0, 0.81 + turn(time).sin() * 0.03, 0.05) * scale
        }),
        turns("Head", &times, |_| Quat::from_rotation_x(0.16)),
    ];
    for (side, sign) in SIDES {
        let start = if sign > 0.0 { PI } else { 0.0 };
        float.push(turns(&format!("Arm {side}"), &times, move |time| {
            let sweep = (turn(time) * 2.0).sin() * 0.45;
            Quat::from_rotation_y(sign * (0.55 + sweep)) * Quat::from_rotation_z(sign * 1.15)
        }));
        float.push(turns(&format!("Hand {side}"), &times, move |time| {
            let bent = 0.5 + (turn(time) * 2.0).cos() * 0.2;
            Quat::from_rotation_y(sign * bent)
        }));
        let step = move |time: f32| (turn(time) * 2.0 + start).sin();
        float.push(turns(&format!("Leg {side}"), &times, move |time| {
            Quat::from_rotation_z(sign * 0.12) * Quat::from_rotation_x(0.55 + step(time) * 0.4)
        }));
        float.push(turns(&format!("Foot {side}"), &times, move |time| {
            let bent = -0.75 - (turn(time) * 2.0 + start).cos() * 0.35;
            Quat::from_rotation_x(bent)
        }));
    }
    vec![
        ("Swim".into(), AnimationClip::new(swim)),
        ("Float".into(), AnimationClip::new(float)),
    ]
}

/// Hand over hand. With `Limbs`, hands and feet hold on to what is there instead.
fn climb(scale: f32) -> AnimationClip {
    const LONG: f32 = 1.0;
    let times = moments(LONG);
    let turn = |time: f32| time / LONG * TAU;
    let mut tracks = vec![
        places("Hips", &times, |time| {
            Vec3::new(turn(time).sin() * 0.02, 0.72, 0.04) * scale
        }),
        turns("Chest", &times, |time| {
            Quat::from_rotation_z(turn(time).sin() * 0.06)
        }),
        turns("Head", &times, |_| Quat::from_rotation_x(0.3)),
    ];
    for (side, sign) in SIDES {
        let start = if sign > 0.0 { PI } else { 0.0 };
        let up = move |time: f32| (turn(time) + start).sin() * 0.5 + 0.5;
        tracks.push(turns(&format!("Arm {side}"), &times, move |time| {
            Quat::from_rotation_z(sign * 0.35) * Quat::from_rotation_x(1.7 + up(time) * 0.9)
        }));
        tracks.push(turns(&format!("Hand {side}"), &times, move |time| {
            Quat::from_rotation_x(1.2 - up(time) * 0.9)
        }));
        // The leg on the other side goes up with the arm.
        tracks.push(turns(&format!("Leg {side}"), &times, move |time| {
            Quat::from_rotation_z(sign * 0.22) * Quat::from_rotation_x(1.35 - up(time) * 0.8)
        }));
        tracks.push(turns(&format!("Foot {side}"), &times, move |time| {
            Quat::from_rotation_x(-1.5 + up(time) * 0.8)
        }));
    }
    AnimationClip::new(tracks)
}

/// On the back of an animal, with the reins in both hands.
fn ride(scale: f32) -> AnimationClip {
    let times = moments(1.6);
    let turn = |time: f32| time / 1.6 * TAU;
    let mut tracks = vec![
        places("Hips", &times, |time| {
            Vec3::new(0.0, 0.72 + turn(time).sin() * 0.006, 0.0) * scale
        }),
        turns("Chest", &times, |time| {
            Quat::from_rotation_x(turn(time).sin() * 0.015 - 0.04)
        }),
    ];
    for (side, sign) in SIDES {
        tracks.push(turns(&format!("Leg {side}"), &times, move |_| {
            Quat::from_rotation_z(sign * 0.52) * Quat::from_rotation_x(0.95)
        }));
        tracks.push(turns(&format!("Foot {side}"), &times, move |_| {
            Quat::from_rotation_z(-sign * 0.34) * Quat::from_rotation_x(-1.15)
        }));
        tracks.push(turns(&format!("Arm {side}"), &times, move |_| {
            Quat::from_rotation_z(sign * 0.08) * Quat::from_rotation_x(0.55)
        }));
        tracks.push(turns(&format!("Hand {side}"), &times, move |_| {
            Quat::from_rotation_y(-sign * 0.35) * Quat::from_rotation_x(0.85)
        }));
    }
    AnimationClip::new(tracks)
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

/// How the legs of a horse go in one of its gaits.
struct Gait {
    name: &'static str,
    long: f32,
    /// When each hoof comes down: front left, front right, hind left, hind right.
    lands: [f32; 4],
    /// How much of the time a hoof is on the ground.
    stands: f32,
    /// How far a leg swings to the front and to the back.
    swing: f32,
    /// How far it is bent on its way to the front.
    bends: f32,
    /// How far the body goes up and down, and how often in one round.
    bounce: (f32, f32),
    /// How far the body and the neck rock.
    rock: f32,
    neck: f32,
    /// How high the neck is held. Zero is the usual.
    held: f32,
}

const GAITS: [Gait; 3] = [
    Gait {
        name: "Walk",
        long: 1.15,
        lands: [0.25, 0.75, 0.0, 0.5],
        stands: 0.62,
        swing: 0.34,
        bends: 0.75,
        bounce: (0.014, 2.0),
        rock: 0.012,
        neck: 0.07,
        held: -0.10,
    },
    Gait {
        name: "Trot",
        long: 0.66,
        lands: [0.0, 0.5, 0.5, 0.0],
        stands: 0.46,
        swing: 0.46,
        bends: 1.15,
        bounce: (0.045, 2.0),
        rock: 0.010,
        neck: 0.02,
        held: 0.06,
    },
    Gait {
        name: "Gallop",
        long: 0.52,
        lands: [0.42, 0.56, 0.0, 0.14],
        stands: 0.30,
        swing: 0.74,
        bends: 1.35,
        bounce: (0.070, 1.0),
        rock: 0.085,
        neck: 0.12,
        held: -0.32,
    },
];

const HORSE_LEGS: [(&str, &str); 4] = [
    ("Front", "left"),
    ("Front", "right"),
    ("Hind", "left"),
    ("Hind", "right"),
];

/// Walk, trot and gallop, standing, eating and a jump.
pub fn horse(scale: f32) -> Vec<(String, AnimationClip)> {
    let body = horse::joints()[0];
    let mut all = Vec::new();
    for gait in &GAITS {
        let times = moments(gait.long);
        let phase = |time: f32| time / gait.long;
        let mut tracks = vec![
            places("Body", &times, |time| {
                let turn = phase(time) * TAU * gait.bounce.1;
                (body + Vec3::Y * (turn - 0.6).sin() * gait.bounce.0) * scale
            }),
            turns("Body", &times, |time| {
                Quat::from_rotation_x((phase(time) * TAU + 0.9).sin() * gait.rock)
            }),
            turns("Neck", &times, |time| {
                let nod = (phase(time) * TAU * gait.bounce.1 - 0.4).sin() * gait.neck;
                Quat::from_rotation_x(gait.held + nod)
            }),
            turns("Head", &times, |time| {
                let nod = (phase(time) * TAU * gait.bounce.1 - 0.9).sin() * gait.neck;
                Quat::from_rotation_x(-gait.held * 0.45 - nod * 0.7)
            }),
            turns("Tail", &times, |time| {
                let up = 0.25 + gait.swing * 0.55;
                Quat::from_rotation_y((phase(time) * TAU).sin() * 0.10) * Quat::from_rotation_x(-up)
            }),
            turns("Tail end", &times, |time| {
                Quat::from_rotation_x((phase(time) * TAU * 2.0).sin() * 0.10 - gait.swing * 0.3)
            }),
        ];
        for ((end, side), lands) in HORSE_LEGS.into_iter().zip(gait.lands) {
            // From -1, where the hoof comes down in front, to 1, where it leaves the
            // ground behind, and how far it is on its way back to the front.
            let step = move |time: f32| -> (f32, f32) {
                let own = (phase(time) - lands).rem_euclid(1.0);
                if own < gait.stands {
                    return (own / gait.stands * 2.0 - 1.0, 0.0);
                }
                let back = (own - gait.stands) / (1.0 - gait.stands);
                ((back * PI).cos(), (back * PI).sin())
            };
            let front = end == "Front";
            leg_tracks(&mut tracks, end, side, &times, move |time| {
                let (along, up) = step(time);
                let swing = -along * gait.swing;
                let bends = gait.bends * up;
                match front {
                    true => [swing + bends * 0.35, -bends, -bends * 0.7],
                    false => [swing + bends * 0.10, bends * 0.55, -bends * 0.9],
                }
            });
        }
        all.push((gait.name.to_string(), AnimationClip::new(tracks)));
    }

    // Standing: it breathes, swishes its tail and looks around a little.
    let times: Vec<f32> = (0..=48).map(|step| step as f32 / 48.0 * 4.0).collect();
    let turn = |time: f32| time / 4.0 * TAU;
    let swish = |time: f32| (turn(time) * 3.0).sin() * (turn(time) * 0.5).sin().powi(2);
    let tail = |tracks: &mut Vec<Track>| {
        tracks.push(turns("Tail", &times, |time| {
            Quat::from_rotation_z(swish(time) * 0.30)
        }));
        tracks.push(turns("Tail end", &times, |time| {
            Quat::from_rotation_z(swish(time - 0.2) * 0.45)
        }));
    };
    let mut idle = vec![
        places("Body", &times, |time| {
            (body + Vec3::Y * (turn(time) * 2.0).sin() * 0.006) * scale
        }),
        turns("Neck", &times, |time| {
            Quat::from_rotation_y(turn(time).sin() * 0.09)
                * Quat::from_rotation_x((turn(time) * 2.0).sin() * 0.025)
        }),
        turns("Head", &times, |time| {
            Quat::from_rotation_y((turn(time) - 0.5).sin() * 0.10)
                * Quat::from_rotation_x((turn(time) * 2.0 + 0.7).sin() * 0.03)
        }),
    ];
    tail(&mut idle);
    all.push(("Idle".into(), AnimationClip::new(idle)));

    let mut graze = vec![
        turns("Body", &times, |_| Quat::from_rotation_x(-0.055)),
        turns("Neck", &times, |time| {
            Quat::from_rotation_y(turn(time).sin() * 0.12) * Quat::from_rotation_x(-1.62)
        }),
        turns("Head", &times, |time| {
            Quat::from_rotation_x(0.62 + (turn(time) * 6.0).sin() * 0.035)
        }),
    ];
    tail(&mut graze);
    for (side, ahead) in [("left", 0.24), ("right", -0.10)] {
        leg_tracks(&mut graze, "Front", side, &times, move |_| {
            [ahead + 0.055, 0.0, 0.0]
        });
    }
    all.push(("Graze".into(), AnimationClip::new(graze)));

    // It gathers its legs, stretches over the obstacle, and lands on its front legs.
    let times = moments(0.9);
    let bump = |time: f32, at: f32, wide: f32| {
        let far = ((time / 0.9 - at) / wide).abs().min(1.0);
        (far * PI).cos() * 0.5 + 0.5
    };
    let mut jump = vec![
        turns("Body", &times, |time| {
            Quat::from_rotation_x(bump(time, 0.22, 0.24) * 0.34 - bump(time, 0.72, 0.26) * 0.26)
        }),
        turns("Neck", &times, |time| {
            Quat::from_rotation_x(-0.30 * bump(time, 0.45, 0.45))
        }),
        turns("Tail", &times, |_| Quat::from_rotation_x(-0.6)),
    ];
    for (end, side) in HORSE_LEGS {
        let front = end == "Front";
        let late = if side == "left" { 0.0 } else { 0.04 };
        leg_tracks(&mut jump, end, side, &times, move |time| match front {
            true => {
                let tuck = bump(time, 0.34 + late, 0.34);
                let reach = bump(time, 0.80, 0.25);
                [0.95 * tuck + 0.45 * reach, -1.75 * tuck, -0.8 * tuck]
            }
            false => {
                let push = bump(time, 0.25 + late, 0.25);
                let tuck = bump(time, 0.68 + late, 0.32);
                [-0.75 * push + 0.35 * tuck, 0.9 * tuck, -0.9 * tuck]
            }
        });
    }
    all.push(("Jump".into(), AnimationClip::new(jump)));
    debug_assert!(all.iter().all(|(_, clip)| {
        let mut nodes = clip.tracks.iter();
        nodes.all(|track| horse::BONES.contains(&track.node.as_str()))
    }));
    all
}

/// How far the three parts of a leg are turned to the front.
fn leg_tracks(
    tracks: &mut Vec<Track>,
    end: &str,
    side: &str,
    times: &[f32],
    bent: impl Fn(f32) -> [f32; 3],
) {
    for (index, part) in ["leg", "shin", "hoof"].into_iter().enumerate() {
        tracks.push(turns(&format!("{end} {part} {side}"), times, |time| {
            Quat::from_rotation_x(bent(time)[index])
        }));
    }
}
