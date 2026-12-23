//! Builds the ground of the platformer in 3D and turns it into pictures:
//!
//! `cargo run -p real_demos --example bake_level -- <folder>`
//!
//! The level is seen a little from above, so that every piece of ground shows
//! its top. `front_*` is the grass at the edge in front, which hides the feet of
//! whoever walks behind it. `pieces.txt` says where the pictures belong.

use real_demos::platformer::{is_ground, LEVEL};
use real_engine::prelude::*;
use real_engine::render::{Renderer, Vertex};
use real_sprites::cutout::{cut_out, normals};

/// Pixels in one meter.
const DENSITY: f32 = 96.0;
/// How far the camera looks down.
const PITCH: f32 = 0.27;
/// The ground reaches from here to there, away from the viewer and towards them.
/// Figures walk at zero.
const BACK: f32 = -1.15;
const FRONT: f32 = 0.55;
/// What is in front of this belongs to the front pictures.
const LIP: f32 = 0.27;

/// A number from 0 to 1 that is always the same for the same place.
fn chance(x: i32, y: i32, seed: u32) -> f32 {
    let mut hash = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    hash = (hash ^ seed.wrapping_mul(0xC2B2_AE3D)).wrapping_mul(0x27D4_EB2F);
    hash ^= hash >> 15;
    hash = hash.wrapping_mul(0x1656_67B1);
    (hash ^ hash >> 13) as f32 / u32::MAX as f32
}

fn smooth(x: f32, y: f32, seed: u32) -> f32 {
    let (left, low) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (across, up) = (ease(x - left), ease(y - low));
    let at = |dx: i32, dy: i32| chance(left as i32 + dx, low as i32 + dy, seed);
    let below = at(0, 0) + (at(1, 0) - at(0, 0)) * across;
    let above = at(0, 1) + (at(1, 1) - at(0, 1)) * across;
    below + (above - below) * up
}

fn solid(x: f32, y: f32) -> bool {
    let row = LEVEL.len() as i32 - 1 - y.round() as i32;
    is_ground(row, x.round() as i32)
}

/// How far this place lies inside of the ground, up to `most`.
fn depth(x: f32, y: f32, most: f32) -> f32 {
    if !solid(x, y) {
        return 0.0;
    }
    let mut nearest = most;
    let (column, line) = (x.round(), y.round());
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (cx, cy) = (column + dx as f32, line + dy as f32);
            if !solid(cx, cy) {
                let away = Vec2::new((x - cx).abs() - 0.5, (y - cy).abs() - 0.5);
                nearest = nearest.min(away.max(Vec2::ZERO).length());
            }
        }
    }
    nearest
}

/// Stones in the earth: how far this place stands out, and which stone it is.
fn stone(x: f32, y: f32) -> (f32, f32) {
    let (x, y) = (x * 1.25, y * 1.45);
    let mut best = (0.0f32, 0.0);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (cx, cy) = (x.floor() as i32 + dx, y.floor() as i32 + dy);
            if chance(cx, cy, 1) > 0.5 {
                continue;
            }
            let middle = Vec2::new(
                cx as f32 + 0.3 + 0.4 * chance(cx, cy, 2),
                cy as f32 + 0.3 + 0.4 * chance(cx, cy, 3),
            );
            let way = Vec2::new(x, y) - middle;
            let angle = way.y.atan2(way.x);
            let turn = chance(cx, cy, 4) * 6.3;
            let shape = 1.0 + 0.16 * (angle * 2.0 + turn).sin() + 0.08 * (angle * 3.0 - turn).cos();
            let radius = (0.07 + 0.17 * chance(cx, cy, 5).powi(2)) * shape;
            let inside = 1.0 - way.length() / radius;
            if inside > best.0 {
                best = (inside, chance(cx, cy, 6));
            }
        }
    }
    ((1.0 - (1.0 - best.0).powi(2)).sqrt(), best.1)
}

