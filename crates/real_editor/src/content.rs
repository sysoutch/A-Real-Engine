//! The assets of a project, with a picture of each.

use egui::{
    pos2, vec2, Align2, Color32, CursorIcon, Rect, Response, Sense, Stroke, StrokeKind, Ui,
};
use real_runtime::AssetKind;

use crate::choosing::What;
use crate::icons;
use crate::panels::DraggedAsset;
use crate::sprites::State;
use crate::theme::*;
use crate::widgets::{self, Tool};
use crate::workspace::{file_label, Action, Chosen, Dialog, Next, Workspace};

const FOLDERS: [(AssetKind, &str); 17] = [
    (AssetKind::Scene, "Scenes"),
    (AssetKind::Prefab, "Prefabs"),
    (AssetKind::Model, "Models"),
    (AssetKind::Material, "Materials"),
    (AssetKind::Texture, "Textures"),
    (AssetKind::Image, "Images"),
    (AssetKind::Sprite, "Sprites"),
    (AssetKind::Sound, "Sounds"),
    (AssetKind::Script, "Scripts"),
    (AssetKind::Shader, "Shaders"),
    (AssetKind::Font, "Fonts"),
    (AssetKind::Geometry, "Geometry nodes"),
    (AssetKind::Terrain, "Grounds"),
    (AssetKind::Light, "Bounced light"),
    (AssetKind::Tilemap, "Tilemaps"),
    (AssetKind::Tileset, "Tilesets"),
    (AssetKind::Input, "Input"),
];
const TREE: f32 = 172.0;
/// From this width on, there is room for the list of folders.
const WITH_TREE: f32 = 620.0;
const SMALLEST: f32 = 64.0;
const LARGEST: f32 = 168.0;
/// Below a picture: the name and what it is.
const NAME: f32 = 40.0;

/// What the panel shows.
pub struct Content {
    /// `None` for all folders.
    pub folder: Option<AssetKind>,
    pub search: String,
    /// The last one that was clicked.
    pub picked: Option<String>,
    /// How large the pictures are.
    pub size: f32,
}

impl Default for Content {
    fn default() -> Self {
        Self {
            folder: None,
            search: String::new(),
            picked: None,
            size: 96.0,
        }
    }
}

fn folder_name(kind: Option<AssetKind>) -> &'static str {
    let found = FOLDERS.iter().find(|(known, _)| Some(*known) == kind);
    found.map_or("All", |(_, name)| name)
}

/// What a single one is called.
fn kind_name(kind: AssetKind) -> &'static str {
    match kind {
        AssetKind::Scene => "Scene",
        AssetKind::Prefab => "Prefab",
        AssetKind::Model => "Model",
        AssetKind::Material => "Material",
        AssetKind::Image => "Image",
        AssetKind::Sound => "Sound",
        AssetKind::Script => "Script",
        AssetKind::Shader => "Shader",
        AssetKind::Font => "Font",
        AssetKind::Geometry => "Geometry nodes",
        AssetKind::Terrain => "Ground",
        AssetKind::Light => "Bounced light",
        AssetKind::Tilemap => "Tilemap",
        AssetKind::Tileset => "Tileset",
        AssetKind::Sprite => "Sprite from a 3D object",
        AssetKind::Texture => "Texture",
        AssetKind::Input => "Keys and buttons of the game",
    }
}

