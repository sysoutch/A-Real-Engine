//! The list of all nodes, with a search field. It opens where a new node is
//! wanted, and after a wire was dropped it only offers what fits.

use std::sync::Arc;

use egui::{vec2, Align2, Context, Id, Key, Pos2, Rect, Sense, Vec2};
use real_script::nodes::{
    readable, Function, Input, Node, NodeId, CALL, CHANGE, FIRE, FUNCTION, GET, GIVE_BACK, SET,
    THEN,
};

use super::language::{Catalogue, Definition, Kind};
use super::sheet::{Language, Sheet};
use super::{canvas, grid, of_group, End, Nodes, Page};
use crate::icons;
use crate::theme::*;
use crate::widgets;
use crate::workspace::Workspace;

const WIDTH: f32 = 330.0;
const HEIGHT: f32 = 420.0;
const LINE_HEIGHT: f32 = 26.0;

pub struct Palette {
    /// In the graph.
    at: Vec2,
    /// In the window.
    corner: Pos2,
    /// The end of a wire that waits for a node.
    from: Option<End>,
    search: String,
    /// The line that Enter takes.
    line: usize,
    /// Groups that are open while nothing is searched.
    open: Vec<String>,
    is_new: bool,
}

/// Something that can be added.
struct Offer {
    title: String,
    group: String,
    help: String,
    node: Node,
    definition: Arc<Definition>,
}

/// The groups in the order in which beginners need them.
const ORDER: [&str; 12] = [
    "Events",
    "Flow",
    "Variables",
    "Functions",
    "Player's input",
    "Place and movement",
    "Objects",
    "Logic",
    "Maths",
    "Places",
    "Sound",
    "Interface",
];

/// Other words that people look for.
const ALSO: &[(&str, &str)] = &[
    ("branch", "if else condition"),
    ("on start", "begin play ready"),
    ("on frame", "tick update"),
    ("on step", "fixed update"),
    ("on touch", "overlap collision trigger enter hit"),
    ("on leave", "overlap collision trigger exit"),
    ("wait", "delay sleep pause seconds"),
    ("every", "timer repeat interval"),
    ("repeat", "loop for times"),
    ("while", "loop"),
    ("for each", "loop list array"),
    ("glide", "tween lerp animate ease timeline"),
    ("once", "do once first"),
    ("alternate", "flip flop toggle"),
    ("pause between", "cooldown"),
    ("place", "vector vec make position"),
    ("split place", "break vector x y z"),
    ("join", "append concat text string"),
    ("object:destroy", "delete kill remove despawn"),
    ("spawn", "create make new instantiate object"),
    ("move", "translate position add offset walk"),
    ("send", "message call event"),
    ("on message", "event custom receive"),
    ("audio.play", "sound effect"),
    ("print", "log debug console"),
    (
        "object:walk_to",
        "ai move to follow chase navigation pathfinding navmesh go",
    ),
    ("nav.path", "pathfinding navigation navmesh route"),
    ("net.host", "multiplayer online network server open lobby"),
    (
        "net.join",
        "multiplayer online network client connect lobby",
    ),
    (
        "object:share",
        "multiplayer network sync replicate variable",
    ),
    ("object:net_send", "multiplayer network message rpc"),
    ("on net", "multiplayer network connected disconnected"),
    ("nav.random", "wander patrol navmesh"),
    ("on arrive", "reached goal move completed"),
    ("tiles.set", "tilemap paint block"),
    ("tiles.remove", "tilemap break dig block"),
    ("save.write", "store keep"),
    ("subtract", "minus -"),
    ("add", "plus +"),
    ("multiply", "times *"),
    ("divide", "/"),
    ("equal", "same is ="),
    ("greater", "more than >"),
    ("less", "smaller than <"),
    ("limit", "clamp"),
    ("remainder", "modulo rest %"),
    (
        "input.direction",
        "wasd arrow keys walk move stick joystick",
    ),
    ("box", "cube block"),
    ("ball", "sphere icosphere round"),
    ("cylinder", "cone pipe column"),
    ("ring", "torus donut"),
    ("plane", "quad floor sheet"),
    ("join shapes", "union merge combine boolean"),
    ("transform", "position rotate scale translate"),
    ("put on ground", "drop bottom floor"),
    ("noise", "displace perlin rough"),
    ("push", "inflate offset fatten"),
    ("bevel", "chamfer round edges"),
    ("subdivide", "subdivision surface detail"),
    ("weld", "merge by distance vertices"),
    ("measure", "bounding box size"),
    ("result", "output finished model"),
    ("tube", "curve to mesh pipe cable"),
    ("sweep", "curve to mesh profile loft"),
    ("extrude", "solidify pull up"),
    ("points along", "curve to points resample"),
    ("place copies", "instance on points duplicate array"),
    ("scatter", "distribute points on faces random"),
    ("vary points", "random jitter"),
    ("row", "line array copies"),
    ("paint", "color vertex"),
    ("shade", "smooth flat normals"),
    ("lay picture", "uv map texture"),
    ("pick", "switch if else choose"),
];

