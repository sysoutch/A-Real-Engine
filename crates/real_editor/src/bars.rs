//! The bars at the top and the bottom of an open project.

use std::time::Duration;

use egui::{pos2, vec2, Align, Layout, Rect, Sense, Ui};
use real_runtime::AssetKind;

use crate::alone::Room;
use crate::console;
use crate::icons;
use crate::panels::create_menu;
use crate::theme::*;
use crate::widgets::{self, entry, entry_with, Tool, LARGE};
use crate::workspace::{file_label, Action, Dialog, Next, Tab, Workspace};

const MENUS: f32 = 30.0;
const TOOLS: f32 = 46.0;
const STATUS: f32 = 28.0;
/// How wide the button for playing is.
const PLAY: f32 = 54.0;
/// The button for more players.
const COMPANY: f32 = 54.0;
/// Room for the gem, which is as high as both rows.
const LOGO: f32 = 64.0;
/// From this width on, the buttons of the bar have texts.
const ROOMY: f32 = 1180.0;
/// How long a message stays.
const MESSAGE: Duration = Duration::from_secs(5);

impl Workspace {
    pub fn top_bar(&mut self, ui: &mut Ui, look: &mut crate::logo::Look) {
        self.spots.clear();
        let mut actions = Vec::new();
        let size = vec2(ui.available_width(), MENUS + TOOLS);
        let (bar, _) = ui.allocate_exact_size(size, Sense::hover());
        let picture = Rect::from_center_size(
            pos2(bar.left() + LOGO * 0.5, bar.center().y),
            egui::Vec2::splat(44.0),
        );
        crate::logo::button(ui, picture, look, &mut self.spots);

        let row = |top: f32, height: f32, left: f32| {
            Rect::from_min_max(
                pos2(bar.left() + left, bar.top() + top),
                pos2(bar.right() - 10.0, bar.top() + top + height),
            )
        };
        let menus = row(2.0, MENUS - 2.0, LOGO);
        let layout = Layout::left_to_right(Align::Center);
        let inside = |rect| egui::UiBuilder::new().max_rect(rect).layout(layout);
        ui.scope_builder(inside(menus), |ui| self.menus(ui, &mut actions));
        ui.scope_builder(inside(row(MENUS, TOOLS, LOGO)), |ui| {
            self.tools(ui, bar, &mut actions);
        });
        self.run_all(actions);
    }

