use std::sync::Arc;
use std::time::Instant;

use real_engine::glam::Vec3;
use real_engine::render::Mesh;

use crate::body::Body;
use crate::heat::{Hit, Melt, Nature};
use crate::shape::shape;

const STEP: f32 = 1.0 / 30.0;

fn ball(cells: u32) -> Melt {
    let body = Body::new(&Mesh::sphere(1.0), cells).expect("a ball has an inside");
    Melt::new(Arc::new(body), 7.0)
}

/// Holds a beam onto the front of the ball for some seconds.
fn burn(melt: &mut Melt, seconds: f32) {
    let nature = Nature::default();
    for _ in 0..(seconds / STEP) as u32 {
        let cells = &melt.body.grid;
        let ray = melt.ray(cells.cells_at(Vec3::Z * 3.0), Vec3::NEG_Z, 1000.0);
        if let Some((far, _)) = ray {
            let at = 3.0 - far * cells.cell;
            let hit = Hit {
                from: Vec3::Z * (at + 0.1),
                to: Vec3::Z * (at - 0.45),
                radius: 0.3,
                heat: 5.0 * STEP,
                end: 0.4,
                melt: 0.0,
            };
            melt.add(&hit, &nature);
        }
        melt.step(STEP, &nature);
    }
}

fn surface(melt: &Melt) -> (usize, f32) {
    let shapes = (0..melt.block_count()).map(|block| shape(melt, block, true));
    shapes.fold((0, 0.0), |(count, volume), shape| {
        let six: f32 = shape
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|three| {
                let at = |i: usize| Vec3::from(shape.vertices[three[i] as usize].position);
                at(0).dot(at(1).cross(at(2)))
            })
            .sum();
        (count + shape.indices.len() / 3, volume + six / 6.0)
    })
}

#[test]
fn a_whole_rock_looks_like_its_mesh() {
    for (mesh, volume) in [
        (Mesh::sphere(1.0), 4.0 / 3.0 * std::f32::consts::PI),
        (Mesh::cuboid(Vec3::new(2.0, 1.0, 1.5)), 3.0),
    ] {
        let body = Body::new(&mesh, 48).unwrap();
        for skin in &body.skin {
            assert_ne!(skin.triangle, u32::MAX);
        }
        let melt = Melt::new(Arc::new(body), 1.0);
        // Closed, facing outwards, and as large as before.
        let found = surface(&melt).1;
        assert!((found / volume - 1.0).abs() < 0.02, "{found} not {volume}");
    }
    assert!(Body::new(&Mesh::plane(2.0, 4), 32).is_none());
}

#[test]
fn a_beam_makes_a_crater_and_then_a_hole() {
    let mut melt = ball(48);
    let before = surface(&melt).1;
    burn(&mut melt, 3.0);
    let crater = melt.gone();
    assert!(crater > 0.005 && crater < 0.3, "{crater}");
    assert!(surface(&melt).1 < before);
    let ray = |melt: &Melt| {
        let from = melt.body.grid.cells_at(Vec3::Z * 3.0);
        melt.ray(from, Vec3::NEG_Z, 1000.0)
    };
    assert!(ray(&melt).is_some());
    let mut seconds = 3.0;
    while ray(&melt).is_some() && seconds < 60.0 {
        burn(&mut melt, 1.0);
        seconds += 1.0;
    }
    println!("through after {seconds} s, {:.3} gone", melt.gone());
    assert!(ray(&melt).is_none());

    // Cools down and rests, but stays scorched and glassy.
    let mut cooled = 0.0;
    while melt.is_hot() && cooled < 120.0 {
        melt.step(STEP, &Nature::default());
        cooled += STEP;
    }
    println!("cold after {cooled} s");
    assert!(!melt.is_hot());
    assert!(melt.heat.iter().all(|heat| *heat == 0.0));
    assert!(melt.scorch.iter().any(|scorch| *scorch > 0.5));
    assert!(melt.glass.iter().any(|glass| *glass > 0.5));
}

#[test]
fn lava_runs_down() {
    let heat_at = |dripping: f32, height: f32| {
        let mut melt = ball(48);
        let nature = Nature {
            dripping,
            ..Default::default()
        };
        let hit = Hit {
            from: Vec3::Z,
            to: Vec3::Z * 0.8,
            radius: 0.35,
            heat: 2.5,
            end: 1.0,
            melt: 0.0,
        };
        melt.add(&hit, &nature);
        for _ in 0..45 {
            melt.step(STEP, &nature);
        }
        let grid = &melt.body.grid;
        let row = (-20..=20).map(|x| Vec3::new(x as f32 * 0.02, height, 0.85));
        row.fold(0.0f32, |most, at| {
            most.max(grid.sample(&melt.heat, grid.cells_at(at)))
        })
    };
    assert!(heat_at(1.0, -0.4) > heat_at(1.0, 0.4) + 0.2);
    assert!(heat_at(1.0, -0.4) > heat_at(0.0, -0.4) + 0.2);
}

