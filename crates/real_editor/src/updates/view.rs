//! How a new version is shown: a quiet sign in the hub's menu and in the bar
//! of an open project, and a card that opens when it is clicked. Nothing
//! opens by itself.

use egui::{pos2, vec2, Rect, Response, RichText, Sense, Ui};

use super::{own_version, Problem, Release, Said, Stage, Updates};
use crate::hub::widgets as large;
use crate::icons;
use crate::theme::*;
use crate::widgets::{self, Tool};

const CARD_WIDTH: f32 = 340.0;
/// Where the news scrolls if a window is too low for all of it.
const ROOM_BESIDE: f32 = 330.0;
/// What looking for new versions means.
pub const ABOUT: &str = "Once a day the editor reads one small file from arealengine.com, which \
                     names the newest version. It sends nothing about you or your projects.";

type Spots = Vec<(String, Rect)>;

/// Megabytes, as the website counts them.
fn size(bytes: u64) -> String {
    match bytes {
        0 => "0 MB".into(),
        1..=999_999 => "less than 1 MB".into(),
        _ => format!("{:.0} MB", bytes as f64 / 1e6),
    }
}

fn percent(have: u64, all: u64) -> u64 {
    (have * 100).checked_div(all).unwrap_or(0).min(100)
}

fn problem(problem: &Problem) -> String {
    match problem {
        Problem::NoRoom(needed) => format!(
            "There is not enough room on the disk. It takes {} for a moment.",
            size(*needed)
        ),
        Problem::Connection => {
            "The connection broke off. What is there stays, and trying again goes on from it."
                .into()
        }
        Problem::NotThere => "GitHub does not have the file right now. Try again later.".into(),
        Problem::Wrong => "What arrived is not the file that was released, so it was deleted. \
                           Nothing was installed. Try again, and if it happens once more, \
                           please tell us on GitHub."
            .into(),
        Problem::Busy => "Another window of the editor is downloading it already.".into(),
        Problem::OtherWindow(Some(project)) => {
            format!("Another window of the editor is open, with {project}. Close it first.")
        }
        Problem::OtherWindow(None) => {
            "Another window of the editor is open. Close it first.".into()
        }
        Problem::NotStarted => {
            "The installer did not start, so nothing was changed. If Windows asked for \
             permission, it needs a yes."
                .into()
        }
        Problem::Other(words) => format!("That did not work: {words}"),
    }
}

/// The icon and the words of the sign.
fn words(updates: &Updates, release: &Release, short: bool) -> (&'static str, String) {
    let version = &release.version;
    let all = release.bytes;
    match &updates.stage {
        Stage::Found if short => (icons::DOWNLOAD_SIMPLE, format!("Version {version}")),
        Stage::Found => (icons::DOWNLOAD_SIMPLE, format!("Get version {version}")),
        Stage::Loading(_, true) => (icons::WIFI_SLASH, "Trying again…".into()),
        Stage::Loading(have, _) => {
            let part = percent(*have, all);
            let text = match short {
                true => format!("{part} %"),
                false => format!("Downloading, {part} %"),
            };
            (icons::DOWNLOAD_SIMPLE, text)
        }
        Stage::Checking => (icons::SHIELD_CHECK, "Checking…".into()),
        Stage::Stopped(_) => (icons::PAUSE, "Download stopped".into()),
        Stage::Failed(_) => (icons::WARNING, "Update failed".into()),
        Stage::Ready(_) if short => (icons::ROCKET_LAUNCH, "Update ready".into()),
        Stage::Ready(_) => (icons::ROCKET_LAUNCH, format!("Install version {version}")),
        Stage::Starting => (icons::ROCKET_LAUNCH, "Installing…".into()),
        Stage::Updated => (icons::CHECK_CIRCLE, format!("New in {version}")),
        Stage::NotInstalled => (icons::WARNING, "Update failed".into()),
    }
}

/// The entry in the hub's menu. Returns whether to install now.
pub fn hub_entry(
    ui: &mut Ui,
    updates: &mut Updates,
    row: Rect,
    narrow: bool,
    spots: &mut Spots,
) -> bool {
    let Some(release) = updates.news().cloned() else {
        return false;
    };
    let (icon, label) = words(updates, &release, false);
    let entry = large::menu_news(ui, row, icon, &label, narrow);
    let entry = if narrow {
        entry.on_hover_text(label)
    } else {
        entry
    };
    spots.push(("newer version".into(), row));
    card(
        ui,
        updates,
        &release,
        entry,
        egui::RectAlign::RIGHT_END,
        spots,
    )
}

