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
