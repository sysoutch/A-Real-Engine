//! The whole window: the hub, or an open project.

use std::path::Path;

use egui::Ui;
use egui_dock::{DockArea, DockState, Node, NodeIndex};
use real_engine::app::App;

use crate::hub::{Hub, Outcome};
use crate::opening::Opening;
use crate::templates::{self, Recipe};
use crate::theme;
use crate::updates;
use crate::workspace::{Next, Tab, Workspace};

pub struct Editor {
    setup: fn(&mut App),
    /// No sound, and nothing remembered on this computer.
    quiet: bool,
    pub workspace: Option<Workspace>,
    dock: DockState<Tab>,
    /// What the panels had room in, in the last frame.
    dock_size: Option<egui::Vec2>,
    /// What is shown while no project is open.
    pub hub: Hub,
    /// A project that is being opened, with the picture that shows meanwhile.
    pub opening: Option<Opening>,
    /// Tests and pictures open projects at once, unless they want to see it.
    pub in_one_go: bool,
    /// The window can close.
    pub quit: bool,
}

fn layout() -> DockState<Tab> {
    let mut dock = DockState::new(vec![Tab::Scene, Tab::Game, Tab::Nodes, Tab::Input]);
    let tree = dock.main_surface_mut();
    let [middle, _] = tree.split_right(NodeIndex::root(), 0.77, vec![Tab::Inspector]);
    let [middle, _] = tree.split_left(middle, 0.2, vec![Tab::Hierarchy]);
    tree.split_below(
        middle,
        0.7,
        vec![Tab::Assets, Tab::Library, Tab::Interface, Tab::Console],
    );
    dock
}

/// The panels beside the views keep their size when the window gets another
/// one, and start with a size that suits the window.
fn fit(dock: &mut DockState<Tab>, before: Option<egui::Vec2>, now: egui::Vec2) {
    let root = NodeIndex::root();
    let places = [root, root.left(), root.left().right()];
    let tree = dock.main_surface_mut();
    // Only as long as the panels are where they were at first.
    let mut parts = [0.0; 3];
    for (part, place) in parts.iter_mut().zip(places) {
        match tree.iter().nth(place.0) {
            Some(Node::Horizontal(split) | Node::Vertical(split)) => *part = split.fraction,
            _ => return,
        }
    }
    let (inspector, hierarchy, assets) = match before {
        Some(before) => (
            before.x * (1.0 - parts[0]),
            before.x * parts[0] * parts[1],
            before.y * (1.0 - parts[2]),
        ),
        None => (
            (now.x * 0.23).clamp(300.0, 480.0),
            (now.x * 0.155).clamp(200.0, 340.0),
            (now.y * 0.32).clamp(230.0, 440.0),
        ),
    };
    let right = 1.0 - (inspector / now.x).min(0.36);
    parts = [
        right,
        (hierarchy / (now.x * right)).min(0.36),
        1.0 - (assets / now.y).min(0.5),
    ];
    for (part, place) in parts.into_iter().zip(places) {
        if let Node::Horizontal(split) | Node::Vertical(split) = &mut tree[place] {
            split.fraction = part;
        }
    }
}

impl Editor {
    pub fn new(setup: fn(&mut App), quiet: bool) -> Self {
        Self {
            setup,
            quiet,
            workspace: None,
            dock: layout(),
            dock_size: None,
            hub: Hub::new(quiet),
            opening: None,
            in_one_go: quiet,
            quit: false,
        }
    }

    /// Opens a project over the next frames, and shows how far it is. With a
    /// recipe, it is made first.
    pub fn begin(&mut self, folder: &Path, recipe: Option<&Recipe>) {
        if recipe.is_none() && !self.is_project(folder) {
            return;
        }
        let picture = self.hub.look_of(folder, recipe);
        self.opening = Some(Opening::new(folder, recipe, picture));
        if self.in_one_go {
            self.go_on_opening();
            self.opening = None;
        }
    }

    fn go_on_opening(&mut self) {
        let Some(opening) = &mut self.opening else {
            return;
        };
        if !opening.is_reading() {
            return;
        }
        let result = opening.go_on(self.setup, self.quiet, self.in_one_go);
        let (folder, made) = (opening.folder.clone(), opening.made);
        if let Some(result) = result {
            if result.is_err() {
                self.opening = None;
            }
            self.opened(&folder, result, made);
        }
    }

