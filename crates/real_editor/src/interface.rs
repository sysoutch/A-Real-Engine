//! Arranging user interfaces with the mouse in the game view.

use std::collections::HashMap;

use egui::{pos2, vec2, Color32, PointerButton, Pos2, Rect, Response, Stroke, StrokeKind, Ui};
use real_engine::prelude::*;
use real_scene::RawValue;
use real_ui::{Area, UiElement, UiState};

use crate::document::{Id, Node};
use crate::workspace::Workspace;

const OUTLINE: Color32 = Color32::from_rgb(255, 170, 60);

/// An element that is being moved.
pub struct Drag {
    id: Id,
    /// Its position when it was grabbed, and where that happened.
    from: Vec2,
    grabbed: Pos2,
}

/// Whether it is on the screen instead of in the world.
pub fn is_interface(node: &Node) -> bool {
    node.components.keys().any(|name| name.starts_with("Ui"))
}

impl Workspace {
    pub fn is_interface(&self, id: Id) -> bool {
        self.document.get(id).is_some_and(|node| is_interface(node))
    }

    /// How an interface part is placed. `None` if that is damaged.
    pub fn element(&self, id: Id) -> Option<UiElement> {
        let text = self.document.get(id)?.components.get("UiElement");
        match text {
            Some(text) => text.into_rust().ok(),
            None => Some(UiElement::default()),
        }
    }

    pub fn element_area(&self, id: Id) -> Option<Area> {
        let entity = self.live.entity(id)?;
        self.live.app.world.resource::<UiState>().area(entity)
    }

    /// Where every part of the interface is on a screen of this size, in
    /// pixels. Parts that are not shown are left out.
    pub fn areas_on(&mut self, screen: (u32, u32)) -> HashMap<Id, Area> {
        if self.play.is_none() {
            self.live.follow(&self.document);
        }
        let before = self.arrange_game_for(screen, 1.0);
        let ids = self.document.ids().to_vec();
        let live = self.shown();
        let state = live.app.world.resource::<UiState>();
        let area = |id: Id| Some((id, state.area(live.entity(id)?)?));
        let areas = ids.into_iter().filter_map(area).collect();
        self.arrange_game_for((before.0, before.1), before.2);
        areas
    }

    /// The element at a place in the game view, in pixels.
    pub fn element_at(&self, place: Vec2) -> Option<Id> {
        let state = self.live.app.world.resource::<UiState>();
        self.live.id_of(state.element_at(place)?)
    }

    /// Whether a list decides where it is.
    pub fn is_listed(&self, id: Id) -> bool {
        let parent = self.document.get(id).and_then(|node| node.parent);
        let parent = parent.and_then(|parent| self.document.get(parent));
        parent.is_some_and(|parent| parent.components.contains_key("UiList"))
    }

    /// Lets the user select and move elements in the game view.
    pub fn edit_interface(&mut self, ui: &Ui, response: &Response, rect: Rect) {
        let pixels = ui.pixels_per_point();
        let place = |at: Pos2| Vec2::new(at.x - rect.min.x, at.y - rect.min.y) * pixels;
        let (origin, pointer, add, control) = ui.input(|input| {
            (
                input.pointer.press_origin(),
                input.pointer.latest_pos(),
                input.modifiers.command || input.modifiers.shift,
                input.modifiers.command,
            )
        });
        if let (true, Some(at)) = (response.clicked(), response.interact_pointer_pos()) {
            match self.element_at(place(at)) {
                Some(id) => self.select(id, add),
                None if !add => {
                    self.selection.clear();
                    self.material = None;
                }
                None => {}
            }
        }
        if let (true, Some(origin)) = (response.drag_started_by(PointerButton::Primary), origin) {
            // What is selected goes first, so that a panel can be moved by its
            // content. One that fills everything would always be in the way.
            let grabs = |id: &Id| {
                let fills = |id| {
                    self.element(id)
                        .is_none_or(|e: UiElement| e.fill != Vec2::ZERO)
                };
                let area = self.element_area(*id).filter(|_| !fills(*id));
                area.is_some_and(|area| area.contains(place(origin)))
            };
            let selected = self.selection.last().copied().filter(grabs);
            let id = selected.or_else(|| self.element_at(place(origin)));
            if let (Some(id), Some(element)) = (id, id.and_then(|id| self.element(id))) {
                if selected.is_none() {
                    self.select(id, false);
                }
                if self.is_listed(id) {
                    self.say("The list decides where this is. Change its order in the hierarchy");
                } else {
                    self.element_drag = Some(Drag {
                        id,
                        from: element.position,
                        grabbed: origin,
                    });
                }
            }
        }
        if !response.dragged_by(PointerButton::Primary) {
            self.element_drag = None;
        }
        if let (Some(drag), Some(pointer)) = (&self.element_drag, pointer) {
            let scale = rect.width().min(rect.height()) / real_ui::UNITS;
            let moved = (pointer - drag.grabbed) / scale.max(0.01);
            let mut position = drag.from + Vec2::new(moved.x, moved.y);
            let step = if self.snap.on ^ control { 10.0 } else { 1.0 };
            position = (position / step).round() * step;
            let id = drag.id;
            if let Some(element) = self.element(id).filter(|e| e.position != position) {
                self.set_element(
                    id,
                    &UiElement {
                        position,
                        ..element
                    },
                );
            }
        }

        let painter = ui.painter_at(rect);
        for (index, &id) in self.selection.iter().enumerate() {
            let Some(area) = self.element_area(id) else {
                continue;
            };
            let corner = area.min / pixels;
            let size = area.size / pixels;
            let outline = Rect::from_min_size(
                pos2(rect.min.x + corner.x, rect.min.y + corner.y),
                vec2(size.x, size.y),
            );
            let main = index + 1 == self.selection.len();
            let line = Stroke::new(if main { 2.0 } else { 1.0 }, OUTLINE);
            painter.rect_stroke(outline, 0.0, line, StrokeKind::Outside);
        }
    }

    pub fn set_element(&mut self, id: Id, element: &UiElement) {
        if let Ok(text) = RawValue::from_rust(element) {
            self.document.edit(id, |node| {
                node.components.insert("UiElement".into(), text);
            });
        }
    }

    /// Where something dropped into the game view goes, for an element in the
    /// middle of the screen.
    pub fn dropped_at(&self, rect: Rect, at: Pos2) -> Vec2 {
        let scale = rect.width().min(rect.height()) / real_ui::UNITS;
        let away = (at - rect.center()) / scale.max(0.01);
        Vec2::new(away.x, away.y).round()
    }
}