fn offers(graph: &Sheet, catalogue: &Catalogue) -> Vec<Offer> {
    let of = |kind: &str, of: &str| Node {
        kind: kind.into(),
        of: of.into(),
        ..Node::default()
    };
    let mut nodes: Vec<Node> = catalogue.iter().map(|one| of(&one.kind, "")).collect();
    for (name, kind) in &graph.variable_kinds() {
        nodes.push(of(GET, name));
        if graph.language == Language::Model {
            // Each object gives them their values, and no node changes them.
            continue;
        }
        nodes.push(of(SET, name));
        if *kind == Kind::Number {
            nodes.push(of(CHANGE, name));
        }
        if *kind == Kind::Event {
            nodes.push(of(FIRE, name));
        }
    }
    for Function { name, .. } in &graph.functions {
        let begins = |node: &Node| node.kind == FUNCTION && node.of == *name;
        if !graph.nodes.values().any(begins) {
            nodes.push(of(FUNCTION, name));
        }
        nodes.extend([CALL, GIVE_BACK].map(|what| of(what, name)));
    }
    let nodes = nodes.into_iter().filter_map(|node| {
        let definition = catalogue.define(graph, &node).ok()?;
        let title = match &*node.kind {
            FUNCTION => format!("Begin of {}", node.of),
            GET => format!("Get {}", node.of),
            _ => definition.title.clone(),
        };
        Some(Offer {
            title,
            group: definition.group.to_string(),
            help: definition.help.clone(),
            node,
            definition,
        })
    });
    nodes.collect()
}

/// The first socket of a new node that a loose end fits to.
fn partner(
    from: End,
    kind: Option<Kind>,
    definition: &Definition,
    language: Language,
) -> Option<usize> {
    match (from, kind) {
        (End::Leave(..), _) => definition.acts.then_some(0),
        (End::Enter(_), _) => (!definition.flows.is_empty()).then_some(0),
        (End::Output(..), Some(kind)) => {
            let sockets = definition.inputs.iter();
            let exact = sockets.clone().position(|one| one.kind == kind);
            exact.or_else(|| {
                sockets
                    .clone()
                    .position(|one| kind.fits(one.kind, language))
            })
        }
        (End::Input(..), Some(kind)) => {
            let sockets = definition.outputs.iter();
            let exact = sockets.clone().position(|one| one.kind == kind);
            exact.or_else(|| {
                sockets
                    .clone()
                    .position(|one| one.kind.fits(kind, language))
            })
        }
        _ => None,
    }
}

/// How well something matches what is searched. Lower is better.
fn rank(offer: &Offer, search: &str) -> Option<u32> {
    let (title, search) = (offer.title.to_lowercase(), search.trim().to_lowercase());
    let also = ALSO.iter().find(|(kind, _)| *kind == offer.node.kind);
    let also = also.map_or("", |(_, words)| words);
    let mut worst = 0;
    for word in search.split_whitespace() {
        let starts = |text: &str| text.split([' ', ':']).any(|part| part.starts_with(word));
        worst = worst.max(match () {
            _ if starts(&title) => 0,
            _ if starts(also) => 1,
            _ if title.contains(word) => 2,
            _ if offer.node.kind.contains(word) => 3,
            _ if offer.group.to_lowercase().contains(word) => 4,
            _ if starts(&offer.help.to_lowercase()) => 5,
            _ => return None,
        });
    }
    let begins = u32::from(!title.starts_with(&search));
    Some(worst * 2 + begins)
}

