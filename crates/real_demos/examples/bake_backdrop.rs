//! Builds the meadows behind the platformer in 3D and turns them into pictures
//! that repeat sideways:
//!
//! `cargo run -p real_demos --example bake_backdrop -- <folder>`

use real_engine::model::Model;
use real_engine::prelude::*;
use real_engine::render::Renderer;
use real_sprites::cutout::cut_out;

/// A picture that repeats after this many meters.
struct Layer {
    name: &'static str,
    width: f32,
    height: f32,
    /// Pixels in one meter.
    density: f32,
    /// How far the camera looks down.
    pitch: f32,
    /// Trees and bushes: how many, and from how small to how large.
    trees: u32,
    size: (f32, f32),
    bushes: u32,
    hills: f32,
    /// How long its blades are.
    grass: f32,
    seed: u32,
}

const LAYERS: [Layer; 2] = [
    Layer {
        name: "hills",
        width: 40.0,
        height: 15.0,
        density: 40.0,
        pitch: 0.16,
        trees: 70,
        size: (1.7, 3.4),
        bushes: 30,
        hills: 1.9,
        grass: 0.16,
        seed: 3,
    },
    Layer {
        name: "meadow",
        width: 28.0,
        height: 7.0,
        density: 64.0,
        pitch: 0.18,
        trees: 0,
        size: (0.0, 0.0),
        bushes: 26,
        hills: 0.55,
        grass: 0.34,
        seed: 8,
    },
];

struct Random(u32);

impl Random {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32
    }
}

fn main() {
    let folder = std::env::args().nth(1).expect("bake_backdrop <folder>");
    std::fs::create_dir_all(&folder).expect("cannot make the folder");
    let mut renderer =
        pollster::block_on(Renderer::headless(false)).expect("no graphics card available");
    for layer in LAYERS {
        bake(&layer, &mut renderer, &folder);
    }
}