impl Workspace {
    pub fn assets_tab(&mut self, ui: &mut Ui) {
        let dropped = ui.input(|input| {
            let files = input.raw.dropped_files.iter();
            files
                .map(|file| file.path().to_path_buf())
                .collect::<Vec<_>>()
        });
        if !dropped.is_empty() {
            self.import(dropped);
        }
        let bar = egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 6));
        bar.show(ui, |ui| ui.horizontal(|ui| self.assets_bar(ui)));

        let mut assets = self.assets.clone();
        // Including new ones that are not saved yet.
        assets.retain(|(kind, _)| *kind != AssetKind::Material);
        let materials = self.document.materials.keys().cloned();
        assets.extend(materials.map(|name| (AssetKind::Material, name)));

        let room = ui.available_rect_before_wrap();
        let mut grid = room;
        if room.width() >= WITH_TREE {
            let (tree, rest) = room.split_left_right_at_x(room.left() + TREE);
            ui.painter().rect_filled(tree, 0.0, SIDEBAR);
            ui.scope_builder(egui::UiBuilder::new().max_rect(tree), |ui| {
                self.folder_tree(ui, &assets);
            });
            grid = rest;
        }
        ui.painter()
            .rect_filled(grid, 0.0, mix(BACKGROUND, INPUT, 0.35));
        let inside = grid.shrink2(vec2(10.0, 0.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(inside), |ui| {
            self.asset_grid(ui, &assets);
        });
    }

    fn assets_bar(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.x = 5.0;
        let roomy = ui.available_width() >= 760.0;
        let add = Tool::new(icons::PLUS, "Make something new")
            .text("Add")
            .color(GOOD)
            .raised();
        add.menu(ui, |ui| {
            let material = icons::of_asset(AssetKind::Material);
            if widgets::entry(ui, material, PINK, "New material") {
                self.new_material(None);
                self.open_folder_of(AssetKind::Material);
            }
            let texture = icons::of_asset(AssetKind::Texture);
            if widgets::entry(ui, texture, APRICOT, "New texture…") {
                self.open_texture(None);
            }
            let sprite = icons::of_asset(AssetKind::Sprite);
            if widgets::entry(ui, sprite, LIME, "Turn something into 2D…") {
                self.open_sprite(None);
            }
            if widgets::entry(ui, icons::CUBE, PURPLE, "New model…") {
                self.open_new_model(None);
            }
            let geometry = icons::of_asset(AssetKind::Geometry);
            if widgets::entry(ui, geometry, CYAN, "New geometry nodes…") {
                self.ask_for_geometry(None);
            }
            if widgets::entry(ui, icons::CODE, YELLOW, "New script…") {
                let language = self.usual_language();
                self.dialog = Some(Dialog::NewScript("new script".into(), None, language));
            }
            let shader = icons::of_asset(AssetKind::Shader);
            if widgets::entry(ui, shader, CYAN, "New shader…") {
                self.dialog = Some(Dialog::NewShader("new shader".into(), None));
            }
            if widgets::entry(ui, icons::FILM_SLATE, APRICOT, "New scene…") {
                self.dialog = Some(Dialog::NewScene("scene".into(), None));
            }
        });
        let hint =
            "Take in models, images, sounds, fonts, scripts and shaders. Dropping files from \
                    your computer into the window does the same.";
        let import = Tool::new(icons::DOWNLOAD_SIMPLE, hint).text(match roomy {
            true => "Import",
            false => "",
        });
        if import.raised().show(ui).clicked() {
            let window = rfd::AsyncFileDialog::new().add_filter(
                "Models, images, sounds, fonts, scripts and shaders",
                &[
                    "glb", "gltf", "png", "jpg", "jpeg", "wav", "ogg", "mp3", "flac", "ttf", "otf",
                    "lua", "js", "ts", "cs", "wgsl", "ron",
                ],
            );
            self.choosing.ask(Chosen::Import, What::Files, window);
        }
        widgets::divider(ui, widgets::SMALLER);

        // Where we are. "All" goes back.
        let all = Tool::new(icons::FOLDER_OPEN, "All folders")
            .text("All")
            .color(AMBER);
        if all.show(ui).clicked() {
            self.content.folder = None;
            self.content.search.clear();
        }
        if self.content.folder.is_some() {
            ui.label(
                egui::RichText::new(icons::CARET_RIGHT)
                    .size(11.0)
                    .color(WEAK),
            );
            ui.label(folder_name(self.content.folder));
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(4.0);
            if roomy {
                ui.spacing_mut().slider_width = 84.0;
                let sizes = SMALLEST..=LARGEST;
                let slider = egui::Slider::new(&mut self.content.size, sizes).show_value(false);
                ui.add(slider).on_hover_text("How large the pictures are");
                let icon = egui::RichText::new(icons::IMAGE).font(solid(16.0));
                ui.label(icon.color(WEAK));
                ui.add_space(6.0);
            }
            let width = (ui.available_width() - 10.0).clamp(60.0, 260.0);
            widgets::search(ui, &mut self.content.search, "Search assets", width);
        });
    }

    fn open_folder_of(&mut self, kind: AssetKind) {
        self.content.folder = Some(kind);
        self.content.search.clear();
    }

    fn folder_tree(&mut self, ui: &mut Ui, assets: &[(AssetKind, String)]) {
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical()
            .id_salt("folders")
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.add_space(4.0);
                let all = std::iter::once((None, "All"));
                let folders = FOLDERS.iter().map(|(kind, name)| (Some(*kind), *name));
                for (kind, name) in all.chain(folders) {
                    let count = match kind {
                        Some(kind) => assets.iter().filter(|asset| asset.0 == kind).count(),
                        None => assets.len(),
                    };
                    let here = self.content.folder == kind && self.content.search.is_empty();
                    if folder_row(ui, kind, name, count, here).clicked() {
                        self.content.folder = kind;
                        self.content.search.clear();
                    }
                }
            });
    }

    fn asset_grid(&mut self, ui: &mut Ui, assets: &[(AssetKind, String)]) {
        let wanted = self.content.search.trim().to_lowercase();
        let folder = self.content.folder;
        let count = |kind| assets.iter().filter(|asset| asset.0 == kind).count();
        let shown: Vec<&(AssetKind, String)> = if !wanted.is_empty() {
            // Wherever it is.
            let fits = |asset: &&(AssetKind, String)| {
                file_label(&asset.1).to_lowercase().contains(&wanted)
            };
            assets.iter().filter(fits).collect()
        } else {
            assets.iter().filter(|a| Some(a.0) == folder).collect()
        };
        let folders = folder.is_none() && wanted.is_empty();
        if !folders && shown.is_empty() {
            let words = match (wanted.is_empty(), folder) {
                (false, _) => "Nothing has this in its name.".to_string(),
                (true, Some(AssetKind::Prefab)) => {
                    "No prefabs yet. Right-click an object and choose Save as prefab.".into()
                }
                (true, Some(AssetKind::Tilemap)) => {
                    "No tilemaps yet. Create one in the hierarchy under 2D.".into()
                }
                (true, Some(AssetKind::Tileset)) => {
                    "No tilesets yet. Right-click an image with tiles and choose Make a tileset."
                        .into()
                }
                (true, Some(AssetKind::Texture)) => {
                    "No textures from the generator yet. Make grass, bricks, snow and others with \
                     Add."
                        .into()
                }
                (true, Some(AssetKind::Sprite)) => {
                    "No sprites from 3D objects yet. Make one with Add, or right-click a model, a \
                     prefab or an object of the scene."
                        .into()
                }
                (true, Some(AssetKind::Material | AssetKind::Script | AssetKind::Shader)) => {
                    format!(
                        "No {} yet. Make one with Add.",
                        folder_name(folder).to_lowercase()
                    )
                }
                _ => format!(
                    "No {} yet. Import files, or drop them here.",
                    folder_name(folder).to_lowercase()
                ),
            };
            widgets::nothing(ui, icons::FOLDER_DASHED, &words);
            return;
        }

        let size = self.content.size;
        let gap = 8.0;
        let tile = vec2(size, size + NAME);
        let room = ui.available_width() - 10.0;
        let columns = (((room + gap) / (tile.x + gap)).floor() as usize).max(1);
        let many = if folders { FOLDERS.len() } else { shown.len() };
        egui::ScrollArea::vertical()
            .id_salt(("assets", folder.map(folder_id)))
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.add_space(8.0);
                ui.spacing_mut().item_spacing = vec2(gap, gap);
                for start in (0..many).step_by(columns) {
                    ui.horizontal(|ui| {
                        for index in start..(start + columns).min(many) {
                            if folders {
                                let (kind, name) = FOLDERS[index];
                                if folder_tile(ui, tile, kind, name, count(kind)).clicked() {
                                    self.content.folder = Some(kind);
                                }
                            } else {
                                let (kind, name) = shown[index];
                                self.asset(ui, tile, *kind, name);
                            }
                        }
                    });
                }
                ui.add_space(4.0);
            });
    }

    fn asset(&mut self, ui: &mut Ui, tile: egui::Vec2, kind: AssetKind, name: &str) {
        let (rect, response) = ui.allocate_exact_size(tile, Sense::click_and_drag());
        self.spots.push((format!("asset {name}"), rect));
        if ui.is_rect_visible(rect) {
            let is_open = self.open_name() == name;
            let chosen = match kind {
                AssetKind::Material => self.material.as_deref() == Some(name),
                _ => self.content.picked.as_deref() == Some(name),
            };
            let color = icons::asset_color(kind);
            let picture = frame(ui, &response, rect, chosen, color);
            let painter = ui.painter();
            match self.thumb(ui.ctx(), kind, name) {
                Some(texture) => draw_picture(ui, picture, kind, name, texture),
                None => {
                    painter.text(
                        picture.center(),
                        Align2::CENTER_CENTER,
                        icons::of_asset(kind),
                        solid(picture.width() * 0.46),
                        color,
                    );
                }
            }
            if is_open {
                pill(ui, picture, "Open", ACCENT_FILL, Color32::WHITE);
            }
            match self.sprite_state(name) {
                Some(State::Fresh) | None => {}
                Some(state @ State::Broken(_)) => pill(ui, picture, state.label(), ERROR, INPUT),
                Some(state) => pill(ui, picture, state.label(), WARN, INPUT),
            }
            if kind == AssetKind::Shader && self.shader(name).is_some_and(|s| s.problem.is_some()) {
                pill(ui, picture, "Mistake", ERROR, INPUT);
            }
            names(ui, rect, picture, &file_label(name), kind_name(kind));
        }
        if response.drag_started() {
            response.dnd_set_drag_payload(DraggedAsset(kind, name.into()));
        }
        if response.dragged() {
            self.show_dragged(ui, kind, name);
        }
        let hint = match kind {
            AssetKind::Scene | AssetKind::Script | AssetKind::Input => "\nDouble-click opens it",
            AssetKind::Model => "\nDrag it into the scene",
            AssetKind::Prefab => "\nDrag it into the scene, or double-click to change it",
            AssetKind::Texture => "\nDrag it onto an object, or double-click to change it",
            AssetKind::Sprite => "\nDouble-click changes it. Drag it into the scene",
            AssetKind::Shader => "\nDrag it onto an object. Double-click opens it",
            AssetKind::Material => "\nDrag it onto an object, or click to change it",
            AssetKind::Tilemap => "\nDrag it into the scene",
            AssetKind::Geometry => "\nDrag it into the scene, or double click to edit its nodes",
            AssetKind::Tileset => {
                "\nDouble-click changes it. Drag it into the scene to paint with it"
            }
            _ => "\nDrag it onto an object or into the scene",
        };
        response.context_menu(|ui| self.asset_menu(ui, kind, name));
        if response.clicked() {
            self.content.picked = Some(name.into());
            if kind == AssetKind::Material {
                self.material = Some(name.into());
            }
        }
        if response.double_clicked() {
            self.open_asset(kind, name);
        }
        response.on_hover_text(format!("{name}{hint}"));
    }

    fn open_asset(&mut self, kind: AssetKind, name: &str) {
        match kind {
            AssetKind::Scene => self.go(Next::Scene(name.into())),
            AssetKind::Script | AssetKind::Shader => self.open_script(name),
            AssetKind::Geometry => self.open_nodes(name),
            AssetKind::Prefab => self.run(Action::EditPrefab(name.into())),
            AssetKind::Sprite => self.open_sprite(Some(name)),
            AssetKind::Texture => self.open_texture(Some(name)),
            AssetKind::Input => self.open_input(name),
            AssetKind::Tileset => self.open_tileset(name),
            _ => {}
        }
    }

    fn asset_menu(&mut self, ui: &mut Ui, kind: AssetKind, name: &str) {
        ui.set_min_width(180.0);
        let opens = matches!(
            kind,
            AssetKind::Scene
                | AssetKind::Script
                | AssetKind::Shader
                | AssetKind::Input
                | AssetKind::Geometry
        );
        if opens && widgets::entry(ui, icons::ARROW_SQUARE_OUT, GRAY, "Open") {
            self.open_asset(kind, name);
        }
        let sprite = icons::of_asset(AssetKind::Sprite);
        match kind {
            AssetKind::Scene => {
                let entry = widgets::entry_with(ui, icons::COPY, GRAY, "Make a copy…", "", true);
                self.spots.push(("copy entry".into(), entry.rect));
                if entry.clicked() {
                    let copy = format!("{} copy", file_label(name));
                    self.dialog = Some(Dialog::NewScene(copy, Some(name.into())));
                }
            }
            AssetKind::Model if widgets::entry(ui, sprite, LIME, "Turn into 2D…") => {
                self.sprite_from(name);
            }
            AssetKind::Texture => {
                let texture = icons::of_asset(AssetKind::Texture);
                if widgets::entry(ui, texture, APRICOT, "Change…") {
                    self.open_texture(Some(name));
                }
            }
            AssetKind::Sprite => {
                if widgets::entry(ui, sprite, LIME, "Change…") {
                    self.open_sprite(Some(name));
                }
                if widgets::entry(ui, icons::PLUS_CIRCLE, GOOD, "Put into the scene") {
                    self.place_sprite(name, None);
                }
            }
            AssetKind::Geometry => {
                if widgets::entry(ui, icons::PLUS_CIRCLE, GOOD, "Put into the scene") {
                    self.place_geometry(name);
                }
            }
            AssetKind::Tileset => {
                if widgets::entry(ui, icons::GRID_NINE, APRICOT, "Change…") {
                    self.open_tileset(name);
                }
                if widgets::entry(ui, icons::PLUS_CIRCLE, GOOD, "New tilemap with it") {
                    self.make_tilemap(None, Some(name));
                }
            }
            AssetKind::Image => {
                if widgets::entry(ui, icons::GRID_NINE, APRICOT, "Make a tileset…") {
                    self.new_tileset(name);
                }
                if let Some(file) = self.sprite_of_image(name) {
                    if widgets::entry(ui, sprite, LIME, "Change its sprite…") {
                        self.open_sprite(Some(&file));
                    }
                }
                if widgets::entry(ui, icons::CUBE, PURPLE, "Make a model of it…") {
                    self.open_new_model(Some(name));
                }
            }
            AssetKind::Prefab => {
                if self.open_name() != name
                    && widgets::entry(ui, icons::PENCIL_SIMPLE, BLUE, "Edit prefab")
                {
                    self.open_asset(kind, name);
                }
                let can_be = self.sprite_sources().iter().any(|(_, known)| known == name);
                if can_be && widgets::entry(ui, sprite, LIME, "Turn into 2D…") {
                    self.sprite_from(name);
                }
            }
            _ => {}
        }
        if matches!(kind, AssetKind::Model | AssetKind::Prefab) {
            let entry = widgets::entry_with(ui, icons::BROOM, CYAN, "Clean up…", "", true);
            self.spots.push(("clean up".into(), entry.rect));
            if entry.clicked() {
                self.open_clean_up(crate::clean::Target::File(name.into()));
            }
        }
        if matches!(kind, AssetKind::Material | AssetKind::Image) {
            if let Some(file) = self.texture_behind(name) {
                let texture = icons::of_asset(AssetKind::Texture);
                if widgets::entry(ui, texture, APRICOT, "Change its texture…") {
                    self.open_texture(Some(&file));
                }
            }
        }
        let changes = kind == AssetKind::Material;
        if changes && widgets::entry(ui, icons::PALETTE, PINK, "Change") {
            self.material = Some(name.into());
        }
        if changes && widgets::entry(ui, icons::COPY, GRAY, "Make a copy") {
            self.new_material(Some(name));
        }
        if matches!(kind, AssetKind::Image | AssetKind::Model) {
            self.exact_entry(ui, kind, name);
        }
        if widgets::entry(ui, icons::CLIPBOARD_TEXT, GRAY, "Copy its name") {
            ui.copy_text(name.into());
        }
        if widgets::entry(ui, icons::FOLDER_OPEN, AMBER, "Show the folder") && !self.silent {
            let file = self.project.path(name);
            crate::scripts::open_file(file.parent().unwrap_or(&file));
        }
    }

    /// Whether the graphics card may compress this image, or those of a model.
    fn exact_entry(&mut self, ui: &mut Ui, kind: AssetKind, name: &str) {
        let settings = &self.project.settings;
        let is_exact = settings.exact_images.iter().any(|file| file == name);
        let (icon, text) = match (is_exact, kind) {
            (true, AssetKind::Model) => (icons::FILE_ZIP, "Compress its images"),
            (true, _) => (icons::FILE_ZIP, "Compress it"),
            (false, AssetKind::Model) => (icons::CHECKERBOARD, "Keep its images exact"),
            (false, _) => (icons::CHECKERBOARD, "Keep it exact"),
        };
        let enabled = settings.compress_images;
        let hint = "On models, the graphics card keeps images compressed, in a quarter of the \
             memory. An image where the difference shows can stay as it is.";
        let entry = widgets::entry_with(ui, icon, CYAN, text, "", enabled)
            .on_hover_text(hint)
            .on_disabled_hover_text("The project's settings keep all images exact.");
        self.spots.push(("exact entry".into(), entry.rect));
        if !entry.clicked() {
            return;
        }
        if let Err(error) = self.keep_image_exact(name, !is_exact) {
            log::error!("{error}");
        }
    }

    /// Lets one image, or those of a model, stay as they are on the graphics
    /// card, or no longer.
    pub fn keep_image_exact(&mut self, name: &str, exact: bool) -> Result<(), String> {
        self.project.set_exact_image(name, exact);
        self.show_image_settings();
        self.project.save()
    }

    /// What is being dragged, next to the mouse.
    fn show_dragged(&mut self, ui: &Ui, kind: AssetKind, name: &str) {
        let Some(at) = ui.input(|input| input.pointer.latest_pos()) else {
            return;
        };
        let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("dragged asset"));
        let painter = ui.ctx().layer_painter(layer);
        let rect = Rect::from_min_size(at + vec2(14.0, 12.0), vec2(56.0, 56.0));
        painter.rect_filled(rect, CORNER, INPUT);
        let color = icons::asset_color(kind);
        match self.thumb(ui.ctx(), kind, name) {
            Some(texture) if kind != AssetKind::Image => {
                let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                painter.image(texture, rect, whole, Color32::WHITE);
            }
            _ => {
                let icon = icons::of_asset(kind);
                let middle = rect.center();
                painter.text(middle, Align2::CENTER_CENTER, icon, solid(30.0), color);
            }
        }
        let line = Stroke::new(1.5, ACCENT);
        painter.rect_stroke(rect, CORNER, line, StrokeKind::Outside);
    }
}

