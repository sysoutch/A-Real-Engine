//! Reads 3D models in the glTF format, from `.glb` and `.gltf` files.

mod write;

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::panic::{catch_unwind, AssertUnwindSafe};

use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use gltf::image::Source;
use gltf::mesh::Mode;
use serde_json::{json, Value};

use crate::animation::{AnimationClip, Interpolation, Keys, Track};
use crate::render::{
    Bone, BoneWeights, Image, ImageReader, Material, Mesh, Skin, Transparency, Vertex,
};
use crate::transform::Transform;
pub use write::write_meshes;

/// Everything in a model file. Names are unique within their list.
#[derive(Debug, Clone, Default)]
pub struct Model {
    pub images: Vec<(String, Image)>,
    pub materials: Vec<(String, ModelMaterial)>,
    pub meshes: Vec<(String, Mesh)>,
    /// Parents come before their children.
    pub nodes: Vec<ModelNode>,
    pub animations: Vec<(String, AnimationClip)>,
}

/// The numbers are positions in [`Model::images`].
#[derive(Debug, Clone)]
pub struct ModelMaterial {
    /// Without its textures.
    pub material: Material,
    pub texture: Option<usize>,
    pub normal_texture: Option<usize>,
    /// Heights that go `material.extra.y` deep. Only files of this engine have
    /// them, in the `extras` of a material.
    pub height_texture: Option<usize>,
    pub surface_texture: Option<usize>,
    pub emissive_texture: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct ModelNode {
    /// Animations and skins find it by this name, so it is unique.
    pub name: String,
    pub parent: Option<usize>,
    pub transform: Transform,
    /// Position in [`Model::meshes`].
    pub mesh: Option<usize>,
    /// Position in [`Model::materials`].
    pub material: Option<usize>,
}

impl Model {
    /// Reads a file that needs no others. Use [`pack`] first for a `.gltf`
    /// with separate files.
    ///
    /// Shape keys, lights and cameras are left out.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        read(&open(bytes)?, HashMap::new(), false)
    }
}

/// Reads a model a little at a time.
pub struct ModelReader {
    file: gltf::Gltf,
    /// The images that are not unpacked yet, by their numbers in the file.
    left: Vec<usize>,
    unpacking: Option<(usize, ImageReader)>,
    images: HashMap<usize, Result<Image, String>>,
}

impl ModelReader {
    /// Takes the same files as [`Model::from_bytes`].
    pub fn new(bytes: &[u8]) -> Result<Self, String> {
        let file = open(bytes)?;
        Ok(Self {
            left: file.images().map(|image| image.index()).collect(),
            unpacking: None,
            images: HashMap::new(),
            file,
        })
    }

    /// The model with everything but its meshes and images, which are empty.
    /// This is quick.
    pub fn outline(&self) -> Result<Model, String> {
        read(&self.file, HashMap::new(), true)
    }

    /// Goes on for a few milliseconds. Gives the model once it is complete.
    pub fn step(&mut self) -> Option<Result<Model, String>> {
        if let Some((index, reader)) = &mut self.unpacking {
            if let Some(image) = reader.step() {
                self.images.insert(*index, image);
                self.unpacking = None;
            }
            return None;
        }
        if let Some(index) = self.left.pop() {
            let image = self.file.images().nth(index);
            let bytes = image.and_then(|image| image_bytes(&self.file, &image));
            self.unpacking = bytes.map(|bytes| (index, ImageReader::new(bytes.to_vec())));
            return None;
        }
        Some(read(&self.file, std::mem::take(&mut self.images), false))
    }
}

fn open(bytes: &[u8]) -> Result<gltf::Gltf, String> {
    let bytes = pack(bytes, &|_| None)?;
    // The library trusts some numbers that a damaged file can have wrong.
    catch_unwind(AssertUnwindSafe(|| gltf::Gltf::from_slice(&bytes)))
        .map_err(|_| DAMAGED.to_string())?
        .map_err(|error| explain(&bytes, error))
}

const DAMAGED: &str = "the file is damaged";

/// The file of an image. Missing files were reported while packing.
fn image_bytes<'a>(file: &'a gltf::Gltf, image: &gltf::Image) -> Option<&'a [u8]> {
    let Source::View { view, .. } = image.source() else {
        return None;
    };
    let data = file.blob.as_deref().unwrap_or_default();
    let bytes = data.get(view.offset()..view.offset() + view.length());
    Some(bytes.unwrap_or_default())
}

