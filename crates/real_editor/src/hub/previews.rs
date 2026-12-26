//! A small picture of what every preset makes, taken while it plays. They are
//! made by `cargo run -p real_editor -- --shot crates/real_editor/previews
//! previews`, which also writes the list.

use std::collections::HashMap;

use crate::templates::Recipe;

include!("../../previews/list.rs");

/// Width divided by height of every picture.
pub const SHAPE: f32 = 16.0 / 9.0;

/// The picture of what this recipe makes, if there is one.
pub fn picture(recipe: &Recipe) -> Option<image::RgbaImage> {
    let name = recipe.at_the_start().slug();
    let (_, bytes) = ALL.iter().find(|(known, _)| *known == name)?;
    Some(image::load_from_memory(bytes).ok()?.to_rgba8())
}

/// The pictures that were shown so far, ready for the graphics card.
#[derive(Default)]
pub struct Previews(HashMap<String, Option<egui::TextureHandle>>);

impl Previews {
    /// The picture of what this recipe makes, if there is one.
    pub fn of(&mut self, context: &egui::Context, recipe: &Recipe) -> Option<egui::TextureId> {
        let name = recipe.at_the_start().slug();
        let made = self.0.entry(name.clone()).or_insert_with(|| {
            let picture = picture(recipe)?;
            let size = [picture.width() as usize, picture.height() as usize];
            let picture = egui::ColorImage::from_rgba_unmultiplied(size, &picture);
            let options = egui::TextureOptions::LINEAR;
            Some(context.load_texture(format!("preview {name}"), picture, options))
        });
        made.as_ref().map(egui::TextureHandle::id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::templates::Platform;

    #[test]
    fn every_preset_has_a_picture() {
        let mut names = std::collections::BTreeSet::new();
        for recipe in Recipe::all(Platform::Desktop) {
            let name = recipe.at_the_start().slug();
            let found = ALL.iter().find(|(known, _)| *known == name);
            let (_, bytes) = found.unwrap_or_else(|| {
                panic!("{name} has no picture. Run `cargo run -p real_editor -- --shot crates/real_editor/previews previews`")
            });
            assert!(image::load_from_memory(bytes).is_ok(), "{name}");
            names.insert(name);
        }
        assert_eq!(ALL.len(), names.len(), "a picture is left over");
    }
}