/// How far the turf hangs down here: blades of different lengths, side by side.
fn hang(x: f32) -> f32 {
    let mut lowest = 0.10 + 0.05 * smooth(x * 1.7, 0.0, 5);
    for (width, longest, seed) in [(0.085, 0.24, 6), (0.13, 0.32, 7), (0.05, 0.17, 8)] {
        let place = x / width;
        let index = place.floor();
        for step in -1..=1 {
            let blade = index as i32 + step;
            let middle = blade as f32 + 0.5 + 0.5 * (chance(blade, 0, seed) - 0.5);
            let length = longest * (0.45 + 0.55 * chance(blade, 1, seed));
            let across = (place - middle).abs() / 0.75;
            lowest = lowest.max(length * (1.0 - across.powf(1.6)));
        }
    }
    lowest
}

/// The side of the ground that faces the viewer.
fn earth(left: f32, right: f32, low: f32, high: f32) -> Mesh {
    const STEP: f32 = 1.0 / 80.0;
    let columns = ((right - left) / STEP).round() as u32;
    let rows = ((high - low) / STEP).round() as u32;
    let mut mesh = Mesh::default();
    let mut inside = Vec::new();
    for row in 0..=rows {
        for column in 0..=columns {
            let (x, y) = (left + column as f32 * STEP, low + row as f32 * STEP);
            // A little inwards, so that places on the edge belong to the piece.
            let deep = depth(x, y, 0.6);
            let edge = (deep / 0.22).min(1.0);
            let round = (1.0 - (1.0 - edge).powi(2)).sqrt();
            // The turf hangs over the edge.
            let mut under = 9.0f32;
            for up in 0..=24 {
                let above = up as f32 * 0.025;
                if !solid(x, y + above) {
                    under = above;
                    break;
                }
            }
            let long = hang(x);
            let mut z = FRONT - 0.30 + 0.30 * round;
            let color = if under < long {
                let tip = under / long;
                z += 0.07 + 0.05 * (1.0 - tip) + 0.02 * smooth(x * 26.0, y * 2.0, 10);
                let light = 0.62 + 0.55 * smooth(x * 24.0, y * 2.5, 9);
                Vec3::new(0.19, 0.44, 0.06).lerp(Vec3::new(0.06, 0.26, 0.05), tip) * light
            } else {
                let (out, which) = stone(x, y);
                // Soft layers of earth that run along the level.
                let bend = 0.5 * smooth(x * 0.5, 0.0, 20) + 0.16 * smooth(x * 2.1, 3.0, 21);
                let layer = smooth(x * 0.35, (y + bend) * 3.4, 22);
                let clods =
                    smooth(x * 5.0, y * 6.5, 23) * 0.6 + smooth(x * 12.0, y * 14.0, 24) * 0.4;
                z += 0.05 * clods + 0.02 * layer;
                let dark = Vec3::new(0.21, 0.085, 0.040);
                let light = Vec3::new(0.40, 0.185, 0.080);
                let mut color = dark.lerp(light, (0.25 * clods + 0.85 * layer).min(1.0));
                if out > 0.0 {
                    z += 0.10 * out;
                    let gray = Vec3::new(0.34, 0.30, 0.27).lerp(Vec3::new(0.20, 0.19, 0.21), which);
                    color = gray * (0.45 + 0.55 * out);
                }
                // In the shade of the turf, and darker farther below.
                let shade = ((under.min(1.0) - long) / 0.22).clamp(0.0, 1.0);
                let down = (deep / 0.6).clamp(0.0, 1.0);
                color * (0.42 + 0.58 * shade) * (1.12 - 0.22 * down)
            };
            let grain = 0.92 + 0.16 * smooth(x * 21.0, y * 21.0, 19);
            let mut vertex = Vertex::new(Vec3::new(x, y, z), Vec3::Z, Vec2::ZERO);
            let color = (color * grain * 255.0).clamp(Vec3::ZERO, Vec3::splat(255.0));
            vertex.color = [color.x as u8, color.y as u8, color.z as u8, 255];
            mesh.vertices.push(vertex);
            inside.push(deep > 0.0);
        }
    }
    let across = columns + 1;
    for row in 0..rows {
        for column in 0..columns {
            let a = row * across + column;
            let corners = [a, a + 1, a + across + 1, a + across];
            let filled = corners.iter().filter(|c| inside[**c as usize]).count();
            if filled == 4 {
                let [a, b, c, d] = corners;
                mesh.indices.extend([a, b, c, a, c, d]);
            }
        }
    }
    // The way each point faces comes from its neighbors.
    let places: Vec<Vec3> = mesh
        .vertices
        .iter()
        .map(|v| Vec3::from(v.position))
        .collect();
    for row in 0..=rows {
        for column in 0..=columns {
            let at = |c: u32, r: u32| places[(r.min(rows) * across + c.min(columns)) as usize];
            let dx = at(column + 1, row) - at(column.saturating_sub(1), row);
            let dy = at(column, row + 1) - at(column, row.saturating_sub(1));
            let normal = dx.cross(dy).normalize_or(Vec3::Z);
            mesh.vertices[(row * across + column) as usize].normal = normal.into();
        }
    }
    mesh
}

