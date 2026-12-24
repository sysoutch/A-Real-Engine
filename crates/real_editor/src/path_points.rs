//! Handles for the points of a path in the scene view: drag one to move it,
//! drag a plus to add one there, and Delete takes the chosen one away.

use egui::{Align2, Color32, Painter, PointerButton, Pos2, Response, Stroke, Ui};
use real_engine::prelude::*;
use real_paths::Pathway;
use real_scene::RawValue;

use crate::camera::Screen;
use crate::document::Id;
use crate::theme::{solid, APRICOT, YELLOW};
use crate::workspace::Workspace;

const COMPONENT: &str = "Pathway";
/// How close the mouse must be, in points.
const REACH: f32 = 12.0;

/// Which point of which path is moved, and which one was chosen last.
#[derive(Debug, Default)]
pub struct PathPoints {
    held: Option<usize>,
    chosen: Option<(Id, usize)>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Spot {
    Point(usize),
    /// A new point would go before this one.
    New(usize),
}

/// The handles of a path, with where they are on screen.
fn spots(live: &World, entity: Entity, screen: &Screen) -> Vec<(Spot, Vec3, Pos2)> {
    let Some(places) = real_paths::places(live, entity) else {
        return Vec::new();
    };
    let count = places.points.len();
    let points = places.points.iter().enumerate();
    let mut all: Vec<(Spot, Vec3)> = points
        .map(|(at, place)| (Spot::Point(at), *place))
        .collect();
    let between = places.between.iter().enumerate();
    all.extend(between.map(|(at, place)| (Spot::New(at + 1), *place)));
    if let (false, [first, second, ..]) = (places.closed, places.points.as_slice()) {
        // Beyond both ends, where the path goes on.
        let on = |end: Vec3, before: Vec3| end + (end - before).normalize_or_zero() * places.beyond;
        let (last, before) = (places.points[count - 1], places.points[count - 2]);
        all.push((Spot::New(0), on(*first, *second)));
        all.push((Spot::New(count), on(last, before)));
    }
    let seen = |(spot, place)| Some((spot, place, screen.project(place)?));
    all.into_iter().filter_map(seen).collect()
}

fn nearest(spots: &[(Spot, Vec3, Pos2)], pointer: Pos2) -> Option<(Spot, Vec3)> {
    let away = |spot: &(Spot, Vec3, Pos2)| {
        // Points come before what lies on top of them.
        let extra = if matches!(spot.0, Spot::New(_)) {
            4.0
        } else {
            0.0
        };
        spot.2.distance(pointer) + extra
    };
    let next = spots.iter().min_by(|a, b| away(a).total_cmp(&away(b)))?;
    (away(next) < REACH).then_some((next.0, next.1))
}

impl Workspace {
    fn chosen_path(&self) -> Option<Id> {
        let &[id] = self.selection.as_slice() else {
            return None;
        };
        let node = self.document.get(id)?;
        (self.play.is_none() && node.components.contains_key(COMPONENT)).then_some(id)
    }

    fn change_path(&mut self, id: Id, change: impl FnOnce(&mut Pathway)) {
        self.document.edit(id, |node| {
            let Some(text) = node.components.get(COMPONENT) else {
                return;
            };
            let Ok(mut path) = text.into_rust::<Pathway>() else {
                return;
            };
            change(&mut path);
            if let Ok(text) = RawValue::from_rust(&path) {
                node.components.insert(COMPONENT.into(), text);
            }
        });
    }

    /// Whether a path is chosen whose points can be moved.
    pub fn has_path_points(&self) -> bool {
        self.chosen_path().is_some()
    }

    /// Takes away the point that was chosen last. A path keeps two of them.
    pub fn delete_path_point(&mut self) -> bool {
        let Some((id, index)) = self.path_points.chosen.take() else {
            return false;
        };
        if self.chosen_path() != Some(id) {
            return false;
        }
        self.change_path(id, |path| {
            if path.points.len() > 2 && index < path.points.len() {
                path.points.remove(index);
            }
        });
        true
    }

