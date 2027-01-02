//! The controls that the panels of the editor are made of. The hub has its
//! own, larger ones.

use egui::{
    pos2, text::LayoutJob, vec2, Align2, Color32, CursorIcon, Rect, Response, Sense, Stroke,
    StrokeKind, TextFormat, Ui,
};

use crate::icons;
use crate::theme::*;

/// Buttons of the main bar.
pub const LARGE: f32 = 36.0;
/// Buttons inside a panel.
pub const SMALLER: f32 = 28.0;

/// A colored icon and a text beside it, for buttons, menus and tabs.
pub fn label(icon: &str, color: Color32, text: &str) -> LayoutJob {
    label_sized(icon, color, text, 16.0, font(BODY), Color32::PLACEHOLDER)
}

fn label_sized(
    icon: &str,
    color: Color32,
    text: &str,
    size: f32,
    words: egui::FontId,
    text_color: Color32,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    let format = |font, color| TextFormat {
        font_id: font,
        color,
        valign: egui::Align::Center,
        ..Default::default()
    };
    job.append(icon, 0.0, format(solid(size), color));
    if !text.is_empty() {
        job.append(text, 7.0, format(words, text_color));
    }
    job
}

/// The title of a dialog.
pub fn title(ui: &mut Ui, icon: &str, color: Color32, text: &str) {
    let job = label_sized(icon, color, text, 22.0, medium(18.0), TEXT);
    ui.label(job);
    ui.add_space(6.0);
}

/// An entry of a menu. Closes the menu when it is clicked.
/// Where people ask, show what they make and say what is missing. The address leads on
/// to the invitation, which can so change without a new version of the editor.
const DISCORD: &str = "https://urage.net/discord/";
pub const DISCORD_LABEL: &str = "URage on Discord";
pub const DISCORD_HINT: &str =
    "Ask, show what you make, or say what is missing. Opens in your browser.";

pub fn open_discord(ui: &Ui) {
    ui.ctx().open_url(egui::OpenUrl::new_tab(DISCORD));
}

pub fn entry(ui: &mut Ui, icon: &str, color: Color32, text: &str) -> bool {
    entry_with(ui, icon, color, text, "", true).clicked()
}

pub fn entry_with(
    ui: &mut Ui,
    icon: &str,
    color: Color32,
    text: &str,
    keys: &str,
    enabled: bool,
) -> Response {
    let button = egui::Button::new(label(icon, color, text)).min_size(vec2(0.0, 28.0));
    let button = match keys {
        "" => button,
        keys => button.shortcut_text(keys),
    };
    let response = ui.add_enabled(enabled, button);
    if response.clicked() {
        ui.close();
    }
    response
}

fn lift(ui: &Ui, response: &Response) -> f32 {
    let over = response.hovered() && ui.is_enabled();
    ui.ctx().animate_bool_with_time(response.id, over, 0.08)
}

fn focus(ui: &Ui, response: &Response) {
    if response.has_focus() {
        let line = Stroke::new(1.5, ACCENT);
        ui.painter()
            .rect_stroke(response.rect, CORNER, line, StrokeKind::Inside);
    }
}

/// How a [`Tool`] looks.
#[derive(Clone, Copy, PartialEq)]
pub enum Ground {
    /// Only visible under the mouse.
    Bare,
    /// Always there.
    Raised,
}

/// A button with a large icon, and a text if there is room for one.
pub struct Tool<'a> {
    icon: &'a str,
    text: &'a str,
    hint: &'a str,
    color: Color32,
    on: bool,
    enabled: bool,
    height: f32,
    ground: Ground,
    arrow: bool,
    /// At least this wide.
    width: f32,
}

impl<'a> Tool<'a> {
    pub fn new(icon: &'a str, hint: &'a str) -> Self {
        Self {
            icon,
            text: "",
            hint,
            color: TEXT,
            on: false,
            enabled: true,
            height: SMALLER,
            ground: Ground::Bare,
            arrow: false,
            width: 0.0,
        }
    }

    pub fn text(mut self, text: &'a str) -> Self {
        self.text = text;
        self
    }

    pub fn color(mut self, color: Color32) -> Self {
        self.color = color;
        self
    }