/// A line of the list.
enum Line<'a> {
    Group(&'a str, usize),
    Offer(&'a Offer),
}

impl Nodes {
    /// Opens the list at a place in the window.
    pub fn open_palette(&mut self, corner: Pos2, from: Option<End>) {
        let open = match self.palette.take() {
            Some(old) => old.open,
            None => ["Events", "Flow", "Shapes"].map(String::from).into(),
        };
        self.palette = Some(Palette {
            at: self.place_at(corner),
            corner,
            from,
            search: String::new(),
            line: 0,
            open,
            is_new: true,
        });
    }

    pub(super) fn palette_ui(
        &mut self,
        workspace: &mut Workspace,
        context: &Context,
        file: &str,
        catalogue: &Catalogue,
    ) {
        let Some(mut palette) = self.palette.take() else {
            return;
        };
        let page = self.pages.get_mut(file).expect("it is open");
        let kind = palette.from.and_then(|from| page.kind_of(from));
        let language = page.graph.language;
        let mut offers = offers(&page.graph, catalogue);
        if let Some(from) = palette.from {
            offers.retain(|offer| partner(from, kind, &offer.definition, language).is_some());
        }
        let is_searching = !palette.search.trim().is_empty();
        let mut lines: Vec<Line> = Vec::new();
        if is_searching {
            let mut found: Vec<(u32, &Offer)> = offers
                .iter()
                .filter_map(|offer| Some((rank(offer, &palette.search)?, offer)))
                .collect();
            // What is meant most often comes first among those that fit as well.
            found.sort_by_key(|(rank, offer)| {
                let is_usual = ALSO.iter().any(|(kind, _)| *kind == offer.node.kind);
                let is_rare = offer.group == "Components";
                (*rank, !is_usual, is_rare, offer.title.clone())
            });
            lines.extend(found.into_iter().map(|(_, offer)| Line::Offer(offer)));
        } else {
            // Those of models are in order already, after the variables.
            let mut groups: Vec<&str> = vec!["Variables"];
            if language == Language::Model {
                for one in catalogue.iter() {
                    if groups.last() != Some(&&*one.group) {
                        groups.push(&one.group);
                    }
                }
            }
            offers.sort_by_key(|offer| {
                let order: &[&str] = match language {
                    Language::Script => &ORDER,
                    Language::Model => &groups,
                };
                let place = order.iter().position(|one| *one == offer.group);
                (
                    place.unwrap_or(usize::MAX),
                    offer.group.clone(),
                    // The most useful ones come first where there is an order.
                    catalogue.place(&offer.node.kind),
                    offer.title.clone(),
                )
            });
            for part in offers.chunk_by(|a, b| a.group == b.group) {
                let group = &*part[0].group;
                lines.push(Line::Group(group, part.len()));
                // What fits to a wire is short enough to be shown at once.
                if palette.open.iter().any(|open| open == group) || offers.len() < 14 {
                    lines.extend(part.iter().map(Line::Offer));
                }
            }
        }
        let first = usize::from(!is_searching);
        let (up, down, enter, escape) = context.input_mut(|input| {
            let mut key = |key| input.consume_key(egui::Modifiers::NONE, key);
            (
                key(Key::ArrowUp),
                key(Key::ArrowDown),
                key(Key::Enter),
                key(Key::Escape),
            )
        });
        let before = palette.line;
        if up {
            palette.line = palette.line.saturating_sub(1);
        }
        if down {
            palette.line += 1;
        }
        let last = lines.len().saturating_sub(1);
        palette.line = palette.line.clamp(first.min(last), last);
        let has_moved = palette.line != before && !palette.is_new;

        let screen = context.content_rect();
        let size = vec2(WIDTH, HEIGHT.min(screen.height() - 24.0));
        let corner = egui::pos2(
            palette
                .corner
                .x
                .min(screen.right() - size.x - 20.0)
                .max(8.0),
            palette
                .corner
                .y
                .min(screen.bottom() - size.y - 20.0)
                .max(8.0),
        );
        let mut chosen: Option<Node> = None;
        let mut toggled: Option<String> = None;
        let area = egui::Area::new(Id::unique("node palette"))
            .order(egui::Order::Foreground)
            .fixed_pos(corner)
            .constrain(false);
        let shown = area.show(context, |ui| {
            let frame = egui::Frame::popup(ui.style()).inner_margin(egui::Margin::same(8));
            frame.show(ui, |ui| {
                ui.set_width(size.x);
                let hint = match (palette.from, kind) {
                    (Some(_), Some(kind)) => format!("Search what fits to {}", with_a(kind)),
                    (Some(_), None) => "Search what comes next".into(),
                    (None, _) => "Search all nodes".into(),
                };
                let field = widgets::search(ui, &mut palette.search, &hint, size.x);
                workspace.spots.push(("node search".into(), field.rect));
                field.request_focus();
                if field.changed() {
                    palette.line = 0;
                }
                ui.add_space(6.0);
                let list = egui::ScrollArea::vertical()
                    .max_height(size.y - 100.0)
                    .auto_shrink([false, true])
                    .id_salt(is_searching);
                let mut about: Option<&Offer> = None;
                list.show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    if lines.is_empty() {
                        ui.add_space(8.0);
                        ui.weak("Nothing has this name");
                        ui.add_space(8.0);
                    }
                    for (index, line) in lines.iter().enumerate() {
                        let size = vec2(ui.available_width(), LINE_HEIGHT);
                        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                        let is_line = index == palette.line;
                        if is_line && has_moved {
                            response.scroll_to_me(None);
                        }
                        if response.hovered() && ui.input(|i| i.pointer.is_moving()) {
                            palette.line = index;
                        }
                        if !ui.is_rect_visible(rect) {
                            if let (true, Line::Offer(offer)) = (is_line, line) {
                                about = Some(offer);
                            }
                            continue;
                        }
                        let fill = if is_line {
                            SELECTED
                        } else {
                            egui::Color32::TRANSPARENT
                        };
                        let painter = ui.painter_at(rect);
                        painter.rect_filled(rect, CORNER, fill);
                        let left = rect.left_center();
                        let text = |x: f32, words: &str, font, color| {
                            let at = left + vec2(x, 0.0);
                            painter.text(at, Align2::LEFT_CENTER, words, font, color)
                        };
                        match line {
                            Line::Group(group, count) => {
                                let is_open = palette.open.iter().any(|open| open == group);
                                let caret = match is_open || offers.len() < 14 {
                                    true => icons::CARET_DOWN,
                                    false => icons::CARET_RIGHT,
                                };
                                let (icon, color) = of_group(group);
                                text(7.0, caret, solid(11.0), WEAK);
                                text(24.0, icon, solid(16.0), color);
                                text(47.0, group, medium(BODY), TEXT);
                                painter.text(
                                    rect.right_center() - vec2(8.0, 0.0),
                                    Align2::RIGHT_CENTER,
                                    count,
                                    font(SMALL),
                                    FAINT,
                                );
                                if response.clicked() || (enter && is_line) {
                                    toggled = Some(group.to_string());
                                }
                            }
                            Line::Offer(offer) => {
                                let (icon, color) = of_group(&offer.group);
                                let x = if is_searching { 7.0 } else { 26.0 };
                                text(x, icon, solid(15.0), color);
                                text(x + 23.0, &offer.title, font(BODY), TEXT);
                                if is_searching {
                                    let color = if is_line { WEAK } else { FAINT };
                                    painter.text(
                                        rect.right_center() - vec2(8.0, 0.0),
                                        Align2::RIGHT_CENTER,
                                        &offer.group,
                                        font(11.5),
                                        color,
                                    );
                                }
                                if is_line {
                                    about = Some(offer);
                                    workspace.spots.push(("node choice".into(), rect));
                                }
                                if response.clicked() || (enter && is_line) {
                                    chosen = Some(offer.node.clone());
                                }
                            }
                        }
                    }
                });
                // What the chosen one is for, in room that is always there.
                let room = vec2(size.x, 46.0);
                let (rect, _) = ui.allocate_exact_size(room, Sense::hover());
                let line = egui::Stroke::new(1.0, LINE);
                ui.painter().hline(rect.x_range(), rect.top() + 4.0, line);
                let words = match about {
                    Some(offer) => &*offer.help,
                    None if is_searching => "",
                    None => "Click a group to open it, or type what you are looking for.",
                };
                let painter = ui.painter_at(rect);
                let words = painter.layout(words.into(), font(SMALL), WEAK, rect.width() - 8.0);
                painter.galley(rect.min + vec2(4.0, 10.0), words, WEAK);
            });
        });
        if let Some(group) = toggled {
            match palette.open.iter().position(|open| *open == group) {
                Some(index) => {
                    palette.open.remove(index);
                }
                None => palette.open.push(group),
            }
        }
        if let Some(node) = chosen {
            let id = page.add(node, palette.at, palette.from, kind, catalogue);
            page.selection = [id].into();
            page.frame = None;
            page.wire = None;
            return;
        }
        let place: Rect = shown.response.rect;
        let is_outside = context.input(|input| {
            let pressed = input.pointer.any_pressed();
            let at = input.pointer.interact_pos();
            pressed && at.is_some_and(|at| !place.contains(at))
        });
        if escape || (is_outside && !palette.is_new) {
            return;
        }
        palette.is_new = false;
        self.palette = Some(palette);
    }
}

