//! The window for a sprite: its pictures on one side, what makes them on the
//! other.

use egui::{
    pos2, vec2, Align2, Color32, DragValue, Key, KeyboardShortcut, Modifiers, Rect, RichText,
    Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui,
};
use real_engine::prelude::{Vec2, Vec3};
use real_runtime::AssetKind;
use real_sprites::{
    Directions, Dither, Looks, Palette, Pictures, PixelArt, Show, SpriteRecipe, Take, AHEAD,
    MOST_PICTURES, WAITING,
};

use super::colors::{self, Palettes, Wish};
use super::{
    copy_of, first_take, first_takes, is_own_movement, Finished, Job, Purpose, Refused, State,
};
use crate::document::Id;
use crate::icons;
use crate::inspector::{grid, name, number};
use crate::theme::*;
use crate::widgets::{self, Tool};
use crate::workspace::{file_label, Workspace};

/// The window takes this much room if there is as much.
const LARGEST: egui::Vec2 = vec2(1500.0, 940.0);
/// Of the screen, around the window.
const AROUND: egui::Vec2 = vec2(72.0, 84.0);
/// Below this width, the settings are below the pictures.
const SIDE_BY_SIDE: f32 = 700.0;
const SETTINGS: f32 = 344.0;
/// The strip with all pictures of an animation.
const STRIP: f32 = 58.0;
/// From this height on, there is room for the strip.
const WITH_STRIP: f32 = 250.0;
const TILE: egui::Vec2 = vec2(112.0, 146.0);
const UNDO_STEPS: usize = 200;
/// What does not repeat begins again after this many seconds.
const REST: f64 = 0.7;
/// How far from above games look that look down at an angle, in degrees.
const ANGLE: f32 = 40.0;

/// Which pictures are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    All,
    Smooth,
    Normals,
    PixelArt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ground {
    Dark,
    Sky,
    Squares,
}

/// What follows when the pictures are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum After {
    Nothing,
    /// The sprite is added to the scene.
    Place,
    /// It takes the place of the object that it was made from.
    InPlace,
}

struct Textures {
    colors: Option<TextureHandle>,
    /// Of the smooth picture, or of the pixel art if there is no other.
    normals: Option<TextureHandle>,
    pixels: Option<TextureHandle>,
}

/// The recipe that the window shows.
pub(super) struct Open {
    pub file: String,
    pub recipe: SpriteRecipe,
    /// The object of the scene that the window was opened for, with its name.
    pub object: Option<(Id, String)>,
    /// What is in the file.
    kept: SpriteRecipe,
    undo: Vec<SpriteRecipe>,
    redo: Vec<SpriteRecipe>,
    /// The newest change came from undo or redo.
    stepped: bool,

    pub shown: Option<Box<Finished>>,
    textures: Option<Textures>,
    /// Why there are no pictures of the newest changes.
    problem: Option<String>,
    /// The fingerprint of what was ordered last.
    asked: Option<u64>,

    /// What the last button did.
    pub news: Option<Result<String, String>>,
    /// Files that would be replaced.
    in_the_way: Vec<String>,
    /// Write the pictures as soon as they are finished, and then do this.
    pub wants: Option<After>,

    pub view: View,
    ground: Ground,
    clip: usize,
    /// The direction that is shown, as its number.
    way: usize,
    /// The picture of the clip that is held still.
    held: Option<u32>,
    begun: f64,
    /// The animation whose details are open.
    detailed: Option<usize>,
}

impl Open {
    pub fn new(file: &str, recipe: SpriteRecipe) -> Self {
        Self {
            file: file.into(),
            object: None,
            kept: recipe.clone(),
            recipe,
            undo: Vec::new(),
            redo: Vec::new(),
            stepped: false,
            shown: None,
            textures: None,
            problem: None,
            asked: None,
            news: None,
            in_the_way: Vec::new(),
            wants: None,
            view: View::All,
            ground: Ground::Dark,
            clip: 0,
            way: 0,
            held: None,
            begun: 0.0,
            detailed: None,
        }
    }

    /// The file was written, by the editor or by another program.
    pub fn renew(&mut self, recipe: &SpriteRecipe) {
        if !same(&self.kept, recipe) {
            self.undo.push(self.kept.clone());
            self.redo.clear();
            self.recipe = recipe.clone();
        }
        self.recipe.made.clone_from(&recipe.made);
        self.kept = recipe.clone();
    }

    /// Something else was made in between.
    pub fn order_again(&mut self) {
        self.asked = None;
    }

    fn step(&mut self, back: bool) {
        let (from, to) = match back {
            true => (&mut self.undo, &mut self.redo),
            false => (&mut self.redo, &mut self.undo),
        };
        if let Some(mut recipe) = from.pop() {
            recipe.made.clone_from(&self.recipe.made);
            to.push(std::mem::replace(&mut self.recipe, recipe));
            self.stepped = true;
        }
    }
}

/// Whether two recipes ask for the same, whatever was made from them.
fn same(a: &SpriteRecipe, b: &SpriteRecipe) -> bool {
    let plain = |recipe: &SpriteRecipe| SpriteRecipe {
        made: None,
        ..recipe.clone()
    };
    plain(a) == plain(b)
}

/// Things that a click asks for, done after everything was drawn.
#[derive(Default)]
struct Clicked {
    close: bool,
    undo: bool,
    redo: bool,
    make: bool,
    place: bool,
    in_place: bool,
    replace: bool,
    model: Option<String>,
    /// An object of the scene.
    object: Option<Id>,
    /// Take the object from the scene again.
    again: Option<Id>,
    wish: Option<Wish>,
}

impl Workspace {
    /// Writes changes of the window into the recipe's file.
    pub fn keep_sprite(&mut self) {
        let Some(open) = &mut self.sprites.open else {
            return;
        };
        if same(&open.recipe, &open.kept) {
            return;
        }
        if !std::mem::take(&mut open.stepped) {
            open.undo.push(open.kept.clone());
            open.redo.clear();
        }
        if open.undo.len() > UNDO_STEPS {
            open.undo.remove(0);
        }
        open.kept = open.recipe.clone();
        let (file, text) = (open.file.clone(), open.recipe.to_ron());
        let written = text.and_then(|text| self.project.write(&file, text));
        if let Err(problem) = written {
            if let Some(open) = &mut self.sprites.open {
                open.news = Some(Err(problem));
            }
        }
        self.refresh();
    }

    /// Orders pictures of the newest changes.
    pub(super) fn order_preview(&mut self) {
        let Some(open) = &self.sprites.open else {
            return;
        };
        let (file, recipe) = (open.file.clone(), open.recipe.clone());
        let source = self.source_number(&recipe);
        let open = self.sprites.open.as_mut().expect("it is still open");
        let from = match source.and_then(|source| {
            recipe.check()?;
            Ok(recipe.fingerprint(source))
        }) {
            Ok(from) => from,
            Err(problem) => {
                open.problem = Some(problem);
                open.asked = None;
                open.wants = None;
                self.sprites.job = None;
                return;
            }
        };
        if open.asked == Some(from) {
            return;
        }
        open.asked = Some(from);
        open.in_the_way.clear();
        let job = Job {
            file,
            recipe,
            purpose: Purpose::Preview,
            done: 0,
            all: 0,
        };
        self.sprites.order(job, &self.project, self.setup);
    }

    /// While something is dragged, each picture is finished before the next
    /// one is ordered, or there would be none until the end.
    fn preview_can_wait(&self, ui: &Ui) -> bool {
        self.sprites.job.is_some() && ui.ctx().egui_is_using_pointer()
    }

    pub(super) fn show_preview(&mut self, result: Result<Box<Finished>, String>) {
        let Some(open) = &mut self.sprites.open else {
            return;
        };
        match result {
            Ok(finished) => {
                open.problem = None;
                open.shown = Some(finished);
                open.textures = None;
            }
            Err(problem) => {
                open.problem = Some(problem);
                open.wants = None;
            }
        }
    }

    /// Whether the pictures on screen are those of the newest changes.
    fn preview_is_new(&self) -> bool {
        self.sprites.open.as_ref().is_some_and(|open| {
            let shown = open.shown.as_ref().map(|shown| shown.from);
            shown.is_some() && shown == open.asked && open.problem.is_none()
        })
    }

    /// Writes what the window shows into the project.
    fn write_preview(&mut self, force: bool) -> bool {
        self.keep_sprite();
        let Some(open) = &mut self.sprites.open else {
            return false;
        };
        let (file, shown) = (open.file.clone(), open.shown.take());
        let Some(shown) = shown else {
            return false;
        };
        let written = self.write_sprite(&file, &shown, force);
        let open = self.sprites.open.as_mut().expect("it is still open");
        open.shown = Some(shown);
        open.in_the_way.clear();
        match written {
            Ok(said) => {
                open.news = Some(Ok(said));
                true
            }
            Err(Refused::InTheWay(files)) => {
                open.in_the_way = files;
                open.news = None;
                false
            }
            Err(Refused::Problem(problem)) => {
                open.news = Some(Err(problem));
                false
            }
        }
    }

