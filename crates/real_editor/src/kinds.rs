//! Pictures of what the Create menu makes from numbers: plants, vehicles, things
//! and figures. They are taken by `cargo run -p real_editor -- --shot
//! crates/real_editor/kinds kinds`, which also writes the list.

use std::collections::HashMap;

use egui::{vec2, Align2, Color32, CornerRadius, Rect, Sense, Ui};
use real_engine::prelude::*;
use real_engine::render::Renderer;
use real_props::{Figure, Prop, PropKind};
use real_scene::RawValue;

use crate::document::{Document, Id, Node};
use crate::icons;
use crate::objects::{self, Template, TEMPLATES};
use crate::theme::*;
use crate::widgets::{self, Tool as Button};
use crate::workspace::{Action, Workspace};

include!("../kinds/list.rs");

/// Pixels of one side of every picture.
pub const SIZE: u32 = 192;
/// How large they are drawn, before what is empty around them is cut away.
pub const DRAWN: u32 = 640;
/// How wide and high a picture is in the menu.
const SHOWN: f32 = 96.0;
const NAME: f32 = 24.0;
const GAP: f32 = 6.0;

/// Whether the menu shows pictures of this group.
pub fn has_pictures(group: &str) -> bool {
    [
        objects::PLANTS,
        objects::VEHICLES,
        objects::THINGS,
        objects::FIGURES,
    ]
    .contains(&group)
}

/// Everything that has a picture.
pub fn all() -> impl Iterator<Item = &'static Template> {
    TEMPLATES.iter().filter(|kind| has_pictures(kind.group))
}

/// Other words for what is built in, and words of the names it stands for.
const ALSO: [(&str, &str); 40] = [
    ("auto", "car"),
    ("automobile", "car"),
    ("vehicle", "vehicles"),
    ("truck", "pickup"),
    ("lorry", "van"),
    ("jeep", "off-roader"),
    ("plane", "airplane"),
    ("aircraft", "airplane"),
    ("boat", "ship"),
    ("galleon", "ship"),
    ("box", "crate"),
    ("treasure", "chest"),
    ("cask", "barrel"),
    ("keg", "barrel"),
    ("stone", "rock"),
    ("boulder", "rock"),
    ("cube", "block"),
    ("lava", "lava"),
    ("money", "coin"),
    ("lantern", "torch"),
    ("fire", "torch"),
    ("campfire", "fire"),
    ("gate", "door"),
    ("trap", "spikes"),
    ("temple", "ruin"),
    ("column", "ruin"),
    ("pine", "fir"),
    ("spruce", "fir"),
    ("christmas", "fir"),
    ("oak", "tree"),
    ("shrub", "bush"),
    ("hedge", "bush"),
    ("plant", "plants"),
    ("pier", "jetty"),
    ("dock", "jetty"),
    ("human", "person"),
    ("man", "person"),
    ("woman", "person"),
    ("character", "figures"),
    ("mage", "wizard"),
];
/// How much more the last word says than the others.
const LAST: usize = 5;
/// What is mostly looked for comes first.
const ORDER: [&str; 4] = [
    objects::THINGS,
    objects::FIGURES,
    objects::PLANTS,
    objects::VEHICLES,
];
/// Shorter words, such as "a" and "of", say nothing.
const SHORTEST: usize = 3;

fn words_of(text: &str) -> impl Iterator<Item = String> + '_ {
    let words = text.split(|c: char| !c.is_alphanumeric() && c != '-');
    let words = words.filter(|word| word.chars().count() >= SHORTEST);
    words.map(str::to_lowercase)
}

/// What is built in and fits the words, the best first. All of it without any.
pub fn like(text: &str) -> Vec<&'static Template> {
    // What comes after these only says how it looks.
    let short = text.split(" with ").next().unwrap_or(text);
    let short = short.split(" of ").next().unwrap_or(short);
    let asked: Vec<String> = words_of(short).collect();
    if asked.is_empty() {
        return match text.trim().is_empty() {
            true => {
                let mut kinds: Vec<_> = all().collect();
                kinds.sort_by_key(|kind| ORDER.iter().position(|group| *group == kind.group));
                kinds
            }
            false => Vec::new(),
        };
    }
    let fits = |word: &str, of_name: &str| {
        let single = |word: &str| word.strip_suffix('s').unwrap_or(word).to_string();
        let (word, of_name) = (single(word), single(of_name));
        // Somebody may still be typing the word.
        of_name.starts_with(&word)
    };
    let points = |kind: &Template| -> usize {
        let named: Vec<String> = words_of(kind.name).collect();
        let group = kind.group.to_lowercase();
        let of_word = |word: &String| {
            let also = ALSO.iter().filter(|(other, _)| fits(word, other));
            let also = also.map(|(_, meant)| *meant);
            if named.iter().any(|name| fits(word, name)) {
                return 3;
            }
            let mut also = also.chain([word.as_str()]);
            let meant = also.any(|meant| named.iter().any(|n| fits(meant, n)) || meant == group);
            usize::from(meant)
        };
        // The last word says what it is, those before it how it looks.
        let last = asked.last().map_or(0, of_word);
        let sum: usize = asked.iter().map(of_word).sum();
        sum + LAST * last
    };
    let mut found: Vec<(usize, &Template)> = all().map(|kind| (points(kind), kind)).collect();
    found.retain(|(points, _)| *points > 0);
    found.sort_by_key(|(points, _)| std::cmp::Reverse(*points));
    found.into_iter().map(|(_, kind)| kind).collect()
}

