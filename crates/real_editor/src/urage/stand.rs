//! Models come from URage Now with the zero point in their middle. In a game,
//! things stand on it.

use serde_json::{json, Value};

const JSON: u32 = 0x4E4F_534A;
/// Bytes before the description: the file's head, then the length and the kind
/// of the first part.
const HEAD: usize = 20;

fn number(bytes: &[u8], at: usize) -> Option<usize> {
    let four = bytes.get(at..at + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(four) as usize)
}

/// The description at the start of a glb file, and where it ends.
fn description(glb: &[u8]) -> Option<(Value, usize)> {
    if !glb.starts_with(b"glTF") || number(glb, 16)? != JSON as usize {
        return None;
    }
    let end = HEAD + number(glb, 12)?;
    let json = serde_json::from_slice(glb.get(HEAD..end)?).ok()?;
    Some((json, end))
}

/// How far the model has to move to stand on the middle of its base. `None` if
/// its parts are turned or put inside of each other, which these models are not.
pub fn way(glb: &[u8]) -> Option<[f64; 3]> {
    let (json, _) = description(glb)?;
    let (mut least, mut most) = ([f64::MAX; 3], [f64::MIN; 3]);
    for node in json["nodes"].as_array()? {
        let plain = ["rotation", "scale", "matrix", "children"];
        if plain.iter().any(|part| node.get(part).is_some()) {
            return None;
        }
        let Some(mesh) = node["mesh"].as_u64() else {
            continue;
        };
        for part in json["meshes"][mesh as usize]["primitives"].as_array()? {
            let place = part["attributes"]["POSITION"].as_u64()?;
            let place = &json["accessors"][place as usize];
            for axis in 0..3 {
                let own = node["translation"][axis].as_f64().unwrap_or(0.0);
                least[axis] = least[axis].min(place["min"][axis].as_f64()? + own);
                most[axis] = most[axis].max(place["max"][axis].as_f64()? + own);
            }
        }
    }
    (least[0] <= most[0]).then(|| {
        let middle = |axis: usize| -(least[axis] + most[axis]) * 0.5;
        [middle(0), -least[1], middle(2)]
    })
}

/// The same model, moved. Its shape and its images stay as they are.
pub fn moved(glb: &[u8], way: [f64; 3]) -> Option<Vec<u8>> {
    let (mut json, end) = description(glb)?;
    for node in json["nodes"].as_array_mut()? {
        let own = |axis: usize| node["translation"][axis].as_f64().unwrap_or(0.0);
        node["translation"] = json!([own(0) + way[0], own(1) + way[1], own(2) + way[2]]);
    }
    let mut text = serde_json::to_vec(&json).ok()?;
    while text.len() % 4 != 0 {
        text.push(b' ');
    }
    let rest = &glb[end..];
    let mut file = glb[..8].to_vec();
    file.extend(((HEAD + text.len() + rest.len()) as u32).to_le_bytes());
    file.extend((text.len() as u32).to_le_bytes());
    file.extend(JSON.to_le_bytes());
    file.extend(text);
    file.extend(rest);
    Some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crate_stands_on_the_ground() {
        let model = include_bytes!("../../templates/models/crate.glb");
        let to_ground = way(model).unwrap();
        assert!((to_ground[1] - 0.5).abs() < 0.01, "{to_ground:?}");
        let standing = moved(model, to_ground).unwrap();
        assert!(way(&standing).unwrap().iter().all(|part| part.abs() < 1e-6));
        assert_eq!(number(&standing, 8), Some(standing.len()));
        assert!(way(b"no model").is_none());
    }
}
