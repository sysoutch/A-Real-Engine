//! Finished games only need the pictures of a model that is there for a sprite.

use real_runtime::{full_name, AssetKind, Project};
use real_sprites::SpriteRecipe;

use crate::workspace::file_label;

/// Models that are only there to make pictures from. Those that anything else
/// could use stay in the game: a scene, a prefab or a script that names them.
pub fn only_for_pictures(project: &Project, files: &[(String, Vec<u8>)]) -> Vec<String> {
    let assets = project.assets();
    let of = |wanted: AssetKind| {
        let all = assets.iter().filter(move |(kind, _)| *kind == wanted);
        all.map(|(_, name)| name.as_str())
    };
    let recipes = of(AssetKind::Sprite).filter_map(|name| {
        let text = std::fs::read_to_string(project.path(name)).ok()?;
        SpriteRecipe::from_ron(&text).ok()
    });
    let pictured: Vec<String> = recipes.map(|recipe| recipe.model).collect();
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
    // A script that puts names of models together can mean any of them.
    let builds_names = texts.iter().any(|(name, text)| {
        !name.ends_with(".ron")
            && [
                "\".gl",
                "'.gl",
                "}.gl",
                "\"models/\"",
                "'models/'",
                "`models/$",
            ]
            .iter()
            .any(|part| text.contains(part))
    });
    if builds_names {
        return Vec::new();
    }
    let is_used = |model: &str| {
        let label = file_label(model);
        let file = format!("{label}.gl");
        // Scripts can add the ending themselves. In a scene, the same words
        // are only the name of an object.
        let words = [format!("\"{label}\""), format!("'{label}'")];
        texts.iter().any(|(name, text)| {
            let mut words = words.iter();
            text.contains(&file)
                || !name.ends_with(".ron") && words.any(|word| text.contains(word.as_str()))
        })
    };
    let spare = |model: &&str| {
        // The low-poly version goes the way of the full one.
        let full = full_name(model).unwrap_or(model.to_string());
        let is_pictured = pictured
            .iter()
            .any(|known| known == model || *known == full);
        is_pictured && !is_used(model) && !is_used(&full)
    };
    of(AssetKind::Model)
        .filter(spare)
        .map(String::from)
        .collect()
}
