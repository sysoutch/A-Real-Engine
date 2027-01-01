//! The settings of a material.

use super::pick::pick_name;
use super::{grid, name, number, readable, slider};
use crate::widgets;
use egui::{DragValue, Ui};
use real_engine::prelude::*;
use real_runtime::MaterialFile;

/// How long hairs are when fur is switched on, in meters.
const USUAL_HAIR: f32 = 0.04;

pub(super) fn vec4_color(ui: &mut Ui, label: &str, color: &mut Vec4) {
    name(ui, label);
    let mut shown = color.to_array();
    if ui.color_edit_button_rgba_unmultiplied(&mut shown).changed() {
        *color = shown.into();
    }
    ui.end_row();
}

pub fn texture_field(ui: &mut Ui, id: &str, images: &[String], texture: &mut Option<String>) {
    ui.horizontal(|ui| {
        let mut on = texture.is_some();
        let usable = on || !images.is_empty();
        if ui
            .add_enabled_ui(usable, |ui| widgets::check(ui, &mut on))
            .inner
            .on_disabled_hover_text("Import an image first")
            .changed()
        {
            *texture = on.then(|| images.first().cloned()).flatten();
        }
        if let Some(texture) = texture {
            pick_name(ui, id, images, texture);
        }
    });
}

pub fn material(ui: &mut Ui, file: &mut MaterialFile, images: &[String]) {
    grid(ui, "material", |ui| {
        surface_kind(ui, file);
        colors(ui, file);
        params(ui, file);
        if file.surface == Surface::Ground {
            paths(ui, file);
        }
        if file.surface == Surface::Toon {
            shade_pattern(ui, file);
        }
        extras(ui, file);
        if matches!(file.surface, Surface::Lit | Surface::Toon) {
            maps(ui, file, images);
            transparency(ui, file);
            strands(ui, file);
            fur(ui, file, images);
        } else if let Some(help) = MaterialFile::texture_use(file.surface) {
            name(ui, "Texture").on_hover_text(help);
            texture_field(ui, "Texture", images, &mut file.texture);
            ui.end_row();
        }
        outline(ui, file);
        sides(ui, file);
    });
}

/// What kind of surface it is. Another one starts with its own usual settings.
fn surface_kind(ui: &mut Ui, file: &mut MaterialFile) {
    name(ui, "Surface");
    let mut surface = file.surface;
    widgets::combo("surface")
        .selected_text(readable(&format!("{surface:?}")))
        .show_ui(ui, |ui| {
            for option in [
                Surface::Lit,
                Surface::Toon,
                Surface::Water,
                Surface::SnowIce,
                Surface::Grass,
                Surface::Ground,
                Surface::Terrain,
                Surface::Rock,
            ] {
                ui.selectable_value(&mut surface, option, readable(&format!("{option:?}")));
            }
        });
    if surface != file.surface {
        // The other numbers mean something else on every surface.
        let before = std::mem::replace(file, MaterialFile::with_surface(surface));
        file.texture = before.texture;
        file.double_sided = before.double_sided;
        let alike = |surface| matches!(surface, Surface::Lit | Surface::Toon);
        if alike(before.surface) && alike(surface) {
            file.normal_texture = before.normal_texture;
            file.emissive_texture = before.emissive_texture;
            file.emissive = before.emissive;
            file.transparency = before.transparency;
            file.color = before.color;
        }
    }
    ui.end_row();
}