/// The button in the hub's menu that looks right now.
pub fn hub_check(ui: &mut Ui, updates: &mut Updates, row: Rect, narrow: bool, spots: &mut Spots) {
    let (mut icon, mut color, label) = check_words(updates);
    if narrow && !updates.is_looking() {
        (icon, color) = match updates.said() {
            Some((Said::Newest, _)) => (icons::CHECK_CIRCLE, GOOD),
            Some((Said::NoAnswer, _)) => (icons::WIFI_SLASH, WARN),
            None => (icon, color),
        };
    }
    let mut response = large::menu_button(ui, row, (icon, color), label, narrow);
    if narrow {
        // There is no room for the answer below it.
        let (version, look, _) = answer(updates);
        response = response.on_hover_text(format!("{label}\n{version}\n{look}").trim_end());
    }
    spots.push(("check for updates".into(), row));
    if response.clicked() {
        updates.look_now();
    }
}

/// Below that button: this version, and what the last look came to. Both
/// lines always have their room, so that nothing moves.
pub fn hub_version(ui: &Ui, updates: &Updates, place: Rect) {
    let (version, look, color) = answer(updates);
    let newest = matches!(updates.said(), Some((Said::Newest, _)));
    let lines = [(version, if newest { GOOD } else { WEAK }), (look, color)];
    for (index, (words, color)) in lines.into_iter().enumerate() {
        let at = place.left_top() + vec2(0.0, 18.0 * index as f32);
        let top = egui::Align2::LEFT_TOP;
        ui.painter().text(at, top, words, font(SMALL), color);
    }
}

fn check_words(updates: &Updates) -> (&'static str, egui::Color32, &'static str) {
    match updates.said() {
        _ if updates.is_looking() => (icons::ARROWS_CLOCKWISE, ACCENT, "Looking…"),
        Some((Said::NoAnswer, _)) => (icons::ARROWS_CLOCKWISE, WARN, "Try again"),
        _ => (icons::ARROWS_CLOCKWISE, TEXT, "Check for updates"),
    }
}

/// What is known about this version, and the last look with its color.
fn answer(updates: &Updates) -> (String, String, egui::Color32) {
    let own = own_version();
    let version = format!("Version {own}");
    match updates.said() {
        _ if updates.is_looking() => (version, "Asking arealengine.com…".into(), WEAK),
        Some((Said::Newest, time)) => (
            format!("{version} is the newest"),
            format!("Looked at {time}"),
            FAINT,
        ),
        Some((Said::NoAnswer, time)) => (version, format!("No connection at {time}"), WARN),
        None => (version, String::new(), FAINT),
    }
}

/// The sign in the bar of an open project. Returns whether to install now.
pub fn sign(ui: &mut Ui, updates: &mut Updates, roomy: bool, spots: &mut Spots) -> bool {
    if updates.asked {
        answer_sign(ui, updates, roomy, spots);
        return false;
    }
    let Some(release) = updates.news().cloned() else {
        return false;
    };
    let (icon, label) = words(updates, &release, true);
    let color = match updates.stage {
        Stage::Failed(_) | Stage::NotInstalled => WARN,
        Stage::Updated | Stage::Ready(_) => GOOD,
        _ => ACCENT,
    };
    let hint = match updates.stage {
        Stage::Updated => format!("You have version {} now", release.version),
        _ => format!("Version {} of A Real Engine", release.version),
    };
    let tool = Tool::new(icon, &hint).color(color).slim();
    let shown = tool.text(if roomy { &label } else { "" }).show(ui);
    spots.push(("newer version".into(), shown.rect));
    card(
        ui,
        updates,
        &release,
        shown,
        egui::RectAlign::BOTTOM_END,
        spots,
    )
}

