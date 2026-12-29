//! The hub: what the editor shows while no project is open. It lists the
//! projects that were opened lately and makes new ones from presets.

mod new_project;
pub mod portraits;
mod previews;
mod projects;
mod recent;
pub(crate) mod widgets;

use std::path::{Path, PathBuf};

use egui::{vec2, Align2, Rect, Ui, UiBuilder};

use crate::choosing::Chooser;
use crate::icons;
use crate::logo::Look;
use crate::templates::{Game, Kind, Recipe};
use crate::theme::*;
use crate::updates::{self, Updates};
use new_project::Summary;
use recent::Recent;
pub(crate) use recent::{change_settings, settings, Settings};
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
const LOGO: &[u8] = real_runtime::made_with::LOGO;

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

/// Writes down where this editor is, for assistants.
pub fn leave_address() {
    let settings = recent::settings_folder();
    let left = settings.map_or(Ok(()), |folder| crate::assistant::leave_address(&folder));
    if let Err(error) = left {
        log::warn!("could not write down where the editor is: {error}");
    }
}

/// What a folder is for that the user chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Chosen {
    /// The project to open.
    Project,
    /// Where new projects go.
    Place,
}

pub struct Hub {
    pub page: Page,
    pub recent: Recent,
    /// What the new project will be.
    pub recipe: Recipe,
    /// The folder that the new project's folder is made in.
    pub place: String,
    /// A folder that the user chooses in a window of the system.
    choosing: Chooser<Chosen>,
    /// Why a project could not be opened or made.
    pub problem: Option<String>,
    /// Something from the library that a link leads to. It is shown as soon as
    /// a project is open.
    pub kept_entry: Option<String>,
    pub search: String,
    /// A choice that was clicked although it does not fit, and why it does not.
    refused: Option<(&'static str, &'static str)>,
    summary: Option<Summary>,
    /// How the user wants the logo, here and in the bar of an open project.
    pub look_of_logo: Look,
    /// What the settings have.
    kept_logo: Look,
    previews: previews::Previews,
    portraits: portraits::Portraits,
    /// New versions of the engine. An open project has the same one.
    pub updates: updates::Shared,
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
        let logo = settings.map_or(Look::default(), |s| s.logo);
        Self {
            updates: Updates::shared(quiet),
            page: Page::Projects,
            place,
            recent,
            recipe: Recipe::new(&name, Kind::ThreeD, Game::Platformer),
            choosing: Chooser::default(),
            problem: None,
            kept_entry: None,
            search: String::new(),
            refused: None,
            summary: None,
            look_of_logo: logo,
            kept_logo: logo,
            previews: previews::Previews::default(),
            portraits: portraits::Portraits::default(),
            spots: Vec::new(),
            shown_as: None,
        }
    }

    /// A project was opened or made.
    pub fn opened(&mut self, folder: &Path, made: bool) {
        self.recent.add(folder);
        self.choosing = Chooser::default();
        self.problem = None;
        self.page = Page::Projects;
        if made {
            self.recent.set_projects_folder(&self.place);
            // The next project needs another name.
            self.recipe.name = new_project::free_name(&self.place);
        }
    }

    /// What a project looks like that is opened, or made from this recipe.
    pub fn look_of(&mut self, project: &Path, made: Option<&Recipe>) -> Option<image::RgbaImage> {
        match made {
            Some(recipe) => previews::picture(recipe),
            None => {
                let quiet = self.recent.quiet;
                self.portraits.picture(project, quiet).cloned()
            }
        }
    }

    /// Shows this picture with the project from now on.
    pub fn picture_of(&mut self, project: &Path, picture: image::RgbaImage) {
        self.portraits.keep(project, picture, self.recent.quiet);
    }

    /// Asks for a project to show this entry in.
    pub fn keep_entry(&mut self, id: String) {
        self.kept_entry = Some(id);
        self.page = Page::Projects;
    }

    /// Back from the editor.
    pub fn come_back(&mut self) {
        // It may say that a download is needed that was done since.
        self.summary = None;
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

    pub fn ui(&mut self, ui: &mut Ui) -> Option<Outcome> {
        let mut outcome = None;
        self.spots.clear();
        egui::CentralPanel::no_frame().show(ui, |ui| {
            let screen = ui.max_rect();
            ui.painter().rect_filled(screen, 0.0, BACKGROUND);
            let narrow = screen.width() < NARROW;
            let menu_width = if narrow { MENU_NARROW } else { MENU };
            let (menu, page) = screen.split_left_right_at_x(screen.left() + menu_width);
            if self.menu(ui, menu, narrow) {
                self.updates.borrow_mut().install(None);
            }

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
        self.choosing.cover(ui.ctx());
        match self.choosing.answer() {
            Some((Chosen::Project, folders)) => folders.into_iter().next().map(Outcome::Open),
            Some((Chosen::Place, folders)) => {
                self.place = folders[0].display().to_string();
                outcome
            }
            None => outcome,
        }
    }

    /// Takes over how the user wants the logo, and remembers it once the mouse
    /// let go of it.
    pub fn set_logo(&mut self, ui: &Ui, look: Look) {
        self.look_of_logo = look;
        if look != self.kept_logo && !ui.input(|input| input.pointer.any_down()) {
            self.kept_logo = look;
            self.recent.change(|settings| settings.logo = look);
        }
    }

    /// Returns whether to install a new version of the engine now.
    fn menu(&mut self, ui: &mut Ui, rect: Rect, narrow: bool) -> bool {
        ui.painter().rect_filled(rect, 0.0, SIDEBAR);
        let painter = ui.painter().clone();
        let edge = if narrow { 10.0 } else { 12.0 };
        let inside = rect.shrink2(vec2(edge, 0.0));

        let picture = Rect::from_min_size(
            inside.left_top() + vec2(if narrow { 0.0 } else { 8.0 }, 24.0),
            egui::Vec2::splat(LOGO_SIZE),
        );
        let mut look = self.look_of_logo;
        crate::logo::button(ui, picture, &mut look, &mut self.spots);
        self.set_logo(ui, look);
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
        // From the bottom up: this version and what the last look came to, the
        // button that looks now, the switch for looking once a day, the newer
        // version if there is one, and the way to Discord.
        let updates = &mut *self.updates.borrow_mut();
        let mut bottom = inside.bottom() - 10.0;
        if !narrow {
            let size = vec2(inside.width() - 14.0, 36.0);
            let corner = egui::pos2(inside.left() + 14.0, bottom - size.y);
            updates::hub_version(ui, updates, Rect::from_min_size(corner, size));
            bottom -= size.y + 10.0;
        }
        let mut row = |height: f32| {
            let size = vec2(inside.width(), height);
            let row = Rect::from_min_size(egui::pos2(inside.left(), bottom - height), size);
            bottom = row.top();
            row
        };
        updates::hub_check(ui, updates, row(38.0), narrow, &mut self.spots);
        row(6.0);
        let place = row(30.0);
        let on = updates.looks;
        let label = "Look for new versions";
        // Without room for its name, the switch says it when pointed at.
        let hint = match narrow {
            true => format!("{label}. {}", updates::ABOUT),
            false => updates::ABOUT.to_string(),
        };
        let switch = widgets::menu_switch(ui, place, label, on, narrow).on_hover_text(hint);
        if switch.clicked() {
            updates.set_looks(!on);
        }
        self.spots.push(("look for updates".into(), place));
        row(8.0);
        let install = updates.news().is_some() && {
            let news = row(42.0);
            row(8.0);
            updates::hub_entry(ui, updates, news, narrow, &mut self.spots)
        };
        let place = row(38.0);
        let label = crate::widgets::DISCORD_LABEL;
        let hint = match narrow {
            true => format!("{label}. {}", crate::widgets::DISCORD_HINT),
            false => crate::widgets::DISCORD_HINT.to_string(),
        };
        let sign = (icons::DISCORD_LOGO, PURPLE);
        let discord = ui.push_id("discord", |ui| {
            widgets::menu_button(ui, place, sign, label, narrow).on_hover_text(hint)
        });
        if discord.inner.clicked() {
            crate::widgets::open_discord(ui);
        }
        self.spots.push(("discord".into(), place));
        install
    }
}
