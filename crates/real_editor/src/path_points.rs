//! Handles for the points of a line in the scene view, which is a path on the
//! ground or a curve of geometry nodes: drag one to move it, drag a plus to add
//! one there, and Delete takes the chosen one away. Points of curves also have
//! arrows, because they may be at any height.

use egui::{Align2, Color32, Painter, PointerButton, Pos2, Response, Stroke, Ui};
use real_engine::prelude::*;
use real_paths::Pathway;
use real_scene::RawValue;

use crate::camera::{Ray, Screen};
use crate::document::Id;
use crate::gizmo::{Gizmo, Setup, Snap, Tool};
use crate::theme::{solid, APRICOT, YELLOW};
use crate::workspace::Workspace;

const COMPONENT: &str = "Pathway";
/// How close the mouse must be, in points.
const REACH: f32 = 12.0;
/// A line needs a start and an end.
const FEWEST: usize = 2;
/// A plus that is closer than this to a point on screen would be in its way.
const ROOM: f32 = 15.0;
/// Where a line with a single point goes on.
const STEP: Vec3 = Vec3::X;
/// Seen flatter than this, a level plane is no good for the mouse: a small
/// movement would send a point far away.
const FLAT: f32 = 0.12;
/// Nothing is moved further away than this, in meters.
const FARTHEST: f32 = 500.0;

/// What has points.
#[derive(Debug, Clone, PartialEq)]
enum Source {
    Path,
    /// This variable of a graph of geometry nodes.
    Curve(String),
}

/// One point of a line.
#[derive(Debug, Clone, PartialEq)]
struct Place {
    id: Id,
    source: Source,
    index: usize,
}

/// A point that follows the mouse.
#[derive(Debug, Clone)]
struct Held {
    place: Place,
    /// Where the point and the mouse were at first.
    start: Vec3,
    pointer: Pos2,
    /// Which way the plane looks that it moves on.
    normal: Vec3,
}

/// Which point is moved, and which one was chosen last.
#[derive(Default)]
pub struct PathPoints {
    held: Option<Held>,
    chosen: Option<Place>,
    arrows: Gizmo,
    /// Where the point was before its arrows were pulled.
    pulled_from: Vec3,
    has_arrows: bool,
    /// The point was just chosen, and a list should scroll to it.
    is_new: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Spot {
    Point(usize),
    /// A new point would go before this one.
    New(usize),
}

/// A line in the world.
struct Line {
    source: Source,
    points: Vec<Vec3>,
    closed: bool,
    /// Where a plus goes, and before which point it adds one.
    new: Vec<(usize, Vec3)>,
}

/// A handle and where it is on screen.
struct Handle {
    line: usize,
    spot: Spot,
    place: Vec3,
    at: Pos2,
}

impl PathPoints {
    /// The chosen point has arrows now, so those of its object wait.
    pub fn has_arrows(&self) -> bool {
        self.has_arrows
    }

    /// Which place of a curve is chosen.
    pub fn chosen_in(&self, id: Id, curve: &str) -> Option<usize> {
        let chosen = self.chosen.as_ref()?;
        let is_it = chosen.id == id && chosen.source == Source::Curve(curve.into());
        is_it.then_some(chosen.index)
    }

    /// Whether a list should scroll to the chosen place. Says so only once.
    pub fn take_new(&mut self) -> bool {
        std::mem::take(&mut self.is_new)
    }

    fn choose(&mut self, place: Option<Place>) {
        self.is_new = place.is_some() && self.chosen != place;
        self.chosen = place;
    }
}

impl Line {
    fn path(places: &real_paths::Places) -> Self {
        let between = places.between.iter().enumerate();
        let mut new: Vec<(usize, Vec3)> = between.map(|(at, place)| (at + 1, *place)).collect();
        if !places.closed {
            new.extend(ends(&places.points, |_| places.beyond));
        }
        Self {
            source: Source::Path,
            points: places.points.clone(),
            closed: places.closed,
            new,
        }
    }

