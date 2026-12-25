//! Pictures of the things and figures of the Create menu.

use std::path::Path;

use real_engine::prelude::*;

use super::Robot;
use crate::kinds;
use crate::objects::{self, TEMPLATES};
use crate::panels::find_by_name;
use crate::templates::{Game, Kind, Recipe};
use crate::workspace::Action;

fn open(robot: &mut Robot, project: &Path) {
    let recipe = Recipe::new("Things", Kind::ThreeD, Game::Empty);
    robot.editor.create(project, &recipe);
    robot.wait(3);
    for old in ["Scenery", "Ball"] {
        if let Some(old) = find_by_name(&robot.workspace().document, old) {
            robot.workspace().select(old, false);
            robot.workspace().run(Action::Delete);
        }
    }
}

/// The small pictures in the Create menu, and the list of them.
pub fn pictures(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let project = std::env::temp_dir().join(format!("real_editor_kinds_{}", std::process::id()));
    open(robot, &project);
    let mut list = String::from(
        "// Written by `cargo run -p real_editor -- --shot crates/real_editor/kinds kinds`.\n\
         const PICTURES: &[(&str, &[u8])] = &[\n",
    );
    for kind in kinds::all() {
        let (renderer, _) = robot.screen.as_mut().ok_or("no graphics")?;
        let texture = renderer.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("kind"),
            size: wgpu::Extent3d {
                width: kinds::DRAWN,
                height: kinds::DRAWN,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: renderer.format(),
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let workspace = robot.editor.workspace.as_mut().ok_or("no project")?;
        if !workspace.draw_kind(renderer, &view, kind) {
            return Err(format!("{} shows nothing", kind.name));
        }
        let picture = renderer.read(&texture)?;
        let picture = cut_out(&picture)?;
        let name = kinds::file_of(kind.name);
        let file = std::fs::File::create(folder.join(&name)).map_err(|error| error.to_string())?;
        image::codecs::jpeg::JpegEncoder::new_with_quality(file, 86)
            .encode_image(&picture)
            .map_err(|error| error.to_string())?;
        list += &format!("    ({:?}, include_bytes!({name:?})),\n", kind.name);
    }
    list += "];\n";
    std::fs::write(folder.join("list.rs"), list).map_err(|error| error.to_string())?;
    std::fs::remove_dir_all(&project).ok();
    Ok(())
}

/// The square around what a picture shows, as large as it is kept.
fn cut_out(picture: &Image) -> Result<image::RgbImage, String> {
    let (wide, high) = (picture.width, picture.height);
    let all = image::RgbaImage::from_raw(wide, high, picture.rgba.clone()).ok_or("no picture")?;
    let all = image::DynamicImage::from(all).to_rgb8();
    let empty = *all.get_pixel(0, 0);
    let (mut low, mut high) = ([wide, high], [0, 0]);
    for (x, y, pixel) in all.enumerate_pixels() {
        let differs = (0..3).any(|part| pixel[part].abs_diff(empty[part]) > 6);
        if differs {
            (low, high) = (
                [low[0].min(x), low[1].min(y)],
                [high[0].max(x), high[1].max(y)],
            );
        }
    }
    let size = [0, 1].map(|axis| high[axis].saturating_sub(low[axis]) as f32);
    let side = (size[0].max(size[1]) * 1.14).ceil() as u32;
    let mut square = image::RgbImage::from_pixel(side, side, empty);
    let start = [0, 1].map(|axis| {
        let middle = (low[axis] + high[axis]) as i64 / 2;
        side as i64 / 2 - middle
    });
    image::imageops::overlay(&mut square, &all, start[0], start[1]);
    let small = image::imageops::FilterType::Lanczos3;
    Ok(image::imageops::resize(
        &square,
        kinds::SIZE,
        kinds::SIZE,
        small,
    ))
}

/// Every thing and figure in one scene, their settings and the menu.
pub fn tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    robot.size = (1600, 1000);
    let project = folder.join(format!("project-{}-things", std::process::id()));
    open(robot, &project);
    let group = |group: &'static str| TEMPLATES.iter().filter(move |kind| kind.group == group);
    for (group, columns, gap, back) in [
        (group(objects::THINGS), 6, 3.4, 0.0),
        (group(objects::FIGURES), 8, 2.2, -5.0),
    ] {
        for (index, kind) in group.enumerate() {
            robot.workspace().run(Action::Create(kind.name, None));
            let workspace = robot.workspace();
            let id = workspace.selection[0];
            let x = (index % columns) as f32 - (columns as f32 - 1.0) * 0.5;
            let z = (index / columns) as f32 * 4.5 + back;
            let place = Transform::from_xyz(-x * gap, 0.0, z);
            workspace
                .document
                .edit(id, |node| node.set_transform(&place));
        }
    }
    let camera = &mut robot.workspace().camera;
    camera.turn_to(std::f32::consts::PI, -0.5);
    camera.look_at(Vec3::new(0.0, 0.5, 2.0), 17.0);
    robot.workspace().selection.clear();
    robot.wait(20);
    robot.save_picture(&folder.join("1-all.png"))?;
    for (name, picture, up, away) in [
        ("Chest", "2-chest", 0.5, 3.2),
        ("Door", "3-door", 1.1, 5.0),
        ("Farmer", "4-farmer", 1.0, 4.0),
        ("Crab", "5-crab", 0.4, 3.0),
    ] {
        let workspace = robot.workspace();
        let id = find_by_name(&workspace.document, name).ok_or("it is not there")?;
        workspace.select(id, false);
        let place = workspace.document.get(id).and_then(|node| node.transform());
        let middle = place.unwrap_or_default().translation + Vec3::Y * up;
        workspace.camera.turn_to(3.5, -0.3);
        workspace.camera.look_at(middle, away);
        robot.wait(20);
        robot.save_picture(&folder.join(format!("{picture}.png")))?;
    }
    menus(robot, folder)
}

/// The Create menu with its pictures, in a large and a small window.
fn menus(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    for (size, end) in [
        ((1600, 1000), ""),
        ((1024, 640), "-small"),
        ((480, 640), "-tiny"),
    ] {
        robot.size = size;
        robot.wait(3);
        for group in [
            objects::THINGS,
            objects::FIGURES,
            objects::PLANTS,
            objects::VEHICLES,
        ] {
            let menu = robot.spot("menu Create")?;
            robot.click(menu);
            robot.wait(5);
            let entry = robot.words(group)?;
            robot.click(entry);
            robot.wait(12);
            let name = format!("6-menu-{}{end}.png", group.to_lowercase());
            robot.save_picture(&folder.join(name))?;
            robot.press(egui::Key::Escape, egui::Modifiers::NONE);
            robot.wait(5);
        }
    }
    Ok(())
}