/// The same place, while and after the user asked in the menu whether there is
/// a newer version. It goes when its card is closed.
fn answer_sign(ui: &mut Ui, updates: &mut Updates, roomy: bool, spots: &mut Spots) {
    let own = own_version();
    let said = updates.said().map(|(said, time)| (said, time.to_string()));
    let (icon, color, label, title, below) = match said {
        _ if updates.is_looking() => (
            icons::ARROWS_CLOCKWISE,
            ACCENT,
            "Looking…",
            "Looking for a newer version",
            format!("You have {own}. Asking arealengine.com…"),
        ),
        Some((Said::NoAnswer, time)) => (
            icons::WIFI_SLASH,
            WARN,
            "No connection",
            "No connection",
            format!("arealengine.com did not answer at {time}."),
        ),
        said => (
            icons::CHECK_CIRCLE,
            GOOD,
            "Newest version",
            "You have the newest version",
            match said {
                Some((_, time)) => format!("It is {own}. Looked at {time}."),
                None => format!("It is {own}."),
            },
        ),
    };
    let failed = icon == icons::WIFI_SLASH;
    let tool = Tool::new(icon, title).color(color).slim();
    let anchor = tool.text(if roomy { label } else { "" }).show(ui);
    let window = ui.ctx().content_rect();
    let mut open = updates.open;
    popup(ui, &anchor, egui::RectAlign::BOTTOM_END, &mut open).show(|ui| {
        ui.set_width(CARD_WIDTH.min(window.width() - 60.0));
        ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
        title_row(ui, icon, color, title, &below);
        if updates.is_looking() {
            return;
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if failed {
                let again = widgets::primary(ui, icons::ARROWS_CLOCKWISE, "Try again", true);
                spots.push(("try again".into(), again.rect));
                if again.clicked() {
                    updates.look_now();
                }
            }
            if widgets::secondary(ui, "", "Close").clicked() {
                updates.open = false;
            }
        });
    });
    updates.open &= open;
    if !updates.open && !updates.opens {
        updates.asked = false;
    }
}

/// The group in the settings of a project.
pub fn section(ui: &mut Ui, updates: &mut Updates, spots: &mut Spots) {
    crate::inspector::grid(ui, "engine", |ui| {
        crate::inspector::name(ui, "Version");
        ui.label(own_version());
        ui.end_row();
        crate::inspector::name(ui, "Look once a day").on_hover_text(ABOUT);
        let mut on = updates.looks;
        let check = widgets::check(ui, &mut on).on_hover_text(ABOUT);
        spots.push(("look for updates".into(), check.rect));
        if check.changed() {
            updates.set_looks(on);
        }
        ui.end_row();
    });
    if updates.said().is_some() || updates.is_looking() {
        let (version, look, color) = answer(updates);
        if color == FAINT {
            ui.label(RichText::new(version).size(SMALL).color(GOOD));
        }
        ui.label(RichText::new(look).size(SMALL).color(color));
    }
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        let (icon, color, label) = check_words(updates);
        let tool = Tool::new(icon, "Looks for a new version now");
        let look = tool.text(label).color(color).raised().show(ui);
        spots.push(("check for updates".into(), look.rect));
        if look.clicked() {
            updates.look_now();
        }
        if let Some(release) = updates.news().cloned() {
            let (icon, label) = words(updates, &release, false);
            let tool = Tool::new(icon, "").text(&label).color(ACCENT).raised();
            if tool.show(ui).clicked() {
                updates.show();
            }
        }
    });
}

/// The card about a version, beside what was clicked. Returns whether to
/// install now.
fn card(
    ui: &Ui,
    updates: &mut Updates,
    release: &Release,
    anchor: Response,
    side: egui::RectAlign,
    spots: &mut Spots,
) -> bool {
    if anchor.clicked() && !updates.open {
        updates.opens = true;
    }
    let mut open = updates.open;
    let window = ui.ctx().content_rect();
    let mut install = false;
    popup(ui, &anchor, side, &mut open).show(|ui| {
        ui.set_width(CARD_WIDTH.min(window.width() - 60.0));
        ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
        head(ui, updates, release);
        news(ui, release, window.height() - ROOM_BESIDE);
        ui.add_space(8.0);
        install = foot(ui, updates, release, spots);
    });
    // A button of the card may have closed it.
    updates.open &= open;
    install
}

fn popup<'a>(
    ui: &Ui,
    anchor: &Response,
    side: egui::RectAlign,
    open: &'a mut bool,
) -> egui::Popup<'a> {
    egui::Popup::from_response(anchor)
        .open_bool(open)
        .align(side)
        .gap(8.0)
        .frame(egui::Frame::popup(ui.style()).inner_margin(16))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
}