    /// The state of the recipe as it is in the window.
    fn open_state(&mut self) -> State {
        let Some(open) = &self.sprites.open else {
            return State::New;
        };
        let recipe = open.recipe.clone();
        self.state_of(&recipe)
    }

    fn follow_window(&mut self, ui: &Ui, clicked: Clicked) {
        if let Some(model) = clicked.model {
            match self.new_sprite(&model, None) {
                Ok(file) => {
                    let known = self.sprites.known.get(&file);
                    if let Some(Ok(recipe)) = known.map(|known| known.recipe.clone()) {
                        self.sprites.open = Some(Open::new(&file, recipe));
                    }
                }
                Err(problem) => self.say(problem),
            }
        }
        if let Some(id) = clicked.object {
            self.open_sprite_of(id);
        }
        if let Some(wish) = clicked.wish {
            self.follow_palette(wish);
        }
        if let Some(id) = clicked.again {
            let file = self.sprites.open.as_ref().map(|open| open.file.clone());
            let file = file.unwrap_or_default();
            let copied = self.copy_again(&file, id);
            let name = self.document.get(id).map(|node| node.name.clone());
            if let Some(open) = &mut self.sprites.open {
                if copied.is_ok() {
                    open.recipe.model = copy_of(&file);
                    open.object = name.map(|name| (id, name));
                    self.keep_sprite();
                }
            }
            if let (Some(open), Err(problem)) = (&mut self.sprites.open, copied) {
                open.news = Some(Err(problem));
            }
        }
        let Some(open) = &mut self.sprites.open else {
            return;
        };
        let typing = ui.ctx().text_edit_focused();
        let pressed = |shortcut: KeyboardShortcut| {
            !typing && ui.input_mut(|input| input.consume_shortcut(&shortcut))
        };
        let both = Modifiers::COMMAND | Modifiers::SHIFT;
        let redo = pressed(KeyboardShortcut::new(both, Key::Z))
            || pressed(KeyboardShortcut::new(Modifiers::COMMAND, Key::Y));
        let undo = pressed(KeyboardShortcut::new(Modifiers::COMMAND, Key::Z));
        if clicked.undo || undo {
            open.step(true);
        } else if clicked.redo || redo {
            open.step(false);
        }
        if !same(&open.recipe, &open.kept) {
            open.news = None;
        }
        let after = [
            (clicked.make, After::Nothing),
            (clicked.place, After::Place),
            (clicked.in_place, After::InPlace),
        ];
        if let Some((_, after)) = after.into_iter().find(|(clicked, _)| *clicked) {
            open.wants = Some(after);
            open.news = None;
        }
        let busy = ui.ctx().egui_is_using_pointer() || typing;
        if !busy {
            self.keep_sprite();
        }
        if !self.preview_can_wait(ui) {
            self.order_preview();
        }
        if clicked.replace && self.write_preview(true) {
            self.go_on_with_open();
            return;
        }
        if busy || !self.preview_is_new() {
            return;
        }
        let open = self.sprites.open.as_ref().expect("it is open");
        let waits = !open.in_the_way.is_empty();
        let by_itself = open.recipe.by_itself && !matches!(open.news, Some(Err(_)));
        if waits || (open.wants.is_none() && !by_itself) {
            return;
        }
        let fresh = self.open_state() == State::Fresh;
        if fresh || self.write_preview(false) {
            self.go_on_with_open();
        }
    }

    /// The images are written: does what was wanted after that.
    fn go_on_with_open(&mut self) {
        let Some(open) = &mut self.sprites.open else {
            return;
        };
        let file = open.file.clone();
        match open.wants.take() {
            Some(After::InPlace) => {
                let (Some((id, _)), Some(shown)) = (open.object.clone(), open.shown.take()) else {
                    return;
                };
                let put = self.put_sprite_in_place(&file, id, &shown.pictures);
                if let Some(open) = &mut self.sprites.open {
                    open.shown = Some(shown);
                    if put.is_ok() {
                        // It is the sprite itself now.
                        open.object = None;
                    }
                    open.news = Some(put);
                }
                return;
            }
            Some(After::Place) => {}
            _ => return,
        }
        let placed = self.place_sprite(&file, None).is_some();
        let said = self.message.as_ref().map(|(text, _)| text.clone());
        if let Some(open) = &mut self.sprites.open {
            open.news = Some(match placed {
                true => Ok(format!("{} is in the scene.", file_label(&file))),
                false => Err(said.unwrap_or_default()),
            });
        }
    }
}

/// Returns whether to keep the window open.
pub fn show(ui: &mut Ui, workspace: &mut Workspace) -> bool {
    let room = ui.ctx().content_rect().size() - AROUND;
    let size = room.min(LARGEST).max(vec2(260.0, 200.0));
    ui.set_width(size.x);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let mut clicked = Clicked::default();
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.set_clip_rect(rect.expand(4.0));
        if workspace.sprites.open.is_some() {
            recipe_page(ui, workspace, &mut clicked);
        } else {
            model_page(ui, workspace, &mut clicked);
        }
    });
    if workspace.sprites.job.is_some() {
        // The picture has to go on while something runs.
        ui.ctx().request_repaint();
    }
    let close = clicked.close;
    workspace.follow_window(ui, clicked);
    !close
}

fn close_button(ui: &mut Ui, clicked: &mut Clicked) {
    let close = Tool::new(icons::X, "Close").color(WEAK).show(ui);
    clicked.close |= close.clicked();
}

// ----------------------------------------------------------- choosing the object

fn model_page(ui: &mut Ui, workspace: &mut Workspace, clicked: &mut Clicked) {
    ui.horizontal(|ui| {
        let icon = icons::of_asset(AssetKind::Sprite);
        widgets::title(ui, icon, LIME, "Turn into 2D");
        let right = egui::Layout::right_to_left(egui::Align::Center);
        ui.with_layout(right, |ui| close_button(ui, clicked));
    });
    let about = "Choose what becomes a sprite: a model, a prefab, or an object of the scene. It \
                 is photographed from the side you like, still, turning or moving, as a smooth \
                 picture and in pixel art.";
    ui.add(egui::Label::new(RichText::new(about).color(WEAK)).wrap());
    ui.add_space(8.0);
    if let [id] = workspace.selection[..] {
        let node = workspace.document.get(id).cloned();
        if let (Some(node), true) = (node, workspace.can_be_flat(id)) {
            let name = format!("{}, selected in the scene", node.name);
            let about = "With everything inside it, in its own colors and size";
            let (icon, color) = icons::of_node(&node);
            let card = widgets::choice(ui, icon, color, &name, about);
            workspace.spots.push(("selected object".into(), card.rect));
            if card.clicked() {
                clicked.object = Some(id);
            }
            ui.add_space(8.0);
        }
    }
    let sources = workspace.sprite_sources();
    if sources.is_empty() {
        let words = "The project has no 3D models and no prefabs yet. Drop a .glb or .gltf file \
                     into the editor's window, or right-click an object of the scene and choose \
                     Turn into 2D.";
        widgets::nothing(ui, icons::CUBE, words);
        return;
    }
    let width = ui.available_width().min(320.0);
    let search = &mut workspace.sprites.search;
    widgets::search(ui, search, "Search models and prefabs", width);
    ui.add_space(8.0);
    let wanted = workspace.sprites.search.trim().to_lowercase();
    let fits =
        |source: &&(AssetKind, String)| file_label(&source.1).to_lowercase().contains(&wanted);
    let shown: Vec<&(AssetKind, String)> = sources.iter().filter(fits).collect();
    if shown.is_empty() {
        let words = "No model or prefab has this in its name.";
        widgets::nothing(ui, icons::MAGNIFYING_GLASS, words);
        return;
    }
    let gap = 8.0;
    let columns = (((ui.available_width() - 8.0 + gap) / (TILE.x + gap)) as usize).max(1);
    egui::ScrollArea::vertical()
        .id_salt("models")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(gap, gap);
            for row in shown.chunks(columns) {
                ui.horizontal(|ui| {
                    for (kind, name) in row {
                        if model_tile(ui, workspace, *kind, name) {
                            clicked.model = Some(name.to_string());
                        }
                    }
                });
            }
        });
}

