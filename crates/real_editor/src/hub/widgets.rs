//! The buttons, cards and texts that the hub is made of. One of each kind, so
//! that every page looks the same.

use egui::{
    vec2, Align2, CursorIcon, Label, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui,
    Vec2,
};

use crate::theme::*;

pub const BUTTON_HEIGHT: f32 = 36.0;
const CHIP_HEIGHT: f32 = 36.0;
const CHIP_ICON: f32 = 18.0;
const CHIP_GAP: f32 = 7.0;
const GRID_HEIGHT: f32 = 32.0;
const GRID_PADDING: f32 = 9.0;
pub const CARD_HEIGHT: f32 = 84.0;
const ICON: f32 = 24.0;
const PADDING: f32 = 14.0;

/// Text that is not a control: it cannot be marked with the mouse.
pub fn text(ui: &mut Ui, text: &str, size: f32, color: egui::Color32) -> Response {
    let text = RichText::new(text).size(size).color(color);
    ui.add(Label::new(text).selectable(false))
}

/// The name of a group of choices.
pub fn section(ui: &mut Ui, title: &str) {
    text(ui, title, BODY, WEAK);
    ui.add_space(8.0);
}

/// Draws an icon, solid. The solid plus is a square with a hole, so that one
/// is drawn as lines.
pub fn sign_at(
    painter: &egui::Painter,
    at: Pos2,
    align: Align2,
    icon: &str,
    size: f32,
    color: egui::Color32,
) {
    if icon != crate::icons::PLUS {
        use crate::icons::{CIRCLE, SQUARE, X};
        // An empty box must not look full.
        let kind = if [X, SQUARE, CIRCLE].contains(&icon) {
            font(size)
        } else {
            solid(size)
        };
        painter.text(at, align, icon, kind, color);
        return;
    }
    let middle = align.anchor_size(at, vec2(size, size)).center();
    let (arm, line) = (size * 0.36, Stroke::new(2.2, color));
    painter.hline(middle.x - arm..=middle.x + arm, middle.y, line);
    painter.vline(middle.x, middle.y - arm..=middle.y + arm, line);
}

fn fade(color: egui::Color32, enabled: bool) -> egui::Color32 {
    if enabled {
        color
    } else {
        mix(BACKGROUND, color, DISABLED)
    }
}

/// How far the mouse is over something, from 0 to 1, changing smoothly.
fn hover(ui: &Ui, response: &Response) -> f32 {
    ui.ctx().animate_bool(response.id, response.hovered())
}

fn focus_ring(ui: &Ui, response: &Response, radius: f32) {
    if response.has_focus() {
        let stroke = Stroke::new(1.5, ACCENT);
        ui.painter().rect_stroke(
            response.rect.expand(2.0),
            radius + 2.0,
            stroke,
            StrokeKind::Outside,
        );
    }
}

fn hand(response: Response, enabled: bool) -> Response {
    if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    }
}

/// Whether a card shows that several can be chosen.
#[derive(Clone, Copy, PartialEq)]
pub enum Mark {
    None,
    Check,
    /// How much has to be downloaded for it.
    Download(u64),
}

