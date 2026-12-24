//! Turns a built world into files of the project: the ground as a model with a
//! painted picture, its water, a prefab for every kind of thing in it, and one
//! prefab with the whole world.
//!
//! What the user is meant to change is written only once: the materials, and
//! the prefabs of trees, houses and so on. Building the world again renews the
//! rest and leaves those alone.

use std::collections::HashMap;
use std::fmt::Write;
use std::path::Path;

use real_engine::prelude::*;
use real_engine::render::{Mesh, PathEdge, Vertex};
use real_runtime::{pack_file, MaterialFile, MATERIAL_END, PREFAB_END};
use real_scene::Scene;

use super::built::{Asset, Built};
use super::glb::{self, Part};
use super::shapes;

/// Where a project keeps its worlds.
pub const FOLDER: &str = "worlds";
/// How many squares of ground one mesh has along each side. Meshes that are out
/// of view cost nothing.
const PIECE: usize = 48;
/// More squares than this along a side make the ground coarser.
const MOST_SQUARES: usize = 512;
/// Water that is less deep than this is damp ground.
const DAMP: f32 = 0.02;
const GROUND_PICTURE: u32 = 2048;
const TURF: [f32; 3] = [73.0, 138.0, 51.0];
const EARTH: [f32; 3] = [124.0, 98.0, 66.0];
/// Ways that people and wagons use. Hedges and streams are not painted.
const ROADS: [&str; 8] = [
    "lane", "road", "trail", "street", "path", "track", "alley", "freeway",
];

/// A file for the project. Without `renew` it is left alone if it exists.
pub struct File {
    pub name: String,
    pub bytes: Vec<u8>,
    pub renew: bool,
}

pub struct Made {
    pub files: Vec<File>,
    /// The prefab with the whole world.
    pub prefab: String,
    pub size: [f64; 2],
    pub things: usize,
    pub triangles: usize,
    pub notes: Vec<String>,
}

/// The name of a world's prefab.
pub fn prefab_of(world: &str) -> String {
    format!("{FOLDER}/{world}/{world}{PREFAB_END}")
}

/// Letters that every file system and scene file takes.
fn plain(name: &str) -> String {
    let keep = |c: char| match c.is_ascii_alphanumeric() || c == '-' {
        true => c,
        false => '_',
    };
    name.chars().map(keep).collect()
}

/// From Via's directions to the engine's, with the middle of the world at the
/// origin.
struct Origin([f64; 3]);

impl Origin {
    fn of(built: &Built) -> Self {
        let size = built.size();
        let x = built.corner[0] + size[0] * 0.5;
        let y = built.corner[1] + size[1] * 0.5;
        Self([x, y, built.height_at(x, y)])
    }

    fn place(&self, [x, y, z]: [f64; 3]) -> Vec3 {
        let [ox, oy, oz] = self.0;
        Vec3::new((x - ox) as f32, (z - oz) as f32, (oy - y) as f32)
    }
}