/// Whether the path that figures walk on goes through here. `z` is the depth.
fn worn(x: f32, z: f32) -> f32 {
    let middle = -0.12 + 0.10 * (smooth(x * 0.7, 0.0, 30) - 0.5);
    let half = 0.20 + 0.16 * smooth(x * 1.1, 5.0, 31) + 0.05 * smooth(x * 7.0, z * 7.0, 32);
    ((half - (z - middle).abs()) / 0.07).clamp(0.0, 1.0)
}

/// The top of the ground, turf with a path in it.
fn floor(left: f32, right: f32, y: f32) -> Mesh {
    const STEP: f32 = 1.0 / 60.0;
    let columns = ((right - left) / STEP).round() as u32;
    let rows = ((FRONT - BACK) / STEP).round() as u32;
    let mut mesh = Mesh::default();
    for row in 0..=rows {
        for column in 0..=columns {
            let (x, z) = (left + column as f32 * STEP, FRONT - row as f32 * STEP);
            let path = worn(x, z);
            let sand = Vec3::new(0.52, 0.29, 0.12) * (0.75 + 0.4 * smooth(x * 6.0, z * 14.0, 33));
            let turf = Vec3::new(0.10, 0.27, 0.05) * (0.8 + 0.4 * smooth(x * 9.0, z * 9.0, 34));
            let color = (turf.lerp(sand, path) * 255.0).clamp(Vec3::ZERO, Vec3::splat(255.0));
            let mut vertex = Vertex::new(Vec3::new(x, y - 0.03 * path, z), Vec3::Y, Vec2::ZERO);
            vertex.color = [color.x as u8, color.y as u8, color.z as u8, 255];
            mesh.vertices.push(vertex);
        }
    }
    let across = columns + 1;
    for row in 0..rows {
        for column in 0..columns {
            let a = row * across + column;
            let (b, c, d) = (a + 1, a + across + 1, a + across);
            mesh.indices.extend([a, b, c, a, c, d]);
        }
    }
    mesh
}

/// The parts of the level that have nothing above them: from, to, and height.
fn tops() -> Vec<(i32, i32, i32)> {
    let mut tops = Vec::new();
    let width = LEVEL[0].len() as i32;
    for row in 0..LEVEL.len() as i32 {
        let mut x = -1;
        while x <= width {
            let open = |x: i32| is_ground(row, x) && !is_ground(row - 1, x);
            if open(x) {
                let from = x;
                while open(x + 1) && x < width {
                    x += 1;
                }
                tops.push((from, x, LEVEL.len() as i32 - 1 - row));
            }
            x += 1;
        }
    }
    tops
}

/// Pieces that hang together: left, right, low and high, counted in tiles.
fn pieces() -> Vec<[i32; 4]> {
    let (width, height) = (LEVEL[0].len() as i32, LEVEL.len() as i32);
    let mut seen = std::collections::HashSet::new();
    let mut pieces = Vec::new();
    for row in 0..=height {
        for x in -1..width {
            if !is_ground(row, x) || !seen.insert((x, row)) {
                continue;
            }
            let mut piece = [x, x, row, row];
            let mut open = vec![(x, row)];
            while let Some((x, row)) = open.pop() {
                piece = [
                    piece[0].min(x),
                    piece[1].max(x),
                    piece[2].min(row),
                    piece[3].max(row),
                ];
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let next = (x + dx, row + dy);
                    let known = (-1..width).contains(&next.0) && (0..=height).contains(&next.1);
                    if known && is_ground(next.1, next.0) && seen.insert(next) {
                        open.push(next);
                    }
                }
            }
            let up = |row: i32| height - 1 - row;
            pieces.push([piece[0], piece[1], up(piece[3]), up(piece[2])]);
        }
    }
    pieces
}

