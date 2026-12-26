//! The Library tab: shelves on the left, cards in the middle, and what is
//! chosen on the right.

use egui::{
    pos2, vec2, Align2, Color32, CursorIcon, Rect, Response, Sense, Stroke, StrokeKind, Ui,
};
use real_runtime::AssetKind;

use super::entry::{is_code, Entry, Kind, Shelf};
use super::Place;
use crate::icons;
use crate::theme::*;
use crate::widgets::{self, Tool};
use crate::workspace::Workspace;

const SHELVES: f32 = 172.0;
/// How far the parts of a shelf are moved in.
const PART: f32 = 18.0;
/// From these widths on, there is room for the shelves and for the details.
const WITH_SHELVES: f32 = 700.0;
const WITH_DETAILS: f32 = 560.0;
const DETAILS: f32 = 290.0;
/// Below this height, the details have a small picture, this wide.
const LOW: f32 = 300.0;
const SMALL: f32 = 92.0;
const SMALLEST: f32 = 104.0;
const LARGEST: f32 = 240.0;
const NAME: f32 = 32.0;
const GAP_BETWEEN: f32 = 8.0;
/// Pictures are this much higher than wide.
const SHAPE: f32 = 0.75;
const WHOLE: Rect = Rect {
    min: pos2(0.0, 0.0),
    max: pos2(1.0, 1.0),
};

/// An entry dragged out of the panel.
pub struct DraggedEntry(pub String);

/// What the panel shows.
pub struct Shown {
    pub shelf: Shelf,
    pub search: String,
    pub picked: Option<String>,
    /// How wide the pictures are.
    pub size: f32,
    /// The low-poly look instead of the stylized one.
    pub low: bool,
}

impl Default for Shown {
    fn default() -> Self {
        Self {
            shelf: Shelf::Everything,
            search: String::new(),
            picked: None,
            size: 144.0,
            low: false,
        }
    }
}

fn sign(shelf: Shelf) -> (&'static str, Color32) {
    let kind = match shelf {
        Shelf::Everything => return (icons::SQUARES_FOUR, GREEN),
        Shelf::Models => return (icons::CUBE, CYAN),
        Shelf::Of(kind) => kind,
    };
    match kind {
        Kind::Play => (icons::PUZZLE_PIECE, LIME),
        Kind::Systems => (icons::STACK, BLUE),
        Kind::Things => (icons::TREASURE_CHEST, APRICOT),
        Kind::Nature => (icons::TREE, GREEN),
        Kind::Figures => (icons::PERSON, BLUE),
        Kind::Vehicles => (icons::CAR, CYAN),
        Kind::Effects => (icons::SPARKLE, YELLOW),
        Kind::Materials => (icons::PALETTE, PINK),
        Kind::Sounds => (icons::SPEAKER_HIGH, PURPLE),
        Kind::Music => (icons::MUSIC_NOTES, PURPLE),
    }
}

fn is_heard(entry: &Entry) -> bool {
    AssetKind::of(&entry.card.main) == Some(AssetKind::Sound)
}

/// Such as "24 KB".
fn size_text(bytes: u64) -> String {
    match bytes {
        0..1_000 => format!("{bytes} bytes"),
        1_000..1_000_000 => format!("{} KB", bytes / 1000),
        _ => format!("{:.1} MB", bytes as f64 / 1e6),
    }
}

/// What a license allows, in simple words.
fn license_text(license: &str) -> &'static str {
    match license {
        "CC0-1.0" => "Free for everything, also in games that are sold. Nobody has to be named.",
        "MIT" => "Free for everything, also in games that are sold. The export names the author.",
        _ => "Free for everything, also in games that are sold, if the author is named. The export does that.",
    }
}

impl Workspace {
    /// Adds an entry, and tells in the bar below if that does not work.
    pub fn start_adding(&mut self, id: &str, place: Place) {
        if let Err(problem) = self.add_entry(id, place) {
            self.say(problem);
        }
    }

