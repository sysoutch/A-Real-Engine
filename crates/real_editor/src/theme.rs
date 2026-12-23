//! Colors, sizes and fonts of the editor and the hub, and the style that egui
//! draws its own controls in.

use egui::{Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle};

/// Between the panels.
pub const GAPS: Color32 = Color32::from_rgb(15, 15, 17);
/// The bars at the top and the bottom of the window.
pub const BAR: Color32 = Color32::from_rgb(24, 24, 27);
pub const BACKGROUND: Color32 = Color32::from_rgb(33, 33, 37);
pub const SIDEBAR: Color32 = Color32::from_rgb(24, 24, 27);
/// The head of a group of settings.
pub const HEADER: Color32 = Color32::from_rgb(45, 45, 50);
/// What can be typed into.
pub const INPUT: Color32 = Color32::from_rgb(15, 15, 17);
pub const CARD: Color32 = Color32::from_rgb(43, 43, 48);
pub const CARD_HOVER: Color32 = Color32::from_rgb(54, 54, 60);
pub const LINE: Color32 = Color32::from_rgb(64, 64, 71);
/// Outlines and icons of what is chosen.
pub const ACCENT: Color32 = Color32::from_rgb(86, 160, 255);
/// The one button that goes on, and tools that are on.
pub const ACCENT_FILL: Color32 = Color32::from_rgb(22, 101, 216);
pub const ACCENT_FILL_HOVER: Color32 = Color32::from_rgb(44, 122, 236);
/// Behind a chosen row of a list.
pub const SELECTED: Color32 = Color32::from_rgb(28, 84, 158);
/// Behind what is chosen.
pub const CHOSEN: Color32 = Color32::from_rgb(33, 58, 97);
pub const TEXT: Color32 = Color32::from_rgb(228, 228, 232);
pub const WEAK: Color32 = Color32::from_rgb(163, 163, 172);
pub const FAINT: Color32 = Color32::from_rgb(120, 120, 130);
pub const WARN: Color32 = Color32::from_rgb(243, 192, 80);
pub const ERROR: Color32 = Color32::from_rgb(255, 122, 110);
pub const GOOD: Color32 = Color32::from_rgb(92, 205, 118);
/// Folders.
pub const AMBER: Color32 = Color32::from_rgb(214, 169, 96);

// What things are. One color for each kind, in the hierarchy, the inspector
// and among the assets.
pub const BLUE: Color32 = Color32::from_rgb(98, 172, 255);
pub const CYAN: Color32 = Color32::from_rgb(79, 208, 214);
pub const GREEN: Color32 = Color32::from_rgb(112, 210, 118);
pub const LIME: Color32 = Color32::from_rgb(190, 216, 88);
pub const YELLOW: Color32 = Color32::from_rgb(250, 208, 92);
pub const APRICOT: Color32 = Color32::from_rgb(250, 155, 84);
pub const PINK: Color32 = Color32::from_rgb(242, 128, 178);
pub const PURPLE: Color32 = Color32::from_rgb(178, 146, 255);
pub const GRAY: Color32 = Color32::from_rgb(172, 172, 182);

pub const TITLE: f32 = 26.0;
pub const HEADING: f32 = 15.0;
pub const BODY: f32 = 13.5;
pub const SMALL: f32 = 12.5;

pub const RADIUS: f32 = 8.0;
/// Of buttons and fields.
pub const CORNER: f32 = 5.0;
pub const GAP: f32 = 12.0;
/// What cannot be chosen is this much paler.
pub const DISABLED: f32 = 0.38;

const MEDIUM: &str = "medium";
const FILL: &str = "phosphor-fill";
const TEXT_FONT: &[u8] = include_bytes!("../../../website/tools/fonts/Ubuntu-Regular.ttf");
const MEDIUM_FONT: &[u8] = include_bytes!("../../../website/tools/fonts/Ubuntu-Medium.ttf");

pub fn font(size: f32) -> FontId {
    FontId::proportional(size)
}

/// For titles and what else has to stand out.
pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(MEDIUM.into()))
}

/// Icons as filled shapes instead of outlines.
pub fn solid(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FILL.into()))
}

/// A color between two others.
pub fn mix(from: Color32, to: Color32, part: f32) -> Color32 {
    let channel = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * part).round() as u8;
    Color32::from_rgb(
        channel(from.r(), to.r()),
        channel(from.g(), to.g()),
        channel(from.b(), to.b()),
    )
}

fn fonts() -> egui::FontDefinitions {
    use egui_phosphor::Variant;
    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes) in [("text", TEXT_FONT), (MEDIUM, MEDIUM_FONT)] {
        let data = egui::FontData::from_static(bytes);
        fonts.font_data.insert(name.into(), data.into());
    }
    let usual = fonts.families.entry(FontFamily::Proportional).or_default();
    usual.insert(0, "text".into());
    egui_phosphor::add_to_fonts(&mut fonts, Variant::Regular);
    egui_phosphor::add_font_bytes_as_family(&mut fonts, FILL, Variant::Fill.font_bytes());
    let mut medium = fonts.families[&FontFamily::Proportional].clone();
    medium.insert(0, MEDIUM.into());
    fonts
        .families
        .insert(FontFamily::Name(MEDIUM.into()), medium);
    fonts
}

