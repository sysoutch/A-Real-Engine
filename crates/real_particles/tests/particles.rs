use real_engine::prelude::*;
use real_particles::{
    plugin, presets, Burst, EmitterSettings, Flipbook, FlipbookPlay, ParticleEmitter, Picture,
    Shape, Space,
};

fn app_with(settings: EmitterSettings, transform: Transform) -> (App, Entity) {
    let mut app = App::new();
    app.add_plugin(plugin);
    let entity = app
        .world
        .spawn((ParticleEmitter::new(settings), transform))
        .id();
    (app, entity)
}

fn positions(app: &App) -> Vec<Vec3> {
    let billboards = &app.world.resource::<Billboards>().0;
    billboards.iter().map(|b| b.position).collect()
}

fn count(app: &App) -> usize {
    app.world.resource::<Billboards>().0.len()
}

/// Particles that stay where they appear and live for a long time.
fn still() -> EmitterSettings {
    EmitterSettings {
        speed: 0.0.into(),
        lifetime: 100.0.into(),
        ..Default::default()
    }
}

#[test]
fn rate_does_not_depend_on_the_frame_rate() {
    for frames in [4, 7, 50, 333] {
        let settings = EmitterSettings {
            rate: 100.0,
            duration: 0.3,
            ..still()
        };
        let (mut app, _) = app_with(settings, Transform::default());
        for _ in 0..frames {
            app.tick(1.0 / frames as f32);
        }
        assert!(
            (99..=101).contains(&count(&app)),
            "{frames}: {}",
            count(&app)
        );
    }
}

#[test]
fn bursts_fire_once_per_cycle_and_respect_the_maximum() {
    let settings = EmitterSettings {
        rate: 0.0,
        bursts: vec![
            Burst {
                time: 0.0,
                count: 3,
            },
            Burst {
                time: 0.1,
                count: 2,
            },
        ],
        duration: 0.5,
        max_particles: 9,
        ..still()
    };
    let (mut app, _) = app_with(settings, Transform::default());
    let mut counts = Vec::new();
    for _ in 0..6 {
        app.tick(0.2);
        counts.push(count(&app));
    }
    assert_eq!(counts, [5, 5, 9, 9, 9, 9]);
}

#[test]
fn finished_emitters_despawn_after_their_last_particle() {
    let settings = EmitterSettings {
        bursts: vec![Burst {
            time: 0.0,
            count: 5,
        }],
        duration: 0.1,
        lifetime: 0.5.into(),
        ..EmitterSettings::default().once()
    };
    let (mut app, entity) = app_with(settings, Transform::default());
    app.tick(0.2);
    app.tick(0.2);
    assert!(count(&app) > 0 && app.world.get_entity(entity).is_ok());
    app.tick(0.2);
    app.tick(0.2);
    assert!(count(&app) == 0 && app.world.get_entity(entity).is_err());
}

#[test]
fn restart_repeats_the_same_particles_and_stop_lets_them_finish() {
    let settings = EmitterSettings {
        seed: Some(3),
        turbulence: 1.0,
        ..presets::fire()
    };
    let (mut app, entity) = app_with(settings, Transform::default());
    let play = |app: &mut App| {
        for _ in 0..10 {
            app.tick(0.03);
        }
        positions(app)
    };
    let first = play(&mut app);
    app.world
        .get_mut::<ParticleEmitter>(entity)
        .unwrap()
        .restart();
    assert!(!first.is_empty());
    assert_eq!(first, play(&mut app));

    app.world.get_mut::<ParticleEmitter>(entity).unwrap().stop();
    app.tick(0.01);
    assert!(count(&app) > 0);
    for _ in 0..10 {
        app.tick(0.2);
    }
    assert_eq!(count(&app), 0);
}

#[test]
fn only_local_particles_follow_the_emitter() {
    for (space, expected) in [(Space::Local, 5.0), (Space::World, 0.0)] {
        let settings = EmitterSettings {
            rate: 0.0,
            bursts: vec![Burst {
                time: 0.0,
                count: 1,
            }],
            looping: false,
            space,
            ..still()
        };
        let (mut app, entity) = app_with(settings, Transform::default());
        app.tick(0.1);
        app.world
            .get_mut::<Transform>(entity)
            .unwrap()
            .translation
            .x = 5.0;
        app.tick(0.1);
        assert_eq!(positions(&app), [Vec3::new(expected, 0.0, 0.0)]);
    }
}

