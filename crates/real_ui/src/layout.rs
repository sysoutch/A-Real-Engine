//! Decides where everything is, and what it looks like.

use std::sync::Arc;

use real_engine::prelude::*;

use crate::components::*;
use crate::input::UiState;
use crate::text::{Font, Laid, Text, TextBox};
use crate::UNITS;

/// A rectangle, measured from the top left.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Area {
    pub min: Vec2,
    pub size: Vec2,
}

impl Area {
    pub fn contains(&self, point: Vec2) -> bool {
        point.cmpge(self.min).all() && point.cmplt(self.min + self.size).all()
    }

    pub fn center(&self) -> Vec2 {
        self.min + self.size * 0.5
    }

    fn shrunk(&self, by: Vec2) -> Self {
        Self {
            min: self.min + by,
            size: (self.size - by * 2.0).max(Vec2::ZERO),
        }
    }

    /// In whole pixels, so that edges stay sharp.
    fn scaled(&self, scale: f32) -> Self {
        let min = (self.min * scale).round();
        Self {
            min,
            size: ((self.min + self.size) * scale).round() - min,
        }
    }
}

/// Something on screen, in the order it was drawn.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Placed {
    pub entity: Entity,
    /// In pixels.
    pub area: Area,
    /// Clicks do not go through it.
    pub solid: bool,
}

/// Works in units, and makes pixels out of them when drawing.
struct Layout<'a> {
    world: &'a World,
    state: &'a UiState,
    text: &'a mut Text,
    /// Pixels per unit.
    scale: f32,
    quads: Vec<OverlayQuad>,
    placed: Vec<Placed>,
}

fn faded(color: Vec4, opacity: f32) -> Vec4 {
    color.with_w(color.w * opacity)
}

impl<'a> Layout<'a> {
    fn element(&self, entity: Entity) -> UiElement {
        self.world.get(entity).copied().unwrap_or_default()
    }

    fn children(&self, entity: Entity) -> Vec<Entity> {
        let all = self.world.get::<Children>(entity);
        let mut children: Vec<(i32, Entity)> = all
            .into_iter()
            .flat_map(|children| children.iter())
            .filter_map(|child| {
                let element = self.world.get::<UiElement>(child)?;
                element.visible.then_some((element.order, child))
            })
            .collect();
        children.sort_by_key(|(order, _)| *order);
        children.into_iter().map(|(_, child)| child).collect()
    }

    /// The size inside an area as large as `around`. `width` replaces the
    /// element's own.
    fn size(&mut self, entity: Entity, around: Vec2, width: Option<f32>) -> Vec2 {
        let element = self.element(entity);
        let mut size = around * element.fill + element.size;
        let own = |axis: usize| element.fill[axis] != 0.0 || element.size[axis] != 0.0;
        let (known_x, known_y) = (own(0) || width.is_some(), own(1));
        if let Some(width) = width {
            size.x = width;
        }
        if !known_x || !known_y {
            let content = self.content(entity, &element, known_x.then_some(size.x));
            if !known_x {
                size.x = content.x;
            }
            if !known_y {
                size.y = content.y;
            }
        }
        size.max(Vec2::ZERO)
    }

    /// How much room the content needs, with the space around it.
    fn content(&mut self, entity: Entity, element: &UiElement, width: Option<f32>) -> Vec2 {
        let inside = width.map(|width| (width - element.padding.x * 2.0).max(0.0));
        let mut size = Vec2::ZERO;
        let icon = self.icon(entity);
        if let Some(text) = self.text(entity) {
            let room = icon.map_or(0.0, |icon| icon.size + icon.gap);
            let inside = inside.map(|width| (width - room).max(0.0));
            size = self.lay_out(text, inside).size.ceil() / self.scale;
            size.x += room;
        }
        if let Some(icon) = icon {
            size = size.max(Vec2::splat(icon.size));
        }
        let around = Vec2::new(inside.unwrap_or(0.0), 0.0);
        let children = self.children(entity);
        if let Some(list) = self.world.get::<UiList>(entity).copied() {
            let gaps = list.gap * children.len().saturating_sub(1) as f32;
            let mut all = Vec2::ZERO;
            for child in children {
                let width = inside.filter(|_| stretches(&list));
                let child = self.size(child, around, width);
                all = match list.direction {
                    Direction::Down => Vec2::new(all.x.max(child.x), all.y + child.y),
                    Direction::Right => Vec2::new(all.x + child.x, all.y.max(child.y)),
                };
            }
            size = size.max(match list.direction {
                Direction::Down => all + Vec2::new(0.0, gaps),
                Direction::Right => all + Vec2::new(gaps, 0.0),
            });
        } else {
            for child in children {
                size = size.max(self.size(child, around, None));
            }
        }
        if size == Vec2::ZERO {
            let image = self.world.get::<UiPanel>(entity).and_then(|p| p.image);
            let images = self.world.resource::<Assets<Image>>();
            if let Some(image) = image.and_then(|image| images.get(image)) {
                size = Vec2::new(image.width as f32, image.height as f32);
            } else if self.world.get::<UiBar>(entity).is_some() {
                size = Vec2::new(240.0, 20.0);
            }
        }
        size + element.padding * 2.0
    }

