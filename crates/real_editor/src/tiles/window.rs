//! The window that says what the tiles of an image do.

use egui::{pos2, vec2, Color32, CursorIcon, Rect, RichText, Sense, Stroke, StrokeKind, Ui};
use real_runtime::AssetKind;
use real_tiles::{check_name, Joins, Solid, TileInfo, Tileset};

use crate::icons;
use crate::theme::*;
use crate::widgets::{self, Tool as Button};
use crate::workspace::{file_label, Workspace};

const LARGEST: egui::Vec2 = vec2(1080.0, 720.0);
/// What stays free around the window.
const AROUND: egui::Vec2 = vec2(64.0, 72.0);
/// The settings beside the image.
const SIDE: f32 = 316.0;
/// Below this width, they are under it.
const NARROW: f32 = 700.0;

pub struct SetWindow {
    /// The file of the tileset.
    name: String,
    /// The chosen cell of the image.
    cell: (u32, u32),
    typed: String,
    problem: Option<String>,
}

impl SetWindow {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            cell: (0, 0),
            typed: String::new(),
            problem: None,
        }
    }

    /// Says whether the window stays open.
    pub fn show(&mut self, ui: &mut Ui, workspace: &mut Workspace) -> bool {
        let Some(set) = workspace.document.levels.sets.get(&self.name).cloned() else {
            return false;
        };
        let room = ui.ctx().content_rect().size() - AROUND;
        let size = room.min(LARGEST).max(vec2(280.0, 240.0));
        ui.set_width(size.x);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let mut open = true;
        let mut new = (*set).clone();
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            ui.set_clip_rect(rect.expand(4.0));
            ui.horizontal(|ui| {
                let title = format!("Tiles of {}", file_label(&self.name));
                widgets::title(ui, icons::GRID_NINE, APRICOT, &title);
                let right = egui::Layout::right_to_left(egui::Align::Center);
                ui.with_layout(right, |ui| {
                    let close = Button::new(icons::X, "Close").color(WEAK).show(ui);
                    workspace.spots.push(("close tileset".into(), close.rect));
                    open &= !close.clicked();
                });
            });
            let rest = ui.available_rect_before_wrap();
            let (image, side) = match rest.width() >= NARROW {
                true => {
                    let (image, side) = rest.split_left_right_at_x(rest.right() - SIDE);
                    (image.with_max_x(image.right() - 14.0), side)
                }
                false => {
                    let (image, side) = rest.split_top_bottom_at_fraction(0.42);
                    (image.with_max_y(image.bottom() - 10.0), side)
                }
            };
            ui.scope_builder(egui::UiBuilder::new().max_rect(image), |ui| {
                self.image(ui, workspace, &set);
            });
            ui.scope_builder(egui::UiBuilder::new().max_rect(side), |ui| {
                let area = egui::ScrollArea::vertical().id_salt("tile settings");
                area.auto_shrink(false).show(ui, |ui| {
                    wells(ui);
                    self.image_settings(ui, workspace, &mut new);
                    ui.add_space(12.0);
                    self.tile_settings(ui, workspace, &mut new);
                });
            });
        });
        if new != *set {
            let edited = workspace.edit_set(&self.name, |set| *set = new);
            self.problem = edited.err();
        }
        open
    }

    /// The whole image, with a grid and what already has a name.
    fn image(&mut self, ui: &mut Ui, workspace: &mut Workspace, set: &Tileset) {
        let room = ui.available_rect_before_wrap();
        ui.painter().rect_filled(room, CORNER, INPUT);
        if workspace.pictures_of(ui.ctx(), &self.name).is_none() {
            widgets::nothing(ui, icons::IMAGE, "Choose an image of the project");
            return;
        }
        let Some(pictures) = workspace.tiles.pictures.take() else {
            return;
        };
        let inside = egui::UiBuilder::new().max_rect(room.shrink(8.0));
        ui.scope_builder(inside, |ui| {
            let (wide, high) = (pictures.size.0 as f32, pictures.size.1 as f32);
            let room = ui.available_size();
            // As large as fits, but every tile stays large enough to click.
            let fits = ((room.x - 8.0) / wide).min(room.y / high);
            let part = fits.max(26.0 / set.tile.0.min(set.tile.1).max(1) as f32);
            let area = egui::ScrollArea::both().id_salt("tileset image");
            area.auto_shrink(false).show(ui, |ui| {
                let size = vec2(wide, high) * part;
                let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                let painter = ui.painter();
                painter.rect_filled(rect, 0.0, mix(INPUT, LINE, 0.55));
                painter.image(pictures.texture.id(), rect, whole, Color32::WHITE);
                let place = |at: (u32, u32), cells: (u32, u32)| {
                    let low = set.pixel(at);
                    let high = set.pixel((at.0 + cells.0 - 1, at.1 + cells.1 - 1));
                    let high = (high.0 + set.tile.0, high.1 + set.tile.1);
                    let at = |(x, y): (u32, u32)| rect.min + vec2(x as f32, y as f32) * part;
                    Rect::from_min_max(at(low), at(high))
                };
                let thin = Stroke::new(1.0, Color32::from_white_alpha(46));
                if pictures.grid.0 * pictures.grid.1 <= 10_000 {
                    for row in 0..pictures.grid.1 {
                        for column in 0..pictures.grid.0 {
                            let cell = place((column, row), (1, 1));
                            painter.rect_stroke(cell, 0.0, thin, StrokeKind::Middle);
                        }
                    }
                }
                let chosen = set.tile_at(self.cell);
                for (index, tile) in set.tiles.iter().enumerate() {
                    let area = place(tile.at, tile.cells());
                    let is_chosen = chosen == Some(index);
                    let line = match is_chosen {
                        true => Stroke::new(3.0, ACCENT),
                        false => Stroke::new(1.5, APRICOT),
                    };
                    painter.rect_stroke(area, 0.0, line, StrokeKind::Inside);
                    workspace.spots.push((format!("cell {}", tile.name), area));
                }
                if chosen.is_none() {
                    let line = Stroke::new(3.0, ACCENT);
                    let cell = place(self.cell, (1, 1));
                    painter.rect_stroke(cell, 0.0, line, StrokeKind::Inside);
                }
                let under = response.hover_pos().and_then(|at| {
                    let cells = (0..pictures.grid.1)
                        .flat_map(|row| (0..pictures.grid.0).map(move |column| (column, row)));
                    cells
                        .into_iter()
                        .find(|cell| place(*cell, (1, 1)).contains(at))
                });
                if let (true, Some(cell)) = (response.clicked(), under) {
                    self.cell = set.tile_at(cell).map_or(cell, |index| set.tiles[index].at);
                    self.typed.clear();
                    self.problem = None;
                }
                let words = under.map(|cell| match set.tile_at(cell) {
                    Some(index) => set.tiles[index].name.clone(),
                    None => format!("Column {}, row {}", cell.0, cell.1),
                });
                let response = response.on_hover_cursor(CursorIcon::PointingHand);
                if let Some(words) = words {
                    response.on_hover_text_at_pointer(words);
                }
            });
        });
        workspace.tiles.pictures = Some(pictures);
    }

    fn image_settings(&mut self, ui: &mut Ui, workspace: &mut Workspace, set: &mut Tileset) {
        heading(ui, "Image");
        let images = workspace.assets.iter();
        let images = images.filter(|(kind, _)| *kind == AssetKind::Image);
        let images: Vec<String> = images.map(|(_, name)| name.clone()).collect();
        let grid = egui::Grid::new("image of tiles").num_columns(2);
        grid.spacing(vec2(12.0, 8.0)).show(ui, |ui| {
            label(ui, "File", "The image with all tiles");
            let combo = widgets::combo("tileset image").width(180.0);
            let shown = match set.image.as_str() {
                "" => "None".to_string(),
                image => file_label(image),
            };
            combo.selected_text(shown).truncate().show_ui(ui, |ui| {
                for image in images {
                    let name = file_label(&image);
                    ui.selectable_value(&mut set.image, image, name);
                }
            });
            ui.end_row();
            label(ui, "Tile", "How many pixels a tile is wide and high");
            ui.horizontal(|ui| {
                let field = |value| egui::DragValue::new(value).range(1..=512).suffix(" px");
                ui.add(field(&mut set.tile.0));
                ui.label("×");
                ui.add(field(&mut set.tile.1));
            });
            ui.end_row();
            label(ui, "Rim", "Pixels around all tiles");
            ui.add(
                egui::DragValue::new(&mut set.margin)
                    .range(0..=256)
                    .suffix(" px"),
            );
            ui.end_row();
            label(ui, "Gap", "Pixels between two tiles");
            ui.add(
                egui::DragValue::new(&mut set.gap)
                    .range(0..=256)
                    .suffix(" px"),
            );
            ui.end_row();
        });
    }

    fn tile_settings(&mut self, ui: &mut Ui, workspace: &mut Workspace, set: &mut Tileset) {
        heading(ui, "Chosen tile");
        let Some(index) = set.tile_at(self.cell) else {
            let words = "This one is only a picture so far. With a name it can be solid, move, \
                         or join its neighbors, and scripts can find it.";
            ui.label(RichText::new(words).color(WEAK));
            ui.add_space(8.0);
            let button = widgets::primary(ui, icons::PLUS, "Give it a name", true);
            workspace.spots.push(("name tile".into(), button.rect));
            if button.clicked() {
                let free = |name: &String| set.info(name).is_none();
                let mut names = (1..).map(|number| format!("tile {number}"));
                let name = names.find(free).unwrap_or_default();
                set.tiles.push(TileInfo::new(name, self.cell));
            }
            return;
        };
        let names: Vec<String> = set.tiles.iter().map(|tile| tile.name.clone()).collect();
        let tile = &mut set.tiles[index];
        let mut renamed = None;
        let grid = egui::Grid::new("one tile").num_columns(2);
        grid.spacing(vec2(12.0, 8.0)).show(ui, |ui| {
            label(ui, "Name", "What scripts and maps call it");
            if self.typed.is_empty() {
                self.typed = tile.name.clone();
            }
            let field = egui::TextEdit::singleline(&mut self.typed).desired_width(170.0);
            let field = ui.add(field.margin(egui::Margin::symmetric(8, 5)));
            workspace.spots.push(("tile name".into(), field.rect));
            if field.lost_focus() && self.typed.trim() != tile.name {
                let typed = self.typed.trim().to_string();
                let used = names.contains(&typed);
                match check_name(&typed) {
                    _ if used => {
                        self.problem = Some(format!("There already is a tile called {typed}"));
                    }
                    Err(problem) => self.problem = Some(problem),
                    Ok(()) => {
                        renamed = Some((tile.name.clone(), typed));
                        self.problem = None;
                    }
                }
            } else if !field.has_focus() && self.problem.is_none() {
                self.typed = tile.name.clone();
            }
            ui.end_row();
            solid_choice(ui, workspace, &mut tile.solid);
            joins_choice(ui, workspace, tile, &names);
            let hint = "How many pictures its movement has. They follow to the right.";
            label(ui, "Pictures", hint);
            let most = TileInfo::MOST_FRAMES;
            ui.add(
                egui::DragValue::new(&mut tile.frames)
                    .range(1..=most)
                    .speed(0.05),
            )
            .on_hover_text(hint);
            ui.end_row();
            if tile.frames > 1 {
                label(ui, "Speed", "Pictures per second");
                let speed = egui::DragValue::new(&mut tile.speed).suffix(" per s");
                ui.add(speed.range(0.0..=TileInfo::MOST_SPEED).speed(0.1));
                ui.end_row();
            }
            let hint = "How many looks it has, one below the other. Every place gets one of them.";
            label(ui, "Looks", hint);
            let most = TileInfo::MOST_VARIANTS;
            ui.add(
                egui::DragValue::new(&mut tile.variants)
                    .range(1..=most)
                    .speed(0.05),
            )
            .on_hover_text(hint);
            ui.end_row();
            let hint = "It holds up the light of 2D lights";
            label(ui, "Shadow", hint);
            let mut shadow = tile.casts_shadow();
            if widgets::check(ui, &mut shadow)
                .on_hover_text(hint)
                .changed()
            {
                // What solid tiles do anyway is not written down.
                tile.shadow = None;
                if tile.casts_shadow() != shadow {
                    tile.shadow = Some(shadow);
                }
            }
            ui.end_row();
            let hint = "It is always bright, whatever the 2D lights do";
            label(ui, "Glows", hint);
            widgets::check(ui, &mut tile.glows).on_hover_text(hint);
            ui.end_row();
        });
        if let Some(problem) = &self.problem {
            ui.add_space(6.0);
            ui.label(RichText::new(problem).color(ERROR));
        }
        ui.add_space(10.0);
        let hint = "The picture stays in the image, but it is no tile with a name any more";
        let button = Button::new(icons::TRASH, hint).text("Take the name away");
        let button = button.color(ERROR).raised().show(ui);
        workspace.spots.push(("forget tile".into(), button.rect));
        if button.clicked() {
            set.tiles.remove(index);
            self.typed.clear();
            self.problem = None;
        } else if let Some((from, to)) = renamed {
            match workspace.rename_tile(&self.name, &from, &to) {
                // The rest of this frame goes on with the new names.
                Ok(()) => {
                    if let Some(new) = workspace.document.levels.sets.get(&self.name) {
                        *set = (**new).clone();
                    }
                }
                Err(problem) => self.problem = Some(problem),
            }
        }
    }
}

