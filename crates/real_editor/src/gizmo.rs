//! Handles for moving, rotating and scaling with the mouse.

use egui::{Color32, Painter, Pos2, Stroke};
use real_engine::prelude::*;

use crate::camera::Screen;
use crate::document::{Document, Id};

/// Length of the handles, in points.
const LENGTH: f32 = 90.0;
/// How close the mouse must be to a handle, in points.
const REACH: f32 = 8.0;
const COLORS: [Color32; 3] = [
    Color32::from_rgb(235, 80, 80),
    Color32::from_rgb(120, 205, 80),
    Color32::from_rgb(80, 140, 250),
];
const ACTIVE: Color32 = Color32::from_rgb(255, 215, 70);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Select,
    Move,
    Rotate,
    Scale,
    /// Shapes ground with a brush and has no handles.
    Shape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Axis(usize),
    /// The plane across this axis.
    Plane(usize),
    /// Follows the mouse, or scales all axes.
    Center,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Snap {
    pub on: bool,
    pub distance: f32,
    pub degrees: f32,
    pub scale: f32,
}

impl Default for Snap {
    fn default() -> Self {
        Self {
            on: false,
            distance: 0.5,
            degrees: 15.0,
            scale: 0.1,
        }
    }
}

struct Item {
    id: Id,
    local: Transform,
    parent: Mat4,
    world: Mat4,
}

struct Drag {
    part: Part,
    frame: Frame,
    start: Pos2,
    items: Vec<Item>,
}

/// Where the handles are.
#[derive(Clone, Copy)]
struct Frame {
    pivot: Vec3,
    axes: [Vec3; 3],
    length: f32,
}

#[derive(Default)]
pub struct Gizmo {
    drag: Option<Drag>,
}

pub struct Setup<'a> {
    pub tool: Tool,
    /// Handles follow the object's own axes instead of the world's.
    pub local: bool,
    pub two_d: bool,
    pub snap: Snap,
    pub screen: &'a Screen,
    pub selection: &'a [Id],
    /// The handles are for a single point at the place of this matrix, and not
    /// for the selection. See [`Gizmo::movement`].
    pub point: Option<Mat4>,
}

impl Setup<'_> {
    fn frame(&self, document: &Document) -> Option<Frame> {
        let world = match (self.point, self.selection.last()) {
            (Some(point), _) => point,
            (None, Some(&id)) if document.get(id).is_some() => document.world_matrix(id),
            _ => return None,
        };
        let pivot = world.w_axis.truncate();
        let local = self.local || self.tool == Tool::Scale;
        let axis = |column: Vec4, fallback: Vec3| {
            if local {
                column.truncate().normalize_or(fallback)
            } else {
                fallback
            }
        };
        Some(Frame {
            pivot,
            axes: [
                axis(world.x_axis, Vec3::X),
                axis(world.y_axis, Vec3::Y),
                axis(world.z_axis, Vec3::Z),
            ],
            length: LENGTH * self.screen.unit_at(pivot),
        })
    }

    fn parts(&self) -> &'static [Part] {
        use Part::*;
        match (self.tool, self.two_d) {
            (Tool::Select | Tool::Shape, _) => &[],
            (Tool::Move, true) | (Tool::Scale, true) => &[Center, Axis(0), Axis(1)],
            (Tool::Move, false) => &[
                Center,
                Axis(0),
                Axis(1),
                Axis(2),
                Plane(0),
                Plane(1),
                Plane(2),
            ],
            (Tool::Scale, false) => &[Center, Axis(0), Axis(1), Axis(2)],
            (Tool::Rotate, true) => &[Axis(2)],
            (Tool::Rotate, false) => &[Axis(0), Axis(1), Axis(2)],
        }
    }

    /// The handle's outline on screen.
    fn outline(&self, frame: &Frame, part: Part) -> Vec<Pos2> {
        let Frame {
            pivot,
            axes,
            length,
        } = *frame;
        let project = |points: &[Vec3]| {
            points
                .iter()
                .filter_map(|p| self.screen.project(*p))
                .collect()
        };
        match part {
            Part::Axis(axis) if self.tool == Tool::Rotate => {
                let (a, b) = (axes[(axis + 1) % 3], axes[(axis + 2) % 3]);
                let toward_eye = if self.two_d {
                    Vec3::ZERO
                } else {
                    (self.screen.eye - pivot).normalize_or_zero()
                };
                let mut ring: Vec<Option<Vec3>> = (0..=64)
                    .map(|step| {
                        let (sin, cos) = (step as f32 / 64.0 * std::f32::consts::TAU).sin_cos();
                        let offset = a * cos + b * sin;
                        // The far half is hidden, as on a ball.
                        (offset.dot(toward_eye) >= -0.05).then(|| pivot + offset * length)
                    })
                    .collect();
                // Start after a gap, so that the visible part is one piece.
                if let Some(gap) = ring.iter().position(Option::is_none) {
                    ring.pop();
                    ring.rotate_left(gap);
                }
                let ring: Vec<Vec3> = ring.into_iter().flatten().collect();
                project(&ring)
            }
            Part::Axis(axis) => project(&[
                pivot + axes[axis] * length * 0.15,
                pivot + axes[axis] * length,
            ]),
            Part::Plane(axis) => {
                let (a, b) = (axes[(axis + 1) % 3], axes[(axis + 2) % 3]);
                let corner = |x: f32, y: f32| pivot + (a * x + b * y) * length;
                project(&[
                    corner(0.25, 0.25),
                    corner(0.5, 0.25),
                    corner(0.5, 0.5),
                    corner(0.25, 0.5),
                    corner(0.25, 0.25),
                ])
            }
            Part::Center => project(&[pivot]),
        }
    }

    fn part_at(&self, frame: &Frame, pointer: Pos2) -> Option<Part> {
        self.parts().iter().copied().find(|&part| {
            let outline = self.outline(frame, part);
            match part {
                Part::Center => outline.first().is_some_and(|p| p.distance(pointer) < 10.0),
                Part::Plane(_) => inside(&outline, pointer),
                Part::Axis(_) => outline
                    .windows(2)
                    .any(|pair| distance_to(pointer, pair[0], pair[1]) < REACH),
            }
        })
    }
}