/// The colors that the surface has.
fn colors(ui: &mut Ui, file: &mut MaterialFile) {
    let color = match file.surface {
        Surface::Terrain => "Grass color",
        _ => "Color",
    };
    vec4_color(ui, color, &mut file.color);
    if file.surface == Surface::Toon {
        name(ui, "Shade color").on_hover_text("What the color is multiplied with in the shade");
        let mut shown = file.color2.truncate().to_array();
        if ui.color_edit_button_rgb(&mut shown).changed() {
            file.color2 = Vec3::from(shown).extend(file.color2.w);
        }
        ui.end_row();
    }
    match file.surface {
        Surface::Lit | Surface::Toon | Surface::Melt => {
            name(ui, "Emission").on_hover_text("The color that shines by itself, and how strongly");
            let strength = file.emissive.max_element().max(1.0);
            let mut color = (file.emissive / strength).to_array();
            let mut shown = strength;
            ui.horizontal(|ui| {
                let mut changed = ui.color_edit_button_rgb(&mut color).changed();
                changed |= ui
                    .add(DragValue::new(&mut shown).range(1.0..=100.0).prefix("×"))
                    .changed();
                if changed {
                    file.emissive = Vec3::from(color) * shown;
                }
            });
            ui.end_row();
        }
        Surface::Water => vec4_color(ui, "Deep color", &mut file.color2),
        Surface::SnowIce => vec4_color(ui, "Ice color", &mut file.color2),
        Surface::Grass => {
            vec4_color(ui, "Root color", &mut file.color2);
            name(ui, "Flower color");
            let mut shown = file.emissive.to_array();
            if ui.color_edit_button_rgb(&mut shown).changed() {
                file.emissive = shown.into();
            }
            ui.end_row();
        }
        Surface::Ground => vec4_color(ui, "Earth color", &mut file.color2),
        Surface::Rock => {}
        Surface::Terrain => {
            vec4_color(ui, "Rock color", &mut file.color2);
            let mut earth = file.extra.truncate();
            for (label, color) in [
                ("Sand color", &mut file.emissive),
                ("Earth color", &mut earth),
            ] {
                name(ui, label);
                let mut shown = color.to_array();
                if ui.color_edit_button_rgb(&mut shown).changed() {
                    *color = shown.into();
                }
                ui.end_row();
            }
            file.extra = earth.extend(file.extra.w);
        }
    }
}

/// The settings that mean something else on every surface.
fn params(ui: &mut Ui, file: &mut MaterialFile) {
    for (index, name) in MaterialFile::param_names(file.surface).iter().enumerate() {
        let used = file.surface != Surface::Lit
            || match index {
                2 => file.normal_texture.is_some(),
                3 => file.surface_texture.is_some(),
                _ => true,
            };
        // Something else already says where the bare places are.
        let told = file.surface == Surface::Ground
            && index == 3
            && (file.texture.is_some() || file.emissive.x > 0.0);
        if name.is_empty() || !used || told {
            continue;
        }
        let label = self::name(ui, *name);
        if file.surface == Surface::Toon && index == 0 {
            let mut steps = file.params.x.round().clamp(2.0, 6.0) as u32;
            if ui.add(slider(&mut steps, 2..=6)).changed() {
                file.params.x = steps as f32;
            }
            ui.end_row();
            continue;
        }
        if file.surface == Surface::Terrain && index >= 2 {
            let (help, low, high) = match index {
                2 => (
                    "Below this height in the world there is sand",
                    -100.0,
                    100.0,
                ),
                _ => ("Walls that face up less than this are rock", 0.1, 0.95),
            };
            label.on_hover_text(help);
            let field = DragValue::new(&mut file.params[index]).range(low..=high);
            let field = field.max_decimals(2).speed((high - low) * 0.002);
            ui.add(field.suffix(if index == 2 { " m" } else { "" }));
            ui.end_row();
            continue;
        }
        let high = match file.surface {
            Surface::Lit | Surface::Toon => 1.0,
            _ => 3.0,
        };
        ui.add(slider(&mut file.params[index], 0.0..=high).max_decimals(2));
        ui.end_row();
    }
}

/// Paths through the ground, and what they are made of.
fn paths(ui: &mut Ui, file: &mut MaterialFile) {
    let own = file.texture.is_none();
    if own {
        name(ui, "Path")
            .on_hover_text("How a path goes through the ground. A texture can say it more freely");
        let name = |shape: Option<PathShape>| match shape {
            Some(shape) => readable(&format!("{shape:?}")),
            None => "In patches".into(),
        };
        widgets::combo("path")
            .selected_text(name(PathShape::from_number(file.emissive.x)))
            .show_ui(ui, |ui| {
                for option in std::iter::once(None).chain(PathShape::ALL.map(Some)) {
                    let number = option.map_or(0.0, PathShape::number);
                    if ui
                        .selectable_value(&mut file.emissive.x, number, name(option))
                        .changed()
                        && file.emissive.y <= 0.0
                    {
                        file.emissive.y = 0.32;
                    }
                }
            });
        ui.end_row();
    }
    if own && file.emissive.x > 0.0 {
        name(ui, "Path width").on_hover_text("How much of the ground the path takes up");
        ui.add(slider(&mut file.emissive.y, 0.05..=1.0).max_decimals(2));
        ui.end_row();
    }
    name(ui, "Road").on_hover_text("What the paths are made of: every place without turf");
    let current = Road::from_number(file.extra.w).unwrap_or_default();
    widgets::combo("road")
        .selected_text(readable(&format!("{current:?}")))
        .show_ui(ui, |ui| {
            for option in Road::ALL {
                let name = readable(&format!("{option:?}"));
                ui.selectable_value(&mut file.extra.w, option.number(), name);
            }
        });
    ui.end_row();
    name(ui, "Path edge").on_hover_text("What is painted along the border of turf and bare earth");
    let name = |edge: Option<PathEdge>| match edge {
        Some(edge) => readable(&format!("{edge:?}")),
        None => "Soft".into(),
    };
    let current = PathEdge::from_number(file.extra.y);
    widgets::combo("path edge")
        .selected_text(name(current))
        .show_ui(ui, |ui| {
            for option in std::iter::once(None).chain(PathEdge::ALL.map(Some)) {
                let number = option.map_or(0.0, PathEdge::number);
                ui.selectable_value(&mut file.extra.y, number, name(option));
            }
        });
    ui.end_row();
}

