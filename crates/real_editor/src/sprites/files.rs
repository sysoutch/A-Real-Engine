//! Writes the pictures of a sprite into the project, and never over something
//! that somebody else made.

use real_engine::prelude::SpriteViews;
use real_runtime::Project;
use real_scene::{RawValue, Registry, Scene, SceneEntity, VERSION};
use real_sprites::{fingerprint, Made, SpriteRecipe};

use super::{prefab_of, Finished};
use crate::assistant::ron_text::merge;
use crate::workspace::{file_label, Workspace};

/// Why pictures were not written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// These files are not from the recipe, or somebody painted on them.
    InTheWay(Vec<String>),
    Problem(String),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::InTheWay(files) => write!(
                f,
                "{} would be replaced, but the recipe did not make {} like this: somebody else \
                 did, or painted on it.",
                files.join(", "),
                if files.len() == 1 { "it" } else { "them" }
            ),
            Self::Problem(problem) => f.write_str(problem),
        }
    }
}

impl From<String> for Refused {
    fn from(problem: String) -> Self {
        Self::Problem(problem)
    }
}

/// What is in a file, as a number. `None` if it is not there.
fn content(project: &Project, name: &str) -> Option<u64> {
    let bytes = std::fs::read(project.path(name)).ok()?;
    Some(fingerprint(&[&bytes]))
}

impl Workspace {
    /// Writes the pictures and the prefab of a recipe, and what they were made
    /// from into the recipe. With `force`, it also replaces files that are not
    /// from the recipe. Returns what it did in a few words.
    pub fn write_sprite(
        &mut self,
        file: &str,
        finished: &Finished,
        force: bool,
    ) -> Result<String, Refused> {
        let project = self.project.clone();
        let text = std::fs::read_to_string(project.path(file));
        let text = text.map_err(|error| format!("{file} cannot be read: {error}"))?;
        let mut recipe = SpriteRecipe::from_ron(&text)?;
        let before = recipe.made.take().map(|made| made.files);
        let before = before.unwrap_or_default();
        let new = finished.pictures.files(&SpriteRecipe::images_of(file))?;
        let numbers: Vec<u64> = new.iter().map(|(_, b)| fingerprint(&[b])).collect();
        let is_ours = |name: &str, number: u64| {
            let mut ours = before.iter();
            ours.any(|(known, was)| known == name && *was == number)
        };
        let in_the_way = new.iter().zip(&numbers).filter_map(|((name, _), new)| {
            let there = content(&project, name)?;
            (there != *new && !is_ours(name, there)).then(|| name.clone())
        });
        let in_the_way: Vec<String> = in_the_way.collect();
        if !in_the_way.is_empty() && !force {
            return Err(Refused::InTheWay(in_the_way));
        }
        let mut written = 0;
        for ((name, bytes), number) in new.iter().zip(&numbers) {
            if content(&project, name) != Some(*number) {
                project.write(name, bytes)?;
                written += 1;
            }
        }
        // Another choice of looks leaves images behind that do not fit any more.
        let mut removed = Vec::new();
        for (name, was) in &before {
            let stays = new.iter().any(|(new, _)| new == name);
            if !stays && content(&project, name) == Some(*was) {
                std::fs::remove_file(project.path(name)).ok();
                removed.push(name.clone());
            }
        }
        let prefab = prefab_of(file);
        let old = std::fs::read_to_string(project.path(&prefab)).ok();
        let text = prefab_text(
            &self.registry(),
            old.as_deref(),
            file,
            &recipe,
            finished,
            !self.project.settings.two_d,
        )
        .map_err(|error| format!("{prefab} cannot be changed: {error}"))?;
        if old.as_ref() != Some(&text) {
            project.write(&prefab, &text)?;
        }
        recipe.made = Some(Made {
            from: finished.from,
            files: new.into_iter().map(|(name, _)| name).zip(numbers).collect(),
        });
        project.write(file, recipe.to_ron()?)?;
        self.refresh();
        let mut said = match written {
            0 => "The images were up to date already.".to_string(),
            1 => "Made 1 image and the prefab.".to_string(),
            count => format!("Made {count} images and the prefab."),
        };
        if !removed.is_empty() {
            said += &format!(" Removed {}.", removed.join(", "));
        }
        log::info!("{file}: {said}");
        Ok(said)
    }
}