    /// Something that is switched on.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn large(mut self) -> Self {
        self.height = LARGE;
        self
    }

    /// For the bar at the bottom of the window.
    pub fn slim(mut self) -> Self {
        self.height = 22.0;
        self
    }

    pub fn wide(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn raised(mut self) -> Self {
        self.ground = Ground::Raised;
        self
    }

    /// Opens a menu.
    pub fn arrow(mut self) -> Self {
        self.arrow = true;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let large = self.height >= LARGE;
        let icon_size = match self.height {
            LARGE.. => 22.0,
            SMALLER.. => 18.0,
            _ => 15.0,
        };
        let has_icon = !self.icon.is_empty();
        let words = (!self.text.is_empty()).then(|| {
            let font = if large { medium(BODY) } else { font(BODY) };
            ui.painter().layout_no_wrap(self.text.into(), font, TEXT)
        });
        let mut width = 0.0;
        if has_icon {
            width += icon_size;
        }
        if let Some(words) = &words {
            width += words.size().x + if has_icon { 7.0 } else { 0.0 };
        }
        if self.arrow {
            width += 14.0;
        }
        let edge = match (&words, self.arrow) {
            (None, false) => (self.height - icon_size) * 0.5,
            _ => 9.0,
        };
        let edge = edge.max((self.width - width) * 0.5);
        let size = vec2(width + edge * 2.0, self.height);
        let sense = match self.enabled {
            true => Sense::click(),
            false => Sense::hover(),
        };
        let (rect, response) = ui.allocate_exact_size(size, sense);
        let enabled = self.enabled && ui.is_enabled();
        if ui.is_rect_visible(rect) {
            let over = if enabled { lift(ui, &response) } else { 0.0 };
            let pressed = enabled && response.is_pointer_button_down_on();
            let painter = ui.painter();
            let fill = match (self.on, self.ground) {
                (true, _) => mix(ACCENT_FILL, ACCENT_FILL_HOVER, over),
                (false, Ground::Raised) => mix(CARD_HOVER, LINE, over),
                (false, Ground::Bare) => LINE.gamma_multiply(over),
            };
            let fill = if pressed { mix(fill, INPUT, 0.3) } else { fill };
            painter.rect_filled(rect, CORNER, fill);
            let shade = |color: Color32| match enabled {
                true => color,
                false => color.gamma_multiply(DISABLED),
            };
            let mut at = rect.left_center() + vec2(edge, 0.0);
            if has_icon {
                let color = if self.on { Color32::WHITE } else { self.color };
                let middle = at + vec2(icon_size * 0.5, 0.0);
                if self.icon == icons::PLUS {
                    // The solid one is a square with a hole.
                    let (arm, line) = (icon_size * 0.36, Stroke::new(2.5, shade(color)));
                    painter.hline(middle.x - arm..=middle.x + arm, middle.y, line);
                    painter.vline(middle.x, middle.y - arm..=middle.y + arm, line);
                } else {
                    painter.text(
                        middle,
                        Align2::CENTER_CENTER,
                        self.icon,
                        solid(icon_size),
                        shade(color),
                    );
                }
                at.x += icon_size + 7.0;
            }
            if let Some(words) = words {
                let color = if self.on { Color32::WHITE } else { TEXT };
                let top = at.y - words.size().y * 0.5;
                painter.galley_with_override_text_color(pos2(at.x, top), words, shade(color));
            }
            if self.arrow {
                painter.text(
                    rect.right_center() - vec2(edge - 1.0, 0.0),
                    Align2::RIGHT_CENTER,
                    icons::CARET_DOWN,
                    font(11.0),
                    shade(WEAK),
                );
            }
            focus(ui, &response);
        }
        let response = match enabled {
            true => response.on_hover_cursor(CursorIcon::PointingHand),
            false => response,
        };
        match self.hint {
            "" => response,
            hint => response.on_hover_text(hint),
        }
    }

    /// Like [`Self::show`], and a click opens a menu below it.
    pub fn menu(self, ui: &mut Ui, content: impl FnOnce(&mut Ui)) -> Response {
        let response = self.arrow().show(ui);
        egui::Popup::menu(&response).show(|ui| {
            ui.set_min_width(190.0);
            content(ui);
        });
        response
    }
}

/// Buttons that belong together, on a common ground.
pub fn group<R>(ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(INPUT)
        .corner_radius(CORNER + 2.0)
        .inner_margin(egui::Margin::same(2))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.horizontal(content).inner
        })
        .inner
}