/// What the shade of a toon surface is drawn with.
fn shade_pattern(ui: &mut Ui, file: &mut MaterialFile) {
    name(ui, "Shade drawn with")
        .on_hover_text("Dots and lines grow as it gets darker, and take the place of the steps");
    let current = ShadePattern::from_number(file.extra.y).unwrap_or_default();
    let name = |pattern: ShadePattern| match pattern {
        ShadePattern::Plain => "Plain color".into(),
        other => readable(&format!("{other:?}")),
    };
    widgets::combo("shade pattern")
        .selected_text(name(current))
        .show_ui(ui, |ui| {
            for option in ShadePattern::ALL {
                ui.selectable_value(&mut file.extra.y, option.number(), name(option));
            }
        });
    ui.end_row();
}

/// More settings that only some surfaces have.
fn extras(ui: &mut Ui, file: &mut MaterialFile) {
    let extra = MaterialFile::extra_names(file.surface);
    for (index, (name, high)) in extra.into_iter().enumerate() {
        // Without an edge there is nothing to be wide.
        let no_edge = file.surface == Surface::Ground && index == 2 && file.extra.y == 0.0;
        let no_pattern = file.surface == Surface::Toon && index == 2 && file.extra.y == 0.0;
        if name.is_empty() || no_edge || no_pattern {
            continue;
        }
        self::name(ui, name);
        ui.add(slider(&mut file.extra[index], 0.0..=high).max_decimals(2));
        ui.end_row();
    }
}

/// The images on the surface, and what they are for.
fn maps(ui: &mut Ui, file: &mut MaterialFile, images: &[String]) {
    let before = (
        file.normal_texture.is_some(),
        file.surface_texture.is_some(),
        file.emissive_texture.is_some(),
        file.height_texture.is_some(),
    );
    for (name, help, texture) in [
    (
        "Texture",
        "The color, multiplied with the one above",
        &mut file.texture,
    ),
    (
        "Normal map",
        "Small bumps that catch the light, saved as directions, with green pointing up (OpenGL)",
        &mut file.normal_texture,
    ),
    (
        "Surface map",
        "Three in one: ambient occlusion in red, roughness in green, metallic in blue",
        &mut file.surface_texture,
    ),
    (
        "Height map",
        "White is high. Gives depth close up (parallax), and it makes the bumps too when there is no normal map",
        &mut file.height_texture,
    ),
    (
        "Emission map",
        "Where it shines, multiplied with the emission color",
        &mut file.emissive_texture,
    ),
] {
    // A shader file has its own images in that place.
    let used = match name {
        "Surface map" => file.surface == Surface::Lit,
        "Height map" => file.surface == Surface::Lit && file.shader.is_none(),
        _ => true,
    };
    if !used {
        continue;
    }
    self::name(ui, name).on_hover_text(help);
    texture_field(ui, name, images, texture);
    ui.end_row();
}
    let images = [
        &file.texture,
        &file.normal_texture,
        &file.surface_texture,
        &file.height_texture,
        &file.emissive_texture,
    ];
    if images.into_iter().any(Option::is_some) {
        name(ui, "Repeat")
            .on_hover_text("How often the images are repeated across and down the object (tiling)");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let room = (ui.available_width() - 4.0) * 0.5;
            for part in [&mut file.repeat.x, &mut file.repeat.y] {
                let field = DragValue::new(part).speed(0.05).max_decimals(2);
                let size = egui::vec2(room.min(84.0), ui.spacing().interact_size.y);
                ui.add_sized(size, field.suffix("×"));
            }
        });
        ui.end_row();
    }
    if file.surface == Surface::Lit && file.height_texture.is_some() && file.shader.is_none() {
        name(ui, "Height depth").on_hover_text("How far black lies below the surface, in meters");
        ui.add(slider(&mut file.extra.y, 0.0..=0.3).max_decimals(3));
        ui.end_row();
    } else if file.surface == Surface::Lit && file.shader.is_none() {
        name(ui, "Translucency")
            .on_hover_text("How much light comes through from behind, as with curtains and leaves");
        ui.add(slider(&mut file.extra.y, 0.0..=1.0).max_decimals(2));
        ui.end_row();
    }
    // Something that was just added should be visible.
    if file.surface == Surface::Lit
        && file.height_texture.is_some()
        && !before.3
        && !(0.001..=0.3).contains(&file.extra.y)
    {
        file.extra.y = 0.04;
    }
    if file.surface == Surface::Lit
        && file.normal_texture.is_some()
        && !before.0
        && file.params.z == 0.0
    {
        file.params.z = 1.0;
    }
    if file.surface_texture.is_some() && !before.1 && file.params.w == 0.0 {
        file.params.w = 1.0;
    }
    if file.emissive_texture.is_some() && !before.2 && file.emissive == Vec3::ZERO {
        file.emissive = Vec3::ONE;
    }
}

