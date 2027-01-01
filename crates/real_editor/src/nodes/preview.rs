//! The model that a graph builds, seen while its nodes are connected, and what
//! comes out of every node. Both are worked out in the background.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use egui::{vec2, Align2, Color32, Rect, Sense, Stroke, StrokeKind, Ui};
use real_engine::background::{Task, Worker};
use real_engine::prelude::*;
use real_engine::render::{Eye, Line, Renderer};
use real_geometry::{Cache, Graph as Model, Settings, Value};
use real_runtime::MaterialFile;
use real_script::nodes::{Mistake, NodeId};

use super::language::{mistake_of_model, Catalogue};
use super::model::rounded;
use super::{Nodes, GROUND};
use crate::document::{Document, Node};
use crate::icons;
use crate::live::Live;
use crate::theme::*;
use crate::widgets::{self, Tool};
use crate::workspace::Workspace;

/// Which of the workspace's pictures this is.
pub const VIEW: usize = 2;
const SMALLEST: egui::Vec2 = vec2(170.0, 150.0);
const USUAL: egui::Vec2 = vec2(290.0, 250.0);
const GAP: f32 = 10.0;
const HEAD: f32 = 30.0;
const FOOT: f32 = 24.0;
/// The view is narrower than in the scene, so that models look less bent.
const FOV: f32 = 0.6;
const NEAREST: f32 = 0.2;
const FARTHEST: f32 = 6.0;
/// How far a model turns for each point that the mouse moves.
const TURN: f32 = 0.01;
const STEEPEST: f32 = 1.5;
/// How far apart the lines on the ground are at most, in parts of the model.
const GRID_LINES: i32 = 10;

type Materials = BTreeMap<String, Arc<MaterialFile>>;

/// What is drawn, and where the camera stands.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    yaw: f32,
    pitch: f32,
    /// How much farther than needed to see everything.
    far: f32,
}

const USUAL_LOOK: Look = Look {
    yaw: 0.6,
    pitch: -0.42,
    far: 1.0,
};

/// What came out of a graph.
#[derive(Default)]
struct Outcome {
    values: BTreeMap<NodeId, Vec<Value>>,
    /// Those that only show while building.
    mistakes: Vec<Mistake>,
}

struct Job {
    graph: Model,
    /// The finished model goes first.
    cache: Arc<Mutex<Cache>>,
    outcome: Outcome,
}

impl Task for Job {
    fn step(&mut self) -> bool {
        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        let settings = Settings::new();
        let is_result = |id: &NodeId| self.graph.nodes[id].kind == real_geometry::RESULT;
        let mut order: Vec<NodeId> = self.graph.nodes.keys().copied().collect();
        // Everything that leads to the result is known after it.
        order.sort_by_key(|id| (!is_result(id), std::cmp::Reverse(*id)));
        for id in order {
            if self.outcome.values.contains_key(&id) {
                continue;
            }
            match cache.evaluate(&self.graph, &settings, id) {
                Ok(done) => {
                    for id in self.graph.nodes.keys() {
                        if let Some(values) = done.values(*id) {
                            let values = values.to_vec();
                            self.outcome.values.entry(*id).or_insert(values);
                        }
                    }
                }
                Err(found) => {
                    for one in found.into_iter().map(mistake_of_model) {
                        if !self.outcome.mistakes.contains(&one) {
                            self.outcome.mistakes.push(one);
                        }
                    }
                }
            }
        }
        true
    }
}

pub struct Preview {
    pub is_hidden: bool,
    /// What comes out of all nodes is shown, and not only of selected ones.
    pub shows_values: bool,
    /// Shows what the selected node makes instead of the finished model.
    follows: bool,
    look: Look,
    size: egui::Vec2,
    /// In the window. Nothing while it is not shown.
    pub rect: Rect,
    /// The lock is for its tasks, which cannot be shared.
    worker: Mutex<Worker<Job>>,
    cache: Arc<Mutex<Cache>>,
    /// What the outcome belongs to, and what is being worked out.
    built: Option<(String, Model)>,
    asked: Option<(String, Model)>,
    outcome: Outcome,
    /// The node that is shown.
    shown: Option<NodeId>,
    world: Option<Live>,
    /// The materials that the world was made with.
    materials: Materials,
    parts: Vec<Entity>,
    /// Meshes that nothing shows any more, to be used again.
    spare: Vec<Handle<Mesh>>,
    lines: Vec<Line>,
    bounds: Option<(Vec3, Vec3)>,
    /// The world does not have the shown model yet.
    is_stale: bool,
    /// The picture is not of what should be seen now.
    is_old: bool,
    pictured: (u32, u32),
}