pub fn make(built: &Built, world: &str) -> Result<Made, String> {
    let origin = Origin::of(built);
    let folder = format!("{FOLDER}/{world}");
    let mut files = Vec::new();
    let mut notes = Vec::new();

    let grid = Grid::of(built);
    let mut parts = grid.land(built, &origin);
    let pieces = parts.len();
    let water = grid.water(built, &origin);
    let waters = water.len();
    parts.extend(water);
    let triangles = parts.iter().map(|part| part.mesh.indices.len() / 3).sum();
    let land = format!("{folder}/land.glb");
    files.push(File {
        name: land.clone(),
        bytes: glb::write(&parts),
        renew: true,
    });
    files.push(File {
        name: format!("{folder}/ground.png"),
        bytes: ground_picture(built)?,
        renew: true,
    });
    let ground = MaterialFile {
        texture: Some(format!("{folder}/ground.png")),
        // The picture brings the colors.
        color: [1.0; 4].into(),
        ..described(&Material::ground().with_path_edge(PathEdge::Grass, 0.4))
    };
    let ground_name = format!("{folder}/ground{MATERIAL_END}");
    files.push(material(&ground_name, &ground)?);
    let water_name = format!("{folder}/water{MATERIAL_END}");
    if waters > 0 {
        let mut water = described(&Material::water());
        // Narrow water has low waves, or they would climb its banks, and
        // little foam, or it would be white from one side to the other.
        water.params[0] = 0.03;
        water.params[3] = 0.12;
        water.extra[0] = 0.06;
        water.extra[1] = 1.2;
        files.push(material(&water_name, &water)?);
    }

    let mut scene = Text::default();
    let root = scene.add(world, None, None, &[]);
    let group = scene.add("Land", Some(root), None, &[]);
    for index in 0..pieces {
        let mesh = format!("(mesh: \"{land}#land {index}\", material: \"{ground_name}\")");
        let parts = [("MeshRenderer", mesh), ("MeshCollider", "()".into())];
        scene.add(&format!("Land {index}"), Some(group), None, &parts);
    }
    for index in 0..waters {
        let mesh = format!("(mesh: \"{land}#water {index}\", material: \"{water_name}\")");
        scene.add("Water", Some(root), None, &[("MeshRenderer", mesh)]);
    }

    let mut kinds = HashMap::new();
    for (name, asset) in &built.assets {
        if !built.placed.iter().any(|placed| placed.asset == *name) {
            continue;
        }
        let own = plain(name);
        let kind = kind_files(&folder, &own, asset, &mut notes)?;
        files.extend(kind);
        let group = scene.add(&words(name), Some(root), None, &[]);
        kinds.insert(
            name.as_str(),
            (format!("{folder}/{own}{PREFAB_END}"), group),
        );
    }
    let mut things = 0;
    for placed in &built.placed {
        let Some((prefab, group)) = kinds.get(placed.asset.as_str()) else {
            continue;
        };
        let transform = Transform {
            translation: origin.place(placed.at),
            rotation: Quat::from_rotation_y(-placed.face.to_radians() as f32),
            scale: Vec3::splat(placed.scale),
        };
        let parts = [("Transform", transform_text(&transform))];
        scene.add(&placed.name, Some(*group), Some(prefab), &parts);
        things += 1;
    }

    // These were made in the world's own places, with up as Y already.
    let [x, y, z] = origin.0;
    let shift = Transform::from_xyz(-x as f32, -z as f32, y as f32);
    for mesh in &built.meshes {
        let name = format!("{folder}/made_{}.glb", plain(&mesh.name));
        let bytes = std::fs::read(&mesh.file).map_err(|error| format!("{}: {error}", mesh.name))?;
        files.push(File {
            name: name.clone(),
            bytes,
            renew: true,
        });
        let mut parts = vec![("Transform", transform_text(&shift))];
        if mesh.solid {
            parts.push(("MeshCollider", "()".into()));
        }
        scene.add(&mesh.name, Some(root), Some(&name), &parts);
    }
    if !built.places.is_empty() {
        let group = scene.add("Places", Some(root), None, &[]);
        for place in &built.places {
            let transform = Transform::from_translation(origin.place(place.at));
            let parts = [("Transform", transform_text(&transform))];
            scene.add(&place.name, Some(group), None, &parts);
        }
    }

    let prefab = prefab_of(world);
    files.push(File {
        name: prefab.clone(),
        bytes: scene.finish()?.into_bytes(),
        renew: true,
    });
    Ok(Made {
        files,
        prefab,
        size: built.size(),
        things,
        triangles,
        notes,
    })
}

/// `tree_oak` as people write it.
fn words(name: &str) -> String {
    let mut text = name.replace(['_', '-', '/'], " ");
    if let Some(first) = text.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    text
}

fn described(material: &Material) -> MaterialFile {
    MaterialFile::describe(material, &Assets::default(), &Assets::default())
}

fn material(name: &str, file: &MaterialFile) -> Result<File, String> {
    let text = ron::ser::to_string_pretty(file, Default::default());
    Ok(File {
        name: name.into(),
        bytes: text.map_err(|error| error.to_string())?.into_bytes(),
        renew: false,
    })
}