fn model_tile(ui: &mut Ui, workspace: &mut Workspace, kind: AssetKind, model: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(TILE, Sense::click());
    workspace.spots.push((format!("model {model}"), rect));
    let over = response.hovered() || response.has_focus();
    let painter = ui.painter();
    painter.rect_filled(rect, 6.0, if over { CARD_HOVER } else { CARD });
    let picture = Rect::from_min_size(rect.min, vec2(TILE.x, TILE.x));
    painter.rect_filled(picture, 6.0, INPUT);
    match workspace.thumb(ui.ctx(), kind, model) {
        Some(texture) => {
            let source = egui::load::SizedTexture::new(texture, picture.size());
            egui::Image::new(source)
                .corner_radius(4.0)
                .paint_at(ui, picture.shrink(2.0));
        }
        None => {
            let middle = picture.center();
            painter.text(
                middle,
                Align2::CENTER_CENTER,
                icons::of_asset(kind),
                solid(44.0),
                icons::asset_color(kind),
            );
        }
    }
    let painter = ui.painter();
    if over {
        let line = Stroke::new(1.5, ACCENT);
        painter.rect_stroke(rect, 6.0, line, StrokeKind::Inside);
    }
    let words = widgets::line(ui, &file_label(model), font(12.5), TILE.x - 34.0);
    let left = rect.center().x - words.size().x * 0.5;
    let top = picture.bottom() + 8.0;
    let (icon, color) = (icons::of_asset(kind), icons::asset_color(kind));
    let at = pos2(left - 4.0, top + words.size().y * 0.5);
    painter.text(at, Align2::RIGHT_CENTER, icon, solid(14.0), color);
    painter.galley(pos2(left + 2.0, top), words, TEXT);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(model)
        .clicked()
}

// -------------------------------------------------------------------- the recipe

/// What the settings have to know of the project.
struct About {
    animations: Vec<(String, f32)>,
    sources: Vec<(AssetKind, String)>,
    /// The object of the scene that the window is about, or that is selected.
    object: Option<(Id, String)>,
}

fn recipe_page(ui: &mut Ui, workspace: &mut Workspace, clicked: &mut Clicked) {
    let state = workspace.open_state();
    let progress = workspace.sprites.progress();
    let is_new = workspace.preview_is_new();
    let playing = workspace.play.is_some();
    let open = workspace
        .sprites
        .open
        .as_ref()
        .expect("the page is for one");
    let model = open.recipe.model.clone();
    let object = open.object.as_ref().map(|(id, _)| *id);
    let object = object.or(match workspace.selection[..] {
        [id] => Some(id),
        _ => None,
    });
    let about = About {
        animations: workspace.animations_of(&model),
        sources: workspace.sprite_sources(),
        // What the copy can be taken of again.
        object: object
            .filter(|id| workspace.can_be_flat(*id))
            .and_then(|id| {
                let node = workspace.document.get(id)?;
                Some((id, node.name.clone()))
            }),
    };
    let Workspace { sprites, spots, .. } = workspace;
    let super::Sprites { open, palettes, .. } = sprites;
    let open = open.as_mut().expect("the page is only for one");
    // The object of the window can be deleted meanwhile.
    let still = about.object.as_ref().map(|(id, _)| *id);
    if open
        .object
        .as_ref()
        .is_some_and(|(id, _)| Some(*id) != still)
    {
        open.object = None;
    }
    head(ui, open, clicked);
    ui.add_space(4.0);

    let whole = ui.available_rect_before_wrap();
    let narrow = whole.width() < SIDE_BY_SIDE;
    let foot = foot_height(narrow);
    let (above, below) = whole.split_top_bottom_at_y(whole.bottom() - foot);
    let (pictures, settings) = match narrow {
        true => {
            let share = (above.height() * 0.46).max(120.0);
            above.split_top_bottom_at_y(above.top() + share)
        }
        false => above.split_left_right_at_x(above.right() - SETTINGS),
    };
    let pictures = match narrow {
        true => pictures.with_max_y(pictures.bottom() - 10.0),
        false => pictures.with_max_x(pictures.right() - 14.0),
    };
    ui.scope_builder(egui::UiBuilder::new().max_rect(pictures), |ui| {
        preview(ui, open, progress, is_new, spots);
    });
    ui.scope_builder(egui::UiBuilder::new().max_rect(settings), |ui| {
        ui.set_clip_rect(settings.expand2(vec2(2.0, 0.0)));
        egui::ScrollArea::vertical()
            .id_salt("settings of a sprite")
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                shape(ui, open, &about, clicked, spots);
                movement(ui, open, &about.animations, spots);
                look(ui, open, palettes, clicked, spots);
            });
    });
    let below = below.with_min_y(below.top() + 12.0);
    ui.scope_builder(egui::UiBuilder::new().max_rect(below), |ui| {
        bottom(ui, open, &state, progress, playing, narrow, clicked, spots);
    });
}

fn foot_height(narrow: bool) -> f32 {
    match narrow {
        true => 88.0,
        false => 48.0,
    }
}

fn head(ui: &mut Ui, open: &Open, clicked: &mut Clicked) {
    ui.horizontal(|ui| {
        widgets::badge(ui, icons::of_asset(AssetKind::Sprite), LIME, 34.0);
        let right = 118.0;
        let width = ui.available_width() - right;
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            let title = widgets::line(ui, &file_label(&open.file), medium(18.0), width);
            ui.label(title);
            let file = RichText::new(&open.file).size(11.5).color(WEAK);
            ui.set_max_width(width);
            ui.add(egui::Label::new(file).truncate().selectable(false));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            close_button(ui, clicked);
            widgets::divider(ui, widgets::SMALLER);
            let tool = |icon, hint, on| Tool::new(icon, hint).enabled(on);
            let redo = tool(
                icons::ARROW_U_UP_RIGHT,
                "Redo (Ctrl+Y)",
                !open.redo.is_empty(),
            );
            clicked.redo |= redo.show(ui).clicked();
            let undo = tool(
                icons::ARROW_U_UP_LEFT,
                "Undo (Ctrl+Z)",
                !open.undo.is_empty(),
            );
            clicked.undo |= undo.show(ui).clicked();
        });
    });
}

// ------------------------------------------------------------------ the pictures

fn textures(ui: &Ui, pictures: &Pictures) -> Textures {
    let largest = ui.input(|input| input.max_texture_side) as u32;
    let load = |name: &str, picture: &image::RgbaImage, mask: &image::RgbaImage, options| {
        let (width, height) = picture.dimensions();
        let step = width.max(height).div_ceil(largest);
        // Too large for this graphics card: the preview leaves pixels out.
        let size = [(width / step) as usize, (height / step) as usize];
        let pixels = (0..size[1] as u32).flat_map(|y| {
            (0..size[0] as u32).map(move |x| {
                let [red, green, blue, _] = picture.get_pixel(x * step, y * step).0;
                // Normal maps have no holes, and can have half of the size.
                let at = (
                    x * step * mask.width() / width,
                    y * step * mask.height() / height,
                );
                let alpha = mask.get_pixel(at.0, at.1).0[3];
                Color32::from_rgba_unmultiplied(red, green, blue, alpha)
            })
        });
        let pixels = egui::ColorImage::new(size, pixels.collect());
        ui.ctx().load_texture(name, pixels, options)
    };
    let (soft, hard) = (TextureOptions::LINEAR, TextureOptions::NEAREST);
    let smooth = pictures.smooth.as_ref();
    let pixels = pictures.pixel_art.as_ref();
    let normals = match (smooth, pixels) {
        (Some(look), _) => Some(load("sprite normals", &look.normals, &look.colors, soft)),
        (None, Some(look)) => Some(load("sprite normals", &look.normals, &look.colors, hard)),
        (None, None) => None,
    };
    Textures {
        colors: smooth.map(|look| load("sprite colors", &look.colors, &look.colors, soft)),
        normals,
        pixels: pixels.map(|look| load("sprite pixels", &look.colors, &look.colors, hard)),
    }
}

/// Where a picture is in its sheet.
fn part_of(pictures: &Pictures, index: u32) -> Rect {
    let (columns, rows) = (pictures.columns as f32, pictures.rows as f32);
    let at = vec2(
        (index % pictures.columns) as f32 / columns,
        (index / pictures.columns) as f32 / rows,
    );
    Rect::from_min_size(at.to_pos2(), vec2(1.0 / columns, 1.0 / rows))
}