fn head(ui: &mut Ui, updates: &Updates, release: &Release) {
    let version = &release.version;
    let own = own_version();
    if updates.stage == Stage::Updated {
        let title = format!("This is version {version}");
        let below = "The update is finished.";
        return title_row(ui, icons::CHECK_CIRCLE, GOOD, &title, below);
    }
    let title = format!("Version {version} is out");
    let below = match release.bytes {
        0 => format!("You have {own}"),
        bytes => format!("You have {own}. The new one is {}.", size(bytes)),
    };
    title_row(ui, icons::DOWNLOAD_SIMPLE, ACCENT, &title, &below);
}

fn title_row(ui: &mut Ui, icon: &str, color: egui::Color32, title: &str, below: &str) {
    ui.horizontal(|ui| {
        widgets::badge(ui, icon, color, 40.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(title).font(medium(17.0)));
            ui.label(RichText::new(below).size(SMALL).color(WEAK));
        });
    });
}

fn news(ui: &mut Ui, release: &Release, room: f32) {
    ui.add_space(6.0);
    let area = egui::ScrollArea::vertical().max_height(room.max(60.0));
    area.show(ui, |ui| {
        for line in &release.news {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let (dot, _) = ui.allocate_exact_size(vec2(14.0, 18.0), Sense::hover());
                let at = pos2(dot.left() + 4.0, dot.center().y);
                ui.painter().circle_filled(at, 2.2, WEAK);
                ui.add(egui::Label::new(line).wrap().selectable(false));
            });
        }
    });
    let label = match release.news.is_empty() {
        true => "What is new",
        false => "Everything that is new",
    };
    let link = RichText::new(label).size(SMALL);
    let link = ui.link(link).on_hover_text(release.page());
    if link.clicked() {
        super::system::open_page(&release.page());
    }
}

/// How far it is, and what can be done. Returns whether to install now.
fn foot(ui: &mut Ui, updates: &mut Updates, release: &Release, spots: &mut Spots) -> bool {
    let mut install = false;
    let mut spot = |name: &str, response: Response| {
        spots.push((name.into(), response.rect));
        response.clicked()
    };
    let note = |ui: &mut Ui, icon: &str, color, words: &str| {
        ui.horizontal_top(|ui| {
            let words = RichText::new(words).size(SMALL).color(color);
            let (place, _) = ui.allocate_exact_size(vec2(16.0, 15.0), Sense::hover());
            let middle = egui::Align2::CENTER_CENTER;
            large::sign_at(ui.painter(), place.center(), middle, icon, 15.0, color);
            ui.add(egui::Label::new(words).selectable(false).wrap());
        });
        ui.add_space(6.0);
    };
    let all = release.bytes;
    match updates.stage.clone() {
        Stage::Found | Stage::NotInstalled if !updates.can_install() => {
            let why = match updates.installed {
                Some(_) => "This version cannot be checked from here. Get it from its page.",
                None => {
                    "This editor was not put here by the Windows installer, so it cannot \
                     replace itself. Get the new version from its page."
                }
            };
            note(ui, icons::INFO, WEAK, why);
            ui.horizontal(|ui| {
                let page = widgets::primary(ui, icons::ARROW_SQUARE_OUT, "Open its page", true);
                if spot("open release", page) {
                    super::system::open_page(&release.page());
                }
                if spot("later", widgets::secondary(ui, "", "Later")) {
                    updates.later();
                }
            });
            leave_out(ui, updates, spots);
        }
        Stage::Found => {
            ui.horizontal(|ui| {
                let load = widgets::primary(ui, icons::DOWNLOAD_SIMPLE, "Download", true);
                if spot("download", load) {
                    updates.download();
                }
                if spot("later", widgets::secondary(ui, "", "Later")) {
                    updates.later();
                }
            });
            leave_out(ui, updates, spots);
        }
        Stage::Loading(have, waits) => {
            let (icon, color, words) = match waits {
                true => (
                    icons::WIFI_SLASH,
                    WARN,
                    "The connection broke off. Trying again…".to_string(),
                ),
                false => (
                    icons::DOWNLOAD_SIMPLE,
                    WEAK,
                    format!("{} of {}", size(have), size(all)),
                ),
            };
            note(ui, icon, color, &words);
            bar(ui, have, all, if waits { WARN } else { ACCENT });
            ui.horizontal(|ui| {
                if spot("stop", widgets::secondary(ui, icons::STOP, "Stop")) {
                    updates.stop();
                }
                ui.weak("You can go on working.");
            });
        }
        Stage::Checking => {
            note(ui, icons::SHIELD_CHECK, WEAK, "Checking the file…");
            bar(ui, all, all, ACCENT);
        }
        Stage::Stopped(have) => {
            let words = format!("Stopped at {} of {}.", size(have), size(all));
            note(ui, icons::PAUSE, WEAK, &words);
            bar(ui, have, all, WEAK);
            ui.horizontal(|ui| {
                let go_on = widgets::primary(ui, icons::DOWNLOAD_SIMPLE, "Go on", true);
                if spot("download", go_on) {
                    updates.download();
                }
                if spot("later", widgets::secondary(ui, "", "Later")) {
                    updates.later();
                }
            });
            leave_out(ui, updates, spots);
        }
        Stage::Failed(why) => {
            note(ui, icons::WARNING, WARN, &problem(&why));
            ui.horizontal(|ui| {
                let again = widgets::primary(ui, icons::ARROWS_CLOCKWISE, "Try again", true);
                if spot("download", again) {
                    updates.download();
                }
                let page = widgets::secondary(ui, icons::ARROW_SQUARE_OUT, "Open its page");
                if spot("open release", page) {
                    super::system::open_page(&release.page());
                }
            });
            leave_out(ui, updates, spots);
        }
        Stage::Ready(_) => {
            note(ui, icons::SHIELD_CHECK, GOOD, "Downloaded and checked.");
            ui.horizontal(|ui| {
                let now = widgets::primary(ui, icons::ROCKET_LAUNCH, "Install and reopen", true);
                install = spot("install", now);
                if spot("later", widgets::secondary(ui, "", "Later")) {
                    updates.later();
                }
            });
            ui.add_space(4.0);
            ui.weak(
                RichText::new(
                    "The editor closes for about a minute and opens again where you were. It asks \
                     about unsaved work first.",
                )
                .size(SMALL),
            );
        }
        Stage::Starting => note(ui, icons::ROCKET_LAUNCH, ACCENT, "The installer starts…"),
        Stage::Updated => {
            if spot("good", widgets::primary(ui, icons::THUMBS_UP, "Good", true)) {
                updates.thank_you();
            }
        }
        Stage::NotInstalled => {
            let words = format!(
                "It could not be installed, so you still have version {}. Your projects are as \
                 they were.",
                own_version()
            );
            note(ui, icons::WARNING, WARN, &words);
            ui.horizontal(|ui| {
                let again = widgets::primary(ui, icons::ARROWS_CLOCKWISE, "Try again", true);
                if spot("download", again) {
                    updates.download();
                }
                let page = widgets::secondary(ui, icons::ARROW_SQUARE_OUT, "Open its page");
                if spot("open release", page) {
                    super::system::open_page(&release.page());
                }
            });
            leave_out(ui, updates, spots);
        }
    }
    install
}