impl Gizmo {
    pub fn is_active(&self) -> bool {
        self.drag.is_some()
    }

    pub fn is_over(&self, setup: &Setup, document: &Document, pointer: Pos2) -> bool {
        let frame = setup.frame(document);
        frame.is_some_and(|frame| setup.part_at(&frame, pointer).is_some())
    }

    /// Starts moving a handle. Returns false when there is none at `pointer`.
    pub fn grab(&mut self, setup: &Setup, document: &Document, pointer: Pos2) -> bool {
        let Some(frame) = setup.frame(document) else {
            return false;
        };
        let Some(part) = setup.part_at(&frame, pointer) else {
            return false;
        };
        let items = document.topmost(setup.selection).into_iter();
        self.drag = Some(Drag {
            part,
            frame,
            start: pointer,
            items: items
                .filter_map(|id| {
                    Some(Item {
                        id,
                        local: document.get(id)?.transform()?,
                        parent: document.parent_matrix(id),
                        world: document.world_matrix(id),
                    })
                })
                .collect(),
        });
        true
    }

    pub fn release(&mut self) {
        self.drag = None;
    }

    /// How far a point was pulled since [`Self::grab`].
    pub fn movement(&self, setup: &Setup, pointer: Pos2) -> Option<Vec3> {
        match self.drag.as_ref()?.change(setup, pointer)? {
            Change::Move(movement) => Some(movement).filter(|movement| movement.is_finite()),
            Change::Rotate(_) | Change::Scale(_) => None,
        }
    }

    /// Applies the movement since [`Self::grab`].
    pub fn update(&self, setup: &Setup, document: &mut Document, pointer: Pos2) {
        let Some(drag) = &self.drag else {
            return;
        };
        let Some(change) = drag.change(setup, pointer) else {
            return;
        };
        for item in &drag.items {
            let transform = item.changed(&change, drag.frame.pivot);
            if transform.matrix().is_finite() {
                document.edit(item.id, |node| node.set_transform(&transform));
            }
        }
    }

    pub fn draw(
        &self,
        setup: &Setup,
        document: &Document,
        painter: &Painter,
        pointer: Option<Pos2>,
    ) {
        let Some(frame) = setup.frame(document) else {
            return;
        };
        let active = match &self.drag {
            Some(drag) => Some(drag.part),
            None => pointer.and_then(|pointer| setup.part_at(&frame, pointer)),
        };
        for &part in setup.parts().iter().rev() {
            let base = match part {
                Part::Axis(axis) | Part::Plane(axis) => COLORS[axis],
                Part::Center => Color32::from_gray(230),
            };
            let color = if active == Some(part) { ACTIVE } else { base };
            let outline = setup.outline(&frame, part);
            match part {
                Part::Center => {
                    if let Some(center) = outline.first() {
                        painter.circle_filled(*center, 5.0, color);
                    }
                }
                Part::Plane(_) => {
                    painter.add(egui::Shape::convex_polygon(
                        outline,
                        color.gamma_multiply(0.35),
                        Stroke::new(1.0, color),
                    ));
                }
                Part::Axis(_) if setup.tool == Tool::Rotate => {
                    painter.line(outline, Stroke::new(3.0, color));
                }
                Part::Axis(_) => {
                    let &[from, to] = outline.as_slice() else {
                        continue;
                    };
                    painter.line_segment([from, to], Stroke::new(3.0, color));
                    if setup.tool == Tool::Scale {
                        let tip = egui::Rect::from_center_size(to, egui::Vec2::splat(10.0));
                        painter.rect_filled(tip, 1.0, color);
                    } else {
                        let along = (to - from).normalized();
                        let side = along.rot90() * 6.0;
                        painter.add(egui::Shape::convex_polygon(
                            vec![to + along * 12.0, to + side, to - side],
                            color,
                            Stroke::NONE,
                        ));
                    }
                }
            }
        }
    }
}