fn preview(
    ui: &mut Ui,
    open: &mut Open,
    progress: Option<(u32, u32)>,
    is_new: bool,
    spots: &mut Vec<(String, Rect)>,
) {
    if open.textures.is_none() {
        open.textures = open.shown.as_ref().map(|made| textures(ui, &made.pictures));
    }
    let views: &[(View, &str, &str)] = match open.recipe.looks {
        Looks::Both => &[
            (View::All, icons::SQUARES_FOUR, "All"),
            (View::Smooth, icons::IMAGE, "Smooth"),
            (View::Normals, icons::LIGHTBULB, "Normal map"),
            (View::PixelArt, icons::GRID_NINE, "Pixel art"),
        ],
        Looks::Smooth => &[
            (View::All, icons::SQUARES_FOUR, "All"),
            (View::Smooth, icons::IMAGE, "Smooth"),
            (View::Normals, icons::LIGHTBULB, "Normal map"),
        ],
        Looks::PixelArt => &[
            (View::All, icons::SQUARES_FOUR, "All"),
            (View::PixelArt, icons::GRID_NINE, "Pixel art"),
            (View::Normals, icons::LIGHTBULB, "Normal map"),
        ],
    };
    if !views.iter().any(|(view, ..)| *view == open.view) {
        open.view = View::All;
    }
    let roomy = ui.available_width() > 470.0;
    ui.horizontal(|ui| {
        widgets::group(ui, |ui| {
            for (view, icon, text) in views {
                let hint = match view {
                    View::All => "All pictures beside each other",
                    View::Smooth => "The picture with all its colors",
                    View::Normals => "Where everything faces, for 2D lights",
                    View::PixelArt => "The picture for games in pixel art",
                };
                let tool = Tool::new(icon, hint).on(open.view == *view);
                let tool = if roomy { tool.text(text) } else { tool };
                let button = tool.show(ui);
                spots.push((format!("view {text}"), button.rect));
                if button.clicked() {
                    open.view = *view;
                }
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            for (ground, icon, hint) in [
                (Ground::Squares, icons::CHECKERBOARD, "In front of squares"),
                (Ground::Sky, icons::SUN, "In front of a bright sky"),
                (Ground::Dark, icons::MOON, "In front of something dark"),
            ] {
                let tool = Tool::new(icon, hint).on(open.ground == ground);
                if tool.show(ui).clicked() {
                    open.ground = ground;
                }
            }
        });
    });
    ui.add_space(4.0);

    let room = ui.available_rect_before_wrap();
    let made = open.shown.as_ref().map(|made| &made.pictures);
    let clips = made.map_or(0, |made| made.clips.len());
    // The clips of an animation follow each other, one for each direction.
    let ways = made.map_or(1, |made| ways_of(made).len().max(1));
    open.clip = open.clip.min((clips / ways).saturating_sub(1));
    open.way = open.way.min(ways - 1);
    let facts = 20.0;
    let strip = match clips > 0 && room.height() > WITH_STRIP {
        true => STRIP + 34.0,
        false if clips > 0 => 34.0,
        false => 0.0,
    };
    let stage = room.with_max_y(room.bottom() - strip - facts);
    let painter = ui.painter().with_clip_rect(stage);
    ground_of(&painter, stage, open.ground);
    if made.is_some() {
        let id = ui.scope_id().with("stage");
        let stage = ui.interact(stage, id, Sense::drag());
        let stage = stage.on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal);
        if stage.dragged() {
            open.recipe.turn = around(open.recipe.turn + stage.drag_delta().x * 0.5);
        }
    }
    let Some(made) = made else {
        let place = egui::UiBuilder::new().max_rect(stage.shrink(12.0));
        ui.scope_builder(place, |ui| match &open.problem {
            Some(problem) => widgets::nothing(ui, icons::WARNING_CIRCLE, problem),
            None => {
                let words = "Taking the pictures… The first ones need a moment.";
                widgets::nothing(ui, icons::of_asset(AssetKind::Sprite), words);
            }
        });
        working(ui, stage, progress);
        return;
    };

    // Which picture it is now.
    let now = ui.input(|input| input.time);
    let clip = made.clips.get(open.clip * ways + open.way);
    let step = clip.map_or(0, |clip| {
        if let Some(held) = open.held {
            return held.min(clip.count - 1);
        }
        let speed = clip.pictures_per_second.max(0.1) as f64;
        let length = clip.count as f64 / speed;
        let gone = (now - open.begun).max(0.0);
        let gone = match clip.looping {
            true => gone % length,
            false => (gone % (length + REST)).min(length - 1e-6),
        };
        if clip.count > 1 {
            let wait = std::time::Duration::from_secs_f64((1.0 / speed).min(0.1));
            ui.ctx().request_repaint_after(wait);
        }
        ((gone * speed) as u32).min(clip.count - 1)
    });
    let index = clip.map_or(0, |clip| clip.first) + step;
    let part = part_of(made, index);
    let textures = open.textures.as_ref().expect("they were just loaded");
    let of = |view| match view {
        View::Smooth => (textures.colors.as_ref(), "Smooth"),
        View::Normals => (textures.normals.as_ref(), "Normal map"),
        _ => (textures.pixels.as_ref(), "Pixel art"),
    };
    let panes: Vec<(&TextureHandle, &str)> = match open.view {
        View::All => {
            let all = [View::Smooth, View::Normals, View::PixelArt].map(of);
            all.into_iter()
                .filter_map(|(texture, name)| Some((texture?, name)))
                .collect()
        }
        view => of(view)
            .0
            .map(|texture| (texture, ""))
            .into_iter()
            .collect(),
    };
    let shape = vec2(made.size.x, made.size.y);
    // Old pictures are paler until the new ones are there.
    let light = if is_new { 1.0 } else { 0.45 };
    let across = panes.len().max(1) as f32;
    for (place, (texture, name)) in panes.into_iter().enumerate() {
        let width = stage.width() / across;
        let left = stage.left() + width * place as f32;
        let pane = Rect::from_min_size(pos2(left, stage.top()), vec2(width, stage.height()));
        let label = if name.is_empty() { 0.0 } else { 22.0 };
        let inside = pane.shrink2(vec2(10.0, 10.0));
        let inside = inside.with_max_y(inside.bottom() - label);
        let mut size = shape * (inside.width() / shape.x).min(inside.height() / shape.y);
        // Whole pixels look as they do in a game.
        let own = texture.resolution_vec2() * part.size() / ui.pixels_per_point();
        if texture.name() == "sprite pixels" && size.x > own.x {
            size = own * (size.x / own.x + 0.01).floor();
        }
        let foot = inside.center() + vec2(0.0, size.y * 0.5);
        let place = Rect::from_min_size(foot - vec2(size.x * 0.5, size.y), size);
        painter.image(
            texture.id(),
            place,
            part,
            Color32::WHITE.gamma_multiply(light),
        );
        if !name.is_empty() {
            let at = pos2(pane.center().x, pane.bottom() - 9.0);
            let words = painter.layout_no_wrap(name.into(), font(11.5), Color32::WHITE);
            let back = Rect::from_center_size(
                at - vec2(0.0, words.size().y * 0.5),
                words.size() + vec2(14.0, 4.0),
            );
            painter.rect_filled(back, 8.0, Color32::from_black_alpha(150));
            painter.galley(back.min + vec2(7.0, 2.0), words, Color32::WHITE);
        }
    }
    working(ui, stage, progress);
    if let Some(problem) = &open.problem {
        let words = ui.painter().layout(
            problem.clone(),
            font(BODY),
            TEXT,
            (stage.width() - 70.0).max(60.0),
        );
        let size = words.size() + vec2(46.0, 18.0);
        let back = Rect::from_center_size(stage.center(), size);
        ui.painter().rect_filled(back, RADIUS, BAR);
        let line = Stroke::new(1.0, ERROR);
        ui.painter()
            .rect_stroke(back, RADIUS, line, StrokeKind::Inside);
        let icon = pos2(back.left() + 20.0, back.center().y);
        let warning = icons::WARNING_CIRCLE;
        ui.painter()
            .text(icon, Align2::CENTER_CENTER, warning, solid(18.0), ERROR);
        ui.painter().galley(back.min + vec2(36.0, 9.0), words, TEXT);
    }

    // Below the stage: the animations, and what is in the files.
    if let Some(clip) = clip.cloned() {
        let row = Rect::from_min_size(
            stage.left_bottom() + vec2(0.0, 6.0),
            vec2(stage.width(), widgets::SMALLER),
        );
        let sides = ways_of(made);
        let names: Vec<String> = made
            .clips
            .iter()
            .step_by(ways)
            .map(|clip| match sides.first() {
                Some(first) => clip.name.trim_end_matches(first).trim_end().to_string(),
                None => clip.name.clone(),
            })
            .collect();
        let layout = egui::Layout::left_to_right(egui::Align::Center);
        ui.scope_builder(egui::UiBuilder::new().max_rect(row).layout(layout), |ui| {
            let held = open.held.is_some();
            let (icon, hint) = match held {
                true => (icons::PLAY, "Play"),
                false => (icons::PAUSE, "Hold this picture"),
            };
            let play = Tool::new(icon, hint).raised().show(ui);
            spots.push(("play sprite".into(), play.rect));
            if play.clicked() {
                open.held = (!held).then_some(step);
                open.begun = now - step as f64 / clip.pictures_per_second.max(0.1) as f64;
            }
            for (name, hint, by) in [
                (icons::CARET_LEFT, "The picture before", clip.count - 1),
                (icons::CARET_RIGHT, "The next picture", 1),
            ] {
                if Tool::new(name, hint).show(ui).clicked() {
                    open.held = Some((step + by) % clip.count);
                }
            }
            if names.len() > 1 {
                let list = widgets::combo("clip of the preview").width(130.0);
                list.selected_text(&names[open.clip]).show_ui(ui, |ui| {
                    for (index, name) in names.iter().enumerate() {
                        if ui.selectable_label(open.clip == index, name).clicked() {
                            (open.clip, open.held, open.begun) = (index, None, now);
                        }
                    }
                });
            }
            // On narrow windows, the direction needs the place.
            if clip.count > 1 && (sides.is_empty() || ui.available_width() > 170.0) {
                let words = format!("{} of {}", step + 1, clip.count);
                ui.label(RichText::new(words).size(12.0).color(WEAK));
            }
            directions(ui, &mut open.way, &sides, spots);
        });
        if room.height() > WITH_STRIP {
            let top = row.bottom() + 4.0;
            let place = Rect::from_min_size(pos2(stage.left(), top), vec2(stage.width(), STRIP));
            let texture = textures.colors.as_ref().or(textures.pixels.as_ref());
            if let Some(chosen) = strip_of(ui, place, made, &clip, texture, step) {
                open.held = Some(chosen);
            }
        }
    }
    let at = pos2(room.left() + 2.0, room.bottom());
    let words = widgets::line(ui, &facts_of(made), font(11.5), room.width());
    let words_at = at - vec2(0.0, words.size().y);
    ui.painter().galley(words_at, words, WEAK);
}

