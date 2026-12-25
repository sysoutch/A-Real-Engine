use super::*;
use real_engine::render::Road;
use real_particles::ParticleEmitter;

fn app() -> App {
    let mut app = App::new();
    app.insert_resource(real_audio::Audio::silent());
    app.add_plugin(crate::plugin);
    app
}

fn ground(app: &mut App, material: Material) -> Entity {
    let mesh = Mesh::plane(20.0, 4);
    let mesh = app.world.resource_mut::<Assets<Mesh>>().add(mesh);
    let mut materials = app.world.resource_mut::<Assets<Material>>();
    let material = materials.add(material);
    app.world.spawn(MeshRenderer { mesh, material }).id()
}

/// Walks along X for a second and says how many prints and puffs there are.
fn walk(app: &mut App, walker: Entity, speed: f32) -> (usize, usize) {
    let mut puffs = std::collections::HashSet::new();
    for _ in 0..50 {
        let mut place = app.world.get_mut::<Transform>(walker).unwrap();
        place.translation.x += speed * 0.02;
        app.tick(0.02);
        let mut new = app.world.query_filtered::<Entity, With<ParticleEmitter>>();
        puffs.extend(new.iter(&app.world));
    }
    let mut prints = app.world.query::<&Print>();
    (prints.iter(&app.world).count(), puffs.len())
}

#[test]
fn every_ground_takes_a_foot_in_its_own_way() {
    let sand = Vec4::new(0.6, 0.48, 0.23, 1.0);
    for (material, kind, marks, dusty) in [
        (Material::snow_ice(), StepGround::Snow, true, true),
        (
            Material::lit(sand).metallic_roughness(0.0, 0.95),
            StepGround::Sand,
            true,
            true,
        ),
        (Material::lit(Vec4::ONE), StepGround::Hard, false, false),
        (Material::ground(), StepGround::Grass, true, true),
        (Material::water(), StepGround::Water, false, true),
    ] {
        let mut app = app();
        let under = ground(&mut app, material);
        let height = if kind == StepGround::Water { -0.3 } else { 0.0 };
        let below = Vec3::new(1.0, height, 1.0);
        let found = ground::below(&mut app.world, &mut Boxes::default(), below, under);
        // The ground itself does not count for whoever is part of it.
        assert!(found.is_none() || kind == StepGround::Water);
        let walker = app
            .world
            .spawn((Footsteps::default(), Transform::from_xyz(0.0, height, 0.0)));
        let walker = walker.id();
        let found = ground::below(&mut app.world, &mut Boxes::default(), below, walker);
        assert_eq!(found.unwrap().kind, kind);
        let (prints, puffs) = walk(&mut app, walker, 5.0);
        assert_eq!(prints > 3, marks, "{kind:?} {prints}");
        assert_eq!(puffs > 3, dusty, "{kind:?} {puffs}");
    }
}

#[test]
fn prints_ride_along_and_fade_and_paths_count() {
    let mut app = app();
    let floe = ground(&mut app, Material::snow_ice());
    let walker = app.world.spawn(Footsteps::default()).id();
    let (prints, _) = walk(&mut app, walker, 4.0);
    assert!(prints > 2);
    let mut marks = app.world.query::<(&Print, &ChildOf)>();
    assert!(marks.iter(&app.world).all(|(_, on)| on.parent() == floe));
    // Both move the same way: nobody walks.
    for _ in 0..100 {
        for entity in [floe, walker] {
            let mut place = app.world.get_mut::<Transform>(entity).unwrap();
            place.translation.z += 0.05;
        }
        app.tick(0.02);
    }
    assert_eq!(app.world.query::<&Print>().iter(&app.world).count(), prints);
    for _ in 0..200 {
        app.tick(0.1);
    }
    assert_eq!(app.world.query::<&Print>().iter(&app.world).count(), 0);

    app.world.spawn(real_paths::Pathway {
        surface: Road::Asphalt,
        ..Default::default()
    });
    app.tick(0.02);
    let at = Vec3::new(-6.0, 0.0, 5.0);
    let mut below = |at| ground::below(&mut app.world, &mut Boxes::default(), at, walker);
    assert_eq!(below(at).unwrap().kind, StepGround::Snow);
    assert_eq!(below(Vec3::ZERO).unwrap().kind, StepGround::Hard);
}