/// A pole and a flag that waves: `turn` is the moment of the wave, from 0 to 1.
fn flag(turn: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let mut paint = |part: Mesh, place: Vec3, color: Vec3| {
        let base = mesh.vertices.len() as u32;
        let color = (color * 255.0).to_array().map(|part| part as u8);
        mesh.vertices
            .extend(part.vertices.into_iter().map(|mut vertex| {
                vertex.position = (Vec3::from(vertex.position) + place).into();
                vertex.color = [color[0], color[1], color[2], 255];
                vertex
            }));
        mesh.indices
            .extend(part.indices.iter().map(|index| base + index));
    };
    let pole = Vec3::new(-0.27, 0.0, 0.0);
    paint(
        Mesh::cylinder(0.045, 1.86),
        pole - Vec3::Y * 0.07,
        Vec3::new(0.45, 0.25, 0.11),
    );
    paint(
        Mesh::sphere(0.085),
        pole + Vec3::Y * 0.90,
        Vec3::new(1.0, 0.62, 0.10),
    );
    for y in [0.72, 0.18] {
        paint(
            Mesh::cylinder(0.058, 0.07),
            pole + Vec3::Y * y,
            Vec3::new(1.0, 0.62, 0.10),
        );
    }
    const COLUMNS: u32 = 40;
    const ROWS: u32 = 28;
    let place = |across: f32, down: f32| {
        let wave = (across * 6.5 - turn * std::f32::consts::TAU).sin() * across;
        // Ends in two points.
        let long = 0.70 - 0.16 * (1.0 - (down * 2.0 - 1.0).abs());
        Vec3::new(
            pole.x + 0.04 + across * long,
            0.72 - down * 0.52 - across * 0.05 + wave * 0.055,
            wave * 0.13 + 0.02,
        )
    };
    let base = mesh.vertices.len() as u32;
    for row in 0..=ROWS {
        for column in 0..=COLUMNS {
            let (across, down) = (column as f32 / COLUMNS as f32, row as f32 / ROWS as f32);
            let small = 0.01;
            let along = place(across + small, down) - place(across - small, down);
            let up = place(across, down - small) - place(across, down + small);
            let normal = along.cross(up).normalize_or(Vec3::Z);
            let mut vertex = Vertex::new(place(across, down), normal, Vec2::ZERO);
            // A gem in the middle, and a golden rim.
            let gem = (across - 0.42).abs() * 1.35 + (down - 0.5).abs();
            let rim = !(0.09..0.91).contains(&down);
            let color = match () {
                _ if gem < 0.14 => Vec3::new(0.75, 1.0, 1.0),
                _ if gem < 0.24 => Vec3::new(0.12, 0.72, 0.85),
                _ if gem < 0.29 || rim => Vec3::new(1.0, 0.62, 0.10),
                _ => Vec3::new(0.78, 0.05, 0.07),
            };
            let color = (color * 255.0).to_array().map(|part| part as u8);
            vertex.color = [color[0], color[1], color[2], 255];
            mesh.vertices.push(vertex);
        }
    }
    for row in 0..ROWS {
        for column in 0..COLUMNS {
            let a = base + row * (COLUMNS + 1) + column;
            let (b, c, d) = (a + 1, a + COLUMNS + 2, a + COLUMNS + 1);
            mesh.indices.extend([d, c, b, d, b, a]);
        }
    }
    mesh
}