/// Buttons that belong together and float over a view. What is behind them
/// does not get the mouse.
pub fn floating(ui: &mut Ui, id: &str, content: impl FnOnce(&mut Ui)) {
    let id = ui.scope_id().with(("floating", id));
    // As large as in the last frame, and below the buttons.
    if let Some(ground) = ui.data(|data| data.get_temp::<Rect>(id)) {
        ui.interact(ground, id, Sense::click_and_drag());
    }
    let ground = Color32::from_rgba_unmultiplied(20, 20, 23, 232);
    let shown = egui::Frame::new()
        .fill(ground)
        .stroke(Stroke::new(1.0, Color32::from_white_alpha(18)))
        .corner_radius(CORNER + 3.0)
        .inner_margin(egui::Margin::same(2))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.horizontal(content);
        });
    ui.data_mut(|data| data.insert_temp(id, shown.response.rect));
}

/// A row that ends at the right edge of `room`, with everything in it in the
/// usual order.
pub fn at_right(ui: &mut Ui, id: &str, room: Rect, content: impl FnOnce(&mut Ui)) {
    let id = ui.scope_id().with(("at right", id));
    let width: f32 = ui.data(|data| data.get_temp(id)).unwrap_or(room.width());
    let place = room.with_min_x((room.right() - width).max(room.left()));
    let row = egui::Layout::left_to_right(egui::Align::Center);
    let row = egui::UiBuilder::new().max_rect(place).layout(row);
    let shown = ui.scope_builder(row, |ui| {
        content(ui);
        ui.min_rect().width()
    });
    if shown.inner != width {
        ui.data_mut(|data| data.insert_temp(id, shown.inner));
        ui.ctx().request_repaint();
    }
}

/// A check mark on a colored square.
pub fn check(ui: &mut Ui, on: &mut bool) -> Response {
    let size = vec2(20.0, ui.spacing().interact_size.y);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let lit = lift(ui, &response);
    let square = Rect::from_center_size(rect.center(), vec2(18.0, 18.0));
    let pale = |color: Color32| match ui.is_enabled() {
        true => color,
        false => color.gamma_multiply(DISABLED),
    };
    let painter = ui.painter();
    if *on {
        painter.rect_filled(square, 4.0, pale(mix(ACCENT_FILL, ACCENT_FILL_HOVER, lit)));
        let at = |x: f32, y: f32| square.min + vec2(x, y);
        let line = Stroke::new(2.0, pale(Color32::WHITE));
        painter.line(vec![at(4.5, 9.3), at(7.8, 12.6), at(13.6, 5.9)], line);
    } else {
        let line = Stroke::new(1.0, pale(mix(LINE, WEAK, 0.45 + lit * 0.5)));
        painter.rect(square, 4.0, INPUT, line, StrokeKind::Inside);
    }
    focus(ui, &response);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// A drop-down list with the same arrow as the buttons that open menus.
pub fn combo(id: impl std::hash::Hash + std::fmt::Debug) -> egui::ComboBox<'static> {
    egui::ComboBox::from_id_salt(id).icon(|ui, rect, visuals, _| {
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            icons::CARET_DOWN,
            font(12.0),
            visuals.fg_stroke.color.gamma_multiply(0.75),
        );
    })
}

/// An entry of a menu that opens another menu.
pub fn submenu(ui: &mut Ui, icon: &str, color: Color32, text: &str, content: impl FnOnce(&mut Ui)) {
    let button = egui::Button::new(label(icon, color, text)).min_size(vec2(0.0, 28.0));
    let button = egui::containers::menu::SubMenuButton::from_button(
        button.right_text(
            egui::RichText::new(icons::CARET_RIGHT)
                .size(11.0)
                .color(WEAK),
        ),
    );
    button.ui(ui, |ui| {
        ui.set_min_width(170.0);
        content(ui);
    });
}

/// A thin upright line between groups.
pub fn divider(ui: &mut Ui, height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(9.0, height), Sense::hover());
    let line = Stroke::new(1.0, LINE);
    ui.painter()
        .vline(rect.center().x, rect.shrink(4.0).y_range(), line);
}