/// The name of a picture's file.
pub fn file_of(name: &str) -> String {
    format!("{}.jpg", name.to_lowercase().replace(' ', "-"))
}

/// The pictures that were shown so far, ready for the graphics card.
#[derive(Clone, Default)]
struct Shown(HashMap<&'static str, egui::TextureHandle>);

fn picture(context: &egui::Context, name: &'static str) -> Option<egui::TextureId> {
    let place = egui::Id::unique("pictures of kinds");
    let known = |data: &mut egui::util::IdTypeMap| {
        let shown = data.get_temp_mut_or_default::<Shown>(place);
        shown.0.get(name).map(egui::TextureHandle::id)
    };
    if let Some(known) = context.data_mut(known) {
        return Some(known);
    }
    let (_, bytes) = PICTURES.iter().find(|(known, _)| *known == name)?;
    let picture = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [picture.width() as usize, picture.height() as usize];
    let picture = egui::ColorImage::from_rgba_unmultiplied(size, &picture);
    let options = egui::TextureOptions::LINEAR;
    let texture = context.load_texture(format!("kind {name}"), picture, options);
    let id = texture.id();
    context.data_mut(|data| {
        let shown = data.get_temp_mut_or_default::<Shown>(place);
        shown.0.insert(name, texture);
    });
    Some(id)
}

/// All kinds of a group as cards. A click makes one.
pub fn gallery(ui: &mut Ui, group: &str, parent: Option<Id>, actions: &mut Vec<Action>) {
    let kinds: Vec<&Template> = TEMPLATES
        .iter()
        .filter(|template| template.group == group)
        .collect();
    let screen = ui.ctx().content_rect().size();
    let columns = match screen.x {
        ..620.0 => 2,
        ..900.0 => 3,
        _ => 4,
    };
    let columns = columns.min(kinds.len());
    ui.spacing_mut().item_spacing = vec2(GAP, GAP);
    let area = egui::ScrollArea::vertical().max_height((screen.y - 90.0).max(160.0));
    area.show(ui, |ui| {
        for row in kinds.chunks(columns) {
            ui.horizontal(|ui| {
                for kind in row {
                    if card(ui, kind.name, SHOWN).clicked() {
                        actions.push(Action::Create(kind.name, parent));
                        ui.close();
                    }
                }
            });
        }
    });
}

/// Pictures of these kinds, each group below its name. Returns the one that was
/// clicked.
pub fn shelves(
    ui: &mut Ui,
    kinds: &[&'static Template],
    spots: &mut Vec<(String, Rect)>,
) -> Option<&'static str> {
    let mut groups: Vec<&str> = Vec::new();
    for kind in kinds {
        if !groups.contains(&kind.group) {
            groups.push(kind.group);
        }
    }
    let mut chosen = None;
    let width = ui.available_width() - 10.0;
    let columns = (((width + GAP) / (SHOWN + GAP)) as usize).max(1);
    // Together they are as wide as the room.
    let side = (width + GAP) / columns as f32 - GAP;
    ui.spacing_mut().item_spacing = vec2(GAP, GAP);
    for group in groups {
        ui.label(egui::RichText::new(group).font(medium(BODY)));
        let own: Vec<_> = kinds.iter().filter(|kind| kind.group == group).collect();
        for row in own.chunks(columns) {
            ui.horizontal(|ui| {
                for kind in row {
                    let card = card(ui, kind.name, side);
                    spots.push((format!("kind {}", kind.name.to_lowercase()), card.rect));
                    if card.clicked() {
                        chosen = Some(kind.name);
                    }
                }
            });
        }
        ui.add_space(8.0);
    }
    chosen
}

/// `side` is that of its picture.
fn card(ui: &mut Ui, name: &'static str, side: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(side, side + NAME), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let over = response.hovered() || response.has_focus();
    let over = ui.ctx().animate_bool_with_time(response.id, over, 0.08);
    let painter = ui.painter();
    painter.rect_filled(rect, 6.0, mix(CARD, CARD_HOVER, over));
    let place = Rect::from_min_size(rect.min, egui::Vec2::splat(side)).shrink(2.0);
    match picture(ui.ctx(), name) {
        Some(texture) => {
            let source = egui::load::SizedTexture::new(texture, place.size());
            egui::Image::new(source)
                .corner_radius(CornerRadius::same(5))
                .tint(mix(Color32::from_gray(225), Color32::WHITE, over))
                .paint_at(ui, place);
        }
        None => {
            let (icon, color) = icons::of_template(name);
            let middle = place.center();
            painter.text(middle, Align2::CENTER_CENTER, icon, solid(30.0), color);
        }
    }
    // Long names get smaller letters before any are left out.
    let whole = |size: f32| {
        let words = ui.painter().layout_no_wrap(name.into(), font(size), TEXT);
        words.size().x <= rect.width() - 6.0
    };
    let size = if whole(12.5) { 12.5 } else { 11.0 };
    let words = widgets::line(ui, name, font(size), rect.width() - 6.0);
    let line = rect.bottom() - NAME * 0.5;
    let at = egui::pos2(
        rect.center().x - words.size().x * 0.5,
        line - words.size().y * 0.5,
    );
    ui.painter().galley(at, words, TEXT);
    response
}

/// A crate of a meter around its middle, and someone two meters tall, as files.
/// For pictures and tests of what is done with models.
pub fn crate_file(low: bool) -> Vec<u8> {
    let mut model = Prop::of(PropKind::Crate).model(low);
    // All parts side by side, as models from other programs mostly are.
    for index in 0..model.nodes.len() {
        let place = match model.nodes[index].parent.take() {
            Some(parent) => model.nodes[parent].transform.translation,
            None => Vec3::NEG_Y * 0.5,
        };
        model.nodes[index].transform.translation += place;
    }
    model.to_bytes().unwrap_or_default()
}

pub fn figure_file() -> Vec<u8> {
    let figure = Figure {
        height: 2.0,
        ..Figure::default()
    };
    figure.model(false).to_bytes().unwrap_or_default()
}

impl Workspace {
    /// Pictures one kind of the Create menu, seen from its front.
    pub fn draw_kind(
        &mut self,
        renderer: &mut Renderer,
        view: &wgpu::TextureView,
        kind: &Template,
    ) -> bool {
        let mut node = kind.node(&self.registry());
        let mut place = node.transform().unwrap_or_default();
        // The camera is at positive Z, and fronts are at negative Z.
        place.rotation = Quat::from_rotation_y(std::f32::consts::PI);
        node.set_transform(&place);
        self.draw_alone(renderer, view, (DRAWN, DRAWN), Document::default(), node)
    }

    /// What else can be done with a thing or figure made from numbers.
    pub fn made_links(&mut self, ui: &mut Ui, id: Id) {
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            let another = Button::new(
                icons::DICE_FIVE,
                "Another seed: the same with other details",
            );
            let another = another.text("Vary").color(CYAN).raised().show(ui);
            self.spots.push(("vary".into(), another.rect));
            if another.clicked() {
                self.vary(id);
            }
            let hint = "Write it as a .glb file into the project's models, for other programs too";
            let save = Button::new(icons::FLOPPY_DISK, hint);
            let save = save.text("Save as model").color(BLUE).raised().show(ui);
            self.spots.push(("save as model".into(), save.rect));
            if save.clicked() {
                self.run(Action::SaveModel(id));
            }
        });
    }

    fn vary(&mut self, id: Id) {
        self.document.edit(id, |node| {
            if let Some(mut prop) = read::<Prop>(node, "Prop") {
                prop.seed = prop.seed % 9999 + 1;
                write(node, "Prop", &prop);
            }
            if let Some(mut figure) = read::<Figure>(node, "Figure") {
                figure.seed = figure.seed % 9999 + 1;
                write(node, "Figure", &figure);
            }
        });
    }
}