impl Default for Preview {
    fn default() -> Self {
        Self {
            is_hidden: false,
            shows_values: false,
            follows: false,
            look: USUAL_LOOK,
            size: USUAL,
            rect: Rect::NOTHING,
            worker: Default::default(),
            cache: Default::default(),
            built: None,
            asked: None,
            outcome: Outcome::default(),
            shown: None,
            world: None,
            materials: Materials::new(),
            parts: Vec::new(),
            spare: Vec::new(),
            lines: Vec::new(),
            bounds: None,
            is_stale: true,
            is_old: true,
            pictured: (0, 0),
        }
    }
}

fn counted(count: usize, one: &str) -> String {
    match count {
        1 => format!("1 {one}"),
        count => format!("{count} {one}s"),
    }
}

/// What came out, in a few letters.
fn in_words(value: &Value) -> String {
    match value {
        Value::Number(value) => rounded(*value),
        Value::Text(text) => text.clone(),
        Value::Flag(true) => "yes".into(),
        Value::Flag(false) => "no".into(),
        Value::Place(at) => {
            let parts = at.to_array().map(|part| rounded(part.into()));
            parts.join(", ")
        }
        Value::Shape(shape) => counted(shape.triangle_count(), "triangle"),
        Value::Curve(curve) => counted(curve.points.len(), "place"),
        Value::Points(points) => counted(points.len(), "point"),
        Value::Field(_) => "differs".into(),
    }
}

/// The corners of what is seen of a value.
fn bounds_of(value: &Value) -> Option<(Vec3, Vec3)> {
    let around = |places: &mut dyn Iterator<Item = Vec3>| {
        places
            .map(|at| (at, at))
            .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    };
    match value {
        Value::Shape(shape) if shape.triangle_count() > 0 => Some(shape.bounds()),
        Value::Curve(curve) => around(&mut curve.points.iter().copied()),
        Value::Points(points) => around(&mut points.iter().map(|point| point.at)),
        _ => None,
    }
}

fn line(from: Vec3, to: Vec3, color: Color32, strength: f32) -> Line {
    let [red, green, blue, _] = color.to_array().map(|part| part as f32 / 255.0);
    Line {
        from,
        to,
        color: srgb(red, green, blue).truncate().extend(strength),
    }
}

/// Squares on the ground below a model, in steps of 1, 2 or 5 and so on.
fn ground((low, high): (Vec3, Vec3)) -> Vec<Line> {
    let (middle, size) = ((low + high) * 0.5, high - low);
    let reach = (size.x.max(size.z) * 0.9).max(0.05);
    let rough = reach * 2.0 / GRID_LINES as f32;
    let ten = 10f32.powf(rough.log10().floor());
    let steps = [1.0, 2.0, 5.0, 10.0].map(|step| step * ten);
    let step = steps.into_iter().find(|step| *step >= rough).unwrap_or(ten);
    let count = (reach / step).ceil() as i32;
    let at = (middle / step).round() * step;
    let far = count as f32 * step;
    (-count..=count)
        .flat_map(|number| {
            let along = number as f32 * step;
            let strength = 0.35;
            [
                line(
                    Vec3::new(at.x + along, 0.0, at.z - far),
                    Vec3::new(at.x + along, 0.0, at.z + far),
                    LINE,
                    strength,
                ),
                line(
                    Vec3::new(at.x - far, 0.0, at.z + along),
                    Vec3::new(at.x + far, 0.0, at.z + along),
                    LINE,
                    strength,
                ),
            ]
        })
        .collect()
}