/// Turns a `.gltf` file and the files it refers to into a single `.glb` file.
/// `find` gets paths relative to the model. Files that are complete already
/// stay as they are.
pub fn pack<'a>(
    bytes: &'a [u8],
    find: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Result<Cow<'a, [u8]>, String> {
    let binary = bytes.starts_with(b"glTF");
    let (text, mut inside) = if binary {
        let glb = gltf::binary::Glb::from_slice(bytes).map_err(|error| error.to_string())?;
        (glb.json, glb.bin)
    } else {
        (Cow::Borrowed(bytes), None)
    };
    let mut root: Value = serde_json::from_slice(&text)
        .map_err(|error| format!("this is not a glTF model: {error}"))?;
    let refers = |list: &str| {
        let items = root[list].as_array();
        items.is_some_and(|items| items.iter().any(|item| item["uri"].is_string()))
    };
    if binary && !refers("buffers") && !refers("images") {
        return Ok(Cow::Borrowed(bytes));
    }

    let mut data: Vec<u8> = Vec::new();
    let mut add = |bytes: &[u8]| {
        data.resize(data.len().next_multiple_of(4), 0);
        let start = data.len();
        data.extend_from_slice(bytes);
        start
    };
    let mut starts = Vec::new();
    for buffer in root["buffers"].as_array().into_iter().flatten() {
        starts.push(match buffer["uri"].as_str() {
            Some(uri) => add(&fetch(uri, find)?),
            None => add(&inside.take().ok_or("the model's data is missing")?),
        });
    }
    let mut views = root["bufferViews"].as_array().cloned().unwrap_or_default();
    for view in &mut views {
        let buffer = view["buffer"].as_u64().unwrap_or(0) as usize;
        let start = starts.get(buffer).ok_or("the file is damaged")?;
        view["byteOffset"] = json!(view["byteOffset"].as_u64().unwrap_or(0) + *start as u64);
        view["buffer"] = json!(0);
    }
    let images = root.get_mut("images").and_then(Value::as_array_mut);
    for image in images.into_iter().flatten() {
        let Some(uri) = image["uri"].as_str() else {
            continue;
        };
        match fetch(uri, find) {
            Ok(bytes) => {
                let png = bytes.starts_with(&[0x89, b'P', b'N', b'G']);
                let name = image["name"].as_str().map(String::from);
                *image = json!({
                    "name": name.unwrap_or_else(|| label(uri)),
                    "bufferView": views.len(),
                    "mimeType": if png { "image/png" } else { "image/jpeg" },
                });
                views.push(json!({
                    "buffer": 0, "byteOffset": add(&bytes), "byteLength": bytes.len(),
                }));
            }
            // It still has its shape and colors.
            Err(problem) => log::warn!("{problem}"),
        }
    }
    if !data.is_empty() {
        root["bufferViews"] = Value::Array(views);
    }
    Ok(Cow::Owned(put_together(root, data)?))
}

/// A `.glb` file from its description and its data.
fn put_together(mut root: Value, mut data: Vec<u8>) -> Result<Vec<u8>, String> {
    data.resize(data.len().next_multiple_of(4), 0);
    if !data.is_empty() {
        root["buffers"] = json!([{ "byteLength": data.len() }]);
    }
    let mut text = root.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    let total = 12 + 8 + text.len() + 8 + data.len();
    let size = |length: usize| {
        let length = u32::try_from(length).map_err(|_| "the model is larger than 4 GB")?;
        Ok::<_, String>(length.to_le_bytes())
    };
    let mut glb = Vec::with_capacity(total);
    glb.extend_from_slice(b"glTF");
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&size(total)?);
    for (kind, chunk) in [(b"JSON", &text), (b"BIN\0", &data)] {
        glb.extend_from_slice(&size(chunk.len())?);
        glb.extend_from_slice(kind);
        glb.extend_from_slice(chunk);
    }
    Ok(glb)
}

/// "textures/red%20brick.png" becomes "red brick".
fn label(uri: &str) -> String {
    if uri.starts_with("data:") {
        return "image".into();
    }
    let uri = urlencoding::decode(uri).unwrap_or(Cow::Borrowed(uri));
    let file = uri.rsplit('/').next().unwrap_or(&uri);
    file.split('.').next().unwrap_or(file).into()
}