    pub fn library_tab(&mut self, ui: &mut Ui) {
        self.library.open();
        let bar = egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 6));
        bar.show(ui, |ui| ui.horizontal(|ui| self.library_bar(ui)));
        let mut room = ui.available_rect_before_wrap();
        if room.width() >= WITH_SHELVES {
            let (left, rest) = room.split_left_right_at_x(room.left() + SHELVES);
            ui.painter().rect_filled(left, 0.0, SIDEBAR);
            ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| self.shelves(ui));
            room = rest;
        }
        let picked = self.library.shown.picked.as_ref();
        let index = self.library.index.as_ref();
        let picked = picked.and_then(|id| index?.get(id)).cloned();
        ui.painter()
            .rect_filled(room, 0.0, mix(BACKGROUND, INPUT, 0.35));
        match picked {
            // Without room for both, the details take the place of the cards.
            Some(entry) if room.width() < WITH_DETAILS => {
                self.details(ui, room, &entry, true);
                return;
            }
            Some(entry) => {
                let (rest, right) = room.split_left_right_at_x(room.right() - DETAILS);
                self.details(ui, right, &entry, false);
                room = rest;
            }
            None => {}
        }
        let inside = room.shrink2(vec2(10.0, 0.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(inside), |ui| {
            self.library_cards(ui);
        });
    }

    fn library_bar(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.x = 5.0;
        let width = ui.available_width();
        if width < WITH_SHELVES {
            let shelf = self.library.shown.shelf;
            let ((icon, color), name) = (sign(shelf), shelf.name());
            let pick = Tool::new(icon, "What is shown").text(name).color(color);
            let button = pick.raised().arrow().menu(ui, |ui| {
                ui.set_min_width(170.0);
                for shelf in Shelf::all() {
                    let (icon, color) = sign(shelf);
                    let clicked = ui.horizontal(|ui| {
                        if shelf.is_part() {
                            ui.add_space(PART);
                        }
                        widgets::entry(ui, icon, color, shelf.name())
                    });
                    if clicked.inner {
                        self.show_shelf(shelf);
                    }
                }
            });
            self.spots.push(("library shelves".into(), button.rect));
        } else if width >= 980.0 {
            let words = "Double-click adds something to the project, or drag it into the scene.";
            ui.label(egui::RichText::new(words).size(12.0).color(WEAK));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(4.0);
            let looking = self.library.is_looking();
            let again = Tool::new(icons::ARROWS_CLOCKWISE, "Look for new things");
            let again = again.enabled(!looking).show(ui);
            self.spots.push(("library again".into(), again.rect));
            if again.clicked() {
                self.library.look_again();
            }
            let low = Tool::new(icons::TRIANGLE, "Show the low-poly look. Both come along");
            let low = low.on(self.library.shown.low).show(ui);
            self.spots.push(("library low".into(), low.rect));
            if low.clicked() {
                self.library.shown.low ^= true;
            }
            if width >= 760.0 {
                ui.spacing_mut().slider_width = 84.0;
                let size = &mut self.library.shown.size;
                let slider = egui::Slider::new(size, SMALLEST..=LARGEST).show_value(false);
                ui.add(slider).on_hover_text("How large the pictures are");
                let icon = egui::RichText::new(icons::IMAGE).font(solid(16.0));
                ui.label(icon.color(WEAK));
                ui.add_space(6.0);
            }
            let width = (ui.available_width() - 10.0).clamp(60.0, 220.0);
            let search = &mut self.library.shown.search;
            let field = widgets::search(ui, search, "Search the library", width);
            self.spots.push(("library search".into(), field.rect));
            if field.changed() {
                self.library.shown.picked = None;
            }
        });
    }

    fn show_shelf(&mut self, shelf: Shelf) {
        let shown = &mut self.library.shown;
        shown.shelf = shelf;
        shown.search.clear();
        shown.picked = None;
    }

    fn shelves(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let area = egui::ScrollArea::vertical().id_salt("shelves");
        area.auto_shrink(false).show(ui, |ui| {
            ui.add_space(4.0);
            let open = self.library.shown.shelf;
            let open = open == Shelf::Models || open.is_part();
            for shelf in Shelf::all().filter(|shelf| open || !shelf.is_part()) {
                let ((icon, color), name) = (sign(shelf), shelf.name());
                let shown = &self.library.shown;
                let here = shown.shelf == shelf && shown.search.is_empty();
                let inset = if shelf.is_part() { PART } else { 0.0 };
                let row = crate::parts::tree_row(ui, inset, icon, color, name, "", here);
                self.spots.push((format!("shelf {name}"), row.rect));
                if row.clicked() {
                    self.show_shelf(shelf);
                }
            }
        });
    }

    fn library_cards(&mut self, ui: &mut Ui) {
        let Some(index) = &self.library.index else {
            match self.library.problem() {
                Some(problem) => {
                    let problem = problem.to_string();
                    let words = format!("{problem} Check the connection, then look again.");
                    widgets::nothing(ui, icons::PLUGS, &words);
                }
                None => widgets::nothing(ui, icons::STOREFRONT, "Looking what there is…"),
            }
            return;
        };
        let shown = &self.library.shown;
        let search = shown.search.trim();
        let shelf = match search.is_empty() {
            true => shown.shelf,
            false => Shelf::Everything,
        };
        let found: Vec<Entry> = index.search(search, shelf).into_iter().cloned().collect();
        if found.is_empty() {
            let words = match search.is_empty() {
                true => "Nothing on this shelf yet.",
                false => "Nothing in the library fits these words.",
            };
            widgets::nothing(ui, icons::STOREFRONT, words);
            return;
        }
        let width = shown.size;
        let tile = vec2(width, (width * SHAPE).round() + NAME);
        let room = ui.available_width() - 10.0;
        let columns = ((room + GAP_BETWEEN) / (width + GAP_BETWEEN)) as usize;
        let columns = columns.max(1);
        let area = egui::ScrollArea::vertical().id_salt(("library", shelf));
        area.auto_shrink(false).show(ui, |ui| {
            ui.add_space(8.0);
            ui.spacing_mut().item_spacing = vec2(GAP_BETWEEN, GAP_BETWEEN);
            for row in found.chunks(columns) {
                ui.horizontal(|ui| {
                    for entry in row {
                        self.library_card(ui, tile, entry);
                    }
                });
            }
            ui.add_space(6.0);
        });
    }

    fn library_card(&mut self, ui: &mut Ui, tile: egui::Vec2, entry: &Entry) {
        let (rect, response) = ui.allocate_exact_size(tile, Sense::click_and_drag());
        self.spots.push((format!("entry {}", entry.id), rect));
        let name = &entry.card.name;
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        if ui.is_rect_visible(rect) {
            let chosen = self.library.shown.picked.as_deref() == Some(&entry.id);
            self.paint_card(ui, rect, &response, entry, chosen);
        }
        if response.drag_started() {
            response.dnd_set_drag_payload(DraggedEntry(entry.id.clone()));
        }
        if response.dragged() {
            self.show_dragged_entry(ui, entry);
        }
        if response.clicked() {
            self.library.shown.picked = Some(entry.id.clone());
        }
        if response.double_clicked() {
            self.start_adding(&entry.id, Place::Scene);
        }
        response
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(&entry.card.about);
    }

    fn paint_card(
        &mut self,
        ui: &Ui,
        rect: Rect,
        response: &Response,
        entry: &Entry,
        chosen: bool,
    ) {
        let over = response.hovered() || response.has_focus();
        let over = ui.ctx().animate_bool_with_time(response.id, over, 0.08);
        let painter = ui.painter().clone();
        painter.rect_filled(
            rect,
            6.0,
            match chosen {
                true => CHOSEN,
                false => mix(CARD, CARD_HOVER, over),
            },
        );
        let picture = rect.with_max_y(rect.bottom() - NAME).shrink(3.0);
        self.paint_picture(ui, picture, entry);
        if self.has_entry(entry) {
            let place = picture.right_top() + vec2(-13.0, 13.0);
            painter.circle_filled(place, 9.0, INPUT.gamma_multiply(0.85));
            let icon = icons::CHECK_CIRCLE;
            painter.text(place, Align2::CENTER_CENTER, icon, solid(16.0), GOOD);
        }
        if let Some((_, part)) = self.library.progress().filter(|(id, _)| *id == entry.id) {
            let line = picture.with_min_y(picture.bottom() - 4.0);
            painter.rect_filled(line, 2.0, INPUT);
            let done = line.with_max_x(line.left() + line.width() * part.max(0.05));
            painter.rect_filled(done, 2.0, ACCENT);
        }
        let (icon, color) = sign(Shelf::Of(entry.card.kind));
        let line = pos2(rect.left() + 9.0, rect.bottom() - NAME * 0.5);
        painter.text(line, Align2::LEFT_CENTER, icon, solid(16.0), color);
        let words = widgets::line(ui, &entry.card.name, font(12.5), rect.width() - 38.0);
        let at = pos2(line.x + 23.0, line.y - words.size().y * 0.5);
        painter.galley(at, words, TEXT);
        if chosen {
            let line = Stroke::new(1.5, ACCENT);
            painter.rect_stroke(rect, 6.0, line, StrokeKind::Outside);
        }
    }

    fn paint_picture(&mut self, ui: &Ui, place: Rect, entry: &Entry) {
        let low = self.library.shown.low;
        if let Some(texture) = self.library.picture(entry, low) {
            let source = egui::load::SizedTexture::new(texture, place.size());
            egui::Image::new(source)
                .corner_radius(4.0)
                .alt_text(&entry.card.name)
                .paint_at(ui, place);
            return;
        }
        let painter = ui.painter();
        painter.rect_filled(place, 4.0, INPUT);
        let (icon, color) = sign(Shelf::Of(entry.card.kind));
        if entry.pictures.is_empty() {
            // Sounds show a wave of their own, always the same for each.
            wave(ui, place, &entry.id, color, self.library.is_heard(entry));
        } else {
            let size = solid(place.height() * 0.3);
            painter.text(place.center(), Align2::CENTER_CENTER, icon, size, FAINT);
        }
    }

    /// What is being dragged, next to the mouse.
    fn show_dragged_entry(&mut self, ui: &Ui, entry: &Entry) {
        let Some(at) = ui.input(|input| input.pointer.latest_pos()) else {
            return;
        };
        let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("dragged entry"));
        let painter = ui.ctx().layer_painter(layer);
        let rect = Rect::from_min_size(at + vec2(14.0, 12.0), vec2(88.0, 66.0));
        painter.rect_filled(rect, CORNER, INPUT);
        match self.library.picture(entry, self.library.shown.low) {
            Some(texture) => {
                painter.image(texture, rect, WHOLE, Color32::WHITE);
            }
            None => {
                let (icon, color) = sign(Shelf::Of(entry.card.kind));
                let middle = Align2::CENTER_CENTER;
                painter.text(rect.center(), middle, icon, solid(30.0), color);
            }
        }
        let line = Stroke::new(1.5, ACCENT);
        painter.rect_stroke(rect, CORNER, line, StrokeKind::Outside);
    }

    /// Everything about one entry. `alone` if it covers the cards.
    fn details(&mut self, ui: &mut Ui, room: Rect, entry: &Entry, alone: bool) {
        ui.painter().rect_filled(room, 0.0, SIDEBAR);
        let foot = 48.0;
        let inside = room.shrink2(vec2(12.0, 8.0));
        let (top, foot) = inside.split_top_bottom_at_y(inside.bottom() - foot);
        ui.scope_builder(egui::UiBuilder::new().max_rect(top), |ui| {
            let area = egui::ScrollArea::vertical().id_salt(("details", &entry.id));
            area.auto_shrink(false).show(ui, |ui| {
                self.about_entry(ui, entry, alone);
            });
        });
        let line = Stroke::new(1.0, LINE);
        let above = foot.top() + 2.0;
        ui.painter().hline(room.x_range(), above, line);
        let foot = foot.with_min_y(foot.top() + 11.0);
        ui.scope_builder(egui::UiBuilder::new().max_rect(foot), |ui| {
            ui.horizontal(|ui| self.entry_buttons(ui, entry));
        });
    }

    fn about_entry(&mut self, ui: &mut Ui, entry: &Entry, alone: bool) {
        let card = &entry.card;
        ui.horizontal(|ui| {
            if alone {
                let back = Tool::new(icons::ARROW_LEFT, "Back to the others").show(ui);
                self.spots.push(("entry back".into(), back.rect));
                if back.clicked() {
                    self.library.shown.picked = None;
                }
            }
            let name = egui::RichText::new(&card.name).font(medium(HEADING));
            ui.add(egui::Label::new(name).truncate());
            if !alone {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let close = Tool::new(icons::X, "Close").show(ui);
                    self.spots.push(("entry close".into(), close.rect));
                    if close.clicked() {
                        self.library.shown.picked = None;
                    }
                });
            }
        });
        ui.add_space(4.0);
        // Where there is little room, the words stand next to a small picture.
        let low = ui.clip_rect().height() < LOW;
        let width = match low {
            true => SMALL,
            false => ui.available_width().min(DETAILS) - 8.0,
        };
        let size = vec2(width, (width * SHAPE).round());
        if low {
            ui.horizontal_top(|ui| {
                let (place, _) = ui.allocate_exact_size(size, Sense::hover());
                self.paint_picture(ui, place, entry);
                ui.add_space(4.0);
                ui.vertical(|ui| self.words_of_entry(ui, entry));
            });
        } else {
            let (place, _) = ui.allocate_exact_size(size, Sense::hover());
            self.paint_picture(ui, place, entry);
            ui.add_space(6.0);
            self.words_of_entry(ui, entry);
        }
    }

    fn words_of_entry(&self, ui: &mut Ui, entry: &Entry) {
        let card = &entry.card;
        ui.add(egui::Label::new(&card.about).wrap());
        ui.add_space(4.0);
        let weak = |text: String| egui::RichText::new(text).size(12.0).color(WEAK);
        let mut line = |icon: &str, words: String, hint: &str| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(egui::RichText::new(icon).font(solid(14.0)).color(WEAK));
                ui.label(weak(words)).on_hover_text(hint);
            });
        };
        let license = license_text(&card.license);
        let by = format!("{} by {}", card.license, card.author);
        line(icons::SCALES, by, license);
        let count = match entry.files.len() {
            1 => "1 file".to_string(),
            count => format!("{count} files"),
        };
        let names: Vec<&str> = entry.files.iter().map(|file| file.path.as_str()).collect();
        let size = format!("{count}, {}", size_text(entry.bytes()));
        line(icons::FILES, size, &names.join("\n"));
        if entry.has_code() {
            let code: Vec<&str> = names.into_iter().filter(|name| is_code(name)).collect();
            let hint = format!("{}\nLicense: {}", code.join("\n"), card.code_license);
            line(icons::CODE, "Brings scripts or shaders along".into(), &hint);
        }
        if !card.needs.is_empty() {
            let words = format!("Comes with {}", card.needs.join(", "));
            line(icons::LINK, words, "These are added too");
        }
        if !entry.fits() {
            let words = format!("Needs version {} of the engine", card.engine);
            line(icons::WARNING, words, "");
        }
    }

    fn entry_buttons(&mut self, ui: &mut Ui, entry: &Entry) {
        ui.spacing_mut().item_spacing.x = 6.0;
        let there = self.has_entry(entry);
        let kind = AssetKind::of(&entry.card.main);
        let stands = matches!(kind, Some(AssetKind::Prefab | AssetKind::Model));
        let (icon, words) = match (stands, there) {
            (true, _) => (icons::PLUS_CIRCLE, "Put into the scene"),
            (false, false) => (icons::DOWNLOAD_SIMPLE, "Add to the project"),
            (false, true) => (icons::CHECK_CIRCLE, "In the project"),
        };
        let free = self.library.progress().is_none() && self.play.is_none();
        let can = free && entry.fits() && (stands || !there);
        let add = widgets::primary(ui, icon, words, can);
        self.spots.push(("entry add".into(), add.rect));
        if add.clicked() {
            self.start_adding(&entry.id, Place::Scene);
        }
        if is_heard(entry) {
            let (icon, hint) = match self.library.is_heard(entry) {
                true => (icons::STOP, "Stop"),
                false => (icons::PLAY, "Listen"),
            };
            let listen = Tool::new(icon, hint).raised().show(ui);
            self.spots.push(("entry listen".into(), listen.rect));
            if listen.clicked() {
                self.library.listen(entry);
            }
        }
        if there {
            let main = entry.main();
            let copy = Tool::new(icons::CLIPBOARD_TEXT, "Copy its name, for scripts").raised();
            if copy.show(ui).clicked() {
                ui.ctx().copy_text(main);
                self.say("Copied its name");
            }
        }
    }
}

