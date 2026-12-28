//! The window for a sprite: its pictures on one side, what makes them on the
//! other.

mod choose;
mod preview;
mod settings;

use choose::model_page;
use preview::{preview, AROUND};
use settings::{look, movement, shape};

use egui::{vec2, Key, KeyboardShortcut, Modifiers, Rect, RichText, Sense, TextureHandle, Ui};
use real_runtime::AssetKind;
use real_sprites::SpriteRecipe;

use super::colors::Wish;
use super::{copy_of, Finished, Job, Purpose, Refused, State};
use crate::document::Id;
use crate::icons;
use crate::theme::*;
use crate::widgets::{self, Tool};
use crate::workspace::{file_label, Workspace};

/// The window takes this much room if there is as much.
const LARGEST: egui::Vec2 = vec2(1500.0, 940.0);
/// Below this width, the settings are below the pictures.
const SIDE_BY_SIDE: f32 = 700.0;
const SETTINGS: f32 = 344.0;
const UNDO_STEPS: usize = 200;
/// What does not repeat begins again after this many seconds.
const REST: f64 = 0.7;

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
    /// The project is a 3D world, where the camera chooses the side that is shown.
    in_3d: bool,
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
    /// From where fake 3D is looked at: around and from above, in degrees.
    from: egui::Vec2,
    /// The picture of the clip that is held still.
    held: Option<u32>,
    begun: f64,
    /// The animation whose details are open.
    detailed: Option<usize>,
}

impl Open {
    pub fn new(file: &str, recipe: SpriteRecipe, in_3d: bool) -> Self {
        Self {
            file: file.into(),
            object: None,
            in_3d,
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
            from: vec2(30.0, 20.0),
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
                        self.sprites.open =
                            Some(Open::new(&file, recipe, !self.project.settings.two_d));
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
            let faces = match open.recipe.views {
                Some(_) => "looks the same from all around",
                None if open.in_3d => "turns to the camera",
                None => "faces the camera of a 2D game",
            };
            let hint = format!(
                "The sprite stands where {name} is in the scene, as large as it is, and {faces}. \
                 Undo brings the 3D object back."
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