fn fetch(uri: &str, find: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<Vec<u8>, String> {
    if let Some(rest) = uri.strip_prefix("data:") {
        let (_, text) = rest
            .split_once(";base64,")
            .ok_or("the model contains data in an unknown form")?;
        return base64::decode(text).map_err(|error| error.to_string());
    }
    let path = urlencoding::decode(uri).map_err(|error| error.to_string())?;
    // A model from the internet must not pull in private files.
    let outside = path.contains(':') || path.split(['/', '\\']).any(|part| part == "..");
    if outside || path.starts_with(['/', '\\']) {
        return Err(format!("`{path}` is outside of the model's folder"));
    }
    find(&path).ok_or_else(|| format!("the model needs the file `{path}`, which is missing"))
}

/// Extensions that change how data is stored, with what to do about them.
fn explain(bytes: &[u8], error: gltf::Error) -> String {
    let needed = gltf::Gltf::from_slice_without_validation(bytes)
        .map(|model| model.document.into_json().extensions_required)
        .unwrap_or_default();
    let known = gltf::json::extensions::ENABLED_EXTENSIONS;
    match needed.iter().find(|name| !known.contains(&name.as_str())) {
        Some(name) => {
            format!("this model needs `{name}`, which is not supported. Export it uncompressed")
        }
        None => error.to_string(),
    }
}

/// `unpacked` are images that are ready already, the others are unpacked here.
fn read(
    file: &gltf::Gltf,
    unpacked: HashMap<usize, Result<Image, String>>,
    outline: bool,
) -> Result<Model, String> {
    catch_unwind(AssertUnwindSafe(|| read_all(file, unpacked, outline)))
        .unwrap_or_else(|_| Err(DAMAGED.into()))
}

fn read_all(
    file: &gltf::Gltf,
    unpacked: HashMap<usize, Result<Image, String>>,
    outline: bool,
) -> Result<Model, String> {
    let mut reader = Reader {
        file,
        data: file.blob.as_deref().unwrap_or_default(),
        unpacked,
        outline,
        model: Model::default(),
        images: HashMap::new(),
        merged: HashMap::new(),
        materials: HashMap::new(),
        meshes: HashMap::new(),
        places: HashMap::new(),
        names: HashMap::new(),
        taken: HashSet::new(),
    };
    let scene = file.default_scene().or_else(|| file.scenes().next());
    let roots: Vec<_> = match scene {
        Some(scene) => scene.nodes().collect(),
        None => return Err("the model contains no scene".into()),
    };
    for root in &roots {
        reader.measure(root, Mat4::IDENTITY, 0)?;
    }
    for root in &roots {
        reader.node(root, None);
    }
    for animation in file.animations() {
        reader.animation(&animation);
    }
    // Some files only have a movement, for characters in other files.
    if reader.model.meshes.is_empty() && reader.model.animations.is_empty() {
        return Err("the model contains nothing to show".into());
    }
    Ok(reader.model)
}

/// What the heights of a material are called in its `extras`.
pub(crate) const HEIGHTS: &str = "real_engine_heights";

/// Which texture has the heights of a material, and how deep they go.
fn heights(material: &gltf::Material) -> Option<(usize, f32)> {
    #[derive(serde::Deserialize)]
    struct Heights {
        index: usize,
        depth: f32,
    }
    let extras = material.extras().as_ref()?;
    let all: HashMap<String, serde_json::Value> = serde_json::from_str(extras.get()).ok()?;
    let own: Heights = serde_json::from_value(all.get(HEIGHTS)?.clone()).ok()?;
    own.depth
        .is_finite()
        .then_some((own.index, own.depth.clamp(0.0, 1.0)))
}

struct Reader<'a> {
    file: &'a gltf::Gltf,
    data: &'a [u8],
    unpacked: HashMap<usize, Result<Image, String>>,
    /// Leave out what is in the meshes and images.
    outline: bool,
    model: Model,
    /// From the file's numbers to the model's. `None` for unusable images.
    images: HashMap<usize, Option<usize>>,
    /// Surface textures put together from (shading, roughness and metal).
    merged: HashMap<(usize, Option<usize>), Option<usize>>,
    materials: HashMap<usize, usize>,
    /// By mesh, part and, for characters, skin.
    meshes: HashMap<(usize, usize, Option<usize>), Option<usize>>,
    /// Where each node is in the scene.
    places: HashMap<usize, Mat4>,
    /// What each node is called.
    names: HashMap<usize, String>,
    taken: HashSet<String>,
}

