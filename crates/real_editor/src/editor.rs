//! The whole window: the start screen, or an open project.

use std::path::{Path, PathBuf};

use egui::{Color32, CornerRadius, RichText, Stroke, Ui};
use egui_dock::{DockArea, DockState, NodeIndex, Style};
use real_engine::app::App;

use crate::icons;
use crate::workspace::{Next, Tab, Workspace};

const MAX_RECENT: usize = 8;

pub struct Editor {
    setup: fn(&mut App),
    /// No sound, and nothing remembered on this computer.
    quiet: bool,
    pub workspace: Option<Workspace>,
    dock: DockState<Tab>,
    recent: Vec<PathBuf>,
    new_name: String,
    new_two_d: bool,
    problem: Option<String>,
    /// The window can close.
    pub quit: bool,
}

fn layout() -> DockState<Tab> {
    let mut dock = DockState::new(vec![Tab::Scene, Tab::Game]);
    let tree = dock.main_surface_mut();
    let [middle, _] = tree.split_right(NodeIndex::root(), 0.76, vec![Tab::Inspector]);
    let [middle, _] = tree.split_left(middle, 0.2, vec![Tab::Hierarchy]);
    tree.split_below(middle, 0.74, vec![Tab::Assets, Tab::Console]);
    dock
}

/// Colors and spacing of the editor.
pub fn style(context: &egui::Context) {
    context.set_theme(egui::Theme::Dark);
    crate::icons::add_to(context);
    // A second pass would run everything the panels do twice.
    context.options_mut(|options| options.max_passes = std::num::NonZeroUsize::MIN);
    context.all_styles_mut(|style| {
        let visuals = &mut style.visuals;
        visuals.panel_fill = Color32::from_rgb(33, 35, 41);
        visuals.window_fill = Color32::from_rgb(40, 43, 50);
        visuals.extreme_bg_color = Color32::from_rgb(22, 23, 28);
        visuals.faint_bg_color = Color32::from_rgb(39, 41, 48);
        visuals.selection.bg_fill = Color32::from_rgb(44, 92, 150);
        visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        visuals.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(205, 208, 215);
        visuals.widgets.inactive.fg_stroke.color = Color32::from_rgb(215, 218, 225);
        visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(52, 55, 64);
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(58, 62, 72);
        visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(64, 69, 80);
        for widget in [
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
            &mut visuals.widgets.open,
        ] {
            widget.corner_radius = CornerRadius::same(4);
        }
        style.spacing.item_spacing = egui::vec2(6.0, 5.0);
    });
}

impl Editor {
    pub fn new(setup: fn(&mut App), quiet: bool) -> Self {
        Self {
            setup,
            quiet,
            workspace: None,
            dock: layout(),
            recent: if quiet { Vec::new() } else { read_recent() },
            new_name: "My game".into(),
            new_two_d: false,
            problem: None,
            quit: false,
        }
    }

    pub fn open(&mut self, folder: &Path) {
        let result = Workspace::open(folder, self.setup, self.quiet);
        self.opened(folder, result);
    }

    pub fn create(&mut self, folder: &Path, name: &str, two_d: bool) {
        let result = Workspace::create(folder, name, two_d, self.setup, self.quiet);
        self.opened(folder, result);
    }

    fn opened(&mut self, folder: &Path, result: Result<Workspace, String>) {
        match result {
            Ok(workspace) => {
                self.workspace = Some(workspace);
                self.problem = None;
                self.dock = layout();
                self.recent.retain(|recent| recent != folder);
                self.recent.insert(0, folder.into());
                self.recent.truncate(MAX_RECENT);
                if !self.quiet {
                    write_recent(&self.recent);
                }
            }
            Err(problem) => {
                log::error!("{problem}");
                self.problem = Some(problem);
            }
        }
    }

    pub fn title(&self) -> String {
        match &self.workspace {
            Some(workspace) => {
                let star = if workspace.is_changed() { "*" } else { "" };
                format!("{}{star} - A Real Engine", workspace.project.settings.name)
            }
            None => "A Real Engine".into(),
        }
    }