    fn curve(name: String, curve: &real_geometry::Curve, matrix: Mat4) -> Self {
        let points = curve.points.iter();
        let points: Vec<Vec3> = points.map(|at| matrix.transform_point3(*at)).collect();
        let count = points.len();
        let closed = curve.closed && count > 2;
        let mut new: Vec<(usize, Vec3)> = points
            .windows(2)
            .enumerate()
            .map(|(at, pair)| (at + 1, pair[0].midpoint(pair[1])))
            .collect();
        match points.as_slice() {
            [_] => new.push((1, matrix.transform_point3(curve.points[0] + STEP))),
            [first, .., last] if closed => new.push((count, last.midpoint(*first))),
            _ => new.extend(ends(&points, |gap| gap * 0.5)),
        }
        Self {
            source: Source::Curve(name),
            points,
            closed,
            new,
        }
    }
}

/// Beyond both ends, where a line goes on. `beyond` says how far, and gets the
/// distance of the last two points.
fn ends(points: &[Vec3], beyond: impl Fn(f32) -> f32) -> Vec<(usize, Vec3)> {
    let (&[first, second, ..], &[.., before, last]) = (points, points) else {
        return Vec::new();
    };
    let on = |end: Vec3, before: Vec3| {
        let way = end - before;
        end + way.normalize_or_zero() * beyond(way.length())
    };
    vec![(0, on(first, second)), (points.len(), on(last, before))]
}

fn handles(lines: &[Line], screen: &Screen) -> Vec<Handle> {
    let mut all = Vec::new();
    for (line, own) in lines.iter().enumerate() {
        let points: Vec<Option<Pos2>> = own.points.iter().map(|at| screen.project(*at)).collect();
        for (index, at) in points.iter().enumerate() {
            all.extend(at.map(|at| Handle {
                line,
                spot: Spot::Point(index),
                place: own.points[index],
                at,
            }));
        }
        for &(index, place) in &own.new {
            let Some(at) = screen.project(place) else {
                continue;
            };
            let beside = [index.checked_sub(1), Some(index % points.len().max(1))];
            let beside = beside
                .into_iter()
                .flatten()
                .filter_map(|index| points[index]);
            if beside.into_iter().all(|other| other.distance(at) > ROOM) {
                all.push(Handle {
                    line,
                    spot: Spot::New(index),
                    place,
                    at,
                });
            }
        }
    }
    all
}

fn nearest(handles: &[Handle], pointer: Pos2) -> Option<&Handle> {
    let away = |handle: &&Handle| {
        // Points come before what lies on top of them.
        let extra = match handle.spot {
            Spot::New(_) => 4.0,
            Spot::Point(_) => 0.0,
        };
        handle.at.distance(pointer) + extra
    };
    let next = handles.iter().min_by(|a, b| away(a).total_cmp(&away(b)))?;
    (away(&next) < REACH).then_some(next)
}

/// Rounds to the grid, but not across the plane that something moves on.
fn on_grid(place: Vec3, normal: Vec3, step: f32) -> Vec3 {
    let step = step.max(0.01);
    let round = (place / step).round() * step;
    Vec3::select(normal.abs().cmpgt(Vec3::splat(0.99)), place, round)
}

impl Held {
    fn follow(&self, screen: &Screen, pointer: Pos2) -> Option<Vec3> {
        let on = |ray: Ray| ray.plane(self.start, self.normal);
        Some(self.start + on(screen.ray(pointer))? - on(screen.ray(self.pointer))?)
    }
}

impl Workspace {
    /// The lines of the chosen object whose points can be moved.
    fn lines_with_points(&self) -> Option<(Id, Vec<Line>)> {
        let &[id] = self.selection.as_slice() else {
            return None;
        };
        let node = self.document.get(id)?;
        if self.play.is_some() {
            return None;
        }
        let mut lines = Vec::new();
        if node.components.contains_key(COMPONENT) {
            let entity = self.live.entity(id)?;
            let places = real_paths::places(&self.live.app.world, entity);
            lines.extend(places.map(Line::path));
        }
        let curves = self.geometry_curves(id);
        if !curves.is_empty() {
            let matrix = self.document.world_matrix(id);
            let curves = curves.into_iter();
            lines.extend(curves.map(|(name, curve)| Line::curve(name, &curve, matrix)));
        }
        (!lines.is_empty()).then_some((id, lines))
    }

    /// Changes the points of a line. They are in the space of its object.
    fn change_points(&mut self, id: Id, source: &Source, change: impl FnOnce(&mut Vec<Vec3>)) {
        if let Source::Curve(name) = source {
            self.change_geometry_curve(id, name, |curve| change(&mut curve.points));
            return;
        }
        self.document.edit(id, |node| {
            let Some(text) = node.components.get(COMPONENT) else {
                return;
            };
            let Ok(mut path) = text.into_rust::<Pathway>() else {
                return;
            };
            change(&mut path.points);
            if let Ok(text) = RawValue::from_rust(&path) {
                node.components.insert(COMPONENT.into(), text);
            }
        });
    }

    /// Puts a point at a place in the world.
    fn put_point(&mut self, place: &Place, at: Vec3) {
        let at = self.document.world_matrix(place.id).inverse() * at.extend(1.0);
        // An object without a size has no places.
        if !at.is_finite() {
            return;
        }
        self.change_points(place.id, &place.source, |points| {
            if let Some(point) = points.get_mut(place.index) {
                *point = at.truncate();
            }
        });
    }