/// Whether light goes through, and whether light changes it at all.
fn transparency(ui: &mut Ui, file: &mut MaterialFile) {
    name(ui, "Transparency").on_hover_text("What the alpha of the color and the texture does");
    ui.horizontal(|ui| {
        for (option, name, help) in [
            (
                Transparency::None,
                "Opaque",
                "Not see-through: ignores alpha",
            ),
            (
                Transparency::Cutout(0.5),
                "Cutout",
                "Holes where alpha is low, for leaves and fences",
            ),
            (
                Transparency::Blend,
                "Blend",
                "See-through like glass, as much as alpha says",
            ),
        ] {
            let kind = std::mem::discriminant::<Transparency>;
            let chosen = kind(&file.transparency) == kind(&option);
            let button = ui.selectable_label(chosen, name).on_hover_text(help);
            if button.clicked() && !chosen {
                file.transparency = option;
            }
        }
    });
    ui.end_row();
    if let Transparency::Cutout(limit) = &mut file.transparency {
        name(ui, "Alpha cutoff").on_hover_text("Where alpha is lower than this, there is a hole");
        number(ui, DragValue::new(limit).range(0.0..=1.0).speed(0.01));
        ui.end_row();
    }
    if file.surface == Surface::Lit {
        name(ui, "Unlit").on_hover_text("Ignores light and shadow, and always shows its own color");
        widgets::check(ui, &mut file.unlit);
        ui.end_row();
    }
}

/// Light along fine strands.
fn strands(ui: &mut Ui, file: &mut MaterialFile) {
    if file.surface == Surface::Lit && !file.unlit {
        name(ui, "Anisotropy").on_hover_text(
            "Light that shines along fine strands, as on hair, silk and brushed metal. The strands \
             go down the texture",
        );
        ui.add(slider(&mut file.anisotropy, 0.0..=1.0).max_decimals(2));
        ui.end_row();
    }
}

