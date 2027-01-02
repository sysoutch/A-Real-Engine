//! Writes a [`Model`] as a `.glb` file, which other programs can open too.

use std::io::Cursor;

use glam::{Vec3, Vec4};
use image::codecs::jpeg::JpegEncoder;
use image::{ExtendedColorType, ImageEncoder};
use serde_json::{json, Map, Value};

use crate::animation::{Interpolation, Keys};
use crate::model::{Model, ModelMaterial, HEIGHTS};
use crate::render::{Image, Mesh, Transparency};

/// How fine pictures are kept, from 1 to 100.
const PICTURE_QUALITY: u8 = 86;
/// Bumps get blocky sooner than colors.
const BUMP_QUALITY: u8 = 90;

const FLOAT: u32 = 5126;
const BYTE: u32 = 5121;
const SHORT: u32 = 5123;
const LONG: u32 = 5125;
/// For the graphics card: corners, and the order of triangles.
const CORNERS: Option<u32> = Some(34962);
const ORDER: Option<u32> = Some(34963);

impl Model {
    /// The file that [`Model::from_bytes`] reads. What glTF does not know,
    /// such as shaders, is left out.
    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        let mut file = File::default();
        let bumps = |index: usize| {
            let mut materials = self.materials.iter();
            materials.any(|(_, material)| material.normal_texture == Some(index))
        };
        let mut images = Vec::new();
        for (index, (name, image)) in self.images.iter().enumerate() {
            let quality = if bumps(index) {
                BUMP_QUALITY
            } else {
                PICTURE_QUALITY
            };
            let (bytes, kind) = packed(image, quality)?;
            let view = file.view(bytes, None);
            images.push(json!({"name": name, "bufferView": view, "mimeType": kind}));
        }
        let materials: Vec<Value> = self.materials.iter().map(described).collect();

        let mut skins = Vec::new();
        let mut meshes = Vec::new();
        let mut skin_of = vec![None; self.meshes.len()];
        for (index, (_, mesh)) in self.meshes.iter().enumerate() {
            let node = self.nodes.iter().find(|node| node.mesh == Some(index));
            let material = node.and_then(|node| node.material);
            let read = material.map(|material| &self.materials[material].1);
            let pictured = read.is_none_or(|read| {
                let all = [
                    read.texture,
                    read.surface_texture,
                    read.normal_texture,
                    read.height_texture,
                    read.emissive_texture,
                ];
                all.iter().any(Option::is_some)
            });
            meshes.push(file.mesh(&self.meshes[index].0, mesh, material, pictured));
            if let Some(skin) = &mesh.skin {
                let place = |name: &str| self.nodes.iter().position(|node| node.name == name);
                let joints: Option<Vec<usize>> =
                    skin.bones.iter().map(|bone| place(&bone.name)).collect();
                let joints = joints.ok_or("a bone of the model has no part with its name")?;
                let binds = skin.bones.iter().flat_map(|bone| bone.bind.to_cols_array());
                let binds = file.floats(binds, skin.bones.len(), "MAT4", None);
                skins.push(json!({"joints": joints, "inverseBindMatrices": binds}));
                skin_of[index] = Some(skins.len() - 1);
            }
        }

        let nodes = self.nodes.iter().enumerate().map(|(index, node)| {
            let children = self.nodes.iter().enumerate();
            let children: Vec<usize> = children
                .filter(|(_, child)| child.parent == Some(index))
                .map(|(child, _)| child)
                .collect();
            let mut one = Map::new();
            one.insert("name".into(), json!(node.name));
            let place = &node.transform;
            if place.translation != Vec3::ZERO {
                let place = place.translation.to_array();
                one.insert("translation".into(), json!(place));
            }
            if place.rotation != glam::Quat::IDENTITY {
                one.insert("rotation".into(), json!(place.rotation.to_array()));
            }
            if place.scale != Vec3::ONE {
                one.insert("scale".into(), json!(place.scale.to_array()));
            }
            if !children.is_empty() {
                one.insert("children".into(), json!(children));
            }
            if let Some(mesh) = node.mesh {
                one.insert("mesh".into(), json!(mesh));
                if let Some(skin) = skin_of[mesh] {
                    one.insert("skin".into(), json!(skin));
                }
            }
            Value::Object(one)
        });
        let nodes: Vec<Value> = nodes.collect();
        let mut animations = Vec::new();
        for (name, clip) in &self.animations {
            let (mut samplers, mut channels) = (Vec::new(), Vec::new());
            for track in &clip.tracks {
                let Some(node) = self.nodes.iter().position(|node| node.name == track.node) else {
                    continue;
                };
                for (path, keys, wide) in [
                    ("translation", &track.translation, 3),
                    ("rotation", &track.rotation, 4),
                    ("scale", &track.scale, 3),
                ] {
                    if let Some(keys) = keys {
                        samplers.push(file.keys(keys, wide));
                        let sampler = samplers.len() - 1;
                        channels.push(
                            json!({"sampler": sampler, "target": {"node": node, "path": path}}),
                        );
                    }
                }
            }
            if !channels.is_empty() {
                animations.push(json!({"name": name, "samplers": samplers, "channels": channels}));
            }
        }