/// A round field with a magnifying glass, and a cross to empty it.
pub fn search(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(width, SMALLER), Sense::hover());
    let round = rect.height() * 0.5;
    ui.painter().rect_filled(rect, round, INPUT);
    ui.painter().text(
        rect.left_center() + vec2(11.0, 0.0),
        Align2::LEFT_CENTER,
        icons::MAGNIFYING_GLASS,
        font(15.0),
        WEAK,
    );
    let clear = (!text.is_empty()).then(|| {
        let cross = Rect::from_center_size(rect.right_center() - vec2(16.0, 0.0), vec2(20.0, 20.0));
        let id = ui.scope_id().with(("clear", hint));
        (cross, id)
    });
    let mut inside = rect;
    inside.min.x += 31.0;
    inside.max.x -= if clear.is_some() { 28.0 } else { 10.0 };
    let field = egui::TextEdit::singleline(text)
        .hint_text(hint)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .align(egui::Align2::LEFT_CENTER)
        .desired_width(inside.width());
    let mut response = ui.put(inside, field);
    let line = match response.has_focus() {
        true => ACCENT,
        false => mix(HEADER, LINE, 0.5),
    };
    ui.painter()
        .rect_stroke(rect, round, Stroke::new(1.0, line), StrokeKind::Inside);
    if let Some((cross, id)) = clear {
        let button = ui.interact(cross, id, Sense::click());
        let color = mix(WEAK, TEXT, lift(ui, &button));
        ui.painter().text(
            cross.center(),
            Align2::CENTER_CENTER,
            icons::X_CIRCLE,
            solid(15.0),
            color,
        );
        if button.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            text.clear();
            response.mark_changed();
        }
    }
    response
}

/// A square with the icon of what is shown next to it.
pub fn badge(ui: &mut Ui, icon: &str, color: Color32, size: f32) -> Rect {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 7.0, mix(BACKGROUND, color, 0.2));
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon,
        solid(size * 0.6),
        color,
    );
    rect
}

/// The head of a group of settings, over the whole width. A click opens and
/// closes the group. Returns whether it is open, and whether its cross was
/// clicked.
pub fn section(
    ui: &mut Ui,
    id: egui::Id,
    icon: &str,
    color: Color32,
    text: &str,
    removable: bool,
) -> (bool, bool) {
    let mut open = ui.data_mut(|data| *data.get_persisted_mut_or(id, true));
    let size = vec2(ui.available_width(), 30.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let response = ui.interact(rect, id, Sense::click());
    if response.clicked() {
        open = !open;
        ui.data_mut(|data| data.insert_persisted(id, open));
    }
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, mix(HEADER, LINE, lift(ui, &response) * 0.6));
    let caret = if open {
        icons::CARET_DOWN
    } else {
        icons::CARET_RIGHT
    };
    let left = rect.left_center();
    painter.text(
        left + vec2(15.0, 0.0),
        Align2::CENTER_CENTER,
        caret,
        solid(12.0),
        WEAK,
    );
    painter.text(
        left + vec2(35.0, 0.0),
        Align2::CENTER_CENTER,
        icon,
        solid(18.0),
        color,
    );
    let words = painter.with_clip_rect(rect.with_max_x(rect.right() - 34.0));
    words.text(
        left + vec2(52.0, 0.0),
        Align2::LEFT_CENTER,
        text,
        medium(BODY),
        TEXT,
    );
    let mut remove = false;
    if removable {
        let place = Rect::from_center_size(rect.right_center() - vec2(18.0, 0.0), vec2(24.0, 24.0));
        let button = ui.interact(place, id.with("remove"), Sense::click());
        let over = lift(ui, &button);
        let painter = ui.painter();
        painter.rect_filled(place, CORNER, ERROR.gamma_multiply(over * 0.22));
        painter.text(
            place.center(),
            Align2::CENTER_CENTER,
            icons::TRASH,
            font(16.0),
            mix(FAINT, ERROR, over),
        );
        remove = button
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Remove")
            .clicked();
    }
    (open, remove)
}

/// The settings below a [`section`].
pub fn settings<R>(ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: 14,
            right: 10,
            top: 7,
            bottom: 9,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            wells(ui);
            content(ui)
        })
        .inner
}

/// The one button of a dialog that goes on.
pub fn primary(ui: &mut Ui, icon: &str, text: &str, enabled: bool) -> Response {
    let button = egui::Button::new(label(icon, Color32::WHITE, text))
        .fill(ACCENT_FILL)
        .min_size(vec2(0.0, 32.0));
    ui.add_enabled(enabled, button)
}

/// How much of something is there.
pub fn bar(ui: &mut Ui, have: u64, all: u64, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
    let part = have as f32 / all.max(1) as f32;
    let done = rect.with_max_x(rect.left() + (rect.width() * part.clamp(0.0, 1.0)).max(6.0));
    ui.painter().rect_filled(rect, 3.0, INPUT);
    ui.painter().rect_filled(done, 3.0, color);
    ui.add_space(8.0);
}

/// Any other button of a dialog.
pub fn secondary(ui: &mut Ui, icon: &str, text: &str) -> Response {
    let button = match icon {
        "" => egui::Button::new(text),
        icon => egui::Button::new(label(icon, TEXT, text)),
    };
    ui.add(button.min_size(vec2(0.0, 32.0)))
}

