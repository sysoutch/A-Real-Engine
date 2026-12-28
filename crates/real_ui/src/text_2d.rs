//! Text in the world of a flat game, from a single word to whole pictures and
//! levels made of letters.
//!
//! Each letter becomes a sprite, so lights, layers and the order of drawing
//! work as for everything else. The letters are painted anew for the size they
//! have on screen, and placed on whole pixels, so they are always sharp.

use std::collections::HashMap;

use real_engine::prelude::*;

use crate::components::Anchor;
use crate::text::{Font, FontKey, Glyph, Text};

/// Pixels in the height of a line where they cannot be counted, because the
/// camera shows the world in perspective.
const USUAL_PIXELS: f32 = 48.0;
const FEWEST_PIXELS: f32 = 3.0;
const MOST_PIXELS: f32 = 320.0;
/// The height of a line next to the size of its letters, as in interfaces.
const LINE_HEIGHT: f32 = 1.25;
/// Letters in columns fill at most this part of their line.
const HIGHEST_LETTER: f32 = 0.86;
/// How far behind the letters their background is, in meters.
const BEHIND: f32 = 0.0004;
/// Letters that are not needed right now are kept, up to this many.
const SPARE: usize = 256;

/// Text in the world of a 2D game. [`Light2d`]s shine on it.
///
/// With `column`, every letter has a place of the same size, so rows of
/// letters can be a picture. `colors` and `palette` give each its color.
#[derive(Component, Debug, Clone, PartialEq)]
#[require(Transform)]
pub struct Text2d {
    pub text: String,
    /// How high a line is, in meters.
    pub size: f32,
    /// Linear color, multiplied with those of the palette.
    pub color: Vec4,
    /// Which color each letter has, laid out like `text`: `0` to `9` and then
    /// `a` to `z` stand for the colors of the palette. All others, and letters
    /// that have nothing here, get `color` alone.
    pub colors: String,
    pub palette: Vec<Vec4>,
    /// The engine's own if empty. `"monospace"` is good for pictures.
    pub font: Option<Handle<Font>>,
    /// The width of the place that every letter gets, next to the height of a
    /// line. 0.5 is usual for pictures made of letters. With 0, letters are
    /// as wide as the font wants, which is easier to read.
    pub column: f32,
    /// Where the object is within its text.
    pub anchor: Anchor,
    /// Hides what is behind the letters with this color. An alpha of 0 turns
    /// it off. Spaces never hide anything.
    pub backing: Vec4,
    /// How many lines one picture has, if the text holds several below each
    /// other. 0 shows all of it at once.
    pub rows: u32,
    /// Which of these pictures is shown, counted from 0.
    pub picture: u32,
    /// Shows the text from right to left, and brackets and slashes turned
    /// around, for figures that look to the other side.
    pub mirrored: bool,
    /// Keeps its colors, whatever lights there are.
    pub unlit: bool,
}

impl Default for Text2d {
    fn default() -> Self {
        Self {
            text: "Text".into(),
            size: 0.5,
            color: Vec4::ONE,
            colors: String::new(),
            palette: Vec::new(),
            font: None,
            column: 0.0,
            anchor: Anchor::Center,
            backing: Vec4::ZERO,
            rows: 0,
            picture: 0,
            mirrored: false,
            unlit: false,
        }
    }
}

impl Text2d {
    pub fn new(text: impl Into<String>, size: f32) -> Self {
        Self {
            text: text.into(),
            size,
            ..Self::default()
        }
    }

    /// The lines that are shown, and the first of them.
    fn shown(&self, lines: usize) -> std::ops::Range<usize> {
        if self.rows == 0 {
            return 0..lines;
        }
        let rows = self.rows as usize;
        let first = (self.picture as usize).saturating_mul(rows);
        first.min(lines)..first.saturating_add(rows).min(lines)
    }

    /// Pictures of one text have the same height, so that they stay in place.
    fn height(&self, shown: &std::ops::Range<usize>) -> usize {
        match self.rows {
            0 => shown.len(),
            rows => rows as usize,
        }
    }
}

/// The place of a color in the palette.
pub(crate) fn color_index(letter: char) -> Option<usize> {
    // Capital letters mean something else, so that there is room for more.
    letter
        .is_ascii_digit()
        .then(|| letter as usize - '0' as usize)
        .or_else(|| {
            let small = letter.is_ascii_lowercase();
            small.then(|| letter as usize - 'a' as usize + 10)
        })
}