/// A word on a picture.
fn pill(ui: &Ui, picture: Rect, text: &str, fill: Color32, color: Color32) {
    let painter = ui.painter();
    let place = picture.left_top() + vec2(6.0, 6.0);
    let words = painter.layout_no_wrap(text.into(), font(11.0), color);
    let pill = Rect::from_min_size(place, words.size() + vec2(12.0, 4.0));
    painter.rect_filled(pill, 8.0, fill);
    painter.galley(place + vec2(6.0, 2.0), words, color);
}

fn folder_id(kind: AssetKind) -> usize {
    let same = |(known, _): &(AssetKind, &str)| *known == kind;
    FOLDERS.iter().position(same).unwrap_or(0)
}

/// The ground of a tile. Returns the place of its picture.
fn frame(ui: &Ui, response: &Response, rect: Rect, chosen: bool, color: Color32) -> Rect {
    let over = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered(), 0.08);
    let fill = match chosen {
        true => CHOSEN,
        false => mix(CARD, CARD_HOVER, over),
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 6.0, fill);
    let picture = Rect::from_min_size(rect.min, vec2(rect.width(), rect.width()));
    let corners = egui::CornerRadius {
        nw: 6,
        ne: 6,
        sw: 0,
        se: 0,
    };
    // The color of its kind, as a hint of it on the whole ground.
    painter.rect_filled(picture, corners, mix(INPUT, color, 0.14));
    if chosen {
        let line = Stroke::new(1.5, ACCENT);
        painter.rect_stroke(rect, 6.0, line, StrokeKind::Outside);
    }
    picture
}