/// Hairs that stand out from the surface.
fn fur(ui: &mut Ui, file: &mut MaterialFile, images: &[String]) {
    let possible = file.surface == Surface::Lit
        && file.transparency == Transparency::None
        && file.shader.is_none()
        && !file.unlit;
    if !possible {
        return;
    }
    name(ui, "Fur").on_hover_text(
        "Hairs that stand out from the surface, drawn in layers. For animals, hats and rugs: \
         it costs much more than a smooth surface",
    );
    let mut on = file.fur.is_there();
    if widgets::check(ui, &mut on).changed() {
        file.fur.length = if on { USUAL_HAIR } else { 0.0 };
    }
    ui.end_row();
    if !on {
        return;
    }
    let fur = &mut file.fur;
    name(ui, "Fur length").on_hover_text("How long the longest hairs are, in centimeters");
    let mut long = fur.length * 100.0;
    if ui
        .add(
            slider(&mut long, 0.1..=30.0)
                .logarithmic(true)
                .max_decimals(1)
                .suffix(" cm"),
        )
        .changed()
    {
        fur.length = long / 100.0;
    }
    ui.end_row();
    name(ui, "Length map").on_hover_text(
        "How long hairs are at each place: white is the full length, and black has none, such as \
         around eyes",
    );
    texture_field(ui, "Length map", images, &mut file.fur_texture);
    ui.end_row();
    name(ui, "Density").on_hover_text("How many hairs stand side by side along a centimeter");
    ui.add(
        slider(&mut fur.density, 0.5..=30.0)
            .logarithmic(true)
            .max_decimals(1),
    );
    ui.end_row();
    name(ui, "Strands").on_hover_text(
        "For hair on heads: how long the hairs are that lie along the surface instead of standing \
         up, in centimeters. They follow the texture downwards, so the mesh needs UVs in meters",
    );
    let mut strands = fur.strands * 100.0;
    let field = slider(&mut strands, 0.0..=60.0)
        .max_decimals(0)
        .suffix(" cm");
    if ui.add(field).changed() {
        fur.strands = strands / 100.0;
    }
    ui.end_row();
    name(ui, "Combed").on_hover_text(
        "Which way the hairs are combed, along X, Y and Z of the object. Larger numbers let them \
         lie flatter, and zeros let them stand up",
    );
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let room = (ui.available_width() - 8.0) / 3.0;
        for part in [&mut fur.lay.x, &mut fur.lay.y, &mut fur.lay.z] {
            let field = DragValue::new(part).range(-1.0..=1.0).speed(0.01);
            let size = egui::vec2(room.min(56.0), ui.spacing().interact_size.y);
            ui.add_sized(size, field.max_decimals(2));
        }
    });
    ui.end_row();
    for (label, help, value) in [
        (
            "Hair thickness",
            "At the roots. Hairs get thinner towards their tips",
            &mut fur.thickness,
        ),
        (
            "Curls",
            "From straight to curly like a sheep",
            &mut fur.curl,
        ),
        ("Tufts", "How much hairs lean together", &mut fur.tufts),
        ("Hair wind", "How much wind moves them", &mut fur.wind),
        (
            "Hair shade",
            "How dark it is between the hairs",
            &mut fur.shade,
        ),
        ("Hair shine", "How much light they mirror", &mut fur.shine),
        (
            "Tip color",
            "How much of the color below shows at the tips",
            &mut fur.tips.w,
        ),
    ] {
        name(ui, label).on_hover_text(help);
        ui.add(slider(value, 0.0..=1.0).max_decimals(2));
        ui.end_row();
    }
    if fur.tips.w > 0.0 {
        name(ui, "Tips")
            .on_hover_text("What the color is multiplied with at the tips of the hairs");
        let mut color = fur.tips.truncate().to_array();
        if ui.color_edit_button_rgb(&mut color).changed() {
            fur.tips = Vec3::from(color).extend(fur.tips.w);
        }
        ui.end_row();
    }
}

/// The line around the object.
fn outline(ui: &mut Ui, file: &mut MaterialFile) {
    let lined = matches!(
        file.surface,
        Surface::Lit | Surface::Toon | Surface::SnowIce
    );
    if lined && file.transparency == Transparency::None {
        name(ui, "Outline").on_hover_text(
        "A line around the object. Its width is in pixels of a picture that is 1080 high, and 0 draws none",
    );
        ui.add(slider(&mut file.outline.w, 0.0..=12.0).max_decimals(1));
        ui.end_row();
    }
    if lined && file.transparency == Transparency::None && file.outline.w > 0.0 {
        name(ui, "Outline color");
        let mut color = file.outline.truncate().to_array();
        if ui.color_edit_button_rgb(&mut color).changed() {
            file.outline = Vec3::from(color).extend(file.outline.w);
        }
        ui.end_row();
    }
}

/// Which sides show, and in front of what.
fn sides(ui: &mut Ui, file: &mut MaterialFile) {
    if matches!(
        file.surface,
        Surface::Lit | Surface::SnowIce | Surface::Ground | Surface::Toon | Surface::Rock
    ) {
        name(ui, "Double-sided")
            .on_hover_text("Shows the back of its faces too, for leaves, flags and paper");
        widgets::check(ui, &mut file.double_sided);
        ui.end_row();
        name(ui, "Always in front").on_hover_text(
            "Shows it even where something else is in front of it, such as a marker behind a wall",
        );
        widgets::check(ui, &mut file.on_top);
        ui.end_row();
    }
}