#[test]
fn flat_particles_stay_at_the_emitters_z() {
    for shape in [
        Shape::Point,
        Shape::Circle { radius: 1.0 },
        Shape::Sphere { radius: 1.0 },
        Shape::Box { size: Vec3::ONE },
        Shape::Cone {
            angle: 1.0,
            radius: 1.0,
        },
    ] {
        for space in [Space::World, Space::Local] {
            let settings = EmitterSettings {
                shape,
                space,
                gravity: Vec3::ONE,
                turbulence: 2.0,
                ..Default::default()
            };
            let (mut app, _) = app_with(settings.in_2d(), Transform::from_xyz(1.0, 2.0, 4.0));
            for _ in 0..5 {
                app.tick(0.1);
            }
            assert!(count(&app) > 0);
            assert!(positions(&app).iter().all(|p| p.z == 4.0), "{shape:?}");
        }
    }
}

#[test]
fn flipbook_plays_every_frame_in_order() {
    let settings = EmitterSettings {
        rate: 0.0,
        bursts: vec![Burst {
            time: 0.0,
            count: 1,
        }],
        looping: false,
        lifetime: 1.0.into(),
        flipbook: Some(Flipbook {
            columns: 2,
            rows: 2,
            play: FlipbookPlay::OverLifetime,
        }),
        ..Default::default()
    };
    let (mut app, _) = app_with(settings, Transform::default());
    let mut corners = Vec::new();
    app.tick(0.125);
    for _ in 0..4 {
        let region = app.world.resource::<Billboards>().0[0].region;
        corners.push((region.x, region.y));
        app.tick(0.25);
    }
    assert_eq!(corners, [(0.0, 0.0), (0.5, 0.0), (0.0, 0.5), (0.5, 0.5)]);
}

#[test]
fn presets_survive_saving_and_missing_fields_use_defaults() {
    for (name, preset) in presets::ALL {
        let emitter = ParticleEmitter::new(preset());
        let text = ron::to_string(&emitter).unwrap();
        let loaded: ParticleEmitter = ron::from_str(&text).unwrap();
        assert_eq!(loaded.settings, preset(), "{name}");
    }
    let partial: ParticleEmitter = ron::from_str("(rate: 5.0)").unwrap();
    assert_eq!(partial.settings.rate, 5.0);
    assert_eq!(partial.settings.duration, 1.0);
}

#[test]
fn emitters_use_the_final_transform_of_their_parent() {
    let settings = EmitterSettings {
        space: Space::Local,
        ..still()
    };
    let (mut app, emitter) = app_with(settings, Transform::from_xyz(0.0, 3.0, 0.0));
    let parent = app.world.spawn(Transform::default()).id();
    app.world.entity_mut(emitter).insert(ChildOf(parent));
    app.add_systems(
        Stage::Update,
        |mut parents: Query<&mut Transform, Without<ChildOf>>| {
            for mut transform in &mut parents {
                transform.translation.x += 1.0;
            }
        },
    );
    for frame in 1..=5 {
        app.tick(0.1);
        let expected = Vec3::new(frame as f32, 3.0, 0.0);
        assert!(count(&app) > 0);
        assert!(positions(&app).iter().all(|p| *p == expected));
    }
}

#[test]
fn particles_differ_in_picture_and_tint() {
    let red = Vec4::new(1.0, 0.0, 0.0, 1.0);
    let blue = Vec4::new(0.0, 0.0, 1.0, 1.0);
    let settings = EmitterSettings {
        rate: 200.0,
        picture: Picture::Cloud,
        tints: vec![red, blue],
        soft: 0.5,
        ..still()
    };
    let (mut app, _) = app_with(settings, Transform::default().with_scale(Vec3::splat(2.0)));
    app.tick(0.5);
    let billboards = &app.world.resource::<Billboards>().0;
    for tint in [red, blue] {
        assert!(billboards.iter().any(|b| b.color == tint));
    }
    let left = |b: &Billboard| b.region.x.min(b.region.z);
    assert!(billboards.iter().any(|b| left(b) == 0.0));
    assert!(billboards.iter().any(|b| left(b) == 0.5));
    // Larger effects end more softly.
    assert!(billboards.iter().all(|b| b.soft == 1.0));
}