fn heading(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(medium(HEADING)));
    ui.add_space(6.0);
}

fn label(ui: &mut Ui, text: &str, hint: &str) {
    ui.label(RichText::new(text).color(WEAK))
        .on_hover_text(hint);
}

fn solid_choice(ui: &mut Ui, workspace: &mut Workspace, solid: &mut Solid) {
    label(ui, "Solid", "What it is to figures and things");
    let choices = [
        ("Only a picture", Solid::No),
        ("Solid", Solid::Full),
        ("Jump up through it", Solid::OneWay),
        ("Slope up to the right", Solid::Slope(0.0, 1.0)),
        ("Slope up to the left", Solid::Slope(1.0, 0.0)),
    ];
    let shown = match *solid {
        Solid::No => choices[0].0,
        Solid::Full => choices[1].0,
        Solid::OneWay => choices[2].0,
        Solid::Slope(left, right) if left <= right => choices[3].0,
        Solid::Slope(..) => choices[4].0,
    };
    let combo = widgets::combo("solid tile")
        .width(180.0)
        .selected_text(shown);
    let combo = combo.show_ui(ui, |ui| {
        for (name, choice) in choices {
            if ui.selectable_label(name == shown, name).clicked() && name != shown {
                *solid = choice;
            }
        }
    });
    workspace
        .spots
        .push(("tile solid".into(), combo.response.rect));
    ui.end_row();
    if let Solid::Slope(left, right) = solid {
        let hint = "How high its left and right side are, from 0 to 1";
        label(ui, "Heights", hint);
        ui.horizontal(|ui| {
            for side in [left, right] {
                ui.add(egui::DragValue::new(side).range(0.0..=1.0).speed(0.01))
                    .on_hover_text(hint);
            }
        });
        ui.end_row();
    }
}

