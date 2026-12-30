//! One tab instead of all panels: it fills the window of the editor, or the whole screen.

use std::time::Duration;

use egui::{pos2, vec2, Align2, Rect, Sense, Ui};
use egui_dock::{DockArea, DockState, NodePath};

use crate::icons;
use crate::theme::{self, *};
use crate::widgets::{self, Tool};
use crate::workspace::{Tab, Workspace};

/// The row of tabs above a panel, and a button in it.
const BAR_HEIGHT: f32 = 32.0;
const BUTTON: f32 = 26.0;
/// How long the way out shows by itself, and how near the mouse has to come to see it again.
const HINT: Duration = Duration::from_secs(3);
const NEAR: f32 = 70.0;

/// How much room a tab gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Room {
    /// All panels show.
    #[default]
    Panel,
    /// The tabs of its panel fill the window, below the bar with the menus.
    Window,
    /// Nothing else is on the screen.
    Screen,
}

/// Which room the tabs have, and who asks for it. See [`Workspace::give_room`].
#[derive(Debug, Default)]
pub struct Alone {
    pub room: Room,
    /// The tab that a button or a key named. Else it is the one used last.
    wanted: Option<Tab>,
    /// Before the whole screen, and before the game started.
    before: Room,
    before_play: Room,
    /// Whether the game was on the whole screen when it ran last.
    was_screen: bool,
    /// Seconds that the way out still shows.
    hint: f32,
    /// Changed in this frame. Panels can be laid out twice in a frame, and both times a
    /// click counts.
    turned: bool,
}

impl Workspace {
    /// Call it when a frame begins, and whether its panels are laid out for the first time.
    pub(crate) fn room_frame(&mut self, is_first: bool) {
        self.alone.turned &= !is_first;
    }

    /// Gives a tab more room, or puts all panels back.
    pub fn give_room(&mut self, room: Room, tab: Option<Tab>) {
        let alone = &mut self.alone;
        if room == Room::Screen && alone.room != Room::Screen {
            alone.before = alone.room;
            alone.hint = HINT.as_secs_f32();
        }
        alone.room = room;
        alone.wanted = tab.or(alone.wanted);
    }

    /// The whole screen, or what was before.
    pub fn toggle_screen(&mut self, tab: Option<Tab>) {
        if std::mem::replace(&mut self.alone.turned, true) {
            return;
        }
        match self.alone.room {
            Room::Screen => self.give_room(self.alone.before, None),
            _ => self.give_room(Room::Screen, tab),
        }
    }

    pub fn toggle_window(&mut self, tab: Option<Tab>) {
        if std::mem::replace(&mut self.alone.turned, true) {
            return;
        }
        match self.alone.room {
            Room::Panel => self.give_room(Room::Window, tab),
            _ => self.give_room(Room::Panel, None),
        }
    }

    /// The game shows in the room that the scene has, and leaves it as it was.
    pub(crate) fn room_starts(&mut self) {
        self.alone.before_play = self.alone.room;
        self.alone.was_screen = self.alone.room == Room::Screen;
    }

    /// Whether the game is on the whole screen, for its scripts, and whether the user
    /// changed that since it ran last. Then a script that hears the same key does
    /// not turn it back.
    pub(crate) fn screen_for_game(&mut self) -> (bool, bool) {
        let is_screen = self.alone.room == Room::Screen;
        let was = std::mem::replace(&mut self.alone.was_screen, is_screen);
        (is_screen, was != is_screen)
    }

    /// Follows a script that wants the whole screen, or a window again.
    pub(crate) fn screen_from_game(&mut self, wanted: bool) {
        if wanted != (self.alone.room == Room::Screen) {
            self.alone.turned = false;
            self.toggle_screen(Some(Tab::Game));
        }
        self.alone.was_screen = self.alone.room == Room::Screen;
    }

    pub(crate) fn room_ends(&mut self) {
        if self.alone.room != Room::Panel {
            self.alone.room = self.alone.before_play;
        }
    }
}

/// The panels, and the tabs that have more room.
pub struct Panels {
    pub all: DockState<Tab>,
    alone: Option<DockState<Tab>>,
}

impl Panels {
    pub fn new(all: DockState<Tab>) -> Self {
        Self { all, alone: None }
    }

    /// Whether the running game is all there is to see.
    fn is_game(&self, workspace: &Workspace) -> bool {
        let front = self.alone.as_ref().and_then(front);
        workspace.alone.room == Room::Screen && front == Some(Tab::Game)
    }

    /// Follows what the workspace asked for. Call it before the panels are shown.
    pub fn follow(&mut self, workspace: &mut Workspace) {
        let show = workspace.show.take();
        if let Some(tab) = show {
            bring(&mut self.all, tab);
        }
        let wanted = workspace.alone.wanted.take();
        if workspace.alone.room == Room::Panel {
            if let Some(tab) = self.alone.take().as_ref().and_then(front) {
                bring(&mut self.all, show.unwrap_or(tab));
            }
            return;
        }
        let used = self.all.find_active_focused().map(|(_, tab)| *tab);
        let is_there = |alone: &DockState<Tab>, tab: Tab| alone.find_tab(&tab).is_some();
        let next = match &self.alone {
            None => Some(wanted.or(show).or(used).unwrap_or(Tab::Scene)),
            Some(_) => wanted.or(show),
        };
        let Some(tab) = next else { return };
        if !self
            .alone
            .as_ref()
            .is_some_and(|alone| is_there(alone, tab))
        {
            let mut leaves = self.all.iter_leaves();
            let beside = leaves.find(|(_, leaf)| leaf.tabs.contains(&tab));
            let tabs = beside.map_or(vec![tab], |(_, leaf)| leaf.tabs.clone());
            self.alone = Some(DockState::new(tabs));
        }
        if let Some(alone) = &mut self.alone {
            bring(alone, tab);
        }
    }

