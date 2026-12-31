//! Decides where everything is, and what it looks like.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use real_engine::prelude::*;
use real_engine::writing::{Writing, WritingField};

use crate::components::*;
use crate::controls::*;
use crate::input::UiState;
use crate::popup::Popup;
use crate::text::{Font, FontKey, Laid, Look, Text, TextBox};
use crate::theme::{ink_on, GameTheme, Motion, Paint, Showing, UiLook, UiStyle, UiTheme};
use crate::UNITS;

/// How much of something that cannot be used is still seen.
const DISABLED: f32 = 0.45;
/// How far below its button a list opens, and how much of the screen it takes.
const POPUP_GAP: f32 = 6.0;
const POPUP_MOST: f32 = 0.5;
/// The size of the arrows of a choice, next to its text.
const ARROW: f32 = 0.95;
/// How small a text on a button may get to fit, before it is cut.
const SMALLEST_FIT: f32 = 0.7;
const HINT_WIDTH: f32 = 360.0;
const HINT_SIZE: f32 = 21.0;
/// The bar that shows how far something was scrolled.
const SCROLL_BAR: f32 = 6.0;
/// How far the line around what was chosen reaches into the space at the edge of a list.
const LINE_AROUND: f32 = 6.0;
const SCROLL_BAR_SHORTEST: f32 = 36.0;
/// How far outside of what is seen the parts of a list are still placed, so
/// that keys can go there.
const BEYOND: f32 = 400.0;
const FIELD_WIDTH: f32 = 280.0;
const CARET: f32 = 2.5;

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

    pub(crate) fn max(&self) -> Vec2 {
        self.min + self.size
    }

    /// How far a point is outside of it.
    pub(crate) fn distance(&self, point: Vec2) -> f32 {
        (point - point.clamp(self.min, self.max())).length()
    }

    pub(crate) fn common(&self, other: &Self) -> Self {
        let min = self.min.max(other.min);
        Self {
            min,
            size: (self.max().min(other.max()) - min).max(Vec2::ZERO),
        }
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
    /// The part of the screen it can be seen in, if that is not all.
    pub clip: Option<Area>,
    /// Not the element itself, but what it puts over everything behind it.
    pub shade: bool,
}

impl Placed {
    pub fn is_at(&self, point: Vec2) -> bool {
        self.area.contains(point) && self.clip.is_none_or(|clip| clip.contains(point))
    }
}

/// What can be scrolled, in pixels.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Scrolled {
    pub entity: Entity,
    /// What is seen, without what an outer one hides.
    pub view: Area,
    /// How far it goes.
    pub most: f32,
    /// The part of the bar that can be dragged, if there is one.
    pub thumb: Option<Area>,
    pub direction: Direction,
}

/// Where the letters of a text field are.
#[derive(Debug, Clone)]
pub(crate) struct Written {
    pub entity: Entity,
    /// Places in the text in bytes, and where on the screen they are.
    pub stops: Vec<(usize, f32)>,
}

/// Everything that was arranged.
#[derive(Default)]
struct Arranged {
    quads: Vec<OverlayQuad>,
    placed: Vec<Placed>,
    scrolled: Vec<Scrolled>,
    written: Vec<Written>,
    /// Only what was placed from here on can be used.
    blocked: usize,
    /// How far the text of the open field is moved to the left, in pixels.
    shift: f32,
}

/// What an element gets from those around it.
#[derive(Clone, Copy)]
struct Around<'a> {
    opacity: f32,
    theme: &'a UiTheme,
    /// The states of the button it is in.
    motion: Motion,
    /// The color of the button's letters.
    ink: Option<Vec4>,
    disabled: bool,
    leaving: bool,
}

/// How something is written.
#[derive(Clone, Copy)]
struct Voice {
    font: FontKey,
    size: f32,
}

/// Works in units, and makes pixels out of them when drawing.
struct Layout<'a> {
    world: &'a World,
    state: &'a UiState,
    text: &'a mut Text,
    /// Pixels per unit.
    scale: f32,
    /// In units.
    screen: Vec2,
    done: Arranged,
}

fn faded(color: Vec4, opacity: f32) -> Vec4 {
    color.with_w(color.w * opacity)
}

/// Starts fast and comes to a gentle stop.
fn eased(part: f32) -> f32 {
    1.0 - (1.0 - part.clamp(0.0, 1.0)).powi(3)
}

impl<'a> Layout<'a> {
    fn element(&self, entity: Entity) -> UiElement {
        self.world.get(entity).copied().unwrap_or_default()
    }

    /// How much an element is there, from 0 to 1.
    fn presence(&self, entity: Entity, element: &UiElement) -> f32 {
        let there = element.visible && !self.state.hidden.contains(&entity);
        let fading = self.state.fades.get(&entity);
        fading.copied().unwrap_or(there as u8 as f32)
    }

    fn style(&self, entity: Entity) -> Option<UiStyle> {
        self.world.get(entity).copied()
    }

    fn look(&self, entity: Entity) -> Option<UiLook> {
        self.style(entity).map(|style| style.look)
    }

    fn quad(&mut self, quad: OverlayQuad) {
        self.done.quads.push(quad);
    }

