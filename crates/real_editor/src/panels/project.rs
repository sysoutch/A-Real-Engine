//! The settings of the project.

use super::made_with;
use crate::icons;
use crate::inspector;
use crate::parts::Shown;
use crate::templates;
use crate::theme::*;
use crate::widgets::{self, Tool as Button};
use crate::workspace::{file_label, Tab, Workspace};
use egui::{vec2, RichText, Ui};
use real_engine::prelude::FrameStats;
use real_runtime::{AssetKind, ProjectSettings};

impl Workspace {
    pub(super) fn project_settings(&mut self, ui: &mut Ui) {
        let mut settings = self.project.settings.clone();
        inspector::grid(ui, "project", |ui| {
            inspector::name(ui, "Name");
            let field = egui::TextEdit::singleline(&mut settings.name);
            ui.add(field.desired_width(f32::INFINITY));
            ui.end_row();
            inspector::name(ui, "Icon");
            let label = |icon: &str| match icon {
                "" => "The engine's gem".to_string(),
                icon => file_label(icon).to_string(),
            };
            widgets::combo("icon of the game")
                .selected_text(label(&settings.icon))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut settings.icon, String::new(), label(""));
                    for (_, name) in self.assets.iter().filter(|a| a.0 == AssetKind::Image) {
                        ui.selectable_value(&mut settings.icon, name.clone(), label(name));
                    }
                })
                .response
                .on_hover_text(
                    "What Windows shows for the exported game: on its file, its window and in the taskbar. Best is a square image of 256 pixels or more.",
                );
            ui.end_row();
            inspector::name(ui, "Version");
            let field = egui::TextEdit::singleline(&mut settings.version)
                .hint_text("1.0.0")
                .desired_width(f32::INFINITY);
            let field = ui.add(field).on_hover_text(
                "The version of your game, such as 1.2.0. Windows shows it in the properties of the exported program. Raise it for each version that you give away.",
            );
            self.spots.push(("version".into(), field.rect));
            ui.end_row();
            inspector::name(ui, "Publisher");
            let field = egui::TextEdit::singleline(&mut settings.publisher)
                .hint_text("Nobody named")
                .desired_width(f32::INFINITY);
            ui.add(field).on_hover_text(
                "You or your studio. Windows shows it as the company of the exported program. It does not replace a signature: Windows still warns about programs that are not signed.",
            );
            ui.end_row();
            inspector::name(ui, "First scene");
            widgets::combo("first scene")
                .selected_text(file_label(&settings.main_scene))
                .show_ui(ui, |ui| {
                    for (_, name) in self.assets.iter().filter(|a| a.0 == AssetKind::Scene) {
                        let label = file_label(name);
                        ui.selectable_value(&mut settings.main_scene, name.clone(), label);
                    }
                });
            ui.end_row();
            made_with::settings(
                ui,
                &mut settings.made_with,
                &self.assets,
                &self.project,
                &mut self.spots,
            );
            inspector::name(ui, "Interface theme");
            let theme = settings.theme.name().unwrap_or("Your own");
            let hint = "Colors, corners and fonts of all ready-made interface parts";
            let button = Button::new(icons::PALETTE, hint).text(theme).color(PINK);
            if button.raised().show(ui).clicked() {
                self.parts.shown = Shown::Theme;
                self.show = Some(Tab::Interface);
            }
            ui.end_row();
            inspector::name(ui, "Input");
            let shown = match &*settings.input {
                "" => "Usual actions".into(),
                file => file_label(file),
            };
            let hint = "What players can do, and the keys, buttons and fingers for it";
            let button = Button::new(icons::KEYBOARD, hint)
                .text(&shown)
                .color(PURPLE);
            if button.raised().show(ui).clicked() {
                self.show = Some(Tab::Input);
            }
            ui.end_row();
            inspector::name(ui, "Lobby");
            let hint = "The server through which players find each other over the internet, such as wss://lobby.example.com. It runs on Cloudflare or on your own server, as the guide Playing together shows. Empty, the computer of the host does it, which is enough in one house.";
            let field = egui::TextEdit::singleline(&mut settings.lobby)
                .hint_text("The host's computer")
                .desired_width(f32::INFINITY);
            let field = ui.add(field).on_hover_text(hint);
            self.spots.push(("lobby".into(), field.rect));
            ui.end_row();
            inspector::name(ui, "Relay only");
            let hint = "Players connect through a server in between, a relay (TURN), instead of directly. So nobody learns the network address (IP) of another player. The lobby has to hand out a relay, as the guide Playing together shows. A script can choose it for one match with relay_only in net.host and net.join.";
            ui.horizontal(|ui| {
                let check = widgets::check(ui, &mut settings.relay_only).on_hover_text(hint);
                self.spots.push(("relay only".into(), check.rect));
                if settings.relay_only && settings.lobby.trim().is_empty() {
                    let note = RichText::new("Needs a lobby with a relay").size(12.0);
                    let note = egui::Label::new(note.color(WEAK)).wrap();
                    ui.add(note).on_hover_text(hint);
                }
            });
            ui.end_row();
            inspector::name(ui, "2D game");
            widgets::check(ui, &mut settings.two_d);
            ui.end_row();
            inspector::name(ui, "Platforms");
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                for platform in templates::PLATFORMS {
                    let wanted = settings.platforms.contains(&platform);
                    let only_one = wanted && settings.platforms.len() == 1;
                    let name = templates::platform_label(platform);
                    let hint = match only_one {
                        true => format!("{name}. A game needs at least one platform."),
                        false => name.to_string(),
                    };
                    let button = Button::new(icons::of_platform(platform), &hint);
                    let button = button.on(wanted).raised().show(ui);
                    if button.clicked() && !only_one {
                        settings.platforms.retain(|other| *other != platform);
                        if !wanted {
                            settings.platforms.push(platform);
                        }
                    }
                }
            });
            ui.end_row();
            inspector::name(ui, "Pixel art");
            widgets::check(ui, &mut settings.pixel_art)
                .on_hover_text("Keep hard pixel edges. Applies when the project is opened again.");
            ui.end_row();
            inspector::name(ui, "Compress images");
            self.compression(ui, &mut settings);
            ui.end_row();
            if settings.compress_images && !settings.exact_images.is_empty() {
                inspector::name(ui, "Exact images");
                self.exact_images(ui, &mut settings);
                ui.end_row();
            }
            inspector::name(ui, "Frame limit");
            let hint = "The game draws at most about so many pictures a second. It takes the nearest rate at which each stays on the screen equally long, so that movement looks even: 72 instead of 60 on a screen with 144 Hz. Without a limit, a fast screen keeps the graphics card busy and loud for little. A script can change it with quality.set_frame_limit, for a menu.";
            let limits = [30, 60, 90, 120, 144, 240, 0];
            frames(
                (ui, &mut self.spots),
                "frame limit",
                &mut settings.most_frames,
                &limits,
                hint,
            );
            ui.end_row();
            inspector::name(ui, "V-Sync");
            let mut waits = !settings.free_frames;
            widgets::check(ui, &mut waits).on_hover_text(
                "Each picture waits until the display begins its next turn (vertical synchronization). Without it an exported game draws as many as the computer can, up to the frame limit, and answers the mouse sooner, but fast movement can show a horizontal tear. A script can change it with quality.set_wait_for_display.",
            );
            settings.free_frames = !waits;
            ui.end_row();
            inspector::name(ui, "In the background");
            let hint = "The most pictures a second while another window is in front of the game. It goes on, but leaves the computer to the other program.";
            let limits = [5, 15, 30, 60, 0];
            let slow = &mut settings.most_frames_in_background;
            frames((ui, &mut self.spots), "frames behind", slow, &limits, hint);
            ui.end_row();
            inspector::name(ui, "While paused");
            let hint = "The most pictures a second while the game is paused, which is when its time stands still. A still picture behind a menu needs no more, and the computer stays cool. A game that pauses in its own way says so with quality.set_resting, and quality.set_paused_frame_limit changes the limit.";
            let limits = [15, 30, 60, 0];
            let paused = &mut settings.most_frames_in_pause;
            frames(
                (ui, &mut self.spots),
                "frames paused",
                paused,
                &limits,
                hint,
            );
            ui.end_row();
            inspector::name(ui, "Automatic quality");
            widgets::check(ui, &mut settings.auto_quality).on_hover_text(
                "The exported game gets a smaller and then a simpler picture by itself where a computer or phone cannot keep up. A script can change it with quality.auto.",
            );
            ui.end_row();
            let javascript = self.javascript();
            if javascript.any {
                inspector::name(ui, "Fast JavaScript");
                let mut fast = javascript.is_fast(settings.fast_javascript);
                let check = widgets::check(ui, &mut fast);
                if check
                    .on_hover_text(crate::export::FAST_JAVASCRIPT)
                    .changed()
                {
                    settings.fast_javascript = javascript.wish(fast);
                }
                ui.end_row();
            }
            inspector::name(ui, "Fix mouse jumps");
            widgets::check(ui, &mut settings.fix_mouse_jumps).on_hover_text(
                "Browsers sometimes report a mouse movement that never happened, and the view snaps around. This leaves such jumps out. Only matters for games in a browser.",
            );
            ui.end_row();
            inspector::name(ui, "Full screen");
            widgets::check(ui, &mut settings.full_screen).on_hover_text(
                "The exported game opens on the whole screen instead of in a window. In a browser, it goes there with the first click. A script can change it with display.set_full_screen.",
            );
            ui.end_row();
            inspector::name(ui, "Full screen keys");
            widgets::check(ui, &mut settings.full_screen_keys).on_hover_text(
                "Players turn between the whole screen and a window with F11 or Alt+Enter. Turn it off if the game needs these keys for something else.",
            );
            ui.end_row();
            inspector::name(ui, "Phone full screen");
            widgets::check(ui, &mut settings.full_screen_on_phones).on_hover_text(
                "Hides the address bar of a phone's browser: the exported game fills the screen from the first touch on. iPhones only do that for games on the home screen.",
            );
            ui.end_row();
        });
        if settings != self.project.settings {
            self.project.settings = settings;
            self.show_image_settings();
            if let Err(error) = self.project.save() {
                log::error!("{error}");
            }
        }
    }

    /// Whether images are compressed on the graphics card, and what that saves.
    fn compression(&mut self, ui: &mut Ui, settings: &mut ProjectSettings) {
        let stats = self.live.app.world.get_resource::<FrameStats>().copied();
        ui.horizontal(|ui| {
            let check = widgets::check(ui, &mut settings.compress_images).on_hover_text(
                "Images on models take a quarter of the memory of the graphics card. Files stay as they are. Pixel art, sprites, the interface and small images are never compressed. To leave out one image or model, click it in the content with the right mouse button.",
            );
            self.spots.push(("compress images".into(), check.rect));
            let Some(stats) = stats.filter(|stats| stats.image_memory > 0) else {
                return;
            };
            let megabytes = |bytes: u64| format!("{:.1} MB", bytes as f64 / 1e6);
            let now = megabytes(stats.image_memory);
            let exact = stats.image_memory + stats.image_memory_saved;
            let words = match 100 * stats.image_memory_saved / exact {
                less if less > 0 && settings.compress_images => format!("{now}, {less}% less"),
                _ => now.clone(),
            };
            let hint = format!(
                "The images in the view take {now} on the graphics card. As they are, it would be {}.",
                megabytes(exact)
            );
            let words = RichText::new(words).size(12.0).color(WEAK);
            ui.add(egui::Label::new(words).truncate()).on_hover_text(hint);
        });
    }

    /// The files that are left out, each with a button to compress it again.
    fn exact_images(&mut self, ui: &mut Ui, settings: &mut ProjectSettings) {
        let mut freed = None;
        ui.vertical(|ui| {
            for name in &settings.exact_images {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let hint = format!("Compress {} again", file_label(name));
                    let button = Button::new(icons::X, &hint).show(ui);
                    self.spots.push((format!("compress {name}"), button.rect));
                    if button.clicked() {
                        freed = Some(name.clone());
                    }
                    let words = RichText::new(file_label(name)).size(12.0);
                    ui.add(egui::Label::new(words).truncate())
                        .on_hover_text(name);
                });
            }
        });
        if let Some(name) = freed {
            settings.exact_images.retain(|file| *file != name);
        }
    }
}

/// Where things are on the screen, for clicks in tests.
type Spots = Vec<(String, egui::Rect)>;

/// A choice of how many pictures a second there are at most. 0 is no limit.
fn frames(
    (ui, spots): (&mut Ui, &mut Spots),
    id: &str,
    most: &mut u32,
    choices: &[u32],
    hint: &str,
) {
    let words = |most: u32| match most {
        0 => "No limit".to_string(),
        most => format!("{most} a second"),
    };
    let list = widgets::combo(id).selected_text(words(*most));
    let shown = list.show_ui(ui, |ui| {
        for &choice in choices {
            let entry = ui.selectable_value(most, choice, words(choice));
            spots.push((format!("{id} {choice}"), entry.rect));
        }
    });
    spots.push((id.into(), shown.response.rect));
    shown.response.on_hover_text(hint);
}