/// A large choice with an icon, a name and a line about it, and perhaps a
/// picture above them.
#[allow(clippy::too_many_arguments)]
pub fn card(
    ui: &mut Ui,
    width: f32,
    picture: Option<egui::TextureId>,
    (icon, tint): (&str, egui::Color32),
    title: &str,
    about: &str,
    chosen: bool,
    enabled: bool,
    mark: Mark,
) -> Response {
    let above = match picture {
        Some(_) => (width / super::previews::SHAPE).round(),
        None => 0.0,
    };
    let size = vec2(width, above + CARD_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let lift = if enabled { hover(ui, &response) } else { 0.0 };
    let fill = if chosen {
        CHOSEN
    } else {
        mix(CARD, CARD_HOVER, lift)
    };
    let line = if chosen {
        ACCENT
    } else {
        mix(CARD, LINE, lift)
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        RADIUS,
        fade(fill, enabled),
        Stroke::new(if chosen { 1.5 } else { 1.0 }, fade(line, enabled)),
        StrokeKind::Inside,
    );
    if let Some(picture) = picture {
        let place = rect.with_max_y(rect.top() + above).shrink(1.5);
        let round = egui::CornerRadius {
            nw: RADIUS as u8,
            ne: RADIUS as u8,
            sw: 0,
            se: 0,
        };
        // A little darker, until it is chosen or pointed at.
        let light = if chosen { 1.0 } else { 0.8 + 0.2 * lift };
        let source = egui::load::SizedTexture::new(picture, place.size());
        egui::Image::new(source)
            .corner_radius(round)
            .tint(egui::Color32::WHITE.gamma_multiply(light))
            .paint_at(ui, place);
    }
    let inside = rect.with_min_y(rect.top() + above).shrink(PADDING);
    sign_at(
        painter,
        inside.left_top() - vec2(1.0, 2.0),
        Align2::LEFT_TOP,
        icon,
        ICON,
        fade(tint, enabled),
    );
    painter.text(
        inside.left_top() + vec2(ICON + 9.0, 1.0),
        Align2::LEFT_TOP,
        title,
        medium(HEADING),
        fade(TEXT, enabled),
    );
    if mark == Mark::Check {
        let (sign, color) = match chosen {
            true => (crate::icons::CHECK_CIRCLE, ACCENT),
            false => (crate::icons::CIRCLE, LINE),
        };
        sign_at(
            painter,
            inside.right_top(),
            Align2::RIGHT_TOP,
            sign,
            18.0,
            color,
        );
    }
    if let Mark::Download(bytes) = mark {
        // On the picture, where it leaves the name its room.
        let words = crate::templates::starters::size(bytes);
        let words = painter.layout_no_wrap(words, font(SMALL), TEXT);
        let size = words.size() + vec2(28.0, 8.0);
        let corner = rect.left_top() + vec2(rect.width() - size.x - 8.0, 8.0);
        let plate = egui::Rect::from_min_size(corner, size);
        painter.rect_filled(plate, 6.0, egui::Color32::from_black_alpha(170));
        let sign = plate.left_center() + vec2(7.0, 0.0);
        let icon = crate::icons::DOWNLOAD_SIMPLE;
        sign_at(painter, sign, Align2::LEFT_CENTER, icon, 13.0, TEXT);
        painter.galley(plate.min + vec2(23.0, 4.0), words, TEXT);
    }
    let about = painter.layout(
        about.into(),
        font(SMALL),
        fade(WEAK, enabled),
        inside.width(),
    );
    painter.galley(inside.left_top() + vec2(0.0, 28.0), about, WEAK);
    focus_ring(ui, &response, RADIUS);
    hand(response, enabled)
}

/// How much room a chip needs. In a grid they stand closer together.
pub fn chip_width(ui: &Ui, label: &str, in_grid: bool) -> f32 {
    let words = ui.painter().layout_no_wrap(label.into(), font(BODY), TEXT);
    let padding = if in_grid { GRID_PADDING } else { PADDING };
    (padding * 2.0 + CHIP_ICON + CHIP_GAP + words.size().x).ceil()
}

/// A small choice in a row of them, or in a grid whose columns say how wide it is.
pub fn chip(
    ui: &mut Ui,
    icon: &str,
    label: &str,
    chosen: bool,
    enabled: bool,
    column: Option<f32>,
) -> Response {
    let (padding, height) = match column {
        Some(_) => (GRID_PADDING, GRID_HEIGHT),
        None => (PADDING, CHIP_HEIGHT),
    };
    let width = column.unwrap_or_else(|| chip_width(ui, label, false));
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let lift = if enabled { hover(ui, &response) } else { 0.0 };
    // A grid stands on a card, from which its chips have to differ.
    let rest = if column.is_some() { 0.5 } else { 0.0 };
    let fill = if chosen {
        CHOSEN
    } else {
        mix(CARD, CARD_HOVER, rest + (1.0 - rest) * lift)
    };
    let line = if chosen {
        ACCENT
    } else {
        mix(CARD, LINE, lift)
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        height * 0.5,
        fade(fill, enabled),
        Stroke::new(if chosen { 1.5 } else { 1.0 }, fade(line, enabled)),
        StrokeKind::Inside,
    );
    let left = rect.left_center() + vec2(padding, 0.0);
    let icon_color = if chosen { ACCENT } else { TEXT };
    sign_at(
        painter,
        left,
        Align2::LEFT_CENTER,
        icon,
        CHIP_ICON,
        fade(icon_color, enabled),
    );
    painter.text(
        left + vec2(CHIP_ICON + CHIP_GAP, 0.0),
        Align2::LEFT_CENTER,
        label,
        font(BODY),
        fade(TEXT, enabled),
    );
    focus_ring(ui, &response, height * 0.5);
    hand(response, enabled)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Weight {
    /// The one way forward on a page.
    Primary,
    Secondary,
}

/// `width` of `None` makes it as wide as its text.
pub fn button(
    ui: &mut Ui,
    icon: &str,
    label: &str,
    weight: Weight,
    enabled: bool,
    width: Option<f32>,
) -> Response {
    let words = ui.painter().layout_no_wrap(label.into(), font(BODY), TEXT);
    let content = 18.0 + 8.0 + words.size().x;
    let width = width.unwrap_or(content + 32.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, BUTTON_HEIGHT), sense);
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let lift = if enabled { hover(ui, &response) } else { 0.0 };
    let pressed = enabled && response.is_pointer_button_down_on();
    let fill = match weight {
        Weight::Primary => mix(ACCENT_FILL, ACCENT_FILL_HOVER, lift),
        Weight::Secondary => mix(CARD_HOVER, LINE, lift),
    };
    let fill = if pressed {
        mix(fill, BACKGROUND, 0.25)
    } else {
        fill
    };
    let color = match weight {
        Weight::Primary => egui::Color32::WHITE,
        Weight::Secondary => TEXT,
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 6.0, fade(fill, enabled));
    let left = rect.center() - vec2(content * 0.5, 0.0);
    sign_at(
        painter,
        left,
        Align2::LEFT_CENTER,
        icon,
        18.0,
        fade(color, enabled),
    );
    painter.text(
        left + vec2(26.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        font(BODY),
        fade(color, enabled),
    );
    focus_ring(ui, &response, 6.0);
    hand(response, enabled)
}

/// A button that is only an icon, at a given place. `hint` says what it does.
pub fn icon_button(ui: &mut Ui, rect: Rect, id: egui::Id, icon: &str, hint: &str) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    let lift = hover(ui, &response);
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        6.0,
        mix(CARD_HOVER, LINE, lift).gamma_multiply(lift.max(0.001)),
    );
    sign_at(
        painter,
        rect.center(),
        Align2::CENTER_CENTER,
        icon,
        16.0,
        mix(WEAK, TEXT, lift),
    );
    focus_ring(ui, &response, 6.0);
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(hint)
}