fn leave_out(ui: &mut Ui, updates: &mut Updates, spots: &mut Spots) {
    ui.add_space(2.0);
    let words = RichText::new("Leave out this version")
        .size(SMALL)
        .color(WEAK);
    let link = ui.add(egui::Button::new(words).frame(false));
    let link = link.on_hover_cursor(egui::CursorIcon::PointingHand);
    let link = link.on_hover_text("Says nothing more until a version after it is out");
    spots.push(("leave out".into(), link.rect));
    if link.clicked() {
        updates.leave_out();
    }
}

fn bar(ui: &mut Ui, have: u64, all: u64, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
    let part = have as f32 / all.max(1) as f32;
    let done = rect.with_max_x(rect.left() + (rect.width() * part.clamp(0.0, 1.0)).max(6.0));
    ui.painter().rect_filled(rect, 3.0, INPUT);
    ui.painter().rect_filled(done, 3.0, color);
    ui.add_space(8.0);
}

/// Covers everything while the installer starts, so that nothing is changed
/// that would be lost.
pub fn covers(context: &egui::Context, updates: &Updates) {
    if updates.stage != Stage::Starting {
        return;
    }
    let frame = egui::Frame::popup(&context.global_style()).inner_margin(20);
    let modal = egui::Modal::new(egui::Id::unique("installing")).frame(frame);
    modal.show(context, |ui| {
        ui.set_width(300.0);
        widgets::title(ui, icons::ROCKET_LAUNCH, ACCENT, "The installer starts");
        ui.label(
            "The editor closes in a moment and opens again when the new version is there. If \
             Windows asks for permission, say yes.",
        );
    });
}