    fn icon(&self, entity: Entity) -> Option<&'a UiIcon> {
        let icon = self.world.get::<UiIcon>(entity);
        icon.filter(|icon| !icon.name.is_empty())
    }

    /// An empty text next to an icon takes no room.
    fn text(&self, entity: Entity) -> Option<&'a UiText> {
        let text = self.world.get::<UiText>(entity);
        text.filter(|text| !text.text.is_empty() || self.icon(entity).is_none())
    }

    /// The icon and the text of an element, next to each other.
    fn words(&mut self, entity: Entity, inside: Area, opacity: f32, wrapped: bool) {
        let (icon, text) = (self.icon(entity), self.text(entity));
        let scale = self.scale;
        let boxed = |area: Area| TextBox {
            min: area.min * scale,
            size: area.size * scale,
            scale,
            opacity,
        };
        let Some(icon) = icon else {
            if let Some(text) = text {
                let laid = self.lay_out(text, wrapped.then_some(inside.size.x));
                let look = text.into();
                self.text
                    .draw(&mut self.quads, &laid, &look, &boxed(inside));
            }
            return;
        };
        let square = Vec2::splat(icon.size);
        let mut whole = square;
        let mut words = None;
        if let Some(text) = text {
            let room = icon.size + icon.gap;
            let width = (inside.size.x - room).max(0.0);
            let laid = self.lay_out(text, wrapped.then_some(width));
            let size = laid.size / scale;
            whole = Vec2::new(room + size.x, size.y.max(icon.size));
            words = Some((text, laid, size));
        }
        let align = text.map_or(Vec2::splat(0.5), |text| text.align.fraction());
        let min = inside.min + (inside.size - whole) * align;
        let fonts = self.world.resource::<Assets<Font>>();
        let laid = self.text.lay_out_icon(fonts, icon, scale);
        let area = Area {
            min: min + Vec2::new(0.0, (whole.y - icon.size) * 0.5),
            size: square,
        };
        self.text
            .draw(&mut self.quads, &laid, &icon.into(), &boxed(area));
        if let Some((text, laid, size)) = words {
            let area = Area {
                min: min + Vec2::new(whole.x - size.x, (whole.y - size.y) * 0.5),
                size,
            };
            self.text
                .draw(&mut self.quads, &laid, &text.into(), &boxed(area));
        }
    }

    fn lay_out(&mut self, text: &UiText, width: Option<f32>) -> Arc<Laid> {
        let fonts = self.world.resource::<Assets<Font>>();
        // A pixel more, because sizes are rounded.
        let width = width.map(|width| width * self.scale + 1.0);
        self.text.lay_out(fonts, text, self.scale, width)
    }

    /// Draws an element with everything inside. `wrapped` is whether its width
    /// was decided for it.
    fn place(&mut self, entity: Entity, area: Area, opacity: f32, wrapped: bool) {
        let element = self.element(entity);
        let mut opacity = opacity * element.opacity.clamp(0.0, 1.0);
        let button = self.world.get::<UiButton>(entity).copied();
        if button.is_some_and(|button| !button.enabled) {
            opacity *= 0.45;
        }
        let pixels = area.scaled(self.scale);
        let panel = self.world.get::<UiPanel>(entity).copied();
        let bar = self.world.get::<UiBar>(entity).copied();
        self.placed.push(Placed {
            entity,
            area: pixels,
            solid: opacity > 0.0 && (panel.is_some() || button.is_some() || bar.is_some()),
        });
        let corner = panel.map_or(0.0, |panel| panel.corner);
        if let Some(panel) = &panel {
            self.panel(panel, pixels, opacity);
        }
        let inside = area.shrunk(element.padding);
        if let Some(bar) = &bar {
            self.bar(bar, inside, corner - element.padding.max_element(), opacity);
        }
        if let Some(button) = button.filter(|button| button.enabled) {
            let color = if self.state.is_held(entity) {
                Some(button.pressed_color)
            } else if self.state.hovered == Some(entity) || self.state.focused == Some(entity) {
                Some(button.hover_color)
            } else {
                None
            };
            if let Some(color) = color {
                self.quads.push(OverlayQuad {
                    min: pixels.min,
                    size: pixels.size,
                    color: faded(color, opacity),
                    corner: corner * self.scale,
                    ..Default::default()
                });
            }
        }
        let wrapped = wrapped || element.size.x != 0.0 || element.fill.x != 0.0;
        self.words(entity, inside, opacity, wrapped);

        let children = self.children(entity);
        if let Some(list) = self.world.get::<UiList>(entity).copied() {
            self.list(&list, children, inside, opacity);
        } else {
            for child in children {
                self.anchored(child, inside, opacity);
            }
        }
        let chosen = button.map(|button| button.focus_color);
        let chosen = chosen.or(bar.map(|bar| bar.focus_color));
        let chosen = chosen.unwrap_or(Vec4::ONE);
        if self.state.focused == Some(entity) && chosen.w > 0.0 {
            let line = (3.0 * self.scale).round().max(1.0);
            self.quads.push(OverlayQuad {
                min: pixels.min - line * 2.0,
                size: pixels.size + line * 4.0,
                color: Vec4::ZERO,
                corner: corner * self.scale + line * 2.0,
                border: line,
                border_color: faded(chosen, opacity),
                ..Default::default()
            });
        }
    }

    fn anchored(&mut self, entity: Entity, around: Area, opacity: f32) {
        let element = self.element(entity);
        let size = self.size(entity, around.size, None);
        let free = around.size - size;
        let min = around.min + free * element.anchor.fraction() + element.position;
        self.place(entity, Area { min, size }, opacity, false);
    }

    fn list(&mut self, list: &UiList, children: Vec<Entity>, around: Area, opacity: f32) {
        let across = match list.align {
            Align::Start | Align::Stretch => 0.0,
            Align::Center => 0.5,
            Align::End => 1.0,
        };
        let mut next = around.min;
        for child in children {
            let width = stretches(list).then_some(around.size.x);
            let mut size = self.size(child, around.size, width);
            if list.align == Align::Stretch && list.direction == Direction::Right {
                size.y = around.size.y;
            }
            let free = (around.size - size) * across;
            let min = match list.direction {
                Direction::Down => next + Vec2::new(free.x, 0.0),
                Direction::Right => next + Vec2::new(0.0, free.y),
            };
            match list.direction {
                Direction::Down => next.y += size.y + list.gap,
                Direction::Right => next.x += size.x + list.gap,
            }
            let min = min + self.element(child).position;
            self.place(child, Area { min, size }, opacity, width.is_some());
        }
    }

    fn panel(&mut self, panel: &UiPanel, area: Area, opacity: f32) {
        let quad = OverlayQuad {
            min: area.min,
            size: area.size,
            color: faded(panel.color, opacity),
            image: panel.image,
            corner: panel.corner * self.scale,
            border: panel.border * self.scale,
            border_color: faded(panel.border_color, opacity),
            ..Default::default()
        };
        let images = self.world.resource::<Assets<Image>>();
        let image = panel.image.and_then(|image| images.get(image));
        let Some(image) = image.filter(|_| panel.slice > 0.0) else {
            self.quads.push(quad);
            return;
        };
        // Nine parts: corners keep their size, the rest is stretched.
        let whole = Vec2::new(image.width as f32, image.height as f32);
        let slice = Vec2::splat(panel.slice).min(whole * 0.5);
        let edge = (slice * self.scale).round().min(area.size * 0.5);
        let stops = |axis: usize| {
            let (part, size) = (slice[axis] / whole[axis], area.size[axis]);
            [
                (0.0, 0.0),
                (edge[axis], part),
                (size - edge[axis], 1.0 - part),
                (size, 1.0),
            ]
        };
        let (columns, rows) = (stops(0), stops(1));
        for row in rows.windows(2) {
            for column in columns.windows(2) {
                let min = Vec2::new(column[0].0, row[0].0);
                self.quads.push(OverlayQuad {
                    min: area.min + min,
                    size: Vec2::new(column[1].0, row[1].0) - min,
                    region: Vec4::new(column[0].1, row[0].1, column[1].1, row[1].1),
                    corner: 0.0,
                    border: 0.0,
                    ..quad
                });
            }
        }
    }

    fn bar(&mut self, bar: &UiBar, inside: Area, corner: f32, opacity: f32) {
        let value = bar.value.clamp(0.0, 1.0);
        let mut area = inside;
        area.size.x *= value;
        let filled = area.scaled(self.scale);
        if filled.size.x > 0.0 {
            self.quads.push(OverlayQuad {
                min: filled.min,
                size: filled.size,
                color: faded(bar.color, opacity),
                corner: corner.max(0.0) * self.scale,
                ..Default::default()
            });
        }
        if bar.slider && bar.knob_color.w > 0.0 {
            let size = Vec2::splat(inside.size.y * 1.5);
            let min = inside.min + inside.size * Vec2::new(value, 0.5) - size * 0.5;
            let knob = Area { min, size }.scaled(self.scale);
            self.quads.push(OverlayQuad {
                min: knob.min,
                size: knob.size,
                color: faded(bar.knob_color, opacity),
                corner: knob.size.x,
                ..Default::default()
            });
        }
    }
}

