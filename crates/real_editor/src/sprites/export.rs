//! Finished games only need the pictures of a sprite, not what they were taken
//! of.

use std::collections::BTreeSet;

use real_runtime::{full_name, AssetKind, Project};
use real_sprites::{parts_of, SpriteRecipe};

use crate::workspace::file_label;

/// How scripts put names of files together, by the kind: endings that stand
/// alone.
fn endings(kind: AssetKind) -> &'static [&'static str] {
    match kind {
        AssetKind::Model => &[".gl"],
        AssetKind::Image => &[".png", ".jp"],
        AssetKind::Prefab => &[".prefab"],
        AssetKind::Material => &[".material"],
        AssetKind::Geometry => &[".geometry"],
        AssetKind::Terrain => &[".terrain"],
        AssetKind::Light => &[".light"],
        AssetKind::Tilemap | AssetKind::Tileset => &[".tile"],
        AssetKind::Shader => &[".wgsl"],
        _ => &[],
    }
}

/// Models, prefabs and what they are made of that are only there to make
/// pictures from. Those that anything else could use stay in the game: a scene,
/// a prefab or a script that names them.
pub fn only_for_pictures(project: &Project, files: &[(String, Vec<u8>)]) -> Vec<String> {
    let assets = project.assets();
    let recipes = assets.iter().filter(|(kind, _)| *kind == AssetKind::Sprite);
    let recipes = recipes.filter_map(|(_, name)| {
        let text = std::fs::read_to_string(project.path(name)).ok()?;
        SpriteRecipe::from_ron(&text).ok()
    });
    let mut pictured = BTreeSet::new();
    for recipe in recipes {
        if AssetKind::of(&recipe.model) == Some(AssetKind::Prefab) {
            pictured.extend(parts_of(project, &recipe.model));
        }
        pictured.insert(recipe.model);
    }
    if pictured.is_empty() {
        return Vec::new();
    }
    let is_text = |name: &str| {
        [".ron", ".lua", ".js", ".ts", ".cs"]
            .iter()
            .any(|end| name.ends_with(end))
    };
    let texts: Vec<_> = files
        .iter()
        .filter(|(name, _)| is_text(&name.to_ascii_lowercase()))
        .map(|(name, bytes)| (name, String::from_utf8_lossy(bytes)))
        .collect();
    // A script that puts names together can mean any file of this kind.
    let builds_names = |kind: AssetKind, name: &str| {
        let folder = name.rsplit_once('/').map(|(folder, _)| folder);
        let ends = endings(kind).iter();
        let mut parts: Vec<String> = ends
            .flat_map(|end| ["\"", "'", "`", "}"].map(|start| format!("{start}{end}")))
            .collect();
        if let Some(folder) = folder {
            parts.push(format!("\"{folder}/\""));
            parts.push(format!("'{folder}/'"));
            parts.push(format!("{folder}/$"));
            parts.push(format!("{folder}/{{"));
        }
        let mut scripts = texts.iter().filter(|(name, _)| !name.ends_with(".ron"));
        scripts.any(|(_, text)| parts.iter().any(|part| text.contains(part)))
    };
    let is_used = |asset: &str, spare: &BTreeSet<String>| {
        let label = file_label(asset);
        let file = match AssetKind::of(asset) {
            Some(AssetKind::Model) => format!("{label}.gl"),
            _ => asset.rsplit('/').next().unwrap_or(asset).to_string(),
        };
        // Scripts can add the ending themselves. In a scene, the same words
        // are only the name of an object.
        let words = [format!("\"{label}\""), format!("'{label}'")];
        texts.iter().any(|(name, text)| {
            let mut words = words.iter();
            // What only goes into pictures itself does not count.
            !spare.contains(*name)
                && (text.contains(&file)
                    || !name.ends_with(".ron") && words.any(|word| text.contains(word.as_str())))
        })
    };
    // The low-poly version goes the way of the full one.
    let full = |name: &str| full_name(name).unwrap_or(name.to_string());
    let mut spare: BTreeSet<String> = assets
        .iter()
        .filter(|(kind, name)| {
            let is_pictured = pictured.contains(name) || pictured.contains(&full(name));
            is_pictured && !builds_names(*kind, name)
        })
        .map(|(_, name)| name.clone())
        .collect();
    // What a file names that stays has to stay as well, and so on.
    loop {
        let used: Vec<String> = spare
            .iter()
            .filter(|name| is_used(name, &spare) || is_used(&full(name), &spare))
            .cloned()
            .collect();
        if used.is_empty() {
            return spare.into_iter().collect();
        }
        spare.retain(|name| !used.contains(name));
    }
}
