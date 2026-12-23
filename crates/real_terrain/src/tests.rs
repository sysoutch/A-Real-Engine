use std::collections::HashMap;

use real_engine::glam::{IVec3, UVec3};
use real_engine::prelude::*;

use crate::{make, Brush, Form, Layer, Start, StartShape, Terrain, TerrainPart, Tool, Volume};

const SHAPES: [StartShape; 4] = [
    StartShape::Flat,
    StartShape::Hills,
    StartShape::Cliffs,
    StartShape::Arch,
];

fn small(shape: StartShape) -> Volume {
    make(&Start {
        shape,
        size: UVec3::new(3, 2, 3),
        ..Default::default()
    })
}

fn game(volume: Volume) -> App {
    let mut app = App::new();
    app.add_plugin(crate::plugin);
    let volume = app.world.resource_mut::<Assets<Volume>>().add(volume);
    let material = app
        .world
        .resource_mut::<Assets<Material>>()
        .add(Material::terrain());
    app.world.spawn(Terrain::new(volume, material));
    app.tick(1.0 / 60.0);
    app
}

/// Counts the sides of triangles that have no neighbor, over all blocks at once.
fn open_sides(app: &mut App) -> usize {
    let mut sides: HashMap<[[i32; 3]; 2], i32> = HashMap::new();
    let mut parts = app.world.query::<(&TerrainPart, &Transform)>();
    for (part, transform) in parts.iter(&app.world) {
        let key = |index: u32| {
            let at = part.shape.vertices[index as usize].position;
            let at = Vec3::from(at) + transform.translation;
            (at * 512.0).round().as_ivec3().to_array()
        };
        for triangle in part.shape.indices.chunks(3) {
            let corners = [key(triangle[0]), key(triangle[1]), key(triangle[2])];
            for i in 0..3 {
                let (a, b) = (corners[i], corners[(i + 1) % 3]);
                if a == b {
                    continue;
                }
                if a < b {
                    *sides.entry([a, b]).or_default() += 1;
                } else {
                    *sides.entry([b, a]).or_default() -= 1;
                }
            }
        }
    }
    // The ground has no underside, so its lowest rim is open.
    let lowest = sides.keys().map(|side| side[0][1]).min().unwrap_or(0);
    let is_rim = |side: &[[i32; 3]; 2]| side.iter().all(|at| at[1] < lowest + 512);
    sides
        .iter()
        .filter(|(side, count)| **count != 0 && !is_rim(side))
        .count()
}

#[test]
fn files_bring_the_same_ground_back() {
    for shape in SHAPES {
        let volume = small(shape);
        let bytes = volume.to_bytes();
        assert!(volume == Volume::from_bytes(&bytes).unwrap(), "{shape:?}");
        assert!(bytes.len() < 400_000, "{shape:?} takes {}", bytes.len());
        assert!(Volume::from_bytes(&bytes[..bytes.len() / 2]).is_err());
    }
    assert!(Volume::from_bytes(b"nothing").is_err());
}

#[test]
fn changes_are_kept_apart_from_the_ground() {
    let before = small(StartShape::Hills);
    let mut after = before.clone();
    let at = Vec3::new(1.0, 1.0, 2.0);
    after.dig(&Form::Ball { at, radius: 3.0 }, 0.5).unwrap();
    let changes = after.changes_since(&before);
    assert!(changes.len() < 60_000, "{}", changes.len());
    assert!(before.with_changes(&changes).unwrap() == after);
    assert!(before.with_changes("g1:!").is_err());
}

#[test]
fn every_tool_changes_something() {
    let ground = small(StartShape::Hills);
    let top = ground.floor_below(Vec3::new(2.0, 40.0, 2.0)).unwrap();
    for tool in [
        Tool::Add,
        Tool::Dig,
        Tool::Smooth,
        Tool::Flatten,
        Tool::Paint,
    ] {
        let mut volume = ground.clone();
        let brush = Brush {
            tool,
            at: Vec3::new(2.0, top, 2.0),
            radius: 3.0,
            strength: 1.0,
            layer: Layer::Sand,
            level: top + 1.0,
        };
        for _ in 0..30 {
            volume.brush(&brush, 1.0 / 60.0);
        }
        let now = volume.floor_below(Vec3::new(2.0, 40.0, 2.0)).unwrap();
        match tool {
            Tool::Add => assert!(now > top + 0.3, "{now} from {top}"),
            Tool::Dig => assert!(now < top - 0.3, "{now} from {top}"),
            Tool::Paint => {
                assert_eq!(volume.layer_at(Vec3::new(2.0, top - 0.1, 2.0)), Layer::Sand)
            }
            _ => assert!(volume != ground, "{tool:?}"),
        }
    }
}

