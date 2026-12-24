//! Pictures of tiny scenes. They need a graphics card, and pass without one.

use super::*;
use crate::prelude::*;

const SIZE: u32 = 128;

/// A dark world, looked at from the front.
fn world(look: Look) -> App {
    let mut app = App::new();
    app.insert_resource(Environment {
        look,
        sky: Vec4::new(0.01, 0.01, 0.01, 0.0),
        horizon: Vec4::new(0.01, 0.01, 0.01, 0.0),
        ..Environment::default()
    });
    app.world.spawn((
        Camera::perspective(),
        Transform::from_xyz(0.0, 0.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    app
}

/// Puts a square of this size in meters into the middle.
fn square(app: &mut App, size: f32, material: Material) {
    let mesh = app
        .world
        .resource_mut::<Assets<Mesh>>()
        .add(Mesh::cuboid(Vec3::new(size, size, 0.1)));
    let material = app.world.resource_mut::<Assets<Material>>().add(material);
    app.world
        .spawn((MeshRenderer { mesh, material }, Transform::default()));
}

fn plain(color: Vec3) -> Material {
    Material {
        unlit: true,
        ..Material::lit(color.extend(1.0))
    }
}

fn lamp(light: f32) -> Material {
    Material {
        emissive: Vec3::splat(light),
        ..Material::lit(Vec4::new(0.0, 0.0, 0.0, 1.0))
    }
}

fn renderer(srgb: bool) -> Option<Renderer> {
    pollster::block_on(Renderer::headless(srgb)).ok()
}

fn picture(renderer: &mut Renderer, app: &mut App) -> Image {
    app.update_transforms();
    renderer.capture(&mut app.world, SIZE, SIZE).unwrap()
}

/// How bright a pixel is, 0 to 255 per color.
fn pixel(image: &Image, x: u32, y: u32) -> [i32; 3] {
    let at = ((y * SIZE + x) * 4) as usize;
    [0, 1, 2].map(|k| image.rgba[at + k] as i32)
}

fn glowing(strength: f32) -> Look {
    Look {
        bloom: strength,
        bloom_threshold: 0.6,
        ..Look::default()
    }
}

#[test]
fn colors_without_light_stay_the_same_with_true_light() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    // Colors are light, which screens want as numbers of another scale.
    let color = Vec3::new(0.2, 0.55, 0.9);
    for look in [Look::default(), glowing(0.001)] {
        let mut app = world(look);
        square(&mut app, 4.0, plain(color));
        let image = picture(&mut renderer, &mut app);
        let shown = pixel(&image, SIZE / 2, SIZE / 2);
        let expected = color
            .to_array()
            .map(|c| ((1.055 * c.powf(1.0 / 2.4) - 0.055) * 255.0).round() as i32);
        for (a, b) in shown.into_iter().zip(expected) {
            assert!((a - b).abs() <= 2, "{shown:?} instead of {expected:?}");
        }
    }
}

#[test]
fn brighter_lamps_glow_more() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let mut beside = |material| {
        let mut app = world(glowing(0.5));
        square(&mut app, 0.8, material);
        let image = picture(&mut renderer, &mut app);
        // Just next to the square, which is about nine pixels wide.
        pixel(&image, SIZE / 2 + 9, SIZE / 2)[0]
    };
    let paper = beside(plain(Vec3::ONE));
    let weak = beside(lamp(9.0));
    let strong = beside(lamp(30.0));
    assert!(weak > paper + 5, "lamp {weak}, white paper {paper}");
    assert!(strong > weak + 5, "strong lamp {strong}, weak lamp {weak}");
}

#[test]
fn both_kinds_of_screens_show_the_same() {
    let (Some(mut plain_screen), Some(mut srgb)) = (renderer(false), renderer(true)) else {
        return;
    };
    for look in [Look::default(), glowing(0.3)] {
        let mut app = world(look);
        square(&mut app, 1.5, lamp(1.0));
        let one = picture(&mut plain_screen, &mut app);
        let other = picture(&mut srgb, &mut app);
        // Not the edge of the square, which each kind smooths in its own
        // way. The sky has a little noise.
        for x in (0..SIZE).step_by(8).filter(|x| *x != 72) {
            let (a, b) = (pixel(&one, x, SIZE / 2), pixel(&other, x, SIZE / 2));
            for (a, b) in a.into_iter().zip(b) {
                assert!((a - b).abs() <= 6, "at {x}: {a} and {b}, {look:?}");
            }
        }
    }
}

#[test]
fn kept_shadows_look_like_new_ones() {
    let (Some(mut one), Some(mut other)) = (renderer(false), renderer(false)) else {
        return;
    };
    let mut app = world(Look::default());
    app.world.spawn((
        DirectionalLight::default(),
        Transform::default().looking_at(Vec3::new(-0.5, -0.7, -0.4), Vec3::Y),
    ));
    let mut place = |size: Vec3, at: Vec3| {
        let world = &mut app.world;
        let mesh = world.resource_mut::<Assets<Mesh>>().add(Mesh::cuboid(size));
        let material = world
            .resource_mut::<Assets<Material>>()
            .add(Material::lit(Vec4::ONE));
        let place = Transform::from_translation(at);
        world.spawn((MeshRenderer { mesh, material }, place)).id()
    };
    place(Vec3::new(60.0, 0.2, 60.0), Vec3::new(0.0, -2.0, 0.0));
    place(Vec3::ONE, Vec3::new(1.0, -1.0, 2.0));
    let moving = place(Vec3::ONE, Vec3::new(-2.0, 0.0, 3.0));
    let mut draws = 0;
    for step in 0..60 {
        // It moves, stands for a while, goes on, and is gone.
        if step < 20 || (40..50).contains(&step) {
            let mut place = app.world.get_mut::<Transform>(moving).unwrap();
            place.translation.x += 0.1;
        }
        if step == 50 {
            app.world.despawn(moving);
        }
        app.world.insert_resource(Culling::default());
        let kept = picture(&mut one, &mut app);
        draws = app.world.resource::<FrameStats>().draws;
        app.world.insert_resource(Culling {
            shadows: false,
            ..Default::default()
        });
        let anew = picture(&mut other, &mut app);
        assert!(kept.rgba == anew.rgba, "different at step {step}");
    }
    let without = app.world.resource::<FrameStats>().draws;
    assert!(
        draws < without,
        "{draws} calls with kept shadows, {without} without"
    );
}

#[test]
fn shadows_do_not_crawl_when_the_camera_moves() {
    let (Some(mut one), Some(mut other)) = (renderer(false), renderer(false)) else {
        return;
    };
    let mut app = world(Look::default());
    app.world.spawn((
        DirectionalLight::default(),
        Transform::default().looking_at(Vec3::new(-0.5, -0.7, -0.4), Vec3::Y),
    ));
    let mut place = |size: Vec3, at: Vec3| {
        let world = &mut app.world;
        let mesh = world.resource_mut::<Assets<Mesh>>().add(Mesh::cuboid(size));
        let material = world
            .resource_mut::<Assets<Material>>()
            .add(Material::lit(Vec4::ONE));
        world.spawn((
            MeshRenderer { mesh, material },
            Transform::from_translation(at),
        ));
    };
    place(Vec3::new(300.0, 0.2, 300.0), Vec3::new(0.0, -2.0, 0.0));
    for index in 0..60 {
        let at = Vec3::new((index % 6) as f32 * 4.0 - 10.0, -1.0, 8.0 - index as f32);
        place(Vec3::new(0.5, 2.0, 0.5), at);
    }
    // Both cameras get to the same place, from two sides. Their shadow maps lie
    // elsewhere then, and the picture must not show it.
    let mut cameras = app.world.query::<(&Camera, &mut Transform)>();
    let mut arrive = |renderer: &mut Renderer, from: f32| {
        for step in (0..20).rev() {
            let (_, mut place) = cameras.single_mut(&mut app.world).unwrap();
            place.translation = Vec3::new(from * step as f32, 1.0, 10.0);
            if step == 0 {
                return picture(renderer, &mut app);
            }
            picture(renderer, &mut app);
        }
        unreachable!()
    };
    let (left, right) = (arrive(&mut one, -0.13), arrive(&mut other, 0.17));
    let apart = |x: u32, y: u32| (pixel(&left, x, y)[0] - pixel(&right, x, y)[0]).abs();
    let all = (0..SIZE).flat_map(|y| (0..SIZE).map(move |x| (x, y)));
    let changed = all.filter(|&(x, y)| apart(x, y) > 12).count();
    println!("{changed} of {} pixels", SIZE * SIZE);
    assert!(changed < 80, "{changed} pixels changed");
}

/// Thin posts fit between two steps of a mirrored ray that goes across them.
/// Pixels must not take turns in finding and missing them. With a random start
/// for every pixel, 213 of them stuck out here.
#[test]
fn mirror_images_of_thin_things_have_no_dots() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let mut app = world(Look::default());
    app.world.resource_mut::<Quality>().level = QualityLevel::Ultra;
    let mut environment = app.world.resource_mut::<Environment>();
    environment.reflections = true;
    environment.ambient_occlusion = 0.0;
    let mut put = |size: Vec3, at: Transform, material: Material| {
        let mesh = app.world.resource_mut::<Assets<Mesh>>();
        let mesh = mesh.into_inner().add(Mesh::cuboid(size));
        let materials = app.world.resource_mut::<Assets<Material>>();
        let material = materials.into_inner().add(material);
        app.world.spawn((MeshRenderer { mesh, material }, at));
    };
    // A mirror that is seen from the side, and a fence in front of it.
    let mirror = Material {
        params: Vec4::new(1.0, 0.05, 0.0, 0.0),
        extra: Vec4::new(1.0, 0.0, 0.0, 0.0),
        ..Material::lit(Vec4::new(0.0, 0.0, 0.0, 1.0))
    };
    let wall = Transform::from_xyz(2.5, 0.0, 0.0).with_rotation(Quat::from_rotation_y(-1.2));
    put(Vec3::new(9.0, 6.0, 0.1), wall, mirror);
    for post in 0..40 {
        let at = Vec3::new(
            -4.0 + post as f32 * 0.13,
            0.0,
            (post * 7 % 13) as f32 * -0.3,
        );
        let post = Transform::from_translation(at);
        put(Vec3::new(0.05, 5.0, 0.05), post, plain(Vec3::ONE));
    }
    let image = picture(&mut renderer, &mut app);
    let mut dots = 0;
    for y in 1..SIZE - 1 {
        for x in 1..SIZE - 1 {
            let own = pixel(&image, x, y)[1];
            let around = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]
                .map(|(x, y)| pixel(&image, x, y)[1]);
            let alone = around.iter().all(|other| own - other > 12)
                || around.iter().all(|other| other - own > 12);
            dots += alone as u32;
        }
    }
    assert!(dots < 40, "{dots} pixels stick out");
}