/// Whether a list decides how wide its content is.
fn stretches(list: &UiList) -> bool {
    list.align == Align::Stretch && list.direction == Direction::Down
}

/// Where a place in the world is on screen, in pixels.
fn project(camera: Option<(Camera, Mat4)>, place: Vec3, screen: Vec2) -> Option<Vec2> {
    let (camera, view) = camera?;
    let point = camera.matrix(screen.x / screen.y) * view.inverse() * place.extend(1.0);
    let shown = point.w > 0.0 && (0.0..=point.w).contains(&point.z);
    let at = Vec2::new(point.x, -point.y) / point.w;
    shown.then(|| (at * 0.5 + 0.5) * screen)
}

/// Arranges the whole interface for the current window size. Runs every frame;
/// tools that do not run the game can call it as well.
pub fn arrange(world: &mut World) {
    let window = world.resource::<WindowState>();
    let screen = Vec2::new(window.width as f32, window.height as f32);
    if screen.min_element() < 1.0 {
        return;
    }
    let scale = screen.min_element() / UNITS;
    let camera = world
        .query::<(&Camera, &GlobalTransform)>()
        .iter(world)
        .min_by_key(|(camera, _)| camera.order)
        .map(|(camera, transform)| (*camera, transform.0));
    let mut roots: Vec<(i32, Created, Entity)> = world
        .query::<(Entity, &UiElement, &Created, Option<&ChildOf>)>()
        .iter(world)
        .filter(|(_, element, _, parent)| {
            element.visible
                && parent.is_none_or(|parent| world.get::<UiElement>(parent.parent()).is_none())
        })
        .map(|(entity, element, created, _)| (element.order, *created, entity))
        .collect();
    roots.sort_unstable();

    world.resource_scope(|world, mut text: Mut<Text>| {
        text.begin();
        let mut attempt = 0;
        let (quads, placed) = loop {
            attempt += 1;
            let mut layout = Layout {
                world,
                state: world.resource::<UiState>(),
                text: &mut text,
                scale,
                quads: Vec::new(),
                placed: Vec::new(),
            };
            for &(_, _, entity) in &roots {
                let mut around = Area {
                    min: Vec2::ZERO,
                    size: screen / scale,
                };
                if layout.element(entity).follow {
                    let parent = world.get::<ChildOf>(entity).map(ChildOf::parent);
                    let place = parent.and_then(|parent| world.get::<GlobalTransform>(parent));
                    let at = place.and_then(|p| project(camera, p.translation(), screen));
                    let Some(at) = at else {
                        continue;
                    };
                    around = Area {
                        min: at / scale,
                        size: Vec2::ZERO,
                    };
                }
                layout.anchored(entity, around, 1.0);
            }
            let done = (layout.quads, layout.placed);
            if !text.overflow {
                break done;
            }
            if attempt == 4 {
                log::warn!("there is too much different text on screen to show all of it");
                text.overflow = false;
                break done;
            }
            text.grow();
        };
        text.finish(&mut world.resource_mut());
        world.resource_mut::<Overlay>().0 = quads;
        world.resource_mut::<UiState>().placed = placed;
    });
}