    /// What can be done with the points of the chosen object, if it has some.
    pub fn points_hint(&self) -> Option<&'static str> {
        let &[id] = self.selection.as_slice() else {
            return None;
        };
        if self.play.is_some() {
            return None;
        }
        if !self.geometry_curves(id).is_empty() {
            return Some(match self.path_points.chosen {
                Some(_) => "Pull the arrows, or drag the point to move it level. Delete takes it away, Esc lets go of it.",
                None => "Drag a point of the curve, or a plus to add one. Click a point for its arrows.",
            });
        }
        let node = self.document.get(id)?;
        node.components.contains_key(COMPONENT).then_some(
            "Drag a point of the path, or a plus to add one. Delete takes the chosen point away.",
        )
    }

    /// Lets go of the chosen point. Gives whether there was one.
    pub fn let_go_of_point(&mut self) -> bool {
        self.path_points.held = None;
        self.path_points.arrows.release();
        self.path_points.chosen.take().is_some()
    }

    /// Takes away the point that was chosen last. A line keeps two of them.
    pub fn delete_path_point(&mut self) -> bool {
        let Some(chosen) = self.path_points.chosen.clone() else {
            return false;
        };
        let lines = self.lines_with_points();
        let line = lines
            .filter(|(id, _)| *id == chosen.id)
            .and_then(|(_, lines)| lines.into_iter().find(|line| line.source == chosen.source));
        let count = line.map_or(0, |line| line.points.len());
        if chosen.index >= count {
            self.path_points.chosen = None;
            return false;
        }
        if count <= FEWEST {
            // It stays chosen: pressing Delete again must not take the object.
            self.say("It needs at least two points");
            return true;
        }
        self.change_points(chosen.id, &chosen.source, |points| {
            if chosen.index < points.len() {
                points.remove(chosen.index);
            }
        });
        // The one before is next, so that Delete never goes on with the object.
        self.path_points.choose(Some(Place {
            index: chosen.index.saturating_sub(1),
            ..chosen
        }));
        true
    }