fn unique<T>(list: &[(String, T)], name: &str) -> String {
    not_taken(name, |name| list.iter().any(|(other, _)| other == name))
}

fn not_taken(name: &str, taken: impl Fn(&str) -> bool) -> String {
    (1..)
        .map(|number| match number {
            1 => name.to_string(),
            _ => format!("{name} {number}"),
        })
        .find(|name| !taken(name))
        .expect("numbers never run out")
}

impl<'a> Reader<'a> {
    fn measure(&mut self, node: &gltf::Node, parent: Mat4, depth: u32) -> Result<(), String> {
        // A damaged file can have nodes that contain themselves.
        if depth > 256 || self.places.contains_key(&node.index()) {
            return Err("the model's parts contain each other".into());
        }
        let place = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        self.places.insert(node.index(), place);
        let mesh_name = node.mesh().and_then(|mesh| mesh.name());
        let name = self.node_name(node.name().or(mesh_name).unwrap_or("Part"));
        self.names.insert(node.index(), name);
        node.children()
            .try_for_each(|child| self.measure(&child, place, depth + 1))
    }

    fn node_name(&mut self, name: &str) -> String {
        let name = not_taken(name, |name| self.taken.contains(name));
        self.taken.insert(name.clone());
        name
    }

    fn node(&mut self, node: &gltf::Node, parent: Option<usize>) {
        let name = self.names[&node.index()].clone();
        let mut parts = Vec::new();
        if let Some(mesh) = node.mesh() {
            for part in mesh.primitives() {
                let index = self.mesh(&mesh, &part, node.skin().as_ref());
                let material = self.material(&part.material());
                parts.extend(index.map(|index| (index, material)));
            }
        }
        let (translation, rotation, scale) = node.transform().decomposed();
        let mut own = ModelNode {
            name: name.clone(),
            parent,
            transform: Transform {
                translation: translation.into(),
                rotation: Quat::from_array(rotation).normalize(),
                scale: scale.into(),
            },
            mesh: None,
            material: None,
        };
        // The bones decide where a character is, not its node.
        let skinned = node.skin().is_some() && !parts.is_empty();
        if let ([(mesh, material)], false) = (parts.as_slice(), skinned) {
            (own.mesh, own.material) = (Some(*mesh), *material);
            parts.clear();
        }
        let index = self.model.nodes.len();
        self.model.nodes.push(own);
        for (mesh, material) in parts {
            let several = material.map(|index| self.model.materials[index].0.clone());
            let name = self.node_name(several.as_ref().unwrap_or(&name));
            self.model.nodes.push(ModelNode {
                name,
                parent: (!skinned).then_some(index),
                transform: Transform::default(),
                mesh: Some(mesh),
                material,
            });
        }
        for child in node.children() {
            self.node(&child, Some(index));
        }
    }

    fn mesh(
        &mut self,
        mesh: &gltf::Mesh,
        part: &gltf::Primitive,
        skin: Option<&gltf::Skin>,
    ) -> Option<usize> {
        let key = (mesh.index(), part.index(), skin.map(|skin| skin.index()));
        if let Some(known) = self.meshes.get(&key) {
            return *known;
        }
        let name = mesh.name().map(String::from);
        let mut name = name.unwrap_or_else(|| format!("mesh {}", mesh.index() + 1));
        if let (true, Some(material)) = (mesh.primitives().len() > 1, part.material().name()) {
            name = format!("{name} {material}");
        }
        let read = self.read_mesh(part, skin);
        if read.is_none() {
            log::warn!("`{name}` in the model has no usable triangles and is left out");
        }
        let index = read.map(|read| {
            let name = unique(&self.model.meshes, &name);
            self.model.meshes.push((name, read));
            self.model.meshes.len() - 1
        });
        self.meshes.insert(key, index);
        index
    }