fn main() {
    let folder = std::env::args().nth(1).expect("bake_level <folder>");
    std::fs::create_dir_all(&folder).expect("cannot make the folder");
    let mut app = App::new();
    let world = &mut app.world;
    let mut environment = world.resource_mut::<Environment>();
    environment.fog_density = 0.0;
    environment.shadow_distance = 60.0;
    environment.shadow_resolution = 8192;
    environment.ambient_occlusion = 1.0;
    environment.ambient_occlusion_radius = 0.35;
    world.resource_mut::<Quality>().level = QualityLevel::Ultra;
    world.spawn((
        DirectionalLight::default(),
        Transform::from_xyz(-1.2, 1.9, 2.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    let mut add = |mesh: Mesh, material: Material| MeshRenderer {
        mesh: world.resource_mut::<Assets<Mesh>>().add(mesh),
        material: world.resource_mut::<Assets<Material>>().add(material),
    };
    let soil = add(
        Mesh::default(),
        Material::lit(Vec4::ONE).metallic_roughness(0.0, 0.95),
    );
    let blades = Material {
        // No wind, and flowers in white and pink.
        params: Vec4::new(0.0, 0.0, 1.0, 0.0),
        extra: Material::grass().extra.with_w(0.30),
        ..Material::grass()
    };

    // Everything that is baked, by picture. Only one of them is in the scene at
    // a time.
    let mut renderer =
        pollster::block_on(Renderer::headless(false)).expect("no graphics card available");
    let mut list = String::new();
    let mut number = 0;
    let turn = Quat::from_rotation_x(-PITCH);
    for [left, right, low, high] in pieces() {
        // Long pieces are cut, because phones have limits.
        let whole = right - left + 1;
        let parts = (whole as f32 / 18.0).ceil() as i32;
        for part in 0..parts {
            let first = left + whole * part / parts;
            let last = left + whole * (part + 1) / parts - 1;
            let (from, to) = (first as f32 - 0.5, last as f32 + 0.5);
            let world = &mut app.world;
            let mut spawned = Vec::new();
            let mut front = Vec::new();
            let mesh = earth(from - 0.3, to + 0.3, low as f32 - 0.5, high as f32 + 0.5);
            let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
            spawned.push(world.spawn(MeshRenderer { mesh, ..soil }).id());
            for (start, end, height) in tops() {
                let (start, end) = (start as f32 - 0.5, end as f32 + 0.5);
                if end <= from || start >= to || height < low || height > high {
                    continue;
                }
                let y = height as f32 + 0.5;
                let (a, b) = (start.max(from - 0.3), end.min(to + 0.3));
                let mesh = world.resource_mut::<Assets<Mesh>>().add(floor(a, b, y));
                spawned.push(world.spawn(MeshRenderer { mesh, ..soil }).id());
                // A field of grass is cut into strips that are laid side by side.
                let strip = 2.0;
                let mut x = (a / strip).floor() * strip;
                while x < b {
                    let index = (x / strip) as i32;
                    let slide = Vec2::new(
                        (chance(index, height, 11) - 0.5) * 16.0,
                        (chance(index, height, 12) - 0.5) * 16.0,
                    );
                    for lip in [false, true] {
                        let field = Mesh::grass(20.0, 110_000, 0.30, |gx, gz| {
                            let place = Vec2::new(gx, gz) - slide;
                            let (px, pz) = (x + place.x, place.y);
                            let here = (0.0..strip).contains(&place.x)
                                && (a + 0.04..b - 0.04).contains(&px);
                            let depths = if lip { LIP..FRONT + 0.04 } else { BACK..LIP };
                            // None on the path, and short beside it.
                            let path = worn(px, pz);
                            let low = if pz > -0.1 { 0.13 } else { 0.0 };
                            let worn = 0.05 * worn(px, pz * 0.8 - 0.02) + path * 0.5 + low;
                            let ends = 0.10 * (1.0 - ((px - start).min(end - px) / 0.4).min(1.0));
                            (here && path < 0.6 && depths.contains(&pz)).then_some(-worn - ends)
                        });
                        let mesh = world.resource_mut::<Assets<Mesh>>().add(field);
                        let material = world.resource_mut::<Assets<Material>>().add(blades.clone());
                        let place = Transform::from_xyz(x - slide.x, y, -slide.y);
                        let grass = world.spawn((MeshRenderer { mesh, material }, place)).id();
                        if lip {
                            front.push(grass);
                        } else {
                            spawned.push(grass);
                        }
                    }
                    x += strip;
                }
            }
            // The picture, in tiles: a little room above for the grass.
            let below = if low < 0 { 0.0 } else { 0.35 };
            let (bottom, top) = (low as f32 - 0.5 - below, high as f32 + 1.3);
            let sides = 0.25;
            let ends = [part == 0, part == parts - 1].map(|end| if end { sides } else { 0.0 });
            let (west, east) = (from - ends[0], to + ends[1]);
            let size = (
                ((east - west) * DENSITY).round() as u32,
                ((top - bottom) * DENSITY).round() as u32,
            );
            // Looking down shortens what stands. The ground is stretched for it,
            // so that a tile stays one meter high in the picture.
            let middle = Vec3::new((west + east) * 0.5, (bottom + top) * 0.5, 0.0);
            let camera = world
                .spawn((
                    Camera::orthographic((top - bottom) * PITCH.cos()),
                    Transform::from_translation(middle + turn * Vec3::Z * 30.0).with_rotation(turn),
                ))
                .id();
            app.update_transforms();
            let world = &mut app.world;
            // Squeezed sideways by the same amount as in height.
            let squeezed = ((size.0 as f32 / PITCH.cos()).round() as u32, size.1);
            let mut save = |world: &mut World, name: &str, renderer: &mut Renderer| {
                let shot = cut_out(renderer, world, camera, squeezed);
                let filter = image::imageops::FilterType::Lanczos3;
                let shot = image::imageops::resize(&shot, size.0, size.1, filter);
                shot.save(format!("{folder}/{name}.png"))
                    .expect("could not save the picture");
                let bumps = normals(renderer, world, camera, squeezed);
                let bumps = image::imageops::resize(&bumps, size.0 / 2, size.1 / 2, filter);
                bumps
                    .save(format!("{folder}/{name}_normal.png"))
                    .expect("could not save the picture");
                list += &format!("{name} {west} {bottom} {east} {top}\n");
            };
            save(world, &format!("ground_{number}"), &mut renderer);
            for entity in spawned {
                world.despawn(entity);
            }
            save(world, &format!("front_{number}"), &mut renderer);
            world.despawn(camera);
            for entity in front {
                world.despawn(entity);
            }
            number += 1;
        }
    }
    // The flag at the end, one meter wide and two high.
    const FLAGS: u32 = 8;
    let size = (192, 384);
    let mut flags = image::RgbaImage::new(size.0 * FLAGS, size.1);
    let mut bumps = image::RgbaImage::new(size.0 * FLAGS / 2, size.1 / 2);
    let cloth = Material {
        double_sided: true,
        ..Material::lit(Vec4::ONE).metallic_roughness(0.0, 0.8)
    };
    let world = &mut app.world;
    let material = world.resource_mut::<Assets<Material>>().add(cloth);
    let camera = world
        .spawn((
            Camera::orthographic(2.0),
            Transform::from_xyz(0.0, 0.0, 20.0),
        ))
        .id();
    for index in 0..FLAGS {
        let world = &mut app.world;
        let wave = flag(index as f32 / FLAGS as f32);
        let mesh = world.resource_mut::<Assets<Mesh>>().add(wave);
        let shown = world.spawn(MeshRenderer { mesh, material }).id();
        app.update_transforms();
        let world = &mut app.world;
        let left = (index * size.0) as i64;
        let shot = cut_out(&mut renderer, world, camera, size);
        image::imageops::replace(&mut flags, &shot, left, 0);
        let shot = normals(&mut renderer, world, camera, size);
        image::imageops::replace(&mut bumps, &shot, left / 2, 0);
        world.despawn(shown);
    }
    for (name, sheet) in [("flag", flags), ("flag_normal", bumps)] {
        let path = format!("{folder}/{name}.png");
        sheet.save(path).expect("could not save the picture");
    }

    std::fs::write(format!("{folder}/pieces.txt"), list).expect("could not save the list");
    println!("saved {number} pieces of ground");
}
