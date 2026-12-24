//! Shaping ground made of volume with a round brush in the scene view.

use std::sync::Arc;

use egui::{pos2, vec2, Color32, Key, Rect, Response, RichText, Stroke, Ui};
use real_engine::prelude::*;
use real_runtime::TERRAIN_END;
use real_scene::{RawValue, Value};
use real_terrain::{sights, Brush, Layer, Start, StartShape, TerrainPart, Tool as Way, Volume};

use crate::camera::{Ray, Screen};
use crate::document::{Id, Node};
use crate::gizmo::Tool;
use crate::icons;
use crate::theme::*;
use crate::widgets::{self, Tool as Button};
use crate::workspace::Workspace;

/// Brushes are between these, in meters.
pub const SIZES: (f32, f32) = (0.5, 12.0);
/// From this width of the view on, the panel says what its sliders are.
const ROOMY: f32 = 520.0;

pub struct GroundBrush {
    pub way: Way,
    pub radius: f32,
    /// From 0 to 1.
    pub strength: f32,
    pub layer: Layer,
    /// Where it was last while the button is held, and the height that
    /// [`Way::Flatten`] goes to.
    stroke: Option<(Vec3, f32)>,
}

impl Default for GroundBrush {
    fn default() -> Self {
        Self {
            way: Way::Add,
            radius: 3.0,
            strength: 0.5,
            layer: Layer::Auto,
            stroke: None,
        }
    }
}

/// The names of the Create menu.
pub fn shape_of(template: &str) -> Option<StartShape> {
    let names = [
        ("Flat ground", StartShape::Flat),
        ("Hills", StartShape::Hills),
        ("Cliffs and river", StartShape::Cliffs),
        ("Rock arch and tunnels", StartShape::Arch),
    ];
    let found = names
        .into_iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(template));
    found.map(|(_, shape)| shape)
}

/// How the brush works, in a few words.
fn words(way: Way) -> (&'static str, &'static str, Color32) {
    match way {
        Way::Add => (
            icons::MOUNTAINS,
            "Add: let ground grow out of the surface (1)",
            GREEN,
        ),
        Way::Dig => (
            icons::SHOVEL,
            "Dig: hold it on a wall to make a tunnel (2)",
            APRICOT,
        ),
        Way::Smooth => (
            icons::WAVE_SINE,
            "Smooth: take bumps and edges away (3)",
            CYAN,
        ),
        Way::Flatten => (
            icons::EQUALS,
            "Flatten: bring everything to the height where you start (4)",
            YELLOW,
        ),
        Way::Paint => (
            icons::PAINT_BRUSH,
            "Paint: choose grass, sand, rock or earth by hand (5)",
            PINK,
        ),
    }
}

fn layer_words(layer: Layer) -> (&'static str, Color32) {
    match layer {
        Layer::Auto => ("By itself: rock on walls, grass on flat parts", GRAY),
        Layer::Grass => ("Grass", Color32::from_rgb(112, 160, 62)),
        Layer::Sand => ("Sand", Color32::from_rgb(222, 194, 140)),
        Layer::Rock => ("Rock", Color32::from_rgb(158, 137, 112)),
        Layer::Earth => ("Earth", Color32::from_rgb(120, 86, 58)),
        Layer::Bare => (
            "Bare: as if it was dug free, nothing grows",
            Color32::from_rgb(176, 152, 120),
        ),
    }
}

/// What the document says about an object with ground: the name of the ground.
pub fn ground_of(workspace: &Workspace, id: Id) -> Option<String> {
    let node = workspace.document.get(id)?;
    let text = node.components.get("Terrain")?;
    let (value, _) = workspace.registry().open("Terrain", text).ok()?;
    let Value::Struct(_, fields) = value else {
        return None;
    };
    fields.into_iter().find_map(|(name, value)| match value {
        Value::Text(text) if name == "ground" => Some(text),
        _ => None,
    })
}

impl Workspace {
    /// All objects with ground made of volume, and its name.
    pub fn grounds(&self) -> Vec<(Id, String)> {
        let ids = self.document.ids().iter().copied();
        ids.filter_map(|id| Some((id, ground_of(self, id)?)))
            .collect()
    }