    fn read_mesh(&self, part: &gltf::Primitive, skin: Option<&gltf::Skin>) -> Option<Mesh> {
        if self.outline {
            let triangles = matches!(
                part.mode(),
                Mode::Triangles | Mode::TriangleStrip | Mode::TriangleFan
            );
            let places = part.get(&gltf::Semantic::Positions);
            return places.filter(|_| triangles).map(|_| Mesh::default());
        }
        let reader = part.reader(|_| Some(self.data));
        let positions: Vec<Vec3> = reader.read_positions()?.map(Vec3::from).collect();
        let info = main_texture(&part.material());
        let set = info.as_ref().map_or(0, |info| info.tex_coord());
        let turn = info.and_then(|info| info.texture_transform());
        let place = |uv: [f32; 2]| match &turn {
            Some(turn) => {
                let (sin, cos) = turn.rotation().sin_cos();
                let uv = Vec2::from(uv) * Vec2::from(turn.scale());
                Vec2::new(cos * uv.x + sin * uv.y, cos * uv.y - sin * uv.x)
                    + Vec2::from(turn.offset())
            }
            None => uv.into(),
        };
        let mut vertices: Vec<Vertex> = positions
            .iter()
            .map(|&position| Vertex::new(position, Vec3::ZERO, Vec2::ZERO))
            .collect();
        for (vertex, uv) in vertices.iter_mut().zip(
            reader
                .read_tex_coords(set)
                .into_iter()
                .flat_map(|uvs| uvs.into_f32()),
        ) {
            vertex.uv = place(uv).into();
        }
        if let Some(colors) = reader.read_colors(0) {
            for (vertex, color) in vertices.iter_mut().zip(colors.into_rgba_u8()) {
                vertex.color = color;
            }
        }
        let has_normals = reader.read_normals().is_some();
        for (vertex, normal) in vertices
            .iter_mut()
            .zip(reader.read_normals().into_iter().flatten())
        {
            vertex.normal = normal;
        }

        let count = vertices.len() as u32;
        let order: Vec<u32> = match reader.read_indices() {
            Some(indices) => indices.into_u32().collect(),
            None => (0..count).collect(),
        };
        let triangles: Vec<[u32; 3]> = match part.mode() {
            Mode::Triangles => order.as_chunks().0.to_vec(),
            Mode::TriangleStrip => order
                .windows(3)
                .enumerate()
                .map(|(index, t)| match index % 2 {
                    0 => [t[0], t[1], t[2]],
                    _ => [t[1], t[0], t[2]],
                })
                .collect(),
            Mode::TriangleFan => order
                .windows(2)
                .skip(1)
                .map(|t| [order[0], t[0], t[1]])
                .collect(),
            _ => Vec::new(),
        };
        let mut indices: Vec<u32> = triangles
            .into_iter()
            .filter(|triangle| triangle.iter().all(|&index| index < count))
            .flatten()
            .collect();

        let mut skin = skin.and_then(|skin| self.skin(&mut vertices, part, skin));
        if !has_normals {
            // Then every triangle is meant to be flat.
            vertices = indices.iter().map(|&i| vertices[i as usize]).collect();
            if let Some(skin) = &mut skin {
                let weights = indices.iter().map(|&i| skin.weights[i as usize]);
                skin.weights = weights.collect();
            }
            indices = (0..vertices.len() as u32).collect();
            for triangle in vertices.as_chunks_mut::<3>().0 {
                let [a, b, c] = [0, 1, 2].map(|corner| Vec3::from(triangle[corner].position));
                let normal = (b - a).cross(c - a).normalize_or(Vec3::Y);
                triangle.iter_mut().for_each(|v| v.normal = normal.into());
            }
        }
        (!indices.is_empty()).then_some(Mesh {
            vertices,
            indices,
            skin,
            heat: Vec::new(),
            extras: Vec::new(),
        })
    }