fn joins_choice(ui: &mut Ui, workspace: &mut Workspace, tile: &mut TileInfo, names: &[String]) {
    let hint = "How it chooses its shape by the same ones around it. Its first cell is the left \
                upper one of all that belong to it.";
    label(ui, "Edges", hint);
    let choices = [
        (Joins::No, "Always the same", "One cell"),
        (
            Joins::Quarters,
            "By itself, from 5 cells",
            "In a row: one alone, one with its sides, one with top and bottom, one with inner \
             corners, one without edges",
        ),
        (
            Joins::Sides,
            "By itself, from 4 × 4 cells",
            "One for every mix of the four sides: top 1, right 2, bottom 4, left 8",
        ),
        (
            Joins::Blob,
            "By itself, from 8 × 6 cells",
            "All 47 shapes with sides and corners",
        ),
    ];
    let shown = choices.iter().find(|(joins, ..)| *joins == tile.joins);
    let combo = widgets::combo("tile edges").width(180.0);
    let combo = combo.selected_text(shown.map_or("", |choice| choice.1));
    let combo = combo.show_ui(ui, |ui| {
        for (joins, name, hint) in choices {
            ui.selectable_value(&mut tile.joins, joins, name)
                .on_hover_text(hint);
        }
    });
    let combo = combo.response.on_hover_text(hint);
    workspace.spots.push(("tile joins".into(), combo.rect));
    ui.end_row();
    if tile.joins == Joins::No {
        return;
    }
    let hint = "Other tiles that count as the same, so that no edge is between them";
    label(ui, "Goes with", hint);
    let text = match tile.joins_with.len() {
        0 => "Only itself".to_string(),
        1 => tile.joins_with[0].clone(),
        count => format!("{count} others"),
    };
    let combo = widgets::combo("goes with").width(180.0).selected_text(text);
    let combo = combo.close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    let combo = combo.show_ui(ui, |ui| {
        for name in names.iter().filter(|name| **name != tile.name) {
            let mut on = tile.joins_with.contains(name);
            if ui.checkbox(&mut on, name).changed() {
                match on {
                    true => tile.joins_with.push(name.clone()),
                    false => tile.joins_with.retain(|other| other != name),
                }
            }
        }
    });
    combo.response.on_hover_text(hint);
    ui.end_row();
}