/// The names of the directions that the pictures show, or none for just one.
fn ways_of(made: &Pictures) -> Vec<&'static str> {
    let sides = [Directions::Eight, Directions::Four].into_iter();
    let mut fits = sides.filter(|sides| {
        let count = sides.count() as usize;
        let ways: Vec<&str> = sides.ways().map(|(way, _)| way).collect();
        let mut clips = made.clips.iter().zip(ways.into_iter().cycle());
        !made.clips.is_empty()
            && made.clips.len().is_multiple_of(count)
            && clips.all(|(clip, way)| {
                clip.name
                    .strip_suffix(way)
                    .is_some_and(|name| name.is_empty() || name.ends_with(' '))
            })
    });
    let sides = fits.next().into_iter();
    sides
        .flat_map(|sides| sides.ways())
        .map(|(way, _)| way)
        .collect()
}

fn arrow_of(way: &str) -> &'static str {
    match way {
        "down" => icons::ARROW_DOWN,
        "down right" => icons::ARROW_DOWN_RIGHT,
        "right" => icons::ARROW_RIGHT,
        "up right" => icons::ARROW_UP_RIGHT,
        "up" => icons::ARROW_UP,
        "up left" => icons::ARROW_UP_LEFT,
        "left" => icons::ARROW_LEFT,
        _ => icons::ARROW_DOWN_LEFT,
    }
}

/// Buttons with arrows for the direction that is shown, or a list if there is
/// no room for them.
fn directions(ui: &mut Ui, way: &mut usize, sides: &[&str], spots: &mut Vec<(String, Rect)>) {
    if sides.is_empty() {
        return;
    }
    let row = egui::Layout::right_to_left(egui::Align::Center);
    ui.with_layout(row, |ui| {
        if ui.available_width() < sides.len() as f32 * 31.0 + 8.0 {
            let list = widgets::combo("direction of the preview").width(96.0);
            list.selected_text(sides[*way]).show_ui(ui, |ui| {
                for (index, name) in sides.iter().enumerate() {
                    ui.selectable_value(way, index, *name);
                }
            });
            return;
        }
        ui.spacing_mut().item_spacing.x = 1.0;
        for (index, name) in sides.iter().enumerate().rev() {
            let hint = format!("It looks {name}");
            let tool = Tool::new(arrow_of(name), &hint).slim().on(*way == index);
            let button = tool.show(ui);
            spots.push((format!("way {name}"), button.rect));
            if button.clicked() {
                *way = index;
            }
        }
    });
}

/// The size of a picture in numbers.
fn facts_of(made: &Pictures) -> String {
    let Vec2 { x, y } = made.size;
    let mut text = format!("{x:.2} × {y:.2} m");
    let one = |look: &real_sprites::Look| {
        let (width, height) = look.colors.dimensions();
        format!("{} × {} pixels", width / made.columns, height / made.rows)
    };
    if let Some(look) = &made.smooth {
        text += &format!("  ·  {}", one(look));
    }
    if let Some(look) = &made.pixel_art {
        text += &format!("  ·  {} in pixel art", one(look));
    }
    if made.count > 1 {
        text += &format!("  ·  {} pictures", made.count);
    }
    text
}

/// All pictures of a clip beside each other. Returns the one that was clicked.
fn strip_of(
    ui: &mut Ui,
    place: Rect,
    made: &Pictures,
    clip: &real_animation::SpriteClip,
    texture: Option<&TextureHandle>,
    now: u32,
) -> Option<u32> {
    let mut chosen = None;
    let height = place.height() - 10.0;
    let width = (height * made.size.x / made.size.y).clamp(18.0, 120.0);
    ui.scope_builder(egui::UiBuilder::new().max_rect(place), |ui| {
        egui::ScrollArea::horizontal()
            .id_salt("strip")
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                ui.horizontal(|ui| {
                    for step in 0..clip.count {
                        let size = vec2(width, height);
                        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                        let fill = match (step == now, response.hovered()) {
                            (true, _) => CHOSEN,
                            (_, true) => CARD_HOVER,
                            _ => INPUT,
                        };
                        ui.painter().rect_filled(rect, 4.0, fill);
                        if let Some(texture) = texture {
                            let part = part_of(made, clip.first + step);
                            let shape = vec2(made.size.x, made.size.y);
                            let room = rect.shrink(3.0).size();
                            let size = shape * (room.x / shape.x).min(room.y / shape.y);
                            let at = Rect::from_center_size(rect.center(), size);
                            ui.painter().image(texture.id(), at, part, Color32::WHITE);
                        }
                        if step == now {
                            let line = Stroke::new(1.5, ACCENT);
                            ui.painter()
                                .rect_stroke(rect, 4.0, line, StrokeKind::Inside);
                        }
                        if response.clicked() {
                            chosen = Some(step);
                        }
                    }
                });
            });
    });
    chosen
}

fn ground_of(painter: &egui::Painter, stage: Rect, ground: Ground) {
    let back = match ground {
        Ground::Dark => INPUT,
        Ground::Sky => Color32::from_rgb(150, 196, 226),
        Ground::Squares => Color32::from_rgb(92, 92, 98),
    };
    painter.rect_filled(stage, RADIUS, back);
    if ground != Ground::Squares {
        return;
    }
    let size = 14.0;
    let light = Color32::from_rgb(122, 122, 128);
    let (columns, rows) = (stage.width() / size, stage.height() / size);
    for y in 0..rows.ceil() as u32 {
        for x in (y % 2..columns.ceil() as u32).step_by(2) {
            let at = stage.min + vec2(x as f32, y as f32) * size;
            let square = Rect::from_min_size(at, vec2(size, size));
            painter.rect_filled(square.intersect(stage), 0.0, light);
        }
    }
}

/// A thin line at the bottom of the stage that grows.
fn working(ui: &Ui, stage: Rect, progress: Option<(u32, u32)>) {
    let Some((done, all)) = progress else {
        return;
    };
    let line = stage.with_min_y(stage.bottom() - 3.0);
    let part = match all {
        0 => 0.04,
        all => done as f32 / all as f32,
    };
    let painter = ui.painter();
    painter.rect_filled(line, 1.5, LINE);
    let done = line.with_max_x(line.left() + line.width() * part);
    painter.rect_filled(done, 1.5, ACCENT);
}

// ------------------------------------------------------------------ the settings

/// A group of settings. Its place is remembered as open or closed.
fn part(ui: &mut Ui, icon: &str, color: Color32, title: &str, content: impl FnOnce(&mut Ui)) {
    let id = egui::Id::unique(("sprite", title));
    let (is_open, _) = widgets::section(ui, id, icon, color, title, false);
    if is_open {
        widgets::settings(ui, content);
    }
}