    /// Which bones hold the vertices. Also moves the mesh to where the model
    /// has it: files often store it in other units or lying down.
    fn skin(
        &self,
        vertices: &mut [Vertex],
        part: &gltf::Primitive,
        skin: &gltf::Skin,
    ) -> Option<Skin> {
        let reader = part.reader(|_| Some(self.data));
        let (joints, weights) = (reader.read_joints(0)?, reader.read_weights(0)?);
        let bind = skin
            .reader(|_| Some(self.data))
            .read_inverse_bind_matrices();
        let bind: Vec<Mat4> = bind
            .into_iter()
            .flatten()
            .map(|matrix| Mat4::from_cols_array_2d(&matrix))
            .collect();
        let mut bones: Vec<Bone> = skin
            .joints()
            .enumerate()
            .map(|(index, joint)| Bone {
                name: self.names.get(&joint.index()).cloned().unwrap_or_default(),
                bind: bind.get(index).copied().unwrap_or_default(),
            })
            .collect();
        let first = skin.joints().next()?;
        let place = self.places.get(&first.index()).copied();
        let place = place.unwrap_or_default() * bones[0].bind;
        let back = place.inverse();
        if back.is_finite() {
            let turn = back.transpose();
            for vertex in vertices.iter_mut() {
                let position = place.transform_point3(vertex.position.into());
                let normal = turn.transform_vector3(vertex.normal.into());
                vertex.position = position.into();
                vertex.normal = normal.normalize_or_zero().into();
            }
            bones.iter_mut().for_each(|bone| bone.bind *= back);
        }

        let mut held: Vec<BoneWeights> = joints
            .into_u16()
            .zip(weights.into_f32())
            .map(|(joints, weights)| {
                let known = |index: usize| (joints[index] as usize) < bones.len();
                let weights = [0, 1, 2, 3].map(|index| match known(index) {
                    true => (weights[index].clamp(0.0, 1.0) * 65535.0).round() as u16,
                    false => 0,
                });
                BoneWeights {
                    bones: [0, 1, 2, 3].map(|index| if known(index) { joints[index] } else { 0 }),
                    weights,
                }
            })
            .collect();
        let first_only = BoneWeights {
            bones: [0; 4],
            weights: [u16::MAX, 0, 0, 0],
        };
        held.resize(vertices.len(), first_only);
        for weights in &mut held {
            if weights.weights == [0; 4] {
                *weights = first_only;
            }
        }
        Some(Skin {
            weights: held,
            bones,
        })
    }

    fn animation(&mut self, animation: &gltf::Animation) {
        use gltf::animation::util::ReadOutputs;
        let name = animation.name().map(String::from);
        let name = name.unwrap_or_else(|| format!("animation {}", animation.index() + 1));
        let mut tracks: Vec<Track> = Vec::new();
        let mut places: HashMap<usize, usize> = HashMap::new();
        for channel in animation.channels() {
            // Parts outside of the scene do not exist here.
            let node = channel.target().node().index();
            let Some(node_name) = self.names.get(&node) else {
                continue;
            };
            let reader = channel.reader(|_| Some(self.data));
            let (Some(times), Some(values)) = (reader.read_inputs(), reader.read_outputs()) else {
                continue;
            };
            let interpolation = match channel.sampler().interpolation() {
                gltf::animation::Interpolation::Linear => Interpolation::Linear,
                gltf::animation::Interpolation::Step => Interpolation::Step,
                gltf::animation::Interpolation::CubicSpline => Interpolation::Smooth,
            };
            let straight = |value: [f32; 3]| Vec3::from(value).extend(0.0);
            let index = *places.entry(node).or_insert_with(|| {
                tracks.push(Track {
                    node: node_name.clone(),
                    ..Default::default()
                });
                tracks.len() - 1
            });
            let track = &mut tracks[index];
            let (keys, values): (_, Vec<Vec4>) = match values {
                ReadOutputs::Translations(values) => {
                    (&mut track.translation, values.map(straight).collect())
                }
                ReadOutputs::Rotations(values) => {
                    let values = values.into_f32().map(Vec4::from);
                    (&mut track.rotation, values.collect())
                }
                ReadOutputs::Scales(values) => (&mut track.scale, values.map(straight).collect()),
                ReadOutputs::MorphTargetWeights(_) => continue,
            };
            *keys = Keys::new(times.collect(), values, interpolation);
            if keys.is_none() {
                log::warn!("`{name}` in the model moves `{node_name}` in an unusable way");
            }
        }
        tracks.retain(|track| {
            track.translation.is_some() || track.rotation.is_some() || track.scale.is_some()
        });
        if tracks.is_empty() {
            log::warn!("the animation `{name}` in the model moves nothing and is left out");
            return;
        }
        let name = unique(&self.model.animations, &name);
        let clip = AnimationClip::new(tracks);
        self.model.animations.push((name, clip));
    }

