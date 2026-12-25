//! Arranges text and keeps a picture with all letters in use.

use std::collections::HashMap;
use std::sync::Arc;

use cosmic_text::fontdb::{Database, Source, Stretch, Style, Weight};
use cosmic_text::{
    Align, Attrs, Buffer, CacheKey, Family, FontSystem, LayoutGlyph, Metrics, Shaping, SwashCache,
    SwashContent,
};
use real_engine::prelude::*;

use crate::components::{UiIcon, UiText};

/// Every WebGL2 device can show pictures of this size.
const ATLAS_SIZE: u32 = 2048;
const FIRST_ATLAS_SIZE: u32 = 512;
const LINE_HEIGHT: f32 = 1.25;

/// A TrueType or OpenType font.
#[derive(Clone)]
pub struct Font(Arc<Vec<u8>>);

impl Font {
    /// The one that comes with the engine and whose letters are equally wide.
    pub fn monospace() -> Self {
        let bytes = epaint_default_fonts::HACK_REGULAR.to_vec();
        Self::from_bytes(bytes).expect("the built-in font works")
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, String> {
        let bytes = Arc::new(bytes);
        let mut fonts = Database::new();
        fonts.load_font_source(Source::Binary(bytes.clone()));
        match fonts.len() {
            0 => Err("this is not a usable font".into()),
            _ => Ok(Self(bytes)),
        }
    }

    /// The font's file.
    pub fn bytes(&self) -> Arc<Vec<u8>> {
        self.0.clone()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum FontKey {
    /// The engine's own.
    Usual,
    Icons,
    FilledIcons,
    /// With its version.
    Loaded(Handle<Font>, u64),
}

/// How to ask for a font that was loaded.
#[derive(Clone)]
struct Face {
    family: String,
    weight: Weight,
    style: Style,
    stretch: Stretch,
}

struct Line {
    width: f32,
    /// Where the letters stand, from the top.
    base: f32,
    glyphs: Vec<LayoutGlyph>,
    /// The line of the text this is from, which may be broken into several, and
    /// which of its letters each glyph shows.
    row: usize,
    letters: Vec<usize>,
}

/// Text that is ready to draw, in pixels.
pub(crate) struct Laid {
    pub size: Vec2,
    lines: Vec<Line>,
}

impl Laid {
    /// Where the player can write in the first line: the places in the text, in
    /// bytes, and how far from the left they are.
    pub fn stops(&self, text: &str) -> Vec<(usize, f32)> {
        let mut stops: HashMap<usize, f32> = HashMap::new();
        for glyph in self.lines.first().map_or(&[][..], |line| &line.glyphs) {
            let Some(part) = text.get(glyph.start..glyph.end) else {
                continue;
            };
            // Several letters can share one picture, as in "fi".
            let count = part.chars().count().max(1) as f32;
            let starts = part.char_indices().map(|(at, _)| glyph.start + at);
            for (index, at) in starts.chain([glyph.end]).enumerate() {
                let way = index as f32 / count;
                let way = if glyph.level.is_rtl() { 1.0 - way } else { way };
                stops.entry(at).or_insert(glyph.x + glyph.w * way);
            }
        }
        let mut last = 0.0;
        let mut ends = Vec::new();
        for at in text.char_indices().map(|(at, _)| at).chain([text.len()]) {
            last = stops.get(&at).copied().unwrap_or(last);
            ends.push((at, last));
        }
        ends
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct LaidKey {
    text: String,
    font: FontKey,
    size: u32,
    width: Option<u32>,
}

#[derive(Clone, Copy)]
pub(crate) struct Glyph {
    /// From the point where the letter stands to its top left.
    offset: Vec2,
    pub size: Vec2,
    /// In the atlas, in pixels.
    at: Vec2,
    /// Emoji bring their own colors.
    colored: bool,
}

/// How letters are drawn, in units.
pub(crate) struct Look {
    pub color: Vec4,
    /// Those of single letters, by line. Empty if all are the same.
    pub own: Vec<Vec<Option<Vec4>>>,
    pub align: Vec2,
    pub outline: f32,
    pub outline_color: Vec4,
}

impl From<&UiText> for Look {
    fn from(text: &UiText) -> Self {
        let color = |key| {
            let index = crate::text_2d::color_index(key)?;
            text.palette.get(index).map(|own| *own * text.color)
        };
        let lines = text.colors.lines();
        Self {
            color: text.color,
            own: lines
                .map(|keys| keys.chars().map(color).collect())
                .collect(),
            align: text.align.fraction(),
            outline: text.outline,
            outline_color: text.outline_color,
        }
    }
}

impl From<&UiIcon> for Look {
    fn from(icon: &UiIcon) -> Self {
        Self {
            color: icon.color,
            own: Vec::new(),
            align: Vec2::splat(0.5),
            outline: icon.outline,
            outline_color: icon.outline_color,
        }
    }
}

/// The box a text is drawn in, in pixels.
pub(crate) struct TextBox {
    pub min: Vec2,
    pub size: Vec2,
    /// Pixels per unit.
    pub scale: f32,
    pub opacity: f32,
}

#[derive(Resource)]
pub(crate) struct Text {
    fonts: FontSystem,
    faces: HashMap<FontKey, Face>,
    painter: SwashCache,
    laid: HashMap<LaidKey, (Arc<Laid>, u64)>,
    frame: u64,

    /// The font of ready-made parts, which is easier to read when it is small.
    pub medium: Option<Handle<Font>>,
    pub atlas: Handle<Image>,
    pixels: Vec<u8>,
    atlas_size: u32,
    glyphs: HashMap<CacheKey, Option<Glyph>>,
    /// Where the next letter goes, and the height of its row.
    next: (u32, u32),
    row: u32,
    changed: bool,
    pub overflow: bool,
}

fn add_font(fonts: &mut FontSystem, bytes: Arc<dyn AsRef<[u8]> + Send + Sync>) -> Option<Face> {
    let database = fonts.db_mut();
    let ids = database.load_font_source(Source::Binary(bytes));
    let face = database.face(*ids.first()?)?;
    Some(Face {
        family: face.families.first()?.0.clone(),
        weight: face.weight,
        style: face.style,
        stretch: face.stretch,
    })
}

impl FontKey {
    pub fn of(fonts: &Assets<Font>, font: Option<Handle<Font>>) -> Self {
        let loaded = font.and_then(|font| Some(Self::Loaded(font, fonts.version(font)?)));
        loaded.unwrap_or(Self::Usual)
    }
}

impl Text {
    pub fn new(images: &mut Assets<Image>) -> Self {
        let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), Database::new());
        let bytes = Arc::new(epaint_default_fonts::UBUNTU_LIGHT);
        let face = add_font(&mut fonts, bytes).expect("the built-in font works");
        let mut text = Self {
            fonts,
            faces: HashMap::from([(FontKey::Usual, face)]),
            painter: SwashCache::new(),
            laid: HashMap::new(),
            frame: 0,
            medium: None,
            atlas: images.add(Image {
                width: 1,
                height: 1,
                rgba: vec![0; 4],
                nearest: false,
            }),
            pixels: Vec::new(),
            atlas_size: FIRST_ATLAS_SIZE,
            glyphs: HashMap::new(),
            next: (0, 0),
            row: 0,
            changed: false,
            overflow: false,
        };
        text.clear_atlas();
        text
    }

    fn clear_atlas(&mut self) {
        self.pixels = vec![0; (self.atlas_size * self.atlas_size * 4) as usize];
        self.glyphs.clear();
        self.next = (0, 0);
        self.row = 0;
        self.overflow = false;
    }

    /// Makes room after `overflow`. Everything has to be drawn again.
    pub fn grow(&mut self) {
        self.atlas_size = (self.atlas_size * 2).min(ATLAS_SIZE);
        self.clear_atlas();
    }

    pub fn begin(&mut self) {
        self.frame += 1;
    }

    /// Forgets text that is gone, and hands over new letters.
    pub fn finish(&mut self, images: &mut Assets<Image>) {
        let frame = self.frame;
        self.laid.retain(|_, (_, used)| *used + 2 > frame);
        if std::mem::take(&mut self.changed) {
            if let Some(image) = images.get_mut(self.atlas) {
                image.width = self.atlas_size;
                image.height = self.atlas_size;
                image.rgba.clone_from(&self.pixels);
            }
        }
    }

    /// Unknown icons are shown as a question mark.
    pub fn lay_out_icon(&mut self, fonts: &Assets<Font>, icon: &UiIcon, scale: f32) -> Arc<Laid> {
        let letter = crate::icon(&icon.name).or_else(|| crate::icon("question"));
        let font = match icon.filled {
            true => FontKey::FilledIcons,
            false => FontKey::Icons,
        };
        let mut space = [0; 4];
        let text = letter.unwrap_or(' ').encode_utf8(&mut space);
        self.lay_out_with(fonts, font, text, icon.size * scale, None)
    }

    /// `size` and `width`, where lines break, are in pixels.
    pub fn lay_out_with(
        &mut self,
        fonts: &Assets<Font>,
        font: FontKey,
        text: &str,
        size: f32,
        width: Option<f32>,
    ) -> Arc<Laid> {
        let size = size.clamp(1.0, 400.0);
        let width = width.map(|width| width.max(1.0));
        let key = LaidKey {
            text: text.into(),
            font,
            size: size.to_bits(),
            width: width.map(f32::to_bits),
        };
        let frame = self.frame;
        if let Some((laid, used)) = self.laid.get_mut(&key) {
            *used = frame;
            return laid.clone();
        }
        if !self.faces.contains_key(&font) {
            const ICONS: &[u8] = include_bytes!("../icons/Phosphor.ttf");
            const FILLED: &[u8] = include_bytes!("../icons/Phosphor-Fill.ttf");
            let face = match font {
                FontKey::Usual => None,
                FontKey::Icons => add_font(&mut self.fonts, Arc::new(ICONS)),
                FontKey::FilledIcons => add_font(&mut self.fonts, Arc::new(FILLED)),
                FontKey::Loaded(font, _) => fonts
                    .get(font)
                    .and_then(|font| add_font(&mut self.fonts, font.0.clone())),
            };
            let face = face.unwrap_or_else(|| self.faces[&FontKey::Usual].clone());
            self.faces.insert(font, face);
        }
        let face = &self.faces[&font];
        let style = Attrs::new()
            .family(Family::Name(&face.family))
            .weight(face.weight)
            .style(face.style)
            .stretch(face.stretch);
        let mut buffer = Buffer::new_empty(Metrics::new(size, size * LINE_HEIGHT));
        buffer.set_size(width, None);
        buffer.set_text(text, &style, Shaping::Advanced, Some(Align::Left));
        buffer.shape_until_scroll(&mut self.fonts, false);
        let mut laid = Laid {
            size: Vec2::ZERO,
            lines: Vec::new(),
        };
        for run in buffer.layout_runs() {
            laid.size.x = laid.size.x.max(run.line_w);
            laid.size.y = laid.size.y.max(run.line_top + run.line_height);
            laid.lines.push(Line {
                width: run.line_w,
                base: run.line_y,
                glyphs: run.glyphs.to_vec(),
                row: run.line_i,
                letters: letters_of(run.text, run.glyphs),
            });
        }
        let laid = Arc::new(laid);
        self.laid.insert(key, (laid.clone(), frame));
        laid
    }

    fn glyph(&mut self, key: CacheKey) -> Option<Glyph> {
        if let Some(glyph) = self.glyphs.get(&key) {
            return *glyph;
        }
        let picture = self.painter.get_image_uncached(&mut self.fonts, key);
        let picture = picture.filter(|p| p.placement.width > 0 && p.placement.height > 0);
        let Some(picture) = picture else {
            self.glyphs.insert(key, None);
            return None;
        };
        let (width, height) = (picture.placement.width, picture.placement.height);
        // One empty pixel between letters.
        if self.next.0 + width + 1 > self.atlas_size {
            self.next = (0, self.next.1 + self.row);
            self.row = 0;
        }
        let (left, top) = self.next;
        if left + width + 1 > self.atlas_size || top + height + 1 > self.atlas_size {
            self.overflow = true;
            return None;
        }
        self.next.0 += width + 1;
        self.row = self.row.max(height + 1);
        self.changed = true;

        let colored = picture.content == SwashContent::Color;
        for y in 0..height {
            for x in 0..width {
                let from = (y * width + x) as usize;
                let to = (((top + y) * self.atlas_size + left + x) * 4) as usize;
                let pixel = if colored {
                    let part = |index| picture.data.get(from * 4 + index).copied().unwrap_or(0);
                    [part(0), part(1), part(2), part(3)]
                } else {
                    [255, 255, 255, picture.data.get(from).copied().unwrap_or(0)]
                };
                self.pixels[to..to + 4].copy_from_slice(&pixel);
            }
        }
        let glyph = Glyph {
            offset: Vec2::new(picture.placement.left as f32, -picture.placement.top as f32),
            size: Vec2::new(width as f32, height as f32),
            at: Vec2::new(left as f32, top as f32),
            colored,
        };
        self.glyphs.insert(key, Some(glyph));
        Some(glyph)
    }

    /// The part of the atlas that shows a letter.
    pub fn region(&self, glyph: &Glyph) -> Vec4 {
        let pixel = 1.0 / self.atlas_size as f32;
        let (low, high) = (glyph.at * pixel, (glyph.at + glyph.size) * pixel);
        Vec4::new(low.x, low.y, high.x, high.y)
    }

    /// Calls `found` with every letter: its line in the text, its number in that
    /// line, and the top left corner of its picture. The text has its own top
    /// left at `corner`, and lines are moved to the right in `width` as far as
    /// `align` says.
    pub fn each_aligned(
        &mut self,
        laid: &Laid,
        width: f32,
        align: f32,
        corner: Vec2,
        found: &mut dyn FnMut(usize, usize, Vec2, Glyph),
    ) {
        for line in &laid.lines {
            let left = corner.x + (width - line.width) * align;
            for (glyph, letter) in line.glyphs.iter().zip(&line.letters) {
                let placed = glyph.physical((left, corner.y + line.base.round()), 1.0);
                if let Some(glyph) = self.glyph(placed.cache_key) {
                    let place = Vec2::new(placed.x as f32, placed.y as f32) + glyph.offset;
                    found(line.row, *letter, place, glyph);
                }
            }
        }
    }

    /// Adds the letters of a text.
    pub fn draw(&mut self, quads: &mut Vec<OverlayQuad>, laid: &Laid, look: &Look, at: &TextBox) {
        let align = look.align;
        let top = (at.min.y + (at.size.y - laid.size.y) * align.y).round();
        let mut letters: Vec<(Vec2, Glyph, Option<Vec4>)> = Vec::new();
        let corner = Vec2::new(at.min.x, top);
        self.each_aligned(
            laid,
            at.size.x,
            align.x,
            corner,
            &mut |row, index, place, glyph| {
                let own = look.own.get(row).and_then(|line| line.get(index).copied()?);
                letters.push((place, glyph, own));
            },
        );
        let pixel = 1.0 / self.atlas_size as f32;
        let atlas = self.atlas;
        let mut add = |shift: Vec2, color: Vec4, plain: bool| {
            for (place, glyph, own) in &letters {
                let (low, high) = (glyph.at * pixel, (glyph.at + glyph.size) * pixel);
                let color = match (glyph.colored && plain, own.filter(|_| plain)) {
                    (true, _) => Vec4::ONE.with_w(color.w),
                    (false, own) => own.unwrap_or(color),
                };
                quads.push(OverlayQuad {
                    min: *place + shift,
                    size: glyph.size,
                    color: color.with_w(color.w * at.opacity),
                    image: Some(atlas),
                    region: Vec4::new(low.x, low.y, high.x, high.y),
                    ..Default::default()
                });
            }
        };
        let outline = look.outline * at.scale;
        if outline > 0.0 {
            let steps = if outline > 2.0 { 16 } else { 8 };
            for step in 0..steps {
                let angle = step as f32 / steps as f32 * std::f32::consts::TAU;
                add(Vec2::from_angle(angle) * outline, look.outline_color, false);
            }
        }
        add(Vec2::ZERO, look.color, true);
    }
}

/// Which letter of its line each glyph shows, or begins with.
fn letters_of(line: &str, glyphs: &[LayoutGlyph]) -> Vec<usize> {
    let starts: Vec<usize> = line.char_indices().map(|(at, _)| at).collect();
    let number = |glyph: &LayoutGlyph| starts.partition_point(|at| *at < glyph.start);
    glyphs.iter().map(number).collect()
}