fn shape(
    ui: &mut Ui,
    open: &mut Open,
    about: &About,
    clicked: &mut Clicked,
    spots: &mut Vec<(String, Rect)>,
) {
    let own = open.shown.as_ref().map(|made| made.pictures.own_height);
    let copy = copy_of(&open.file);
    let recipe = &mut open.recipe;
    part(ui, icons::CUBE, CYAN, "Object", |ui| {
        let is_copy = recipe.model == copy;
        if is_copy {
            let words = "The recipe keeps a copy of the object. After changes in the scene, copy \
                         it again.";
            ui.add(egui::Label::new(RichText::new(words).size(12.0).color(WEAK)).wrap());
            ui.add_space(4.0);
        }
        grid(ui, "sprite model", |ui| {
            name(ui, "Made from").on_hover_text(&recipe.model);
            let list = widgets::combo("model of the sprite").width(ui.available_width());
            let shown = match recipe.model.as_str() {
                "" => "Choose one".to_string(),
                _ if is_copy => "A scene object".to_string(),
                model => file_label(model),
            };
            list.selected_text(shown).truncate().show_ui(ui, |ui| {
                for (kind, model) in &about.sources {
                    let is_it = recipe.model == *model;
                    let (icon, color) = (icons::of_asset(*kind), icons::asset_color(*kind));
                    let label = widgets::label(icon, color, &file_label(model));
                    let entry = ui.selectable_label(is_it, label);
                    if entry.on_hover_text(model).clicked() {
                        recipe.model.clone_from(model);
                    }
                }
            });
            ui.end_row();
            if is_copy {
                name(ui, "Its copy").on_hover_text(
                    "The object is no prefab of its own, so the recipe has a copy of it. \
                     Changes in the scene show here when it is copied again. The pictures also \
                     follow the materials, models and prefabs that it is made of.",
                );
                let hint = match &about.object {
                    Some((_, name)) => format!("Take {name} as it is in the scene now"),
                    None => "Select the object in the scene first".into(),
                };
                let tool = Tool::new(icons::ARROWS_CLOCKWISE, &hint)
                    .text("Copy it again")
                    .enabled(about.object.is_some());
                let button = tool.raised().show(ui);
                spots.push(("copy again".into(), button.rect));
                if let (true, Some((id, _))) = (button.clicked(), &about.object) {
                    clicked.again = Some(*id);
                }
                ui.end_row();
            }

            name(ui, "Turned")
                .on_hover_text("Which side of it is seen. Dragging the picture turns it too.");
            ui.horizontal(|ui| {
                let field = DragValue::new(&mut recipe.turn).suffix("°").speed(1.0);
                number(ui, field.range(-360.0..=360.0).max_decimals(1));
                for (icon, hint, by) in [
                    (icons::ARROW_CLOCKWISE, "A quarter to the left", -90.0),
                    (
                        icons::ARROW_COUNTER_CLOCKWISE,
                        "A quarter to the right",
                        90.0,
                    ),
                ] {
                    let button = Tool::new(icon, hint).show(ui);
                    spots.push((format!("quarter {by}"), button.rect));
                    if button.clicked() {
                        recipe.turn = around(recipe.turn + by);
                    }
                }
            });
            ui.end_row();

            name(ui, "Seen from").on_hover_text("Where the camera of the game is");
            let views = [
                (0.0, "Side", "For games that are seen from the side"),
                (
                    ANGLE,
                    "Angle",
                    "For games that look down at an angle, such as most adventures",
                ),
                (90.0, "Above", "For games that look straight down"),
            ];
            let width = (ui.available_width() - 4.0) / 3.0 - 2.0;
            widgets::group(ui, |ui| {
                for (tilt, text, hint) in views {
                    let tool = Tool::new("", hint).text(text).wide(width);
                    let button = tool.on(recipe.tilt == tilt).show(ui);
                    spots.push((format!("seen {text}"), button.rect));
                    if button.clicked() {
                        recipe.tilt = tilt;
                    }
                }
            });
            ui.end_row();
            name(ui, "From above").on_hover_text(
                "0 is from the side, 90 straight from above, and 30 to 45 is usual for games \
                 that look down at an angle",
            );
            ui.add(
                egui::Slider::new(&mut recipe.tilt, 0.0..=90.0)
                    .suffix("°")
                    .max_decimals(0),
            );
            ui.end_row();

            name(ui, "Height").on_hover_text("How tall it is in the game");
            ui.horizontal(|ui| {
                let own = own.unwrap_or(1.0);
                let before = match recipe.height {
                    height if height > 0.0 => height,
                    _ => own,
                };
                let mut height = before;
                let field = DragValue::new(&mut height).suffix(" m").speed(0.02);
                let changed = number(ui, field.range(0.05..=200.0).max_decimals(2));
                // An object can be smaller than the field allows.
                if changed && before >= 0.05 {
                    recipe.height = height;
                }
                let back = icons::ARROW_COUNTER_CLOCKWISE;
                let hint = "As tall as it is in 3D";
                let tool = Tool::new(back, hint).enabled(recipe.height > 0.0);
                if tool.show(ui).clicked() {
                    recipe.height = 0.0;
                }
            });
            ui.end_row();

            name(ui, "Cut off").on_hover_text(
                "How much is missing at the bottom, such as a bush without its trunk",
            );
            let mut cut = recipe.cut * 100.0;
            let slider = egui::Slider::new(&mut cut, 0.0..=95.0).max_decimals(0);
            if ui.add(slider.suffix("%")).changed() {
                recipe.cut = cut / 100.0;
            }
            ui.end_row();
        });
    });
}

/// The same angle between -180 and 180 degrees.
fn around(degrees: f32) -> f32 {
    180.0 - (180.0 - degrees).rem_euclid(360.0)
}

/// Buttons for one of a few choices, over the whole width.
fn segments<T: PartialEq + Copy>(
    ui: &mut Ui,
    chosen: &mut T,
    spots: &mut Vec<(String, Rect)>,
    all: &[(T, &str, &str, &str)],
) -> bool {
    let mut changed = false;
    let width = (ui.available_width() - 4.0) / all.len() as f32 - 2.0;
    widgets::group(ui, |ui| {
        for (value, icon, text, hint) in all {
            let on = chosen == value;
            let icon = if width > 92.0 { icon } else { "" };
            let button = Tool::new(icon, hint).text(text).wide(width).on(on).show(ui);
            spots.push((format!("choice {text}"), button.rect));
            if button.clicked() && !on {
                *chosen = *value;
                changed = true;
            }
        }
    });
    changed
}

fn movement(
    ui: &mut Ui,
    open: &mut Open,
    animations: &[(String, f32)],
    spots: &mut Vec<(String, Rect)>,
) {
    let count = open.recipe.count();
    let title = match count {
        1 => "Movement: 1 picture".to_string(),
        count => format!("Movement: {count} pictures"),
    };
    let id = egui::Id::unique(("sprite", "movement"));
    let color = if count > MOST_PICTURES { ERROR } else { PINK };
    let icon = icons::PERSON_SIMPLE_RUN;
    if !widgets::section(ui, id, icon, color, &title, false).0 {
        return;
    }
    widgets::settings(ui, |ui| {
        let mut kind = match open.recipe.show {
            Show::Still => 0,
            Show::Turn { .. } => 1,
            Show::Animations(_) => 2,
        };
        let changed = segments(
            ui,
            &mut kind,
            spots,
            &[
                (0, icons::CUBE, "Still", "One picture"),
                (
                    1,
                    icons::ARROWS_CLOCKWISE,
                    "Turning",
                    "It turns around once, such as a coin",
                ),
                (
                    2,
                    icons::PERSON_SIMPLE_RUN,
                    "Animated",
                    "With its animations",
                ),
            ],
        );
        if changed {
            open.recipe.show = match kind {
                0 => Show::Still,
                1 => Show::Turn {
                    pictures: 8,
                    pictures_per_second: 10.0,
                },
                _ => {
                    let mut takes = first_takes(animations);
                    if let (true, Some((name, seconds))) = (takes.is_empty(), animations.first()) {
                        takes.push(first_take(name, *seconds));
                    }
                    Show::Animations(takes)
                }
            };
            (open.clip, open.held, open.detailed) = (0, None, None);
        }
        ui.add_space(6.0);
        if kind != 1 {
            sides(ui, open, spots);
        }
        match &mut open.recipe.show {
            Show::Still => {
                if animations.iter().any(|(name, _)| !is_own_movement(name)) {
                    let hint = "It stands as it does in a scene. For a moment of an \
                                animation, choose Animated with one picture.";
                    ui.add(egui::Label::new(RichText::new(hint).color(WEAK)).wrap());
                }
            }
            Show::Turn {
                pictures,
                pictures_per_second,
            } => grid(ui, "sprite turn", |ui| {
                name(ui, "Pictures");
                number(ui, DragValue::new(pictures).range(2..=64).speed(0.1));
                ui.end_row();
                name(ui, "Each second");
                let field = DragValue::new(pictures_per_second).range(0.5..=60.0);
                number(ui, field.speed(0.1).max_decimals(1));
                ui.end_row();
            }),
            Show::Animations(takes) => {
                let detailed = &mut open.detailed;
                let mut remove = None;
                ui.spacing_mut().item_spacing.y = 5.0;
                for (index, take) in takes.iter_mut().enumerate() {
                    ui.push_id(index, |ui| {
                        if take_row(ui, index, take, animations, detailed, spots) {
                            remove = Some(index);
                        }
                    });
                }
                if let Some(index) = remove {
                    takes.remove(index);
                    *detailed = None;
                }
                if animations.is_empty() {
                    let hint = "It has no animations. Choose Still or Turning.";
                    ui.add(egui::Label::new(RichText::new(hint).color(WARN)).wrap());
                    return;
                }
                ui.add_space(4.0);
                let add = Tool::new(icons::PLUS, "Another animation, or how it moves by itself")
                    .text("Add animation")
                    .color(GOOD)
                    .raised();
                add.menu(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(260.0)
                        .show(ui, |ui| {
                            for (animation, seconds) in animations {
                                let text = format!("{animation} ({seconds:.1} s)");
                                let icon = match is_own_movement(animation) {
                                    true => icons::WIND,
                                    false => icons::FILM_STRIP,
                                };
                                let entry = widgets::entry_with(ui, icon, PINK, &text, "", true);
                                if entry.on_hover_text(hint_of(animation)).clicked() {
                                    let mut take = first_take(animation, *seconds);
                                    let taken =
                                        |name: &str| takes.iter().any(|take| take.label() == name);
                                    if taken(animation) {
                                        let names = (2..).map(|n| format!("{animation} {n}"));
                                        take.name = names
                                            .into_iter()
                                            .find(|name| !taken(name))
                                            .unwrap_or_default();
                                    }
                                    takes.push(take);
                                }
                            }
                        });
                });
            }
        }
    });
}