impl Preview {
    /// What a node gave, if that is known for this very graph.
    pub fn words_of(&self, id: NodeId) -> impl Iterator<Item = String> + '_ {
        let values = self.outcome.values.get(&id);
        values.into_iter().flatten().map(in_words)
    }

    /// Everything in the world was made from files that have changed since.
    pub fn renew(&mut self) {
        self.world = None;
        self.parts.clear();
        self.spare.clear();
        self.is_stale = true;
    }

    /// Asks for what is not known yet, and takes what is done. Gives whether
    /// something is still being worked out.
    fn follow(&mut self, file: &str, graph: &Model) -> bool {
        let worker = self.worker.get_mut();
        let worker = worker.unwrap_or_else(PoisonError::into_inner);
        for done in worker.collect(0.0) {
            self.built = self.asked.take();
            self.is_stale = true;
            self.outcome = match done.broken {
                true => Outcome::default(),
                false => done.task.outcome,
            };
        }
        let is = |known: &Option<(String, Model)>| {
            let known = known.as_ref();
            known.is_some_and(|(name, one)| name == file && one == graph)
        };
        if self.built.as_ref().is_some_and(|(name, _)| name != file) {
            // Nothing of another file is shown.
            self.built = None;
            self.outcome = Outcome::default();
            self.look = USUAL_LOOK;
            self.is_stale = true;
        }
        // One at a time: until it is done, the graph may have changed again.
        if !is(&self.built) && self.asked.is_none() {
            worker.add(Job {
                graph: graph.clone(),
                cache: self.cache.clone(),
                outcome: Outcome::default(),
            });
            self.asked = Some((file.into(), graph.clone()));
        }
        self.asked.is_some()
    }

    /// The value that is shown of a node: the first that can be seen.
    fn seen(&self, id: NodeId) -> Option<&Value> {
        let values = self.outcome.values.get(&id)?;
        let can_be_seen =
            |value: &&Value| matches!(value, Value::Shape(_) | Value::Curve(_) | Value::Points(_));
        values.iter().find(can_be_seen)
    }

    /// Puts what is shown into the world of the picture.
    fn show(&mut self) {
        let value = self.shown.and_then(|id| self.seen(id)).cloned();
        self.is_stale = false;
        self.is_old = true;
        self.bounds = value.as_ref().and_then(bounds_of);
        self.lines = self.bounds.map(ground).unwrap_or_default();
        let Some(world) = self.world.as_mut().map(|live| &mut live.app.world) else {
            return;
        };
        for part in self.parts.drain(..) {
            if let Some(shown) = world.get::<MeshRenderer>(part).map(|one| one.mesh) {
                self.spare.push(shown);
            }
            world.try_despawn(part).ok();
        }
        match value {
            Some(Value::Shape(shape)) => {
                for part in shape.parts() {
                    let mut meshes = world.resource_mut::<Assets<Mesh>>();
                    let mesh = match self.spare.pop() {
                        Some(old) => {
                            meshes.set(old, part.mesh);
                            old
                        }
                        None => meshes.add(part.mesh),
                    };
                    let materials = world.resource::<Assets<Material>>();
                    let found = materials.find(&part.material);
                    let Some(material) = found.or_else(|| materials.find("default")) else {
                        continue;
                    };
                    let shown = MeshRenderer { mesh, material };
                    self.parts
                        .push(world.spawn((Transform::default(), shown)).id());
                }
            }
            Some(Value::Curve(curve)) => {
                let mut places = curve.points.clone();
                if curve.closed {
                    places.extend(curve.points.first());
                }
                let pieces = places.windows(2);
                self.lines
                    .extend(pieces.map(|two| line(two[0], two[1], LIME, 1.0)));
            }
            Some(Value::Points(points)) => {
                let size = self.bounds.map_or(1.0, |(low, high)| (high - low).length());
                let arm = (size * 0.015).max(0.01);
                for point in points.iter() {
                    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
                        let by = point.turn * axis * arm;
                        self.lines
                            .push(line(point.at - by, point.at + by, PURPLE, 1.0));
                    }
                }
            }
            _ => {}
        }
    }

    fn eye(&self) -> (Camera, Mat4) {
        let (low, high) = self.bounds.unwrap_or((Vec3::splat(-0.5), Vec3::splat(0.5)));
        let middle = (low + high) * 0.5;
        let radius = ((high - low).length() * 0.5).max(0.01);
        // It should fit however it is turned to the side.
        let (size, steep) = ((high - low) * 0.5, self.look.pitch.sin_cos());
        let around = Vec2::new(size.x, size.z).length();
        let up = size.y * steep.1.abs() + around * steep.0.abs();
        let (wide, high) = (self.pictured.0.max(1), self.pictured.1.max(1));
        let tangent = (FOV * 0.5).tan();
        let needed = (up / tangent).max(around / tangent * high as f32 / wide as f32);
        let nearest = around * steep.1.abs() + size.y * steep.0.abs();
        let distance = (needed + nearest).max(radius) * self.look.far;
        let rotation = Quat::from_euler(EulerRot::YXZ, self.look.yaw, self.look.pitch, 0.0);
        let [red, green, blue, _] = GROUND.to_array().map(|part| part as f32 / 255.0);
        let camera = Camera {
            projection: Projection::Perspective {
                fov_y: FOV,
                near: (distance - radius * 1.2).max(distance * 0.01),
                far: distance + radius * 8.0,
            },
            clear: Some(srgb(red, green, blue)),
            sky: false,
            ..Camera::perspective()
        };
        let place = middle + rotation * Vec3::Z * distance;
        (camera, Mat4::from_rotation_translation(rotation, place))
    }
}