/// Colors and spacing of everything egui draws.
pub fn style(context: &egui::Context) {
    context.set_theme(egui::Theme::Dark);
    context.set_fonts(fonts());
    // A second pass would run everything the panels do twice.
    context.options_mut(|options| options.max_passes = std::num::NonZeroUsize::MIN);
    context.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Small, font(11.5)),
            (TextStyle::Body, font(BODY)),
            (TextStyle::Button, font(BODY)),
            (TextStyle::Heading, medium(18.0)),
            (TextStyle::Monospace, FontId::monospace(12.5)),
            (TextStyle::Name("small number".into()), font(12.5)),
        ]
        .into();
        let visuals = &mut style.visuals;
        visuals.panel_fill = BACKGROUND;
        visuals.window_fill = mix(BACKGROUND, CARD, 0.5);
        visuals.window_stroke = Stroke::new(1.0, LINE);
        visuals.window_corner_radius = CornerRadius::same(10);
        visuals.menu_corner_radius = CornerRadius::same(8);
        visuals.extreme_bg_color = INPUT;
        visuals.faint_bg_color = mix(BACKGROUND, CARD, 0.45);
        visuals.weak_text_color = Some(WEAK);
        visuals.warn_fg_color = WARN;
        visuals.error_fg_color = ERROR;
        visuals.hyperlink_color = ACCENT;
        visuals.selection.bg_fill = ACCENT_FILL;
        visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        visuals.slider_trailing_fill = true;
        visuals.handle_shape = egui::style::HandleShape::Circle;
        let widgets = &mut visuals.widgets;
        widgets.noninteractive.fg_stroke.color = TEXT;
        widgets.noninteractive.bg_stroke = Stroke::new(1.0, HEADER);
        widgets.inactive.fg_stroke.color = TEXT;
        widgets.inactive.weak_bg_fill = CARD_HOVER;
        widgets.inactive.bg_fill = LINE;
        widgets.hovered.weak_bg_fill = LINE;
        widgets.hovered.bg_fill = mix(LINE, WEAK, 0.25);
        widgets.hovered.bg_stroke = Stroke::new(1.0, mix(LINE, WEAK, 0.3));
        widgets.open.weak_bg_fill = LINE;
        for widget in [
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
            &mut widgets.open,
        ] {
            widget.corner_radius = CornerRadius::same(CORNER as u8);
            widget.expansion = 0.0;
        }
        let spacing = &mut style.spacing;
        spacing.item_spacing = egui::vec2(6.0, 5.0);
        spacing.button_padding = egui::vec2(9.0, 4.0);
        spacing.interact_size.y = 24.0;
        spacing.icon_width = 17.0;
        spacing.icon_width_inner = 10.0;
        spacing.menu_margin = egui::Margin::same(6);
        spacing.window_margin = egui::Margin::same(20);
        spacing.slider_rail_height = 5.0;
        // Gray like the lines, and brighter only under the mouse.
        spacing.scroll.foreground_color = false;
        spacing.scroll.bar_width = 8.0;
    });
}

/// Fields and drop-downs as dark wells with a thin outline, for places that
/// are full of them.
pub fn wells(ui: &mut egui::Ui) {
    let widgets = &mut ui.visuals_mut().widgets;
    widgets.inactive.weak_bg_fill = INPUT;
    // Of sliders: the rail and the knob.
    widgets.inactive.bg_fill = LINE;
    widgets.inactive.bg_stroke = Stroke::new(1.0, mix(HEADER, LINE, 0.5));
    widgets.hovered.weak_bg_fill = mix(INPUT, CARD, 0.5);
    widgets.hovered.bg_fill = mix(LINE, WEAK, 0.3);
    widgets.hovered.bg_stroke = Stroke::new(1.0, mix(LINE, WEAK, 0.4));
    widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
}

/// The panels and their tabs.
pub fn dock(ui: &egui::Ui) -> egui_dock::Style {
    let mut style = egui_dock::Style::from_egui(ui.style());
    style.main_surface_border_stroke = Stroke::NONE;
    style.separator.width = 4.0;
    style.separator.extra_interact_width = 4.0;
    style.separator.color_idle = GAPS;
    style.separator.color_hovered = ACCENT_FILL;
    style.separator.color_dragged = ACCENT;
    let bar = &mut style.tab_bar;
    bar.fill_tab_bar = false;
    bar.bg_fill = GAPS;
    bar.height = 32.0;
    bar.hline_color = Color32::TRANSPARENT;
    bar.corner_radius = CornerRadius::ZERO;
    let corners = CornerRadius {
        nw: 7,
        ne: 7,
        sw: 0,
        se: 0,
    };
    let tab = &mut style.tab;
    for (look, fill, text) in [
        (&mut tab.active, BACKGROUND, TEXT),
        (&mut tab.focused, BACKGROUND, TEXT),
        (&mut tab.active_with_kb_focus, BACKGROUND, TEXT),
        (&mut tab.focused_with_kb_focus, BACKGROUND, TEXT),
        (&mut tab.inactive, GAPS, WEAK),
        (&mut tab.inactive_with_kb_focus, GAPS, TEXT),
        (&mut tab.hovered, BAR, TEXT),
    ] {
        look.bg_fill = fill;
        look.text_color = text;
        look.outline_color = Color32::TRANSPARENT;
        look.corner_radius = corners;
    }
    tab.spacing = 2.0;
    tab.hline_below_active_tab_name = true;
    tab.tab_body.bg_fill = BACKGROUND;
    tab.tab_body.stroke = Stroke::NONE;
    tab.tab_body.corner_radius = CornerRadius::ZERO;
    tab.tab_body.inner_margin = egui::Margin::ZERO;
    style.overlay.selection_color = ACCENT_FILL.gamma_multiply(0.45);
    style
}
