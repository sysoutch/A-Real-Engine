//! What shows while a project opens: its picture, its name and how far it is.
//! The files are read in slices between the frames, so that the window goes on
//! drawing and answering.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui::{pos2, vec2, Align2, Color32, Rect, Sense, TextureHandle};
use image::RgbaImage;
use real_engine::app::App;
use real_runtime::{AssetKind, Project};

use crate::hub::widgets::{button, Weight};
use crate::icons;
use crate::library::fetch::Job;
use crate::live::Live;
use crate::logo;
use crate::templates::starters::{self, Starter};
use crate::templates::{self, Recipe};
use crate::theme::{self, ACCENT, FAINT, GAPS, LINE, TEXT, WEAK};
use crate::widgets;
use crate::workspace::Workspace;

/// How long files are read before the next frame is drawn.
const SLICE: Duration = Duration::from_millis(12);
const GLANCE: Duration = Duration::from_millis(4);
/// What a file costs besides its size.
const EVERY_FILE: u64 = 20_000;
/// Frames that are drawn behind the picture before it goes. The first one
/// makes everything that the graphics card needs.
const BEHIND: u32 = 3;
/// Seconds that it takes to go.
const GOES: f32 = 0.22;
/// How far the bar is when all files are read. The rest is the scene.
const FILES: f32 = 0.9;
const ALMOST: f32 = 0.96;
/// How far it is when a starter was downloaded, which mostly takes longest.
const DOWNLOAD: f32 = 0.6;
/// Room for the button below the bar while something is downloaded.
const CANCEL: egui::Vec2 = vec2(120.0, 34.0);

/// Its width: a share of the window, and the least and most points.
const PICTURE: f32 = 0.38;
const PICTURE_LEAST: f32 = 480.0;
const PICTURE_MOST: f32 = 860.0;
const PICTURE_SHAPE: f32 = 9.0 / 16.0;
const BAR: f32 = 4.0;
/// The picture behind everything is so small that it is only soft colors.
const SOFT: (u32, u32) = (48, 27);
const SOFT_BLUR: f32 = 2.2;
const DIM: u8 = 70;

enum Stage {
    /// Downloads what the new project is made of.
    Fetch(Box<Recipe>, &'static Starter, Job<()>),
    /// Makes the files of a new project first.
    Make(Box<Recipe>),
    Read,
    Files(Box<Reading>),
    /// The scene is there, and drawn behind the picture.
    Behind(u32),
    Goes(f32),
}

struct Reading {
    project: Project,
    live: Live,
    files: Vec<(AssetKind, String, u64)>,
    next: usize,
}

pub struct Opening {
    pub folder: PathBuf,
    /// The project was just made from a preset.
    pub made: bool,
    name: String,
    stage: Stage,
    /// The share that the download took.
    before: f32,
    /// The user does not want to wait for the download.
    pub is_cancelled: bool,
    /// Where the button for that is.
    pub cancel: Option<Rect>,
    /// From 0 to 1, and what the bar shows, which follows.
    share: f32,
    shown: f32,
    words: &'static str,
    file: String,
    picture: Option<RgbaImage>,
    textures: Option<[TextureHandle; 2]>,
    /// The graphics card is not ready to draw the scene behind it.
    pub waits: bool,
    /// Stays as it is, for pictures of it.
    pub held: bool,
}

const MAKING: &str = "Making the project";

fn words(kind: AssetKind) -> &'static str {
    match kind {
        AssetKind::Scene => "Reading scenes",
        AssetKind::Prefab => "Reading prefabs",
        AssetKind::Material => "Reading materials",
        AssetKind::Image => "Loading images",
        AssetKind::Model => "Loading models",
        AssetKind::Sound => "Loading sounds",
        AssetKind::Script => "Reading scripts",
        AssetKind::Shader => "Reading shaders",
        AssetKind::Font => "Loading fonts",
        AssetKind::Geometry => "Reading geometry nodes",
        AssetKind::Terrain => "Loading ground",
        AssetKind::Light => "Loading light",
        AssetKind::Tileset | AssetKind::Tilemap => "Loading levels",
        AssetKind::Sprite => "Reading sprites",
        AssetKind::Texture => "Reading textures",
        AssetKind::Input => "Reading input",
    }
}