/// With so few pictures all around, going softly from one to the next bends what they show.
const FEW_SIDES: u32 = 8;

fn changes_at_once(views: &SpriteViews) -> bool {
    views.sides <= FEW_SIDES
}

/// A prefab that shows the pictures. What somebody added to it stays. `in_3d` lets a new
/// one stand in the world and turn to the camera.
fn prefab_text(
    registry: &Registry,
    old: Option<&str>,
    file: &str,
    recipe: &SpriteRecipe,
    finished: &Finished,
    in_3d: bool,
) -> Result<String, String> {
    let mut scene = match old {
        Some(text) => Scene::from_ron(text).map_err(|error| error.to_string())?,
        None => Scene {
            version: VERSION,
            environment: None,
            entities: Vec::new(),
        },
    };
    let is_new = scene.entities.is_empty();
    if is_new {
        scene.entities.push(SceneEntity {
            name: Some(file_label(file)),
            ..Default::default()
        });
    }
    let root = &mut scene.entities[0].components;
    let made = &finished.pictures;
    let before = root.get("SpriteViews");
    let before = before.and_then(|views| ron::from_str::<SpriteViews>(views.get_ron()).ok());
    if made.views.is_none() {
        root.remove("SpriteViews");
    }
    if made.clips.is_empty() {
        root.remove("SpriteAnimation");
    }
    let mut change = |name: &str, change: &str| -> Result<(), String> {
        let text = match root.get(name) {
            Some(old) => merge(old.get_ron(), change),
            None => change.to_string(),
        };
        let text = RawValue::from_ron(&text).map_err(|error| error.to_string())?;
        let (value, _) = registry.open(name, text).map_err(|e| e.to_string())?;
        let closed = registry.close(name, &value).map_err(|e| e.to_string())?;
        root.insert(name.into(), closed);
        Ok(())
    };
    let image = recipe.main_image(file);
    let size = made.size;
    change(
        "Sprite",
        &format!(
            "(image: Some({image:?}), size: ({:?}, {:?}))",
            size.x, size.y
        ),
    )?;
    if in_3d && made.views.is_none() && (is_new || before.is_some()) {
        change("Standing", "()")?;
    }
    if let Some(views) = &made.views {
        // How it goes from one picture to the next is chosen in the game. Only the start is
        // from here.
        let at_once = changes_at_once(views);
        if before.as_ref().map(changes_at_once).unwrap_or(false) != at_once {
            let usual = SpriteViews::default();
            let (blend, squeeze, smooth) = match at_once {
                true => (0.0, 1.0, false),
                false => (usual.blend, usual.squeeze, true),
            };
            change(
                "SpriteViews",
                &format!("(blend: {blend:?}, squeeze: {squeeze:?}, smooth: {smooth})"),
            )?;
        }
        change(
            "SpriteViews",
            &format!(
                "(columns: {}, rows: {}, sides: {}, heights: {}, lowest: {:?}, highest: {:?}, \
                 mirrored: {}, origin: ({:?}, {:?}), reach: ({:?}, {:?}), below: {:?}, \
                 depth: {:?})",
                views.columns,
                views.rows,
                views.sides,
                views.heights,
                views.lowest,
                views.highest,
                views.mirrored,
                views.origin.x,
                views.origin.y,
                views.reach.x,
                views.reach.y,
                views.below,
                views.depth
            ),
        )?;
    }
    if !made.clips.is_empty() {
        let clips = ron::to_string(&made.clips).map_err(|error| error.to_string())?;
        change(
            "SpriteAnimation",
            &format!(
                "(columns: {}, rows: {}, clips: {clips})",
                made.columns, made.rows
            ),
        )?;
    }
    scene.to_ron().map_err(|error| error.to_string())
}