/// The prefab of a kind of thing, and the model it shows.
fn kind_files(
    folder: &str,
    name: &str,
    asset: &Asset,
    notes: &mut Vec<String>,
) -> Result<Vec<File>, String> {
    let model = format!("{folder}/{name}.glb");
    let mut scene = Text::default();
    let mut parts = Vec::new();
    if asset.solidity.as_deref() != Some("none") {
        parts.push(("Collider", collider_text(asset)));
    }
    let root = scene.add(&words(name), None, None, &parts);
    let prefab = format!("{folder}/{name}{PREFAB_END}");
    let plant = asset
        .model
        .is_none()
        .then(|| shapes::plant(asset))
        .flatten();
    if let Some(plant) = plant {
        let [x0, y0, z0, x1, y1, _] = asset.bounds;
        let foot = Vec3::new((x0 + x1) * 0.5, z0, -(y0 + y1) * 0.5);
        let place = transform_text(&Transform::from_translation(foot));
        let plant = ron::to_string(&plant).map_err(|error| error.to_string())?;
        scene.add(
            "Plant",
            Some(root),
            None,
            &[("Transform", place), ("Plant", plant)],
        );
        return Ok(vec![File {
            name: prefab,
            bytes: scene.finish()?.into_bytes(),
            renew: false,
        }]);
    }
    let mut turned = Transform::default();
    let bytes = match &asset.model {
        Some(path) => {
            let [x, y, z] = asset.rows();
            let rows = [x, z, y.map(|part| -part), [0.0, 0.0, 0.0, 1.0]];
            let matrix = Mat4::from_cols_array_2d(&rows).transpose();
            let (scale, rotation, translation) = matrix.to_scale_rotation_translation();
            turned = Transform {
                translation,
                rotation,
                scale,
            };
            let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
            pack_file(path, &bytes)?
        }
        None => {
            if asset.source != "primitive" {
                notes.push(format!(
                    "{} has no model, so it is a simple shape.",
                    words(name)
                ));
            }
            glb::write(&[Part {
                name: "shape".into(),
                mesh: shapes::shape(asset),
            }])
        }
    };
    let place = [("Transform", transform_text(&turned))];
    scene.add("Model", Some(root), Some(&model), &place);
    Ok(vec![
        File {
            name: model,
            bytes,
            renew: true,
        },
        File {
            name: prefab,
            bytes: scene.finish()?.into_bytes(),
            renew: false,
        },
    ])
}

/// A box around what one bumps into: for a tree the trunk, not the crown.
fn collider_text(asset: &Asset) -> String {
    let [mut x0, mut y0, z0, mut x1, mut y1, z1] = asset.bounds;
    if asset.footprint.len() > 2 {
        (x0, y0, x1, y1) = asset.footprint.iter().fold(
            (
                f32::INFINITY,
                f32::INFINITY,
                f32::NEG_INFINITY,
                f32::NEG_INFINITY,
            ),
            |(a, b, c, d), [x, y]| (a.min(*x), b.min(*y), c.max(*x), d.max(*y)),
        );
    }
    let size = Vec3::new(x1 - x0, z1 - z0, y1 - y0).max(Vec3::splat(0.05));
    let middle = Vec3::new((x0 + x1) * 0.5, (z0 + z1) * 0.5, -(y0 + y1) * 0.5);
    format!(
        "(shape: Box(size: ({}, {}, {})), offset: ({}, {}, {}))",
        size.x, size.y, size.z, middle.x, middle.y, middle.z
    )
}

fn transform_text(transform: &Transform) -> String {
    let (at, turn, size) = (transform.translation, transform.rotation, transform.scale);
    format!(
        "(translation: ({}, {}, {}), rotation: ({}, {}, {}, {}), scale: ({}, {}, {}))",
        at.x, at.y, at.z, turn.x, turn.y, turn.z, turn.w, size.x, size.y, size.z
    )
}

/// A scene file that is being written.
#[derive(Default)]
struct Text {
    entities: String,
    count: usize,
}