/// An entry of the menu on the left. Only the icon is shown if `narrow`.
pub fn menu_entry(
    ui: &mut Ui,
    rect: Rect,
    (icon, tint): (&str, egui::Color32),
    label: &str,
    here: bool,
    narrow: bool,
) -> Response {
    let response = ui.interact(rect, ui.scope_id().with(label), Sense::click());
    let lift = hover(ui, &response);
    let painter = ui.painter();
    if here {
        painter.rect_filled(rect, 6.0, mix(CARD, ACCENT, 0.18));
    } else {
        painter.rect_filled(rect, 6.0, CARD.gamma_multiply(lift.max(0.001)));
    }
    let color = if here { TEXT } else { mix(WEAK, TEXT, lift) };
    if narrow {
        sign_at(
            painter,
            rect.center(),
            Align2::CENTER_CENTER,
            icon,
            24.0,
            tint,
        );
    } else {
        let left = rect.left_center() + vec2(14.0, 0.0);
        sign_at(painter, left, Align2::LEFT_CENTER, icon, 22.0, tint);
        painter.text(
            left + vec2(32.0, 0.0),
            Align2::LEFT_CENTER,
            label,
            font(BODY + 0.5),
            color,
        );
    }
    focus_ring(ui, &response, 6.0);
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if narrow {
        response.on_hover_text(label)
    } else {
        response
    }
}

/// A short word on a colored ground, such as "3D".
pub fn pill(ui: &Ui, right_center: Pos2, label: &str, color: egui::Color32) -> Rect {
    let painter = ui.painter();
    let words = painter.layout_no_wrap(label.into(), font(SMALL), color);
    let size = words.size() + vec2(16.0, 6.0);
    let rect = Rect::from_min_size(right_center - vec2(size.x, size.y * 0.5), size);
    painter.rect_filled(rect, size.y * 0.5, mix(CARD, color, 0.16));
    painter.galley(rect.min + vec2(8.0, 3.0), words, color);
    rect
}

/// A line with an icon in front, for notes and reasons.
pub fn note(ui: &mut Ui, icon: &str, words: &str, color: egui::Color32) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(RichText::new(icon).font(solid(BODY + 2.0)).color(color));
        ui.add(
            Label::new(RichText::new(words).size(SMALL).color(color))
                .selectable(false)
                .wrap(),
        );
    });
}

/// Text in one line that ends in "…" if it is too long.
pub fn one_line(ui: &Ui, at: Pos2, words: &str, size: f32, color: egui::Color32, width: f32) {
    let mut job = egui::text::LayoutJob::simple_singleline(words.into(), font(size), color);
    job.wrap.max_width = width.max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let painter = ui.painter();
    let galley = painter.layout_job(job);
    painter.galley(at, galley, color);
}

