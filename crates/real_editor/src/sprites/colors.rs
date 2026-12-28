//! The palettes for pixel art: those that every project has, and its own in the
//! folder `palettes`.

use std::collections::BTreeSet;
use std::path::Path;

use egui::{vec2, Color32, CornerRadius, Rect, RichText, Sense, Ui};
use real_sprites::{
    palette_text, read_palette, ready_made, Color, Palette, PixelArt, PALETTES, PALETTE_END, READY,
};

use crate::choosing::What;
use crate::icons;
use crate::theme::*;
use crate::widgets;
use crate::workspace::{file_label, safe_name, Chosen, Workspace};

/// So many colors are shown of a palette in a list.
const IN_A_LIST: usize = 16;

/// What was chosen in the list of palettes and needs the whole editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Wish {
    /// Colors from a file or a picture.
    Import,
    /// The colors that the pictures have now.
    Keep,
}

pub(super) type Palettes = [(String, Vec<Color>)];

impl Workspace {
    /// Reads the palettes of the project again.
    pub(super) fn look_at_palettes(&mut self) {
        let folder = std::fs::read_dir(self.project.path(PALETTES));
        let files = folder.into_iter().flatten().flatten();
        let mut palettes: Vec<(String, Vec<Color>)> = files
            .filter(|file| file.path().is_file())
            .filter_map(|file| {
                let name = format!("{PALETTES}{}", file.file_name().to_string_lossy());
                let colors = read_palette(&std::fs::read(file.path()).ok()?).ok()?;
                Some((name, colors))
            })
            .collect();
        palettes.sort();
        self.sprites.palettes = palettes;
    }

    /// Writes colors as a palette of the project. Returns its file: the one
    /// that has just these already, or a new one.
    pub fn new_palette(&mut self, name: &str, colors: &[Color]) -> Result<String, String> {
        let known = self.sprites.palettes.iter();
        let same = |(file, own): &&(String, Vec<Color>)| {
            own == colors && file_label(file) == safe_name(name, "palette")
        };
        if let Some((file, _)) = known.clone().find(same) {
            return Ok(file.clone());
        }
        let folder = PALETTES.trim_end_matches('/');
        let file = self.free_name(folder, &safe_name(name, "palette"), PALETTE_END);
        self.project.write(&file, palette_text(colors))?;
        self.look_at_palettes();
        Ok(file)
    }

    /// Makes a palette of a file from anywhere: a list of colors, or a picture.
    pub fn import_palette(&mut self, path: &Path) -> Result<String, String> {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let bytes = std::fs::read(path).map_err(|error| format!("{name}: {error}"))?;
        let colors = read_palette(&bytes).map_err(|error| format!("{name}: {error}"))?;
        self.new_palette(&file_label(&name), &colors)
    }

    /// Does what was chosen in the list, for the recipe in the window.
    pub(super) fn follow_palette(&mut self, wish: Wish) {
        let Some(open) = &self.sprites.open else {
            return;
        };
        let made = match wish {
            Wish::Import => {
                let ends = ["hex", "txt", "gpl", "pal", "png", "jpg", "jpeg"];
                let window = rfd::AsyncFileDialog::new()
                    .set_title("Colors from a palette or a picture")
                    .add_filter("Palettes and pictures", &ends);
                self.choosing.ask(Chosen::Palette, What::File, window);
                return;
            }
            Wish::Keep => {
                let name = file_label(&open.file);
                let shown = open.shown.as_ref();
                let look = shown.and_then(|shown| shown.pictures.pixel_art.as_ref());
                let pixels = look.into_iter().flat_map(|look| look.colors.pixels());
                let colors: BTreeSet<Color> = pixels
                    .filter(|pixel| pixel.0[3] > 0)
                    .map(|pixel| [pixel.0[0], pixel.0[1], pixel.0[2]])
                    .collect();
                let mut colors: Vec<Color> = colors.into_iter().collect();
                // From dark to bright, as people sort them.
                colors.sort_by_key(|[red, green, blue]| {
                    *red as u32 * 3 + *green as u32 * 6 + *blue as u32
                });
                match colors.is_empty() {
                    true => Err("There are no pictures yet to take the colors from.".into()),
                    false => self.new_palette(&name, &colors),
                }
            }
        };
        self.use_palette(made);
    }

    /// Gives the recipe in the window a palette that was just made.
    pub(crate) fn use_palette(&mut self, made: Result<String, String>) {
        if let Some(open) = &mut self.sprites.open {
            match made {
                Ok(file) => open.recipe.pixel_art.palette = Palette::File(file),
                Err(problem) => open.news = Some(Err(problem)),
            }
        }
    }
}

fn paint(color: Color) -> Color32 {
    Color32::from_rgb(color[0], color[1], color[2])
}

/// The colors of a palette beside each other in one strip.
fn strip(ui: &Ui, place: Rect, colors: &[Color]) {
    let width = place.width() / colors.len().max(1) as f32;
    for (index, color) in colors.iter().enumerate() {
        let left = place.left() + width * index as f32;
        let part = Rect::from_x_y_ranges(left..=left + width + 0.5, place.y_range());
        let part = part.intersect(place);
        ui.painter()
            .rect_filled(part, CornerRadius::ZERO, paint(*color));
    }
}