/// How large a model is, in meters.
fn size_in_words((low, high): (Vec3, Vec3)) -> String {
    let parts = (high - low).to_array().map(|part| match part {
        part if part >= 10.0 => format!("{part:.1}"),
        part => format!("{part:.2}"),
    });
    format!("{} m", parts.join(" × "))
}

impl Nodes {
    /// Works out the open model, and takes over what only shows while building.
    pub(super) fn build(&mut self, workspace: &mut Workspace, context: &egui::Context, file: &str) {
        let Some(page) = self.pages.get_mut(file) else {
            return;
        };
        if page.problem.is_some() {
            return;
        }
        let graph = page.graph.model();
        if self.preview.follow(file, &graph) {
            context.request_repaint();
        }
        let is_known = self
            .preview
            .built
            .as_ref()
            .is_some_and(|(_, built)| *built == graph);
        if is_known && !page.is_stale {
            let has = |page: &super::Page, one: &Mistake| {
                let mut known = page.mistakes.iter();
                known.any(|known| known.node == one.node && known.is_serious)
            };
            for one in &self.preview.outcome.mistakes {
                // Those at node 0 are about the graph, and the picture says them.
                if one.node != 0 && !has(page, one) {
                    page.mistakes.push(one.clone());
                }
            }
        }
        let result = page.result();
        let chosen = page.selection.iter().next().copied();
        let chosen = chosen.filter(|_| page.selection.len() == 1 && self.preview.follows);
        let shown = chosen
            .filter(|id| self.preview.seen(*id).is_some())
            .or(result);
        if shown != self.preview.shown {
            self.preview.shown = shown;
            self.preview.is_stale = true;
        }
        self.preview.rect = Rect::NOTHING;
        if self.preview.is_hidden {
            return;
        }
        let materials = &workspace.document.materials;
        let known = &self.preview.materials;
        let is_same = materials.len() == known.len()
            && materials.iter().zip(known).all(|(now, known)| {
                let is_same_file = Arc::ptr_eq(now.1, known.1) || now.1 == known.1;
                now.0 == known.0 && is_same_file
            });
        if !is_same {
            self.preview.materials = materials.clone();
            self.preview.renew();
        }
        if self.preview.world.is_none() {
            self.preview.world = Some(workspace.world_for_model());
            self.preview.is_stale = true;
        }
        if self.preview.is_stale {
            self.preview.show();
        }
    }

    /// Where the picture of the model goes in the room of the graph.
    pub(super) fn preview_place(&self, room: Rect) -> Option<Rect> {
        let most = vec2(room.width() * 0.45, room.height() * 0.6);
        if self.preview.is_hidden || most.x < SMALLEST.x * 0.8 || most.y < SMALLEST.y * 0.8 {
            return None;
        }
        let size = self.preview.size.min(most);
        let corner = room.right_top() + vec2(-GAP - size.x, GAP);
        Some(Rect::from_min_size(corner, size))
    }