    /// Says in the hub if there is no project in a folder.
    fn is_project(&mut self, folder: &Path) -> bool {
        if !folder.join("project.ron").exists() {
            let problem = format!(
                "There is no project in {}. A project is a folder with a project.ron in it.",
                folder.display()
            );
            self.hub.problem = Some(problem);
            return false;
        }
        true
    }

    /// Opens a project at once.
    pub fn open(&mut self, folder: &Path) {
        if !self.is_project(folder) {
            return;
        }
        self.opening = None;
        let result = Workspace::open(folder, self.setup, self.quiet);
        self.opened(folder, result, false);
    }

    /// Makes a project from a preset and opens it.
    pub fn create(&mut self, folder: &Path, recipe: &Recipe) {
        self.opening = None;
        let result = templates::create(folder, recipe)
            .and_then(|()| Workspace::open(folder, self.setup, self.quiet));
        self.opened(folder, result, true);
    }

    fn opened(&mut self, folder: &Path, result: Result<Workspace, String>, made: bool) {
        match result {
            Ok(mut workspace) => {
                if !self.quiet {
                    // The project may come from another computer.
                    match crate::assistant::mend(folder) {
                        Ok(true) => {
                            workspace.say("Assistants find the engine on this computer now")
                        }
                        Ok(false) => {}
                        Err(problem) => log::warn!("{problem}"),
                    }
                }
                workspace.updates = self.hub.updates.clone();
                self.workspace = Some(workspace);
                self.dock = layout();
                self.dock_size = None;
                self.hub.opened(folder, made);
                self.show_kept_entry();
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
                let star = if workspace.is_any_changed() { "*" } else { "" };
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
        self.go_on_opening();
        if self.opening.as_ref().is_none_or(Opening::shows_project) {
            self.contents(ui, delta);
        }
        if let Some(opening) = &mut self.opening {
            opening.ui(ui.ctx(), self.hub.look_of_logo.hue, delta);
            if opening.is_over() || opening.is_cancelled {
                self.opening = None;
            }
        }
    }

    fn contents(&mut self, ui: &mut Ui, delta: f32) {
        if self.hub.updates.borrow_mut().tick() {
            // The installer waits for that. Unsaved work was asked about.
            self.quit = true;
        }
        updates::covers(ui.ctx(), &self.hub.updates.borrow());
        let Some(workspace) = &mut self.workspace else {
            match self.hub.ui(ui) {
                Some(Outcome::Open(folder)) => self.begin(&folder, None),
                Some(Outcome::Create(folder, recipe)) => self.begin(&folder, Some(&recipe)),
                None => {}
            }
            return;
        };
        workspace.shortcuts(ui);
        let mut look = self.hub.look_of_logo;
        let bar = egui::Frame::new().fill(theme::BAR);
        egui::Panel::top("bar")
            .frame(bar)
            .show_separator_line(false)
            .show(ui, |ui| workspace.top_bar(ui, &mut look));
        self.hub.set_logo(ui, look);
        if workspace.prefab().is_some() {
            egui::Panel::top("prefab")
                .frame(egui::Frame::new())
                .show_separator_line(false)
                .show(ui, |ui| workspace.prefab_bar(ui));
        }
        egui::Panel::bottom("status")
            .frame(bar)
            .show_separator_line(false)
            .show(ui, |ui| workspace.status_bar(ui));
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
            let style = theme::dock(ui);
            let size = ui.available_size();
            if self.dock_size != Some(size) && size.min_elem() > 1.0 {
                fit(&mut self.dock, self.dock_size, size);
                self.dock_size = Some(size);
            }
            DockArea::new(&mut self.dock)
                .style(style)
                .show_close_buttons(false)
                .show_leaf_close_all_buttons(false)
                .show_leaf_collapse_buttons(false)
                .show_inside(ui, workspace);
        });
        workspace.dialogs(ui.ctx());
        workspace.finish_frame(ui.ctx(), delta);
        if workspace.leave.is_some() && workspace.wants_last_portrait() {
            // The picture for the hub is taken after this frame.
            return;
        }
        match workspace.leave.take() {
            Some(Next::Quit) => self.quit = true,
            Some(Next::Update) => {
                let project = workspace.project.folder.clone();
                self.hub.updates.borrow_mut().install(Some(&project));
            }
            Some(_) => {
                self.workspace = None;
                self.hub.come_back();
            }
            None => {}
        }
    }
}
