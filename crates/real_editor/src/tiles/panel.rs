//! The panel over the scene view to paint tiles with.

use std::sync::Arc;

use egui::{
    pos2, vec2, Align2, Color32, CursorIcon, Rect, RichText, Sense, Stroke, StrokeKind, Ui,
};
use real_tiles::{Layer, TileMap, Tileset};

use super::{about, add_tile, Way, STEP, WIDEST};
use crate::document::Id;
use crate::gizmo::Tool;
use crate::icons;
use crate::theme::*;
use crate::widgets::{self, Tool as Button};
use crate::workspace::{file_label, Action, Tab, Workspace};

/// How wide the inside of the panel is.
const WIDE: f32 = 254.0;
/// In a low view, where everything above the tiles has to be two rows.
const LOW: f32 = 318.0;
/// In a narrow view.
const SLIM: f32 = 186.0;
const ROOMY: f32 = 560.0;
/// Lower views have no list of layers, only the chosen one.
const TALL: f32 = 430.0;
const TILE: f32 = 44.0;
const SIZE: &str = "How many tiles the pencil and the eraser are wide ([ and ])";
const GAP: f32 = 4.0;

/// The icon of a tool, what it does, and its color.
fn words(way: Way) -> (&'static str, &'static str, Color32) {
    match way {
        Way::Pencil => (
            icons::PENCIL_SIMPLE,
            "Pencil: paint with the chosen tile (1)",
            GREEN,
        ),
        Way::Rectangle => (
            icons::RECTANGLE,
            "Rectangle: drag from one corner to the other (2)",
            CYAN,
        ),
        Way::Fill => (
            icons::PAINT_BUCKET,
            "Fill: change all the same tiles that hang together, or fill a closed room (3)",
            BLUE,
        ),
        Way::Eraser => (icons::ERASER, "Eraser: take tiles away (4)", PINK),
        Way::Pick => (
            icons::EYEDROPPER,
            "Pick: choose the tile and the layer that are under the mouse (5). Holding Alt does the same",
            YELLOW,
        ),
    }
}

/// What the layer list wants done after it was drawn.
enum Change {
    Choose(String),
    Add(bool),
    Remove(usize),
    /// The whole layer without its tiles.
    Set(usize, Layer),
}

impl Workspace {
    /// The panel below the toolbar while tiles are painted.
    pub fn tile_panel(&mut self, ui: &mut Ui, view: Rect, below: f32) {
        let place = Rect::from_min_max(
            pos2(view.left() + 8.0, below + 6.0),
            view.max - vec2(8.0, 8.0),
        );
        let inside = egui::UiBuilder::new()
            .max_rect(place)
            .layout(egui::Layout::top_down(egui::Align::Min));
        let painted = self.painted_tilemap();
        ui.scope_builder(inside, |ui| {
            ui.set_clip_rect(view);
            widgets::floating(ui, "tiles", |ui| {
                ui.vertical(|ui| match painted {
                    None => self.no_tilemap(ui),
                    Some((id, name)) => {
                        let wide = match (view.width() >= ROOMY, view.height() >= TALL) {
                            (false, _) => SLIM,
                            (_, true) => WIDE,
                            (_, false) => LOW,
                        };
                        ui.set_width(wide);
                        ui.spacing_mut().item_spacing = vec2(2.0, 4.0);
                        self.tile_tools(ui, wide, view.height() >= TALL);
                        let map = self.document.levels.maps.get(&name).cloned();
                        // One that has no file of its own yet gets it now.
                        match map {
                            Some(map) => self.tile_choices(ui, view, id, &name, &map),
                            None => self.no_map(ui, id),
                        }
                    }
                });
            });
        });
    }

