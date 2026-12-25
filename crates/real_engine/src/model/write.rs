//! Writes meshes into a model file.

use glam::Vec3;
use serde_json::{json, Value};

use super::put_together;
use crate::render::{Material, Mesh};

/// A `.glb` file with these meshes, each as a part of its own that has the name
/// of the mesh. Bones and heat are left out.
///
/// Of the materials it has the color, metal and roughness, so that other
/// programs show something like it. Images and what only this engine knows are
/// not in it: use the materials themselves with these meshes.
pub fn write_meshes(meshes: &[(String, &Mesh, Option<&Material>)]) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    let mut views: Vec<Value> = Vec::new();
    // What a mesh is made of, one kind after the other.
    let mut add = |bytes: &[u8], target: u32| {
        views.push(json!({
            "buffer": 0, "byteOffset": data.len(), "byteLength": bytes.len(), "target": target,
        }));
        // All of it is made of groups of four bytes.
        data.extend_from_slice(bytes);
        views.len() - 1
    };
    const CORNERS: u32 = 34962;
    const TRIANGLES: u32 = 34963;
    const FLOAT: u32 = 5126;
    let (mut accessors, mut shapes, mut nodes, mut materials) = (vec![], vec![], vec![], vec![]);
    for (name, mesh, material) in meshes {
        if mesh.indices.is_empty() {
            return Err(format!("`{name}` has no triangles"));
        }
        let vertices = &mesh.vertices;
        let count = vertices.len();
        let places = vertices.iter().map(|vertex| Vec3::from(vertex.position));
        let low = places.clone().fold(Vec3::INFINITY, Vec3::min);
        let high = places.fold(Vec3::NEG_INFINITY, Vec3::max);
        if !(low.is_finite() && high.is_finite()) {
            return Err(format!("`{name}` has places that are no numbers"));
        }
        let positions: Vec<[f32; 3]> = vertices.iter().map(|vertex| vertex.position).collect();
        let normals: Vec<[f32; 3]> = vertices.iter().map(|vertex| vertex.normal).collect();
        let uvs: Vec<[f32; 2]> = vertices.iter().map(|vertex| vertex.uv).collect();
        let colors: Vec<[u8; 4]> = vertices.iter().map(|vertex| vertex.color).collect();
        let first = accessors.len();
        accessors.extend([
            json!({
                "bufferView": add(bytemuck::cast_slice(&positions), CORNERS),
                "componentType": FLOAT, "count": count, "type": "VEC3",
                "min": low.to_array(), "max": high.to_array(),
            }),
            json!({
                "bufferView": add(bytemuck::cast_slice(&normals), CORNERS),
                "componentType": FLOAT, "count": count, "type": "VEC3",
            }),
            json!({
                "bufferView": add(bytemuck::cast_slice(&uvs), CORNERS),
                "componentType": FLOAT, "count": count, "type": "VEC2",
            }),
            json!({
                "bufferView": add(bytemuck::cast_slice(&colors), CORNERS),
                "componentType": 5121, "count": count, "type": "VEC4", "normalized": true,
            }),
            json!({
                "bufferView": add(bytemuck::cast_slice(&mesh.indices), TRIANGLES),
                "componentType": 5125, "count": mesh.indices.len(), "type": "SCALAR",
            }),
        ]);
        let mut part = json!({
            "attributes": {
                "POSITION": first, "NORMAL": first + 1, "TEXCOORD_0": first + 2,
                "COLOR_0": first + 3,
            },
            "indices": first + 4,
        });
        if let Some(material) = material {
            part["material"] = json!(materials.len());
            materials.push(json!({
                "name": name,
                "doubleSided": material.double_sided,
                "pbrMetallicRoughness": {
                    "baseColorFactor": material.color.clamp(glam::Vec4::ZERO, glam::Vec4::ONE).to_array(),
                    "metallicFactor": material.params.x.clamp(0.0, 1.0),
                    "roughnessFactor": material.params.y.clamp(0.0, 1.0),
                },
            }));
        }
        nodes.push(json!({ "name": name, "mesh": shapes.len() }));
        shapes.push(json!({ "name": name, "primitives": [part] }));
    }
    let all: Vec<usize> = (0..nodes.len()).collect();
    let mut root = json!({
        "asset": { "version": "2.0", "generator": "A Real Engine" },
        "scene": 0, "scenes": [{ "nodes": all }], "nodes": nodes,
        "meshes": shapes, "accessors": accessors, "bufferViews": views,
    });
    if !materials.is_empty() {
        root["materials"] = json!(materials);
    }
    put_together(root, data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Model;

    #[test]
    fn meshes_come_back_as_they_were_written() {
        let mut cube = Mesh::cuboid(Vec3::new(1.0, 2.0, 3.0));
        cube.vertices[3].color = [1, 20, 200, 255];
        let ball = Mesh::cuboid(Vec3::ONE);
        let paint = Material::lit(glam::Vec4::new(1.0, 0.5, 0.0, 1.0));
        let file = write_meshes(&[
            ("Red paint".into(), &cube, Some(&paint)),
            ("Ball".into(), &ball, None),
        ]);
        let model = Model::from_bytes(&file.unwrap()).unwrap();
        for ((name, read), (wanted, mesh)) in model
            .meshes
            .iter()
            .zip([("Red paint", &cube), ("Ball", &ball)])
        {
            assert_eq!(name, wanted);
            assert_eq!(read.indices, mesh.indices);
            let bytes = |mesh: &Mesh| bytemuck::cast_slice::<_, u8>(&mesh.vertices).to_vec();
            assert_eq!(bytes(read), bytes(mesh));
        }
        assert_eq!(model.materials[0].1.material.color, paint.color);
        assert!(write_meshes(&[("None".into(), &Mesh::default(), None)]).is_err());
    }
}