    fn material(&mut self, material: &gltf::Material) -> Option<usize> {
        // `None` is the file format's own default material.
        let key = material.index()?;
        if let Some(&known) = self.materials.get(&key) {
            return Some(known);
        }
        let pbr = material.pbr_metallic_roughness();
        let main = main_texture(material);
        let set = main.as_ref().map_or(0, |info| info.tex_coord());
        // Meshes only have one set of texture coordinates here.
        let usable = |own: u32| own == set || main.is_none();

        let color = pbr.base_color_factor().into();
        let mut result =
            Material::lit(color).metallic_roughness(pbr.metallic_factor(), pbr.roughness_factor());
        result.emissive =
            Vec3::from(material.emissive_factor()) * material.emissive_strength().unwrap_or(1.0);
        result.double_sided = material.double_sided();
        result.unlit = material.unlit();
        result.transparency = match material.alpha_mode() {
            gltf::material::AlphaMode::Opaque => Transparency::None,
            gltf::material::AlphaMode::Mask => {
                Transparency::Cutout(material.alpha_cutoff().unwrap_or(0.5))
            }
            gltf::material::AlphaMode::Blend => Transparency::Blend,
        };
        let through = material.transmission();
        let through = through.map_or(0.0, |through| through.transmission_factor());
        if through > 0.0 && result.transparency == Transparency::None {
            // Real glass bends the light, which this only hints at.
            result.transparency = Transparency::Blend;
            result.color.w *= 1.0 - 0.75 * through;
        }

        let mut rough = pbr
            .metallic_roughness_texture()
            .filter(|info| usable(info.tex_coord()))
            .map(|info| info.texture());
        // An older way to describe materials, still common in old files.
        if let Some(old) = material.pbr_specular_glossiness() {
            result.color = Vec4::from(old.diffuse_factor());
            result = result.metallic_roughness(0.0, 1.0 - old.glossiness_factor());
            rough = None;
        }
        let shade = material
            .occlusion_texture()
            .filter(|info| usable(info.tex_coord()));
        let normal = material
            .normal_texture()
            .filter(|info| usable(info.tex_coord()));
        let glow = material
            .emissive_texture()
            .filter(|info| usable(info.tex_coord()));
        result.params.z = normal.as_ref().map_or(1.0, |info| info.scale());
        // Without shading, the red channel can contain anything.
        result.params.w = shade.as_ref().map_or(0.0, |info| info.strength());
        let surface_texture = self.surface(shade.map(|info| info.texture()), rough);
        let heights = heights(material).and_then(|(index, depth)| {
            result.extra.y = depth;
            self.image(&self.file.textures().nth(index)?)
        });
        let read = ModelMaterial {
            material: result,
            texture: main.and_then(|info| self.image(&info.texture())),
            normal_texture: normal.and_then(|info| self.image(&info.texture())),
            height_texture: heights,
            surface_texture,
            emissive_texture: glow.and_then(|info| self.image(&info.texture())),
        };
        let name = material.name().map(String::from);
        let name = name.unwrap_or_else(|| format!("material {}", key + 1));
        let name = unique(&self.model.materials, &name);
        self.model.materials.push((name, read));
        let index = self.model.materials.len() - 1;
        self.materials.insert(key, index);
        Some(index)
    }

