//! Checks the entries of the library and writes what the editor and the
//! website read: a picture of each in both looks, and the list.
//!
//! `real_editor --library <folder of A-Real-Engine-Assets> [entries]`

use std::path::{Path, PathBuf};
use std::sync::Arc;

use real_engine::prelude::*;
use real_engine::render::{ArtStyle, Eye, Renderer};
use real_particles::ParticleEmitter;
use real_runtime::{AssetKind, MaterialFile, Project, ProjectSettings};
use real_scene::{RawValue, Scene};

use super::entry::{is_id, is_path, is_welcome, About, Entry, Index, Kind, Listed};
use super::entry::{ABOUT, FOLDER, FORMAT};
use super::fetch::{ENTRIES, INDEX};
use crate::document::{Document, Node};
use crate::live::Live;
use crate::overlay::{Bounds, Picker};
use crate::screen::photo;
use crate::updates::hash_of;
use crate::workspace::Workspace;

/// The pictures of an entry, in the order of the looks.
pub const PICTURES: [(&str, ArtStyle); 2] = [
    ("stylized.jpg", ArtStyle::Stylized),
    ("low_poly.jpg", ArtStyle::LowPoly),
];
/// Pixels of a picture. It is drawn larger first, for smooth edges.
pub const SIZE: (u32, u32) = (480, 360);
const DRAWN: u32 = 2;
pub const QUALITY: u8 = 86;
/// How long fire burns before its picture is taken, in steps.
const BURNS: usize = 150;
const STEP: f32 = 1.0 / 60.0;
const FOV: f32 = 0.42;
/// What stands on the floor of a studio is never pictured from nearer.
const SMALLEST: f32 = 0.35;

/// With names, only the pictures of those are taken anew.
pub fn build(folder: &Path, only: &[&str], setup: fn(&mut App)) -> Result<(), String> {
    let entries = read_all(folder)?;
    if let Some(name) = only
        .iter()
        .find(|name| !entries.iter().any(|entry| entry.id == **name))
    {
        return Err(format!("there is no entry `{name}`"));
    }
    let trial = Trial::new(folder, &entries)?;
    let mut workspace = Workspace::open(&trial.0, setup, true)?;
    let mut problems = Vec::new();
    for entry in &entries {
        for problem in check(&workspace, entry, &entries) {
            problems.push(format!("{}: {problem}", entry.id));
        }
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    let mut renderer = pollster::block_on(Renderer::headless(false))?;
    let mut index = Index {
        format: FORMAT,
        entries,
    };
    for entry in &mut index.entries {
        let home = folder.join(ENTRIES).join(&entry.id);
        for (name, style) in PICTURES {
            let there = std::fs::read(home.join(name));
            let is_new = only.is_empty() || only.contains(&&*entry.id);
            if let (false, Ok(bytes)) = (is_new && !entry.card.pictured, there) {
                entry.pictures.push(listed(name, &bytes)?);
                continue;
            }
            let Some(picture) = picture_of(&mut workspace, &mut renderer, entry, style)? else {
                continue;
            };
            let mut bytes = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, QUALITY)
                .encode_image(&picture)
                .map_err(|error| error.to_string())?;
            write(&home.join(name), &bytes)?;
            entry.pictures.push(listed(name, &bytes)?);
        }
    }
    let text = serde_json::to_string_pretty(&index).map_err(|error| error.to_string())?;
    // What the editor will see has to be all of it.
    let seen = Index::read(&text)?;
    if seen.entries.len() != index.entries.len() {
        return Err("the editor would leave entries out".into());
    }
    write(&folder.join(INDEX), text.as_bytes())?;
    println!("The list has all of them.");
    Ok(())
}

/// The list without pictures, for tests.
#[cfg(test)]
pub fn index_of(folder: &Path) -> Result<String, String> {
    let index = Index {
        format: FORMAT,
        entries: read_all(folder)?,
    };
    serde_json::to_string(&index).map_err(|error| error.to_string())
}

fn write(place: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(place, bytes).map_err(|error| format!("{}: {error}", place.display()))
}

fn listed(path: &str, bytes: &[u8]) -> Result<Listed, String> {
    Ok(Listed {
        path: path.into(),
        bytes: bytes.len() as u64,
        sha256: hash_of(bytes).ok_or("this system has no SHA-256")?,
    })
}

/// A project that has everything in the library.
struct Trial(PathBuf);