fn draw_picture(ui: &Ui, place: Rect, kind: AssetKind, name: &str, texture: egui::TextureId) {
    let mut place = place.shrink(2.0);
    if kind == AssetKind::Image {
        // In its own shape, on a ground that shows holes.
        let manager = ui.ctx().tex_manager();
        let size = manager.read().meta(texture).map(|meta| meta.resolution);
        if let Some([width, height]) = size {
            let part = (place.width() / width as f32).min(place.height() / height as f32);
            let size = vec2(width as f32, height as f32) * part;
            place = Rect::from_center_size(place.center(), size);
        }
    }
    let source = egui::load::SizedTexture::new(texture, place.size());
    egui::Image::new(source)
        .corner_radius(4.0)
        .alt_text(name)
        .paint_at(ui, place);
}

fn names(ui: &Ui, rect: Rect, picture: Rect, name: &str, below: &str) {
    let width = rect.width() - 12.0;
    let left = rect.left() + 6.0;
    let words = widgets::line(ui, name, font(12.5), width);
    let painter = ui.painter();
    painter.galley(pos2(left, picture.bottom() + 4.0), words, TEXT);
    let words = widgets::line(ui, below, font(11.0), width);
    painter.galley(pos2(left, picture.bottom() + 21.0), words, FAINT);
}

