//! Ready-made parts of interfaces with a picture of each, and the theme that
//! decides how they look.

use egui::{pos2, vec2, Color32, CursorIcon, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2b};
use real_engine::prelude::{Vec2, Vec4};
use real_runtime::{find_part, parts, use_image_settings, use_theme, Part, ThemeFile};
use real_scene::{Scene, VERSION};
use real_ui::{UiElement, THEMES};

use crate::document::Id;
use crate::icons;
use crate::inspector;
use crate::theme::*;
use crate::thumbs::PART;
use crate::widgets::{self, Tool};
use crate::workspace::{Tab, Workspace};

const TREE: f32 = 172.0;
/// From this width on, there is room for the list of groups.
const WITH_TREE: f32 = 620.0;
const SMALLEST: f32 = 120.0;
const LARGEST: f32 = 280.0;
/// Below a picture.
const NAME: f32 = 32.0;
const GAP_BETWEEN: f32 = 8.0;

/// A part dragged out of the panel.
pub struct DraggedPart(pub &'static str);

/// What the panel shows.
pub struct PartsPanel {
    pub shown: Shown,
    pub search: String,
    /// How wide the pictures are.
    pub size: f32,
    /// The theme was changed and is written to the project once the mouse is
    /// released.
    unsaved: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Shown {
    #[default]
    All,
    Group(&'static str),
    Theme,
}

impl Default for PartsPanel {
    fn default() -> Self {
        Self {
            shown: Shown::All,
            search: String::new(),
            size: 168.0,
            unsaved: false,
        }
    }
}

/// The names of the groups in their order.
pub fn groups() -> Vec<&'static str> {
    let mut groups: Vec<&str> = parts().iter().map(|part| part.group).collect();
    groups.dedup();
    groups
}

/// The letter of an icon that games know by its name.
pub fn icon_of(part: &Part) -> String {
    real_ui::icon(part.icon).map_or_else(|| icons::SHAPES.into(), |letter| letter.to_string())
}

fn theme_name(theme: &ThemeFile) -> &'static str {
    theme.name().unwrap_or("Your own")
}

impl Workspace {
    // ------------------------------------------------------------------ parts

    /// Adds a part, as objects that can be changed like all others. `at` is
    /// away from the middle of the screen.
    pub fn place_part(&mut self, name: &str, parent: Option<Id>, at: Option<Vec2>) -> Option<Id> {
        let part = find_part(name)?;
        let registry = self.registry();
        let mut entities = part.objects.clone();
        for entity in &mut entities {
            for (name, text) in &mut entity.components {
                let all = registry.open(name, text);
                // Closing it again writes all fields.
                match all.and_then(|(value, _)| registry.close(name, &value)) {
                    Ok(all) => *text = all,
                    Err(error) => log::error!("{}: `{name}`: {error}", part.name),
                }
            }
        }
        let scene = Scene {
            version: VERSION,
            environment: None,
            entities,
        };
        let id = *self.document.insert(&scene, parent).first()?;
        if let Some(mut element) = self.element(id).filter(|_| !self.is_listed(id)) {
            if element.fill == Vec2::ZERO {
                element.position = match at {
                    Some(at) => at,
                    // Not exactly on top of the last one.
                    None => self.free_place(id, parent, &element),
                };
                self.set_element(id, &element);
            }
        }
        self.select(id, false);
        self.show = Some(Tab::Game);
        Some(id)
    }

    fn free_place(&self, id: Id, parent: Option<Id>, element: &UiElement) -> Vec2 {
        let mut place = element.position;
        let siblings = self.document.ids().iter().copied().filter(|&other| {
            let node = self.document.get(other);
            other != id && node.is_some_and(|node| node.parent == parent)
        });
        let taken: Vec<Vec2> = siblings
            .filter(|&other| self.is_interface(other))
            .filter_map(|other| self.element(other))
            .filter(|other| other.anchor == element.anchor)
            .map(|other| other.position)
            .collect();
        while taken.iter().any(|other| other.distance(place) < 1.0) {
            place += Vec2::splat(30.0);
        }
        place
    }

    /// The list that something new belongs into: this element, or the closest
    /// one around it. Lists inside a button are for what the button shows.
    pub fn list_around(&self, id: Option<Id>) -> Option<Id> {
        let mut at = id;
        while let Some(id) = at {
            let node = self.document.get(id)?;
            let has = |name: &str| node.components.contains_key(name);
            if has("UiList") && !has("UiButton") {
                return Some(id);
            }
            at = node.parent;
        }
        None
    }

    /// A part dropped into the game view.
    pub fn drop_part(&mut self, name: &str, at: Vec2, onto: Option<Id>) {
        let whole = find_part(name).is_some_and(is_whole);
        let list = self.list_around(onto).filter(|_| !whole);
        self.place_part(name, list, Some(at));
    }

    // ------------------------------------------------------------------ theme

    /// Changes the theme of the whole game, at once in every view.
    pub fn set_theme(&mut self, theme: ThemeFile) {
        if self.project.settings.theme == theme {
            return;
        }
        self.project.settings.theme = theme;
        self.parts.unsaved = true;
        self.show_theme();
    }

    /// Lets the views follow the theme in the project's settings.
    pub fn show_theme(&mut self) {
        let theme = &self.project.settings.theme;
        use_theme(&mut self.live.app.world, theme);
        if let Some(play) = &mut self.play {
            use_theme(&mut play.live.app.world, theme);
        }
    }

    /// Lets the views keep images as the project's settings say.
    pub fn show_image_settings(&mut self) {
        let settings = &self.project.settings;
        use_image_settings(&mut self.live.app.world, settings);
        if let Some(play) = &mut self.play {
            use_image_settings(&mut play.live.app.world, settings);
        }
    }

    /// Writes a changed theme to the project.
    pub fn save_theme(&mut self) {
        if std::mem::take(&mut self.parts.unsaved) {
            if let Err(error) = self.project.save() {
                log::error!("{error}");
            }
        }
    }

    // ------------------------------------------------------------------ panel

    pub fn parts_tab(&mut self, ui: &mut Ui) {
        let bar = egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 6));
        bar.show(ui, |ui| ui.horizontal(|ui| self.parts_bar(ui)));
        let room = ui.available_rect_before_wrap();
        let mut inside = room;
        if room.width() >= WITH_TREE {
            let (tree, rest) = room.split_left_right_at_x(room.left() + TREE);
            ui.painter().rect_filled(tree, 0.0, SIDEBAR);
            ui.scope_builder(egui::UiBuilder::new().max_rect(tree), |ui| {
                self.parts_tree(ui);
            });
            inside = rest;
        }
        ui.painter()
            .rect_filled(inside, 0.0, mix(BACKGROUND, INPUT, 0.35));
        let inside = inside.shrink2(vec2(10.0, 0.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(inside), |ui| {
            match self.parts.shown {
                Shown::Theme if self.parts.search.trim().is_empty() => self.theme_page(ui),
                _ => self.parts_grid(ui),
            }
        });
    }

    fn parts_bar(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.x = 5.0;
        let width = ui.available_width();
        let on_theme = self.parts.shown == Shown::Theme;
        if width < WITH_TREE {
            // The list of groups has no room.
            let (icon, color, name) = match self.parts.shown {
                Shown::All => (icons::SQUARES_FOUR, PINK, "All parts"),
                Shown::Group(name) => (icons::of_part_group(name), PINK, name),
                Shown::Theme => (icons::PALETTE, AMBER, "Theme"),
            };
            let pick = Tool::new(icon, "Which parts are shown");
            let pick = pick.text(name).color(color).raised().arrow();
            pick.menu(ui, |ui| {
                ui.set_min_width(170.0);
                for (shown, icon, color, name) in entries() {
                    if widgets::entry(ui, icon, color, name) {
                        self.parts.shown = shown;
                        self.parts.search.clear();
                    }
                }
            });
        } else {
            let theme = &self.project.settings.theme;
            let words = format!("Theme: {}", theme_name(theme));
            let hint = "Colors, corners and fonts of all parts in the game";
            let button = Tool::new(icons::PALETTE, hint).text(&words).color(AMBER);
            let button = button.on(on_theme).raised().show(ui);
            self.spots.push(("theme button".into(), button.rect));
            if button.clicked() {
                self.parts.shown = if on_theme { Shown::All } else { Shown::Theme };
                self.parts.search.clear();
            }
            if width >= 900.0 && !on_theme {
                widgets::divider(ui, widgets::SMALLER);
                let words = "Click a part to add it, or drag it into the game view.";
                ui.label(egui::RichText::new(words).size(12.0).color(WEAK));
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(4.0);
            if width >= 760.0 && !on_theme {
                ui.spacing_mut().slider_width = 84.0;
                let sizes = SMALLEST..=LARGEST;
                let slider = egui::Slider::new(&mut self.parts.size, sizes).show_value(false);
                ui.add(slider).on_hover_text("How large the pictures are");
                let icon = egui::RichText::new(icons::IMAGE).font(solid(16.0));
                ui.label(icon.color(WEAK));
                ui.add_space(6.0);
            }
            let width = (ui.available_width() - 10.0).clamp(60.0, 220.0);
            widgets::search(ui, &mut self.parts.search, "Search parts", width);
        });
    }

    fn parts_tree(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical()
            .id_salt("part groups")
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.add_space(4.0);
                // The theme has its button above.
                let groups = entries().into_iter().filter(|one| one.0 != Shown::Theme);
                for (shown, icon, color, name) in groups {
                    let count = match shown {
                        Shown::All => parts().len().to_string(),
                        Shown::Group(group) => {
                            let own = parts().iter().filter(|part| part.group == group);
                            own.count().to_string()
                        }
                        Shown::Theme => continue,
                    };
                    let here = self.parts.shown == shown && self.parts.search.is_empty();
                    let row = tree_row(ui, 0.0, icon, color, name, &count, here);
                    self.spots.push((format!("parts {name}"), row.rect));
                    if row.clicked() {
                        self.parts.shown = shown;
                        self.parts.search.clear();
                    }
                }
            });
    }

    fn parts_grid(&mut self, ui: &mut Ui) {
        let wanted = self.parts.search.trim().to_lowercase();
        let group = self.parts.shown;
        let fits = |part: &&Part| match wanted.is_empty() {
            true => !matches!(group, Shown::Group(name) if name != part.group),
            // Wherever it is.
            false => [part.name, part.group, part.about]
                .iter()
                .any(|text| text.to_lowercase().contains(&wanted)),
        };
        let shown: Vec<&'static Part> = parts().iter().filter(fits).collect();
        if shown.is_empty() {
            let words = "No part has this in its name or its description.";
            widgets::nothing(ui, icons::SHAPES, words);
            return;
        }
        let tile = tile_of(self.parts.size);
        let columns = columns(ui.available_width() - 10.0, tile.x);
        egui::ScrollArea::vertical()
            .id_salt("parts")
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.add_space(8.0);
                ui.spacing_mut().item_spacing = vec2(GAP_BETWEEN, GAP_BETWEEN);
                for row in shown.chunks(columns) {
                    ui.horizontal(|ui| {
                        for part in row {
                            self.part_card(ui, tile, part);
                        }
                    });
                }
                ui.add_space(4.0);
            });
    }

    fn part_card(&mut self, ui: &mut Ui, tile: egui::Vec2, part: &'static Part) {
        let (rect, response) = ui.allocate_exact_size(tile, Sense::click_and_drag());
        self.spots.push((format!("part {}", part.name), rect));
        if ui.is_rect_visible(rect) {
            let texture = self.part_thumb(part.name);
            card(
                ui,
                &response,
                rect,
                false,
                texture,
                &icon_of(part),
                part.name,
            );
        }
        if response.drag_started() {
            response.dnd_set_drag_payload(DraggedPart(part.name));
        }
        if response.dragged() {
            self.show_dragged_part(ui, part, tile);
        }
        let list = match is_whole(part) {
            true => None,
            false => self.list_around(self.selection.last().copied()),
        };
        if response.clicked() {
            if self.play.is_some() {
                self.say("Stop the game first. What is added now would be gone afterwards");
            } else {
                self.place_part(part.name, list, None);
            }
        }
        let adds = match list.and_then(|id| self.document.get(id)) {
            Some(node) => format!("Click adds it to the list {}", node.name),
            None => "Click adds it to the scene".into(),
        };
        response
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(format!(
                "{}\n{adds}, dragging puts it somewhere in the game view",
                part.about
            ));
    }

    fn show_dragged_part(&mut self, ui: &Ui, part: &'static Part, tile: egui::Vec2) {
        let Some(at) = ui.input(|input| input.pointer.latest_pos()) else {
            return;
        };
        let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("dragged part"));
        let painter = ui.ctx().layer_painter(layer);
        let size = vec2(tile.x, tile.x * PART.1 as f32 / PART.0 as f32) * 0.7;
        let rect = Rect::from_min_size(at + vec2(14.0, 12.0), size);
        painter.rect_filled(rect, CORNER, INPUT);
        if let Some(texture) = self.part_thumb(part.name) {
            painter.image(texture, rect, WHOLE, Color32::WHITE);
        }
        let line = Stroke::new(1.5, ACCENT);
        painter.rect_stroke(rect, CORNER, line, StrokeKind::Outside);
    }

    fn theme_page(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical()
            .id_salt("theme")
            .auto_shrink(Vec2b::FALSE)
            .show(ui, |ui| {
                ui.add_space(8.0);
                // All in one row if possible, so that the colors below are seen.
                let room = ui.available_width() - 10.0;
                let all = (room + GAP_BETWEEN) / THEMES.len() as f32 - GAP_BETWEEN;
                let tile = tile_of(all.floor().clamp(112.0, 168.0));
                let columns = columns(room, tile.x);
                let now = self.project.settings.theme.name();
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing = vec2(GAP_BETWEEN, GAP_BETWEEN);
                    for row in THEMES.chunks(columns) {
                        ui.horizontal(|ui| {
                            for name in row {
                                self.theme_card(ui, tile, name, now == Some(*name));
                            }
                        });
                    }
                });
                ui.add_space(10.0);
                let mut theme = self.project.settings.theme.clone();
                wells(ui);
                self.theme_fields(ui, &mut theme);
                self.set_theme(theme);
                ui.add_space(6.0);
                let words = "An object with a Ui theme component has a theme of its own, which \
                             also counts for everything inside it. Parts follow the theme through \
                             their Ui style.";
                ui.label(egui::RichText::new(words).size(12.0).color(WEAK));
                ui.add_space(10.0);
            });
    }

    fn theme_card(&mut self, ui: &mut Ui, tile: egui::Vec2, name: &'static str, chosen: bool) {
        let (rect, response) = ui.allocate_exact_size(tile, Sense::click());
        self.spots.push((format!("theme {name}"), rect));
        if ui.is_rect_visible(rect) {
            let texture = self.theme_thumb(name);
            card(ui, &response, rect, chosen, texture, icons::PALETTE, name);
        }
        if response.clicked() {
            if let Some(theme) = ThemeFile::ready_made(name) {
                self.set_theme(theme);
            }
        }
        response
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Use this theme. Everything below can be changed afterwards");
    }

    fn theme_fields(&mut self, ui: &mut Ui, theme: &mut ThemeFile) {
        const CELL: f32 = 218.0;
        const LABEL: f32 = 92.0;
        let columns = columns(ui.available_width() - 10.0, CELL);
        let cell = |ui: &mut Ui, name: &str, hint: &str, field: &mut dyn FnMut(&mut Ui)| {
            ui.allocate_ui_with_layout(
                vec2(CELL, 28.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_size(vec2(CELL, 28.0));
                    let left = ui.cursor().left();
                    let label = egui::Label::new(egui::RichText::new(name).color(WEAK));
                    ui.add(label).on_hover_text(hint);
                    ui.add_space((left + LABEL - ui.cursor().left()).max(0.0));
                    field(ui);
                },
            );
        };
        fn color(color: &mut Vec4) -> impl FnMut(&mut Ui) + '_ {
            |ui| {
                let mut shown = color.to_array();
                if ui.color_edit_button_rgba_unmultiplied(&mut shown).changed() {
                    *color = shown.into();
                }
            }
        }
        fn slide<'a>(
            value: &'a mut f32,
            to: f32,
            step: f64,
            unit: &'static str,
        ) -> impl FnMut(&mut Ui) + 'a {
            move |ui| {
                ui.spacing_mut().slider_width = 62.0;
                let slider = egui::Slider::new(value, 0.0..=to).step_by(step);
                ui.add(slider.suffix(unit));
            }
        }
        let names = &self.names.fonts;
        type Field<'a> = Box<dyn FnMut(&mut Ui) + 'a>;
        let mut cells: Vec<(&str, &str, Field)> = vec![
            (
                "Accent",
                "The main button, and everything that is on",
                Box::new(color(&mut theme.accent)),
            ),
            (
                "Surface",
                "Behind windows and panels",
                Box::new(color(&mut theme.surface)),
            ),
            (
                "Raised",
                "Buttons, and what lies on a panel",
                Box::new(color(&mut theme.raised)),
            ),
            (
                "Sunken",
                "Text fields and the way of a slider",
                Box::new(color(&mut theme.sunken)),
            ),
            (
                "Lines",
                "Around panels, fields and buttons",
                Box::new(color(&mut theme.line)),
            ),
            ("Text", "Words and icons", Box::new(color(&mut theme.text))),
            (
                "Notes",
                "Words that matter less",
                Box::new(color(&mut theme.note)),
            ),
            (
                "Danger",
                "Buttons that delete or end something",
                Box::new(color(&mut theme.danger)),
            ),
            ("Good", "Full health", Box::new(color(&mut theme.good))),
            (
                "Corners",
                "How round buttons are. The rest follows",
                Box::new(slide(&mut theme.corner, 40.0, 1.0, "")),
            ),
            (
                "Line width",
                "Of the lines around things",
                Box::new(slide(&mut theme.border, 8.0, 0.5, "")),
            ),
            (
                "Thickness",
                "How thick buttons are. They sink in when pressed",
                Box::new(slide(&mut theme.depth, 14.0, 1.0, "")),
            ),
            (
                "Shadow",
                "How far the shadow of a window reaches",
                Box::new(slide(&mut theme.shadow, 100.0, 1.0, "")),
            ),
            (
                "Motion",
                "How long a change takes, such as a button that lights up",
                Box::new(slide(&mut theme.motion, 0.5, 0.01, " s")),
            ),
            (
                "Font",
                "Of all parts",
                Box::new(|ui| font_field(ui, "theme font", "Ubuntu", names, &mut theme.font)),
            ),
            (
                "Title font",
                "Of titles only",
                Box::new(|ui| {
                    font_field(
                        ui,
                        "theme title font",
                        "The same",
                        names,
                        &mut theme.title_font,
                    )
                }),
            ),
        ];
        ui.spacing_mut().item_spacing = vec2(GAP_BETWEEN, 4.0);
        for row in cells.chunks_mut(columns) {
            ui.horizontal(|ui| {
                for (name, hint, field) in row {
                    cell(ui, name, hint, field);
                }
            });
        }
    }
}