/// Bars like those of a sound, the same ones for the same name.
fn wave(ui: &Ui, place: Rect, name: &str, color: Color32, heard: bool) {
    const STEP: f32 = 5.0;
    let mut seed = name.bytes().fold(2_166_136_261u32, |sum, byte| {
        (sum ^ byte as u32).wrapping_mul(16_777_619)
    });
    let inside = place.shrink2(vec2(place.width() * 0.14, place.height() * 0.2));
    let count = (inside.width() / STEP) as usize;
    let color = match heard {
        true => color,
        false => color.gamma_multiply(0.7),
    };
    let time = ui.input(|input| input.time) as f32;
    for index in 0..count {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let chance = (seed >> 16) as f32 / 65_535.0;
        let along = index as f32 / count.max(1) as f32;
        // Loud at first, then it fades.
        let mut high = (0.25 + 0.75 * chance) * (1.0 - along * 0.7);
        if heard {
            high *= 0.75 + 0.25 * (time * 9.0 + index as f32 * 0.7).sin();
        }
        let x = inside.left() + (index as f32 + 0.5) * STEP;
        let size = vec2(3.0, (inside.height() * high).max(3.0));
        let bar = Rect::from_center_size(pos2(x, inside.center().y), size);
        ui.painter().rect_filled(bar, 1.5, color);
    }
}