impl Opening {
    /// With a `recipe`, the project is made first.
    pub fn new(folder: &Path, recipe: Option<&Recipe>, picture: Option<RgbaImage>) -> Self {
        let name = match recipe {
            Some(recipe) => recipe.name.clone(),
            None => {
                let name = folder.file_name().unwrap_or(folder.as_os_str());
                name.to_string_lossy().into_owned()
            }
        };
        let download = recipe.and_then(|recipe| {
            let starter = starters::of(recipe)?;
            (!starter.is_here()).then_some((recipe, starter))
        });
        Self {
            folder: folder.into(),
            made: recipe.is_some(),
            name,
            stage: match (download, recipe) {
                (Some((recipe, starter)), _) => {
                    Stage::Fetch(Box::new(recipe.clone()), starter, starter.fetch())
                }
                (None, Some(recipe)) => Stage::Make(Box::new(recipe.clone())),
                (None, None) => Stage::Read,
            },
            before: if download.is_some() { DOWNLOAD } else { 0.0 },
            is_cancelled: false,
            cancel: None,
            share: 0.0,
            shown: 0.0,
            words: match recipe {
                Some(_) if download.is_some() => "Downloading the project",
                Some(_) => MAKING,
                None => "Opening the project",
            },
            file: String::new(),
            picture,
            textures: None,
            waits: false,
            held: false,
        }
    }

    /// Whether files are still being read.
    pub fn is_reading(&self) -> bool {
        !matches!(self.stage, Stage::Behind(_) | Stage::Goes(_))
    }

    /// Whether the project is drawn behind the picture. That begins one frame
    /// after everything is read, because the first time takes a moment, and the
    /// words on the screen should say why.
    pub fn shows_project(&self) -> bool {
        match self.stage {
            Stage::Behind(frames) => frames < BEHIND,
            Stage::Goes(_) => true,
            _ => false,
        }
    }

    /// How far it is, from 0 to 1.
    pub fn share(&self) -> f32 {
        self.share
    }

    pub fn is_fading(&self) -> bool {
        matches!(self.stage, Stage::Goes(_))
    }

    /// Whether it is over, and nothing of it shows any more.
    pub fn is_over(&self) -> bool {
        matches!(self.stage, Stage::Goes(left) if left <= 0.0)
    }

    /// Goes on until the time is up. Gives the project once it is open.
    pub fn go_on(
        &mut self,
        setup: fn(&mut App),
        quiet: bool,
        in_one_go: bool,
    ) -> Option<Result<Workspace, String>> {
        if self.held {
            return None;
        }
        let start = Instant::now();
        loop {
            match self.step(setup, quiet) {
                Ok(None) if in_one_go || start.elapsed() < SLICE => {}
                Ok(None) => return None,
                Ok(Some(workspace)) => return Some(Ok(*workspace)),
                Err(problem) => return Some(Err(problem)),
            }
        }
    }

    fn step(&mut self, setup: fn(&mut App), quiet: bool) -> Result<Option<Box<Workspace>>, String> {
        match &mut self.stage {
            Stage::Fetch(recipe, starter, job) => match job.result() {
                Some(Err(problem)) => return Err(starters::in_words(&problem)),
                Some(Ok(())) => {
                    self.stage = Stage::Make(recipe.clone());
                    self.share = self.before;
                    self.words = MAKING;
                    self.file.clear();
                }
                None => {
                    let (have, all) = (job.have(), starter.bytes());
                    self.share = have as f32 / all.max(1) as f32 * self.before;
                    self.file = format!("{} of {}", starters::size(have), starters::size(all));
                    std::thread::sleep(GLANCE);
                }
            },
            Stage::Make(recipe) => {
                templates::create(&self.folder, recipe)?;
                self.stage = Stage::Read;
            }
            Stage::Read => {
                let project = Project::load(&self.folder)?;
                self.name = project.settings.name.clone();
                let with_size = |(kind, name): (AssetKind, String)| {
                    let size = std::fs::metadata(project.path(&name));
                    let size = size.map_or(0, |file| file.len());
                    (kind, name, size + EVERY_FILE)
                };
                self.stage = Stage::Files(Box::new(Reading {
                    files: project.assets().into_iter().map(with_size).collect(),
                    live: Live::new(setup),
                    project,
                    next: 0,
                }));
            }
            Stage::Files(reading) => {
                let Reading {
                    project,
                    live,
                    files,
                    next,
                } = &mut **reading;
                if let Some((kind, name, _)) = files.get(*next) {
                    if let Err(error) = project.load_asset(&mut live.app.world, *kind, name) {
                        log::error!("{name}: {error}");
                    }
                    *next += 1;
                    let sum = |files: &[(AssetKind, String, u64)]| {
                        files.iter().map(|(.., size)| *size).sum::<u64>() as f32
                    };
                    self.share = sum(&files[..*next]) / sum(files) * FILES;
                    self.share = self.before + (1.0 - self.before) * self.share;
                    match files.get(*next) {
                        Some((kind, name, _)) => {
                            self.words = words(*kind);
                            self.file = name.rsplit('/').next().unwrap_or(name).into();
                        }
                        None => {
                            self.words = "Building the scene";
                            self.file.clear();
                        }
                    }
                    return Ok(None);
                }
                let Stage::Files(reading) =
                    std::mem::replace(&mut self.stage, Stage::Behind(BEHIND))
                else {
                    unreachable!("it was just looked at");
                };
                let Reading {
                    project, mut live, ..
                } = *reading;
                project.finish_assets(&mut live.app.world);
                let workspace = Workspace::with(project, live, setup, quiet)?;
                self.words = "Preparing the graphics card";
                self.share = ALMOST;
                return Ok(Some(Box::new(workspace)));
            }
            Stage::Behind(_) | Stage::Goes(_) => {}
        }
        Ok(None)
    }