    /// Ground by its name: one of the project, or one of the engine.
    pub fn volume(&self, name: &str) -> Option<Arc<Volume>> {
        if let Some(own) = self.document.grounds.get(name) {
            return Some(own.clone());
        }
        let known = self.live.app.world.resource::<Assets<Volume>>();
        known.get(known.find(name)?).cloned().map(Arc::new)
    }

    /// Adds an object with new ground, and water and lamps where the shape has
    /// some.
    pub fn make_ground(&mut self, start: &Start, parent: Option<Id>, name: &str) -> Id {
        let file = self.free_name(
            "terrain",
            &crate::workspace::safe_name(name, "ground"),
            TERRAIN_END,
        );
        let volume = real_terrain::make(start);
        self.document.grounds.insert(file.clone(), Arc::new(volume));
        let material = match start.shape.has_river() {
            true => "terrain with beach",
            false => "terrain",
        };
        let registry = self.registry();
        let part = |name: &str, component: &str, text: String, place: Transform| {
            let mut node = Node {
                name: name.into(),
                ..Default::default()
            };
            let text = RawValue::from_ron(&text).map_err(|error| error.to_string());
            let text = text.and_then(|text| registry.open(component, text));
            match text.and_then(|(value, _)| registry.close(component, &value)) {
                Ok(text) => {
                    node.components.insert(component.into(), text);
                }
                Err(error) => log::error!("`{component}`: {error}"),
            }
            node.set_transform(&place);
            node
        };
        let text = format!("(ground: {file:?}, material: {material:?})");
        let mut ground = part(name, "Terrain", text, Transform::default());
        ground.parent = parent;
        let id = self.document.add(ground);
        let wide = start.size.x.max(start.size.z) as f32 * real_terrain::SIDE as f32 * start.cell;
        if start.shape.has_river() {
            // As wide as the ground, whose rim is a cell further inside.
            let scale = Vec3::new(wide / 20.0 * 0.98, 1.0, wide / 20.0 * 0.98);
            let text = r#"(mesh: "water plane", material: "water")"#.to_string();
            let place = Transform::default().with_scale(scale);
            let mut water = part("River", "MeshRenderer", text, place);
            water.parent = Some(id);
            self.document.add(water);
        }
        if start.shape == StartShape::Arch {
            for lamp in sights(start).lamps {
                let text = "(color: (1.0, 0.62, 0.28), intensity: 12.0, range: 14.0)".to_string();
                let place = Transform::from_translation(lamp);
                let mut lamp = part("Lamp", "PointLight", text, place);
                lamp.parent = Some(id);
                self.document.add(lamp);
            }
        }
        self.select(id, false);
        if parent.is_none() {
            let (height, radius) = match start.shape {
                StartShape::Flat => (0.0, 8.0),
                StartShape::Hills => (3.0, wide * 0.2),
                _ => (4.0, wide * 0.13),
            };
            if start.shape.has_river() {
                // Across the river, towards its rocks.
                self.camera.turn_to(-1.18, -0.2);
            }
            self.camera.look_at(Vec3::Y * height, radius);
            let other = self.ground_in_the_way(id);
            if let Some(other) = other {
                self.say(format!(
                    "{other} is in the same place. Take it away if it shows through"
                ));
            }
        }
        id
    }

    /// A large flat object from before, such as the lawn of a new project.
    fn ground_in_the_way(&self, new: Id) -> Option<String> {
        let ids = self.document.ids().iter().copied();
        let mut others = ids.filter_map(|id| {
            let node = self.document.get(id)?;
            let text = node.components.get("MeshRenderer")?.to_string();
            let scale = node.transform().map_or(Vec3::ONE, |place| place.scale);
            let wide = scale.x.min(scale.z);
            let is_wide = wide >= 10.0 || (wide >= 1.0 && text.contains("plane"));
            (is_wide && node.parent != Some(new)).then(|| node.name.clone())
        });
        others.next()
    }