    fn no_tilemap(&mut self, ui: &mut Ui) {
        egui::Frame::new().inner_margin(10.0).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label(RichText::new("There is no tilemap to paint on yet").font(medium(BODY)));
            let hint = "A level that you paint with tiles of grass, stone, water and more";
            let button = Button::new(icons::PLUS, hint).text("Create tilemap");
            let made = button.color(GOOD).raised().show(ui);
            self.spots.push(("create tilemap".into(), made.rect));
            if made.clicked() {
                self.run(Action::Create("Tilemap", None));
            }
        });
    }

    fn no_map(&mut self, ui: &mut Ui, id: Id) {
        egui::Frame::new().inner_margin(8.0).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label("This tilemap has no level yet");
            let hint = "Makes a file for its tiles in the folder levels";
            let button = Button::new(icons::PLUS, hint).text("New level");
            let made = button.color(GOOD).raised().show(ui);
            self.spots.push(("new level".into(), made.rect));
            if made.clicked() {
                self.own_tilemap(id);
            }
        });
    }

    fn tile_tools(&mut self, ui: &mut Ui, wide: f32, tall: bool) {
        ui.horizontal_wrapped(|ui| {
            for way in Way::ALL {
                let (icon, hint, color) = words(way);
                let button = Button::new(icon, hint).color(color);
                let button = button.on(self.tiles.way == way).show(ui);
                self.spots
                    .push((format!("tiles {}", way.name()), button.rect));
                if button.clicked() {
                    self.tiles.choose(way);
                }
            }
            if wide != SLIM {
                widgets::divider(ui, widgets::SMALLER);
            }
            let hint = "Mirror the tile (X)";
            let button = Button::new(icons::FLIP_HORIZONTAL, hint).show(ui);
            self.spots.push(("mirror tile".into(), button.rect));
            if button.clicked() {
                self.tiles.turn = self.tiles.turn.mirror();
            }
            let hint = "Turn the tile a quarter to the right (C)";
            let button = Button::new(icons::ARROW_CLOCKWISE, hint).show(ui);
            self.spots.push(("turn tile".into(), button.rect));
            if button.clicked() {
                self.tiles.turn = self.tiles.turn.right();
            }
            let hint = "Show what holds figures up";
            let button = Button::new(icons::BOUNDING_BOX, hint).on(self.tiles.solids);
            let button = button.show(ui);
            self.spots.push(("show solids".into(), button.rect));
            self.tiles.solids ^= button.clicked();
            if !tall {
                let is_wide = matches!(self.tiles.way, Way::Pencil | Way::Eraser);
                let size = egui::DragValue::new(&mut self.tiles.wide).range(1..=WIDEST);
                let size = ui.add_enabled(is_wide, size.speed(0.05).suffix(" wide"));
                size.on_hover_text(SIZE);
            }
        });
        if !tall {
            return;
        }
        let is_wide = matches!(self.tiles.way, Way::Pencil | Way::Eraser);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.add_enabled_ui(is_wide, |ui| {
                ui.label(RichText::new("Size").size(SMALL).color(WEAK))
                    .on_hover_text(SIZE);
                ui.add_space(6.0);
                ui.spacing_mut().slider_width = wide - 96.0;
                let slider = egui::Slider::new(&mut self.tiles.wide, 1..=WIDEST);
                ui.add(slider).on_hover_text(SIZE);
            });
        });
    }

    fn tile_choices(&mut self, ui: &mut Ui, view: Rect, id: Id, name: &str, map: &Arc<TileMap>) {
        let all = self.tilemaps();
        if all.len() > 1 {
            self.map_choice(ui, id, &all);
        }
        if view.height() >= TALL {
            line(ui);
            self.layer_list(ui, id, map);
            line(ui);
            self.set_choice(ui, id, name, map);
        } else if view.width() >= ROOMY {
            ui.horizontal(|ui| {
                self.layer_choice_of(ui, id, map, 92.0);
                widgets::divider(ui, widgets::SMALLER);
                self.set_choice(ui, id, name, map);
            });
        } else {
            ui.horizontal(|ui| self.layer_choice_of(ui, id, map, 88.0));
            self.set_choice(ui, id, name, map);
        }
        self.palette(ui, view, map);
    }

    fn map_choice(&mut self, ui: &mut Ui, id: Id, all: &[(Id, String)]) {
        let label = |id: Id| {
            self.document
                .get(id)
                .map_or("", |node| &node.name)
                .to_string()
        };
        let mut wanted = id;
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            let combo = widgets::combo("painted tilemap").width(ui.available_width() - 8.0);
            combo.selected_text(label(id)).show_ui(ui, |ui| {
                for (other, _) in all {
                    ui.selectable_value(&mut wanted, *other, label(*other));
                }
            });
        });
        if wanted != id {
            self.select(wanted, false);
        }
    }

    // -------------------------------------------------------------------- layers

    /// The chosen layer in one row: another one, its settings, a new one.
    fn layer_choice_of(&mut self, ui: &mut Ui, id: Id, map: &Arc<TileMap>, wide: f32) {
        let mut change = None;
        let chosen = self.tiles.layer_of(map);
        ui.add_space(6.0);
        let name = chosen.map_or("No layer", |index| &map.layers[index].name);
        let combo = widgets::combo("tile layer").width(wide).truncate();
        let combo = combo.selected_text(name).show_ui(ui, |ui| {
            for index in from_the_front(map) {
                let name = &map.layers[index].name;
                if ui.selectable_label(chosen == Some(index), name).clicked() {
                    change = Some(Change::Choose(name.clone()));
                }
            }
        });
        combo.response.on_hover_text("The layer to paint on");
        if let Some(index) = chosen {
            let wanted = self.settings_button(ui, map, index, false);
            change = wanted.or(change);
        }
        let wanted = self.add_button(ui);
        self.follow_change(id, wanted.or(change));
    }

    fn follow_change(&mut self, id: Id, change: Option<Change>) {
        match change {
            Some(Change::Choose(name)) => self.tiles.layer = name,
            Some(change) => self.change_layers(id, change),
            None => {}
        }
    }

    fn add_button(&mut self, ui: &mut Ui) -> Option<Change> {
        let mut change = None;
        let button = Button::new(icons::PLUS, "New layer").color(GOOD);
        let button = button.menu(ui, |ui| {
            if widgets::entry(ui, icons::STACK_PLUS, GREEN, "In front of everything") {
                change = Some(Change::Add(true));
            }
            if widgets::entry(ui, icons::STACK, BLUE, "Behind everything") {
                change = Some(Change::Add(false));
            }
        });
        self.spots.push(("add layer".into(), button.rect));
        change
    }

    fn settings_button(
        &mut self,
        ui: &mut Ui,
        map: &TileMap,
        index: usize,
        slim: bool,
    ) -> Option<Change> {
        let mut change = None;
        let hint = "Name, depth and what the layer does";
        let button = Button::new(icons::SLIDERS_HORIZONTAL, hint).color(WEAK);
        let button = if slim { button.slim() } else { button };
        let button = button.show(ui);
        let name = &map.layers[index].name;
        self.spots.push((format!("settings {name}"), button.rect));
        egui::Popup::menu(&button)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| change = layer_settings(ui, map, index));
        change
    }

    fn layer_list(&mut self, ui: &mut Ui, id: Id, map: &Arc<TileMap>) {
        let mut change = None;
        let chosen = self.tiles.layer_of(map);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.label(RichText::new("Layers").font(medium(SMALL)));
            let right = egui::Layout::right_to_left(egui::Align::Center);
            ui.with_layout(right, |ui| change = self.add_button(ui));
        });
        let area = egui::ScrollArea::vertical().id_salt("layers");
        area.max_height(27.0 * 5.5)
            .min_scrolled_height(27.0 * 5.5)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                for index in from_the_front(map) {
                    let is_chosen = chosen == Some(index);
                    if let Some(wanted) = self.layer_row(ui, map, index, is_chosen) {
                        change = Some(wanted);
                    }
                }
            });
        self.follow_change(id, change);
    }

    fn layer_row(
        &mut self,
        ui: &mut Ui,
        map: &TileMap,
        index: usize,
        chosen: bool,
    ) -> Option<Change> {
        let layer = &map.layers[index];
        let mut change = None;
        let size = vec2(ui.available_width(), 26.0);
        let (rect, row) = ui.allocate_exact_size(size, Sense::click());
        self.spots.push((format!("layer {}", layer.name), rect));
        let fill = match (chosen, row.hovered()) {
            (true, _) => SELECTED,
            (_, true) => CARD_HOVER,
            _ => Color32::TRANSPARENT,
        };
        ui.painter().rect_filled(rect, CORNER, fill);
        let inside = egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(2.0, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center));
        ui.scope_builder(inside, |ui| {
            let (icon, hint) = match layer.shown {
                true => (icons::EYE, "Hide this layer, also in the game"),
                false => (icons::EYE_SLASH, "Show this layer"),
            };
            let color = if layer.shown { TEXT } else { FAINT };
            let eye = Button::new(icon, hint).color(color).slim().show(ui);
            self.spots.push((format!("eye {}", layer.name), eye.rect));
            if eye.clicked() {
                let mut wanted = plain(layer);
                wanted.shown = !layer.shown;
                change = Some(Change::Set(index, wanted));
            }
            let right = egui::Layout::right_to_left(egui::Align::Center);
            ui.with_layout(right, |ui| {
                if let Some(wanted) = self.settings_button(ui, map, index, true) {
                    change = Some(wanted);
                }
                if layer.solid {
                    let icon = RichText::new(icons::PERSON_SIMPLE_WALK).font(solid(15.0));
                    let icon = egui::Label::new(icon.color(if chosen { TEXT } else { WEAK }));
                    ui.add(icon.selectable(false).sense(Sense::hover()))
                        .on_hover_text("Figures walk on this layer");
                }
                let left = egui::Layout::left_to_right(egui::Align::Center);
                ui.with_layout(left, |ui| {
                    ui.add_space(4.0);
                    let name = RichText::new(&layer.name).color(color);
                    ui.add(egui::Label::new(name).truncate().selectable(false));
                });
            });
        });
        if row.clicked() {
            change = Some(Change::Choose(layer.name.clone()));
        }
        row.on_hover_cursor(CursorIcon::PointingHand);
        change
    }

    fn change_layers(&mut self, id: Id, change: Change) {
        let mut chosen = self.tiles.layer.clone();
        self.edit_map(id, |map| match change {
            Change::Choose(name) => chosen = name,
            Change::Add(in_front) => {
                let depths = map.layers.iter().map(|layer| layer.z);
                let (z, name) = match in_front {
                    true => (depths.fold(0.0, f32::max) + STEP, "In front"),
                    false => (depths.fold(0.0, f32::min) - STEP, "Behind"),
                };
                let name = free_layer(map, name, None);
                chosen = name.clone();
                map.layers.push(Layer::new(name, z).only_picture());
                map.layers.sort_by(|a, b| a.z.total_cmp(&b.z));
            }
            Change::Remove(index) => {
                map.layers.remove(index);
            }
            Change::Set(index, wanted) => {
                let name = free_layer(map, wanted.name.trim(), Some(index));
                let layer = &mut map.layers[index];
                if chosen == layer.name {
                    chosen = name.clone();
                }
                layer.name = name;
                (layer.z, layer.shown) = (wanted.z, wanted.shown);
                (layer.solid, layer.shadows) = (wanted.solid, wanted.shadows);
                layer.color = wanted.color;
            }
        });
        self.tiles.layer = chosen;
    }

    // ------------------------------------------------------------------- palette

    fn set_choice(&mut self, ui: &mut Ui, id: Id, name: &str, map: &TileMap) {
        let sets: Vec<String> = self.document.levels.sets.keys().cloned().collect();
        let mut wanted = map.tileset.clone();
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            let known = sets.contains(&map.tileset);
            let words = match known {
                true => file_label(&map.tileset),
                false => "Choose tiles".into(),
            };
            let combo = widgets::combo(("tileset", name)).width(ui.available_width() - 44.0);
            let shown = combo.selected_text(words).show_ui(ui, |ui| {
                for set in &sets {
                    ui.selectable_value(&mut wanted, set.clone(), file_label(set));
                }
                if !sets.iter().any(|set| set == super::MEADOW) {
                    let text = widgets::label(icons::PLUS, GOOD, "The meadow of the engine");
                    if ui.selectable_label(false, text).clicked() {
                        wanted = super::MEADOW.into();
                    }
                }
            });
            let shown = shown.response.on_hover_text(
                "Which tiles this level is painted with. For your own, right-click their image \
                 in the assets and choose Make a tileset",
            );
            self.spots.push(("tileset".into(), shown.rect));
            let hint = "Change what these tiles do: solid, moving, joining their neighbors";
            let button = Button::new(icons::PENCIL_SIMPLE, hint).enabled(known);
            let button = button.show(ui);
            self.spots.push(("change tileset".into(), button.rect));
            if button.clicked() {
                self.open_tileset(&map.tileset);
            }
        });
        if wanted != map.tileset {
            if wanted == super::MEADOW {
                self.add_meadow();
            }
            self.edit_map(id, |map| map.tileset = wanted.clone());
            self.tiles.tile.clear();
            self.choose_first_tile(&wanted);
        }
    }

    fn palette(&mut self, ui: &mut Ui, view: Rect, map: &TileMap) {
        // The smallest views have only room for the tiles.
        let tight = view.width() < ROOMY && view.height() < TALL;
        let (side, words) = if tight { (36.0, 0.0) } else { (TILE, 24.0) };
        let height = (view.bottom() - ui.cursor().top() - words - 20.0).max(side + 4.0);
        if self.pictures_of(ui.ctx(), &map.tileset).is_none() {
            egui::Frame::new().inner_margin(8.0).show(ui, |ui| {
                let words = match self.document.levels.sets.get(&map.tileset) {
                    Some(set) if set.image.is_empty() => "This tileset has no image yet",
                    Some(_) => "The image of this tileset is missing",
                    None => "Choose which tiles to paint with",
                };
                ui.label(RichText::new(words).color(WARN));
            });
            return;
        }
        let Some(pictures) = self.tiles.pictures.take() else {
            return;
        };
        let mut chosen = None;
        let (tile, turn) = (self.tiles.tile.clone(), self.tiles.turn);
        let area = egui::ScrollArea::vertical().id_salt(("palette", &map.tileset));
        area.max_height(height)
            .min_scrolled_height(height)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(GAP, GAP);
                let room = ui.available_width() - 6.0;
                let columns = (((room + GAP) / (side + GAP)) as usize).max(1);
                let named = pictures.set.tiles.iter();
                let named: Vec<_> = named.map(|info| (info.name.clone(), info.at)).collect();
                let plain = pictures.plain.iter();
                let plain: Vec<_> = plain
                    .map(|at| (format!("{},{}", at.0, at.1), *at))
                    .collect();
                for (title, tiles) in [("", named), ("Without a name", plain)] {
                    if tiles.is_empty() {
                        continue;
                    }
                    if !title.is_empty() && !pictures.set.tiles.is_empty() {
                        ui.horizontal(|ui| {
                            ui.add_space(4.0);
                            ui.label(RichText::new(title).size(SMALL).color(WEAK));
                        });
                    }
                    for row in tiles.chunks(columns) {
                        ui.horizontal(|ui| {
                            ui.add_space(1.0);
                            for (name, at) in row {
                                let size = vec2(side, side);
                                let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                                if !ui.is_rect_visible(rect) {
                                    continue;
                                }
                                let is_chosen = *name == tile;
                                let over = response.hovered() || response.has_focus();
                                let painter = ui.painter();
                                let ground = if over || is_chosen { CARD_HOVER } else { INPUT };
                                painter.rect_filled(rect, CORNER, ground);
                                let inner = rect.shrink(4.0);
                                let mut mesh = egui::Mesh::with_texture(pictures.texture.id());
                                let corners = [
                                    inner.left_bottom(),
                                    inner.right_bottom(),
                                    inner.right_top(),
                                    inner.left_top(),
                                ];
                                let turn = if is_chosen { turn } else { Default::default() };
                                add_tile(&mut mesh, corners, pictures.uv(*at), turn);
                                for vertex in &mut mesh.vertices {
                                    vertex.color = Color32::WHITE;
                                }
                                painter.add(mesh);
                                if is_chosen {
                                    let line = Stroke::new(2.0, ACCENT);
                                    painter.rect_stroke(rect, CORNER, line, StrokeKind::Inside);
                                }
                                self.spots.push((format!("tile {name}"), rect));
                                if response.clicked() {
                                    chosen = Some(name.clone());
                                }
                                let info = pictures.set.info(name);
                                let words = info.map(|info| about(&info)).unwrap_or_default();
                                response
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text(format!("{name}\n{words}"));
                            }
                        });
                    }
                }
            });
        // What is chosen, in words.
        self.chosen_in_words(ui, &pictures.set, tight);
        self.tiles.pictures = Some(pictures);
        if let Some(name) = chosen {
            self.tiles.tile = name;
            if matches!(self.tiles.way, Way::Eraser | Way::Pick) {
                self.tiles.way = Way::Pencil;
            }
        }
    }

    fn chosen_in_words(&self, ui: &mut Ui, set: &Tileset, tight: bool) {
        if tight {
            return;
        }
        let (tile, turn) = (&self.tiles.tile, self.tiles.turn);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
        let words = match set.info(tile) {
            Some(info) => format!("{} · {}", real_tiles::say(tile, turn), about(&info)),
            None => "No tile chosen".into(),
        };
        let words = widgets::line(ui, &words, font(SMALL), rect.width() - 12.0);
        let at = Align2::LEFT_CENTER.pos_in_rect(&rect.shrink2(vec2(6.0, 0.0)));
        let at = at - vec2(0.0, words.size().y * 0.5);
        ui.painter().galley(at, words, WEAK);
    }

    /// What the inspector offers below the fields of a Tilemap.
    pub fn tilemap_links(&mut self, ui: &mut Ui, id: Id) {
        ui.horizontal_wrapped(|ui| {
            let paints = self.tool == Tool::Shape && self.camera.two_d;
            let button = Button::new(icons::PAINT_BRUSH, "Paint on it in the scene (T)");
            let button = button.text("Paint").color(GREEN).raised().on(paints);
            let button = button.show(ui);
            self.spots.push(("paint tilemap".into(), button.rect));
            if button.clicked() {
                self.tool = if paints { Tool::Move } else { Tool::Shape };
                // Tiles are painted from the front.
                self.camera.two_d = true;
                self.show = Some(Tab::Scene);
            }
            let map = self.asset_of(id, "Tilemap", "map");
            let map = map.and_then(|name| self.document.levels.maps.get(&name));
            let set = map.map(|map| map.tileset.clone());
            let set = set.filter(|set| self.document.levels.sets.contains_key(set));
            if let Some(set) = set {
                let button = Button::new(icons::GRID_NINE, "Change what its tiles do");
                if button
                    .text("Tiles")
                    .color(APRICOT)
                    .raised()
                    .show(ui)
                    .clicked()
                {
                    self.open_tileset(&set);
                }
            }
        });
    }
}