/// An icon and two lines in the middle of an empty page. Returns nothing: add
/// buttons below it.
pub fn empty(ui: &mut Ui, icon: &str, title: &str, words: &str) {
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(icon).font(solid(64.0)).color(LINE));
        ui.add_space(10.0);
        text(ui, title, 18.0, TEXT);
        ui.add_space(4.0);
        ui.scope(|ui| {
            ui.set_max_width(420.0);
            let words = RichText::new(words).size(BODY).color(WEAK);
            ui.add(
                Label::new(words)
                    .selectable(false)
                    .wrap()
                    .halign(egui::Align::Center),
            );
        });
    });
}

pub fn size_of_button(ui: &Ui, label: &str) -> Vec2 {
    let words = ui.painter().layout_no_wrap(label.into(), font(BODY), TEXT);
    vec2(18.0 + 8.0 + words.size().x + 32.0, BUTTON_HEIGHT)
}

/// A small switch at the foot of the menu: a box with or without a check,
/// and what it switches.
pub fn menu_switch(ui: &mut Ui, rect: Rect, label: &str, on: bool, narrow: bool) -> Response {
    let response = ui.interact(rect, ui.scope_id().with(label), Sense::click());
    let lift = hover(ui, &response);
    let painter = ui.painter();
    painter.rect_filled(rect, 6.0, CARD.gamma_multiply(lift.max(0.001)));
    let icon = if on {
        crate::icons::CHECK_SQUARE
    } else {
        crate::icons::SQUARE
    };
    let color = mix(FAINT, TEXT, lift);
    let box_color = if on { mix(WEAK, ACCENT, 0.6) } else { color };
    if narrow {
        sign_at(
            painter,
            rect.center(),
            Align2::CENTER_CENTER,
            icon,
            18.0,
            box_color,
        );
    } else {
        let left = rect.left_center() + vec2(14.0, 0.0);
        sign_at(painter, left, Align2::LEFT_CENTER, icon, 16.0, box_color);
        painter.text(
            left + vec2(24.0, 0.0),
            Align2::LEFT_CENTER,
            label,
            font(SMALL),
            mix(WEAK, TEXT, lift),
        );
    }
    focus_ring(ui, &response, 6.0);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// A button at the foot of the menu.
pub fn menu_button(
    ui: &mut Ui,
    rect: Rect,
    (icon, tint): (&str, egui::Color32),
    label: &str,
    narrow: bool,
) -> Response {
    let response = ui.interact(rect, ui.scope_id().with("menu action"), Sense::click());
    let lift = hover(ui, &response);
    let painter = ui.painter();
    painter.rect_filled(rect, 6.0, mix(CARD, CARD_HOVER, lift));
    painter.rect_stroke(rect, 6.0, Stroke::new(1.0, LINE), StrokeKind::Inside);
    let left = rect.left_center() + vec2(14.0, 0.0);
    let (at, align) = match narrow {
        true => (rect.center(), Align2::CENTER_CENTER),
        false => (left, Align2::LEFT_CENTER),
    };
    sign_at(painter, at, align, icon, 18.0, tint);
    if !narrow {
        painter.text(
            left + vec2(28.0, 0.0),
            Align2::LEFT_CENTER,
            label,
            font(BODY + 0.5),
            TEXT,
        );
    }
    focus_ring(ui, &response, 6.0);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// An entry of the menu that tells something new, in the accent color.
pub fn menu_news(ui: &mut Ui, rect: Rect, icon: &str, label: &str, narrow: bool) -> Response {
    let response = ui.interact(rect, ui.scope_id().with("news"), Sense::click());
    let lift = hover(ui, &response);
    let painter = ui.painter();
    painter.rect_filled(rect, 6.0, mix(CHOSEN, ACCENT_FILL, lift));
    painter.rect_stroke(
        rect,
        6.0,
        Stroke::new(1.0, mix(ACCENT_FILL, ACCENT, lift)),
        StrokeKind::Inside,
    );
    if narrow {
        sign_at(
            painter,
            rect.center(),
            Align2::CENTER_CENTER,
            icon,
            20.0,
            TEXT,
        );
    } else {
        let left = rect.left_center() + vec2(14.0, 0.0);
        sign_at(painter, left, Align2::LEFT_CENTER, icon, 18.0, TEXT);
        painter.text(
            left + vec2(28.0, 0.0),
            Align2::LEFT_CENTER,
            label,
            font(BODY + 0.5),
            TEXT,
        );
    }
    focus_ring(ui, &response, 6.0);
    response.on_hover_cursor(CursorIcon::PointingHand)
}