fn hint_of(animation: &str) -> &'static str {
    match animation {
        AHEAD => "It moves to where it looks, so wheels roll and propellers turn",
        WAITING => "What moves by itself, such as leaves in the wind or a ship on the waves",
        _ => "An animation of its model",
    }
}

/// From how many sides it is shown.
fn sides(ui: &mut Ui, open: &mut Open, spots: &mut Vec<(String, Rect)>) {
    let recipe = &mut open.recipe;
    let before = recipe.directions;
    let hint = "Down is how it stands now, so it should look at you";
    let changed = segments(
        ui,
        &mut recipe.directions,
        spots,
        &[
            (Directions::One, "", "1 side", "Only the side that is seen"),
            (
                Directions::Four,
                "",
                "4 sides",
                "Down, right, up and left, for games that are seen from above",
            ),
            (Directions::Eight, "", "8 sides", "Also those between"),
        ],
    );
    if changed {
        if before == Directions::One && recipe.tilt == 0.0 {
            recipe.tilt = ANGLE;
        }
        (open.way, open.held) = (0, None);
    }
    if recipe.directions != Directions::One {
        ui.add_space(3.0);
        let words = format!("{hint}. Scripts choose one with play_toward.");
        ui.add(egui::Label::new(RichText::new(words).size(12.0).color(WEAK)).wrap());
    }
    ui.add_space(6.0);
}

/// One animation: what it is, how many pictures it has, and whether it repeats.
/// Its other settings are below when it is open. Returns whether to remove it.
fn take_row(
    ui: &mut Ui,
    index: usize,
    take: &mut Take,
    animations: &[(String, f32)],
    detailed: &mut Option<usize>,
    spots: &mut Vec<(String, Rect)>,
) -> bool {
    let is_open = *detailed == Some(index);
    let mut remove = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let caret = match is_open {
            true => icons::CARET_DOWN,
            false => icons::CARET_RIGHT,
        };
        let more = Tool::new(caret, "Name, part and speed").slim().color(WEAK);
        let more = more.show(ui);
        spots.push((format!("more {index}"), more.rect));
        if more.clicked() {
            *detailed = (!is_open).then_some(index);
        }
        let known = animations.iter().any(|(name, _)| *name == take.animation);
        let list = widgets::combo("animation").width(ui.available_width() - 118.0);
        let color = if known { TEXT } else { ERROR };
        let shown = RichText::new(take.animation.as_str()).color(color);
        list.selected_text(shown).truncate().show_ui(ui, |ui| {
            for (name, _) in animations {
                ui.selectable_value(&mut take.animation, name.clone(), name);
            }
        });
        let field = DragValue::new(&mut take.pictures).range(1..=64).speed(0.1);
        let size = [38.0, ui.spacing().interact_size.y];
        ui.add_sized(size, field)
            .on_hover_text("How many pictures it has");
        let hint = match take.looping {
            true => "Begins again at its end",
            false => "Stays at its last picture",
        };
        let icon = icons::REPEAT;
        let repeat = Tool::new(icon, hint).slim().on(take.looping);
        if repeat.show(ui).clicked() {
            take.looping = !take.looping;
        }
        let bin = Tool::new(icons::TRASH, "Remove this animation")
            .slim()
            .color(GRAY);
        remove = bin.show(ui).clicked();
    });
    if is_open {
        ui.indent("details", |ui| {
            grid(ui, "details", |ui| {
                name(ui, "Name").on_hover_text("What scripts call it");
                let field = egui::TextEdit::singleline(&mut take.name).hint_text(&*take.animation);
                ui.add(field.desired_width(ui.available_width() - 8.0));
                ui.end_row();
                name(ui, "Part").on_hover_text(
                    "Which part of the animation is shown. One picture shows the first moment.",
                );
                ui.horizontal(|ui| {
                    let mut ends = [take.from * 100.0, take.to * 100.0];
                    let mut changed = false;
                    for (end, value) in ends.iter_mut().enumerate() {
                        if end == 1 {
                            ui.label(RichText::new("to").color(WEAK));
                        }
                        let field = DragValue::new(value).range(0.0..=100.0).suffix("%");
                        let field = field.max_decimals(0).speed(0.5);
                        changed |= ui.add_sized([50.0, 22.0], field).changed();
                    }
                    if changed {
                        take.from = ends[0].min(ends[1]) / 100.0;
                        take.to = ends[1].max(ends[0]) / 100.0;
                    }
                });
                ui.end_row();
                name(ui, "Speed").on_hover_text("1 is as fast as it moves in 3D");
                let field = DragValue::new(&mut take.speed)
                    .range(0.05..=10.0)
                    .prefix("×");
                number(ui, field.speed(0.01).max_decimals(2));
                ui.end_row();
            });
        });
    }
    remove
}