fn bake(layer: &Layer, renderer: &mut Renderer, folder: &str) {
    let mut app = App::new();
    let world = &mut app.world;
    let mut environment = world.resource_mut::<Environment>();
    environment.fog_density = 0.0;
    environment.shadow_distance = 90.0;
    environment.shadow_resolution = 8192;
    world.resource_mut::<Quality>().level = QualityLevel::Ultra;
    world.spawn((
        DirectionalLight::default(),
        Transform::from_xyz(-1.2, 1.9, 2.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    let width = layer.width;
    // Waves that fit into the width, so that the picture repeats.
    let ground = |x: f32, z: f32| {
        let turn = x / width * std::f32::consts::TAU;
        let near = ((-z) / 12.0).clamp(0.0, 1.5);
        let wave = (turn * 2.0 + 0.4 + z * 0.10).sin() * 0.55
            + (turn * 3.0 + 2.0 - z * 0.16).sin() * 0.40
            + (turn * 5.0 + z * 0.3).sin() * 0.16;
        (wave * (0.35 + near) + near * 1.5) * layer.hills - 1.0
    };
    let mut add = |mesh: Mesh, material: Material| MeshRenderer {
        mesh: world.resource_mut::<Assets<Mesh>>().add(mesh),
        material: world.resource_mut::<Assets<Material>>().add(material),
    };
    const DEPTH: f32 = 14.0;
    let size = width * 2.0;
    let turf = Material::lit(srgb(0.36, 0.56, 0.18)).metallic_roughness(0.0, 1.0);
    // The strip reaches from the viewer to the last hill, and no farther.
    let mut land = Mesh::terrain(size, 420, |x, z| ground(x, z.clamp(-DEPTH, 2.0)));
    for vertex in &mut land.vertices {
        vertex.position[2] = vertex.position[2].clamp(-DEPTH, 2.0);
    }
    let land = add(land, turf);
    let blades = Material {
        params: Vec4::new(0.0, 0.0, 1.0, 0.0),
        ..Material::grass()
    };
    let grass = Mesh::grass(size, 420_000, layer.grass, |x, z| {
        // The same grass on both sides of the seam would need a pattern that
        // repeats. It is so fine that the seam does not show.
        (-DEPTH..2.0).contains(&z).then(|| ground(x, z))
    });
    let grass = add(grass, blades);
    world.spawn(land);
    world.spawn(grass);

    let mut read = |bytes: &[u8]| -> (MeshRenderer, f32, f32) {
        let model = Model::from_bytes(bytes).expect("a model is damaged");
        let node = model.nodes.iter().find(|node| node.mesh.is_some()).unwrap();
        let mesh = model.meshes[node.mesh.unwrap()].1.clone();
        let heights = mesh.vertices.iter().map(|vertex| vertex.position[1]);
        let (low, high) = heights.fold((f32::MAX, f32::MIN), |(low, high), y| {
            (low.min(y), high.max(y))
        });
        let mut material = Material::lit(Vec4::ONE);
        if let Some(found) = node.material.map(|index| &model.materials[index].1) {
            material = found.material.clone();
            let mut picture = |index: Option<usize>| {
                let mut images = world.resource_mut::<Assets<Image>>();
                index.map(|index| images.add(model.images[index].1.clone()))
            };
            material.texture = picture(found.texture);
            material.normal_texture = picture(found.normal_texture);
        }
        material.params.x = 0.0;
        material.params.y = material.params.y.max(0.8);
        let part = MeshRenderer {
            mesh: world.resource_mut::<Assets<Mesh>>().add(mesh),
            material: world.resource_mut::<Assets<Material>>().add(material),
        };
        (part, low, high - low)
    };
    let trees = [
        read(include_bytes!("../../../games/coin_rush/models/tree.glb")),
        read(include_bytes!("../../../games/coin_rush/models/pine.glb")),
        read(include_bytes!(
            "../../../games/coin_rush/models/tree_gold.glb"
        )),
    ];
    let bush = read(include_bytes!(
        "../../real_engine/examples/landscape/bush.glb"
    ));
    let mut bushes = world.resource_mut::<Assets<Material>>();
    if let Some(material) = bushes.get_mut(bush.0.material) {
        material.color = srgb(0.74, 0.93, 0.42);
    }

    let mut random = Random(layer.seed * 7919 + 17);
    let mut stand =
        |part: &(MeshRenderer, f32, f32), x: f32, z: f32, tall: f32, sink: f32, turn: f32| {
            let scale = tall / part.2;
            // Once more on both sides, for what reaches over the seam.
            for side in [-1.0, 0.0, 1.0] {
                let y = ground(x, z) - part.1 * scale - tall * sink;
                world.spawn((
                    part.0,
                    Transform::from_xyz(x + side * width, y, z)
                        .with_rotation(Quat::from_rotation_y(turn))
                        .with_scale(Vec3::splat(scale)),
                ));
            }
        };
    for index in 0..layer.trees {
        let kind = match random.next() {
            roll if roll < 0.46 => 0,
            roll if roll < 0.92 => 1,
            _ => 2,
        };
        let z = -1.5 - (DEPTH - 2.0) * (index as f32 / layer.trees as f32);
        let x = (random.next() - 0.5) * width;
        let tall = layer.size.0 + (layer.size.1 - layer.size.0) * random.next();
        stand(&trees[kind], x, z, tall, 0.02, random.next() * 6.3);
    }
    for _ in 0..layer.bushes {
        let z = 1.0 - (DEPTH - 1.0) * random.next();
        let x = (random.next() - 0.5) * width;
        stand(
            &bush,
            x,
            z,
            0.6 + 0.7 * random.next(),
            0.3,
            random.next() * 6.3,
        );
    }

    let turn = Quat::from_rotation_x(-layer.pitch);
    let middle = Vec3::new(1.0, layer.height * 0.5 - 1.6, 0.0);
    let camera = app
        .world
        .spawn((
            Camera::orthographic(layer.height),
            Transform::from_translation(middle + turn * Vec3::Z * 40.0).with_rotation(turn),
        ))
        .id();
    app.update_transforms();
    // Two meters more than it is wide: they show the beginning once more, and
    // the end is blended into them so that no seam shows.
    let size = [layer.width + 2.0, layer.height].map(|side| (side * layer.density).round() as u32);
    let shot = cut_out(renderer, &mut app.world, camera, (size[0], size[1]));
    let wide = size[0] - (2.0 * layer.density) as u32;
    let shot = image::RgbaImage::from_fn(wide, size[1], |x, y| {
        let here = shot.get_pixel(x, y).0.map(f32::from);
        let share = x as f32 / (size[0] - wide) as f32;
        if share >= 1.0 {
            return *shot.get_pixel(x, y);
        }
        let end = shot.get_pixel(x + wide, y).0.map(f32::from);
        let part = |i: usize| (end[i] + (here[i] - end[i]) * share).round() as u8;
        image::Rgba([part(0), part(1), part(2), part(3)])
    });
    let path = format!("{folder}/{}.png", layer.name);
    shot.save(&path).expect("could not save the picture");
    println!("saved {path}: {} by {} meters", layer.width, layer.height);
}