    /// Draws it over the whole window.
    pub fn ui(&mut self, context: &egui::Context, hue: u16, delta: f32) {
        let clear = match &mut self.stage {
            _ if self.held => 1.0,
            Stage::Behind(_) if self.waits => 1.0,
            Stage::Behind(0) => {
                self.stage = Stage::Goes(GOES);
                1.0
            }
            Stage::Behind(frames) => {
                *frames -= 1;
                1.0
            }
            Stage::Goes(left) => {
                // The first frames of a scene take long, which must not eat
                // up the whole fade.
                *left -= delta.min(GOES * 0.2);
                (*left / GOES).clamp(0.0, 1.0)
            }
            _ => 1.0,
        };
        self.shown += (self.share - self.shown) * (delta * 14.0).min(1.0);
        if matches!(self.stage, Stage::Behind(_)) {
            // No time to follow: the next frame takes long.
            self.shown = self.share;
        } else if self.is_fading() {
            self.shown = 1.0;
        }
        context.request_repaint();
        let window = context.content_rect();
        egui::Area::new(egui::Id::unique("opening"))
            .order(egui::Order::Foreground)
            .fixed_pos(window.min)
            .show(context, |ui| {
                // Nothing behind it can be clicked.
                ui.allocate_rect(window, Sense::click_and_drag());
                ui.set_opacity(clear);
                let below = self.draw(ui, window, hue);
                self.cancel = None;
                if let Stage::Fetch(..) = self.stage {
                    let place = Rect::from_min_size(below - vec2(CANCEL.x * 0.5, 0.0), CANCEL);
                    let inside = egui::UiBuilder::new().max_rect(place);
                    let clicked = ui.scope_builder(inside, |ui| {
                        let width = Some(CANCEL.x);
                        button(ui, icons::X, "Cancel", Weight::Secondary, true, width).clicked()
                    });
                    self.cancel = Some(place);
                    let escape = ui.input(|input| input.key_pressed(egui::Key::Escape));
                    self.is_cancelled = clicked.inner || escape;
                }
            });
    }