impl Text {
    fn add(
        &mut self,
        name: &str,
        parent: Option<usize>,
        prefab: Option<&str>,
        parts: &[(&str, String)],
    ) -> usize {
        let text = |value: &str| value.replace(['"', '\\', '\n', '\r'], " ");
        let _ = write!(self.entities, "(name: Some(\"{}\"), ", text(name));
        if let Some(parent) = parent {
            let _ = write!(self.entities, "parent: Some({parent}), ");
        }
        if let Some(prefab) = prefab {
            let _ = write!(self.entities, "prefab: Some(\"{}\"), ", text(prefab));
        }
        self.entities += "components: {";
        // Everything has a place, also what only holds other things.
        if !parts.iter().any(|(name, _)| *name == "Transform") {
            self.entities += "\"Transform\": (), ";
        }
        for (name, value) in parts {
            let _ = write!(self.entities, "\"{name}\": {value}, ");
        }
        self.entities += "}),\n";
        self.count += 1;
        self.count - 1
    }

    /// Reads it once, so that a broken file never reaches the project.
    fn finish(self) -> Result<String, String> {
        let text = format!("(version: 1, entities: [\n{}])", self.entities);
        let scene = Scene::from_ron(&text).map_err(|error| error.to_string())?;
        scene.to_ron().map_err(|error| error.to_string())
    }
}

/// Which posts of the world the ground is made of.
struct Grid {
    columns: Vec<usize>,
    rows: Vec<usize>,
}

impl Grid {
    fn of(built: &Built) -> Self {
        let longest = built.posts[0].max(built.posts[1]) - 1;
        let fine = (1.0 / built.step.max(0.001)).round().max(1.0) as usize;
        let stride = fine.max(longest.div_ceil(MOST_SQUARES));
        let every = |posts: usize| {
            let mut list: Vec<usize> = (0..posts - 1).step_by(stride).collect();
            list.push(posts - 1);
            list
        };
        Self {
            columns: every(built.posts[0]),
            rows: every(built.posts[1]),
        }
    }

    fn vertex(built: &Built, origin: &Origin, i: usize, j: usize, height: &[f32]) -> Vertex {
        let [wide, deep] = built.posts;
        let at = |i: usize, j: usize| height[j * wide + i] as f64;
        let (x, y) = (i as f64 * built.step, j as f64 * built.step);
        let place = [built.corner[0] + x, built.corner[1] + y, at(i, j)];
        // Slopes over the whole ground, so that no seam shows between pieces.
        let (west, east) = (i.saturating_sub(1), (i + 1).min(wide - 1));
        let (south, north) = (j.saturating_sub(1), (j + 1).min(deep - 1));
        let right = (at(east, j) - at(west, j)) / ((east - west) as f64 * built.step);
        let ahead = (at(i, north) - at(i, south)) / ((north - south) as f64 * built.step);
        let normal = Vec3::new(-right as f32, 1.0, ahead as f32).normalize();
        let size = built.size();
        let uv = Vec2::new((x / size[0]) as f32, (1.0 - y / size[1]) as f32);
        Vertex::new(origin.place(place), normal, uv)
    }

    /// The ground in pieces, without the places where it is cut open.
    fn land(&self, built: &Built, origin: &Origin) -> Vec<Part> {
        let wide = built.posts[0];
        let mut parts = Vec::new();
        for south in (0..self.rows.len() - 1).step_by(PIECE) {
            for west in (0..self.columns.len() - 1).step_by(PIECE) {
                let columns = &self.columns[west..(west + PIECE + 1).min(self.columns.len())];
                let rows = &self.rows[south..(south + PIECE + 1).min(self.rows.len())];
                let mut mesh = Mesh::default();
                for &j in rows {
                    for &i in columns {
                        let vertex = Self::vertex(built, origin, i, j, &built.height);
                        mesh.vertices.push(vertex);
                    }
                }
                for (row, js) in rows.windows(2).enumerate() {
                    for (column, is) in columns.windows(2).enumerate() {
                        let open = !built.cut.is_empty()
                            && (js[0]..js[1]).any(|j| {
                                (is[0]..is[1]).any(|i| built.cut[j * (wide - 1) + i] != 0)
                            });
                        if !open {
                            square(&mut mesh.indices, columns.len(), column, row);
                        }
                    }
                }
                if !mesh.indices.is_empty() {
                    parts.push(Part {
                        name: format!("land {}", parts.len()),
                        mesh,
                    });
                }
            }
        }
        parts
    }