/// What a letter looks like in a mirror, where there is one.
fn mirror(letter: char) -> char {
    const PAIRS: [(char, char); 5] = [('/', '\\'), ('(', ')'), ('[', ']'), ('{', '}'), ('<', '>')];
    for (one, other) in PAIRS {
        if letter == one {
            return other;
        } else if letter == other {
            return one;
        }
    }
    letter
}

/// A text taken apart, which is not done in every frame.
#[derive(Component, Debug, Default)]
pub(crate) struct Letters {
    /// The letters of each line and their colors.
    lines: Vec<Vec<(char, Vec4)>>,
    /// The size of the whole text and its middle, in meters.
    area: (Vec2, Vec2),
}

impl Letters {
    fn of(text: &Text2d) -> Self {
        let mut colors = text.colors.lines();
        let lines = text.text.lines().map(|line| {
            let mut keys = colors.next().unwrap_or_default().chars();
            let letters = line.chars().map(|letter| {
                let index = keys.next().and_then(color_index);
                let own = index.and_then(|index| text.palette.get(index));
                (letter, own.copied().unwrap_or(Vec4::ONE))
            });
            letters.collect()
        });
        Self {
            lines: lines.collect(),
            area: Default::default(),
        }
    }

    fn widest(&self) -> usize {
        self.lines.iter().map(Vec::len).max().unwrap_or(0)
    }
}

/// Everything that has to be the same for a letter to be painted only once.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct LetterKey {
    letter: char,
    font: FontKey,
    /// In a column of this many pixels, or 0.
    column: u32,
    size: u32,
}

/// Paints letters, and knows the sprites that show them.
#[derive(Resource)]
pub(crate) struct Writer {
    text: Text,
    /// From the top left of a letter's place to its picture.
    known: HashMap<LetterKey, Option<(Vec2, Glyph)>>,
    /// How wide "M" is next to the size of the letters.
    widths: HashMap<FontKey, f32>,
    sprites: Vec<Entity>,
}

impl Writer {
    pub fn new(images: &mut Assets<Image>) -> Self {
        Self {
            text: Text::new(images),
            known: HashMap::new(),
            widths: HashMap::new(),
            sprites: Vec::new(),
        }
    }

    fn width_of(&mut self, fonts: &Assets<Font>, font: FontKey) -> f32 {
        if let Some(width) = self.widths.get(&font) {
            return *width;
        }
        let laid = self.text.lay_out_with(fonts, font, "M", 100.0, None);
        let width = (laid.size.x / 100.0).max(0.1);
        self.widths.insert(font, width);
        width
    }

    /// A letter in a column, for lines that are `line` pixels high.
    fn letter(
        &mut self,
        fonts: &Assets<Font>,
        font: FontKey,
        letter: char,
        column: f32,
        line: f32,
    ) -> Option<(Vec2, Glyph)> {
        let key = LetterKey {
            letter,
            font,
            column: column.to_bits(),
            size: line.to_bits(),
        };
        if let Some(known) = self.known.get(&key) {
            return *known;
        }
        let size = (column / self.width_of(fonts, font)).min(line * HIGHEST_LETTER);
        let mut buffer = [0; 4];
        let text = letter.encode_utf8(&mut buffer);
        let laid = self.text.lay_out_with(fonts, font, text, size, None);
        let corner = Vec2::new(
            (column - laid.size.x) * 0.5,
            (line - size * LINE_HEIGHT) * 0.5,
        );
        let mut found = None;
        // The place is that of the picture's corner, so it is in whole pixels.
        let mut keep = |_: usize, _: usize, place: Vec2, glyph: Glyph| found = Some((place, glyph));
        self.text
            .each_aligned(&laid, 0.0, 0.0, corner.round(), &mut keep);
        if !self.text.overflow {
            self.known.insert(key, found);
        }
        found
    }

    fn make_room(&mut self) {
        self.text.grow();
        self.known.clear();
    }
}

/// How the world is seen, for texts that are looked at straight on.
#[derive(Clone, Copy)]
struct Grid {
    /// Pixels in a meter.
    pixels: f32,
    /// What is added to a place in pixels to come to a whole one.
    shift: Vec2,
    /// What the camera shows, in meters.
    low: Vec2,
    high: Vec2,
}