    fn menus(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let style = &mut ui.visuals_mut().widgets;
        style.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
        style.hovered.bg_stroke = egui::Stroke::NONE;
        ui.spacing_mut().item_spacing.x = 2.0;
        let menu = |ui: &mut Ui, name: &str| ui.button(name);
        let file = menu(ui, "File");
        self.spots.push(("menu File".into(), file.rect));
        egui::Popup::menu(&file).show(|ui| self.file_menu(ui));
        let edit = menu(ui, "Edit");
        self.spots.push(("menu Edit".into(), edit.rect));
        egui::Popup::menu(&edit).show(|ui| self.edit_menu(ui, actions));
        let view = menu(ui, "View");
        self.spots.push(("menu View".into(), view.rect));
        egui::Popup::menu(&view).show(|ui| self.view_menu(ui));
        ui.add_enabled_ui(self.play.is_none(), |ui| {
            let create = menu(ui, "Create");
            self.spots.push(("menu Create".into(), create.rect));
            egui::Popup::menu(&create).show(|ui| create_menu(ui, None, actions));
        });
        let assistant = menu(ui, "Assistant");
        self.spots.push(("menu Assistant".into(), assistant.rect));
        egui::Popup::menu(&assistant).show(|ui| self.assistant_menu(ui));

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let updates = self.updates.clone();
            let roomy = ui.ctx().content_rect().width() >= ROOMY;
            let updates = &mut updates.borrow_mut();
            if crate::updates::sign(ui, updates, roomy, &mut self.spots) {
                self.go(Next::Update);
            }
            if updates.has_sign() {
                ui.add_space(8.0);
            }
            let words = |text: &str, color| egui::RichText::new(text).size(BODY).color(color);
            let name = format!(
                "{}  /  {}",
                self.project.settings.name,
                file_label(self.open_name())
            );
            ui.add(egui::Label::new(words(&name, WEAK)).truncate());
        });
    }

    fn file_menu(&mut self, ui: &mut Ui) {
        ui.set_min_width(230.0);
        if entry(ui, icons::FILE_PLUS, GRAY, "New scene…") {
            self.dialog = Some(Dialog::NewScene("scene".into(), None));
        }
        widgets::submenu(ui, icons::FOLDER_OPEN, AMBER, "Open scene", |ui| {
            for (_, name) in self.assets.clone() {
                let is_scene = AssetKind::of(&name) == Some(AssetKind::Scene);
                if is_scene && entry(ui, icons::FILM_SLATE, APRICOT, &file_label(&name)) {
                    self.go(Next::Scene(name));
                }
            }
        });
        if entry_with(ui, icons::FLOPPY_DISK, BLUE, "Save", "Ctrl+S", true).clicked() {
            self.save();
        }
        ui.separator();
        if entry(ui, icons::MOUNTAINS, GREEN, "Worlds…") {
            self.worlds.look_again();
            self.dialog = Some(Dialog::Worlds);
        }
        if entry(ui, icons::CARDS, PINK, "Scene to fake 3D…") {
            self.open_fake_scene();
        }
        if entry(ui, icons::CUBE, PURPLE, "New model…") {
            self.open_new_model(None);
        }
        if entry(ui, icons::EXPORT, CYAN, "Export…") {
            self.dialog = Some(Dialog::Export);
        }
        ui.separator();
        let check = entry_with(
            ui,
            icons::ARROWS_CLOCKWISE,
            GRAY,
            "Check for updates",
            "",
            true,
        );
        self.spots.push(("look now".into(), check.rect));
        if check.clicked() {
            self.updates.borrow_mut().ask();
        }
        let label = widgets::DISCORD_LABEL;
        let discord = entry_with(ui, icons::DISCORD_LOGO, PURPLE, label, "", true);
        self.spots.push(("discord".into(), discord.rect));
        if discord.on_hover_text(widgets::DISCORD_HINT).clicked() {
            widgets::open_discord(ui);
        }
        ui.separator();
        if entry(ui, icons::X_CIRCLE, GRAY, "Close project") {
            self.go(Next::CloseProject);
        }
        if entry(ui, icons::SIGN_OUT, GRAY, "Quit") {
            self.go(Next::Quit);
        }
    }

    fn edit_menu(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        ui.set_min_width(210.0);
        let editing = self.play.is_none();
        let mut item = |icon, name, keys, on| entry_with(ui, icon, GRAY, name, keys, on).clicked();
        let undo = editing && self.can_undo();
        if item(icons::ARROW_U_UP_LEFT, "Undo", "Ctrl+Z", undo) {
            self.undo();
        }
        let redo = editing && self.can_redo();
        if item(icons::ARROW_U_UP_RIGHT, "Redo", "Ctrl+Y", redo) {
            self.redo();
        }
        let some = editing && !self.selection.is_empty();
        if item(icons::COPY, "Duplicate", "Ctrl+D", some) {
            actions.push(Action::Duplicate);
        }
        if item(icons::TRASH, "Delete", "Del", some) {
            actions.push(Action::Delete);
        }
        if item(icons::BROOM, "Clean up…", "", some) {
            actions.push(Action::CleanUp);
        }
        if item(icons::SELECTION_ALL, "Select all", "Ctrl+A", true) {
            actions.push(Action::SelectAll);
        }
    }

    /// All tabs, and how much room they get.
    fn view_menu(&mut self, ui: &mut Ui) {
        ui.set_min_width(230.0);
        for tab in Tab::ALL {
            let (icon, color) = icons::of_tab(tab);
            if entry(ui, icon, color, &format!("{tab:?}")) {
                self.show = Some(tab);
            }
        }
        ui.separator();
        let (icon, name) = match self.alone.room {
            Room::Panel => (icons::ARROWS_OUT, "Fill the window"),
            _ => (icons::ARROWS_IN, "Show all panels"),
        };
        if entry_with(ui, icon, GRAY, name, "Shift+F11", true).clicked() {
            self.toggle_window(None);
        }
        if entry_with(ui, icons::CORNERS_OUT, GRAY, "Full screen", "F11", true).clicked() {
            self.toggle_screen(None);
        }
        if self.has_interface() {
            ui.separator();
            let shown = self.shows_interface();
            let name = match shown {
                true => "Hide the interface in the scene",
                false => "Show the interface in the scene",
            };
            if entry(ui, icons::LAYOUT, PINK, name) {
                self.interface_shown = Some(!shown);
                self.show = Some(Tab::Scene);
            }
        }
    }

    fn assistant_menu(&mut self, ui: &mut Ui) {
        ui.set_max_width(320.0);
        ui.label(
            "An assistant such as Claude can work in this editor while you watch: build \
             scenes, write scripts and play the game.",
        );
        ui.weak("It needs four small files in the project. New projects have them.");
        ui.separator();
        let button = entry_with(ui, icons::ROBOT, BLUE, "Set up for this project", "", true);
        let hint = "Tells assistants where the engine is on this computer, and renews what \
                    they read about it. Your own notes stay. Use it again after an update of the \
                    engine, or on another computer.";
        if button.on_hover_text(hint).clicked() {
            self.set_up_assistant();
        }
    }

    /// The row with the large buttons. Play is in the middle of the window.
    fn tools(&mut self, ui: &mut Ui, bar: Rect, actions: &mut Vec<Action>) {
        let roomy = bar.width() >= ROOMY;
        let text = |text| if roomy { text } else { "" };
        let editing = self.play.is_none();
        ui.spacing_mut().item_spacing.x = 4.0;

        let changed = self.is_changed();
        let color = if changed { BLUE } else { GRAY };
        let hint = match changed {
            true if self.prefab().is_some() => "Save the prefab (Ctrl+S)",
            true => "Save the scene (Ctrl+S)",
            false => "Everything is saved (Ctrl+S)",
        };
        let save = Tool::new(icons::FLOPPY_DISK, hint)
            .large()
            .color(color)
            .show(ui);
        if changed {
            let dot = save.rect.right_top() + vec2(-8.0, 9.0);
            ui.painter().circle_filled(dot, 4.0, YELLOW);
        }
        if save.clicked() {
            self.save();
        }
        let undo = editing && self.can_undo();
        let tool = Tool::new(icons::ARROW_U_UP_LEFT, "Undo (Ctrl+Z)");
        if tool.large().enabled(undo).show(ui).clicked() {
            self.undo();
        }
        let redo = editing && self.can_redo();
        let tool = Tool::new(icons::ARROW_U_UP_RIGHT, "Redo (Ctrl+Y)");
        if tool.large().enabled(redo).show(ui).clicked() {
            self.redo();
        }
        widgets::divider(ui, LARGE);
        let create = Tool::new(icons::PLUS_CIRCLE, "Create an object")
            .text(text("Create"))
            .large()
            .color(GOOD)
            .enabled(editing);
        create.menu(ui, |ui| create_menu(ui, None, actions));
        let left = ui.min_rect().right();

        let width = PLAY + LARGE * 2.0 + COMPANY + 8.0;
        let middle = bar.center().x.max(left + width * 0.5 + 8.0);
        let place = Rect::from_center_size(
            pos2(middle, bar.top() + MENUS + TOOLS * 0.5),
            vec2(width, LARGE + 4.0),
        );
        let layout = Layout::top_down(Align::Min);
        let inside = egui::UiBuilder::new().max_rect(place).layout(layout);
        ui.scope_builder(inside, |ui| self.play_buttons(ui));

        let rest = Rect::from_min_max(
            pos2(place.right() + 8.0, place.top()),
            pos2(bar.right() - 10.0, place.bottom()),
        );
        let layout = Layout::right_to_left(Align::Center);
        let rest = egui::UiBuilder::new().max_rect(rest).layout(layout);
        ui.scope_builder(rest, |ui| {
            let tool = Tool::new(icons::GEAR_SIX, "Settings of the scene and the project");
            if tool.text(text("Settings")).large().show(ui).clicked() {
                self.selection.clear();
                self.material = None;
                self.show = Some(Tab::Inspector);
            }
            let tool = Tool::new(
                icons::EXPORT,
                "Make a game for computers or browsers of this project",
            );
            if tool
                .text(text("Export"))
                .large()
                .color(CYAN)
                .show(ui)
                .clicked()
            {
                self.dialog = Some(Dialog::Export);
            }
            let tool = Tool::new(icons::MOUNTAINS, "Make worlds from text");
            if tool
                .text(text("Worlds"))
                .large()
                .color(GREEN)
                .show(ui)
                .clicked()
            {
                self.worlds.look_again();
                self.dialog = Some(Dialog::Worlds);
            }
            crate::new_model::bar_button(ui, self, !text("New model").is_empty());
        });
    }

    fn play_buttons(&mut self, ui: &mut Ui) {
        let mut toggle = false;
        widgets::group(ui, |ui| {
            let running = self.play.is_some();
            let (icon, color, hint) = match running {
                false => (icons::PLAY, GOOD, "Play (Ctrl+P)"),
                true => (
                    icons::STOP,
                    ERROR,
                    "Stop (Ctrl+P). The scene goes back to how it was.",
                ),
            };
            // A prefab alone is no game.
            let playable = self.prefab().is_none();
            let hint = match playable {
                true => hint,
                false => "Go back to the scene to play it",
            };
            let button = Tool::new(icon, hint).large().color(color);
            let play = button.wide(PLAY).enabled(playable).show(ui);
            self.spots.push(("play".into(), play.rect));
            toggle = play.clicked();
            let paused = self.play.as_ref().is_some_and(|play| play.paused);
            self.company_button(ui);
            let pause = Tool::new(icons::PAUSE, "Pause")
                .large()
                .on(paused)
                .enabled(running);
            let step = Tool::new(icons::SKIP_FORWARD, "Go on by one sixtieth of a second")
                .large()
                .enabled(paused);
            let (pause, step) = (pause.show(ui).clicked(), step.show(ui).clicked());
            if let Some(play) = &mut self.play {
                play.paused ^= pause;
                play.step |= step;
            }
        });
        if toggle {
            match self.play {
                Some(_) => self.stop(),
                None => self.start(),
            }
        }
    }

    /// What just happened on the left, and how things are on the right.
    pub fn status_bar(&mut self, ui: &mut Ui) {
        let size = vec2(ui.available_width(), STATUS);
        let layout = Layout::left_to_right(Align::Center);
        ui.allocate_ui_with_layout(size, layout, |ui| {
            ui.set_min_size(size);
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.add_space(8.0);
            let (errors, warnings) = console::problems();
            for (icon, color, count, what) in [
                (icons::X_CIRCLE, ERROR, errors, "errors"),
                (icons::WARNING, WARN, warnings, "warnings"),
            ] {
                let color = if count > 0 { color } else { FAINT };
                let text = count.to_string();
                let hint = format!("{count} {what} in the console");
                let tool = Tool::new(icon, &hint).text(&text).color(color).slim();
                if tool.show(ui).clicked() {
                    self.show = Some(Tab::Console);
                }
            }
            widgets::divider(ui, STATUS);

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(10.0);
                let (icon, color, text) = match (&self.play, self.is_changed()) {
                    (Some(play), _) if play.paused => (icons::PAUSE_CIRCLE, YELLOW, "Paused"),
                    (Some(_), _) => (icons::PLAY_CIRCLE, GOOD, "Playing"),
                    (None, true) => (icons::PENCIL_SIMPLE, YELLOW, "Unsaved changes"),
                    (None, false) => (icons::CHECK_CIRCLE, GOOD, "Saved"),
                };
                ui.label(widgets::label(icon, color, text));
                if let Some((true, did)) = crate::assistant::activity() {
                    widgets::divider(ui, STATUS);
                    let text = did.unwrap_or_else(|| "Assistant at work".into());
                    let label = widgets::label(icons::ROBOT, BLUE, &text);
                    ui.add(egui::Label::new(label).truncate())
                        .on_hover_text("An assistant is working in this editor");
                }
                // What is left between the two sides belongs to the message.
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let message = self.message.as_ref();
                    let fresh = message.filter(|(_, since)| since.elapsed() < MESSAGE);
                    let points_hint = self.points_hint();
                    let words = match (fresh, &self.play, self.selection.len()) {
                        (Some((text, _)), ..) => {
                            let label = widgets::label(icons::INFO, YELLOW, text);
                            ui.add(egui::Label::new(label).truncate());
                            return;
                        }
                        (None, Some(_), _) if self.game_focus => {
                            "The game has the mouse and the keyboard. Esc gives them back."
                        }
                        (None, Some(_), _) => "Click into the game to play it.",
                        (None, None, _)
                            if self.tool == crate::gizmo::Tool::Shape && self.camera.two_d =>
                        {
                            "Hold the mouse button to paint. Ctrl erases, Alt picks a tile up. 1 to 5 change the tool."
                        }
                        (None, None, _) if self.tool == crate::gizmo::Tool::Shape => {
                            "Hold the mouse button to shape. 1 to 5 change the brush, [ and ] its size."
                        }
                        (None, None, _) if points_hint.is_some() => {
                            points_hint.unwrap_or_default()
                        }
                        (None, None, 0) if self.camera.two_d => {
                            "Right mouse button moves the view, the wheel zooms."
                        }
                        (None, None, 0) => {
                            "Hold the right mouse button to look around, and fly with W A S D."
                        }
                        (None, None, _) => {
                            "Q W E R change the tool, F looks at the object, Ctrl snaps."
                        }
                    };
                    let words = egui::RichText::new(words).size(SMALL).color(FAINT);
                    ui.add(egui::Label::new(words).truncate());
                });
            });
        });
    }
}