fn folder_tile(
    ui: &mut Ui,
    tile: egui::Vec2,
    kind: AssetKind,
    name: &str,
    count: usize,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(tile, Sense::click());
    if ui.is_rect_visible(rect) {
        let over = ui
            .ctx()
            .animate_bool_with_time(response.id, response.hovered(), 0.08);
        let painter = ui.painter();
        painter.rect_filled(rect, 6.0, CARD_HOVER.gamma_multiply(over));
        let middle = pos2(rect.center().x, rect.top() + tile.x * 0.5);
        let size = tile.x * 0.92;
        let color = match count {
            0 => mix(BACKGROUND, AMBER, 0.42),
            _ => mix(AMBER, Color32::WHITE, over * 0.15),
        };
        let center = Align2::CENTER_CENTER;
        painter.text(middle, center, icons::FOLDER, solid(size), color);
        // What is inside, on the front of the folder.
        painter.text(
            middle + vec2(0.0, size * 0.09),
            center,
            icons::of_asset(kind),
            solid(size * 0.32),
            mix(color, INPUT, 0.62),
        );
        let words = widgets::line(ui, name, medium(12.5), rect.width());
        let left = rect.center().x - words.size().x * 0.5;
        painter.galley(pos2(left, rect.top() + tile.x + 1.0), words, TEXT);
        let below = match count {
            0 => "empty".to_string(),
            1 => "1 file".to_string(),
            count => format!("{count} files"),
        };
        let at = pos2(rect.center().x, rect.top() + tile.x + 18.0);
        painter.text(at, Align2::CENTER_TOP, below, font(11.0), FAINT);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn folder_row(
    ui: &mut Ui,
    kind: Option<AssetKind>,
    name: &str,
    count: usize,
    here: bool,
) -> Response {
    let size = vec2(ui.available_width(), 25.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter();
    if here {
        painter.rect_filled(rect, 0.0, CHOSEN);
    } else if response.hovered() {
        painter.rect_filled(rect, 0.0, CARD);
    }
    let left = rect.left() + if kind.is_some() { 26.0 } else { 10.0 };
    let icon = if here || kind.is_none() {
        icons::FOLDER_OPEN
    } else {
        icons::FOLDER
    };
    let at = pos2(left, rect.center().y);
    painter.text(at, Align2::LEFT_CENTER, icon, solid(17.0), AMBER);
    let color = if count == 0 { FAINT } else { TEXT };
    let at = at + vec2(24.0, 0.0);
    painter.text(at, Align2::LEFT_CENTER, name, font(BODY), color);
    let at = rect.right_center() - vec2(12.0, 0.0);
    painter.text(at, Align2::RIGHT_CENTER, count, font(11.5), FAINT);
    response.on_hover_cursor(CursorIcon::PointingHand)
}