impl Grid {
    fn new(camera: &Camera, place: Mat4, screen: Vec2) -> Option<Self> {
        let Projection::Orthographic { height, .. } = camera.projection else {
            return None;
        };
        let straight = place.x_axis.truncate().abs_diff_eq(Vec3::X, 1e-4)
            && place.y_axis.truncate().abs_diff_eq(Vec3::Y, 1e-4);
        if !straight || height <= 0.0 || screen.min_element() < 1.0 {
            return None;
        }
        let pixels = screen.y / height;
        let middle = place.w_axis.truncate().truncate();
        let half = screen * 0.5 / pixels;
        // The left edge of the screen is a whole pixel.
        let edge = middle * pixels - screen * 0.5;
        Some(Self {
            pixels,
            shift: edge - edge.round(),
            low: middle - half,
            high: middle + half,
        })
    }

    /// A place in the world, in pixels, moved onto the closest pixel.
    fn snap(&self, place: Vec2) -> Vec2 {
        (place * self.pixels - self.shift).round() + self.shift
    }
}

/// One letter, or the color behind some.
struct Quad {
    /// Places a square of one meter.
    model: Mat4,
    color: Vec4,
    region: Vec4,
    picture: bool,
    unlit: bool,
}

/// Where the pixels of a text are in the world.
struct Paper {
    /// The top left corner of the text.
    corner: Vec3,
    /// To the right and down, one pixel each.
    right: Vec3,
    down: Vec3,
    unlit: bool,
}

impl Paper {
    fn quad(&self, min: Vec2, size: Vec2, color: Vec4, region: Option<Vec4>) -> Quad {
        let center = min + size * 0.5;
        let mut at = self.corner + self.right * center.x + self.down * center.y;
        if region.is_none() {
            at.z -= BEHIND;
        }
        Quad {
            model: Mat4::from_cols(
                (self.right * size.x).extend(0.0),
                (-self.down * size.y).extend(0.0),
                Vec4::Z,
                at.extend(1.0),
            ),
            color,
            region: region.unwrap_or(Vec4::new(0.0, 0.0, 1.0, 1.0)),
            picture: region.is_some(),
            unlit: self.unlit,
        }
    }
}

/// Takes texts apart that changed, also those that are switched off.
#[allow(clippy::type_complexity)]
pub(crate) fn take_apart(
    mut commands: Commands,
    mut writer: ResMut<Writer>,
    fonts: Res<Assets<Font>>,
    texts: Query<(Entity, &Text2d), (Changed<Text2d>, Allow<Disabled>)>,
    mut gone: RemovedComponents<Text2d>,
) {
    for entity in gone.read() {
        if let Ok(mut entity) = commands.get_entity(entity) {
            entity.try_remove::<Letters>();
        }
    }
    for (entity, text) in &texts {
        let mut letters = Letters::of(text);
        let shown = text.shown(letters.lines.len());
        let size = if text.column > 0.0 {
            let place = Vec2::new(text.column, 1.0) * text.size;
            Vec2::new(letters.widest() as f32, text.height(&shown) as f32) * place
        } else {
            let font = FontKey::of(&fonts, text.font);
            let (size, _) = writer.lay_out(&fonts, font, text, &shown, USUAL_PIXELS);
            size * text.size / USUAL_PIXELS
        };
        let middle = (Vec2::splat(0.5) - text.anchor.fraction()) * Vec2::new(1.0, -1.0);
        letters.area = (size, size * middle);
        commands.entity(entity).try_insert(letters);
    }
}

/// Shows all texts of the world for the game's camera.
pub fn write(world: &mut World) {
    let window = world.resource::<WindowState>();
    let screen = Vec2::new(window.width as f32, window.height as f32);
    let camera = world
        .query::<(&Camera, &GlobalTransform)>()
        .iter(world)
        .min_by_key(|(camera, _)| camera.order)
        .map(|(camera, place)| (*camera, place.0));
    write_for(world, camera, screen);
}

/// Shows all texts of the world to a camera, on a screen of so many pixels.
/// The engine does it in every frame. Tools that have a camera of their own
/// call it before they draw.
pub fn write_for(world: &mut World, camera: Option<(Camera, Mat4)>, screen: Vec2) {
    world
        .run_system_cached(take_apart)
        .expect("only needs commands");
    let window = screen.as_uvec2();
    let grid = camera.and_then(|(camera, place)| {
        Grid::new(
            &camera.in_window(world, (window.x, window.y)),
            place,
            screen,
        )
    });
    let mut texts: Vec<(Entity, Mat4)> = world
        .query_filtered::<(Entity, &GlobalTransform), With<Text2d>>()
        .iter(world)
        .map(|(entity, place)| (entity, place.0))
        .collect();
    texts.sort_unstable_by_key(|(entity, _)| *entity);
    world.resource_scope(|world, mut writer: Mut<Writer>| {
        let writer = &mut *writer;
        writer.text.begin();
        let mut quads = Vec::new();
        for attempt in 0.. {
            quads.clear();
            for &(entity, place) in &texts {
                write_one(world, writer, entity, place, grid.as_ref(), &mut quads);
            }
            if !writer.text.overflow {
                break;
            }
            // The second time, only what is needed now takes room.
            if attempt == 3 {
                log::warn!("there are too many different letters to show all of them");
                writer.text.overflow = false;
                break;
            }
            writer.make_room();
        }
        writer.text.finish(&mut world.resource_mut());
        show(world, writer, &quads);
    });
}