fn read<T: serde::de::DeserializeOwned>(node: &Node, name: &str) -> Option<T> {
    node.components.get(name)?.into_rust().ok()
}

fn write<T: serde::Serialize>(node: &mut Node, name: &str, value: &T) {
    if let Ok(text) = RawValue::from_rust(value) {
        node.components.insert(name.into(), text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_find_what_is_built_in() {
        let first = |text| like(text).first().map(|kind| kind.name);
        assert_eq!(first("an old treasure chest"), Some("Chest"));
        assert_eq!(first("a wooden box"), Some("Crate"));
        assert_eq!(first("a chest with a stone lid"), Some("Chest"));
        assert_eq!(first("barr"), Some("Barrel"));
        assert_eq!(first("pine"), Some("Fir"));
        assert!(like("cars")
            .iter()
            .all(|kind| kind.group == objects::VEHICLES));
        assert!(like("vehicles").len() > 5);
        assert!(like("telescope").is_empty() && like("x").is_empty());
        assert_eq!(like("  ").len(), all().count());
    }

    #[test]
    fn every_kind_has_a_picture() {
        for kind in all() {
            let found = PICTURES.iter().find(|(name, _)| *name == kind.name);
            let (name, bytes) = found.unwrap_or_else(|| {
                panic!("{} has no picture. Run `cargo run -p real_editor -- --shot crates/real_editor/kinds kinds`", kind.name)
            });
            assert!(image::load_from_memory(bytes).is_ok(), "{name}");
        }
        assert_eq!(PICTURES.len(), all().count(), "a picture is left over");
    }
}