impl Trial {
    fn new(folder: &Path, entries: &[Entry]) -> Result<Self, String> {
        let place = std::env::temp_dir().join(format!("real_library_{}_trial", std::process::id()));
        std::fs::remove_dir_all(&place).ok();
        let project = Project::create(&place, ProjectSettings::default())?;
        let trial = Self(place);
        for entry in entries {
            for file in &entry.files {
                let from = folder.join(ENTRIES).join(&entry.id).join(&file.path);
                let bytes =
                    std::fs::read(&from).map_err(|error| format!("{}: {error}", from.display()))?;
                project.write(&entry.in_project(&file.path), bytes)?;
            }
        }
        Ok(trial)
    }
}

impl Drop for Trial {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn read_all(folder: &Path) -> Result<Vec<Entry>, String> {
    let home = folder.join(ENTRIES);
    let found = std::fs::read_dir(&home).map_err(|error| format!("{}: {error}", home.display()))?;
    let mut names: Vec<String> = found
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let mut entries = Vec::new();
    let mut problems = Vec::new();
    for id in names {
        match read(&home.join(&id), &id) {
            Ok(entry) => entries.push(entry),
            Err(problem) => problems.push(format!("{id}: {problem}")),
        }
    }
    match problems.is_empty() {
        true => Ok(entries),
        false => Err(problems.join("\n")),
    }
}

/// Reads one entry and checks everything that needs no engine.
fn read(home: &Path, id: &str) -> Result<Entry, String> {
    let text = std::fs::read_to_string(home.join(ABOUT))
        .map_err(|error| format!("{ABOUT} could not be read: {error}"))?;
    let card: About = ron::from_str(&text).map_err(|error| format!("{ABOUT}: {error}"))?;
    let mut files = Vec::new();
    let mut open = vec![home.to_path_buf()];
    while let Some(folder) = open.pop() {
        let found = std::fs::read_dir(&folder).map_err(|error| error.to_string())?;
        for file in found.flatten() {
            let place = file.path();
            if place.is_dir() {
                open.push(place);
                continue;
            }
            let path = place
                .strip_prefix(home)
                .map_err(|error| error.to_string())?;
            let path = path.to_string_lossy().replace('\\', "/");
            if path == ABOUT || PICTURES.iter().any(|(name, _)| *name == path) {
                continue;
            }
            if !is_path(&path) || !is_welcome(&path) {
                return Err(format!("{path} cannot be part of an entry"));
            }
            let bytes = std::fs::read(&place).map_err(|error| format!("{path}: {error}"))?;
            files.push(listed(&path, &bytes)?);
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let entry = Entry {
        id: id.into(),
        card,
        files,
        pictures: Vec::new(),
    };
    match entry.problems() {
        problems if problems.is_empty() => Ok(entry),
        problems => Err(problems.join("; ")),
    }
}

/// Whether the engine understands all of it, and whether everything it names
/// comes along.
fn check(workspace: &Workspace, entry: &Entry, all: &[Entry]) -> Vec<String> {
    let mut problems = Vec::new();
    let registry = workspace.registry();
    let own = |id: &str| id == entry.id || entry.card.needs.iter().any(|need| need == id);
    for need in &entry.card.needs {
        if !all.iter().any(|other| other.id == *need) {
            problems.push(format!("needs `{need}`, which is not there"));
        }
    }
    for file in &entry.files {
        let name = entry.in_project(&file.path);
        let kind = AssetKind::of(&name);
        let place = workspace.project.path(&name);
        let is_text = !matches!(
            kind,
            Some(AssetKind::Image | AssetKind::Model | AssetKind::Sound | AssetKind::Font)
        );
        if is_text {
            let text = std::fs::read_to_string(&place).unwrap_or_default();
            for used in named(&text) {
                let mut parts = used.splitn(3, '/').skip(1);
                let (id, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
                let of = all.iter().find(|other| other.id == id);
                // A part of a model, a script as `require` names it, or the folder,
                // from which a script makes names.
                let path = path.split('#').next().unwrap_or(path);
                let is_it = |file: &Listed| file.path == path || file.path == format!("{path}.lua");
                let there = path.is_empty() && of.is_some()
                    || of.is_some_and(|of| of.files.iter().any(is_it));
                if !is_id(id) || !own(id) || !there {
                    problems.push(format!("{} names {used}, which is not there", file.path));
                }
            }
        }
        if kind == Some(AssetKind::Material) {
            let known = workspace.document.materials.contains_key(&name);
            if !known {
                problems.push(format!("{} is no material", file.path));
            }
        }
        if kind != Some(AssetKind::Prefab) {
            continue;
        }
        let scene = match Scene::read(&place) {
            Ok(scene) => scene,
            Err(error) => {
                problems.push(format!("{}: {error}", file.path));
                continue;
            }
        };
        for part in &scene.entities {
            for (component, text) in &part.components {
                let fine = registry
                    .open(component, text)
                    .and_then(|(value, _)| registry.close(component, &value));
                if let Err(error) = fine {
                    let part = part.name.as_deref().unwrap_or("a part");
                    let path = &file.path;
                    problems.push(format!("{path}, {component} of {part}: {error}"));
                }
            }
        }
    }
    problems
}

/// The files of the library that a text names in quotation marks.
fn named(text: &str) -> Vec<String> {
    let start = format!("{FOLDER}/");
    let parts = text.split(['"', '\'']);
    parts
        .filter(|part| part.starts_with(&start))
        .map(str::to_string)
        .collect()
}

/// The floor and the walls of the studio, for each kind of entry.
fn studio_color(kind: Kind) -> Vec4 {
    let [red, green, blue] = match kind {
        Kind::Play => [0.36, 0.42, 0.20],
        Kind::Systems => [0.16, 0.24, 0.42],
        Kind::Things => [0.46, 0.34, 0.24],
        Kind::Nature => [0.24, 0.42, 0.36],
        Kind::Figures => [0.26, 0.36, 0.52],
        Kind::Vehicles => [0.22, 0.42, 0.48],
        Kind::Effects => [0.07, 0.08, 0.13],
        Kind::Materials => [0.42, 0.32, 0.42],
        Kind::Sounds | Kind::Music => [0.34, 0.30, 0.46],
    };
    Vec4::new(red, green, blue, 1.0)
}

fn node(parts: &[(&str, String)]) -> Result<Node, String> {
    let mut node = Node::default();
    for (name, text) in parts {
        let text = RawValue::from_ron(text).map_err(|error| format!("{name}: {error}"))?;
        node.components.insert(name.to_string(), text.to_owned());
    }
    Ok(node)
}

/// `None` if there is nothing to see of it.
fn picture_of(
    workspace: &mut Workspace,
    renderer: &mut Renderer,
    entry: &Entry,
    style: ArtStyle,
) -> Result<Option<image::RgbImage>, String> {
    let main = entry.main();
    let shown = match AssetKind::of(&main) {
        Some(AssetKind::Prefab | AssetKind::Model) => Node {
            prefab: Some(main.clone()),
            ..Default::default()
        },
        Some(AssetKind::Material) => {
            let file = workspace.document.materials.get(&main);
            let mesh = match file.map(|file| file.surface) {
                Some(Surface::Grass) => "grass patch",
                Some(Surface::Water) => "water plane",
                _ => "sphere",
            };
            let look = format!("(mesh: {mesh:?}, material: {main:?})");
            node(&[("MeshRenderer", look)])?
        }
        _ => return Ok(None),
    };
    let materials = &workspace.document.materials;
    let is_water = materials
        .get(&main)
        .is_some_and(|file| file.surface == Surface::Water);
    let is_clear = materials
        .get(&main)
        .is_some_and(|file| file.transparency == Transparency::Blend);
    let color = studio_color(entry.card.kind);
    let mut document = Document::default();
    document.materials = workspace.document.materials.clone();
    let floor = MaterialFile {
        color,
        ..Default::default()
    };
    document.materials.insert("studio".into(), Arc::new(floor));
    let is_dark = entry.card.kind == Kind::Effects;
    let sunlight = if is_dark { 0.3 } else { 2.9 };
    document.environment = Arc::new(Environment {
        // A studio with white walls, so that colors stay as they are.
        sky: srgb(0.80, 0.82, 0.86),
        horizon: srgb(0.97, 0.95, 0.92),
        ambient: if is_dark { 0.12 } else { 0.55 },
        fog_density: 0.0,
        shadow_distance: 40.0,
        ..Default::default()
    });
    document.add(node(&[
        ("DirectionalLight", format!("(intensity: {sunlight:?})")),
        (
            "Transform",
            "(rotation: (-0.42, 0.34, 0.17, 0.82))".to_string(),
        ),
    ])?);
    let shown = document.add(shown);
    // Alone first, to see how large it is.
    let mut world = workspace.new_thumb_world();
    settle(&mut world, &document);
    let entity = world.entity(shown).ok_or("it was not made")?;
    let bounds = around(&mut world, entity);
    // The surface of water has nothing below it to lie on.
    let gap = if is_water { 1.5 } else { 0.002 };
    let low = bounds.min.y - gap;
    let floor = format!("(translation: (0.0, {low:?}, 0.0), scale: (4000.0, 1.0, 4000.0))");
    document.add(node(&[
        (
            "MeshRenderer",
            "(mesh: \"plane\", material: \"studio\")".to_string(),
        ),
        ("Transform", floor),
    ])?);
    if is_clear {
        // Something to see through it.
        for (x, seed) in [(-0.75, 3), (0.1, 5), (0.95, 9)] {
            let place = format!(
                "(translation: ({x:?}, {:?}, 1.3), scale: (0.8, 0.8, 0.8))",
                low
            );
            let look = format!("(kind: Crate, seed: {seed})");
            document.add(node(&[("Prop", look), ("Transform", place)])?);
        }
    }
    settle(&mut world, &document);
    for _ in 0..BURNS {
        real_particles::preview(&mut world.app.world, STEP);
    }
    world.app.world.insert_resource(style);
    let (camera, transform) = eye(&bounds, color, is_dark);
    let size = (SIZE.0 * DRAWN, SIZE.1 * DRAWN);
    let picture = photo(renderer, size, |renderer, view| {
        let eye = Eye {
            camera,
            transform,
            lines: &[],
            overlay: &[],
            surroundings: true,
            layers: Layers::FIRST,
        };
        renderer.render_eye(&mut world.app.world, view, size, &eye);
    })?;
    let picture = image::DynamicImage::from(picture).to_rgb8();
    let smooth = image::imageops::FilterType::Lanczos3;
    let small = image::imageops::resize(&picture, SIZE.0, SIZE.1, smooth);
    Ok(Some(small))
}

fn settle(world: &mut Live, document: &Document) {
    world.follow(document);
    let inside = &mut world.app.world;
    real_animation::preview(inside, Some(0.4));
    while real_terrain::refresh(inside, None) {}
    real_paths::refresh(inside);
    real_tiles::refresh(inside);
    world.app.update_transforms();
}

/// The space that an entry takes in the world.
fn around(world: &mut Live, entity: Entity) -> Bounds {
    let inside = &mut world.app.world;
    let seen = Picker::default().whole(inside, entity);
    let place = inside.get::<GlobalTransform>(entity).map(|place| place.0);
    let mut emitters = inside.query::<(&ParticleEmitter, &GlobalTransform)>();
    if let (Some(seen), Some(place)) = (seen, place) {
        // Flames go on above what they burn on.
        let burning = emitters.iter(inside).filter(|(it, _)| it.settings.autoplay);
        let tips = burning.map(|(_, place)| place.0.transform_point3(Vec3::Y * 1.1));
        let corners = seen.corners(place).into_iter().chain(tips);
        if let Some(bounds) = Bounds::around(corners) {
            return bounds;
        }
    }
    // Particles alone: weather fills a part of its area, and fire is as high as a child.
    let area = emitters.iter(inside).find_map(|(emitter, place)| {
        let real_particles::Shape::Box { size } = emitter.settings.shape else {
            return None;
        };
        let high = place.0.w_axis.y + size.y * 0.5;
        Some((size * 0.22, high * 0.7))
    });
    let (side, high) = area.unwrap_or((Vec3::splat(0.5), 1.3));
    Bounds {
        min: Vec3::new(-side.x, 0.0, -side.z),
        max: Vec3::new(side.x, high, side.z),
    }
}

/// From the front left and a little above. `clear` leaves out what is right in
/// front of the camera, such as a single flake of snow.
fn eye(bounds: &Bounds, color: Vec4, clear: bool) -> (Camera, Mat4) {
    let rotation = Quat::from_euler(EulerRot::YXZ, 2.6, -0.3, 0.0);
    let middle = (bounds.min + bounds.max) * 0.5;
    let mut distance = 0.01_f32;
    let shape = SIZE.0 as f32 / SIZE.1 as f32;
    for corner in bounds.corners(Mat4::IDENTITY) {
        let corner = rotation.inverse() * (corner - middle);
        let side = (corner.x.abs() / shape)
            .max(corner.y.abs())
            .max(SMALLEST * 0.5);
        distance = distance.max(corner.z + side / (FOV * 0.5).tan());
    }
    distance *= 1.02;
    let position = middle + rotation * Vec3::Z * distance;
    let camera = Camera {
        projection: Projection::Perspective {
            fov_y: FOV,
            near: distance * if clear { 0.4 } else { 0.01 },
            far: distance * 10.0 + 3000.0,
        },
        clear: Some(color),
        // The floor hides it, but the sun throws shadows only with a sky.
        sky: true,
        ..Camera::perspective()
    };
    (camera, Mat4::from_rotation_translation(rotation, position))
}
