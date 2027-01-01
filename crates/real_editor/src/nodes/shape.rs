//! How large a node is and where its sockets are, at the usual size.

use egui::{pos2, vec2, Context, Pos2, Vec2};
use real_script::nodes::{Input, Node, THEN};

use super::language::{Definition, Kind, Socket, Usual};
use crate::theme::*;

pub const HEADER: f32 = 28.0;
pub const ROW: f32 = 27.0;
const EDGE: f32 = 7.0;
/// From the edge of a node to the middle of its sockets.
pub const PIN: f32 = 13.0;
/// From the edge to the names of sockets.
pub const NAME: f32 = 25.0;
pub const LETTERS: f32 = 12.5;
/// This many settings that nobody uses are hidden.
const FOLD_FROM: usize = 3;

/// Measures text in the fonts of the graph.
pub struct Measure<'a>(Option<&'a Context>);

impl<'a> Measure<'a> {
    pub fn new(context: &'a Context) -> Self {
        Self(Some(context))
    }

    /// Close enough where nothing is drawn yet.
    pub fn about() -> Self {
        Self(None)
    }

    fn width(&self, text: &str, font: egui::FontId) -> f32 {
        let Some(context) = self.0 else {
            return text.chars().count() as f32 * font.size * 0.54;
        };
        let color = egui::Color32::WHITE;
        let galley = |fonts: &mut egui::epaint::text::FontsView<'_>| {
            fonts.layout_no_wrap(text.into(), font, color).size().x
        };
        context.fonts_mut(galley)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Shape {
    pub size: Vec2,
    /// Only a title with its value beside it.
    pub is_slim: bool,
    /// By the order of the definition. `None` for those that are hidden. The
    /// place is that of the socket, from the node's corner.
    pub inputs: Vec<Option<Pos2>>,
    pub outputs: Vec<Pos2>,
    pub flows: Vec<Pos2>,
    /// Where white wires lead in.
    pub enter: Option<Pos2>,
    /// How wide the names of the inputs are, so that the fields line up.
    pub names: f32,
    /// The line that shows the hidden sockets, and how many there are.
    pub more: Option<(f32, usize)>,
    /// They could be hidden again.
    pub can_fold: bool,
}

/// How wide the field for a value is.
pub fn field_width(socket: &Socket) -> f32 {
    match socket.kind {
        Kind::Number => 62.0,
        Kind::Text => 120.0,
        Kind::Flag => 20.0,
        Kind::Place => 156.0,
        Kind::Any => 104.0,
        Kind::Object => 96.0,
        Kind::List | Kind::Table | Kind::Event => 0.0,
        Kind::Shape | Kind::Curve | Kind::Points => 0.0,
    }
}

fn is_used(node: &Node, socket: &Socket) -> bool {
    node.inputs.contains_key(&socket.name)
}

/// Whether a socket is for something that most never need.
fn is_extra(definition: &Definition, socket: &Socket) -> bool {
    let is_extra = |socket: &Socket| socket.usual == Usual::Nothing;
    let count = definition.inputs.iter().filter(|one| is_extra(one)).count();
    // Those that take several values of the same rank show all of them.
    let is_even = matches!(
        &*definition.kind,
        "list" | "send" | "change place" | "pick" | "join shapes" | "place copies"
    );
    is_extra(socket) && count >= FOLD_FROM && !is_even
}

impl Shape {
    pub fn of(
        node: &Node,
        definition: Option<&Definition>,
        is_unfolded: bool,
        measure: &Measure,
    ) -> Self {
        let Some(definition) = definition else {
            // A node that the engine does not have, or no longer.
            let title = measure.width(&node.kind, medium(LETTERS + 0.5));
            return Self {
                size: vec2((title + 60.0).max(150.0), HEADER + ROW),
                ..Self::default()
            };
        };
        let mut shape = Self::default();
        let title = measure.width(&definition.title, medium(LETTERS + 0.5)) * 1.03 + 32.0;
        let slim =
            definition.is_value() && definition.inputs.is_empty() && definition.outputs.len() == 1;
        if slim {
            let width = up(title + PIN + 16.0);
            shape.is_slim = true;
            shape.size = vec2(width, HEADER + 2.0);
            shape.outputs.push(pos2(width - PIN, shape.size.y * 0.5));
            return shape;
        }
        let name = |socket: &Socket| measure.width(&socket.label, font(LETTERS)) * 1.03;
        let mut fields: f32 = 0.0;
        let mut hidden = 0;
        for socket in &definition.inputs {
            if is_extra(definition, socket) {
                shape.can_fold |= !is_used(node, socket);
                if !is_unfolded && !is_used(node, socket) {
                    hidden += 1;
                    shape.inputs.push(None);
                    continue;
                }
            }
            shape.inputs.push(Some(Pos2::ZERO));
            shape.names = shape.names.max(name(socket));
            fields = fields.max(field_width(socket));
        }
        let is_plain = definition.flows.len() == 1 && definition.flows[0] == THEN;
        let ways = if is_plain { 0 } else { definition.flows.len() };
        let words = definition.flows.iter().take(ways);
        let right =
            words.map(|way| measure.width(&real_script::nodes::readable(way), font(LETTERS)));
        let right = right.chain(definition.outputs.iter().map(name));
        let right = right.fold(0.0, f32::max);
        let left = match shape.names > 0.0 || fields > 0.0 {
            true => NAME + shape.names + if fields > 0.0 { 8.0 + fields } else { 0.0 },
            false => 0.0,
        };
        let right = if right > 0.0 {
            right + NAME + 14.0
        } else {
            10.0
        };
        let width = up((title + 34.0).max(left + right).max(120.0));

        let row = |index: usize| HEADER + EDGE + ROW * (index as f32 + 0.5);
        let mut index = 0;
        for place in shape.inputs.iter_mut().flatten() {
            *place = pos2(PIN, row(index));
            index += 1;
        }
        if hidden > 0 || shape.can_fold {
            shape.more = Some((row(index), hidden));
            index += 1;
        }
        let mut other = 0;
        for _ in 0..ways {
            shape.flows.push(pos2(width - PIN, row(other)));
            other += 1;
        }
        for _ in &definition.outputs {
            shape.outputs.push(pos2(width - PIN, row(other)));
            other += 1;
        }
        if is_plain {
            shape.flows.push(pos2(width - PIN, HEADER * 0.5));
        }
        if definition.acts {
            shape.enter = Some(pos2(PIN, HEADER * 0.5));
        }
        let rows = index.max(other) as f32;
        let height = match rows {
            0.0 => HEADER,
            rows => HEADER + EDGE * 2.0 + ROW * rows,
        };
        shape.size = vec2(width, height);
        shape
    }
}

fn up(width: f32) -> f32 {
    (width / 10.0).ceil() * 10.0
}

/// Whether a wire leads into a socket.
pub fn is_connected(node: &Node, socket: &Socket) -> bool {
    matches!(node.inputs.get(&socket.name), Some(Input::From(..)))
}