    fn children(&self, entity: Entity) -> Vec<Entity> {
        let all = self.world.get::<Children>(entity);
        let mut children: Vec<(i32, Entity)> = all
            .into_iter()
            .flat_map(|children| children.iter())
            .filter_map(|child| {
                let element = self.world.get::<UiElement>(child)?;
                let there = self.presence(child, element) > 0.0;
                there.then_some((element.order, child))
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

    /// How much room the elements of a list need together.
    fn listed(&mut self, list: &UiList, children: &[Entity], around: Vec2) -> Vec2 {
        if wraps(list) && around.x > 0.0 {
            let sizes = children.iter().map(|&child| self.size(child, around, None));
            let sizes: Vec<Vec2> = sizes.collect();
            let mut all = Vec2::ZERO;
            for row in rows(&sizes, list.gap, around.x) {
                let gap = if row.start > 0 { list.gap } else { 0.0 };
                let gaps = list.gap * (row.len() - 1) as f32;
                let wide: f32 = sizes[row.clone()].iter().map(|size| size.x).sum();
                all.x = all.x.max(wide + gaps);
                all.y += highest(&sizes[row]) + gap;
            }
            return all;
        }
        let gaps = list.gap * children.len().saturating_sub(1) as f32;
        let mut all = Vec2::ZERO;
        for &child in children {
            let width = Some(around.x).filter(|width| stretches(list) && *width > 0.0);
            let child = self.size(child, around, width);
            all = match list.direction {
                Direction::Down => Vec2::new(all.x.max(child.x), all.y + child.y),
                Direction::Right => Vec2::new(all.x + child.x, all.y.max(child.y)),
            };
        }
        match list.direction {
            Direction::Down => all + Vec2::new(0.0, gaps),
            Direction::Right => all + Vec2::new(gaps, 0.0),
        }
    }

    /// How much room the content needs, with the space around it.
    fn content(&mut self, entity: Entity, element: &UiElement, width: Option<f32>) -> Vec2 {
        let inside = width.map(|width| (width - element.padding.x * 2.0).max(0.0));
        let mut size = Vec2::ZERO;
        let icon = self.icon(entity);
        if self.text(entity).is_some() {
            let voice = self.voice(entity);
            let one_line = self.look(entity).is_some_and(UiLook::is_control);
            let room = icon.map_or(0.0, |icon| icon.size + icon.gap);
            let inside = inside.filter(|_| !one_line);
            let inside = inside.map(|width| (width - room).max(0.0));
            for text in self.longest_words(entity) {
                size = size.max(self.lay_out(&text, voice, inside).size.ceil() / self.scale);
            }
            size.x += room;
            if self.world.get::<UiChoice>(entity).is_some() {
                size.x += voice.size * ARROW * 2.0 + 16.0;
            }
        }
        if let Some(icon) = icon {
            size = size.max(Vec2::splat(icon.size));
        }
        if self.world.get::<UiField>(entity).is_some() {
            size.x = FIELD_WIDTH;
        }
        let around = Vec2::new(inside.unwrap_or(0.0), 0.0);
        let children = self.children(entity);
        if let Some(list) = self.world.get::<UiList>(entity).copied() {
            size = size.max(self.listed(&list, &children, around));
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

    /// All that can be written on an element, so that a choice does not change
    /// its size with what is chosen.
    fn longest_words(&self, entity: Entity) -> Vec<String> {
        match self.world.get::<UiChoice>(entity) {
            Some(choice) if !choice.options.is_empty() => choice.options.clone(),
            _ => vec![self.said(entity)],
        }
    }

    fn icon(&self, entity: Entity) -> Option<&'a UiIcon> {
        let icon = self.world.get::<UiIcon>(entity);
        icon.filter(|icon| !icon.name.is_empty())
    }

    /// An empty text next to an icon takes no room.
    fn text(&self, entity: Entity) -> Option<&'a UiText> {
        let text = self.world.get::<UiText>(entity);
        text.filter(|text| {
            !text.text.is_empty()
                || self.icon(entity).is_none()
                || self.world.get::<UiChoice>(entity).is_some()
        })
    }

    /// The words of an element. Those of a choice are the chosen ones.
    fn said(&self, entity: Entity) -> String {
        if let Some(choice) = self.world.get::<UiChoice>(entity) {
            return choice.text().into();
        }
        let text = self.world.get::<UiText>(entity);
        text.map_or(String::new(), |text| text.text.clone())
    }

    /// The theme that counts for an element.
    fn theme(&self, entity: Entity) -> &'a UiTheme {
        theme_of(self.world, entity)
    }

    fn voice(&self, entity: Entity) -> Voice {
        let fonts = self.world.resource::<Assets<Font>>();
        let text = self.world.get::<UiText>(entity);
        let mut font = text.and_then(|text| text.font);
        if let Some(style) = self.style(entity).filter(|style| style.font) {
            let theme = self.theme(entity);
            let title = theme.title_font.filter(|_| style.look == UiLook::Title);
            font = title.or(theme.font).or(self.text.medium);
        }
        Voice {
            font: FontKey::of(fonts, font),
            size: text.map_or(24.0, |text| text.size),
        }
    }

    fn lay_out(&mut self, text: &str, voice: Voice, width: Option<f32>) -> Arc<Laid> {
        let fonts = self.world.resource::<Assets<Font>>();
        // A pixel more, because sizes are rounded.
        let width = width.map(|width| width * self.scale + 1.0);
        let size = voice.size * self.scale;
        self.text.lay_out_with(fonts, voice.font, text, size, width)
    }

    /// One line that is not wider than `width`: smaller if needed, and cut if
    /// that is not enough.
    fn fit(&mut self, text: &str, mut voice: Voice, width: f32) -> Arc<Laid> {
        let room = width * self.scale + 1.0;
        let laid = self.lay_out(text, voice, None);
        if laid.size.x <= room || width <= 0.0 {
            return laid;
        }
        voice.size *= (room / laid.size.x).max(SMALLEST_FIT);
        let laid = self.lay_out(text, voice, None);
        if laid.size.x <= room {
            return laid;
        }
        let letters: Vec<char> = text.chars().collect();
        let mut keep = letters.len() * room as usize / laid.size.x.max(1.0) as usize;
        loop {
            let cut: String = letters.iter().take(keep).collect();
            let laid = self.lay_out(&format!("{}…", cut.trim_end()), voice, None);
            if laid.size.x <= room || keep == 0 {
                return laid;
            }
            keep -= 1;
        }
    }

    fn boxed(&self, area: Area, opacity: f32) -> TextBox {
        TextBox {
            min: area.min * self.scale,
            size: area.size * self.scale,
            scale: self.scale,
            opacity,
        }
    }

    /// Draws an icon in the middle of an area.
    fn draw_icon(&mut self, icon: &UiIcon, color: Option<Vec4>, area: Area, opacity: f32) {
        let fonts = self.world.resource::<Assets<Font>>();
        let laid = self.text.lay_out_icon(fonts, icon, self.scale);
        let mut look = Look::from(icon);
        look.color = color.unwrap_or(look.color);
        let place = self.boxed(area, opacity);
        self.text.draw(&mut self.done.quads, &laid, &look, &place);
    }

    /// The icon and the text of an element, next to each other. `ink` replaces
    /// their colors.
    fn words(
        &mut self,
        entity: Entity,
        inside: Area,
        opacity: f32,
        wrapped: bool,
        ink: Option<Vec4>,
    ) {
        let (icon, text) = (self.icon(entity), self.text(entity));
        let one_line = self.look(entity).is_some_and(UiLook::is_control);
        let voice = self.voice(entity);
        let room = icon.map_or(0.0, |icon| icon.size + icon.gap);
        let words = text.map(|text| {
            let said = self.said(entity);
            let width = (inside.size.x - room).max(0.0);
            let laid = match one_line {
                true => self.fit(&said, voice, width),
                false => self.lay_out(&said, voice, wrapped.then_some(width)),
            };
            let mut look = Look::from(text);
            look.color = ink.unwrap_or(look.color);
            (laid, look)
        });
        let Some(icon) = icon else {
            if let Some((laid, look)) = words {
                let place = self.boxed(inside, opacity);
                self.text.draw(&mut self.done.quads, &laid, &look, &place);
            }
            return;
        };
        let square = Vec2::splat(icon.size);
        let size = words.as_ref().map(|(laid, _)| laid.size / self.scale);
        let whole = size.map_or(square, |size| {
            Vec2::new(room + size.x, size.y.max(icon.size))
        });
        let align = text.map_or(Vec2::splat(0.5), |text| text.align.fraction());
        let min = inside.min + (inside.size - whole) * align;
        let area = Area {
            min: min + Vec2::new(0.0, (whole.y - icon.size) * 0.5),
            size: square,
        };
        self.draw_icon(icon, ink, area, opacity);
        if let (Some((laid, look)), Some(size)) = (words, size) {
            let area = Area {
                min: min + Vec2::new(whole.x - size.x, (whole.y - size.y) * 0.5),
                size,
            };
            let place = self.boxed(area, opacity);
            self.text.draw(&mut self.done.quads, &laid, &look, &place);
        }
    }

    /// How far a button or slider is in each of its states.
    fn motion(&self, entity: Entity) -> Motion {
        if let Some(motion) = self.state.motions.get(&entity) {
            return *motion;
        }
        // Nothing moves in a scene that does not run.
        self.state.wanted_motion(self.world, entity)
    }

    /// Draws an element with everything inside. `wrapped` is whether its width
    /// was decided for it.
    fn place(&mut self, entity: Entity, mut area: Area, around: Around<'a>, wrapped: bool) {
        let element = self.element(entity);
        let presence = eased(self.presence(entity, &element));
        let there = element.visible && !self.state.hidden.contains(&entity);
        if let Some(fade) = self.world.get::<UiFade>(entity) {
            area.min += fade.from * (1.0 - presence);
        }
        let mut inner = around;
        inner.opacity *= element.opacity.clamp(0.0, 1.0) * presence;
        inner.leaving |= !there;
        if let Some(theme) = self.world.get::<UiTheme>(entity) {
            inner.theme = theme;
        }
        let theme = inner.theme;
        let button = self.world.get::<UiButton>(entity).copied();
        if button.is_some_and(|button| !button.enabled) && !around.disabled {
            inner.opacity *= DISABLED;
            inner.disabled = true;
        }
        let opacity = inner.opacity;
        let style = self.style(entity);
        let bar = self.world.get::<UiBar>(entity).copied();
        if button.is_some() || bar.is_some_and(|bar| bar.slider) {
            inner.motion = self.motion(entity);
        }
        match style.map_or(Showing::Own, |style| style.showing) {
            Showing::Own => {}
            Showing::Hovered => inner.motion.hover = 1.0,
            Showing::Pressed => {
                inner.motion.hover = 1.0;
                inner.motion.press = 1.0;
            }
            Showing::Chosen => inner.motion.focus = 1.0,
        }
        let motion = inner.motion;

        let window = self.world.get::<UiWindow>(entity).copied();
        if let Some(window) = window.filter(|window| window.blocks) {
            self.block(entity, &window, &inner);
        }

        let pixels = area.scaled(self.scale);
        let panel = self.world.get::<UiPanel>(entity).copied();
        let look = style.map(|style| style.look);
        let boxed = panel.is_some() || look.is_some_and(is_box);
        let explains = self.world.get::<UiHint>(entity).is_some();
        self.done.placed.push(Placed {
            entity,
            area: pixels,
            solid: opacity > 0.0
                && !inner.leaving
                && (boxed || explains || button.is_some() || bar.is_some() || window.is_some())
                || (!inner.leaving && self.world.get::<UiScroll>(entity).is_some()),
            clip: None,
            shade: false,
        });

        // The box, from the theme or from the panel.
        let mut paint = style.map(|style| self.paint(&style, panel.as_ref(), theme, &motion));
        if let Some(paint) = &mut paint {
            if button.is_some_and(|button| !button.enabled) {
                paint.fade_out(look.unwrap_or_default(), theme);
            }
        }
        // A mark is a dot, unless it has an icon.
        let mark = self.icon(entity).filter(|_| look == Some(UiLook::Mark));
        if let (Some(paint), Some(_)) = (&mut paint, mark) {
            paint.fill = Vec4::ZERO;
        }
        let corner = match &paint {
            Some(paint) => paint.corner,
            None => panel.map_or(0.0, |panel| panel.corner),
        };
        let mut face = area;
        let mut inside = area.shrunk(element.padding);
        match (&paint, &panel) {
            (Some(paint), panel) => {
                // A mark is only there when it is on.
                if look == Some(UiLook::Mark) {
                    inner.opacity *= motion.on;
                }
                let depth = paint.depth.min(area.size.y * 0.25);
                face.size.y -= depth;
                face.min.y += depth * motion.press;
                inside = face.shrunk(element.padding);
                let shown = match look {
                    // The rest of the area makes it easier to hit.
                    Some(UiLook::Slider) => inside,
                    _ => face,
                };
                if depth > 0.0 {
                    let side = Area {
                        min: area.min + Vec2::new(0.0, depth),
                        size: face.size,
                    };
                    let side = side.scaled(self.scale);
                    self.quad(OverlayQuad {
                        min: side.min,
                        size: side.size,
                        color: faded(paint.side, opacity),
                        corner: corner * self.scale,
                        ..Default::default()
                    });
                }
                let picture = panel.filter(|panel| panel.image.is_some());
                self.painted(paint, shown, inner.opacity);
                if let Some(panel) = picture {
                    self.panel(
                        &UiPanel { corner, ..panel },
                        face.scaled(self.scale),
                        opacity,
                    );
                }
            }
            (None, Some(panel)) => self.panel(panel, pixels, opacity),
            (None, None) => {}
        }
        let opacity = inner.opacity;
        if look == Some(UiLook::Tab) && motion.on > 0.0 {
            self.underline(face, theme, motion.on, opacity);
        }
        if let Some(bar) = &bar {
            match look {
                Some(look) if style.is_some_and(|style| style.colors) => {
                    self.themed_bar(entity, look, bar, inside, theme, &motion, opacity);
                }
                _ => self.bar(bar, inside, corner - element.padding.max_element(), opacity),
            }
        }
        if let Some(button) = button.filter(|button| button.enabled && style.is_none()) {
            let color = if self.state.is_held(entity) {
                Some(button.pressed_color)
            } else if self.state.hovered == Some(entity) || self.state.focused == Some(entity) {
                Some(button.hover_color)
            } else {
                None
            };
            if let Some(color) = color {
                self.quad(OverlayQuad {
                    min: pixels.min,
                    size: pixels.size,
                    color: faded(color, opacity),
                    corner: corner * self.scale,
                    ..Default::default()
                });
            }
        }

        // Its words. Those inside of a button have the color of the button's.
        let own = style.filter(|style| style.colors).and(paint);
        let ink = own.map(|paint| match look {
            Some(UiLook::Text) => around.ink.unwrap_or(paint.ink),
            _ => paint.ink,
        });
        if look.is_some_and(UiLook::is_control) {
            inner.ink = ink;
        }
        let wrapped = wrapped || element.size.x != 0.0 || element.fill.x != 0.0;
        if self.world.get::<UiField>(entity).is_some() {
            let ink = ink.unwrap_or_else(|| self.own_ink(entity));
            self.field(entity, inside, ink, theme, opacity);
        } else if let Some(choice) = self.world.get::<UiChoice>(entity) {
            let ink = ink.unwrap_or_else(|| self.own_ink(entity));
            let inside = self.arrows(entity, choice, inside, ink, opacity);
            self.words(entity, inside, opacity, wrapped, Some(ink));
        } else if let Some(icon) = mark {
            // Thicker than others, because it is so small.
            let ink = ink.unwrap_or(icon.color);
            let thick = UiIcon {
                outline: 1.1,
                outline_color: ink,
                ..icon.clone()
            };
            let place = Area {
                min: inside.center() - icon.size * 0.5,
                size: Vec2::splat(icon.size),
            };
            self.draw_icon(&thick, Some(ink), place, opacity);
        } else {
            self.words(entity, inside, opacity, wrapped, ink);
        }

        match self.world.get::<UiScroll>(entity).copied() {
            Some(scroll) => self.scrolled(entity, &scroll, inside, face, &inner),
            None => self.inside(entity, inside, &inner),
        }

        // The line around what was chosen with keys.
        let chosen = match (style, button, bar) {
            (Some(_), ..) => theme.text,
            (None, Some(button), _) => button.focus_color,
            (None, None, Some(bar)) => bar.focus_color,
            _ => Vec4::ONE,
        };
        let focus = match style {
            Some(_) if button.is_some() || bar.is_some() => motion.focus,
            _ => (self.state.focused == Some(entity)) as u8 as f32,
        };
        if focus > 0.0 && chosen.w > 0.0 {
            let line = (3.0 * self.scale).round().max(1.0);
            // Lists would cut a line that is outside of their rows.
            let away = match look {
                Some(UiLook::Item | UiLook::Tab) => 0.0,
                _ => line * 2.0,
            };
            let (mut framed, mut corner) = (pixels, corner);
            if look == Some(UiLook::Tab) {
                // The line below the tab that is on stays.
                framed.size.y -= 8.0 * self.scale;
                corner = theme.corner * 0.6;
            }
            let corner = match corner > 0.0 || style.is_none() {
                true => corner.min(area.size.min_element() * 0.5) * self.scale + away,
                false => 0.0,
            };
            self.quad(OverlayQuad {
                min: framed.min - away,
                size: framed.size + away * 2.0,
                color: Vec4::ZERO,
                corner,
                border: line,
                border_color: faded(chosen, opacity * focus),
                ..Default::default()
            });
        }
    }

    fn own_ink(&self, entity: Entity) -> Vec4 {
        let text = self.world.get::<UiText>(entity);
        text.map_or(Vec4::ONE, |text| text.color)
    }

    fn paint(
        &self,
        style: &UiStyle,
        panel: Option<&UiPanel>,
        theme: &UiTheme,
        motion: &Motion,
    ) -> Paint {
        let mut paint = theme.paint(style.look, motion);
        if !style.colors {
            let panel = panel.copied();
            paint.fill = panel.map_or(Vec4::ZERO, |panel| panel.color);
            paint.line = panel.map_or(Vec4::ZERO, |panel| panel.border_color);
        }
        if !style.corners {
            paint.corner = panel.map_or(paint.corner, |panel| panel.corner);
            paint.border = panel.map_or(paint.border, |panel| panel.border);
        }
        paint
    }

    fn painted(&mut self, paint: &Paint, area: Area, opacity: f32) {
        let pixels = area.scaled(self.scale);
        let corner = paint.corner * self.scale;
        if paint.shadow > 0.0 {
            self.quad(OverlayQuad {
                min: pixels.min + Vec2::new(0.0, paint.shadow * 0.22 * self.scale),
                size: pixels.size,
                color: Vec4::new(0.0, 0.0, 0.0, 0.5 * opacity),
                corner: corner + paint.shadow * 0.25 * self.scale,
                soft: paint.shadow * self.scale,
                ..Default::default()
            });
        }
        let border = match paint.border > 0.0 && paint.line.w > 0.0 {
            true => (paint.border * self.scale).max(1.0),
            false => 0.0,
        };
        if paint.fill.w > 0.0 || border > 0.0 {
            self.quad(OverlayQuad {
                min: pixels.min,
                size: pixels.size,
                color: faded(paint.fill, opacity),
                corner,
                border,
                border_color: faded(paint.line, opacity),
                ..Default::default()
            });
        }
    }

    /// Puts something between a window and everything behind it.
    fn block(&mut self, entity: Entity, window: &UiWindow, inner: &Around) {
        let whole = Area {
            min: Vec2::ZERO,
            size: self.screen * self.scale,
        };
        self.quad(OverlayQuad {
            size: whole.size,
            color: faded(window.shade, inner.opacity),
            ..Default::default()
        });
        if !inner.leaving {
            self.done.blocked = self.done.placed.len();
            self.done.placed.push(Placed {
                entity,
                area: whole,
                solid: true,
                clip: None,
                shade: true,
            });
        }
    }

    fn underline(&mut self, face: Area, theme: &UiTheme, on: f32, opacity: f32) {
        let size = Vec2::new(face.size.x * (0.4 + 0.6 * on), 4.0);
        let line = Area {
            min: Vec2::new(face.center().x - size.x * 0.5, face.max().y - size.y),
            size,
        };
        let line = line.scaled(self.scale);
        self.quad(OverlayQuad {
            min: line.min,
            size: line.size,
            color: faded(theme.accent, opacity * on),
            corner: if theme.corner > 0.0 { line.size.y } else { 0.0 },
            ..Default::default()
        });
    }

    /// The arrows of a choice. Returns the room that is left between them.
    fn arrows(
        &mut self,
        entity: Entity,
        choice: &UiChoice,
        inside: Area,
        ink: Vec4,
        opacity: f32,
    ) -> Area {
        let size = self.voice(entity).size * ARROW;
        let open = self.state.popup_of(entity).is_some();
        let gap = 8.0;
        let mut arrow = |name: &str, right: bool| {
            let icon = UiIcon {
                name: name.into(),
                filled: !choice.list,
                size,
                ..Default::default()
            };
            let x = match right {
                true => inside.max().x - size,
                false => inside.min.x,
            };
            let area = Area {
                min: Vec2::new(x, inside.center().y - size * 0.5),
                size: Vec2::splat(size),
            };
            self.draw_icon(&icon, Some(ink), area, opacity);
        };
        if choice.list {
            arrow(if open { "caret-up" } else { "caret-down" }, true);
            return Area {
                size: inside.size - Vec2::new(size + gap, 0.0),
                ..inside
            };
        }
        arrow("caret-left", false);
        arrow("caret-right", true);
        inside.shrunk(Vec2::new(size + gap, 0.0))
    }

    /// The text of a field, with what is selected and where the player writes.
    fn field(&mut self, entity: Entity, inside: Area, ink: Vec4, theme: &UiTheme, opacity: f32) {
        let Some(field) = self.world.get::<UiField>(entity) else {
            return;
        };
        let editing = self.state.editing.as_ref();
        let editing = editing.filter(|editing| editing.entity == entity);
        let voice = self.voice(entity);
        let real = self.said(entity);
        // Dots have other places than the letters they stand for.
        const DOT: char = '•';
        let shown = match field.kind {
            FieldKind::Secret => real.chars().map(|_| DOT).collect(),
            _ => real.clone(),
        };
        let mut inside = inside;
        if let Some(icon) = self.icon(entity) {
            let area = Area {
                min: Vec2::new(inside.min.x, inside.center().y - icon.size * 0.5),
                size: Vec2::splat(icon.size),
            };
            self.draw_icon(icon, Some(theme.note), area, opacity);
            let room = icon.size + icon.gap;
            inside.min.x += room;
            inside.size.x = (inside.size.x - room).max(0.0);
        }
        let pixels = inside.scaled(self.scale);
        let laid = self.lay_out(&shown, voice, None);
        let places = laid.stops(&shown);
        let stops = real.char_indices().map(|(at, _)| at).chain([real.len()]);
        let mut stops: Vec<(usize, f32)> = stops
            .zip(&places)
            .map(|(at, (_, place))| (at, *place))
            .collect();
        let find = |at: usize| {
            let found = stops.iter().rev().find(|(stop, _)| *stop <= at);
            found.map_or(0.0, |(_, place)| *place)
        };

        // Where the player writes always stays in view.
        let caret = editing.map_or(0.0, |editing| find(editing.to));
        let least = (laid.size.x - pixels.size.x + CARET * self.scale * 2.0).max(0.0);
        let mut shift = editing.map_or(0.0, |editing| editing.shift);
        let edge = (pixels.size.x * 0.1).min(24.0 * self.scale);
        shift = shift
            .min(caret - edge)
            .max(caret - pixels.size.x + edge)
            .clamp(0.0, least);
        if editing.is_some() {
            self.done.shift = shift;
        }
        let start = pixels.min.x - shift;
        let line = voice.size * 1.25 * self.scale;
        let top = pixels.center().y - line * 0.5;

        let first = self.done.quads.len();
        if let Some(editing) = editing {
            let (from, to) = (find(editing.from), find(editing.to));
            if from != to {
                self.quad(OverlayQuad {
                    min: Vec2::new(start + from.min(to), top).round(),
                    size: Vec2::new((to - from).abs(), line).round(),
                    color: faded(theme.accent, 0.45 * opacity),
                    ..Default::default()
                });
            }
        }
        let mut place = TextBox {
            min: Vec2::new(start, pixels.min.y),
            size: Vec2::new(laid.size.x, pixels.size.y),
            scale: self.scale,
            opacity,
        };
        let mut look = Look {
            color: ink,
            own: Vec::new(),
            align: Vec2::new(0.0, 0.5),
            outline: 0.0,
            outline_color: Vec4::ZERO,
        };
        if real.is_empty() {
            let hint = self.fit(&field.hint, voice, inside.size.x);
            look.color = theme.note;
            place.size.x = hint.size.x;
            self.text.draw(&mut self.done.quads, &hint, &look, &place);
        } else {
            self.text.draw(&mut self.done.quads, &laid, &look, &place);
        }
        if let Some(editing) = editing {
            if editing.caret_shows() {
                self.quad(OverlayQuad {
                    min: Vec2::new(start + caret, top).round(),
                    size: Vec2::new((CARET * self.scale).round().max(1.0), line.round()),
                    color: faded(theme.accent, opacity),
                    ..Default::default()
                });
            }
        }
        // Letters may reach a little beyond the line.
        let clip = Area {
            min: pixels.min - Vec2::new(1.0, line),
            size: pixels.size + Vec2::new(2.0, line * 2.0),
        };
        clip_quads(&mut self.done.quads, first, clip);

        if editing.is_some_and(|editing| editing.with_pad) {
            // Up and down on a gamepad go through the letters.
            let size = voice.size * 0.8;
            for (name, y) in [
                ("caret-up", inside.min.y - size * 0.62),
                ("caret-down", inside.max().y - size * 0.38),
            ] {
                let icon = UiIcon {
                    name: name.into(),
                    filled: true,
                    size,
                    ..Default::default()
                };
                let before = stops.iter().rev().find(|(_, place)| *place < caret);
                let before = before.map_or(caret, |(_, place)| (place + caret) * 0.5);
                let area = Area {
                    min: Vec2::new((start + before) / self.scale - size * 0.5, y),
                    size: Vec2::splat(size),
                };
                self.draw_icon(&icon, Some(theme.accent), area, opacity);
            }
        }
        for (_, place) in &mut stops {
            *place += start;
        }
        self.done.written.push(Written { entity, stops });
    }

    /// Places what is inside of an element.
    fn inside(&mut self, entity: Entity, inside: Area, inner: &Around<'a>) {
        let children = self.children(entity);
        if let Some(list) = self.world.get::<UiList>(entity).copied() {
            self.list(&list, children, inside, inner, None);
        } else {
            for child in children {
                self.anchored(child, inside, inner);
            }
        }
    }

    /// Places what is inside of an element that shows only a part of it.
    fn scrolled(
        &mut self,
        entity: Entity,
        scroll: &UiScroll,
        inside: Area,
        face: Area,
        inner: &Around<'a>,
    ) {
        let children = self.children(entity);
        let list = self.world.get::<UiList>(entity).copied();
        let axis = match scroll.direction {
            Direction::Down => 1,
            Direction::Right => 0,
        };
        let length = match &list {
            Some(list) => self.listed(list, &children, inside.size)[axis],
            None => children.iter().fold(0.0_f32, |length, &child| {
                let end = self.element(child).position + self.size(child, inside.size, None);
                length.max(end[axis])
            }),
        };
        let room = inside.size[axis];
        // What sticks out by less than a pixel cannot be seen, and nobody means to scroll it.
        let most = match (length - room) * self.scale >= 1.0 {
            true => length - room,
            false => 0.0,
        };
        let position = scroll.position.clamp(0.0, most);
        let mut whole = inside;
        whole.min[axis] -= position;
        whole.size[axis] = length.max(room);

        let first = (self.done.quads.len(), self.done.placed.len());
        match &list {
            Some(list) => self.list(list, children, whole, inner, Some(inside)),
            None => {
                for child in children {
                    self.anchored(child, whole, inner);
                }
            }
        }
        // Nothing of it is seen outside. Lines around its rows may be a little.
        let mut view = face;
        view.min[axis] = inside.min[axis];
        view.size[axis] = room;
        let line = (inside.min[axis] - face.min[axis]).clamp(0.0, LINE_AROUND);
        let mut cut = view;
        cut.min[axis] -= line;
        cut.size[axis] += line * 2.0;
        clip_quads(&mut self.done.quads, first.0, cut.scaled(self.scale));
        let view = view.scaled(self.scale);
        for placed in &mut self.done.placed[first.1..] {
            placed.clip = Some(placed.clip.map_or(view, |clip| clip.common(&view)));
        }

        let mut thumb = None;
        if scroll.bar && most > 0.0 && room > 0.0 {
            let long = (room * room / length).max(SCROLL_BAR_SHORTEST).min(room);
            let across = 1 - axis;
            let mut area = Area::default();
            area.size[axis] = long;
            area.size[across] = SCROLL_BAR;
            area.min[axis] = inside.min[axis] + (room - long) * position / most;
            area.min[across] = face.max()[across] - SCROLL_BAR - 5.0;
            let held = self.state.drags_bar(entity);
            let part = match (held, self.state.scroll_hovered == Some(entity)) {
                (true, _) => 0.85,
                (false, true) => 0.55,
                (false, false) => 0.32,
            };
            let pixels = area.scaled(self.scale);
            self.quad(OverlayQuad {
                min: pixels.min,
                size: pixels.size,
                color: faded(inner.theme.text, part * inner.opacity),
                corner: match inner.theme.corner > 0.0 {
                    true => pixels.size.min_element() * 0.5,
                    false => 0.0,
                },
                ..Default::default()
            });
            thumb = Some(pixels);
        }
        if !inner.leaving {
            self.done.scrolled.push(Scrolled {
                entity,
                view,
                most: most * self.scale,
                thumb,
                direction: scroll.direction,
            });
        }
    }

    fn anchored(&mut self, entity: Entity, around: Area, inner: &Around<'a>) {
        let element = self.element(entity);
        let size = self.size(entity, around.size, None);
        let free = around.size - size;
        let mut anchor = element.anchor.fraction();
        if self.look(entity) == Some(UiLook::Knob) {
            anchor.x = inner.motion.on;
        }
        let min = around.min + free * anchor + element.position;
        self.place(entity, Area { min, size }, *inner, false);
    }

    /// `view` is what is seen of the list, if that is not all.
    fn list(
        &mut self,
        list: &UiList,
        children: Vec<Entity>,
        around: Area,
        inner: &Around<'a>,
        view: Option<Area>,
    ) {
        let across = match list.align {
            Align::Start | Align::Stretch => 0.0,
            Align::Center => 0.5,
            Align::End => 1.0,
        };
        if wraps(list) {
            let sizes = children.iter();
            let sizes = sizes.map(|&child| self.size(child, around.size, None));
            let sizes: Vec<Vec2> = sizes.collect();
            let mut next = around.min;
            for row in rows(&sizes, list.gap, around.size.x) {
                let high = highest(&sizes[row.clone()]);
                for index in row {
                    let (child, mut size) = (children[index], sizes[index]);
                    if list.align == Align::Stretch {
                        size.y = high;
                    }
                    let min = next + Vec2::new(0.0, (high - size.y) * across);
                    next.x += size.x + list.gap;
                    let min = min + self.element(child).position;
                    if is_near(view, min, size) {
                        self.place(child, Area { min, size }, *inner, false);
                    }
                }
                next = Vec2::new(around.min.x, next.y + high + list.gap);
            }
            return;
        }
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
            if is_near(view, min, size) {
                self.place(child, Area { min, size }, *inner, width.is_some());
            }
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
            self.quad(quad);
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
                self.quad(OverlayQuad {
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

    /// A part of a bar from its left end, in one color.
    fn fill(&mut self, inside: Area, value: f32, corner: f32, color: Vec4) {
        let mut area = inside;
        area.size.x *= value.clamp(0.0, 1.0);
        let filled = area.scaled(self.scale);
        if filled.size.x > 0.0 && color.w > 0.0 {
            self.quad(OverlayQuad {
                min: filled.min,
                size: filled.size,
                color,
                corner: corner.max(0.0) * self.scale,
                ..Default::default()
            });
        }
    }

    fn bar(&mut self, bar: &UiBar, inside: Area, corner: f32, opacity: f32) {
        let value = bar.value.clamp(0.0, 1.0);
        self.fill(inside, value, corner, faded(bar.color, opacity));
        if bar.slider && bar.knob_color.w > 0.0 {
            let size = Vec2::splat(inside.size.y * 1.5);
            let min = inside.min + inside.size * Vec2::new(value, 0.5) - size * 0.5;
            let knob = Area { min, size }.scaled(self.scale);
            self.quad(OverlayQuad {
                min: knob.min,
                size: knob.size,
                color: faded(bar.knob_color, opacity),
                corner: knob.size.x,
                ..Default::default()
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn themed_bar(
        &mut self,
        entity: Entity,
        look: UiLook,
        bar: &UiBar,
        inside: Area,
        theme: &UiTheme,
        motion: &Motion,
        opacity: f32,
    ) {
        let real = bar.value.clamp(0.0, 1.0);
        let (value, lost) = match self.state.levels.get(&entity) {
            Some(level) if !bar.slider => (level.shown, level.lost),
            _ => (real, real),
        };
        let (color, trail) = theme.bar(look, value);
        let corner = theme.corner_of(look);
        if lost > value {
            self.fill(inside, lost, corner, faded(trail, opacity));
        }
        self.fill(inside, value, corner, faded(color, opacity));
        if !bar.slider {
            return;
        }
        let size = (inside.size.y * 2.4).max(26.0);
        let center = inside.min + inside.size * Vec2::new(value, 0.5);
        let mut knob = |size: f32, color: Vec4, border: f32, line: Vec4| {
            let area = Area {
                min: center - size * 0.5,
                size: Vec2::splat(size),
            };
            let area = area.scaled(self.scale);
            self.quad(OverlayQuad {
                min: area.min,
                size: area.size,
                color,
                corner: match corner > 0.0 {
                    true => area.size.x,
                    false => 0.0,
                },
                border: border * self.scale,
                border_color: line,
                ..Default::default()
            });
        };
        let glow = motion.hover.max(motion.focus) * 0.2 + motion.press * 0.18;
        if glow > 0.0 {
            knob(
                size * 1.55,
                faded(theme.accent, glow * opacity),
                0.0,
                Vec4::ZERO,
            );
        }
        let line = faded(ink_on(theme.accent), opacity);
        knob(size, faded(theme.accent, opacity), 3.0, line);
    }

    /// An open list next to the button it belongs to.
    fn popup(&mut self, entity: Entity, owner: Entity, base: Around<'a>) {
        let placed = self.done.placed.iter();
        let mut placed = placed.filter(|placed| placed.entity == owner && !placed.shade);
        let Some(owner) = placed.next().map(|placed| placed.area) else {
            return;
        };
        let (low, high) = (owner.min / self.scale, owner.max() / self.scale);
        let mut size = self.size(entity, self.screen, None);
        size.x = size.x.max(high.x - low.x).min(self.screen.x);
        let (above, below) = (low.y - POPUP_GAP, self.screen.y - high.y - POPUP_GAP);
        size.y = size.y.min(self.screen.y * POPUP_MOST);
        let down = below >= size.y || below >= above;
        size.y = size.y.min(if down { below } else { above } - POPUP_GAP);
        let y = match down {
            true => high.y + POPUP_GAP,
            false => low.y - POPUP_GAP - size.y,
        };
        let min = Vec2::new(low.x.min(self.screen.x - size.x).max(0.0), y);
        self.place(entity, Area { min, size }, base, true);
    }

    /// The bubble that explains an element.
    fn hint(&mut self, entity: Entity, part: f32) {
        let Some(hint) = self.world.get::<UiHint>(entity) else {
            return;
        };
        let placed = self.done.placed.iter();
        let mut placed = placed.filter(|placed| placed.entity == entity && !placed.shade);
        let Some(owner) = placed.next().map(|placed| placed.area) else {
            return;
        };
        if hint.text.trim().is_empty() {
            return;
        }
        let theme = self.theme(entity);
        let fonts = self.world.resource::<Assets<Font>>();
        let voice = Voice {
            font: FontKey::of(fonts, theme.font.or(self.text.medium)),
            size: HINT_SIZE,
        };
        let edge = Vec2::new(14.0, 10.0);
        let width = HINT_WIDTH.min(self.screen.x - 40.0);
        let laid = self.lay_out(&hint.text, voice, Some(width));
        let size = (laid.size / self.scale).ceil() + edge * 2.0;
        let (low, high) = (owner.min / self.scale, owner.max() / self.scale);
        let gap = 10.0;
        let y = match low.y - gap - size.y >= 6.0 {
            true => low.y - gap - size.y + (1.0 - part) * 5.0,
            false => high.y + gap - (1.0 - part) * 5.0,
        };
        let x = (low.x + high.x - size.x) * 0.5;
        let most = (self.screen.x - size.x - 6.0).max(6.0);
        let area = Area {
            min: Vec2::new(x.clamp(6.0, most), y),
            size,
        };
        let paint = Paint {
            fill: theme.text.with_w(1.0),
            corner: theme.corner * 0.7,
            shadow: theme.shadow * 0.4,
            ..Default::default()
        };
        self.painted(&paint, area, part);
        let look = Look {
            color: theme.surface.with_w(1.0),
            own: Vec::new(),
            align: Vec2::splat(0.5),
            outline: 0.0,
            outline_color: Vec4::ZERO,
        };
        let place = self.boxed(area.shrunk(edge), part);
        self.text.draw(&mut self.done.quads, &laid, &look, &place);
    }
}

/// Leaves out everything outside of an area.
fn clip_quads(quads: &mut Vec<OverlayQuad>, first: usize, clip: Area) {
    let (low, high) = (clip.min, clip.max());
    let mut kept = first;
    for index in first..quads.len() {
        let mut quad = quads[index];
        let edge = quad.soft * 0.5;
        let seen =
            (quad.min + quad.size + edge).cmpgt(low).all() && (quad.min - edge).cmplt(high).all();
        if seen {
            let all = quad.clip;
            quad.clip = Vec4::new(
                all.x.max(low.x),
                all.y.max(low.y),
                all.z.min(high.x),
                all.w.min(high.y),
            );
            quads[kept] = quad;
            kept += 1;
        }
    }
    quads.truncate(kept);
}

/// Whether a look comes with a box around it, which clicks do not go through.
fn is_box(look: UiLook) -> bool {
    !matches!(
        look,
        UiLook::Text | UiLook::Title | UiLook::Note | UiLook::Mark | UiLook::Knob
    )
}

/// Whether a list decides how wide its content is.
fn wraps(list: &UiList) -> bool {
    list.wrap && list.direction == Direction::Right
}

/// Which elements share a row of this width.
fn rows(sizes: &[Vec2], gap: f32, room: f32) -> Vec<std::ops::Range<usize>> {
    let mut rows = Vec::new();
    let (mut start, mut wide) = (0, 0.0);
    for (index, size) in sizes.iter().enumerate() {
        // A little too wide is only a rounding error.
        if index > start && wide + size.x > room + 0.5 {
            rows.push(start..index);
            (start, wide) = (index, 0.0);
        }
        wide += size.x + gap;
    }
    if start < sizes.len() {
        rows.push(start..sizes.len());
    }
    rows
}

fn highest(sizes: &[Vec2]) -> f32 {
    sizes.iter().fold(0.0, |high, size| size.y.max(high))
}

/// Long lists cost little, because most of them is far away from what is seen.
fn is_near(view: Option<Area>, min: Vec2, size: Vec2) -> bool {
    view.is_none_or(|view| {
        let low = (min + size).cmpgt(view.min - BEYOND).all();
        low && min.cmplt(view.max() + BEYOND).all()
    })
}

fn stretches(list: &UiList) -> bool {
    list.align == Align::Stretch && list.direction == Direction::Down
}

/// The theme that counts for an element.
pub fn theme_of(world: &World, mut entity: Entity) -> &UiTheme {
    loop {
        if let Some(theme) = world.get::<UiTheme>(entity) {
            return theme;
        }
        match world.get::<ChildOf>(entity) {
            Some(parent) => entity = parent.parent(),
            None => return &world.resource::<GameTheme>().0,
        }
    }
}

/// Finds the object with a name that is closest to another one: inside of what
/// both belong to.
pub(crate) struct Names(HashMap<String, Vec<Entity>>);

impl Names {
    /// Only knows the names that are asked for.
    pub fn of(world: &mut World, wanted: &HashSet<String>) -> Self {
        let mut known: HashMap<String, Vec<Entity>> = HashMap::new();
        if !wanted.is_empty() {
            for (entity, name) in world.query::<(Entity, &Name)>().iter(world) {
                if wanted.contains(name.as_str()) {
                    known.entry(name.to_string()).or_default().push(entity);
                }
            }
        }
        Self(known)
    }

    pub fn closest(&self, world: &World, from: Entity, name: &str) -> Option<Entity> {
        let up = |entity: Entity| {
            std::iter::successors(Some(entity), |&entity| {
                world.get::<ChildOf>(entity).map(ChildOf::parent)
            })
        };
        let above: Vec<Entity> = up(from).collect();
        let far = |&&entity: &&Entity| {
            let common = up(entity).find_map(|entity| above.iter().position(|a| *a == entity));
            // A window is meant rather than another button that leads to it.
            let button = world.get::<UiButton>(entity).is_some();
            (common.unwrap_or(usize::MAX), button)
        };
        let all = self.0.get(name)?.iter();
        all.filter(|entity| **entity != from)
            .min_by_key(far)
            .copied()
    }
}

/// What is not there because the switch or tab that shows it is off.
pub(crate) fn hidden_by_toggles(world: &mut World) -> HashSet<Entity> {
    let toggles: Vec<(Entity, bool, String)> = world
        .query::<(Entity, &UiToggle)>()
        .iter(world)
        .filter(|(_, toggle)| !toggle.shows.is_empty())
        .map(|(entity, toggle)| (entity, toggle.on, toggle.shows.clone()))
        .collect();
    let wanted = toggles.iter().map(|(.., name)| name.clone()).collect();
    let names = Names::of(world, &wanted);
    let mut shown = HashSet::new();
    let mut hidden = HashSet::new();
    for (entity, on, name) in toggles {
        if let Some(found) = names.closest(world, entity, &name) {
            match on {
                true => shown.insert(found),
                false => hidden.insert(found),
            };
        }
    }
    // Two tabs can share a page.
    hidden.retain(|entity| !shown.contains(entity));
    hidden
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
    let hidden = hidden_by_toggles(world);
    world.resource_mut::<UiState>().hidden = hidden;
    let mut roots: Vec<(i32, Created, Entity)> = world
        .query_filtered::<(Entity, &UiElement, &Created, Option<&ChildOf>), Without<Popup>>()
        .iter(world)
        .filter(|(.., parent)| {
            parent.is_none_or(|parent| world.get::<UiElement>(parent.parent()).is_none())
        })
        .map(|(entity, element, created, _)| (element.order, *created, entity))
        .collect();
    roots.sort_unstable();
    let popups: Vec<(Entity, Entity)> = world
        .query::<(Entity, &Popup)>()
        .iter(world)
        .map(|(entity, popup)| (entity, popup.owner))
        .collect();

    // The list of the last picture has room for this one already. Letters are many,
    // and a new list would have to grow again each time.
    let mut quads = std::mem::take(&mut world.resource_mut::<Overlay>().0);
    world.resource_scope(|world, mut text: Mut<Text>| {
        text.begin();
        let mut attempt = 0;
        let done = loop {
            attempt += 1;
            quads.clear();
            let state = world.resource::<UiState>();
            let mut layout = Layout {
                world,
                state,
                text: &mut text,
                scale,
                screen: screen / scale,
                done: Arranged {
                    quads: std::mem::take(&mut quads),
                    ..Default::default()
                },
            };
            for &(_, _, entity) in &roots {
                let element = layout.element(entity);
                if layout.presence(entity, &element) <= 0.0 {
                    continue;
                }
                let mut around = Area {
                    min: Vec2::ZERO,
                    size: screen / scale,
                };
                if element.follow {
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
                let base = base(layout.theme(entity));
                layout.anchored(entity, around, &base);
            }
            for &(entity, owner) in &popups {
                let base = base(layout.theme(entity));
                layout.popup(entity, owner, base);
            }
            if let Some(hint) = state.hint.filter(|hint| hint.shown > 0.0) {
                layout.hint(hint.entity, eased(hint.shown));
            }
            let done = layout.done;
            if !text.overflow {
                break done;
            }
            if attempt == 4 {
                log::warn!("there is too much different text on screen to show all of it");
                text.overflow = false;
                break done;
            }
            quads = done.quads;
            text.grow();
        };
        text.finish(&mut world.resource_mut());
        world.resource_mut::<Overlay>().0 = done.quads;
        let mut state = world.resource_mut::<UiState>();
        state.placed = done.placed;
        state.scrolled = done.scrolled;
        state.written = done.written;
        state.blocked = done.blocked;
        if let Some(editing) = &mut state.editing {
            editing.shift = done.shift;
        }
    });
    tell_window(world);
}

fn base(theme: &UiTheme) -> Around<'_> {
    Around {
        opacity: 1.0,
        theme,
        motion: Motion::default(),
        ink: None,
        disabled: false,
        leaving: false,
    }
}

/// Tells the window where players can write, for the keyboards of phones.
fn tell_window(world: &mut World) {
    let state = world.resource::<UiState>();
    let field_of = |placed: &Placed| {
        let field = world.get::<UiField>(placed.entity)?;
        let button = world.get::<UiButton>(placed.entity)?;
        let area = match &placed.clip {
            Some(clip) => placed.area.common(clip),
            None => placed.area,
        };
        let usable = button.enabled && placed.solid && area.size.min_element() > 0.0;
        usable.then(|| WritingField {
            id: placed.entity.to_bits(),
            min: area.min,
            size: area.size,
            writes: field.kind.into(),
            ..Default::default()
        })
    };
    let usable = state.placed.get(state.blocked..).unwrap_or_default();
    let fields: Vec<WritingField> = usable.iter().filter_map(field_of).collect();
    let open = state.editing.as_ref().and_then(|editing| {
        let id = editing.entity.to_bits();
        let text = world.get::<UiText>(editing.entity)?;
        let mut field = fields.iter().find(|field| field.id == id)?.clone();
        field.text.clone_from(&text.text);
        (field.from, field.to) = (editing.from, editing.to);
        Some(field)
    });
    let mut writing = world.resource_mut::<Writing>();
    writing.fields = fields;
    writing.open = open;
}