/// The settings of a layer without its tiles.
fn plain(layer: &Layer) -> Layer {
    let mut plain = Layer::new(layer.name.clone(), layer.z);
    (plain.shown, plain.solid) = (layer.shown, layer.solid);
    (plain.shadows, plain.color) = (layer.shadows, layer.color);
    plain
}

/// The numbers of the layers. What is in front is on top.
fn from_the_front(map: &TileMap) -> Vec<usize> {
    let mut order: Vec<usize> = (0..map.layers.len()).collect();
    order.sort_by(|a, b| map.layers[*b].z.total_cmp(&map.layers[*a].z));
    order
}

/// A name that no other layer has.
fn free_layer(map: &TileMap, name: &str, own: Option<usize>) -> String {
    let base = if name.is_empty() { "Layer" } else { name };
    let used = |name: &String| map.layer(name).is_some_and(|index| Some(index) != own);
    let names = (1..).map(|number| match number {
        1 => base.to_string(),
        _ => format!("{base} {number}"),
    });
    names
        .into_iter()
        .find(|name| !used(name))
        .unwrap_or_default()
}

fn layer_settings(ui: &mut Ui, map: &TileMap, index: usize) -> Option<Change> {
    let layer = &map.layers[index];
    let mut wanted = plain(layer);
    let mut change = None;
    ui.set_min_width(220.0);
    egui::Frame::new().inner_margin(6.0).show(ui, |ui| {
        wells(ui);
        let grid = egui::Grid::new("layer")
            .num_columns(2)
            .spacing(vec2(10.0, 7.0));
        grid.show(ui, |ui| {
            let id = ui.scope_id().with(("layer name", index));
            let mut typed: String = ui
                .data(|data| data.get_temp(id))
                .unwrap_or_else(|| layer.name.clone());
            ui.label("Name");
            let field = egui::TextEdit::singleline(&mut typed).desired_width(130.0);
            let field = ui.add(field);
            if field.lost_focus() {
                wanted.name = typed.clone();
            }
            // Only while it is typed, or a new name would never show.
            match field.has_focus() {
                true => ui.data_mut(|data| {
                    data.insert_temp(id, typed);
                }),
                false => ui.data_mut(|data| data.remove::<String>(id)),
            }
            ui.end_row();
            let hint = "Layers with more depth are in front. Figures are usually at 0.";
            ui.label("Depth").on_hover_text(hint);
            let depth = egui::DragValue::new(&mut wanted.z)
                .speed(0.05)
                .range(-50.0..=50.0);
            ui.add(depth).on_hover_text(hint);
            ui.end_row();
            ui.label("Shown");
            widgets::check(ui, &mut wanted.shown);
            ui.end_row();
            let hint = "Figures walk on the solid tiles of this layer";
            ui.label("Solid").on_hover_text(hint);
            widgets::check(ui, &mut wanted.solid).on_hover_text(hint);
            ui.end_row();
            let hint = "Its tiles hold up the light of 2D lights";
            ui.label("Shadows").on_hover_text(hint);
            widgets::check(ui, &mut wanted.shadows).on_hover_text(hint);
            ui.end_row();
            ui.label("Color")
                .on_hover_text("Multiplied with the pictures");
            let mut color = wanted.color.to_array();
            ui.color_edit_button_rgba_unmultiplied(&mut color);
            wanted.color = color.into();
            ui.end_row();
        });
    });
    if !wanted.is_alike(layer) || wanted.name != layer.name {
        change = Some(Change::Set(index, wanted));
    }
    ui.separator();
    if widgets::entry(ui, icons::TRASH, ERROR, "Remove the layer and its tiles") {
        change = Some(Change::Remove(index));
    }
    change
}

fn line(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0), Sense::hover());
    let line = Stroke::new(1.0, Color32::from_white_alpha(20));
    ui.painter().hline(rect.x_range(), rect.center().y, line);
}
