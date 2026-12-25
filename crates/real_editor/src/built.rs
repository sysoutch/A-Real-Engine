//! Models that are built from parts. The list of parts is kept beside the
//! model, so that an assistant or a person can change it later.

use std::path::Path;

use real_engine::prelude::Vec3;
use real_props::{BuiltModel, ModelRecipe};
use real_runtime::low_poly_name;

use crate::workspace::{file_label, Workspace};

const MODEL_END: &str = ".glb";
/// Games do not contain these files.
const RECIPE_END: &str = ".parts.json";
/// Pictures that models are built after. Its dot keeps it out of the assets, and
/// with it out of the game.
pub const REFERENCES: &str = ".references";

/// What there is to say about a new model.
pub struct Written {
    pub file: String,
    pub low_file: String,
    pub low: Vec3,
    pub high: Vec3,
    /// Of the model and of its low-poly version.
    pub triangles: [usize; 2],
    /// What moves by itself.
    pub groups: Vec<String>,
}

pub fn model_file(name: &str) -> String {
    format!("models/{name}{MODEL_END}")
}

/// Where the parts of a model are written down.
pub fn recipe_file(model: &str) -> String {
    let stem = model.strip_suffix(MODEL_END).unwrap_or(model);
    format!("{stem}{RECIPE_END}")
}

impl Workspace {
    /// The parts of a model, if it was built from some.
    pub fn read_parts(&self, model: &str) -> Result<Option<ModelRecipe>, String> {
        let file = recipe_file(model);
        let path = self.project.path(&file);
        if !path.exists() {
            return Ok(None);
        }
        let text = std::fs::read_to_string(path).map_err(|error| format!("{file}: {error}"))?;
        let recipe = serde_json::from_str(&text).map_err(|error| format!("{file}: {error}"))?;
        Ok(Some(recipe))
    }

    /// Builds a model and its low-poly version, and writes both with the list
    /// of parts. Nothing is written if a part is wrong.
    pub fn build_parts(&mut self, model: &str, recipe: &ModelRecipe) -> Result<Written, String> {
        let fine = recipe.build(false)?;
        let plain = recipe.build(true)?;
        let low_file = low_poly_name(model).ok_or("a name cannot end with _low")?;
        let bytes = |built: &BuiltModel| built.model.to_bytes();
        let (fine_bytes, plain_bytes) = (bytes(&fine)?, bytes(&plain)?);
        let text = serde_json::to_string_pretty(recipe).map_err(|error| error.to_string())?;
        self.project.write(model, fine_bytes)?;
        self.project.write(&low_file, plain_bytes)?;
        self.project.write(&recipe_file(model), text + "\n")?;
        self.refresh();
        let is_asked = self.new_model.was_built(model);
        if is_asked && self.dialog.is_none() {
            self.say(format!("Your assistant built {}", file_label(model)));
        }
        Ok(Written {
            file: model.into(),
            low_file,
            low: fine.low,
            high: fine.high,
            triangles: [fine.triangles, plain.triangles],
            groups: recipe
                .groups
                .iter()
                .map(|group| group.name.clone())
                .collect(),
        })
    }

    /// Keeps a picture that a model shall look like in the project, and gives
    /// its name there.
    pub fn keep_reference(&self, name: &str, png: &[u8]) -> Result<String, String> {
        let file = format!("{REFERENCES}/{name}.png");
        self.project.write(&file, png)?;
        Ok(file)
    }

    /// A picture that lies in the project.
    pub fn read_reference(&self, file: &str) -> Result<Vec<u8>, String> {
        let inside = Path::new(file)
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)));
        if !inside {
            return Err(format!("`{file}` is not a picture inside of the project"));
        }
        std::fs::read(self.project.path(file)).map_err(|error| format!("{file}: {error}"))
    }
}