    /// Shows the points of the chosen path and lets the mouse move them. Says
    /// whether the mouse belongs to them.
    pub fn edit_path_points(
        &mut self,
        ui: &Ui,
        view: &Response,
        screen: &Screen,
        painter: &Painter,
        busy: bool,
    ) -> bool {
        let Some((id, entity)) = self
            .chosen_path()
            .and_then(|id| Some((id, self.live.entity(id)?)))
        else {
            self.path_points = PathPoints::default();
            return false;
        };
        if self.path_points.chosen.is_some_and(|(of, _)| of != id) {
            self.path_points = PathPoints::default();
        }
        let spots = spots(&self.live.app.world, entity, screen);
        let (pointer, origin) = ui.input(|input| {
            let pointer = &input.pointer;
            (pointer.latest_pos(), pointer.press_origin())
        });
        let over = pointer
            .filter(|_| view.hovered() && !busy && !self.gizmo.is_active())
            .and_then(|at| nearest(&spots, at));

        if view.drag_started_by(PointerButton::Primary) && !busy {
            match origin.and_then(|at| nearest(&spots, at)) {
                Some((Spot::Point(index), _)) => self.path_points.held = Some(index),
                Some((Spot::New(index), place)) => {
                    let inverse = self.document.world_matrix(id).inverse();
                    self.change_path(id, |path| {
                        let index = index.min(path.points.len());
                        path.points.insert(index, inverse.transform_point3(place));
                    });
                    self.path_points.held = Some(index);
                }
                None => {}
            }
        }
        if view.clicked() {
            self.path_points.chosen = match over {
                Some((Spot::Point(index), _)) => Some((id, index)),
                _ => None,
            };
        }
        if let (Some(index), Some(pointer)) = (self.path_points.held, pointer) {
            self.path_points.chosen = Some((id, index));
            // The path lies on the ground, whatever the height of its points.
            let places = real_paths::places(&self.live.app.world, entity);
            let height = places
                .and_then(|places| places.points.get(index))
                .map_or(0.0, |place| place.y);
            let ray = screen.ray(pointer);
            let ground = self.ground_at(&ray).map(|(_, place, _)| place);
            let place = ground.or_else(|| ray.plane(Vec3::Y * height, Vec3::Y));
            if let Some(mut place) = place.filter(|place| place.distance(screen.eye) < 500.0) {
                if self.snap.on != ui.input(|input| input.modifiers.command) {
                    let step = self.snap.distance.max(0.01);
                    place.x = (place.x / step).round() * step;
                    place.z = (place.z / step).round() * step;
                }
                let inverse = self.document.world_matrix(id).inverse();
                self.change_path(id, |path| {
                    if let Some(point) = path.points.get_mut(index) {
                        *point = inverse.transform_point3(place);
                    }
                });
            }
            if !view.dragged_by(PointerButton::Primary) {
                self.path_points.held = None;
            }
            ui.ctx().request_repaint();
        }

        for (spot, _, at) in &spots {
            let is_over = over.is_some_and(|(other, _)| other == *spot);
            match spot {
                Spot::Point(index) => {
                    let is_chosen = self.path_points.chosen == Some((id, *index));
                    let color = if is_chosen || is_over {
                        YELLOW
                    } else {
                        Color32::WHITE
                    };
                    let size = if is_over { 7.5 } else { 6.0 };
                    painter.circle(*at, size, color, Stroke::new(2.5, Color32::from_gray(30)));
                }
                Spot::New(_) => {
                    let color = if is_over { YELLOW } else { APRICOT };
                    let size = if is_over { 10.0 } else { 8.0 };
                    painter.circle_filled(*at, size, Color32::from_black_alpha(170));
                    let icon = crate::icons::PLUS_CIRCLE;
                    painter.text(*at, Align2::CENTER_CENTER, icon, solid(size * 2.0), color);
                }
            }
        }
        over.is_some() || self.path_points.held.is_some()
    }
}
