//! What a finished game needs of a project: its files, and those that only its
//! models refer to.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use crate::pack::Files;
use crate::project::{is_split, pack_beside, plain_image, AssetKind, Project};

/// The files that the `.gltf` models among `files` refer to, such as textures
/// and data. Models that cannot be read are logged and taken out.
pub fn parts_of_models(project: &Project, files: &mut Files) -> Files {
    let parts = RefCell::new(BTreeMap::new());
    files.retain(|(name, bytes)| {
        if !is_split(name) {
            return true;
        }
        // Putting it together finds everything it needs, and any mistake.
        let whole = pack_beside(name, bytes, &|part| {
            let bytes = std::fs::read(project.path(part)).ok()?;
            parts.borrow_mut().insert(part.to_string(), bytes.clone());
            Some(bytes)
        });
        if let Err(error) = &whole {
            log::error!("{name}: {error}");
        }
        whole.is_ok()
    });
    parts.into_inner().into_iter().collect()
}

/// Images that nothing but models can use, which bring them along. Any other
/// file could name an image, or a script could put its name together: then it
/// stays.
pub fn only_in_models(files: &Files, parts: &Files) -> Vec<String> {
    let kind = |name: &str| AssetKind::of(name);
    let images: Vec<&str> = files
        .iter()
        .filter(|(name, _)| kind(name) == Some(AssetKind::Image))
        .map(|(name, _)| name.as_str())
        .collect();
    let mut used = BTreeSet::new();
    for (name, bytes) in files {
        let is_text = !matches!(
            kind(name),
            Some(
                AssetKind::Image
                    | AssetKind::Model
                    | AssetKind::Sound
                    | AssetKind::Font
                    | AssetKind::Terrain
                    | AssetKind::Tilemap
            )
        );
        if is_text && !find_names(&String::from_utf8_lossy(bytes), &images, &mut used) {
            return Vec::new();
        }
    }
    // `./Wood.PNG` in a model is `wood.png` in the project, on Windows.
    let same = |name: &str| {
        let steps = name.split(['/', '\\']);
        let steps: Vec<&str> = steps.filter(|step| !matches!(*step, "" | ".")).collect();
        steps.join("/").to_lowercase()
    };
    let in_models: BTreeSet<String> = parts.iter().map(|(name, _)| same(name)).collect();
    // Normal maps and pixel-art versions belong to an image by their name.
    let needed: BTreeSet<&str> = images
        .iter()
        .filter(|name| used.contains(*name) || !in_models.contains(&same(name)))
        .map(|name| plain_image(name))
        .collect();
    images
        .into_iter()
        .filter(|name| !needed.contains(plain_image(name)))
        .map(String::from)
        .collect()
}

/// Notes which images a text names. Returns `false` if it has something that
/// could be a piece of a name: an image's ending without the rest before it.
fn find_names<'a>(text: &str, images: &[&'a str], used: &mut BTreeSet<&'a str>) -> bool {
    const ENDINGS: [&str; 3] = ["png", "jpg", "jpeg"];
    let small = text.to_ascii_lowercase();
    ENDINGS.iter().all(|ending| {
        small.match_indices(ending).all(|(start, _)| {
            let before = &text[..start + ending.len()];
            let whole = images.iter().find(|image| {
                let rest = before.strip_suffix(**image);
                rest.is_some_and(|rest| rest.ends_with(['"', '\'', '`']))
            });
            used.extend(whole);
            whole.is_some()
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn left_out(images: &[&str], parts: &[&str], texts: &[(&str, &str)]) -> Vec<String> {
        let empty = |name: &&str| (name.to_string(), Vec::new());
        let texts = texts
            .iter()
            .map(|(name, text)| (name.to_string(), text.as_bytes().to_vec()));
        let files = images.iter().map(empty).chain(texts).collect();
        only_in_models(&files, &parts.iter().map(empty).collect())
    }

    #[test]
    fn images_stay_if_anything_but_a_model_could_use_them() {
        let images = ["m/wood.png", "m/Stone.jpg", "ui/menu.png"];
        let parts = ["m/wood.png", "m/./stone.JPG"];
        let with = |name: &str, text: &str| left_out(&images, &parts, &[(name, text)]);
        assert_eq!(with("a.lua", "print(1)"), ["m/wood.png", "m/Stone.jpg"]);
        // An image that no model has is not our business.
        assert_eq!(with("a.lua", "show('ui/menu.png')").len(), 2);
        // Named by a script, a scene, a material or the settings.
        for name in [
            "a.lua",
            "A.cs",
            "a.scene.ron",
            "a.material.ron",
            "project.ron",
        ] {
            assert_eq!(with(name, "x = \"m/wood.png\""), ["m/Stone.jpg"], "{name}");
        }
        // Names that are put together.
        for text in [
            "'m/' .. name .. '.png'",
            "\"m/\" .. \"wood.png\"",
            "$\"m/{name}.jpg\"",
            "name .. '.' .. 'PNG'",
            "'other/m/wood.png'",
        ] {
            assert!(with("a.lua", text).is_empty(), "{text}");
        }
    }

    #[test]
    fn versions_of_an_image_stay_together() {
        let images = [
            "wood.png",
            "wood_normal.png",
            "stone.png",
            "stone_normal.png",
        ];
        let scene = [("a.scene.ron", "\"wood.png\"")];
        assert_eq!(
            left_out(&images, &images, &scene),
            ["stone.png", "stone_normal.png"]
        );
        assert_eq!(
            left_out(&images, &images[1..3], &[]),
            ["stone.png"; 0],
            "the normal maps belong to images that are needed"
        );
    }
}