#[test]
fn flat_ground_gives_its_color_to_the_dust() {
    let mut app = app();
    let green = Vec4::new(0.1, 0.4, 0.05, 1.0);
    let sprite = Sprite {
        color: green,
        size: Vec2::new(40.0, 2.0),
        ..Default::default()
    };
    app.world.spawn((
        sprite,
        Transform::from_xyz(0.0, -1.5, 0.0),
        Dimension::D2,
        Collider::rect(Vec2::new(40.0, 2.0)),
    ));
    let walker = (Footsteps::default(), Collider::circle(0.5), Dimension::D2);
    let walker = app
        .world
        .spawn((walker, Transform::from_xyz(0.0, 0.0, 1.0)));
    let walker = walker.id();
    let feet = Vec3::new(0.0, -0.5, 1.0);
    app.tick(0.02);
    let found = ground::below_2d(&mut app.world, feet, walker).unwrap();
    assert_eq!(found.kind, StepGround::Grass);
    assert!(found.color.distance(green.truncate()) < 0.01);
    let (prints, puffs) = walk(&mut app, walker, 6.0);
    assert!(prints == 0 && puffs > 3, "{puffs}");
}

#[test]
fn toppings_are_the_ground_that_they_show() {
    use real_props::{Body, Prop, PropKind, Topping};
    for low in [false, true] {
        let mut app = app();
        app.add_plugin(real_props::plugin);
        if low {
            app.world.insert_resource(ArtStyle::LowPoly);
        }
        let mut wrong = Vec::new();
        for (kind, body, top, wanted) in [
            (
                PropKind::Block,
                Body::Bricks,
                Topping::Grass,
                StepGround::Grass,
            ),
            (
                PropKind::Block,
                Body::Bricks,
                Topping::Moss,
                StepGround::Grass,
            ),
            (
                PropKind::Block,
                Body::Earth,
                Topping::Snow,
                StepGround::Snow,
            ),
            (
                PropKind::Block,
                Body::Bricks,
                Topping::Sand,
                StepGround::Sand,
            ),
            (
                PropKind::Block,
                Body::Bricks,
                Topping::Earth,
                StepGround::Earth,
            ),
            (
                PropKind::Block,
                Body::Bricks,
                Topping::Leaves,
                StepGround::Earth,
            ),
            (PropKind::Block, Body::Wood, Topping::Ice, StepGround::Ice),
            (
                PropKind::Block,
                Body::Bricks,
                Topping::Lava,
                StepGround::Hard,
            ),
            (
                PropKind::Block,
                Body::Bricks,
                Topping::Slabs,
                StepGround::Hard,
            ),
            (
                PropKind::Block,
                Body::Bricks,
                Topping::Planks,
                StepGround::Hard,
            ),
            (
                PropKind::Block,
                Body::Stone,
                Topping::Bare,
                StepGround::Hard,
            ),
            (
                PropKind::Block,
                Body::Earth,
                Topping::Bare,
                StepGround::Earth,
            ),
            (
                PropKind::IceBlock,
                Body::Ice,
                Topping::Bare,
                StepGround::Ice,
            ),
            (
                PropKind::Rock,
                Body::Bricks,
                Topping::Snow,
                StepGround::Snow,
            ),
            (
                PropKind::Jetty,
                Body::Bricks,
                Topping::Bare,
                StepGround::Hard,
            ),
            (
                PropKind::Jetty,
                Body::Bricks,
                Topping::Sand,
                StepGround::Sand,
            ),
            (
                PropKind::Raft,
                Body::Bricks,
                Topping::Grass,
                StepGround::Grass,
            ),
        ] {
            let usual = Prop::of(kind);
            let prop = Prop {
                body,
                tufts: 0.0,
                ..usual.topped(top)
            };
            let thing = app.world.spawn((prop, Transform::default())).id();
            app.world.flush();
            let foot = Vec3::new(0.03, prop.size.y, 0.05);
            let found = ground::below(
                &mut app.world,
                &mut Boxes::default(),
                foot,
                Entity::PLACEHOLDER,
            );
            let found = found.map(|found| found.kind);
            if found != Some(wanted) {
                wrong.push(format!("{kind:?} {body:?} {top:?}: {found:?}"));
            }
            app.world.despawn(thing);
        }
        assert!(wrong.is_empty(), "low {low}: {wrong:#?}");
    }
    // The same saved as a model.
    for (top, wanted) in [
        (Topping::Grass, StepGround::Grass),
        (Topping::Snow, StepGround::Snow),
        (Topping::Sand, StepGround::Sand),
    ] {
        let mut app = app();
        let color = top.color().extend(1.0);
        let saved = Material::lit(color).metallic_roughness(0.0, 0.92);
        ground(&mut app, saved);
        let found = ground::below(
            &mut app.world,
            &mut Boxes::default(),
            Vec3::new(1.0, 0.0, 1.0),
            Entity::PLACEHOLDER,
        );
        assert_eq!(found.unwrap().kind, wanted, "{top:?}");
    }
}