/// A mirror once showed the sky where a shiny thing stands in front of it.
#[test]
fn shiny_things_show_up_in_mirrors_like_dull_ones() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let mut red = |roughness: f32, with_mirror: bool| {
        let mut app = world(Look::default());
        app.world.resource_mut::<Quality>().level = QualityLevel::Ultra;
        app.world.resource_mut::<Environment>().reflections = true;
        let mut put = |size: Vec3, at: Transform, material: Material| {
            let mesh = app.world.resource_mut::<Assets<Mesh>>();
            let mesh = mesh.into_inner().add(Mesh::cuboid(size));
            let materials = app.world.resource_mut::<Assets<Material>>();
            let material = materials.into_inner().add(material);
            app.world.spawn((MeshRenderer { mesh, material }, at));
        };
        let mirror = Material {
            params: Vec4::new(1.0, 0.05, 0.0, 0.0),
            extra: Vec4::new(1.0, 0.0, 0.0, 0.0),
            ..Material::lit(Vec4::new(0.0, 0.0, 0.0, 1.0))
        };
        if with_mirror {
            let wall = Transform::from_xyz(2.5, 0.0, 0.0);
            let wall = wall.with_rotation(Quat::from_rotation_y(-1.2));
            put(Vec3::new(9.0, 6.0, 0.1), wall, mirror);
        }
        let post = Material {
            params: Vec4::new(0.0, roughness, 1.0, 1.0),
            emissive: Vec3::new(0.6, 0.0, 0.0),
            ..Material::lit(Vec4::new(0.8, 0.02, 0.02, 1.0))
        };
        put(
            Vec3::new(0.4, 5.0, 0.4),
            Transform::from_xyz(-1.0, 0.0, 0.0),
            post,
        );
        let image = picture(&mut renderer, &mut app);
        let all = (0..SIZE).flat_map(|y| (0..SIZE).map(move |x| (x, y)));
        all.map(|(x, y)| pixel(&image, x, y))
            .filter(|[r, g, _]| r - g > 60)
            .count()
    };
    let alone = red(0.9, false);
    let (dull, shiny) = (red(0.9, true) - alone, red(0.1, true) - alone);
    println!("{alone} pixels of the post, and in the mirror {dull} dull, {shiny} shiny");
    assert!(dull > 100 && shiny * 10 > dull * 8, "{dull} {shiny}");
}