#[test]
fn the_skin_has_no_gaps() {
    for shape in SHAPES {
        let mut app = game(small(shape));
        assert_eq!(open_sides(&mut app), 0, "{shape:?}");
        let mut around = Vec3::new(0.3, 2.0, 0.2);
        for step in 0..6 {
            crate::dig(
                &mut app.world,
                &Form::Ball {
                    at: around,
                    radius: 2.2,
                },
                0.6,
            );
            around += Vec3::new(2.3, -0.4, 1.9 - step as f32);
        }
        app.tick(1.0 / 60.0);
        for _ in 0..30 {
            app.tick(1.0 / 60.0);
        }
        assert_eq!(open_sides(&mut app), 0, "{shape:?} after digging");
    }
}

#[test]
fn triangles_face_out_of_the_ground() {
    let mut app = game(small(StartShape::Arch));
    let mut parts = app.world.query::<&TerrainPart>();
    let (mut right, mut wrong) = (0, 0);
    for part in parts.iter(&app.world) {
        for triangle in part.shape.indices.chunks(3) {
            let corner = |i: usize| &part.shape.vertices[triangle[i] as usize];
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(corner(i).position));
            let normal: Vec3 = (0..3).map(|i| Vec3::from(corner(i).normal)).sum();
            if (b - a).cross(c - a).dot(normal) >= 0.0 {
                right += 1;
            } else {
                wrong += 1;
            }
        }
    }
    assert!(right > 1000 && wrong * 200 < right, "{wrong} of {right}");
}

#[test]
fn what_was_dug_can_be_restored() {
    let mut app = game(small(StartShape::Flat));
    let at = Vec3::new(0.0, -1.0, 0.0);
    assert!(crate::is_solid(&mut app.world, at));
    let amount = crate::dig(&mut app.world, &Form::Ball { at, radius: 1.5 }, 0.0);
    assert!(amount > 5.0 && amount < 16.0, "{amount}");
    let saved = crate::changes(&mut app.world);
    crate::forget_changes(&mut app.world);
    assert!(crate::is_solid(&mut app.world, at));
    crate::restore(&mut app.world, &saved).unwrap();
    assert!(!crate::is_solid(&mut app.world, at));
}

/// `cargo test --release -p real_terrain -- --ignored --nocapture speed`
#[test]
#[ignore = "only measures"]
fn speed() {
    for shape in SHAPES {
        let start = std::time::Instant::now();
        let volume = make(&Start {
            shape,
            ..Default::default()
        });
        let made = start.elapsed();
        let memory = volume.memory();
        let start = std::time::Instant::now();
        let bytes = volume.to_bytes();
        let packed = start.elapsed();
        let start = std::time::Instant::now();
        Volume::from_bytes(&bytes).unwrap();
        let unpacked = start.elapsed();
        let start = std::time::Instant::now();
        let mut app = game(volume);
        println!(
            "{shape:?}: made in {made:?}, {} KB of memory, {} KB as a file ({packed:?}, {unpacked:?}), shown in {:?}",
            memory / 1024,
            bytes.len() / 1024,
            start.elapsed()
        );
        let (mut worst, mut sum) = (0.0f64, 0.0);
        for step in 0..60 {
            let at = Vec3::new(step as f32 * 0.4 - 12.0, 0.0, 3.0);
            let start = std::time::Instant::now();
            crate::dig(&mut app.world, &Form::Ball { at, radius: 1.6 }, 0.5);
            app.tick(1.0 / 60.0);
            let took = start.elapsed().as_secs_f64() * 1000.0;
            worst = worst.max(took);
            sum += took;
        }
        println!(
            "  digging: {:.2} ms a frame, {worst:.2} at most",
            sum / 60.0
        );
    }
}

/// Blocks far away are simpler, so what they share with others has to stay.
#[test]
fn simpler_blocks_keep_their_borders() {
    let volume = small(StartShape::Arch);
    for block in [
        IVec3::new(1, 0, 1),
        IVec3::new(0, 0, 1),
        IVec3::new(1, 1, 1),
    ] {
        let shape = crate::mesher::shape(&volume, block);
        let fine = shape.mesh();
        // Sides without a neighbor are where the next block goes on.
        let border = |mesh: &Mesh| {
            let mut sides: HashMap<[[u32; 3]; 2], i32> = HashMap::new();
            for corners in mesh.indices.chunks(3) {
                let key = |i: usize| {
                    mesh.vertices[corners[i % 3] as usize]
                        .position
                        .map(f32::to_bits)
                };
                for i in 0..3 {
                    let (a, b) = (key(i), key(i + 1));
                    let (side, way) = if a < b { ([a, b], 1) } else { ([b, a], -1) };
                    *sides.entry(side).or_default() += way;
                }
            }
            sides.retain(|side, count| *count != 0 && side[0] != side[1]);
            sides
        };
        for step in [2, 4] {
            let simple = shape.simpler(step);
            assert!(border(&fine) == border(&simple), "{block} at {step}");
            assert!(simple.indices.len() * 3 < fine.indices.len() * 2);
        }
    }
}
