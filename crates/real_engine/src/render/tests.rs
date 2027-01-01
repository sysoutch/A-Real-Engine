//! Pictures of tiny scenes. They need a graphics card, and pass without one.

use super::blocks::Family;
use super::*;
use crate::prelude::*;
use bevy_ecs::entity_disabling::Disabled;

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

/// What changes in every picture is written into the buffers of the last one. Nothing of that may be left over.
#[test]
fn what_changes_again_and_again_looks_like_something_new() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let mut app = world(Look::default());
    square(&mut app, 4.0, plain(Vec3::ONE));
    let mut all = app.world.query::<&mut MeshRenderer>();
    let shown = *all.single(&app.world).unwrap();
    let checks = Image {
        width: 2,
        height: 2,
        rgba: [[255, 0, 0, 255], [0, 0, 255, 255]].concat().repeat(2),
        nearest: true,
    };
    let checks = app.world.resource_mut::<Assets<Image>>().add(checks);
    let boxed = |size: f32| Mesh::cuboid(Vec3::new(size, size * 0.5, 0.1));
    // An odd number of triangles does not fill the last four bytes, and all of them the other way round
    // are as many as before.
    let mut one = boxed(4.0);
    one.indices.truncate(3 * 11);
    let mut turned = boxed(4.0);
    turned.indices.reverse();
    let meshes = [
        boxed(3.0),
        boxed(2.0),
        one,
        turned,
        boxed(5.0),
        Mesh::sphere(2.0),
    ];
    let colors = [Vec3::X, Vec3::Y, Vec3::new(0.2, 0.5, 0.9)];
    let mut pictures = Vec::new();
    for (step, mesh) in meshes.into_iter().cycle().take(12).enumerate() {
        let mut material = plain(colors[step % 3]);
        if step % 5 == 3 {
            material.texture = Some(checks);
        }
        if step % 4 == 2 {
            material.surface = Surface::Toon;
            material.unlit = false;
        }
        let mut meshes = app.world.resource_mut::<Assets<Mesh>>();
        meshes.set(shown.mesh, mesh.clone());
        let mesh = meshes.add(mesh);
        let mut materials = app.world.resource_mut::<Assets<Material>>();
        materials.set(shown.material, material.clone());
        let material = materials.add(material);
        let again = picture(&mut renderer, &mut app);
        // The same with a shape and a material that were never there before.
        *all.single_mut(&mut app.world).unwrap() = MeshRenderer { mesh, material };
        let new = picture(&mut renderer, &mut app);
        *all.single_mut(&mut app.world).unwrap() = shown;
        assert!(again.rgba == new.rgba, "step {step}");
        pictures.push(again.rgba);
    }
    pictures.dedup();
    assert_eq!(pictures.len(), 12, "each step has to show");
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
fn some_things_are_only_shadows() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let mut app = world(Look::default());
    app.world.spawn((
        DirectionalLight::default(),
        Transform::default().looking_at(Vec3::new(0.0, -1.0, -0.6), Vec3::Y),
    ));
    let mut place = |size: Vec3, at: Vec3, color: Vec4| {
        let world = &mut app.world;
        let mesh = world.resource_mut::<Assets<Mesh>>().add(Mesh::cuboid(size));
        let material = world
            .resource_mut::<Assets<Material>>()
            .add(Material::lit(color));
        let place = Transform::from_translation(at);
        world.spawn((MeshRenderer { mesh, material }, place)).id()
    };
    place(Vec3::new(60.0, 0.2, 60.0), Vec3::NEG_Y * 2.0, Vec4::ONE);
    let red = Vec4::new(1.0, 0.0, 0.0, 1.0);
    let caster = place(Vec3::ONE * 1.5, Vec3::new(0.0, 0.4, 0.0), red);
    let count = |image: &Image, test: &dyn Fn([i32; 3]) -> bool| {
        let all = (0..SIZE * SIZE).map(|at| pixel(image, at % SIZE, at / SIZE));
        all.filter(|color| test(*color)).count()
    };
    let is_red = |[red, green, _]: [i32; 3]| red > green * 2 + 20;
    let whole = picture(&mut renderer, &mut app);
    assert!(count(&whole, &is_red) > 20);
    app.world.entity_mut(caster).insert(OnlyShadow);
    let shadow = picture(&mut renderer, &mut app);
    assert_eq!(count(&shadow, &is_red), 0);
    // Glass casts a shadow only if asked to.
    let mut glass = Material::lit(red.with_w(0.1));
    glass.transparency = Transparency::Blend;
    let glass = app.world.resource_mut::<Assets<Material>>().add(glass);
    let mut entity = app.world.entity_mut(caster);
    entity.get_mut::<MeshRenderer>().unwrap().material = glass;
    let clear = picture(&mut renderer, &mut app);
    app.world.entity_mut(caster).insert(FullShadow);
    let dark = picture(&mut renderer, &mut app);
    app.world.despawn(caster);
    let empty = picture(&mut renderer, &mut app);
    let darker = |image: &Image| {
        let both = image.rgba.chunks(4).zip(empty.rgba.chunks(4));
        both.filter(|(with, without)| with[0] as i32 + 30 < without[0] as i32)
            .count()
    };
    assert!(darker(&shadow) > 20, "the shadow is still there");
    assert_eq!(darker(&clear), 0);
    assert_eq!(darker(&dark), darker(&shadow));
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

/// Adds a material with a shader file of its own.
fn own(app: &mut App, source: &str) -> Material {
    let shader = Shader::new(source);
    let mut shaders = app.world.resource_mut::<Assets<Shader>>();
    Material {
        shader: Some(shaders.add_named("test", shader)),
        ..Material::lit(Vec4::ONE)
    }
}

const PAINT: &str = "\
value paint: color = #ff0000;
fn surface(at: Place, look: Look) -> Look {
    var out = look;
    out.color = vec3(0.0);
    out.glow = paint.rgb;
    return out;
}
";

fn is_magenta(color: [i32; 3]) -> bool {
    color[0] > 200 && color[1] < 60 && color[2] > 200
}

#[test]
fn shader_files_color_cartoons_and_leave_the_shade_to_them() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let half_green = "\
fn surface(at: Place, look: Look) -> Look {
    var out = look;
    out.color = select(look.color, vec3(0.0, 1.0, 0.0), at.world.x > 0.0);
    return out;
}
";
    let shown = |renderer: &mut Renderer, shade: f32| {
        let mut app = world(Look::default());
        let bright = Vec4::new(1.0, 1.0, 1.0, 0.0);
        app.world.resource_mut::<Environment>().sky = bright;
        app.world.resource_mut::<Environment>().horizon = bright;
        let shader = own(&mut app, half_green).shader;
        let red = Vec4::new(1.0, 0.0, 0.0, 1.0);
        let mut material = Material::toon(red);
        material.shader = shader;
        // Everything lies in the shade, as dark as this.
        material.extra.x = 1.0;
        material.color2 = Vec4::new(shade, shade, shade, 0.0);
        square(&mut app, 3.0, material);
        let image = picture(renderer, &mut app);
        let (left, right) = (SIZE / 2 - 12, SIZE / 2 + 12);
        [left, right].map(|x| pixel(&image, x, SIZE / 2))
    };
    let [left, right] = shown(&mut renderer, 1.0);
    assert!(left[0] > left[1] + 60, "{left:?}");
    assert!(right[1] > right[0] + 60, "{right:?}");
    let darker = shown(&mut renderer, 0.2)[1];
    assert!(darker[1] + 30 < right[1], "{darker:?} and {right:?}");
}

#[test]
fn a_browser_shows_simple_programs_until_the_large_ones_are_ready() {
    // As with WebGL, and as with WebGPU.
    for exact in [false, true] {
        shows_simple_programs_first(exact);
    }
}