    /// The name of ground that this object alone may change. What comes with
    /// the engine is copied into the project first.
    pub fn own_ground(&mut self, id: Id) -> Option<String> {
        let name = ground_of(self, id)?;
        if self.document.grounds.contains_key(&name) {
            return Some(name);
        }
        let volume = self.volume(&name)?;
        let label = self.document.get(id)?.name.clone();
        let own = self.free_name(
            "terrain",
            &crate::workspace::safe_name(&label, "ground"),
            TERRAIN_END,
        );
        self.document.grounds.insert(own.clone(), volume);
        self.set_name(id, "Terrain", "ground", &own);
        Some(own)
    }

    /// The first ground along a ray in the world: the object, where the ray
    /// hits it, and how far away that is.
    pub fn ground_at(&self, ray: &Ray) -> Option<(Id, Vec3, f32)> {
        let hits = self.grounds().into_iter().filter_map(|(id, name)| {
            let volume = self.volume(&name)?;
            let matrix = self.document.world_matrix(id);
            let inverse = matrix.inverse();
            let (from, way) = (
                inverse.transform_point3(ray.origin),
                inverse.transform_vector3(ray.direction),
            );
            let far = volume.ray(from, way.normalize_or_zero(), 2000.0)?;
            let place = matrix.transform_point3(from + way.normalize_or_zero() * far);
            Some((id, place, place.distance(ray.origin)))
        });
        hits.min_by(|a, b| a.2.total_cmp(&b.2))
    }

    /// Uses the brush in the scene view. Says whether the mouse belongs to it.
    pub fn brush_ground(&mut self, ui: &Ui, view: &Response, screen: &Screen, busy: bool) -> bool {
        if self.tool != Tool::Shape {
            self.brush.stroke = None;
            return false;
        }
        let (pointer, held, shift, control, delta) = ui.input(|input| {
            (
                input.pointer.latest_pos(),
                input.pointer.primary_down(),
                input.modifiers.shift,
                input.modifiers.command,
                input.stable_dt.clamp(0.001, 0.05),
            )
        });
        let held = held && !busy && view.is_pointer_button_down_on();
        let over = view.hovered() || held;
        let hit = pointer
            .filter(|_| over && !busy)
            .and_then(|at| self.ground_at(&screen.ray(at)));
        let way = match (self.brush.way, shift, control) {
            (_, true, _) => Way::Smooth,
            (Way::Add, _, true) => Way::Dig,
            (Way::Dig, _, true) => Way::Add,
            (way, ..) => way,
        };
        if !held {
            self.brush.stroke = None;
        }
        let Some((id, place, _)) = hit else {
            return true;
        };
        if held {
            let (last, level) = self.brush.stroke.unwrap_or((place, place.y));
            self.stroke_ground(id, way, (last, place), level, delta);
            self.brush.stroke = Some((place, level));
            ui.ctx().request_repaint();
        }
        self.draw_brush(ui, screen, id, way, place);
        true
    }

    /// One moment of the brush, from where it was to where it is. Fast strokes
    /// leave no gaps.
    pub fn stroke_ground(
        &mut self,
        id: Id,
        way: Way,
        (from, to): (Vec3, Vec3),
        level: f32,
        seconds: f32,
    ) {
        let Some(name) = self.own_ground(id) else {
            return;
        };
        let inverse = self.document.world_matrix(id).inverse();
        let radius = self.brush.radius;
        let steps = (from.distance(to) / (radius * 0.35))
            .ceil()
            .clamp(1.0, 24.0) as u32;
        let Some(volume) = self.document.grounds.get_mut(&name) else {
            return;
        };
        let volume = Arc::make_mut(volume);
        for step in 1..=steps {
            let place = from.lerp(to, step as f32 / steps as f32);
            // Many steps at once are each as long as a moment, or fast strokes
            // would hardly show.
            let seconds = seconds / (steps as f32).sqrt();
            let brush = Brush {
                tool: way,
                at: inverse.transform_point3(place),
                radius,
                strength: self.brush.strength,
                layer: self.brush.layer,
                level: inverse.transform_point3(place.with_y(level)).y,
            };
            volume.brush(&brush, seconds);
        }
    }