    pub(super) fn preview_ui(
        &mut self,
        ui: &mut Ui,
        workspace: &mut Workspace,
        room: Rect,
        file: &str,
        catalogue: &Catalogue,
    ) {
        let Some(place) = self.preview_place(room) else {
            return;
        };
        let is_empty = self.pages[file].graph.nodes.is_empty();
        if is_empty {
            return;
        }
        self.preview.rect = place;
        let preview = &mut self.preview;
        workspace.spots.push(("model".into(), place));
        let id = ui.scope_id().with("model preview");
        // Nothing below it gets the mouse.
        ui.interact(place, id, Sense::click_and_drag());
        let painter = ui.painter().clone();
        painter.rect_filled(place, RADIUS, CARD);
        let head = place.with_max_y(place.top() + HEAD);
        let foot = place.with_min_y(place.bottom() - FOOT);
        let inner = Rect::from_min_max(head.left_bottom(), foot.right_top());
        let inner = inner.shrink2(vec2(1.0, 0.0));

        let result = self.pages[file].result();
        let title = match preview.shown {
            Some(id) if Some(id) != result => {
                let known = self.pages[file].known.get(&id);
                known.map_or("Node".to_string(), |known| known.title.clone())
            }
            _ => "Result".into(),
        };
        let row = egui::Layout::right_to_left(egui::Align::Center);
        let builder = egui::UiBuilder::new().max_rect(head.shrink2(vec2(5.0, 2.0)));
        ui.scope_builder(builder.layout(row).id_salt("model head"), |ui| {
            ui.spacing_mut().item_spacing.x = 1.0;
            if Tool::new(icons::X, "Hide the model")
                .color(WEAK)
                .slim()
                .show(ui)
                .clicked()
            {
                preview.is_hidden = true;
            }
            let hint = "See everything again (double click)";
            if Tool::new(icons::CORNERS_OUT, hint)
                .color(WEAK)
                .slim()
                .show(ui)
                .clicked()
            {
                preview.look = USUAL_LOOK;
                preview.is_old = true;
            }
            let hint = "Show what the selected node makes instead of the finished model";
            let follows = Tool::new(icons::CURSOR_CLICK, hint).slim();
            let follows = follows.on(preview.follows).show(ui);
            workspace.spots.push(("model follows".into(), follows.rect));
            if follows.clicked() {
                preview.follows = !preview.follows;
            }
            let row = egui::Layout::left_to_right(egui::Align::Center);
            ui.with_layout(row, |ui| {
                ui.add_space(4.0);
                let words = egui::RichText::new(&title).font(medium(BODY));
                ui.add(egui::Label::new(words).truncate().selectable(false));
            });
        });

        // The picture.
        let pixels = ui.pixels_per_point();
        let size = |points: f32| (points * pixels).round().max(1.0) as u32;
        let view = &mut workspace.views[VIEW];
        view.size = (size(inner.width()), size(inner.height()));
        let whole = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        painter.rect_filled(inner, 0.0, GROUND);
        if preview.bounds.is_some() {
            painter.image(view.texture, inner, whole, Color32::WHITE);
        }
        let response = ui.interact(inner, id.with("picture"), Sense::click_and_drag());
        workspace.spots.push(("model picture".into(), inner));
        let before = preview.look;
        if response.dragged() {
            let by = response.drag_delta() * TURN;
            preview.look.yaw -= by.x;
            preview.look.pitch = (preview.look.pitch - by.y).clamp(-STEEPEST, STEEPEST);
        }
        if response.hovered() {
            let turned: f32 = ui.input(|input| {
                let events = input.events.iter().map(|event| match event {
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta,
                        ..
                    } => delta.y / 50.0,
                    egui::Event::MouseWheel { delta, .. } => delta.y,
                    _ => 0.0,
                });
                events.sum()
            });
            let far = preview.look.far * 0.88f32.powf(turned);
            preview.look.far = far.clamp(NEAREST, FARTHEST);
        }
        if response.double_clicked() {
            preview.look = USUAL_LOOK;
        }
        preview.is_old |= preview.look != before;
        response
            .on_hover_cursor(egui::CursorIcon::Grab)
            .on_hover_text_at_pointer("Drag to turn it, and use the wheel to come closer");

        // Why there is nothing to see.
        let is_building = preview.asked.is_some();
        let serious = self.pages[file]
            .mistakes
            .iter()
            .any(|mistake| mistake.is_serious);
        let has_model = preview.bounds.is_some();
        let mut adds_result = false;
        if !has_model && !is_building {
            let (icon, words) = match (result, serious) {
                (None, _) => (icons::CUBE_TRANSPARENT, "The model needs a Result"),
                (_, true) => (icons::WARNING, "A node has a mistake"),
                _ => (icons::CUBE_TRANSPARENT, "Nothing to see yet"),
            };
            let at = inner.center() - vec2(0.0, 22.0);
            let color = if serious && result.is_some() {
                WARN
            } else {
                FAINT
            };
            painter.text(at, Align2::CENTER_CENTER, icon, solid(26.0), color);
            let at = inner.center() + vec2(0.0, 4.0);
            painter.text(at, Align2::CENTER_CENTER, words, font(SMALL), WEAK);
            if result.is_none() {
                let size = vec2(104.0, 26.0);
                let at = Rect::from_center_size(inner.center() + vec2(0.0, 32.0), size);
                let words = widgets::label(icons::PLUS, GOOD, "Add it");
                let button = ui.put(at, egui::Button::new(words));
                workspace.spots.push(("add result".into(), button.rect));
                adds_result = button.clicked();
            }
        }