    /// The window's close button.
    pub fn close(&mut self) {
        match &mut self.workspace {
            Some(workspace) => workspace.go(Next::Quit),
            None => self.quit = true,
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, delta: f32) {
        let Some(workspace) = &mut self.workspace else {
            self.start_screen(ui);
            return;
        };
        workspace.shortcuts(ui);
        egui::Panel::top("bar").show(ui, |ui| workspace.top_bar(ui));
        if let Some(path) = workspace
            .show
            .take()
            .and_then(|tab| self.dock.find_tab(&tab))
        {
            if let Err(error) = self.dock.set_active_tab(path) {
                log::warn!("could not show a panel: {error:?}");
            }
        }
        // Panels that are not in front do not ask for a picture.
        for view in &mut workspace.views {
            view.size = (0, 0);
        }
        egui::CentralPanel::no_frame().show(ui, |ui| {
            let mut style = Style::from_egui(ui.style());
            style.tab_bar.fill_tab_bar = false;
            DockArea::new(&mut self.dock)
                .style(style)
                .show_close_buttons(false)
                .show_leaf_close_all_buttons(false)
                .show_leaf_collapse_buttons(false)
                .show_inside(ui, workspace);
        });
        workspace.dialogs(ui.ctx());
        workspace.finish_frame(ui.ctx(), delta);
        match workspace.leave.take() {
            Some(Next::Quit) => self.quit = true,
            Some(_) => self.workspace = None,
            None => {}
        }
    }

    fn start_screen(&mut self, ui: &mut Ui) {
        let mut open = None;
        egui::CentralPanel::default_margins().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.12);
                ui.label(RichText::new("A Real Engine").size(38.0).strong());
                ui.add_space(24.0);
                ui.set_max_width(460.0);

                card(ui, |ui| {
                    ui.heading("New project");
                    ui.horizontal(|ui| {
                        ui.label("Name");
                        ui.text_edit_singleline(&mut self.new_name);
                    });
                    ui.horizontal(|ui| {
                        ui.label("Kind");
                        ui.selectable_value(&mut self.new_two_d, false, "3D");
                        ui.selectable_value(&mut self.new_two_d, true, "2D");
                    });
                    let forbidden = |c: char| c.is_control() || r#"\/:*?"<>|"#.contains(c);
                    let name = self.new_name.trim().to_string();
                    let usable = !name.is_empty() && !name.contains(forbidden);
                    let button = ui.add_enabled(
                        usable,
                        egui::Button::new(icons::with(icons::FOLDER_PLUS, "Choose a place…")),
                    );
                    if button.clicked() {
                        let place = rfd::FileDialog::new()
                            .set_title("Where should the project's folder go?")
                            .pick_folder();
                        if let Some(place) = place {
                            self.create(&place.join(&name), &name, self.new_two_d);
                        }
                    }
                });
                ui.add_space(12.0);
                card(ui, |ui| {
                    ui.heading("Open a project");
                    if ui
                        .button(icons::with(icons::FOLDER_OPEN, "Choose a folder…"))
                        .clicked()
                    {
                        open = rfd::FileDialog::new().pick_folder();
                    }
                    for folder in &self.recent {
                        let name = folder.file_name().unwrap_or_default().to_string_lossy();
                        if ui
                            .link(name)
                            .on_hover_text(folder.display().to_string())
                            .clicked()
                        {
                            open = Some(folder.clone());
                        }
                    }
                });
                if let Some(problem) = &self.problem {
                    ui.add_space(12.0);
                    ui.colored_label(ui.visuals().error_fg_color, problem);
                }
            });
        });
        if let Some(folder) = open {
            self.open(&folder);
        }
    }
}

fn card(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    let layout = egui::Layout::top_down(egui::Align::Min);
    ui.allocate_ui_with_layout(egui::vec2(454.0, 0.0), layout, |ui| {
        ui.group(|ui| {
            ui.set_width(440.0);
            content(ui);
        });
    });
}

/// Where the list of recent projects is kept.
fn recent_file() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))?;
    Some(base.join("RealEngine").join("recent.ron"))
}

fn read_recent() -> Vec<PathBuf> {
    let text = recent_file().and_then(|path| std::fs::read_to_string(path).ok());
    let mut recent: Vec<PathBuf> = text
        .and_then(|text| ron::from_str(&text).ok())
        .unwrap_or_default();
    recent.retain(|folder| folder.join("project.ron").exists());
    recent
}

fn write_recent(recent: &[PathBuf]) {
    let Some(path) = recent_file() else {
        return;
    };
    let write = || {
        std::fs::create_dir_all(path.parent().unwrap_or(&path))?;
        std::fs::write(&path, ron::to_string(recent).unwrap_or_default())
    };
    if let Err(error) = write() {
        log::warn!("could not remember the project: {error}");
    }
}
