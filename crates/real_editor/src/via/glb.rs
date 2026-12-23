//! Writes meshes as a `.glb` file.

use real_engine::prelude::{Mesh, Vec3};
use serde_json::json;

/// One mesh of the file, with the name it gets in the project.
pub struct Part {
    pub name: String,
    pub mesh: Mesh,
}

/// A file with these meshes, each in a node of its own with the same name.
/// They share one plain material, which shows the colors of the corners.
pub fn write(parts: &[Part]) -> Vec<u8> {
    let mut binary: Vec<u8> = Vec::new();
    let mut views = Vec::new();
    let mut accessors = Vec::new();
    let mut view = |bytes: Vec<u8>, target: u32| {
        views.push(json!({
            "buffer": 0, "byteOffset": binary.len(), "byteLength": bytes.len(), "target": target
        }));
        binary.extend(bytes);
        views.len() - 1
    };
    let mut meshes = Vec::new();
    for part in parts {
        let vertices = &part.mesh.vertices;
        let count = vertices.len();
        let places = || vertices.iter().map(|vertex| Vec3::from(vertex.position));
        let low = places().fold(Vec3::INFINITY, Vec3::min).to_array();
        let high = places().fold(Vec3::NEG_INFINITY, Vec3::max).to_array();
        let floats = |read: &dyn Fn(usize) -> Vec<f32>| -> Vec<u8> {
            (0..count)
                .flat_map(read)
                .flat_map(f32::to_le_bytes)
                .collect()
        };
        let position = view(floats(&|at| vertices[at].position.to_vec()), 34962);
        let normal = view(floats(&|at| vertices[at].normal.to_vec()), 34962);
        let uv = view(floats(&|at| vertices[at].uv.to_vec()), 34962);
        let color = view(
            vertices.iter().flat_map(|vertex| vertex.color).collect(),
            34962,
        );
        let indices = part.mesh.indices.iter();
        let index = view(
            indices.flat_map(|index| index.to_le_bytes()).collect(),
            34963,
        );
        let first = accessors.len();
        accessors.extend([
            json!({"bufferView": position, "componentType": 5126, "count": count, "type": "VEC3", "min": low, "max": high}),
            json!({"bufferView": normal, "componentType": 5126, "count": count, "type": "VEC3"}),
            json!({"bufferView": uv, "componentType": 5126, "count": count, "type": "VEC2"}),
            json!({"bufferView": color, "componentType": 5121, "normalized": true, "count": count, "type": "VEC4"}),
            json!({"bufferView": index, "componentType": 5125, "count": part.mesh.indices.len(), "type": "SCALAR"}),
        ]);
        meshes.push(json!({"name": part.name, "primitives": [{
            "attributes": {"POSITION": first, "NORMAL": first + 1, "TEXCOORD_0": first + 2, "COLOR_0": first + 3},
            "indices": first + 4, "material": 0
        }]}));
    }
    let nodes: Vec<_> = parts
        .iter()
        .enumerate()
        .map(|(index, part)| json!({"name": part.name, "mesh": index}))
        .collect();
    let roots: Vec<usize> = (0..parts.len()).collect();
    let text = json!({
        "asset": {"version": "2.0", "generator": "A Real Engine"},
        "scene": 0,
        "scenes": [{"nodes": roots}],
        "nodes": nodes,
        "meshes": meshes,
        "materials": [{"name": "Plain", "pbrMetallicRoughness": {"metallicFactor": 0.0, "roughnessFactor": 0.9}}],
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": binary.len()}],
    });
    let mut text = text.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    binary.resize(binary.len().next_multiple_of(4), 0);
    let mut file = b"glTF".to_vec();
    let size = 12 + 8 + text.len() + 8 + binary.len();
    file.extend(
        [2, size as u32, text.len() as u32]
            .map(u32::to_le_bytes)
            .concat(),
    );
    file.extend(b"JSON");
    file.extend(text);
    file.extend((binary.len() as u32).to_le_bytes());
    file.extend(b"BIN\0");
    file.extend(binary);
    file
}