        // How large it is.
        let value = preview.shown.and_then(|id| preview.seen(id));
        let more = value.map(in_words).unwrap_or_default();
        let more = widgets::line(ui, &more, font(11.5), foot.width() * 0.5);
        let at = foot.right_center() - vec2(20.0 + more.size().x, more.size().y * 0.5);
        let room = at.x - foot.left() - 18.0;
        painter.galley(at, more, WEAK);
        if let Some(bounds) = preview.bounds {
            let words = size_in_words(bounds);
            let words = widgets::line(ui, &words, font(11.5), room);
            let at = foot.left_center() + vec2(10.0, -words.size().y * 0.5);
            painter.galley(at, words, WEAK);
        }

        // Its size can be changed at the corner inside the graph.
        let corner = Rect::from_min_size(place.left_bottom() - vec2(3.0, 13.0), vec2(16.0, 16.0));
        let response = ui.interact(corner, id.with("corner"), Sense::drag());
        workspace.spots.push(("model corner".into(), corner));
        if response.dragged() {
            let by = response.drag_delta();
            let most = vec2(room_of(ui, place).x, f32::MAX);
            let size = preview.size.min(place.size()) + vec2(-by.x, by.y);
            preview.size = size.max(SMALLEST).min(most);
        }
        let color = match response.hovered() || response.dragged() {
            true => ACCENT,
            false => LINE,
        };
        painter.rect_stroke(place, RADIUS, Stroke::new(1.0, LINE), StrokeKind::Inside);
        for part in [5.0, 9.0] {
            let at = place.left_bottom() + vec2(3.0, -3.0);
            let line = [at - vec2(0.0, part), at + vec2(part, 0.0)];
            painter.line_segment(line, Stroke::new(1.2, color));
        }
        response.on_hover_cursor(egui::CursorIcon::ResizeNeSw);
        if adds_result {
            if let Some(page) = self.pages.get_mut(file) {
                page.add_result(catalogue);
            }
        }
    }
}

/// The picture can become this large, whatever the room is.
fn room_of(ui: &Ui, place: Rect) -> egui::Vec2 {
    vec2(place.right() - ui.clip_rect().left() - GAP, f32::MAX)
}

impl Workspace {
    /// An empty world with a sun, and the materials of this project.
    fn world_for_model(&self) -> Live {
        let mut document = Document::default();
        document.materials = self.document.materials.clone();
        let mut sun = Node::default();
        for (name, text) in [
            ("DirectionalLight", "()"),
            ("Transform", "(rotation: (-0.42, 0.34, 0.17, 0.82))"),
        ] {
            if let Ok(text) = real_scene::RawValue::from_ron(text) {
                sun.components.insert(name.into(), text.to_owned());
            }
        }
        document.add(sun);
        let mut world = self.new_thumb_world();
        world.follow(&document);
        world
    }

    /// Whether the picture of the model has to be drawn again.
    pub fn model_is_old(&self, size: (u32, u32)) -> bool {
        self.nodes.preview.is_old || self.nodes.preview.pictured != size
    }

    /// Draws the model of the open graph.
    pub fn render_model(
        &mut self,
        renderer: &mut Renderer,
        target: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        let preview = &mut self.nodes.preview;
        preview.pictured = size;
        let (camera, transform) = preview.eye();
        let Some(live) = preview.world.as_mut() else {
            return;
        };
        live.app.update_transforms();
        let eye = Eye {
            camera,
            transform,
            lines: &preview.lines,
            overlay: &[],
            surroundings: false,
            layers: Layers::FIRST,
        };
        renderer.render_eye(&mut live.app.world, target, size, &eye);
        // Without all its programs it was not drawn completely.
        preview.is_old = renderer.is_waiting();
    }
}

/// What the outputs of nodes show beside them.
pub(super) type Words = HashMap<(NodeId, usize), String>;