/// One that says what it does below the mouse where there is little room.
pub fn side_button(ui: &mut Ui, icon: &str, text: &str, narrow: bool) -> Response {
    if !narrow {
        return secondary(ui, icon, text);
    }
    let icon = egui::RichText::new(icon).font(solid(17.0)).color(TEXT);
    let button = egui::Button::new(icon).min_size(vec2(36.0, 32.0));
    let button = ui.add(button).on_hover_text(text);
    button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    button
}

/// A wide button for one of a few choices, with an icon, a name and a line
/// about it. `download` is what has to be downloaded once for it.
pub fn choice(
    ui: &mut Ui,
    icon: &str,
    color: Color32,
    name: &str,
    about: &str,
    download: Option<u64>,
) -> Response {
    let size = vec2(ui.available_width(), 64.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let accessible = || egui::WidgetInfo::labeled(egui::Role::Button, true, name);
    response.widget_info(accessible);
    let over = response.hovered() || response.has_focus();
    let (fill, line) = match over {
        true => (CARD_HOVER, ACCENT),
        false => (CARD, LINE),
    };
    let stroke = egui::Stroke::new(1.0, line);
    let painter = ui.painter();
    painter.rect(rect, RADIUS, fill, stroke, egui::StrokeKind::Inside);
    let middle = rect.left_center();
    painter.text(
        middle + vec2(34.0, 0.0),
        Align2::CENTER_CENTER,
        icon,
        solid(28.0),
        color,
    );
    let left = middle + vec2(66.0, 0.0);
    painter.text(
        left - vec2(0.0, 1.0),
        Align2::LEFT_BOTTOM,
        name,
        medium(HEADING),
        TEXT,
    );
    painter.text(
        left + vec2(0.0, 3.0),
        Align2::LEFT_TOP,
        about,
        font(BODY),
        WEAK,
    );
    let mut response = response;
    if let Some(bytes) = download {
        let size = crate::templates::starters::size(bytes);
        // In the line of the name, where there is room.
        let words = painter.text(
            pos2(rect.right() - 14.0, left.y - 1.0),
            Align2::RIGHT_BOTTOM,
            &size,
            font(BODY),
            WEAK,
        );
        painter.text(
            words.left_center() - vec2(5.0, 0.0),
            Align2::RIGHT_CENTER,
            crate::icons::DOWNLOAD_SIMPLE,
            solid(15.0),
            WEAK,
        );
        response = response.on_hover_text(format!(
            "Downloads {size} once. After that it works without internet."
        ));
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Text in one line that ends in "…" if it is too long.
pub fn line(ui: &Ui, text: &str, font: egui::FontId, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::simple_singleline(text.into(), font, Color32::PLACEHOLDER);
    job.wrap.max_width = width.max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    ui.painter().layout_job(job)
}

/// How things are, in the room that is left. `more` shows below the mouse.
pub fn status(ui: &mut Ui, icon: &str, color: Color32, words: &str, more: &str) {
    let width = ui.available_width();
    let row = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(vec2(width, 26.0), row, |ui| {
        ui.label(egui::RichText::new(icon).font(solid(17.0)).color(color));
        let label = egui::Label::new(words).truncate().selectable(false);
        ui.add(label).on_hover_text(more);
    });
}

/// Says in the middle of an empty panel why it is empty.
pub fn nothing(ui: &mut Ui, icon: &str, words: &str) {
    let room = ui.available_rect_before_wrap();
    let painter = ui.painter().with_clip_rect(room);
    let mut words = LayoutJob::simple(words.into(), font(BODY), WEAK, room.width() - 24.0);
    words.halign = egui::Align::Center;
    let words = painter.layout_job(words);
    let size = words.size();
    let middle = room.center();
    // In a low panel, the words matter more than the picture.
    let with_icon = room.height() > 90.0;
    let top = if with_icon {
        painter.text(
            middle - vec2(0.0, 6.0),
            Align2::CENTER_BOTTOM,
            icon,
            solid(38.0),
            LINE,
        );
        middle.y + 2.0
    } else {
        middle.y - size.y * 0.5
    };
    painter.galley(pos2(middle.x, top), words, WEAK);
}

/// What was dropped here, if it is of this kind. Asking egui itself for one
/// kind throws things of all others away.
pub fn dropped<Kind: Send + Sync + 'static>(on: &egui::Response) -> Option<std::sync::Arc<Kind>> {
    let right = egui::DragAndDrop::has_payload_of_type::<Kind>(&on.ctx);
    right.then(|| on.dnd_release_payload()).flatten()
}