    /// The surface of the water, a little into its banks. Every pond and every
    /// stream is a mesh of its own, because one can dive only into flat water.
    fn water(&self, built: &Built, origin: &Origin) -> Vec<Part> {
        if built.water.is_empty() {
            return Vec::new();
        }
        let wide = built.posts[0];
        let (columns, rows) = (self.columns.len(), self.rows.len());
        let wet = |c: usize, r: usize| {
            let at = self.rows[r] * wide + self.columns[c];
            (built.water[at] - built.height[at] > DAMP).then_some(built.water[at])
        };
        // Dry posts next to water carry on its level, below the bank.
        let level = |c: usize, r: usize| {
            wet(c, r).unwrap_or_else(|| {
                let near: Vec<f32> = (r.saturating_sub(1)..=(r + 1).min(rows - 1))
                    .flat_map(|r| {
                        (c.saturating_sub(1)..=(c + 1).min(columns - 1)).map(move |c| (c, r))
                    })
                    .filter_map(|(c, r)| wet(c, r))
                    .collect();
                near.iter().sum::<f32>() / near.len().max(1) as f32
            })
        };
        let corners = |c: usize, r: usize| [(c, r), (c + 1, r), (c + 1, r + 1), (c, r + 1)];
        let is_wet = |c: usize, r: usize| corners(c, r).iter().any(|&(c, r)| wet(c, r).is_some());
        let mut seen = vec![false; (columns - 1) * (rows - 1)];
        let mut parts = Vec::new();
        for start in 0..seen.len() {
            let mut mesh = Mesh::default();
            let mut known: HashMap<(usize, usize), u32> = HashMap::new();
            let mut next = vec![start];
            while let Some(at) = next.pop() {
                let (c, r) = (at % (columns - 1), at / (columns - 1));
                if seen[at] || !is_wet(c, r) {
                    continue;
                }
                seen[at] = true;
                let found = corners(c, r).map(|(c, r)| {
                    *known.entry((c, r)).or_insert_with(|| {
                        let place = [
                            built.corner[0] + self.columns[c] as f64 * built.step,
                            built.corner[1] + self.rows[r] as f64 * built.step,
                            level(c, r) as f64,
                        ];
                        let vertex = Vertex::new(origin.place(place), Vec3::Y, Vec2::ZERO);
                        mesh.vertices.push(vertex);
                        mesh.vertices.len() as u32 - 1
                    })
                });
                let [a, b, c_, d] = found;
                mesh.indices.extend([a, b, c_, a, c_, d]);
                if c > 0 {
                    next.push(at - 1);
                }
                if c + 2 < columns {
                    next.push(at + 1);
                }
                if r > 0 {
                    next.push(at + 1 - columns);
                }
                if r + 2 < rows {
                    next.push(at + columns - 1);
                }
            }
            if !mesh.indices.is_empty() {
                parts.push(Part {
                    name: format!("water {}", parts.len()),
                    mesh,
                });
            }
        }
        parts
    }
}

fn square(indices: &mut Vec<u32>, columns: usize, column: usize, row: usize) {
    let a = (row * columns + column) as u32;
    let (b, d) = (a + 1, a + columns as u32);
    let c = d + 1;
    indices.extend([a, b, c, a, c, d]);
}

