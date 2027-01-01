//! Fur and hair: their settings in the Inspector, used with the mouse at all sizes, and a small scene for
//! browsers.

use std::path::Path;
use std::sync::Arc;

use real_engine::prelude::Vec3;

use super::Robot;
use crate::export::Target;
use crate::templates::{Game, Kind, Platform, Recipe};

const SIZES: [(u32, u32); 3] = [(1000, 680), (1600, 900), (2560, 1440)];

const LOOKS: [&str; 4] = ["Cartoon", "Stylized", "Realistic", "LowPoly"];

/// The same hairstyle in one of its looks, in front of the rest.
fn person(look: &str, x: f32) -> String {
    format!(
        "(name: {look:?}, components: {{ \"Transform\": (translation: ({x:.1}, 0.0, 5.0), rotation: (0.0, 1.0, 0.0, 0.0)), \
         \"Figure\": (hair: Quiff, beard: Full, hat: None, hair_color: (0.62, 0.03, 0.022), hair_look: {look}), \
         \"AnimationPlayer\": (model: \"Person\", clip: \"Idle\") }}),"
    )
}

fn scene(short: &str, curly: &str) -> String {
    let ball = |name: &str, material: &str, x: f32| {
        format!(
            "(name: {name:?}, components: {{ \"Transform\": (translation: ({x:.1}, 1.2, 1.5), scale: (1.6, 1.6, 1.6)), \
             \"MeshRenderer\": (mesh: \"sphere\", material: {material:?}) }}),"
        )
    };
    format!(
        "#![enable(implicit_some)]\n(version: 1, entities: [{}{}\
         (name: \"Horse\", components: {{ \"Transform\": (translation: (0.0, 0.0, 2.5)), \
         \"Figure\": (kind: Horse), \"AnimationPlayer\": (model: \"Horse\", clip: \"Walk\") }}),{}])",
        ball("Furry", short, -2.2),
        ball("Curly", curly, 2.2),
        LOOKS
            .iter()
            .zip([-2.4, -0.8, 0.8, 2.4])
            .map(|(look, x)| person(look, x))
            .collect::<String>()
    )
}

pub(super) fn tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let project = folder.join(format!("project-{}-fur", std::process::id()));
    let mut recipe = Recipe::new("Fur", Kind::ThreeD, Game::Empty);
    recipe.platforms = vec![Platform::Desktop, Platform::Web, Platform::Mobile];
    robot.size = SIZES[1];
    robot.editor.create(&project, &recipe);
    robot.wait(3);
    let short = robot.workspace().new_material(Some("fur"));
    let curly = robot.workspace().new_material(Some("fur curly"));
    let objects = real_scene::Scene::from_ron(&scene(&short, &curly));
    let objects = objects.map_err(|problem| problem.to_string())?;
    let made = robot.workspace().document.insert(&objects, None);
    let first = *made.first().ok_or("nothing was made")?;
    let person = made[made.len() - 2];
    robot.workspace().select(person, false);
    for size in SIZES {
        robot.size = size;
        robot.wait(30);
        robot.save_picture(&folder.join(format!("{}-hair.png", size.0)))?;
    }
    robot.workspace().select(first, false);
    for size in SIZES {
        robot.size = size;
        robot.workspace().material = Some(short.clone());
        robot.wait(30);
        robot.save_picture(&folder.join(format!("{}-on.png", size.0)))?;
        robot.scroll(
            egui::Pos2::new(size.0 as f32 - 150.0, size.1 as f32 * 0.6),
            1500.0,
        );
        robot.wait(20);
        robot.save_picture(&folder.join(format!("{}-below.png", size.0)))?;
    }
    robot.size = SIZES[1];
    robot.wait(10);
    // Another color at the tips, which shows one more setting.
    let mut other = (*robot.workspace().document.materials[&short]).clone();
    other.fur.tips = Vec3::new(0.15, 0.1, 0.1).extend(1.0);
    other.fur.lay = Vec3::ZERO;
    let materials = &mut robot.workspace().document.materials;
    materials.insert(short.clone(), Arc::new(other));
    robot.wait(20);
    robot.save_picture(&folder.join("tips.png"))?;
    let label = robot.words("Fur")?;
    for name in ["off", "on-again"] {
        robot.click(label + egui::vec2(CHECK_AT, 0.0));
        robot.wait(20);
        robot.save_picture(&folder.join(format!("{name}.png")))?;
    }
    if !robot.workspace().document.materials[&short].fur.is_there() {
        return Err("the fur did not come back with a second click".into());
    }
    let mut plain = (*robot.workspace().document.materials[&curly]).clone();
    plain.fur.curl = 0.0;
    let materials = &mut robot.workspace().document.materials;
    materials.insert(short, Arc::new(plain));
    if !robot.workspace().save() {
        return Err("the scene could not be saved".into());
    }
    robot.workspace().start();
    robot.wait(120);
    robot.save_picture(&folder.join("played.png"))?;
    robot.workspace().stop();
    let place = folder.join("web");
    std::fs::create_dir_all(&place).map_err(|error| error.to_string())?;
    let made = robot.workspace().export_to(Target::Web, &place)?;
    println!("{}: {}", made.program().display(), made.summary());
    Ok(())
}

/// From the middle of a setting's name to its box.
const CHECK_AT: f32 = 152.0;