        let roots = self.nodes.iter().enumerate();
        let roots: Vec<usize> = roots
            .filter(|(_, node)| node.parent.is_none())
            .map(|(index, _)| index)
            .collect();
        let textures: Vec<Value> = (0..images.len())
            .map(|image| json!({"source": image, "sampler": 0}))
            .collect();
        let mut root = json!({
            "asset": {"version": "2.0", "generator": "A Real Engine"},
            "scene": 0,
            "scenes": [{"nodes": roots}],
            "nodes": nodes,
        });
        // Empty lists are not allowed.
        let samplers = match images.is_empty() {
            true => Vec::new(),
            false => vec![json!({"magFilter": 9729, "minFilter": 9987})],
        };
        for (name, list) in [
            ("meshes", meshes),
            ("materials", materials),
            ("images", images),
            ("textures", textures),
            ("samplers", samplers),
            ("skins", skins),
            ("animations", animations),
            ("accessors", std::mem::take(&mut file.accessors)),
            ("bufferViews", std::mem::take(&mut file.views)),
        ] {
            if !list.is_empty() {
                root[name] = Value::Array(list);
            }
        }
        file.finish(root)
    }
}

/// The file of an image, and its kind.
fn packed(image: &Image, quality: u8) -> Result<(Vec<u8>, &'static str), String> {
    let wrong = |error: image::ImageError| error.to_string();
    let mut bytes = Vec::new();
    let has_holes = image
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .any(|pixel| pixel[3] < 255);
    if has_holes || image.nearest {
        image::codecs::png::PngEncoder::new(Cursor::new(&mut bytes))
            .write_image(
                &image.rgba,
                image.width,
                image.height,
                ExtendedColorType::Rgba8,
            )
            .map_err(wrong)?;
        return Ok((bytes, "image/png"));
    }
    let colors: Vec<u8> = image
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect();
    JpegEncoder::new_with_quality(&mut bytes, quality)
        .write_image(&colors, image.width, image.height, ExtendedColorType::Rgb8)
        .map_err(wrong)?;
    Ok((bytes, "image/jpeg"))
}

fn described((name, read): &(String, ModelMaterial)) -> Value {
    let ModelMaterial { material, .. } = read;
    let mut surface = json!({
        "baseColorFactor": material.color.clamp(Vec4::ZERO, Vec4::ONE).to_array(),
        "metallicFactor": material.params.x.clamp(0.0, 1.0),
        "roughnessFactor": material.params.y.clamp(0.0, 1.0),
    });
    if let Some(texture) = read.texture {
        surface["baseColorTexture"] = json!({"index": texture});
    }
    let mut one = json!({"name": name});
    if let Some(texture) = read.surface_texture {
        surface["metallicRoughnessTexture"] = json!({"index": texture});
        one["occlusionTexture"] = json!({"index": texture, "strength": material.params.w});
    }
    one["pbrMetallicRoughness"] = surface;
    if let Some(texture) = read.normal_texture {
        one["normalTexture"] = json!({"index": texture, "scale": material.params.z});
    }
    if let Some(texture) = read.height_texture {
        one["extras"] = json!({ HEIGHTS: {"index": texture, "depth": material.extra.y}});
    }
    if let Some(texture) = read.emissive_texture {
        one["emissiveTexture"] = json!({"index": texture});
    }
    if material.emissive != Vec3::ZERO {
        // Stronger light than 1 is a number of its own.
        let most = material.emissive.max_element().max(1.0);
        one["emissiveFactor"] = json!((material.emissive / most).to_array());
        if most > 1.0 {
            one["extensions"] =
                json!({"KHR_materials_emissive_strength": {"emissiveStrength": most}});
        }
    }
    if material.double_sided {
        one["doubleSided"] = json!(true);
    }
    match material.transparency {
        Transparency::None => {}
        Transparency::Cutout(limit) => {
            one["alphaMode"] = json!("MASK");
            one["alphaCutoff"] = json!(limit);
        }
        Transparency::Blend => one["alphaMode"] = json!("BLEND"),
    }
    one
}