    /// Returns the middle of what is free below it.
    fn draw(&mut self, ui: &egui::Ui, window: Rect, hue: u16) -> egui::Pos2 {
        let painter = ui.painter();
        painter.rect_filled(window, 0.0, GAPS);
        if let (None, Some(picture)) = (&self.textures, &self.picture) {
            let load = |name: &str, picture: &RgbaImage| {
                let size = [picture.width() as usize, picture.height() as usize];
                let picture = egui::ColorImage::from_rgba_unmultiplied(size, picture);
                ui.ctx()
                    .load_texture(name, picture, egui::TextureOptions::LINEAR)
            };
            let filter = image::imageops::FilterType::Triangle;
            let soft = image::imageops::resize(picture, SOFT.0, SOFT.1, filter);
            let soft = image::imageops::blur(&soft, SOFT_BLUR);
            self.textures = Some([load("opening", picture), load("opening soft", &soft)]);
        }
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        if let Some([_, soft]) = &self.textures {
            // Fills the window, whatever its shape.
            let shape = window.width() / window.height().max(1.0) * PICTURE_SHAPE;
            let part = vec2(shape.min(1.0), (1.0 / shape).min(1.0));
            let part = Rect::from_center_size(whole.center(), part);
            painter.image(soft.id(), window, part, Color32::from_gray(DIM));
        }

        // The picture, the name and the bar are in the middle as one.
        let words_high = match self.stage {
            Stage::Fetch(..) => 104.0 + CANCEL.y + 12.0,
            _ => 104.0,
        };
        let width = (window.width() * PICTURE)
            .clamp(PICTURE_LEAST, PICTURE_MOST)
            .min(window.width() - 48.0)
            .min((window.height() - words_high - 48.0) / PICTURE_SHAPE)
            .max(160.0);
        let high = width * PICTURE_SHAPE;
        let top = window.center().y - (high + words_high) * 0.5;
        let card = Rect::from_min_size(
            pos2(window.center().x - width * 0.5, top),
            vec2(width, high),
        );
        match &self.textures {
            Some([sharp, _]) => {
                let shadow = egui::Shadow {
                    offset: [0, 10],
                    blur: 40,
                    spread: 0,
                    color: Color32::from_black_alpha(130),
                };
                painter.add(shadow.as_shape(card, theme::RADIUS));
                egui::Image::new(egui::load::SizedTexture::new(sharp.id(), card.size()))
                    .corner_radius(theme::RADIUS)
                    .paint_at(ui, card);
                let edge = egui::Stroke::new(1.0, Color32::from_white_alpha(26));
                painter.rect_stroke(card, theme::RADIUS, edge, egui::StrokeKind::Inside);
            }
            // A project without a picture shows the logo instead.
            None => {
                let side = high * 0.6;
                let area = Rect::from_center_size(card.center(), vec2(side, side));
                let look = logo::Look {
                    hue,
                    letters: false,
                };
                logo::draw(ui, area, look);
            }
        }

        let name = widgets::line(ui, &self.name, theme::medium(theme::TITLE), width);
        let at = pos2(card.center().x - name.size().x * 0.5, card.bottom() + 20.0);
        painter.galley(at, name, TEXT);

        let track = Rect::from_min_size(card.left_bottom() + vec2(0.0, 68.0), vec2(width, BAR));
        painter.rect_filled(track, BAR * 0.5, LINE);
        // Never narrower than its round ends.
        let long = (width * self.shown).max(BAR);
        let full = Rect::from_min_size(track.min, vec2(long, BAR));
        painter.rect_filled(full, BAR * 0.5, ACCENT);

        let font = theme::font(theme::BODY);
        let under = track.left_bottom() + vec2(0.0, 12.0);
        let said = painter.text(under, Align2::LEFT_TOP, self.words, font.clone(), WEAK);
        let room = width - said.width() - 16.0;
        if !self.file.is_empty() && room > 40.0 {
            let file = widgets::line(ui, &self.file, font, room);
            let at = pos2(track.right() - file.size().x, under.y);
            painter.galley(at, file, FAINT);
        }
        pos2(card.center().x, under.y + 32.0)
    }
}

#[cfg(test)]
mod tests {
    use crate::pictures::Robot;
    use crate::templates::{Game, Kind, Recipe};

    #[test]
    fn a_project_opens_over_several_frames() {
        let folder = std::env::temp_dir().join(format!("opening-{}", std::process::id()));
        let mut robot = Robot::new(|_| {}, None);
        robot.editor.in_one_go = false;
        let recipe = Recipe::new("Slowly", Kind::ThreeD, Game::Platformer);
        robot.editor.begin(&folder, Some(&recipe));
        assert!(robot.editor.workspace.is_none());
        let mut frames = 0;
        while robot.editor.opening.is_some() {
            robot.wait(1);
            frames += 1;
            assert!(frames < 5000, "it never ends");
        }
        let name = robot.workspace().project.settings.name.clone();
        assert_eq!(name, "Slowly");
        assert!(frames > 5, "{frames} frames");

        // Something is wrong with it: the hub says so, and stays usable.
        std::fs::write(folder.join("project.ron"), "nonsense").unwrap();
        robot.editor.workspace = None;
        robot.editor.begin(&folder, None);
        robot.wait(3);
        std::fs::remove_dir_all(&folder).ok();
        assert!(robot.editor.workspace.is_none() && robot.editor.opening.is_none());
        assert!(robot.editor.hub.problem.is_some());
    }
}