fn with_a(kind: Kind) -> String {
    match kind {
        Kind::Any | Kind::Text | Kind::Flag => kind.name().into(),
        Kind::Object => "an object".into(),
        Kind::Event => "an event".into(),
        Kind::Points => kind.name().into(),
        kind => format!("a {}", kind.name()),
    }
}

impl Page {
    /// Adds a node, and connects it to a loose end.
    pub(super) fn add(
        &mut self,
        mut node: Node,
        at: Vec2,
        from: Option<End>,
        kind: Option<Kind>,
        catalogue: &Catalogue,
    ) -> NodeId {
        node.at = (grid(at.x), grid(at.y));
        let definition = catalogue.define(&self.graph, &node).ok();
        let id = self.graph.add(node);
        if let (Some(from), Some(definition)) = (from, definition) {
            if let Some(index) = partner(from, kind, &definition, self.graph.language) {
                let socket = definition.inputs.get(index);
                let output = definition.outputs.get(index);
                let nodes = &mut self.graph.nodes;
                let known = self.known.get(&from.node()).cloned();
                match (from, known) {
                    (End::Leave(other, way), Some(known)) => {
                        let old = nodes
                            .get_mut(&other)
                            .and_then(|node| node.then.insert(known.flows[way].clone(), id));
                        // It goes in between two that were connected.
                        let flow = definition.flows.first();
                        if let (Some(old), Some(flow)) = (old, flow) {
                            let node = nodes.get_mut(&id).expect("just added");
                            node.then.insert(flow.clone(), old);
                        }
                    }
                    (End::Enter(other), _) => {
                        let flow = definition.flows.iter().find(|flow| *flow == THEN);
                        if let Some(flow) = flow.or(definition.flows.first()) {
                            let node = nodes.get_mut(&id).expect("just added");
                            node.then.insert(flow.clone(), other);
                        }
                    }
                    (End::Output(other, place), Some(known)) => {
                        if let Some(socket) = socket {
                            let input = Input::From(other, known.outputs[place].name.clone());
                            let node = nodes.get_mut(&id).expect("just added");
                            node.inputs.insert(socket.name.clone(), input);
                        }
                    }
                    (End::Input(other, place), Some(known)) => {
                        if let (Some(output), Some(other)) = (output, nodes.get_mut(&other)) {
                            let input = Input::From(id, output.name.clone());
                            other.inputs.insert(known.inputs[place].name.clone(), input);
                        }
                    }
                    _ => {}
                }
            }
            if from.is_left() {
                // Its right side is where the wire ended.
                let node = self.graph.nodes.get_mut(&id).expect("just added");
                node.at.0 -= canvas::USUAL_WIDTH;
            }
        }
        self.touch();
        id
    }
}

/// The name of a way on, as people read it.
pub fn name_of_way(way: &str) -> String {
    match way {
        THEN => "Then".into(),
        way => readable(way),
    }
}