    /// Shows on the ground how far the brush reaches.
    fn draw_brush(&self, ui: &Ui, screen: &Screen, id: Id, way: Way, place: Vec3) {
        let world = &self.live.app.world;
        let owner = self.live.entity(id);
        let children = owner.and_then(|owner| world.get::<Children>(owner));
        let parts = children.into_iter().flatten().copied();
        let radius = self.brush.radius;
        let mut lines = Vec::new();
        for part in parts {
            let (Some(part), Some(matrix)) = (
                world.get::<TerrainPart>(part),
                world.get::<GlobalTransform>(part).map(|place| place.0),
            ) else {
                continue;
            };
            let inverse = matrix.inverse();
            let ring = part.shape.ring(
                inverse.transform_point3(place),
                radius,
                inverse.transform_point3(screen.eye),
            );
            let points = ring
                .into_iter()
                .map(|line| line.map(|at| screen.project(matrix.transform_point3(at))));
            lines.extend(points.filter_map(|[from, to]| Some([from?, to?])));
        }
        let color = words(way).2;
        let painter = ui.painter_at(screen.rect);
        for (wide, color) in [(4.0, Color32::from_black_alpha(150)), (2.0, color)] {
            for line in &lines {
                painter.line_segment(*line, Stroke::new(wide, color));
            }
        }
        if let Some(at) = screen.project(place) {
            let edge = Stroke::new(1.0, Color32::from_black_alpha(160));
            painter.circle(at, 3.0, color, edge);
        }
    }

    /// Keys that only work while ground is shaped.
    pub fn brush_keys(&mut self, key: impl Fn(Key) -> bool) {
        if self.tool != Tool::Shape {
            return;
        }
        let brush = &mut self.brush;
        let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
        for (number, way) in keys.into_iter().zip(Way::ALL) {
            if key(number) {
                brush.way = way;
            }
        }
        for (step, factor) in [(Key::OpenBracket, 1.0 / 1.2), (Key::CloseBracket, 1.2)] {
            if key(step) {
                brush.radius = (brush.radius * factor).clamp(SIZES.0, SIZES.1);
            }
        }
    }

    /// The panel below the toolbar while ground is shaped.
    pub fn brush_panel(&mut self, ui: &mut Ui, view: Rect, below: f32) {
        if self.camera.two_d && self.tool == Tool::Shape {
            // Flat games have no ground to dig in.
            self.tool = Tool::Move;
        }
        if self.tool != Tool::Shape || self.play.is_some() {
            return;
        }
        let place = Rect::from_min_max(pos2(view.left() + 8.0, below + 6.0), view.max);
        let inside = egui::UiBuilder::new()
            .max_rect(place)
            .layout(egui::Layout::top_down(egui::Align::Min));
        ui.scope_builder(inside, |ui| {
            ui.set_clip_rect(view);
            widgets::floating(ui, "brush", |ui| {
                ui.vertical(|ui| match self.grounds().is_empty() {
                    true => self.no_ground(ui),
                    false => self.brush_settings(ui, view.width() >= ROOMY),
                });
            });
        });
    }