/// The ground from above: grass, bare earth on its roads and under its water,
/// or the colors that the world paints.
fn ground_picture(built: &Built) -> Result<Vec<u8>, String> {
    let size = built.size();
    let pixels = |meters: f64| ((meters * 5.0) as u32).clamp(128, GROUND_PICTURE);
    let (width, height) = (pixels(size[0]), pixels(size[1]));
    let (across, down) = (size[0] / width as f64, size[1] / height as f64);
    let [wide, deep] = built.posts;

    // How much of a road is at each pixel.
    let mut roads = vec![0.0_f32; (width * height) as usize];
    let is_road = |kind: &str| ROADS.iter().any(|road| kind.contains(road));
    for way in built.ways.iter().filter(|way| is_road(&way.kind)) {
        let half = way.width * 0.5;
        for ends in way.points.windows(2) {
            let [from, to] = [ends[0], ends[1]];
            let reach = half + 1.0;
            let low = |part: usize| from[part].min(to[part]) - built.corner[part] - reach;
            let high = |part: usize| from[part].max(to[part]) - built.corner[part] + reach;
            let columns = pixel(low(0) / across, width)..pixel(high(0) / across + 1.0, width);
            let first = pixel((size[1] - high(1)) / down, height);
            let last = pixel((size[1] - low(1)) / down + 1.0, height);
            for row in first..last {
                for column in columns.clone() {
                    let x = built.corner[0] + (column as f64 + 0.5) * across;
                    let y = built.corner[1] + size[1] - (row as f64 + 0.5) * down;
                    let along = [to[0] - from[0], to[1] - from[1]];
                    let length = (along[0] * along[0] + along[1] * along[1]).max(1e-9);
                    let share = ((x - from[0]) * along[0] + (y - from[1]) * along[1]) / length;
                    let share = share.clamp(0.0, 1.0);
                    let away =
                        (x - from[0] - along[0] * share).hypot(y - from[1] - along[1] * share);
                    // Not drawn with a ruler.
                    let uneven = (x * 1.7).sin() * 0.12 + (y * 2.3 + x * 0.6).sin() * 0.1;
                    let cover = ((half + uneven - away) / 0.35 + 0.5).clamp(0.0, 1.0) as f32;
                    let at = (row * width + column) as usize;
                    roads[at] = roads[at].max(cover);
                }
            }
        }
    }
    let picture = image::RgbImage::from_fn(width, height, |column, row| {
        let x = (column as f64 + 0.5) * across / built.step;
        let y = (size[1] - (row as f64 + 0.5) * down) / built.step;
        let post = (y.round() as usize).min(deep - 1) * wide + (x.round() as usize).min(wide - 1);
        let painted = built.paint.get(post).copied().flatten();
        let bed = built.water.get(post).map_or(0.0, |water| {
            ((water - built.height[post] + 0.08) / 0.16).clamp(0.0, 1.0)
        });
        let color = match painted {
            Some(color) => color.map(to_screen),
            None => {
                // Meadows are not one flat green.
                let (east, north) = (x * built.step, y * built.step);
                let shade = (east * 0.11).sin() * (north * 0.13 + east * 0.03).cos() * 0.07;
                let turf = TURF.map(|part| part * (1.0 + shade as f32));
                let bare = roads[(row * width + column) as usize].max(bed);
                [0, 1, 2].map(|part| turf[part] + (EARTH[part] - turf[part]) * bare)
            }
        };
        image::Rgb(color.map(|part| part.clamp(0.0, 255.0) as u8))
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut bytes, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(bytes.into_inner())
}

fn pixel(at: f64, most: u32) -> u32 {
    at.clamp(0.0, most as f64) as u32
}

/// From linear light to what a picture stores.
fn to_screen(part: f32) -> f32 {
    let part = part.clamp(0.0, 1.0);
    255.0
        * match part <= 0.003_130_8 {
            true => part * 12.92,
            false => 1.055 * part.powf(1.0 / 2.4) - 0.055,
        }
}

/// Writes the files into the project. Returns which ones were left alone.
pub fn write(made: &Made, project: &Path) -> Result<Vec<String>, String> {
    let mut kept = Vec::new();
    for file in &made.files {
        let path = project.join(&file.name);
        if !file.renew && path.exists() {
            kept.push(file.name.clone());
            continue;
        }
        let write = || {
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder)?;
            }
            // Written next to it first, so a crash never leaves half a file.
            let temporary = path.with_extension("tmp");
            std::fs::write(&temporary, &file.bytes)?;
            std::fs::rename(&temporary, &path)
        };
        write().map_err(|error| format!("could not write {}: {error}", file.name))?;
    }
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use super::super::built::{Place, Placed, Way};
    use super::*;

    /// A slope of 32 by 32 meters with a pond, a lane and a tree.
    pub fn small_world() -> Built {
        let posts = 33;
        let at = |index: usize| ((index % posts) as f32, (index / posts) as f32);
        let height: Vec<f32> = (0..posts * posts)
            .map(|index| {
                let (x, y) = at(index);
                let pond = (Vec2::new(x - 8.0, y - 24.0).length() < 4.0) as u32 as f32;
                5.0 + y * 0.1 - pond
            })
            .collect();
        let level = |(index, height): (usize, &f32)| {
            let (x, y) = at(index);
            let pond = Vec2::new(x - 8.0, y - 24.0).length() < 4.0;
            if pond {
                height + 0.8
            } else {
                *height
            }
        };
        Built {
            corner: [100.0, 200.0],
            posts: [posts, posts],
            step: 1.0,
            water: height.iter().enumerate().map(level).collect(),
            height,
            assets: [(
                "tree_oak".to_string(),
                Asset {
                    source: "primitive".into(),
                    primitive: Some("sphere".into()),
                    bounds: [-2.5, -2.5, 0.0, 2.5, 2.5, 7.0],
                    taxon: Some("plant/tree".into()),
                    ..Default::default()
                },
            )]
            .into(),
            placed: vec![Placed {
                name: "tree".into(),
                asset: "tree_oak".into(),
                // In the north-east.
                at: [126.0, 226.0, 7.6],
                face: 90.0,
                scale: 1.2,
            }],
            ways: vec![Way {
                kind: "lane".into(),
                width: 4.0,
                points: vec![[100.0, 206.0], [132.0, 206.0]],
            }],
            places: vec![Place {
                name: "start".into(),
                at: [116.0, 216.0, 6.6],
            }],
            ..Default::default()
        }
    }

    #[test]
    fn a_world_becomes_files_that_the_engine_reads() {
        let made = make(&small_world(), "small").unwrap();
        assert_eq!(
            (made.things, made.prefab.as_str()),
            (1, "worlds/small/small.prefab.ron")
        );
        let find = |end: &str| {
            made.files
                .iter()
                .find(|file| file.name.ends_with(end))
                .unwrap()
        };
        let land = real_engine::model::Model::from_bytes(&find("land.glb").bytes).unwrap();
        let names: Vec<&str> = land.meshes.iter().map(|(name, _)| &**name).collect();
        assert_eq!(names, ["land 0", "water 0"]);
        // The front of the ground faces up, and north is -Z.
        let ground = &land.meshes[0].1;
        let [a, b, c] =
            [0, 1, 2].map(|at| Vec3::from(ground.vertices[ground.indices[at] as usize].position));
        assert!((b - a).cross(c - a).y > 0.0);
        let highest = ground
            .vertices
            .iter()
            .max_by(|a, b| a.position[1].total_cmp(&b.position[1]));
        assert!(highest.unwrap().position[2] < -15.0);

        let scene = String::from_utf8(find("small.prefab.ron").bytes.clone()).unwrap();
        let scene = Scene::from_ron(&scene).unwrap();
        let tree = scene
            .entities
            .iter()
            .find(|one| one.name.as_deref() == Some("tree"))
            .unwrap();
        assert_eq!(
            tree.prefab.as_deref(),
            Some("worlds/small/tree_oak.prefab.ron")
        );
        let place = tree.components["Transform"].get_ron().to_string();
        assert!(place.contains("10") && place.contains("-10"), "{place}");

        // Brown on the lane, green next to it.
        let picture = image::load_from_memory(&find("ground.png").bytes)
            .unwrap()
            .to_rgb8();
        let at = |x: f32, y: f32| {
            let (width, height) = (picture.width() as f32, picture.height() as f32);
            picture
                .get_pixel(
                    (x / 32.0 * width) as u32,
                    ((1.0 - y / 32.0) * height) as u32,
                )
                .0
        };
        assert!(at(16.0, 6.0)[0] > at(16.0, 6.0)[1]);
        assert!(at(16.0, 12.0)[1] > at(16.0, 12.0)[0]);
    }

    #[test]
    fn building_again_keeps_what_the_user_changes() {
        let folder = std::env::temp_dir().join(format!("real_via_{}", std::process::id()));
        let made = make(&small_world(), "small").unwrap();
        assert!(write(&made, &folder).unwrap().is_empty());
        let tree = folder.join("worlds/small/tree_oak.prefab.ron");
        std::fs::write(&tree, "mine").unwrap();
        let kept = write(&made, &folder).unwrap();
        let after = std::fs::read_to_string(&tree).unwrap();
        std::fs::remove_dir_all(&folder).ok();
        assert_eq!(after, "mine");
        assert_eq!(kept.len(), 3, "{kept:?}");
    }
}