fn write_one(
    world: &World,
    writer: &mut Writer,
    entity: Entity,
    place: Mat4,
    grid: Option<&Grid>,
    quads: &mut Vec<Quad>,
) {
    let (Some(text), Some(letters)) = (world.get::<Text2d>(entity), world.get::<Letters>(entity))
    else {
        return;
    };
    let fonts = world.resource::<Assets<Font>>();
    let font = FontKey::of(fonts, text.font);
    let shown = text.shown(letters.lines.len());
    if shown.is_empty() || text.size <= 0.0 || text.color.w <= 0.0 {
        return;
    }
    let (right, up) = (place.x_axis.truncate(), place.y_axis.truncate());
    let height = text.size * up.length();
    if height <= 0.0 || !place.is_finite() {
        return;
    }
    // On the grid of the screen, letters are not turned and not stretched.
    let grid = grid.filter(|_| {
        right.y == 0.0
            && right.z == 0.0
            && up.x == 0.0
            && up.z == 0.0
            && right.x > 0.0
            && up.y > 0.0
    });
    let line = grid.map_or(USUAL_PIXELS, |grid| height * grid.pixels);
    if grid.is_some() && line < FEWEST_PIXELS {
        return;
    }
    let mut line = line.min(MOST_PIXELS);
    // Every size of a letter is drawn once and kept. Something that grows or
    // shrinks would need a new one in every frame, so it only gets whole sizes
    // and is scaled the rest of the way.
    if (up.length() - 1.0).abs() > 0.001 {
        line = line.round().max(1.0);
    }
    // Meters in a pixel, before the object's scale.
    let pixel = text.size / line;
    let anchor = text.anchor.fraction();

    let paper = |size: Vec2| {
        let corner = -size * anchor * Vec2::new(1.0, -1.0);
        let corner = place.transform_point3((corner * pixel).extend(0.0));
        let mut paper = Paper {
            corner,
            right: right * pixel,
            down: -up * pixel,
            unlit: text.unlit,
        };
        if let Some(grid) = grid {
            let at = grid.snap(corner.truncate()) / grid.pixels;
            paper.corner = at.extend(corner.z);
        }
        paper
    };
    let seen = |paper: &Paper, size: Vec2| {
        let Some(grid) = grid else {
            return Some((Vec2::ZERO, size));
        };
        // What the camera shows, in pixels from the corner of the text.
        let scale = Vec2::new(paper.right.x, paper.down.y);
        let low = (Vec2::new(grid.low.x, grid.high.y) - paper.corner.truncate()) / scale;
        let high = (Vec2::new(grid.high.x, grid.low.y) - paper.corner.truncate()) / scale;
        let (low, high) = (low.max(Vec2::ZERO), high.min(size));
        low.cmplt(high).all().then_some((low, high))
    };
    let color_of = |own: Vec4| own * text.color;

    if text.column <= 0.0 {
        let (whole, laid) = writer.lay_out(fonts, font, text, &shown, line);
        let paper = paper(whole);
        if seen(&paper, whole).is_none() {
            return;
        }
        if text.backing.w > 0.0 {
            quads.push(paper.quad(Vec2::ZERO, whole, text.backing, None));
        }
        let mut found = Vec::new();
        let mut keep = |row: usize, index: usize, at: Vec2, glyph: Glyph| {
            let line = letters.lines.get(shown.start + row);
            let own = line.and_then(|line| line.get(index));
            found.push((at, glyph, own.map_or(Vec4::ONE, |(_, color)| *color)));
        };
        let text = &mut writer.text;
        text.each_aligned(&laid, whole.x, anchor.x, Vec2::ZERO, &mut keep);
        quads.extend(found.into_iter().map(|(at, glyph, own)| {
            paper.quad(at, glyph.size, color_of(own), Some(text.region(&glyph)))
        }));
        return;
    }

    let columns = letters.widest();
    let column = line * text.column;
    let whole = Vec2::new(columns as f32 * column, text.height(&shown) as f32 * line);
    let paper = paper(whole);
    let Some((low, high)) = seen(&paper, whole) else {
        return;
    };
    let rows = (low.y / line) as usize..((high.y / line).ceil() as usize).min(shown.len());
    let across = (low.x / column) as usize..((high.x / column).ceil() as usize).min(columns);
    let backed = text.backing.w > 0.0;
    for row in rows {
        let letters = &letters.lines[shown.start + row];
        let top = (row as f32 * line).round();
        let bottom = ((row + 1) as f32 * line).round();
        // Where the background of the letters next to each other began.
        let mut start: Option<usize> = None;
        for index in across.start..across.end + 1 {
            let from = match text.mirrored {
                true => (columns - 1).checked_sub(index),
                false => Some(index),
            };
            let found = from.filter(|_| index < across.end);
            let found = found.and_then(|from| letters.get(from).copied());
            let found = found.filter(|(letter, _)| *letter != ' ');
            if backed && found.is_some() != start.is_some() {
                if let Some(start) = start.take() {
                    let left = (start as f32 * column).round();
                    let right = (index as f32 * column).round();
                    let size = Vec2::new(right - left, bottom - top);
                    let min = Vec2::new(left, top);
                    let color = text.backing * Vec4::new(1.0, 1.0, 1.0, text.color.w);
                    quads.push(paper.quad(min, size, color, None));
                } else {
                    start = Some(index);
                }
            }
            let Some((letter, own)) = found else {
                continue;
            };
            let letter = match text.mirrored {
                true => mirror(letter),
                false => letter,
            };
            if let Some((offset, glyph)) = writer.letter(fonts, font, letter, column, line) {
                let min = Vec2::new((index as f32 * column).round(), top) + offset;
                let region = writer.text.region(&glyph);
                quads.push(paper.quad(min, glyph.size, color_of(own), Some(region)));
            }
        }
    }
}