fn look(
    ui: &mut Ui,
    open: &mut Open,
    palettes: &Palettes,
    clicked: &mut Clicked,
    spots: &mut Vec<(String, Rect)>,
) {
    let shown = open.shown.as_ref();
    let can_keep = shown.is_some_and(|shown| shown.pictures.pixel_art.is_some());
    let recipe = &mut open.recipe;
    part(ui, icons::PALETTE, GREEN, "Look", |ui| {
        segments(
            ui,
            &mut recipe.looks,
            spots,
            &[
                (
                    Looks::Both,
                    icons::IMAGES,
                    "Both",
                    "A smooth picture, and one in pixel art",
                ),
                (
                    Looks::Smooth,
                    icons::IMAGE,
                    "Smooth",
                    "Only the smooth picture",
                ),
                (
                    Looks::PixelArt,
                    icons::GRID_NINE,
                    "Pixel art",
                    "Only pixel art",
                ),
            ],
        );
        ui.add_space(6.0);
        grid(ui, "sprite look", |ui| {
            if recipe.looks != Looks::PixelArt {
                name(ui, "Pixels per meter").on_hover_text("How sharp the smooth picture is");
                number(
                    ui,
                    DragValue::new(&mut recipe.pixels_per_meter).range(8..=512),
                );
                ui.end_row();
            }
            name(ui, "Tint").on_hover_text("Colors everything");
            ui.horizontal(|ui| {
                let byte = |part: f32| (part * 255.0).round().clamp(0.0, 255.0) as u8;
                let mut color = recipe.tint.to_array().map(byte);
                if ui.color_edit_button_srgb(&mut color).changed() {
                    recipe.tint = Vec3::from(color.map(|part| part as f32 / 255.0));
                }
                let back = icons::ARROW_COUNTER_CLOCKWISE;
                let tool = Tool::new(back, "No tint").enabled(recipe.tint != Vec3::ONE);
                if tool.show(ui).clicked() {
                    recipe.tint = Vec3::ONE;
                }
            });
            ui.end_row();
            name(ui, "Painted light").on_hover_text(
                "How much light and shadow is part of the picture. With 0, only the 2D lights of \
                 the game give it shape.",
            );
            let mut shade = recipe.shade * 100.0;
            let slider = egui::Slider::new(&mut shade, 0.0..=100.0).max_decimals(0);
            if ui.add(slider.suffix("%")).changed() {
                recipe.shade = shade / 100.0;
            }
            ui.end_row();
        });
    });
    if recipe.looks == Looks::Smooth {
        return;
    }
    let art = &mut recipe.pixel_art;
    part(ui, icons::GRID_NINE, PURPLE, "Pixel art", |ui| {
        grid(ui, "sprite pixels", |ui| {
            name(ui, "Pixels per meter").on_hover_text(
                "All sprites of a game should have the same, or their pixels differ in size",
            );
            number(
                ui,
                DragValue::new(&mut art.pixels_per_meter)
                    .range(4..=128)
                    .speed(0.1),
            );
            ui.end_row();
            name(ui, "Palette").on_hover_text(
                "The colors that it may have. With the same palette, all sprites of a game fit \
                 together.",
            );
            let list = ui.scope(|ui| colors::choose(ui, art, palettes, can_keep, spots));
            spots.push(("palette".into(), list.response.rect));
            if list.inner.is_some() {
                clicked.wish = list.inner;
            }
            ui.end_row();
            if art.palette == Palette::Automatic {
                name(ui, "Colors").on_hover_text("How many all its pictures have together");
                ui.add(egui::Slider::new(&mut art.colors, 2..=64));
            } else {
                name(ui, "");
                ui.vertical(|ui| colors::swatches(ui, art, palettes));
            }
            ui.end_row();
            name(ui, "Mix colors").on_hover_text(
                "Dithering: two colors take turns where the palette has none between them. Use \
                 it with few colors.",
            );
            let ways = [
                (Dither::Off, "Off", "Every pixel gets the closest color"),
                (
                    Dither::Checks,
                    "Chess board",
                    "Every second pixel, as old games did",
                ),
                (
                    Dither::Pattern,
                    "Pattern",
                    "A regular pattern with many steps",
                ),
                (
                    Dither::Scattered,
                    "Scattered",
                    "Softest for a single picture. In animations it flickers",
                ),
            ];
            let now = ways.iter().find(|(way, ..)| *way == art.dither);
            let list = widgets::combo("dither").width(ui.available_width());
            let list = list.selected_text(now.map_or("", |(_, text, _)| text));
            let list = list.show_ui(ui, |ui| {
                for (way, text, hint) in ways {
                    let entry = ui.selectable_value(&mut art.dither, way, text);
                    spots.push((format!("mix {text}"), entry.rect));
                    entry.on_hover_text(hint);
                }
            });
            spots.push(("mix colors".into(), list.response.rect));
            ui.end_row();
            if art.dither != Dither::Off {
                name(ui, "How much");
                let mut much = art.dithering * 100.0;
                let slider = egui::Slider::new(&mut much, 0.0..=100.0).max_decimals(0);
                if ui.add(slider.suffix("%")).changed() {
                    art.dithering = much / 100.0;
                }
                ui.end_row();
            }
            name(ui, "Brighter");
            ui.add(egui::Slider::new(&mut art.brightness, -0.3..=0.3).max_decimals(2));
            ui.end_row();
            name(ui, "Calm").on_hover_text(
                "Takes away single pixels that hardly differ from those around them, or that \
                 float alone",
            );
            let calm = widgets::check(ui, &mut art.calm);
            spots.push(("calm".into(), calm.rect));
            ui.end_row();
            name(ui, "Dark line around");
            ui.horizontal(|ui| {
                widgets::check(ui, &mut art.outline);
                let back = icons::ARROW_COUNTER_CLOCKWISE;
                let changed = *art != PixelArt::default();
                let tool = Tool::new(back, "All of these as at first").enabled(changed);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if tool.show(ui).clicked() {
                        *art = PixelArt::default();
                    }
                });
            });
            ui.end_row();
        });
    });
}

// -------------------------------------------------------------------- the bottom

#[allow(clippy::too_many_arguments)]
fn bottom(
    ui: &mut Ui,
    open: &mut Open,
    state: &State,
    progress: Option<(u32, u32)>,
    playing: bool,
    narrow: bool,
    clicked: &mut Clicked,
    spots: &mut Vec<(String, Rect)>,
) {
    let row = egui::Layout::left_to_right(egui::Align::Center);
    let right = egui::Layout::right_to_left(egui::Align::Center);
    let size = vec2(ui.available_width(), 34.0);
    if !open.in_the_way.is_empty() {
        let files = open.in_the_way.join(", ");
        let words = format!("The recipe did not make {files} like this. Replace it?");
        ui.allocate_ui_with_layout(size, right, |ui| {
            if widgets::secondary(ui, "", "Cancel").clicked() {
                open.in_the_way.clear();
                open.wants = None;
                open.recipe.by_itself = false;
            }
            let replace = widgets::primary(ui, icons::ARROWS_CLOCKWISE, "Replace", true);
            spots.push(("replace images".into(), replace.rect));
            clicked.replace = replace.clicked();
            widgets::status(ui, icons::WARNING, WARN, &words, &files);
        });
        return;
    }
    let (icon, color, words) = match (&open.news, &open.problem, progress, state) {
        (_, Some(_), ..) => {
            let words = "There are no pictures of the last change.";
            (icons::WARNING_CIRCLE, ERROR, words.into())
        }
        (Some(Err(problem)), ..) => (icons::WARNING_CIRCLE, ERROR, problem.clone()),
        (_, _, Some((_, 0)), _) => (icons::CAMERA, ACCENT, "Getting ready…".into()),
        (_, _, Some((done, all)), _) => {
            let words = format!("Picture {} of {all}…", (done + 1).min(all));
            (icons::CAMERA, ACCENT, words)
        }
        (Some(Ok(news)), ..) => (icons::CHECK_CIRCLE, GOOD, news.clone()),
        (.., State::Fresh) => {
            let words = "The images of the project are up to date.";
            (icons::CHECK_CIRCLE, GOOD, words.into())
        }
        (.., State::New) => {
            let words = "The project does not have these pictures yet.";
            (icons::CIRCLE_DASHED, WEAK, words.into())
        }
        (.., State::Outdated) => {
            let words = "The images of the project are older than this.";
            (icons::CLOCK_COUNTER_CLOCKWISE, WARN, words.into())
        }
        (.., State::Broken(problem)) => (icons::WARNING_CIRCLE, ERROR, problem.clone()),
    };
    let mut buttons = |ui: &mut Ui, open: &mut Open, spots: &mut Vec<(String, Rect)>| {
        let can = open.problem.is_none() && open.wants.is_none();
        let make = can && *state != State::Fresh;
        let button = widgets::primary(ui, icons::CAMERA, "Make images", make);
        spots.push(("make images".into(), button.rect));
        let hint = format!(
            "Writes {}.png and those that belong to it into the project",
            SpriteRecipe::images_of(&open.file)
        );
        clicked.make = button.on_hover_text(hint).clicked();
        if let Some((_, name)) = &open.object {
            let hint = format!(
                "The sprite stands where {name} is in the scene, as large as it is, and faces \
                 the camera of a 2D game. Undo brings the 3D object back."
            );
            ui.add_enabled_ui(can && !playing, |ui| {
                let button = widgets::secondary(ui, icons::SWAP, "Put in its place");
                spots.push(("put in its place".into(), button.rect));
                let button = button.on_disabled_hover_text("Stop the game first");
                clicked.in_place = button.on_hover_text(hint).clicked();
            });
            let hint = "Put the sprite into the scene, where the camera looks";
            let tool = Tool::new(icons::PLUS_CIRCLE, hint).raised();
            let button = tool.enabled(can && !playing).show(ui);
            spots.push(("place sprite".into(), button.rect));
            clicked.place = button.clicked();
            return;
        }
        ui.add_enabled_ui(can && !playing, |ui| {
            let button = widgets::secondary(ui, icons::PLUS_CIRCLE, "Put into the scene");
            spots.push(("place sprite".into(), button.rect));
            let button = button.on_disabled_hover_text("Stop the game first");
            clicked.place = button.clicked();
        });
    };
    let itself = |ui: &mut Ui, open: &mut Open, spots: &mut Vec<(String, Rect)>, short: bool| {
        let hint = "Makes the images again whenever the object or this recipe changes, also when \
                    this window is closed";
        let on = open.recipe.by_itself;
        let tool = Tool::new(icons::ARROWS_CLOCKWISE, hint)
            .text(if short { "" } else { "Automatic" })
            .on(on);
        let button = tool.raised().show(ui);
        spots.push(("by itself".into(), button.rect));
        if button.clicked() {
            open.recipe.by_itself = !on;
        }
    };
    if narrow {
        ui.allocate_ui_with_layout(vec2(size.x, 26.0), row, |ui| {
            widgets::status(ui, icon, color, &words, &words);
        });
        ui.add_space(6.0);
        ui.allocate_ui_with_layout(size, right, |ui| {
            buttons(ui, open, spots);
            let room = ui.available_width();
            if room > 30.0 {
                itself(ui, open, spots, room < 110.0);
            }
        });
    } else {
        ui.allocate_ui_with_layout(size, right, |ui| {
            buttons(ui, open, spots);
            itself(ui, open, spots, false);
            widgets::status(ui, icon, color, &words, &words);
        });
    }
}