    /// Shows the points of the chosen object and lets the mouse move them. Says
    /// whether the mouse belongs to them.
    pub fn edit_path_points(
        &mut self,
        ui: &Ui,
        view: &Response,
        screen: &Screen,
        painter: &Painter,
        busy: bool,
    ) -> bool {
        let Some((id, lines)) = self.lines_with_points() else {
            self.path_points = PathPoints::default();
            return false;
        };
        let is_there = |place: &Place| {
            let mut own = lines.iter().filter(|line| line.source == place.source);
            place.id == id && own.any(|line| place.index < line.points.len())
        };
        if self
            .path_points
            .chosen
            .as_ref()
            .is_some_and(|place| !is_there(place))
        {
            self.path_points = PathPoints::default();
        }
        let handles = handles(&lines, screen);
        let (pointer, origin, control) = ui.input(|input| {
            let pointer = &input.pointer;
            let control = input.modifiers.command;
            (pointer.latest_pos(), pointer.press_origin(), control)
        });
        let snap = Snap {
            on: self.snap.on != control,
            ..self.snap
        };

        // The arrows of the chosen point.
        let arrows = match &self.path_points.chosen {
            Some(place) if self.tool == Tool::Move && place.source != Source::Path => {
                let mut own = lines.iter().filter(|line| line.source == place.source);
                let at = own.next().map(|line| line.points[place.index]);
                at.map(|at| {
                    let mut matrix = self.document.world_matrix(id);
                    matrix.w_axis = at.extend(1.0);
                    (place.clone(), at, matrix)
                })
            }
            _ => None,
        };
        self.path_points.has_arrows = arrows.is_some();
        let setup = Setup {
            tool: Tool::Move,
            local: self.local,
            two_d: self.camera.two_d,
            snap,
            screen,
            selection: &[],
            point: arrows.as_ref().map(|(.., matrix)| *matrix),
        };
        if arrows.is_none() {
            self.path_points.arrows.release();
        }

        let is_free = !busy
            && !self.gizmo.is_active()
            && !self.path_points.arrows.is_active()
            && self.path_points.held.is_none();
        let hover = pointer.filter(|_| view.hovered() && is_free);
        let over = hover.and_then(|at| nearest(&handles, at));
        let on_arrow = |this: &Self, at: Pos2| {
            let arrows = &this.path_points.arrows;
            setup.point.is_some() && arrows.is_over(&setup, &this.document, at)
        };
        let is_over_arrow = over.is_none() && hover.is_some_and(|at| on_arrow(self, at));

        if view.drag_started_by(PointerButton::Primary) && !busy {
            if let Some(at) = origin {
                match nearest(&handles, at) {
                    Some(handle) => {
                        let source = lines[handle.line].source.clone();
                        let (Spot::Point(index) | Spot::New(index)) = handle.spot;
                        let place = Place { id, source, index };
                        if let Spot::New(_) = handle.spot {
                            self.change_points(id, &place.source, |points| {
                                points.insert(index.min(points.len()), Vec3::ZERO);
                            });
                            self.put_point(&place, handle.place);
                        }
                        self.path_points.choose(Some(place.clone()));
                        let is_path = place.source == Source::Path;
                        let is_flat = screen.ray(at).direction.y.abs() < FLAT;
                        self.path_points.held = Some(Held {
                            place,
                            start: handle.place,
                            pointer: at,
                            normal: match (is_path, self.camera.two_d) {
                                (true, _) => Vec3::Y,
                                (false, true) => Vec3::Z,
                                (false, false) if is_flat => screen.forward,
                                (false, false) => Vec3::Y,
                            },
                        });
                    }
                    None => {
                        if let Some((_, from, _)) = &arrows {
                            self.path_points.pulled_from = *from;
                            self.path_points.arrows.grab(&setup, &self.document, at);
                        }
                    }
                }
            }
        }
        if view.clicked() {
            let chosen = match over {
                Some(handle) => match handle.spot {
                    Spot::Point(index) => Some(Place {
                        id,
                        source: lines[handle.line].source.clone(),
                        index,
                    }),
                    Spot::New(_) => None,
                },
                None if is_over_arrow => self.path_points.chosen.clone(),
                None => None,
            };
            self.path_points.choose(chosen);
        }
        let is_far = |place: &Vec3| place.distance(screen.eye) > FARTHEST && !setup.two_d;
        if let (Some(held), Some(pointer)) = (self.path_points.held.clone(), pointer) {
            let place = match held.place.source {
                Source::Path => self.on_path(&held, screen, pointer),
                Source::Curve(_) => held.follow(screen, pointer),
            };
            if let Some(mut place) = place.filter(|place| !is_far(place)) {
                if snap.on {
                    place = on_grid(place, held.normal, snap.distance);
                }
                self.put_point(&held.place, place);
            }
            ui.ctx().request_repaint();
        }
        let pulled = pointer.and_then(|at| self.path_points.arrows.movement(&setup, at));
        if let (Some(movement), Some((place, ..))) = (pulled, &arrows) {
            let to = self.path_points.pulled_from + movement;
            if !is_far(&to) {
                self.put_point(place, to);
            }
            ui.ctx().request_repaint();
        }

        for line in lines.iter().filter(|line| line.source != Source::Path) {
            let first = line.points.first().filter(|_| line.closed);
            let places: Vec<Vec3> = line.points.iter().chain(first).copied().collect();
            for pair in places.windows(2) {
                let ends = (screen.project(pair[0]), screen.project(pair[1]));
                if let (Some(from), Some(to)) = ends {
                    let dark = Color32::from_black_alpha(130);
                    painter.line_segment([from, to], Stroke::new(4.0, dark));
                    painter.line_segment([from, to], Stroke::new(1.5, APRICOT));
                }
            }
        }
        if setup.point.is_some() {
            let at = pointer.filter(|_| is_over_arrow);
            let arrows = &self.path_points.arrows;
            arrows.draw(&setup, &self.document, painter, at);
        }
        for handle in &handles {
            let is_over = over.is_some_and(|other| std::ptr::eq(other, handle));
            let at = handle.at;
            match handle.spot {
                Spot::Point(index) => {
                    let chosen = self.path_points.chosen.as_ref();
                    let is_chosen = chosen.is_some_and(|chosen| {
                        chosen.index == index && chosen.source == lines[handle.line].source
                    });
                    let color = match is_chosen || is_over {
                        true => YELLOW,
                        false => Color32::WHITE,
                    };
                    let size = if is_over { 7.5 } else { 6.0 };
                    painter.circle(at, size, color, Stroke::new(2.5, Color32::from_gray(30)));
                }
                Spot::New(_) => {
                    let color = if is_over { YELLOW } else { APRICOT };
                    let size = if is_over { 10.0 } else { 8.0 };
                    painter.circle_filled(at, size, Color32::from_black_alpha(170));
                    let icon = crate::icons::PLUS_CIRCLE;
                    painter.text(at, Align2::CENTER_CENTER, icon, solid(size * 2.0), color);
                }
            }
        }
        let belongs = over.is_some()
            || is_over_arrow
            || self.path_points.held.is_some()
            || self.path_points.arrows.is_active();
        if !view.dragged_by(PointerButton::Primary) {
            self.path_points.held = None;
            self.path_points.arrows.release();
        }
        belongs
    }

    /// A path lies on the ground, whatever the height of its points.
    fn on_path(&mut self, held: &Held, screen: &Screen, pointer: Pos2) -> Option<Vec3> {
        let ray = screen.ray(pointer);
        let ground = self.ground_at(&ray).map(|(_, place, _)| place);
        ground.or_else(|| ray.plane(Vec3::Y * held.start.y, Vec3::Y))
    }
}
