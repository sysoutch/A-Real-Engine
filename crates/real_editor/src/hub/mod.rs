//! The hub: what the editor shows while no project is open. It lists the
//! projects that were opened lately and makes new ones from presets.

mod new_project;
pub mod portraits;
mod previews;
mod projects;
mod recent;
mod update;
mod widgets;

use std::path::{Path, PathBuf};

use egui::{vec2, Align2, Rect, Ui, UiBuilder};

use crate::icons;
use crate::templates::{Game, Kind, Recipe};
use crate::theme::*;
use new_project::Summary;
use recent::Recent;
pub(crate) use recent::{read as remembered, write as remember};

/// Below this width, the menu on the left shows only icons.
const NARROW: f32 = 980.0;
const MENU: f32 = 228.0;
const MENU_NARROW: f32 = 60.0;
/// Pages do not get wider than this. On a large monitor they stay in the
/// middle instead.
const PAGE_MOST: f32 = 1540.0;
/// How large the logo is in the menu.
const LOGO_SIZE: f32 = 40.0;
/// The gem of the website, cut out of its square.
const LOGO: &[u8] = include_bytes!("../logo.png");

/// The logo, `size` pixels wide.
pub fn logo_picture(size: u32) -> image::RgbaImage {
    let logo = image::load_from_memory(LOGO).expect("the logo is a picture");
    let filter = image::imageops::FilterType::Lanczos3;
    logo.resize_exact(size, size, filter).to_rgba8()
}

/// What the user decided to do.
pub enum Outcome {
    Open(PathBuf),
    Create(PathBuf, Recipe),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Page {
    Projects,
    NewProject,
}

pub struct Hub {
    pub page: Page,
    pub recent: Recent,
    /// What the new project will be.
    pub recipe: Recipe,
    /// The folder that the new project's folder is made in.
    pub place: String,
    /// Why a project could not be opened or made.
    pub problem: Option<String>,
    pub search: String,
    /// A choice that was clicked although it does not fit, and why it does not.
    refused: Option<(&'static str, &'static str)>,
    summary: Option<Summary>,
    logo: Option<egui::TextureHandle>,
    previews: previews::Previews,
    portraits: portraits::Portraits,
    /// A version after this one that can be downloaded.
    pub newer: Option<String>,
    /// Whether the website is asked for newer versions.
    pub looks_for_updates: bool,
    look: Option<update::Look>,
    /// Where things were drawn in the last frame, by name. For tests and
    /// pictures, which have to know where to click.
    pub spots: Vec<(String, Rect)>,
    /// For pictures of the hub: the start of a folder's name, and what is
    /// shown instead of it.
    pub shown_as: Option<(String, String)>,
}

impl Hub {
    pub fn new(quiet: bool) -> Self {
        let recent = Recent::load(quiet);
        let place = recent.projects_folder();
        let name = new_project::free_name(&place);
        // Pictures and tests remember nothing and never use the network.
        let settings = recent.settings();
        let looks_for_updates = settings.as_ref().is_some_and(|s| s.look_for_updates);
        let known = settings.as_ref().map(|s| s.newest_version.clone());
        let due = settings.is_some_and(|s| s.look_for_updates && update::is_due(s.looked));
        Self {
            newer: known.filter(|version| update::is_newer(version, update::own_version())),
            looks_for_updates,
            look: due.then(update::Look::start),
            page: Page::Projects,
            place,
            recent,
            recipe: Recipe::new(&name, Kind::ThreeD, Game::Platformer),
            problem: None,
            search: String::new(),
            refused: None,
            summary: None,
            logo: None,
            previews: previews::Previews::default(),
            portraits: portraits::Portraits::default(),
            spots: Vec::new(),
            shown_as: None,
        }
    }

    /// A project was opened or made.
    pub fn opened(&mut self, folder: &Path, made: bool) {
        self.recent.add(folder);
        self.problem = None;
        self.page = Page::Projects;
        if made {
            self.recent.set_projects_folder(&self.place);
            // The next project needs another name.
            self.recipe.name = new_project::free_name(&self.place);
        }
    }

    /// Shows this picture with the project from now on.
    pub fn picture_of(&mut self, project: &Path, picture: image::RgbaImage) {
        self.portraits.keep(project, picture, self.recent.quiet);
    }

    /// Back from the editor.
    pub fn come_back(&mut self) {
        self.recent.refresh();
        self.page = Page::Projects;
    }

    /// Sets what the new project will be, as if it had been clicked together.
    pub fn choose(&mut self, recipe: Recipe) {
        self.recipe = recipe;
        self.refused = None;
        self.problem = None;
    }

    pub fn spot(&self, name: &str) -> Option<Rect> {
        let found = self.spots.iter().find(|(known, _)| known == name);
        found.map(|(_, rect)| *rect)
    }

    fn go(&mut self, page: Page) {
        self.page = page;
        self.problem = None;
        self.refused = None;
    }

    /// Takes over what a look for a newer version found.
    fn hear_about_updates(&mut self) {
        let Some(version) = self.look.as_ref().and_then(update::Look::result) else {
            return;
        };
        self.look = None;
        self.recent.change(|settings| {
            settings.newest_version = version.clone();
            settings.looked = update::now();
        });
        self.newer =
            Some(version).filter(|version| update::is_newer(version, update::own_version()));
    }