const WHOLE: Rect = Rect {
    min: pos2(0.0, 0.0),
    max: pos2(1.0, 1.0),
};

/// Windows and whole screens never belong into a list.
fn is_whole(part: &Part) -> bool {
    let first = part.objects.first();
    first.is_some_and(|object| object.components.contains_key("UiWindow"))
}

fn entries() -> Vec<(Shown, &'static str, Color32, &'static str)> {
    let mut all = vec![(Shown::All, icons::SQUARES_FOUR, PINK, "All parts")];
    let groups = groups().into_iter();
    all.extend(groups.map(|name| (Shown::Group(name), icons::of_part_group(name), PINK, name)));
    all.push((Shown::Theme, icons::PALETTE, AMBER, "Theme"));
    all
}

fn tile_of(width: f32) -> egui::Vec2 {
    let picture = width * PART.1 as f32 / PART.0 as f32;
    vec2(width, picture.round() + NAME)
}

fn columns(room: f32, width: f32) -> usize {
    (((room + GAP_BETWEEN) / (width + GAP_BETWEEN)).floor() as usize).max(1)
}

fn font_field(ui: &mut Ui, id: &str, none: &str, names: &[String], font: &mut Option<String>) {
    let mut name = font.clone().unwrap_or_default();
    if inspector::pick_font(ui, id, none, names, &mut name) {
        *font = Some(name).filter(|name| !name.is_empty());
    }
}