    /// One image with shading in red, roughness in green and metal in blue.
    fn surface(
        &mut self,
        shade: Option<gltf::Texture>,
        rough: Option<gltf::Texture>,
    ) -> Option<usize> {
        let Some(shade) = shade else {
            return self.image(&rough?);
        };
        let other = rough.as_ref().map(|texture| texture.source().index());
        let key = (shade.source().index(), other);
        if other == Some(key.0) {
            return self.image(&shade);
        }
        if let Some(known) = self.merged.get(&key) {
            return *known;
        }
        let red = self.decode(&shade);
        let rest = rough.and_then(|texture| self.decode(&texture));
        let merged = red.map(|mut red| {
            let size = (red.width, red.height);
            for (index, pixel) in red.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let (x, y) = (index as u32 % size.0, index as u32 / size.0);
                let other = rest.as_ref().map(|rest| {
                    let x = (x as u64 * rest.width as u64 / size.0 as u64) as usize;
                    let y = (y as u64 * rest.height as u64 / size.1 as u64) as usize;
                    let at = (y * rest.width as usize + x) * 4;
                    [rest.rgba[at + 1], rest.rgba[at + 2]]
                });
                [pixel[1], pixel[2]] = other.unwrap_or([255; 2]);
            }
            self.add_image("surface", red)
        });
        self.merged.insert(key, merged);
        merged
    }

    fn image(&mut self, texture: &gltf::Texture) -> Option<usize> {
        let key = texture.source().index();
        if let Some(known) = self.images.get(&key) {
            return *known;
        }
        let name = texture.source().name().or(texture.name()).map(String::from);
        let name = name.unwrap_or_else(|| format!("image {}", key + 1));
        let index = self
            .decode(texture)
            .map(|image| self.add_image(&name, image));
        self.images.insert(key, index);
        index
    }

    fn add_image(&mut self, name: &str, image: Image) -> usize {
        let name = unique(&self.model.images, name);
        self.model.images.push((name, image));
        self.model.images.len() - 1
    }

    fn decode(&mut self, texture: &gltf::Texture) -> Option<Image> {
        let source = texture.source();
        let bytes = image_bytes(self.file, &source)?;
        let filter = texture.sampler().mag_filter();
        let nearest = filter == Some(gltf::texture::MagFilter::Nearest);
        if self.outline {
            return Some(Image::empty(nearest));
        }
        let ready = self.unpacked.remove(&source.index());
        let image =
            ready.unwrap_or_else(|| Image::from_bytes(bytes).map_err(|error| error.to_string()));
        match image {
            Ok(image) => Some(Image { nearest, ..image }),
            Err(error) => {
                let index = source.index() + 1;
                log::warn!("image {index} in the model cannot be used: {error}");
                None
            }
        }
    }
}

/// The texture that decides how images lie on the mesh.
fn main_texture<'a>(material: &gltf::Material<'a>) -> Option<gltf::texture::Info<'a>> {
    let pbr = material.pbr_metallic_roughness();
    match material.pbr_specular_glossiness() {
        Some(old) => old.diffuse_texture(),
        None => pbr.base_color_texture(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separate_files_are_packed_and_read() {
        // A flat triangle without normals, used by two nodes.
        let text = br#"{
            "asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}],
            "nodes": [
                {"name": "Base", "mesh": 0, "children": [1], "translation": [1, 2, 3]},
                {"mesh": 0, "scale": [-1, 1, 1]}
            ],
            "meshes": [{"name": "Flag", "primitives": [{"attributes": {"POSITION": 0}, "material": 0}]}],
            "materials": [{"name": "Cloth", "alphaMode": "MASK", "doubleSided": true,
                "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}}],
            "textures": [{"source": 0}], "images": [{"uri": "missing.png"}],
            "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                "min": [0, 0, 0], "max": [1, 1, 0]}],
            "bufferViews": [{"buffer": 0, "byteLength": 36}],
            "buffers": [{"uri": "my%20flag.bin", "byteLength": 36}]
        }"#;
        let points: [f32; 9] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let find =
            |name: &str| (name == "my flag.bin").then(|| bytemuck::cast_slice(&points).to_vec());
        assert!(Model::from_bytes(text).unwrap_err().contains("my flag.bin"));
        let packed = pack(text, &find).unwrap();
        let model = Model::from_bytes(&packed).unwrap();
        assert_eq!(model.meshes.len(), 1);
        assert_eq!(model.meshes[0].1.vertices[0].normal, [0.0, 0.0, 1.0]);
        assert_eq!(
            model.nodes[0].transform.translation,
            Vec3::new(1.0, 2.0, 3.0)
        );
        assert_eq!(
            (model.nodes[1].parent, model.nodes[1].mesh),
            (Some(0), Some(0))
        );
        let (name, cloth) = &model.materials[0];
        assert_eq!((name.as_str(), cloth.texture), ("Cloth", None));
        assert_eq!(cloth.material.transparency, Transparency::Cutout(0.5));

        assert!(fetch("../secret.txt", &|_| Some(Vec::new())).is_err());
        // Damaged files are refused, but never crash.
        for length in (0..packed.len()).step_by(7) {
            assert!(Model::from_bytes(&packed[..length]).is_err());
        }
    }
}