fn shows_simple_programs_first(exact: bool) {
    let (Some(mut at_once), Some(mut aside)) = (renderer(false), renderer(false)) else {
        return;
    };
    aside.act_like_browser(exact);
    let mut app = world(Look::default());
    app.world.spawn((
        DirectionalLight::default(),
        Transform::from_xyz(1.0, 2.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    // Shiny, which the simple program cannot do.
    let mut material = Material::lit(Vec4::new(0.8, 0.5, 0.2, 1.0));
    material.params = Vec4::new(1.0, 0.1, 0.0, 0.0);
    square(&mut app, 3.0, material);
    let wanted = picture(&mut at_once, &mut app);

    let mut different = Vec::new();
    let mut waited = 0;
    for _ in 0..20 {
        let image = picture(&mut aside, &mut app);
        if aside.is_waiting() {
            assert!(different.is_empty(), "a picture went away again");
            waited += 1;
            continue;
        }
        different.push(image.rgba != wanted.rgba);
    }
    assert!(waited > 0);
    assert_eq!(different.first(), Some(&true), "no simple program first");
    assert_eq!(different.last(), Some(&false), "the best one never came");
}

/// Programs of pages leave out what a scene does not have. Once it has it, the old
/// ones are shown until better ones are there.
#[test]
fn a_page_learns_about_clouds_when_they_come() {
    // A mirror.
    let code = "\
struct GlueValues { slots: array<vec4<f32>, 1>, }
fn page_corner() {}
fn page_pixels() {
    let light = page_light(
        page_view_position(), page_view_normal(), vec4<f32>(1.0), 1.0, 0.2, vec3<f32>(0.0));
    page_pixel = vec4<f32>(page_finish(light), 1.0);
}
";
    for exact in [false, true] {
        let (Some(mut at_once), Some(mut aside)) = (renderer(false), renderer(false)) else {
            return;
        };
        aside.act_like_browser(exact);
        let mut app = world(Look::default());
        let shader = Shader::whole(ShaderProgram {
            code: code.into(),
            ..ShaderProgram::default()
        });
        assert_eq!(shader.problem, None);
        let shader = app.world.resource_mut::<Assets<Shader>>().add(shader);
        let mirror = Material {
            shader: Some(shader),
            ..Material::lit(Vec4::ONE)
        };
        square(&mut app, 3.0, mirror);
        // Tilted, so that it shows the sky.
        let mut all = app.world.query::<(&MeshRenderer, &mut Transform)>();
        for (_, mut transform) in all.iter_mut(&mut app.world) {
            transform.rotation = Quat::from_rotation_x(-0.6);
        }
        let middle = |image: &Image| pixel(image, SIZE / 2, SIZE / 2);
        let empty = middle(&picture(&mut at_once, &mut world(Look::default())));
        let mut settle = |app: &mut App, is_there: bool| {
            let wanted = picture(&mut at_once, app);
            let mut last = None;
            let mut changes = 0;
            for _ in 0..30 {
                let image = picture(&mut aside, app);
                assert!(!is_there || middle(&image) != empty, "it went away");
                changes += last.is_some_and(|last: Image| last.rgba != image.rgba) as u32;
                last = Some(image);
            }
            assert!(last.is_some_and(|image| image.rgba == wanted.rgba));
            (middle(&wanted), changes)
        };
        let (clear, _) = settle(&mut app, false);
        app.world.resource_mut::<Environment>().skybox = Skybox {
            clouds: 0.8,
            cloud_speed: 0.0,
            ..Skybox::default()
        };
        let (cloudy, changes) = settle(&mut app, true);
        assert_ne!(clear, cloudy, "no clouds to be seen");
        assert!(changes > 0, "the old program knew the clouds already");
    }
}

#[test]
fn a_browser_never_shows_a_shader_file_without_its_colors() {
    // All the color comes from the file, as for holograms.
    let source = "\
fn surface(at: Place, look: Look) -> Look {
    var out = look;
    out.glow = vec3(1.0, 0.0, 0.0);
    return out;
}
";
    for (exact, surface) in [
        (false, Surface::Lit),
        (true, Surface::Lit),
        (false, Surface::Toon),
        (true, Surface::Toon),
    ] {
        let (Some(mut at_once), Some(mut aside)) = (renderer(false), renderer(false)) else {
            return;
        };
        aside.act_like_browser(exact);
        let mut app = world(Look::default());
        let empty = picture(&mut at_once, &mut app);
        let material = Material {
            color: Vec4::W,
            surface,
            ..own(&mut app, source)
        };
        square(&mut app, 3.0, material);
        let wanted = picture(&mut at_once, &mut app);
        let middle = |image: &Image| pixel(image, SIZE / 2, SIZE / 2);
        assert!(middle(&wanted)[0] > 150, "{:?}", middle(&wanted));

        let mut last = None;
        let mut shown = 0;
        for _ in 0..20 {
            let image = picture(&mut aside, &mut app);
            let color = middle(&image);
            // It may be left out for a moment, but never looks like another thing.
            let is_there = color != middle(&empty) && !aside.is_waiting();
            if is_there {
                assert!(color[0] > 150 && color[1] < 90, "{surface:?} {color:?}");
                shown += 1;
            }
            last = Some(image);
        }
        assert!(shown > 0);
        assert!(last.is_some_and(|image| image.rgba == wanted.rgba));
    }
}

/// Games wait until nothing is missing. One never began, because a bottle of glass
/// has a shadow like a solid one, which itself is never shown.
#[test]
fn what_only_a_shadow_uses_is_not_missing_for_long() {
    let Some(mut aside) = renderer(false) else {
        return;
    };
    aside.act_like_browser(false);
    let mut app = world(Look::default());
    let glass = Material {
        transparency: Transparency::Blend,
        ..own(&mut app, PAINT)
    };
    let mesh = Mesh::cuboid(Vec3::ONE);
    let mesh = app.world.resource_mut::<Assets<Mesh>>().add(mesh);
    let material = app.world.resource_mut::<Assets<Material>>().add(glass);
    let shown = MeshRenderer { mesh, material };
    let bottle = (shown, FullShadow, Transform::default());
    let bottle = app.world.spawn(bottle).id();
    app.world.spawn((
        DirectionalLight::default(),
        Transform::from_xyz(3.0, 5.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    let missing = (0..20).map(|step| {
        // The shadow of what stands still is kept.
        let mut place = app.world.get_mut::<Transform>(bottle).expect("it is there");
        place.translation.x = step as f32 * 0.01;
        picture(&mut aside, &mut app);
        app.world.resource::<FrameStats>().missing
    });
    let missing: Vec<u32> = missing.collect();
    assert!(missing[0] > 0, "{missing:?}");
    assert_eq!(missing.last(), Some(&0), "{missing:?}");
}

#[test]
fn a_hurried_picture_waits_for_its_programs_and_is_the_same_then() {
    let (Some(mut at_once), Some(mut hurried)) = (renderer(false), renderer(false)) else {
        return;
    };
    let mut app = world(Look::default());
    let material = own(&mut app, PAINT);
    square(&mut app, 1.0, material);
    square(&mut app, 3.0, Material::lit(Vec4::new(0.8, 0.5, 0.2, 1.0)));
    let wanted = picture(&mut at_once, &mut app);

    hurried.hurry(Some(std::time::Duration::ZERO));
    picture(&mut hurried, &mut app);
    assert!(hurried.is_waiting(), "nothing was left for later");
    let begin = std::time::Instant::now();
    while hurried.is_waiting() {
        assert!(begin.elapsed().as_secs() < 60, "it never came");
        std::thread::sleep(std::time::Duration::from_millis(5));
        hurried.hurry(Some(std::time::Duration::ZERO));
        picture(&mut hurried, &mut app);
    }
    assert!(picture(&mut hurried, &mut app).rgba == wanted.rgba);

    // Without a hurry, also what threads are still at is waited for.
    let Some(mut changed) = renderer(false) else {
        return;
    };
    changed.hurry(Some(std::time::Duration::ZERO));
    picture(&mut changed, &mut app);
    changed.hurry(None);
    let image = picture(&mut changed, &mut app);
    assert!(!changed.is_waiting() && image.rgba == wanted.rgba);
}

/// What the window of a game would be.
fn screen_of(game: &Renderer) -> wgpu::Texture {
    game.device().create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: game.format(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

/// A game does not stand still for the program of something new. That appears a moment later.
#[test]
fn a_game_goes_on_while_something_new_gets_its_program() {
    let (Some(mut at_once), Some(mut game)) = (renderer(false), renderer(false)) else {
        return;
    };
    let mut app = world(Look::default());
    square(&mut app, 1.0, Material::lit(Vec4::new(0.8, 0.5, 0.2, 1.0)));
    let target = screen_of(&game);
    let view = target.create_view(&Default::default());
    let mut play = |app: &mut App| {
        app.update_transforms();
        game.render_game(&mut app.world, &mut |_| Some(view.clone()), (SIZE, SIZE));
        assert!(!game.is_waiting(), "a picture was left out");
        (game.read(&target).unwrap().rgba, game.is_making())
    };
    // The first picture has everything.
    let first = picture(&mut at_once, &mut app).rgba;
    assert!(play(&mut app).0 == first);

    let material = own(&mut app, PAINT);
    square(&mut app, 3.0, material);
    let wanted = picture(&mut at_once, &mut app).rgba;
    assert!(wanted != first);
    let begin = std::time::Instant::now();
    while play(&mut app).0 != wanted {
        assert!(begin.elapsed().as_secs() < 60, "it never came");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// A game draws on a thread of its own while it already takes the next step.
#[test]
fn a_picture_shows_the_moment_it_began_while_the_game_goes_on() {
    let (Some(mut at_once), Some(mut game)) = (renderer(false), renderer(false)) else {
        return;
    };
    let mut app = world(glowing(0.5));
    app.world.spawn((
        DirectionalLight::default(),
        Transform::from_xyz(3.0, 3.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    let paint = material(&mut app, Material::lit(Vec4::new(0.8, 0.5, 0.2, 1.0)));
    spawn_square(&mut app, 8.0, paint, Vec3::new(0.0, 0.0, -2.0));
    let target = screen_of(&game);
    let view = target.create_view(&Default::default());
    for step in 0..12 {
        let wanted = picture(&mut at_once, &mut app).rgba;
        app.update_transforms();
        let mut target_of = |_: &_| Some(view.clone());
        let rest = game.begin_game(&mut app.world, &mut target_of, (SIZE, SIZE));
        let rest = rest.expect("nothing to wait for");
        let drawing = std::thread::spawn(move || {
            game.go_on_with(rest);
            game
        });
        // Meanwhile everything becomes different, and something new comes.
        let mut materials = app.world.resource_mut::<Assets<Material>>();
        materials.get_mut(paint).unwrap().color.x = step as f32 / 12.0;
        let at = Vec3::new(step as f32 * 0.6 - 3.0, 0.0, 0.0);
        spawn_square(&mut app, 1.0, paint, at);
        game = drawing.join().unwrap();
        let shown = game.read(&target).unwrap().rgba;
        assert!(shown == wanted, "another picture at step {step}");
    }
}

/// The same for its shadow, and what the maps of still shadows keep is not without it later on.
#[test]
fn a_game_does_not_wait_for_the_shadow_of_something_new() {
    let (Some(mut at_once), Some(mut game)) = (renderer(false), renderer(false)) else {
        return;
    };
    let mut app = world(Look::default());
    square(&mut app, 8.0, Material::lit(Vec4::new(0.8, 0.8, 0.8, 1.0)));
    app.world.spawn((
        DirectionalLight::default(),
        Transform::from_xyz(3.0, 3.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    let target = screen_of(&game);
    let view = target.create_view(&Default::default());
    let mut play = |app: &mut App, held: bool| {
        app.update_transforms();
        game.hold_programs(held);
        game.render_game(&mut app.world, &mut |_| Some(view.clone()), (SIZE, SIZE));
        assert!(!game.is_waiting(), "a picture was left out");
        let missing = app.world.resource::<FrameStats>().missing;
        (game.read(&target).unwrap().rgba, missing)
    };
    let first = picture(&mut at_once, &mut app).rgba;
    assert!(play(&mut app, false).0 == first);

    // One that moves its corners, and one with holes, whose shadow is kept once it stands still.
    let bends = own(
        &mut app,
        "fn vertex(point: Point) -> Point { var out = point; out.position.x += 0.5; return out; }",
    );
    let holes = Material {
        transparency: Transparency::Cutout(0.5),
        ..Material::lit(Vec4::new(0.9, 0.2, 0.1, 1.0))
    };
    for (material, x) in [(bends, -1.5), (holes, 1.5)] {
        let mesh = Mesh::cuboid(Vec3::new(1.0, 1.0, 0.1));
        let mesh = app.world.resource_mut::<Assets<Mesh>>().add(mesh);
        let material = app.world.resource_mut::<Assets<Material>>().add(material);
        app.world.spawn((
            MeshRenderer { mesh, material },
            Transform::from_xyz(x, 0.0, 1.5),
        ));
    }
    let wanted = picture(&mut at_once, &mut app).rgba;
    assert!(wanted != first);
    for _ in 0..20 {
        assert!(play(&mut app, true).1 > 0, "nothing was left out");
    }
    let begin = std::time::Instant::now();
    while play(&mut app, false).0 != wanted {
        assert!(begin.elapsed().as_secs() < 20, "a shadow never came");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// How many pixels are as wanted.
fn count(image: &Image, wanted: impl Fn([i32; 3]) -> bool) -> usize {
    let all = (0..SIZE * SIZE).map(|at| pixel(image, at % SIZE, at / SIZE));
    all.filter(|color| wanted(*color)).count()
}

#[test]
fn shader_files_read_values_of_the_file_the_material_and_the_object() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let mut app = world(Look::default());
    let mut material = own(&mut app, PAINT);
    square(&mut app, 2.0, material.clone());
    let middle = SIZE / 2;
    let of_file = pixel(&picture(&mut renderer, &mut app), middle, middle);
    assert!(of_file[0] > 200 && of_file[1] < 60, "{of_file:?}");

    let mut app = world(Look::default());
    own(&mut app, PAINT);
    let green = Vec4::new(0.0, 1.0, 0.0, 1.0);
    material.values.insert("paint".into(), green.into());
    square(&mut app, 2.0, material);
    let of_material = pixel(&picture(&mut renderer, &mut app), middle, middle);
    assert!(
        of_material[1] > 200 && of_material[0] < 60,
        "{of_material:?}"
    );

    // A second one with the same material, and another value.
    let mut all = app.world.query::<(Entity, &MeshRenderer)>();
    let first = all.single(&app.world).map(|(_, r)| *r).unwrap();
    let mut values = ShaderValues::default();
    let blue = Vec4::new(0.0, 0.0, 1.0, 1.0);
    values.0.insert("paint".into(), blue.into());
    let place = Transform::from_xyz(2.5, 0.0, 0.0);
    app.world.spawn((first, place, values));
    let image = picture(&mut renderer, &mut app);
    let beside = pixel(&image, middle + 28, middle);
    assert!(beside[2] > 200 && beside[1] < 60, "{beside:?}");
    let still = pixel(&image, middle, middle);
    assert!(still[1] > 200, "{still:?}");
}

#[test]
fn broken_shader_files_get_a_stand_in_until_they_are_mended() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let mut app = world(Look::default());
    let material = own(
        &mut app,
        "fn surface(at: Place, look: Look) -> Look { return 1; }",
    );
    square(&mut app, 4.0, material);
    let broken = picture(&mut renderer, &mut app);
    assert!(count(&broken, is_magenta) > 100);
    own(&mut app, PAINT);
    let mended = picture(&mut renderer, &mut app);
    assert_eq!(count(&mended, is_magenta), 0);
    assert!(count(&mended, |c| c[0] > 200) > 100);
}

#[test]
fn shader_files_cut_holes_and_move_corners_in_the_scene_depth_and_shadows_too() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let source = "\
fn surface(at: Place, look: Look) -> Look {
    var out = look;
    out.glow = vec3(1.0);
    out.alpha = select(1.0, 0.0, length(at.local.xy) < 0.6);
    return out;
}
fn vertex(point: Point) -> Point {
    var out = point;
    out.position.x += 2.0;
    return out;
}
";
    let mut app = world(Look::default());
    app.world.spawn((
        DirectionalLight::default(),
        Transform::from_xyz(3.0, 5.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    let material = Material {
        transparency: Transparency::Cutout(0.5),
        ..own(&mut app, source)
    };
    square(&mut app, 2.0, material);
    let image = picture(&mut renderer, &mut app);
    let middle = SIZE / 2;
    let Projection::Perspective { fov_y, .. } = Camera::perspective().projection else {
        return;
    };
    let meters = SIZE as f32 / 2.0 / (10.0 * (fov_y / 2.0).tan());
    let at = |x: f32| pixel(&image, (middle as f32 + x * meters) as u32, middle)[1];
    // It is two meters further to the right, with a hole in the middle.
    assert!(at(0.0) < 100, "{}", at(0.0));
    assert!(at(2.0) < 100, "{}", at(2.0));
    assert!(at(2.8) > 200, "{}", at(2.8));
}

#[test]
fn glass_shows_what_is_behind_it() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let source = "\
fn surface(at: Place, look: Look) -> Look {
    var out = look;
    out.alpha = 0.0;
    out.behind = behind(at, vec2(0.0)) * vec4(1.0, 0.0, 0.0, 1.0);
    return out;
}
";
    for look in [Look::default(), glowing(0.001)] {
        let mut app = world(look);
        let glass = Material {
            transparency: Transparency::Blend,
            ..own(&mut app, source)
        };
        square(&mut app, 4.0, plain(Vec3::ONE));
        square(&mut app, 2.0, glass);
        let mut all = app.world.query::<(&MeshRenderer, &mut Transform)>();
        // The glass came last.
        let glass = all
            .iter_mut(&mut app.world)
            .max_by_key(|(renderer, _)| renderer.material.index);
        glass.unwrap().1.translation.z = 2.0;
        let image = picture(&mut renderer, &mut app);
        let seen = pixel(&image, SIZE / 2, SIZE / 2);
        // White, of which the glass lets only red through.
        assert!(seen[0] > 240 && seen[1] < 20 && seen[2] < 20, "{seen:?}");
        let beside = pixel(&image, SIZE / 2 + 20, SIZE / 2);
        assert!(beside[1] > 240, "{beside:?}");
    }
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

/// The side of a thing that faces a floor is not in the picture. Only the scene
/// drawn from behind the floor shows it.
#[test]
fn floors_mirror_what_the_camera_does_not_see() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let mut app = world(Look::default());
    app.world.resource_mut::<Quality>().level = QualityLevel::Ultra;
    app.world.resource_mut::<Environment>().reflections = true;
    let mut cameras = app.world.query_filtered::<&mut Transform, With<Camera>>();
    for mut place in cameras.iter_mut(&mut app.world) {
        *place = Transform::from_xyz(0.0, 6.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y);
    }
    let mut put = |size: Vec3, height: f32, material: Material| {
        let mesh = app.world.resource_mut::<Assets<Mesh>>();
        let mesh = mesh.into_inner().add(Mesh::cuboid(size));
        let materials = app.world.resource_mut::<Assets<Material>>();
        let material = materials.into_inner().add(material);
        let place = Transform::from_xyz(0.0, height, 0.0);
        app.world.spawn((MeshRenderer { mesh, material }, place));
    };
    let mirror = Material {
        params: Vec4::new(1.0, 0.05, 0.0, 0.0),
        extra: Vec4::new(1.0, 0.0, 0.0, 0.0),
        ..Material::lit(Vec4::new(0.0, 0.0, 0.0, 1.0))
    };
    put(Vec3::new(12.0, 0.4, 12.0), -0.2, mirror);
    // White from above, and red from below.
    put(Vec3::new(2.0, 0.1, 2.0), 1.55, plain(Vec3::ONE));
    put(Vec3::new(1.9, 0.1, 1.9), 1.45, plain(Vec3::X));
    let image = picture(&mut renderer, &mut app);
    let all = (0..SIZE).flat_map(|y| (0..SIZE).map(move |x| (x, y)));
    let red = |(x, y): (u32, u32)| {
        let [r, g, b] = pixel(&image, x, y);
        r > 120 && g < 60 && b < 60
    };
    let red: Vec<_> = all.filter(|at| red(*at)).collect();
    // As wide as the thing is, and right below it.
    let low = red.iter().map(|(x, _)| *x).min().unwrap_or(0);
    let high = red.iter().map(|(x, _)| *x).max().unwrap_or(0);
    println!("{} red pixels from {low} to {high}", red.len());
    let mut quality = app.world.resource_mut::<Quality>();
    quality.set_part(QualityPart::Reflections, Some(Detail::Medium));
    let image = picture(&mut renderer, &mut app);
    let searched = (0..SIZE * SIZE).filter(|at| {
        let [r, g, b] = pixel(&image, at % SIZE, at / SIZE);
        r > 120 && g < 60 && b < 60
    });
    let searched = searched.count();
    assert!(searched * 4 < red.len(), "{searched} on the screen");
    assert!(red.len() > 200, "{} red pixels", red.len());
    assert!((low + high).abs_diff(SIZE - 1) <= 2, "{low} to {high}");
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
        let mut exact = ImageCompression::default();
        exact.on = false;
        app.insert_resource(exact);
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
        let missing = |app: &App| app.world.resource::<FrameStats>().missing;
        assert_eq!(missing(&app) > 0, is_slow, "the game is told");
        for _ in 0..500 {
            if missing(&app) == 0 {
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
fn a_large_mesh_in_place_of_another_one_leaves_no_hole() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let mut app = world(Look::default());
    app.world.init_resource::<Uploads>();
    let empty = picture(&mut renderer, &mut app);
    square(&mut app, 2.0, plain(Vec3::ONE));
    let mut all = app.world.query_filtered::<Entity, With<MeshRenderer>>();
    let shown = all.single(&app.world).unwrap();
    picture(&mut renderer, &mut app);
    for is_hurried in [false, true] {
        let mut large = Mesh::cuboid(Vec3::ONE);
        // Many times the same box.
        let (vertices, indices) = (large.vertices.clone(), large.indices.clone());
        for copy in 1..400 {
            let first = copy * vertices.len() as u32;
            large.vertices.extend(&vertices);
            large
                .indices
                .extend(indices.iter().map(|index| index + first));
        }
        let large = app.world.resource_mut::<Assets<Mesh>>().add(large);
        if is_hurried {
            Uploads::hurry(&mut app.world, [large]);
        }
        app.world.get_mut::<MeshRenderer>(shown).unwrap().mesh = large;
        let now = picture(&mut renderer, &mut app);
        assert_eq!(now.rgba != empty.rgba, is_hurried);
    }
}

/// Compressed images take a quarter of the memory and look the same, whether
/// they are packed at once or behind the back of a game in a window.
#[test]
fn compressed_images_take_a_quarter_and_look_the_same() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    if Family::of(renderer.device().features()).is_none() {
        return;
    }
    const SIZE: u32 = 512;
    let exact_bytes: u64 = (0..10)
        .map(|level| 4 * u64::from(SIZE >> level).pow(2))
        .sum();
    let image = |shade: u32, nearest: bool| {
        let rgba = move |at: u32| {
            let (x, y) = (at % SIZE, at / SIZE);
            [x / 3 + 40, y / 3 + shade, (x + y) / 6, 255].map(|c| c as u8)
        };
        Image {
            width: SIZE,
            height: SIZE,
            rgba: (0..SIZE * SIZE).flat_map(rgba).collect(),
            nearest,
        }
    };
    for is_window in [false, true] {
        let mut app = world(Look::default());
        if is_window {
            app.world.init_resource::<Uploads>();
        }
        let mut images = app.world.resource_mut::<Assets<Image>>();
        let handle = images.add(image(40, false));
        let mut material = plain(Vec3::ONE);
        material.texture = Some(handle);
        square(&mut app, 5.0, material);
        // Draws until the images take so much memory.
        let until = |renderer: &mut Renderer, app: &mut App, bytes: u64| {
            for _ in 0..600 {
                let now = picture(renderer, app);
                if app.world.resource::<FrameStats>().image_memory == bytes {
                    return now;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            let stats = app.world.resource::<FrameStats>();
            panic!("{} bytes instead of {bytes}", stats.image_memory);
        };
        // The last levels take a whole block each.
        let packed_bytes = exact_bytes / 4 + 2 * 16 - 5;
        let packed = until(&mut renderer, &mut app, packed_bytes);
        let stats = *app.world.resource::<FrameStats>();
        assert_eq!(stats.image_memory + stats.image_memory_saved, exact_bytes);
        app.world.init_resource::<ImageCompression>();
        let mut compression = app.world.resource_mut::<ImageCompression>();
        compression.keep_exact(handle, true);
        let exact = until(&mut renderer, &mut app, exact_bytes);
        let most = packed.rgba.iter().zip(&exact.rgba);
        let most = most.map(|(a, b)| a.abs_diff(*b)).max();
        assert!(most <= Some(8), "colors are off by {most:?}");
        let mut compression = app.world.resource_mut::<ImageCompression>();
        compression.keep_exact(handle, false);
        until(&mut renderer, &mut app, packed_bytes);
        // What is drawn anew all the time stays exact, and so does pixel art.
        for shade in 41..44 {
            let mut images = app.world.resource_mut::<Assets<Image>>();
            images.set(handle, image(shade, false));
            picture(&mut renderer, &mut app);
        }
        until(&mut renderer, &mut app, exact_bytes);
        let mut images = app.world.resource_mut::<Assets<Image>>();
        images.set(handle, image(40, true));
        until(&mut renderer, &mut app, u64::from(SIZE).pow(2) * 4);
        renderer = self::renderer(false).unwrap();
    }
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

#[test]
fn a_new_renderer_goes_on_after_the_card_was_lost() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let mut app = world(glowing(1.0));
    square(&mut app, 1.0, plain(Vec3::new(0.2, 0.6, 1.0)));
    let before = picture(&mut renderer, &mut app);
    assert!(!renderer.is_lost());
    renderer.lose();
    assert!(renderer.is_lost());
    // New things have to be sent to a card that is gone, and that must not end it.
    square(&mut app, 0.5, plain(Vec3::new(1.0, 0.1, 0.1)));
    for _ in 0..2 {
        assert!(renderer.capture(&mut app.world, SIZE, SIZE).is_err());
    }
    drop(renderer);
    let mut shown = app.world.query_filtered::<Entity, With<MeshRenderer>>();
    let newest = shown.iter(&app.world).last().unwrap();
    app.world.despawn(newest);
    let mut fresh = self::renderer(false).unwrap();
    let after = picture(&mut fresh, &mut app);
    assert_ne!(
        pixel(&after, SIZE / 2, SIZE / 2),
        pixel(&after, 1, 1),
        "the square shows"
    );
    assert!(after.rgba == before.rgba, "both pictures are the same");
}

/// Mirrors that face the camera show what is behind it, at the right place.
#[test]
fn mirrors_show_what_is_not_on_the_screen() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let mut app = App::new();
    let mut put = |size: Vec3, place: Vec3, material: Material| {
        let mesh = app.world.resource_mut::<Assets<Mesh>>();
        let mesh = mesh.into_inner().add(Mesh::cuboid(size));
        let materials = app.world.resource_mut::<Assets<Material>>();
        let material = materials.into_inner().add(material);
        let transform = Transform::from_translation(place);
        app.world
            .spawn((MeshRenderer { mesh, material }, transform));
    };
    let mirror = Material::lit(Vec4::ONE).metallic_roughness(1.0, 0.05);
    put(Vec3::new(9.0, 6.0, 0.1), Vec3::new(0.0, 0.0, -4.0), mirror);
    // Behind the camera and to its right. Its image is 9 meters behind the glass.
    let red = Material {
        unlit: true,
        ..Material::lit(Vec4::new(1.0, 0.0, 0.0, 1.0))
    };
    put(Vec3::new(0.8, 8.0, 0.8), Vec3::new(2.0, 0.0, 5.0), red);
    app.world
        .spawn((Camera::perspective(), Transform::default()));
    app.tick(0.02);
    let mut found = |detail: Detail| {
        let mut quality = Quality {
            level: QualityLevel::High,
            auto_tune: false,
            ..Default::default()
        };
        quality.set_part(QualityPart::Reflections, Some(detail));
        app.world.insert_resource(quality);
        let picture = renderer.capture(&mut app.world, 320, 200).unwrap();
        if let Ok(folder) = std::env::var("REAL_PICTURES") {
            let kind = image::ColorType::Rgba8;
            let path = format!("{folder}/mirror-{detail:?}.png");
            image::save_buffer(path, &picture.rgba, 320, 200, kind).unwrap();
        }
        let red = picture.rgba.chunks(4).enumerate().filter(|(_, pixel)| {
            pixel[0] > 90 && pixel[0] as u32 > 2 * pixel[1] as u32 && pixel[0] > pixel[2] * 2
        });
        let places: Vec<usize> = red.map(|(index, _)| index % 320).collect();
        let middle = places.iter().sum::<usize>() as f32 / places.len().max(1) as f32;
        (places.len(), middle)
    };
    assert_eq!(found(Detail::Medium).0, 0);
    let (count, middle) = found(Detail::High);
    // As far to the right as something 13 meters ahead and 2 to the side.
    let wanted = 160.0 + 100.0 / 30_f32.to_radians().tan() * 2.0 / 13.0;
    println!("{count} red pixels around {middle}, wanted {wanted}");
    assert!(count > 700, "{count}");
    assert!(
        (middle - wanted).abs() < 5.0,
        "{middle} instead of {wanted}"
    );
}

/// Small pictures in between, as the editor makes of models, once left the
/// programs for plain light to the surroundings of a scene that glows.
#[test]
fn small_pictures_in_between_leave_the_surroundings_alone() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let mut app = world(Look {
        bloom: 0.5,
        ..Default::default()
    });
    let shiny = Material::lit(Vec4::ONE).metallic_roughness(1.0, 0.05);
    let shiny = material(&mut app, shiny);
    spawn_square(&mut app, 2.0, shiny, Vec3::ZERO);
    let mut quality = Quality {
        level: QualityLevel::High,
        auto_tune: false,
        ..Default::default()
    };
    quality.set_part(QualityPart::Reflections, Some(Detail::High));
    app.world.insert_resource(quality);
    let mut small = world(Look::default());
    app.tick(0.02);
    small.tick(0.02);
    let (size, format) = ((64, 64), renderer.format());
    let target = gpu::make_target(renderer.device(), "small", size, 1, format);
    for number in 0..40 {
        let mut eye = Eye {
            camera: Camera::perspective(),
            transform: Mat4::from_translation(Vec3::new(number as f32, 0.0, 9.0)),
            lines: &[],
            overlay: &[],
            surroundings: true,
            layers: u32::MAX,
        };
        renderer.render_eye(&mut app.world, &target, size, &eye);
        (eye.surroundings, eye.camera.sky) = (false, false);
        renderer.render_eye(&mut small.world, &target, size, &eye);
    }
}

fn material(app: &mut App, material: Material) -> Handle<Material> {
    app.world.resource_mut::<Assets<Material>>().add(material)
}

fn spawn_square(app: &mut App, size: f32, material: Handle<Material>, at: Vec3) -> Entity {
    let mut meshes = app.world.resource_mut::<Assets<Mesh>>();
    let mesh = meshes.add(Mesh::cuboid(Vec3::new(size, size, 0.1)));
    let place = Transform::from_translation(at);
    app.world
        .spawn((MeshRenderer { mesh, material }, place))
        .id()
}

/// A camera that looks at the second layer and draws it into an image, which is
/// shown on a large square in the middle of the screen.
fn with_picture(app: &mut App, drawing: Drawing) -> Entity {
    let image = app
        .world
        .resource_mut::<Assets<Image>>()
        .add(Image::empty(false));
    let screen = Material {
        texture: Some(image),
        transparency: Transparency::Blend,
        ..plain(Vec3::ONE)
    };
    let screen = material(app, screen);
    spawn_square(app, 6.0, screen, Vec3::ZERO);
    let camera = Camera {
        clear: Some(Vec4::ZERO),
        sky: false,
        ..Camera::perspective()
    };
    let camera = PictureCamera {
        camera,
        image,
        size: (64, 64),
        drawing,
        surroundings: None,
        lines: Vec::new(),
    };
    let place = Transform::from_xyz(0.0, 0.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y);
    app.world.spawn((camera, Layers(2), place)).id()
}

#[test]
fn cameras_draw_into_images() {
    for srgb in [false, true] {
        let Some(mut renderer) = renderer(srgb) else {
            return;
        };
        let mut app = world(Look::default());
        with_picture(&mut app, Drawing::Always);
        let green = material(&mut app, plain(Vec3::new(0.0, 0.5, 0.0)));
        let only_there = spawn_square(&mut app, 2.0, green, Vec3::ZERO);
        app.world.entity_mut(only_there).insert(Layers(2));
        let red = material(&mut app, plain(Vec3::new(1.0, 0.0, 0.0)));
        spawn_square(&mut app, 9.0, red, Vec3::new(0.0, 0.0, -2.0));
        let shown = picture(&mut renderer, &mut app);
        let stats = app.world.resource::<FrameStats>();
        assert_eq!(
            (stats.pictures, stats.missing),
            (1, 0),
            "only the screen counts"
        );
        let [red, green, _] = pixel(&shown, SIZE / 2, SIZE / 2);
        assert!(red < 5 && (green - 188).abs() < 4, "{red} {green}");
        // The rest of the image is clear.
        let [red, green, _] = pixel(&shown, SIZE / 2 + 24, SIZE / 2);
        assert!(red > 250 && green < 5, "{red} {green}");
    }
}

/// Each picture keeps its own shadows of what rests. They have to go with the quality as
/// those of the screen do: more maps than before once ended the program.
#[test]
fn pictures_keep_up_when_the_quality_of_shadows_changes() {
    let (Some(mut renderer), Some(mut anew)) = (renderer(false), renderer(false)) else {
        return;
    };
    let mut app = world(Look::default());
    let camera = with_picture(&mut app, Drawing::Always);
    app.world
        .get_mut::<PictureCamera>(camera)
        .unwrap()
        .camera
        .sky = true;
    app.world.spawn((
        DirectionalLight::default(),
        Layers(u32::MAX),
        Transform::default().looking_at(Vec3::new(-0.5, -0.7, -0.4), Vec3::Y),
    ));
    let white = material(&mut app, Material::lit(Vec4::ONE));
    for (size, z) in [(8.0, -2.0), (2.0, 0.0)] {
        let thing = spawn_square(&mut app, size, white, Vec3::new(0.0, 0.0, z));
        app.world.entity_mut(thing).insert(Layers(3));
    }
    // Near and far, so that there is one for each map.
    let moving = [1.0, -8.0, -20.0, -35.0, -50.0].map(|z| {
        let thing = spawn_square(&mut app, 1.0, white, Vec3::new(-2.0, 0.0, z));
        app.world.entity_mut(thing).insert(Layers(3));
        thing
    });
    for shadows in [Detail::Low, Detail::High, Detail::Medium, Detail::High] {
        let mut quality = Quality {
            auto_tune: false,
            ..Default::default()
        };
        quality.set_part(QualityPart::Shadows, Some(shadows));
        app.world.insert_resource(quality);
        let mut shown = picture(&mut renderer, &mut app);
        // Until they are kept, which is only worth it if something else moves.
        for _ in 0..30 {
            for thing in moving {
                let mut place = app.world.get_mut::<Transform>(thing).unwrap();
                place.translation.x += 0.02;
            }
            shown = picture(&mut renderer, &mut app);
        }
        let fresh = picture(&mut anew, &mut app);
        assert!(shown.rgba == fresh.rgba, "different with {shadows:?}");
    }
}

#[test]
fn an_image_gets_a_copy_of_the_screen() {
    for (srgb, level) in [(false, QualityLevel::High), (true, QualityLevel::Low)] {
        let Some(mut renderer) = renderer(srgb) else {
            return;
        };
        let mut app = world(Look::default());
        app.world.resource_mut::<Quality>().level = level;
        let camera = with_picture(&mut app, Drawing::Done);
        let red = material(&mut app, plain(Vec3::new(1.0, 0.0, 0.0)));
        let left = spawn_square(&mut app, 9.0, red, Vec3::new(-4.5, 0.0, -2.0));
        let green = material(&mut app, plain(Vec3::new(0.0, 0.5, 0.0)));
        spawn_square(&mut app, 9.0, green, Vec3::new(4.5, 0.0, -2.0));
        // Another camera draws blue over all of it, which the copy is without.
        let order = 5;
        let over = Camera {
            order,
            clear: None,
            sky: false,
            ..Camera::perspective()
        };
        let place = Transform::from_xyz(0.0, 0.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y);
        let over = app.world.spawn((over, Layers(4), place)).id();
        let blue = material(&mut app, plain(Vec3::new(0.0, 0.0, 1.0)));
        let cover = spawn_square(&mut app, 20.0, blue, Vec3::ZERO);
        app.world.entity_mut(cover).insert(Layers(4));
        // The lower right quarter.
        let copy = ScreenCopy {
            before: order,
            corner: Vec2::splat(0.5),
            size: Vec2::splat(0.5),
        };
        app.world.entity_mut(camera).insert(copy);
        let shown = picture(&mut renderer, &mut app);
        assert!(pixel(&shown, SIZE / 2, SIZE / 2)[2] > 250);
        assert!(app.world.get::<ScreenCopy>(camera).is_none(), "one time");
        app.world.despawn(over);
        app.world.despawn(left);
        let shown = picture(&mut renderer, &mut app);
        let [red, green, blue] = pixel(&shown, SIZE / 2 - 4, SIZE / 2);
        assert!(
            red < 5 && (green - 188).abs() < 4 && blue < 5,
            "{red} {green} {blue}"
        );
    }
}

#[test]
fn an_image_can_be_drawn_once() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let mut app = world(Look::default());
    let camera = with_picture(&mut app, Drawing::Once);
    let white = material(&mut app, plain(Vec3::ONE));
    let thing = spawn_square(&mut app, 2.0, white, Vec3::ZERO);
    app.world.entity_mut(thing).insert(Layers(2));
    picture(&mut renderer, &mut app);
    let drawing = app.world.get::<PictureCamera>(camera).unwrap().drawing;
    assert_eq!(drawing, Drawing::Done);
    app.world.despawn(thing);
    let shown = picture(&mut renderer, &mut app);
    assert!(pixel(&shown, SIZE / 2, SIZE / 2)[0] > 250);
}

#[test]
fn a_picture_can_show_itself() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let mut app = world(Look::default());
    let camera = with_picture(&mut app, Drawing::Always);
    app.world.entity_mut(camera).insert(Layers(1));
    for _ in 0..3 {
        picture(&mut renderer, &mut app);
    }
}

#[test]
fn things_on_top_hide_what_is_in_front_of_them() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    // Also where the picture keeps true light.
    for look in [Look::default(), glowing(0.001)] {
        on_top(&mut renderer, look);
    }
}

fn on_top(renderer: &mut Renderer, look: Look) {
    let mut app = world(look);
    let on_top = Material {
        on_top: true,
        ..plain(Vec3::X)
    };
    let on_top = material(&mut app, on_top);
    let first = spawn_square(&mut app, 2.0, on_top, Vec3::ZERO);
    let green = Material {
        on_top: true,
        ..plain(Vec3::Y)
    };
    let green = material(&mut app, green);
    spawn_square(&mut app, 2.0, green, Vec3::new(0.0, 0.0, -1.0));
    let blue = material(&mut app, plain(Vec3::Z));
    spawn_square(&mut app, 3.0, blue, Vec3::new(0.0, 0.0, 2.0));
    let shown = picture(renderer, &mut app);
    let red = pixel(&shown, SIZE / 2, SIZE / 2);
    assert!(red[0] > 250 && red[1] < 5, "{red:?}");
    app.world.entity_mut(first).insert(DrawOrder(-1));
    let shown = picture(renderer, &mut app);
    let green = pixel(&shown, SIZE / 2, SIZE / 2);
    assert!(green[1] > 250 && green[0] < 5, "{green:?}");
}

#[test]
fn turns_decide_between_things_equally_far_away() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let mut app = world(Look::default());
    // Exactly where the camera is, as in interfaces of pages.
    let mut cameras = app.world.query::<(&mut Camera, &mut Transform)>();
    for (mut camera, mut place) in cameras.iter_mut(&mut app.world) {
        *place = Transform::default();
        camera.projection = Projection::Orthographic {
            height: 4.0,
            near: -10.0,
            far: 10.0,
        };
    }
    let mut on_top = |color, y| {
        let on_top = Material {
            on_top: true,
            ..plain(color)
        };
        let on_top = material(&mut app, on_top);
        spawn_square(&mut app, 3.0, on_top, Vec3::new(0.0, y, 0.0))
    };
    let squares = [on_top(Vec3::X, 1.0), on_top(Vec3::Y, -1.0)];
    for last in 0..2 {
        app.world.entity_mut(squares[last]).insert(DrawTurn(2));
        app.world.entity_mut(squares[1 - last]).insert(DrawTurn(1));
        let shown = picture(&mut renderer, &mut app);
        let color = pixel(&shown, SIZE / 2, SIZE / 2);
        assert!(color[last] > 250 && color[1 - last] < 5, "{color:?}");
    }
}

/// Red in the middle and blue behind it, with a change to the red material.
fn red_before_blue(renderer: &mut Renderer, red: Material, camera: Option<Vec4>) -> Image {
    let mut app = world(Look::default());
    let red = material(&mut app, red);
    spawn_square(&mut app, 2.0, red, Vec3::ZERO);
    let blue = material(&mut app, plain(Vec3::Z));
    spawn_square(&mut app, 3.0, blue, Vec3::new(0.0, 0.0, -1.0));
    let mut cameras = app.world.query::<&mut Camera>();
    for mut found in cameras.iter_mut(&mut app.world) {
        found.near_plane = camera;
    }
    picture(renderer, &mut app)
}

#[test]
fn planes_cut_things_and_pictures() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let is = |shown: &Image, (x, y): (u32, u32), channel: usize| {
        let color = pixel(shown, x, y);
        assert!(color[channel] > 200, "{color:?} at {x} {y}");
    };
    let (middle, near) = (SIZE / 2, SIZE / 25);
    // Only the left half stays, then only its upper part.
    for transparency in [Transparency::None, Transparency::Blend] {
        let mut red = Material {
            cuts: vec![Vec4::new(-1.0, 0.0, 0.0, 0.0)],
            transparency,
            ..plain(Vec3::X)
        };
        let shown = red_before_blue(&mut renderer, red.clone(), None);
        is(&shown, (middle - near, middle + near), 0);
        is(&shown, (middle + near, middle + near), 2);
        red.cuts.push(Vec4::Y);
        let shown = red_before_blue(&mut renderer, red, None);
        is(&shown, (middle - near, middle - near), 0);
        is(&shown, (middle - near, middle + near), 2);
    }
    // A picture that begins behind the red square does not show it.
    let begins = Some(Vec4::new(0.0, 0.0, -1.0, -0.5));
    let shown = red_before_blue(&mut renderer, plain(Vec3::X), begins);
    is(&shown, (middle, middle), 2);
    let slanted = Vec3::new(-0.4, 0.0, -1.0).normalize().extend(0.0);
    let shown = red_before_blue(&mut renderer, plain(Vec3::X), Some(slanted));
    is(&shown, (middle - near, middle), 0);
    is(&shown, (middle + near, middle), 2);
}

#[test]
fn marks_lie_on_what_is_in_the_same_place() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    for (offset, channel) in [(-4.0, 1), (4.0, 0)] {
        let mut app = world(Look::default());
        let red = material(&mut app, plain(Vec3::X));
        spawn_square(&mut app, 3.0, red, Vec3::ZERO);
        let mark = Material {
            depth_offset: Vec2::splat(offset),
            ..plain(Vec3::Y)
        };
        let mark = material(&mut app, mark);
        spawn_square(&mut app, 2.0, mark, Vec3::ZERO);
        let shown = picture(&mut renderer, &mut app);
        let color = pixel(&shown, SIZE / 2, SIZE / 2);
        assert!(color[channel] > 200, "{offset}: {color:?}");
    }
}

#[test]
fn who_stands_lower_is_in_front() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let mut app = world(Look::default());
    let mut spawn = |color: Vec3, y: f32| {
        let sprite = Sprite {
            size: Vec2::splat(3.0),
            color: color.extend(1.0),
            ..Default::default()
        };
        let place = Transform::from_xyz(0.0, y, 0.0);
        let foot = SpriteFoot { below: 1.0 };
        app.world.spawn((sprite, foot, place)).id()
    };
    let red = spawn(Vec3::X, -0.2);
    spawn(Vec3::Y, 0.2);
    let shown = picture(&mut renderer, &mut app);
    let [r, g, _] = pixel(&shown, SIZE / 2, SIZE / 2);
    assert!(r > 200 && g < 50, "{r} {g}");
    // Walks up, behind the other one.
    app.world.get_mut::<Transform>(red).unwrap().translation.y = 0.6;
    let shown = picture(&mut renderer, &mut app);
    let [r, g, _] = pixel(&shown, SIZE / 2, SIZE / 2);
    assert!(g > 200 && r < 50, "{r} {g}");
}

#[test]
fn sprites_can_stand_in_a_3d_world() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let mut app = world(Look::default());
    // The left half of its picture is a hole.
    let half = Image {
        width: 2,
        height: 1,
        rgba: vec![255, 0, 0, 0, 255, 0, 0, 255],
        nearest: true,
    };
    let image = app.world.resource_mut::<Assets<Image>>().add(half);
    let sprite = Sprite {
        image: Some(image),
        size: Vec2::splat(4.0),
        unlit: true,
        ..Default::default()
    };
    app.world
        .spawn((sprite, Standing::default(), Transform::default()));
    let wall = app
        .world
        .resource_mut::<Assets<Material>>()
        .add(plain(Vec3::Y));
    let mesh = app
        .world
        .resource_mut::<Assets<Mesh>>()
        .add(Mesh::cuboid(Vec3::splat(1.0)));
    let behind = MeshRenderer {
        mesh,
        material: wall,
    };
    let behind = app
        .world
        .spawn((behind, Transform::from_xyz(0.0, 0.0, -5.0)))
        .id();
    // From wherever one looks, it shows its front, and what is behind the hole.
    for (eye, wall) in [
        (Vec3::new(0.0, 0.0, 10.0), Vec3::new(-1.0, 0.0, -5.0)),
        (Vec3::new(10.0, 0.0, 0.0), Vec3::new(-5.0, 0.0, 1.0)),
    ] {
        let mut cameras = app.world.query::<(&Camera, &mut Transform)>();
        let (_, mut camera) = cameras.iter_mut(&mut app.world).next().unwrap();
        *camera = Transform::from_translation(eye).looking_at(Vec3::ZERO, Vec3::Y);
        app.world.get_mut::<Transform>(behind).unwrap().translation = wall;
        let shown = picture(&mut renderer, &mut app);
        let [r, g, _] = pixel(&shown, SIZE / 2 + SIZE / 16, SIZE / 2);
        assert!(r > 150 && g < 50, "{eye}: {r} {g}");
        let [r, g, _] = pixel(&shown, SIZE / 2 - SIZE / 16, SIZE / 2);
        assert!(g > 150 && r < 50, "{eye}: {r} {g}");
    }
}

#[test]
fn pictures_from_all_around_are_as_deep_as_what_they_show() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let mut app = world(Look::default());
    let [colors, bumps] = [
        // Both halves are red. The left one is near, and the right one far.
        [255, 0, 0, 255, 255, 0, 0, 255],
        [128, 128, 255, 255, 128, 128, 255, 5],
    ]
    .map(|rgba| Image {
        width: 2,
        height: 1,
        rgba: rgba.to_vec(),
        nearest: true,
    });
    let mut images = app.world.resource_mut::<Assets<Image>>();
    let (colors, bumps) = (images.add(colors), images.add(bumps));
    app.world
        .get_resource_or_insert_with(NormalImages::default)
        .insert(colors, bumps);
    let sprite = Sprite {
        image: Some(colors),
        size: Vec2::splat(4.0),
        unlit: true,
        ..Default::default()
    };
    let views = SpriteViews {
        columns: 1,
        sides: 1,
        reach: Vec2::splat(2.0),
        below: 2.0,
        depth: 4.0,
        ..Default::default()
    };
    let shown = app.world.spawn((sprite, views, Transform::default())).id();
    let green = app
        .world
        .resource_mut::<Assets<Material>>()
        .add(plain(Vec3::Y));
    let wall = Mesh::cuboid(Vec3::new(4.0, 4.0, 0.1));
    let wall = app.world.resource_mut::<Assets<Mesh>>().add(wall);
    let wall = MeshRenderer {
        mesh: wall,
        material: green,
    };
    // Through the middle of the object, so it hides what is far of it.
    app.world.spawn((wall, Transform::default()));
    let mut cameras = app.world.query::<(&Camera, &mut Transform)>();
    let (_, mut camera) = cameras.iter_mut(&mut app.world).next().unwrap();
    *camera = Transform::from_xyz(0.0, 0.0, 10.0);
    for smooth in [true, false] {
        app.world.get_mut::<SpriteViews>(shown).unwrap().smooth = smooth;
        let shown = picture(&mut renderer, &mut app);
        let [r, g, _] = pixel(&shown, SIZE / 2 - SIZE / 16, SIZE / 2);
        assert!(r > 150 && g < 50, "{smooth}, near: {r} {g}");
        let [r, g, _] = pixel(&shown, SIZE / 2 + SIZE / 16, SIZE / 2);
        assert!(g > 150 && r < 50, "{smooth}, far: {r} {g}");
    }
}

#[test]
fn pictures_from_all_around_turn_to_the_camera() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    // The front is red, and then it turns against the clock.
    const SIDES: [[u8; 4]; 4] = [
        [255, 0, 0, 255],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
        [255, 255, 0, 255],
    ];
    let mut app = world(Look::default());
    let mut images = app.world.resource_mut::<Assets<Image>>();
    let mut sheet = |pixels: [[u8; 4]; 4]| {
        images.add(Image {
            width: 4,
            height: 1,
            rgba: pixels.concat(),
            nearest: true,
        })
    };
    let (colors, bumps) = (sheet(SIDES), sheet([[128, 128, 255, 128]; 4]));
    app.world
        .get_resource_or_insert_with(NormalImages::default)
        .insert(colors, bumps);
    let sprite = Sprite {
        image: Some(colors),
        size: Vec2::splat(4.0),
        unlit: true,
        ..Default::default()
    };
    let views = SpriteViews {
        columns: 4,
        sides: 4,
        blend: 0.0,
        reach: Vec2::splat(2.0),
        below: 2.0,
        depth: 4.0,
        ..Default::default()
    };
    app.world.spawn((sprite, views, Transform::default()));
    for (eye, side) in [
        (Vec3::new(0.0, 0.0, 10.0), 0),
        (Vec3::new(-10.0, 0.0, 0.1), 1),
        (Vec3::new(0.0, 0.0, -10.0), 2),
        (Vec3::new(10.0, 0.0, -0.1), 3),
        (Vec3::new(0.0, 7.0, 7.0), 0),
    ] {
        let mut cameras = app.world.query::<(&Camera, &mut Transform)>();
        let (_, mut camera) = cameras.iter_mut(&mut app.world).next().unwrap();
        *camera = Transform::from_translation(eye).looking_at(Vec3::ZERO, Vec3::Y);
        let shown = picture(&mut renderer, &mut app);
        // It is as wide from everywhere, because it faces the camera.
        for x in [SIZE / 2 - SIZE / 10, SIZE / 2, SIZE / 2 + SIZE / 10] {
            let seen = pixel(&shown, x, SIZE / 2);
            for (seen, wanted) in seen.into_iter().zip(SIDES[side]).take(3) {
                assert_eq!(seen > 120, wanted > 0, "from {eye} at {x}: {seen}");
            }
        }
    }
}

/// Their colors take a quarter of the memory. Their depth stays as it is.
#[test]
fn pictures_from_all_around_keep_their_depth_exact() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    if Family::of(renderer.device().features()).is_none() {
        return;
    }
    const SIDE: u32 = 256;
    let mut app = world(Look::default());
    let mut images = app.world.resource_mut::<Assets<Image>>();
    let [colors, bumps] = [[200, 90, 40, 255], [128, 128, 255, 90]].map(|pixel: [u8; 4]| {
        images.add(Image {
            width: SIDE,
            height: SIDE,
            rgba: pixel.repeat((SIDE * SIDE) as usize),
            nearest: false,
        })
    });
    app.world
        .get_resource_or_insert_with(NormalImages::default)
        .insert(colors, bumps);
    let sprite = Sprite {
        image: Some(colors),
        ..Default::default()
    };
    let views = SpriteViews {
        columns: 1,
        sides: 1,
        depth: 1.0,
        smooth: true,
        ..Default::default()
    };
    app.world.spawn((sprite, views, Transform::default()));
    picture(&mut renderer, &mut app);
    let exact: u64 = (0..9)
        .map(|level| 4 * u64::from(SIDE >> level).pow(2))
        .sum();
    // The last levels take a whole block each.
    let packed = exact / 4 + 2 * 16 - 5;
    let stats = app.world.resource::<FrameStats>();
    assert_eq!(stats.image_memory, packed + exact);
}

#[test]
fn images_can_be_turned() {
    let mut material = Material::lit(Vec4::ONE);
    material.uv = Vec4::new(2.0, 1.0, 0.0, 0.0);
    material.turn_images(std::f32::consts::FRAC_PI_2);
    let place = |uv: Vec2| {
        Vec2::new(
            uv.x * material.uv.x + uv.y * material.uv_slant.x + material.uv.z,
            uv.y * material.uv.y + uv.x * material.uv_slant.y + material.uv.w,
        )
    };
    assert!(place(Vec2::new(0.25, 0.5)).abs_diff_eq(Vec2::splat(0.5), 1e-5));
    assert!(place(Vec2::new(0.75, 0.5)).abs_diff_eq(Vec2::new(0.5, -0.5), 1e-5));
}

#[test]
fn nothing_is_clear_in_an_image_with_a_sky() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    // Unlit things say in the alpha that they are no light.
    let mut app = world(glowing(0.001));
    let camera = with_picture(&mut app, Drawing::Always);
    app.world
        .get_mut::<PictureCamera>(camera)
        .unwrap()
        .camera
        .sky = true;
    let green = material(&mut app, plain(Vec3::Y));
    let only_there = spawn_square(&mut app, 2.0, green, Vec3::ZERO);
    app.world.entity_mut(only_there).insert(Layers(2));
    let red = material(&mut app, plain(Vec3::X));
    spawn_square(&mut app, 9.0, red, Vec3::new(0.0, 0.0, -2.0));
    let shown = picture(&mut renderer, &mut app);
    let [red, green, _] = pixel(&shown, SIZE / 2, SIZE / 2);
    assert!(red < 5 && green > 250, "{red} {green}");
}

#[test]
fn a_picture_made_of_letters_keeps_its_colors_and_shows_dots() {
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let mut app = world(Look::default());
    square(&mut app, 4.0, plain(Vec3::new(0.7, 0.1, 0.05)));
    let usual = picture(&mut renderer, &mut app);
    app.insert_resource(Ascii(true));
    let letters = picture(&mut renderer, &mut app);
    let middle = |image: &Image| -> Vec<[i32; 3]> {
        let at = (56..72).flat_map(|y| (56..72).map(move |x| (x, y)));
        at.map(|(x, y)| pixel(image, x, y)).collect()
    };
    let (usual, letters) = (middle(&usual), middle(&letters));
    assert!(usual.iter().all(|now| *now == usual[0]), "one color before");
    // Letters are bright on something darker, and all of it stays red.
    let (least, most) = (
        letters.iter().map(|now| now[0]).min().unwrap(),
        letters.iter().map(|now| now[0]).max().unwrap(),
    );
    assert!(most > least + 60, "no letters: {least} to {most}");
    assert!(letters.iter().all(|now| now[0] > now[1] * 2), "{letters:?}");
}

#[test]
fn still_things_are_joined_and_look_the_same() {
    /// Seconds, longer than anything waits to be joined again.
    const LONG: f32 = 32.0;
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let mut app = world(Look::default());
    app.world.spawn((
        DirectionalLight::default(),
        Transform::default().looking_at(Vec3::new(-0.5, -0.7, -0.4), Vec3::Y),
    ));
    // Simpler versions of meshes come from another thread, at any time.
    let culling = Culling {
        steps: false,
        ..Default::default()
    };
    app.world.insert_resource(culling);
    let mut parts = Vec::new();
    let mut shapes = Vec::new();
    for at in 0..12 {
        let shape = match at % 3 {
            0 => Mesh::cuboid(Vec3::new(1.0, 0.5 + at as f32 * 0.05, 0.8)),
            1 => Mesh::sphere(0.4 + at as f32 * 0.02),
            _ => Mesh::cuboid(Vec3::new(0.3, 1.0, 0.4 + at as f32 * 0.03)),
        };
        // Some have a color of their own.
        let color = [Vec4::ONE, Vec4::new(0.9, 0.6, 0.4, 1.0)][at / 2 % 2];
        let mesh = app.world.resource_mut::<Assets<Mesh>>().add(shape);
        let mut materials = app.world.resource_mut::<Assets<Material>>();
        let material = materials.add(Material::lit(color));
        let mut place =
            Transform::from_xyz((at % 4) as f32 * 1.4 + 0.3, (at / 4) as f32 * 1.4, 0.5);
        place.rotation = Quat::from_rotation_y(at as f32);
        // One is turned inside out, as in a mirror.
        if at == 3 {
            place.scale = Vec3::new(-1.2, 0.8, 1.0);
        }
        parts.push(
            app.world
                .spawn((MeshRenderer { mesh, material }, place))
                .id(),
        );
        shapes.push(mesh);
    }
    let mut compare = |app: &mut App, seconds: f32, joined: bool, what: &str| {
        let ticks = (seconds * 10.0) as u32;
        (0..ticks).for_each(|_| app.tick(0.1));
        let now = picture(&mut renderer, app);
        let draws = app.world.resource::<FrameStats>().draws;
        app.world.insert_resource(Culling {
            joined: false,
            ..culling
        });
        app.tick(0.0);
        let apart = picture(&mut renderer, app);
        let all = app.world.resource::<FrameStats>().draws;
        app.world.insert_resource(culling);
        let far = now.rgba.iter().zip(&apart.rgba);
        let far = far.map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        assert!(far <= 3, "{what}: colors are {far} apart");
        assert_eq!(
            draws < all,
            joined,
            "{what}: {draws} calls instead of {all}"
        );
        apart
    };
    let first = compare(&mut app, 2.0, true, "standing still");
    // The very next picture already shows what changed.
    let mut place = app.world.get_mut::<Transform>(parts[5]).unwrap();
    place.translation.y += 0.7;
    // Being switched off by `compare` takes them apart, so they are joined before.
    let moved = compare(&mut app, 0.1, false, "after moving");
    assert!(moved.rgba != first.rgba);
    type Change<'a> = &'a dyn Fn(&mut World);
    let changes: [(&str, Change); 4] = [
        ("moved", &|world| {
            world.get_mut::<Transform>(parts[1]).unwrap().translation.x -= 0.5;
        }),
        ("hidden", &|world| {
            world.entity_mut(parts[2]).insert(Disabled);
        }),
        ("gone", &|world| {
            world.despawn(parts[4]);
        }),
        ("another shape", &|world| {
            let mut meshes = world.resource_mut::<Assets<Mesh>>();
            meshes.set(shapes[8], Mesh::cuboid(Vec3::splat(1.3)));
        }),
    ];
    for (what, change) in changes {
        let before = compare(&mut app, LONG, true, what);
        (0..LONG as u32 * 10).for_each(|_| app.tick(0.1));
        change(&mut app.world);
        let after = compare(&mut app, 0.1, false, what);
        assert!(before.rgba != after.rgba, "{what} is not to be seen");
    }
}

/// Draws until nothing is made aside any more, and gives every picture.
fn settled(renderer: &mut Renderer, app: &mut App) -> Vec<Image> {
    (0..12).map(|_| picture(renderer, app)).collect()
}

/// How far two pictures are apart where they differ the most.
fn difference(one: &Image, other: &Image) -> u8 {
    let pairs = one.rgba.iter().zip(&other.rgba);
    pairs.map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0)
}

/// Rounding may change a color by so much, when a program knows its numbers before.
const ROUNDING: u8 = 2;
/// So many values may be further apart, of the 65536 in a picture: graphics drawn by the processor,
/// as on GitHub, round a grain of sand to the other side here and there. Other ground changes thousands.
const GRAINS: usize = 16;

/// Whether two pictures show the same, except for rounding.
fn looks_like(one: &Image, other: &Image) -> bool {
    let pairs = one.rgba.iter().zip(&other.rgba);
    let apart = pairs.filter(|(a, b)| a.abs_diff(**b) > ROUNDING).count();
    one.rgba.len() == other.rgba.len() && apart <= GRAINS
}

fn on_ground() -> (App, Handle<Material>) {
    let mut app = world(Look::default());
    app.insert_resource(Environment::default());
    let mut cameras = app.world.query::<(&Camera, &mut Transform)>();
    for (_, mut place) in cameras.iter_mut(&mut app.world) {
        *place = Transform::from_xyz(0.3, 1.6, 2.2).looking_at(Vec3::ZERO, Vec3::Y);
    }
    let mesh = app
        .world
        .resource_mut::<Assets<Mesh>>()
        .add(Mesh::plane(4.0, 1));
    let mut materials = app.world.resource_mut::<Assets<Material>>();
    let material = materials.add(Material::ground());
    app.world
        .spawn((MeshRenderer { mesh, material }, Transform::default()));
    (app, material)
}

fn change(app: &mut App, handle: Handle<Material>, material: Material) {
    let mut materials = app.world.resource_mut::<Assets<Material>>();
    *materials.get_mut(handle).unwrap() = material;
}

/// In browsers every kind of ground has a program of its own, which must not be seen.
#[test]
fn ground_looks_the_same_with_a_program_of_its_own() {
    let (Some(mut at_once), Some(mut aside)) = (renderer(false), renderer(false)) else {
        return;
    };
    aside.act_like_browser(false);
    let (mut app, handle) = on_ground();
    // Turf on the left, and a road on the right.
    let color = |at: u32| match at % 64 < 32 {
        true => [70, 150, 40, 255],
        false => [170, 110, 70, 255],
    };
    let picture_of_ground = Image {
        width: 64,
        height: 64,
        rgba: (0..64 * 64).flat_map(color).collect(),
        nearest: false,
    };
    let mut images = app.world.resource_mut::<Assets<Image>>();
    let picture_of_ground = images.add(picture_of_ground);
    let mut seen: Vec<Image> = Vec::new();
    for (number, road) in Road::ALL.into_iter().enumerate() {
        let edge = PathEdge::ALL[(number + 2) % PathEdge::ALL.len()];
        let mut material = Material::ground().with_road(road);
        if number > 0 {
            material = material.with_path_edge(edge, 0.4);
        }
        if number % 4 == 3 {
            material.color = Vec4::ONE;
            material.texture = Some(picture_of_ground);
        } else {
            material = material.with_path(PathShape::ALL[number % 3], 0.4);
        }
        material.extra.x = if number % 4 == 1 { 0.6 } else { 0.0 };
        change(&mut app, handle, material);
        let wanted = picture(&mut at_once, &mut app);
        let shown = settled(&mut aside, &mut app).pop().unwrap();
        let most = difference(&shown, &wanted);
        assert!(
            looks_like(&shown, &wanted),
            "{road:?} is up to {most} apart"
        );
        assert!(!seen.iter().any(|other| looks_like(other, &wanted)));
        seen.push(wanted);
    }
}

/// Without this, the simple ground would show for seconds whenever rain begins.
#[test]
fn ground_keeps_its_look_when_it_gets_wet() {
    let (Some(mut at_once), Some(mut aside)) = (renderer(false), renderer(false)) else {
        return;
    };
    aside.act_like_browser(false);
    let (mut app, handle) = on_ground();
    let is = looks_like;
    let dry = picture(&mut at_once, &mut app);
    let steps = settled(&mut aside, &mut app);
    assert!(is(&steps[steps.len() - 1], &dry));
    let mut material = Material::ground();
    material.extra.x = 0.9;
    change(&mut app, handle, material);
    let wet = picture(&mut at_once, &mut app);
    assert!(difference(&dry, &wet) > 20, "no puddles to be seen");
    let steps = settled(&mut aside, &mut app);
    assert!(is(&steps[steps.len() - 1], &wet));
    // While its program is made, the puddles do not mirror anything yet, and the
    // turf next to them is as it was.
    let turf = |image: &Image| pixel(image, SIZE - 10, SIZE - 20);
    assert!(!is(&steps[0], &wet), "nothing was made aside");
    for one in &steps {
        assert_eq!(turf(one), turf(&wet), "the simple ground was shown");
    }
}

/// An interface over a world with few pixels has those of the window.
#[test]
fn an_interface_stays_sharp_while_the_world_has_few_pixels() {
    const OVER: u32 = 2;
    let Some(mut renderer) = renderer(false) else {
        return;
    };
    let mut app = world(Look::default());
    square(&mut app, 4.0, plain(Vec3::new(0.0, 0.0, 1.0)));
    // One unit is one pixel of the window.
    app.world.spawn((
        Camera {
            order: 5,
            clear: None,
            sky: false,
            on_window: true,
            projection: Projection::Orthographic {
                height: SIZE as f32,
                near: 0.1,
                far: 100.0,
            },
            ..Camera::perspective()
        },
        Transform::from_xyz(0.0, 0.0, 10.0),
        Layers(OVER),
    ));
    let middle = SIZE as f32 / 2.0;
    let mut add = |x: f32, width: f32, color: Vec4| {
        let sprite = Sprite {
            size: Vec2::new(width, 40.0),
            color,
            unlit: true,
            ..Sprite::default()
        };
        let place = Transform::from_xyz(x + width / 2.0 - middle, 0.0, 0.0);
        app.world.spawn((sprite, place, Layers(OVER)));
    };
    // A line of one pixel beside the blue square, and a veil over part of that.
    add(10.0, 1.0, Vec4::ONE);
    add(60.0, 8.0, Vec4::new(1.0, 0.0, 0.0, 0.5));
    for antialiasing in [Detail::Off, Detail::Low, Detail::High] {
        let mut quality = Quality::default();
        quality.set_part(QualityPart::Antialiasing, Some(antialiasing));
        quality.set_resolution(Some(0.4));
        app.world.insert_resource(quality);
        let image = picture(&mut renderer, &mut app);
        let [before, line, after] = [9, 10, 11].map(|x| pixel(&image, x, SIZE / 2)[0]);
        assert!(line > 250, "{antialiasing:?}: the line is {line}");
        assert!(
            before < 40 && after < 40,
            "{antialiasing:?}: beside it are {before} and {after}"
        );
        let [red, _, blue] = pixel(&image, 64, SIZE / 2);
        assert!(
            (90..230).contains(&red) && (90..230).contains(&blue),
            "{antialiasing:?}: the veil is {red} and {blue}"
        );
        let [red, _, blue] = pixel(&image, 74, SIZE / 2);
        assert!(red < 20 && blue > 200, "the world is there: {red}, {blue}");
    }
}