pub fn tree_row(
    ui: &mut Ui,
    inset: f32,
    icon: &str,
    color: Color32,
    name: &str,
    count: &str,
    here: bool,
) -> Response {
    let size = vec2(ui.available_width(), 27.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter();
    if here {
        painter.rect_filled(rect, 0.0, CHOSEN);
    } else if response.hovered() {
        painter.rect_filled(rect, 0.0, CARD);
    }
    let left = egui::Align2::LEFT_CENTER;
    let at = rect.left_center() + vec2(12.0 + inset, 0.0);
    painter.text(at, left, icon, solid(16.0), color);
    let at = at + vec2(24.0, 0.0);
    painter.text(at, left, name, font(BODY), TEXT);
    let at = rect.right_center() - vec2(12.0, 0.0);
    painter.text(at, egui::Align2::RIGHT_CENTER, count, font(11.5), FAINT);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// A picture with an icon and a name below it.
fn card(
    ui: &Ui,
    response: &Response,
    rect: Rect,
    chosen: bool,
    texture: Option<egui::TextureId>,
    icon: &str,
    name: &str,
) {
    let over = response.hovered() || response.has_focus();
    let over = ui.ctx().animate_bool_with_time(response.id, over, 0.08);
    let fill = match chosen {
        true => CHOSEN,
        false => mix(CARD, CARD_HOVER, over),
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 6.0, fill);
    let picture = rect.with_max_y(rect.bottom() - NAME).shrink(3.0);
    match texture {
        Some(texture) => {
            let source = egui::load::SizedTexture::new(texture, picture.size());
            egui::Image::new(source)
                .corner_radius(4.0)
                .alt_text(name)
                .paint_at(ui, picture);
        }
        None => {
            painter.rect_filled(picture, 4.0, INPUT);
            let middle = egui::Align2::CENTER_CENTER;
            painter.text(picture.center(), middle, icon, solid(28.0), FAINT);
        }
    }
    let color = if chosen {
        ACCENT
    } else {
        mix(WEAK, PINK, over)
    };
    let line = pos2(rect.left() + 9.0, rect.bottom() - NAME * 0.5);
    painter.text(line, egui::Align2::LEFT_CENTER, icon, solid(16.0), color);
    let words = widgets::line(ui, name, font(12.5), rect.width() - 38.0);
    let at = pos2(line.x + 23.0, line.y - words.size().y * 0.5);
    painter.galley(at, words, TEXT);
    if chosen {
        let line = Stroke::new(1.5, ACCENT);
        painter.rect_stroke(rect, 6.0, line, StrokeKind::Outside);
    }
}