/// A palette in the list: its colors and its name.
fn line(ui: &mut Ui, on: bool, name: &str, colors: &[Color]) -> egui::Response {
    let size = vec2(ui.available_width().max(236.0), 26.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let fill = match (on, response.hovered() || response.has_focus()) {
        (true, _) => CHOSEN,
        (_, true) => CARD_HOVER,
        _ => Color32::TRANSPARENT,
    };
    ui.painter().rect_filled(rect, 4.0, fill);
    let swatch = Rect::from_min_size(rect.min + vec2(6.0, 7.0), vec2(96.0, 12.0));
    let step = colors.len().div_ceil(IN_A_LIST).max(1);
    let some: Vec<Color> = colors.iter().step_by(step).copied().collect();
    strip(ui, swatch, &some);
    let words = widgets::line(ui, name, font(BODY), rect.right() - swatch.right() - 14.0);
    let at = swatch.right() + 10.0;
    let top = rect.center().y - words.size().y * 0.5;
    ui.painter().galley(egui::pos2(at, top), words, TEXT);
    response.on_hover_text(match colors.len() {
        1 => "1 color".to_string(),
        count => format!("{count} colors"),
    })
}

/// The list to choose a palette from.
pub(super) fn choose(
    ui: &mut Ui,
    art: &mut PixelArt,
    own: &Palettes,
    can_keep: bool,
    spots: &mut Vec<(String, Rect)>,
) -> Option<Wish> {
    let mut wish = None;
    let shown = match &art.palette {
        Palette::Automatic => "Automatic".to_string(),
        Palette::Ready(name) => name.clone(),
        Palette::File(file) => file_label(file),
    };
    let list = widgets::combo("palette of the sprite").width(ui.available_width());
    let list = list.height(420.0).selected_text(shown).truncate();
    list.show_ui(ui, |ui| {
        ui.set_min_width(236.0);
        ui.spacing_mut().item_spacing.y = 1.0;
        let automatic = ui.selectable_label(
            art.palette == Palette::Automatic,
            "Automatic: the best colors for it",
        );
        if automatic.clicked() {
            art.palette = Palette::Automatic;
        }
        let head = |ui: &mut Ui, text: &str| {
            ui.add_space(5.0);
            ui.label(RichText::new(text).size(11.5).color(WEAK));
        };
        if !own.is_empty() {
            head(ui, "Of this project");
            for (file, colors) in own {
                let this = Palette::File(file.clone());
                let on = art.palette == this;
                if line(ui, on, &file_label(file), colors).clicked() {
                    art.palette = this;
                    ui.close();
                }
            }
        }
        head(ui, "Ready-made");
        for (name, _) in READY {
            let this = Palette::Ready((*name).into());
            let colors = ready_made(name).unwrap_or_default();
            let entry = line(ui, art.palette == this, name, &colors);
            spots.push((format!("palette {name}"), entry.rect));
            if entry.clicked() {
                art.palette = this;
                ui.close();
            }
        }
        ui.separator();
        if widgets::entry(ui, icons::FOLDER_OPEN, AMBER, "From a file or picture…") {
            wish = Some(Wish::Import);
        }
        let keep = widgets::entry_with(
            ui,
            icons::BOOKMARK_SIMPLE,
            GOOD,
            "Keep these colors as a palette",
            "",
            can_keep,
        );
        let hint = "Other sprites can use the same ones then, so that all of them fit together";
        if keep.on_hover_text(hint).clicked() {
            wish = Some(Wish::Keep);
        }
    });
    wish
}

/// All colors of the chosen palette, each as a square.
pub(super) fn swatches(ui: &mut Ui, art: &PixelArt, own: &Palettes) {
    let colors = match &art.palette {
        Palette::Automatic => return,
        Palette::Ready(name) => ready_made(name).unwrap_or_default(),
        Palette::File(file) => {
            let known = own.iter().find(|(known, _)| known == file);
            known.map(|(_, colors)| colors.clone()).unwrap_or_default()
        }
    };
    if colors.is_empty() {
        return;
    }
    let width = ui.available_width() - 2.0;
    let across = ((width / 16.0) as usize).clamp(1, 32).min(colors.len());
    let side = (width / across as f32).min(20.0);
    let rows = colors.len().div_ceil(across);
    let size = vec2(side * across as f32, side * rows as f32);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let mut under = None;
    for (index, color) in colors.iter().enumerate() {
        let at = vec2((index % across) as f32, (index / across) as f32) * side;
        let square = Rect::from_min_size(rect.min + at, vec2(side, side));
        ui.painter()
            .rect_filled(square.shrink(0.5), 2.0, paint(*color));
        if response
            .hover_pos()
            .is_some_and(|pointer| square.contains(pointer))
        {
            under = Some(*color);
        }
    }
    if let Some([red, green, blue]) = under {
        response.on_hover_text(format!("#{red:02x}{green:02x}{blue:02x}"));
    }
}
