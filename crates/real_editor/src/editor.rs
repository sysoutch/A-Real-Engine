//! The whole window: the hub, or an open project.

use std::path::Path;

use egui::{Color32, CornerRadius, Stroke, Ui};
use egui_dock::{DockArea, DockState, NodeIndex, Style};
use real_engine::app::App;

use crate::hub::{Hub, Outcome};
use crate::templates::{self, Recipe};
use crate::workspace::{Next, Tab, Workspace};

pub struct Editor {
    setup: fn(&mut App),
    /// No sound, and nothing remembered on this computer.
    quiet: bool,
    pub workspace: Option<Workspace>,
    dock: DockState<Tab>,
    /// What is shown while no project is open.
    pub hub: Hub,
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
            hub: Hub::new(quiet),
            quit: false,
        }
    }

    pub fn open(&mut self, folder: &Path) {
        if !folder.join("project.ron").exists() {
            let problem = format!(
                "There is no project in {}. A project is a folder with a project.ron in it.",
                folder.display()
            );
            self.hub.problem = Some(problem);
            return;
        }
        let result = Workspace::open(folder, self.setup, self.quiet);
        self.opened(folder, result, false);
    }

    /// Makes a project from a preset and opens it.
    pub fn create(&mut self, folder: &Path, recipe: &Recipe) {
        let result = templates::create(folder, recipe)
            .and_then(|()| Workspace::open(folder, self.setup, self.quiet));
        self.opened(folder, result, true);
    }

    fn opened(&mut self, folder: &Path, result: Result<Workspace, String>, made: bool) {
        match result {
            Ok(workspace) => {
                self.workspace = Some(workspace);
                self.dock = layout();
                self.hub.opened(folder, made);
            }
            Err(problem) => {
                log::error!("{problem}");
                self.hub.problem = Some(problem);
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
            match self.hub.ui(ui) {
                Some(Outcome::Open(folder)) => self.open(&folder),
                Some(Outcome::Create(folder, recipe)) => self.create(&folder, &recipe),
                None => {}
            }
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
            Some(_) => {
                self.workspace = None;
                self.hub.come_back();
            }
            None => {}
        }
    }
}