    fn no_ground(&mut self, ui: &mut Ui) {
        egui::Frame::new().inner_margin(8.0).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.label(RichText::new("There is no ground to shape yet").font(medium(BODY)));
            let button = Button::new(icons::PLUS, "Ground that you and your players can dig in");
            let button = button.text("Create ground").color(GOOD).raised();
            let made = button.menu(ui, |ui| {
                let templates = crate::objects::TEMPLATES.iter();
                for template in templates.filter(|t| t.group == crate::objects::GROUND) {
                    let (icon, color) = icons::of_template(template.name);
                    if widgets::entry(ui, icon, color, template.name) {
                        self.run(crate::workspace::Action::Create(template.name, None));
                    }
                }
            });
            self.spots.push(("create ground".into(), made.rect));
        });
    }

    fn brush_settings(&mut self, ui: &mut Ui, roomy: bool) {
        ui.spacing_mut().item_spacing = vec2(2.0, 4.0);
        ui.horizontal(|ui| {
            for way in Way::ALL {
                let (icon, hint, color) = words(way);
                let button = Button::new(icon, hint).color(color);
                let button = button.on(self.brush.way == way).show(ui);
                self.spots
                    .push((format!("brush {}", way.name()), button.rect));
                if button.clicked() {
                    self.brush.way = way;
                }
            }
        });
        let wide = if roomy { 104.0 } else { 84.0 };
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(6, 2))
            .show(ui, |ui| {
                ui.spacing_mut().slider_width = wide;
                egui::Grid::new("brush")
                    .num_columns(2)
                    .spacing(vec2(8.0, 4.0))
                    .show(ui, |ui| {
                        let row = |ui: &mut Ui, name: &str, hint: &str, slider: egui::Slider| {
                            ui.label(RichText::new(name).size(SMALL).color(WEAK))
                                .on_hover_text(hint);
                            ui.add(slider).on_hover_text(hint);
                            ui.end_row();
                        };
                        let brush = &mut self.brush;
                        let sizes = SIZES.0..=SIZES.1;
                        let size = egui::Slider::new(&mut brush.radius, sizes);
                        let size = size.logarithmic(true).suffix(" m").max_decimals(1);
                        row(
                            ui,
                            "Size",
                            "How far the brush reaches from its middle ([ and ])",
                            size,
                        );
                        if brush.way != Way::Paint {
                            let mut percent = brush.strength * 100.0;
                            let strength = egui::Slider::new(&mut percent, 5.0..=100.0);
                            let strength = strength.suffix(" %").max_decimals(0);
                            row(ui, "Strength", "How fast it works", strength);
                            brush.strength = percent / 100.0;
                        }
                    });
            });
        if matches!(self.brush.way, Way::Add | Way::Paint) {
            self.layer_choice(ui);
        }
        let hint = match self.brush.way {
            Way::Add => "Ctrl digs, Shift smooths",
            Way::Dig => "Ctrl adds, Shift smooths",
            _ => "Shift smooths",
        };
        if roomy && self.brush.way != Way::Smooth {
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(6, 2))
                .show(ui, |ui| {
                    ui.label(RichText::new(hint).size(12.0).color(FAINT))
                });
        }
    }

    /// Colored squares for what the ground is made of.
    fn layer_choice(&mut self, ui: &mut Ui) {
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(6, 2))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    for layer in Layer::ALL {
                        let (hint, color) = layer_words(layer);
                        let size = vec2(24.0, 24.0);
                        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
                        let chosen = self.brush.layer == layer;
                        let painter = ui.painter();
                        painter.rect_filled(rect.shrink(2.0), CORNER, color);
                        if layer == Layer::Auto {
                            painter.text(
                                rect.center(),
                                egui::Align2::CENTER_CENTER,
                                icons::MAGIC_WAND,
                                solid(14.0),
                                INPUT,
                            );
                        }
                        let line = match (chosen, response.hovered() || response.has_focus()) {
                            (true, _) => Stroke::new(2.0, Color32::WHITE),
                            (_, true) => Stroke::new(1.0, WEAK),
                            _ => Stroke::NONE,
                        };
                        painter.rect_stroke(rect, CORNER + 1.0, line, egui::StrokeKind::Inside);
                        self.spots.push((format!("kind {}", layer.name()), rect));
                        let response = response
                            .on_hover_text(hint)
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        if response.clicked() {
                            self.brush.layer = layer;
                        }
                    }
                });
            });
    }

    /// What the inspector offers below the fields of a Terrain.
    pub fn ground_links(&mut self, ui: &mut Ui, id: Id) {
        ui.horizontal_wrapped(|ui| {
            let shaping = self.tool == Tool::Shape;
            let button = Button::new(icons::SHOVEL, "Add, dig, smooth, flatten and paint (T)");
            let button = button.text("Shape").color(APRICOT).raised().on(shaping);
            let button = button.show(ui);
            self.spots.push(("shape ground".into(), button.rect));
            if button.clicked() {
                self.tool = if shaping { Tool::Move } else { Tool::Shape };
                self.show = Some(crate::workspace::Tab::Scene);
            }
            self.material_link(ui, id, "Terrain");
        });
    }
}