#[test]
fn large_things_come_little_by_little_and_then_look_the_same() {
    let Some(mut quick) = renderer(false) else {
        return;
    };
    let mut slow = renderer(false).unwrap();
    let texture = |app: &mut App, size: u32| {
        let rgba = |at: u32| [(at % 251) as u8, 200, (at / size % 253) as u8, 255];
        let image = Image {
            width: size,
            height: size,
            rgba: (0..size * size).flat_map(rgba).collect(),
            nearest: false,
        };
        app.world.resource_mut::<Assets<Image>>().add(image)
    };
    let mut pictures = Vec::new();
    for (renderer, is_slow) in [(&mut quick, false), (&mut slow, true)] {
        let mut app = world(Look::default());
        if is_slow {
            app.world.init_resource::<Uploads>();
        }
        let empty = picture(renderer, &mut app);
        // More than one picture sends.
        let texture = texture(&mut app, 1500);
        let mut material = plain(Vec3::ONE);
        material.texture = Some(texture);
        square(&mut app, 5.0, material);
        let mut now = picture(renderer, &mut app);
        assert_eq!(now.rgba == empty.rgba, is_slow, "it waits only if it may");
        for _ in 0..500 {
            if now.rgba != empty.rgba {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
            now = picture(renderer, &mut app);
        }
        pictures.push(now);
    }
    assert!(pictures[0].rgba == pictures[1].rgba, "it looks different");
}

#[test]
fn nobody_waits_for_images_that_could_not_be_loaded() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let mut app = world(Look::default());
    app.world.init_resource::<Uploads>();
    let mut images = app.world.resource_mut::<Assets<Image>>();
    let image = images.add(Image::empty(false));
    let mut material = plain(Vec3::ONE);
    material.texture = Some(image);
    let material = app.world.resource_mut::<Assets<Material>>().add(material);
    let all = [Upload::Picture(image), Upload::Material(material)];
    picture(&mut renderer, &mut app);
    assert!(!app.world.resource_mut::<Uploads>().bring(all));
    picture(&mut renderer, &mut app);
    assert!(app.world.resource_mut::<Uploads>().bring(all));
}