    /// Whether the menus and the line at the bottom show.
    pub fn has_bars(&self, workspace: &Workspace) -> bool {
        workspace.alone.room != Room::Screen
    }

    pub fn show(&mut self, ui: &mut Ui, workspace: &mut Workspace, delta: f32) {
        if self.is_game(workspace) {
            workspace.game_alone(ui, delta);
            return;
        }
        let style = theme::dock(ui);
        let is_alone = self.alone.is_some();
        let dock = self.alone.as_mut().unwrap_or(&mut self.all);
        DockArea::new(dock)
            .id(egui::Id::unique(("panels", is_alone)))
            .style(style)
            .show_close_buttons(false)
            .show_leaf_close_all_buttons(false)
            .show_leaf_collapse_buttons(false)
            .show_inside(ui, workspace);
        let leaves: Vec<(NodePath, Rect, Option<Tab>)> = dock
            .iter_leaves()
            .map(|(path, leaf)| (path, leaf.rect, leaf.tabs.get(leaf.active.0).copied()))
            .collect();
        for (_, rect, tab) in leaves {
            if let Some(tab) = tab {
                corner(ui, workspace, rect, tab);
            }
        }
    }
}

fn front(dock: &DockState<Tab>) -> Option<Tab> {
    let (_, leaf) = dock.iter_leaves().next()?;
    leaf.tabs.get(leaf.active.0).copied()
}

fn bring(dock: &mut DockState<Tab>, tab: Tab) {
    if let Some(path) = dock.find_tab(&tab) {
        if let Err(error) = dock.set_active_tab(path) {
            log::warn!("could not show a panel: {error:?}");
        }
    }
}

/// The buttons at the right end of a row of tabs.
fn corner(ui: &mut Ui, workspace: &mut Workspace, panel: Rect, tab: Tab) {
    let room = workspace.alone.room;
    let is_view = matches!(tab, Tab::Scene | Tab::Game | Tab::Nodes | Tab::Input);
    let buttons = if is_view || room != Room::Panel {
        2.0
    } else {
        1.0
    };
    let size = vec2(BUTTON * buttons + 6.0, BAR_HEIGHT - 2.0);
    if panel.width() < size.x + 90.0 {
        return;
    }
    let place = Rect::from_min_size(pos2(panel.right() - size.x, panel.top()), size);
    // Many tabs reach below the buttons.
    ui.painter().rect_filled(place, 0.0, GAPS);
    ui.interact(place, ui.scope_id().with(("corner", tab)), Sense::click());
    let row = egui::Layout::right_to_left(egui::Align::Center);
    let row = egui::UiBuilder::new().max_rect(place).layout(row);
    ui.scope_builder(row, |ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(4.0);
        let (icon, hint) = match room {
            Room::Panel => (
                icons::ARROWS_OUT,
                "Fill the window with it (Shift+F11, or a double-click on the tab)",
            ),
            _ => (icons::ARROWS_IN, "Show all panels again (Shift+F11)"),
        };
        let fill = Tool::new(icon, hint).show(ui);
        workspace.spots.push((format!("fill {tab:?}"), fill.rect));
        if fill.clicked() {
            workspace.toggle_window(Some(tab));
        }
        if buttons > 1.0 {
            let (icon, hint) = match room {
                Room::Screen => (icons::CORNERS_IN, "Leave the full screen (F11 or Esc)"),
                _ => (icons::CORNERS_OUT, "Full screen (F11)"),
            };
            let screen = Tool::new(icon, hint).show(ui);
            workspace
                .spots
                .push((format!("screen {tab:?}"), screen.rect));
            if screen.clicked() {
                workspace.toggle_screen(Some(tab));
            }
        }
    });
}

impl Workspace {
    /// The game on the whole screen. The way out shows at first, and when the mouse comes to
    /// the upper edge.
    fn game_alone(&mut self, ui: &mut Ui, delta: f32) {
        let screen = ui.available_rect_before_wrap();
        self.game_view(ui);
        let pointer = ui.input(|input| input.pointer.latest_pos());
        let is_near = pointer.is_some_and(|at| at.y < screen.top() + NEAR);
        let hint = &mut self.alone.hint;
        *hint = (*hint - delta).max(0.0);
        let shows = *hint > 0.0 || is_near && !self.holds_mouse();
        let context = ui.ctx().clone();
        let shown = context.animate_bool(egui::Id::unique("way out"), shows);
        if shown <= 0.0 {
            return;
        }
        egui::Area::new(egui::Id::unique("way out area"))
            .anchor(Align2::CENTER_TOP, vec2(0.0, 12.0 - 50.0 * (1.0 - shown)))
            .show(&context, |ui| {
                ui.set_opacity(shown);
                widgets::floating(ui, "way out", |ui| {
                    let running = self.play.is_some();
                    let (icon, color, hint) = match running {
                        true => (icons::STOP, ERROR, "Stop (Ctrl+P)"),
                        false => (icons::PLAY, GOOD, "Play (Ctrl+P)"),
                    };
                    let play = Tool::new(icon, hint).color(color).show(ui);
                    self.spots.push(("alone play".into(), play.rect));
                    if play.clicked() {
                        match running {
                            true => self.stop(),
                            false => self.start(),
                        }
                    }
                    let hint = "Esc gives the mouse back first";
                    let out = Tool::new(icons::CORNERS_IN, hint).text("Leave full screen  F11");
                    let out = out.show(ui);
                    self.spots.push(("alone out".into(), out.rect));
                    if out.clicked() {
                        self.toggle_screen(None);
                    }
                });
            });
    }
}