enum Change {
    Move(Vec3),
    Rotate(Quat),
    Scale(Vec3),
}

fn snapped(value: f32, step: f32, on: bool) -> f32 {
    if on && step > 0.0 {
        (value / step).round() * step
    } else {
        value
    }
}

impl Drag {
    fn change(&self, setup: &Setup, pointer: Pos2) -> Option<Change> {
        let Frame {
            pivot,
            axes,
            length,
        } = self.frame;
        let (from, to) = (setup.screen.ray(self.start), setup.screen.ray(pointer));
        let snap = setup.snap;
        Some(match (setup.tool, self.part) {
            (Tool::Select | Tool::Shape, _) => return None,
            (Tool::Move, Part::Axis(axis)) => {
                let axis = axes[axis];
                let distance = to.along(pivot, axis)? - from.along(pivot, axis)?;
                Change::Move(axis * snapped(distance, snap.distance, snap.on))
            }
            (Tool::Move, part) => {
                let normal = match part {
                    Part::Plane(axis) => axes[axis],
                    _ => setup.screen.forward,
                };
                let delta = to.plane(pivot, normal)? - from.plane(pivot, normal)?;
                let snap = |axis: Vec3| axis * snapped(delta.dot(axis), snap.distance, snap.on);
                Change::Move(axes.map(snap).iter().sum())
            }
            (Tool::Rotate, Part::Axis(axis)) => {
                let normal = axes[axis];
                let angle = if to.direction.dot(normal).abs() < 0.15 {
                    // Seen from the side, the ring is a line.
                    (pointer.x - self.start.x) * 0.01
                } else {
                    let a = from.plane(pivot, normal)? - pivot;
                    let b = to.plane(pivot, normal)? - pivot;
                    a.cross(b).dot(normal).atan2(a.dot(b))
                };
                let angle = snapped(angle, snap.degrees.to_radians(), snap.on);
                Change::Rotate(Quat::from_axis_angle(normal, angle))
            }
            (Tool::Rotate, _) => return None,
            (Tool::Scale, Part::Axis(axis)) => {
                let direction = axes[axis];
                let distance = to.along(pivot, direction)? - from.along(pivot, direction)?;
                let mut factor = Vec3::ONE;
                factor[axis] = snapped(1.0 + distance / length, snap.scale, snap.on);
                Change::Scale(factor)
            }
            (Tool::Scale, _) => {
                let pixels = (pointer.x - self.start.x) - (pointer.y - self.start.y);
                Change::Scale(Vec3::splat(snapped(
                    (pixels * 0.01).exp(),
                    snap.scale,
                    snap.on,
                )))
            }
        })
    }
}

impl Item {
    fn changed(&self, change: &Change, pivot: Vec3) -> Transform {
        let mut transform = self.local;
        let to_parent = self.parent.inverse();
        let place = self.world.w_axis.truncate();
        match change {
            Change::Move(delta) => {
                transform.translation = to_parent.transform_point3(place + *delta);
            }
            Change::Rotate(turn) => {
                let parent = self.parent.to_scale_rotation_translation().1;
                transform.translation = to_parent.transform_point3(pivot + *turn * (place - pivot));
                transform.rotation =
                    (parent.inverse() * *turn * parent * self.local.rotation).normalize();
            }
            Change::Scale(factor) => {
                transform.scale *= *factor;
                // Flat objects cannot be picked or scaled back.
                let tiny = transform.scale.abs().cmplt(Vec3::splat(0.001));
                transform.scale = Vec3::select(tiny, Vec3::splat(0.001), transform.scale);
            }
        }
        transform
    }
}

fn distance_to(point: Pos2, a: Pos2, b: Pos2) -> f32 {
    let line = b - a;
    let along = ((point - a).dot(line) / line.length_sq().max(1e-6)).clamp(0.0, 1.0);
    point.distance(a + line * along)
}

/// Works for convex shapes, whichever way around they are.
fn inside(outline: &[Pos2], point: Pos2) -> bool {
    let side = |pair: &[Pos2]| {
        let (edge, offset) = (pair[1] - pair[0], point - pair[0]);
        edge.x * offset.y - edge.y * offset.x
    };
    let sides: Vec<f32> = outline.windows(2).map(side).collect();
    sides.len() > 2 && (sides.iter().all(|s| *s > 0.0) || sides.iter().all(|s| *s < 0.0))
}