/// What is collected for the binary part.
#[derive(Default)]
struct File {
    binary: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl File {
    fn view(&mut self, bytes: Vec<u8>, target: Option<u32>) -> usize {
        self.binary.resize(self.binary.len().next_multiple_of(4), 0);
        let (start, length) = (self.binary.len(), bytes.len());
        let mut view = json!({"buffer": 0, "byteOffset": start, "byteLength": length});
        if let Some(target) = target {
            view["target"] = json!(target);
        }
        self.binary.extend(bytes);
        self.views.push(view);
        self.views.len() - 1
    }

    fn list(
        &mut self,
        bytes: Vec<u8>,
        kind: u32,
        count: usize,
        shape: &str,
        target: Option<u32>,
    ) -> usize {
        let view = self.view(bytes, target);
        let whole = kind != FLOAT && target == CORNERS;
        let mut one =
            json!({"bufferView": view, "componentType": kind, "count": count, "type": shape});
        // Whole numbers of corners stand for shares, except the numbers of bones.
        if whole && shape == "VEC4" {
            one["normalized"] = json!(true);
        }
        self.accessors.push(one);
        self.accessors.len() - 1
    }

    fn floats(
        &mut self,
        values: impl Iterator<Item = f32>,
        count: usize,
        shape: &str,
        target: Option<u32>,
    ) -> usize {
        let bytes = values.flat_map(f32::to_le_bytes).collect();
        self.list(bytes, FLOAT, count, shape, target)
    }

    /// Without pictures, nobody needs to know where they would be.
    fn mesh(&mut self, name: &str, mesh: &Mesh, material: Option<usize>, pictured: bool) -> Value {
        let vertices = &mesh.vertices;
        let count = vertices.len();
        let places = || vertices.iter().map(|vertex| Vec3::from(vertex.position));
        let place = self.floats(
            places().flat_map(|at| at.to_array()),
            count,
            "VEC3",
            CORNERS,
        );
        let low = places().fold(Vec3::INFINITY, Vec3::min).to_array();
        let high = places().fold(Vec3::NEG_INFINITY, Vec3::max).to_array();
        self.accessors[place]["min"] = json!(low);
        self.accessors[place]["max"] = json!(high);
        let normals = vertices.iter().flat_map(|vertex| vertex.normal);
        let normal = self.floats(normals, count, "VEC3", CORNERS);
        let mut corners = json!({"POSITION": place, "NORMAL": normal});
        if pictured && vertices.iter().any(|vertex| vertex.uv != [0.0; 2]) {
            let places = vertices.iter().flat_map(|vertex| vertex.uv);
            corners["TEXCOORD_0"] = json!(self.floats(places, count, "VEC2", CORNERS));
        }
        if vertices.iter().any(|vertex| vertex.color != [255; 4]) {
            let colors = vertices.iter().flat_map(|vertex| vertex.color).collect();
            corners["COLOR_0"] = json!(self.list(colors, BYTE, count, "VEC4", CORNERS));
        }
        if let Some(skin) = &mesh.skin {
            let bones = skin.weights.iter();
            let bones = bones.flat_map(|held| held.bones.map(|bone| bone as u8));
            let bones = self.list(bones.collect(), BYTE, count, "VEC4", CORNERS);
            if let Some(one) = self.accessors[bones].as_object_mut() {
                one.remove("normalized");
            }
            let weights = skin.weights.iter().flat_map(|held| held.weights);
            let weights = weights.flat_map(u16::to_le_bytes).collect();
            corners["JOINTS_0"] = json!(bones);
            corners["WEIGHTS_0"] = json!(self.list(weights, SHORT, count, "VEC4", CORNERS));
        }
        let indices = mesh.indices.iter();
        let small = count < u16::MAX as usize;
        let (bytes, kind): (Vec<u8>, u32) = match small {
            true => (
                indices.flat_map(|at| (*at as u16).to_le_bytes()).collect(),
                SHORT,
            ),
            false => (indices.flat_map(|at| at.to_le_bytes()).collect(), LONG),
        };
        let order = self.list(bytes, kind, mesh.indices.len(), "SCALAR", ORDER);
        let mut part = json!({"attributes": corners, "indices": order});
        if let Some(material) = material {
            part["material"] = json!(material);
        }
        json!({"name": name, "primitives": [part]})
    }

    fn keys(&mut self, keys: &Keys, wide: usize) -> Value {
        let times = keys.times();
        let input = self.floats(times.iter().copied(), times.len(), "SCALAR", None);
        self.accessors[input]["min"] = json!([times[0]]);
        self.accessors[input]["max"] = json!([times[times.len() - 1]]);
        let values = keys.values().iter();
        let values = values.flat_map(|value| value.to_array().into_iter().take(wide));
        let shape = if wide == 4 { "VEC4" } else { "VEC3" };
        let output = self.floats(values, keys.values().len(), shape, None);
        let kind = match keys.interpolation() {
            Interpolation::Step => "STEP",
            Interpolation::Linear => "LINEAR",
            Interpolation::Smooth => "CUBICSPLINE",
        };
        json!({"input": input, "output": output, "interpolation": kind})
    }

    fn finish(mut self, mut root: Value) -> Result<Vec<u8>, String> {
        self.binary.resize(self.binary.len().next_multiple_of(4), 0);
        if !self.binary.is_empty() {
            root["buffers"] = json!([{"byteLength": self.binary.len()}]);
        }
        let glowing = |one: &Value| one["extensions"].is_object();
        let mut materials = root["materials"].as_array().into_iter().flatten();
        if materials.any(glowing) {
            root["extensionsUsed"] = json!(["KHR_materials_emissive_strength"]);
        }
        let mut text = root.to_string().into_bytes();
        text.resize(text.len().next_multiple_of(4), b' ');
        let size = |length: usize| {
            let length = u32::try_from(length).map_err(|_| "the model is larger than 4 GB")?;
            Ok::<_, String>(length.to_le_bytes())
        };
        let mut file = b"glTF".to_vec();
        file.extend(2u32.to_le_bytes());
        file.extend(size(28 + text.len() + self.binary.len())?);
        for (kind, chunk) in [(b"JSON", &text), (b"BIN\0", &self.binary)] {
            file.extend(size(chunk.len())?);
            file.extend(kind);
            file.extend(chunk);
        }
        Ok(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::{AnimationClip, Track};
    use crate::model::ModelNode;
    use crate::render::{Bone, BoneWeights, Material, Skin};
    use crate::transform::Transform;
    use glam::Mat4;

    #[test]
    fn a_written_model_is_read_again() {
        let mut mesh = Mesh::cuboid(Vec3::ONE);
        mesh.vertices[0].color = [10, 20, 30, 255];
        mesh.skin = Some(Skin {
            weights: vec![
                BoneWeights {
                    bones: [1, 0, 0, 0],
                    weights: [u16::MAX, 0, 0, 0],
                };
                mesh.vertices.len()
            ],
            bones: ["Hips", "Head"]
                .map(|name| Bone {
                    name: name.into(),
                    bind: Mat4::IDENTITY,
                })
                .into(),
        });
        let mut material =
            Material::lit(Vec4::new(0.5, 0.25, 1.0, 1.0)).metallic_roughness(0.2, 0.7);
        material.emissive = Vec3::new(2.0, 1.0, 0.0);
        material.extra.y = 0.04;
        let node = |name: &str, parent, mesh| ModelNode {
            name: name.into(),
            parent,
            transform: Transform::default(),
            mesh,
            material: mesh,
        };
        let model = Model {
            images: vec![(
                "wood".into(),
                Image {
                    width: 4,
                    height: 4,
                    rgba: vec![255; 64],
                    nearest: false,
                },
            )],
            materials: vec![(
                "Wood".into(),
                ModelMaterial {
                    material,
                    texture: Some(0),
                    normal_texture: None,
                    height_texture: Some(0),
                    surface_texture: None,
                    emissive_texture: None,
                },
            )],
            meshes: vec![("box".into(), mesh)],
            nodes: vec![
                node("Hips", None, None),
                node("Head", Some(0), None),
                node("Box", None, Some(0)),
            ],
            animations: vec![(
                "Nod".into(),
                AnimationClip::new(vec![Track {
                    node: "Head".into(),
                    rotation: Keys::new(
                        vec![0.0, 1.0],
                        vec![Vec4::W, Vec4::X],
                        Interpolation::Linear,
                    ),
                    ..Default::default()
                }]),
            )],
        };
        let read = Model::from_bytes(&model.to_bytes().unwrap()).unwrap();
        assert_eq!((read.images.len(), read.meshes.len()), (1, 1));
        let (_, mesh) = &read.meshes[0];
        assert_eq!(mesh.vertices[0].color, [10, 20, 30, 255]);
        assert_eq!(mesh.indices, model.meshes[0].1.indices);
        let skin = mesh.skin.as_ref().unwrap();
        assert_eq!(skin.weights[0].bones[0], 1);
        assert_eq!(skin.bones[1].name, "Head");
        let (_, material) = &read.materials[0];
        assert_eq!(material.material.emissive, Vec3::new(2.0, 1.0, 0.0));
        assert_eq!(material.material.params.y, 0.7);
        assert_eq!(
            (material.height_texture, material.material.extra.y),
            (Some(0), 0.04)
        );
        assert_eq!(read.animations[0].1.duration, 1.0);
    }
}