impl Writer {
    /// Lays out normal text, with its size in whole pixels.
    fn lay_out(
        &mut self,
        fonts: &Assets<Font>,
        font: FontKey,
        text: &Text2d,
        shown: &std::ops::Range<usize>,
        line: f32,
    ) -> (Vec2, std::sync::Arc<crate::text::Laid>) {
        let words: Vec<&str> = text.text.lines().collect();
        let words = words[shown.clone()].join("\n");
        let laid = self
            .text
            .lay_out_with(fonts, font, &words, line / LINE_HEIGHT, None);
        (laid.size.ceil(), laid)
    }
}

/// Brings the sprites in line with what is to be seen.
fn show(world: &mut World, writer: &mut Writer, quads: &[Quad]) {
    let atlas = writer.text.atlas;
    let sprite = |quad: &Quad| Sprite {
        image: quad.picture.then_some(atlas),
        size: Vec2::ONE,
        color: quad.color,
        region: quad.region,
        unlit: quad.unlit,
        ..Default::default()
    };
    // Another scene takes everything along that was there before.
    writer
        .sprites
        .retain(|sprite| world.get_entity(*sprite).is_ok());
    let known = writer.sprites.len().min(quads.len());
    let mut parts = world
        .query_filtered::<(&mut Sprite, &mut Transform, &mut GlobalTransform), With<Generated>>();
    for (entity, quad) in writer.sprites.iter().zip(quads) {
        if let Ok((mut shown, mut own, mut place)) = parts.get_mut(world, *entity) {
            *shown = sprite(quad);
            *own = transform(&quad.model);
            place.0 = quad.model;
        }
    }
    for quad in &quads[known..] {
        let place = (transform(&quad.model), GlobalTransform(quad.model));
        let entity = world.spawn((Generated, sprite(quad), place));
        writer.sprites.push(entity.id());
    }
    let spare = &writer.sprites[quads.len()..];
    for entity in spare.iter().take(SPARE) {
        if let Ok((mut shown, ..)) = parts.get_mut(world, *entity) {
            shown.size = Vec2::ZERO;
        }
    }
    let kept = writer.sprites.len().min(quads.len() + SPARE);
    for entity in writer.sprites.drain(kept..) {
        world.despawn(entity);
    }
}

fn transform(model: &Mat4) -> Transform {
    let (scale, rotation, translation) = model.to_scale_rotation_translation();
    Transform {
        translation,
        rotation,
        scale,
    }
}

/// The size of a text and where its middle is, both in meters and before the
/// scale of its object. `None` if there is no text. For tools.
pub fn text_area(world: &World, entity: Entity) -> Option<(Vec2, Vec2)> {
    world.get::<Letters>(entity).map(|letters| letters.area)
}