#[test]
fn pieces_in_the_air_go_away() {
    let mut melt = ball(32);
    // A shell around a small core.
    for index in 0..melt.density.len() {
        if (7.0..13.0).contains(&melt.body.depth[index]) {
            melt.density[index] = -1.0;
        }
    }
    melt.add(
        &Hit {
            from: Vec3::Z,
            to: Vec3::Z,
            radius: 0.1,
            heat: 0.0,
            end: 1.0,
            melt: 0.1,
        },
        &Nature::default(),
    );
    let crumbs = melt.drop_crumbs();
    assert_eq!(crumbs.len(), 1);
    assert!(melt.body.grid.place(crumbs[0]).length() < 0.1);
    assert!(melt.drop_crumbs().is_empty());
}

/// `cargo test -p real_melt --release -- --ignored --nocapture`
#[test]
#[ignore = "only measures"]
fn speed() {
    for cells in [32, 48, 64, 96] {
        let started = Instant::now();
        let mesh = Mesh::icosphere(1.0, 5);
        let body = Body::new(&mesh, cells).unwrap();
        let made = started.elapsed();
        let mut melt = Melt::new(Arc::new(body), 1.0);
        burn(&mut melt, 5.0);
        let started = Instant::now();
        for _ in 0..30 {
            melt.step(STEP, &Nature::default());
        }
        let step = started.elapsed() / 30;
        let started = Instant::now();
        let blocks = melt.changed.clone();
        for block in &blocks {
            shape(&melt, *block, true);
        }
        let shapes = started.elapsed();
        let started = Instant::now();
        melt.drop_crumbs();
        println!(
            "{cells} cells, {} triangles: made {made:?}, step {step:?}, {} blocks {shapes:?}, crumbs {:?}",
            mesh.indices.len() / 3, blocks.len(), started.elapsed()
        );
    }
}

#[test]
fn things_in_a_game_melt_and_come_back() {
    use crate::{gone, heat, is_hot, ray, restore, Carved, Heat, MeltPart, Meltable};
    use real_engine::prelude::*;
    let mut app = App::new();
    app.add_plugin(crate::plugin);
    let mesh = Mesh::cuboid(Vec3::ONE);
    let mesh = app.world.resource_mut::<Assets<Mesh>>().add(mesh);
    let material = Material::lit(Vec4::ONE);
    let material = app.world.resource_mut::<Assets<Material>>().add(material);
    // Two meters wide, turned, and half of it below another object.
    let parent = Transform::from_xyz(0.0, 1.0, 0.0).with_scale(Vec3::splat(2.0));
    let wall = app.world.spawn((Meltable::default(), parent)).id();
    let place = Transform::default().with_rotation(Quat::from_rotation_y(1.0));
    let shown = MeshRenderer { mesh, material };
    let block = app.world.spawn((shown, place, ChildOf(wall))).id();
    app.tick(1.0 / 60.0);

    let from = Vec3::new(0.0, 5.0, 0.0);
    let found = ray(&mut app.world, from, Vec3::NEG_Y, 100.0).expect("the wall is there");
    assert_eq!(found.entity, wall);
    assert!((found.at.y - 2.0).abs() < 0.05, "{found:?}");
    assert!(found.normal.y > 0.95, "{found:?}");
    assert!(ray(&mut app.world, from + Vec3::X * 3.0, Vec3::NEG_Y, 100.0).is_none());
    let far_away = Heat::ball(Vec3::new(9.0, 0.0, 0.0), 1.0, 3.0);
    assert!(!heat(&mut app.world, &far_away));
    assert_eq!(app.world.get::<MeshRenderer>(block).unwrap().mesh, mesh);

    let hole = Heat {
        to: Vec3::NEG_Y,
        melt: 3.0,
        ..Heat::ball(from, 0.5, 3.0)
    };
    assert!(heat(&mut app.world, &hole));
    for _ in 0..20 {
        app.tick(1.0 / 60.0);
    }
    let left = ray(&mut app.world, from, Vec3::NEG_Y, 100.0);
    assert!(left.is_none(), "{left:?}");
    let amount = gone(&mut app.world, wall);
    assert!(amount > 0.03 && amount < 0.4, "{amount}");
    assert!(is_hot(&mut app.world, Some(wall)));
    assert!(app.world.get::<Carved>(wall).is_some());
    let mut parts = app.world.query::<&MeltPart>();
    assert!(parts.iter(&app.world).count() > 1);
    assert_ne!(app.world.get::<MeshRenderer>(block).unwrap().mesh, mesh);

    restore(&mut app.world, Some(wall));
    app.tick(1.0 / 60.0);
    assert_eq!(app.world.get::<MeshRenderer>(block).unwrap().mesh, mesh);
    assert_eq!(parts.iter(&app.world).count(), 0);
    assert!(ray(&mut app.world, from, Vec3::NEG_Y, 100.0).is_some());
}