    fn set_looking(&mut self, on: bool) {
        self.looks_for_updates = on;
        self.recent
            .change(|settings| settings.look_for_updates = on);
        if on {
            self.look = Some(update::Look::start());
        } else {
            self.look = None;
            self.newer = None;
        }
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Option<Outcome> {
        let mut outcome = None;
        self.hear_about_updates();
        self.spots.clear();
        egui::CentralPanel::no_frame().show(ui, |ui| {
            let screen = ui.max_rect();
            ui.painter().rect_filled(screen, 0.0, BACKGROUND);
            let narrow = screen.width() < NARROW;
            let menu_width = if narrow { MENU_NARROW } else { MENU };
            let (menu, page) = screen.split_left_right_at_x(screen.left() + menu_width);
            self.menu(ui, menu, narrow);

            let edge = if narrow { 20.0 } else { 40.0 };
            let room = page.width() - edge * 2.0;
            let edge = edge + ((room - PAGE_MOST) * 0.5).max(0.0);
            let page = Rect::from_min_max(page.min + vec2(edge, 28.0), page.max - vec2(edge, 0.0));
            ui.scope_builder(UiBuilder::new().max_rect(page), |ui| {
                outcome = match self.page {
                    Page::Projects => projects::show(self, ui),
                    Page::NewProject => new_project::show(self, ui),
                };
            });
        });
        outcome
    }

    /// The gem, for the hub and for the bar of an open project.
    pub fn logo(&mut self, ui: &Ui) -> egui::TextureId {
        let logo = self.logo.get_or_insert_with(|| {
            // As many pixels as it takes on this screen, so its edges stay sharp.
            let size = LOGO_SIZE * ui.ctx().pixels_per_point();
            let image = logo_picture((size.round() as u32).max(16));
            let size = [image.width() as usize, image.height() as usize];
            let image = egui::ColorImage::from_rgba_unmultiplied(size, &image);
            ui.ctx()
                .load_texture("logo", image, egui::TextureOptions::LINEAR)
        });
        logo.id()
    }

    fn menu(&mut self, ui: &mut Ui, rect: Rect, narrow: bool) {
        ui.painter().rect_filled(rect, 0.0, SIDEBAR);
        let logo = self.logo(ui);
        let painter = ui.painter().clone();
        let edge = if narrow { 10.0 } else { 12.0 };
        let inside = rect.shrink2(vec2(edge, 0.0));

        let picture = Rect::from_min_size(
            inside.left_top() + vec2(if narrow { 0.0 } else { 8.0 }, 24.0),
            egui::Vec2::splat(LOGO_SIZE),
        );
        let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        painter.image(logo, picture, uv, egui::Color32::WHITE);
        if !narrow {
            painter.text(
                picture.right_center() + vec2(12.0, 0.0),
                Align2::LEFT_CENTER,
                "A Real Engine",
                medium(17.0),
                TEXT,
            );
        }

        let entries = [
            (Page::Projects, (icons::FOLDERS, AMBER), "Projects"),
            (Page::NewProject, (icons::PLUS_CIRCLE, GOOD), "New project"),
        ];
        let mut top = picture.bottom() + 26.0;
        for (page, icon, label) in entries {
            let size = vec2(inside.width(), 42.0);
            let entry = Rect::from_min_size(egui::pos2(inside.left(), top), size);
            let here = self.page == page;
            if widgets::menu_entry(ui, entry, icon, label, here, narrow).clicked() && !here {
                self.go(page);
            }
            self.spots.push((format!("menu {label}"), entry));
            top += 46.0;
        }
        // From the bottom up: this version, the switch for looking for newer
        // ones, and the newer one if there is one.
        let mut bottom = inside.bottom() - 14.0;
        if !narrow {
            painter.text(
                egui::pos2(inside.left() + 14.0, bottom),
                Align2::LEFT_BOTTOM,
                concat!("Version ", env!("CARGO_PKG_VERSION")),
                font(SMALL),
                FAINT,
            );
            bottom -= 22.0;
        }
        let size = vec2(inside.width(), 30.0);
        let row = Rect::from_min_size(egui::pos2(inside.left(), bottom - size.y), size);
        let on = self.looks_for_updates;
        let about = "Once a day the editor reads one small file from arealengine.com, which \
                     names the newest version. It sends nothing about you or your projects.";
        let label = "Look for new versions";
        // Without room for its name, the switch says it when pointed at.
        let hint = if narrow {
            format!("{label}. {about}")
        } else {
            about.to_string()
        };
        let switch = widgets::menu_switch(ui, row, label, on, narrow).on_hover_text(hint);
        if switch.clicked() {
            self.set_looking(!on);
        }
        self.spots.push(("look for updates".into(), row));
        bottom = row.top() - 6.0;
        if let Some(version) = self.newer.clone() {
            let size = vec2(inside.width(), 42.0);
            let row = Rect::from_min_size(egui::pos2(inside.left(), bottom - size.y), size);
            let label = format!("Get version {version}");
            let entry = widgets::menu_news(ui, row, icons::DOWNLOAD_SIMPLE, &label, narrow);
            let hint = format!(
                "Version {version} of A Real Engine is out. Opens the download on arealengine.com."
            );
            if entry.on_hover_text(hint).clicked() {
                update::open_page();
            }
            self.spots.push(("newer version".into(), row));
        }
    }
}
