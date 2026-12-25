//! Text for the canvases of pages: finds the font that a page asks for and
//! arranges letters as shapes, which `canvas.rs` then draws like any other.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use cosmic_text::fontdb::{Database, Source, Stretch, Style, Weight, ID};
use cosmic_text::{
    Attrs, Buffer, CacheKey, CacheKeyFlags, Family, FontSystem, Metrics, Shaping, SwashCache, Wrap,
};
use zeno::{Bounds, Command, Point};

use crate::data::Data;

/// Letters of this size and more look the same, only larger.
const LARGEST: f32 = 2000.0;
/// From this weight on, letters are bold.
const BOLD: u16 = 600;
/// How thick the edges of letters get if a font has no bold ones, and how far
/// they lean without cursive ones. Both for a size of one.
const THICKER: f32 = 1.0 / 24.0;
const LEAN: f32 = 0.25;

/// What browsers show for the general names of fonts, the first that is there.
const GENERAL: &[(&str, &[&str])] = &[
    (
        "sans-serif",
        &[
            "Arial",
            "Helvetica Neue",
            "Helvetica",
            "Liberation Sans",
            "DejaVu Sans",
            "Ubuntu",
            "Ubuntu Medium",
        ],
    ),
    ("system-ui", &["Segoe UI", ".SF NS", "Cantarell", "Ubuntu"]),
    (
        "serif",
        &[
            "Times New Roman",
            "Times",
            "Liberation Serif",
            "DejaVu Serif",
        ],
    ),
    (
        "monospace",
        &["Consolas", "Menlo", "DejaVu Sans Mono", "Hack"],
    ),
    ("cursive", &["Comic Sans MS", "Apple Chancery"]),
    ("fantasy", &["Impact", "Papyrus"]),
];

/// Arranged text. Its letters stand on a line through zero, with y going down.
pub(super) struct Words {
    pub path: Vec<Command>,
    /// How wide edges have to be that make its letters bold.
    pub thicker: f32,
    pub width: f32,
    pub ascent: f32,
    pub descent: f32,
    /// The same as parts of the size of the font.
    pub above: f32,
    pub below: f32,
    pub area: Option<Bounds>,
}

struct Fonts {
    system: FontSystem,
    painter: SwashCache,
    /// Names that pages and files give to fonts, in small letters.
    names: HashMap<String, String>,
    has_all: bool,
    version: u32,
}

#[derive(Clone)]
struct Face {
    id: ID,
    family: String,
    weight: Weight,
    style: Style,
    stretch: Stretch,
}

thread_local! {
    static FONTS: RefCell<Fonts> = RefCell::new(Fonts {
        system: FontSystem::new_with_locale_and_db("en-US".into(), Database::new()),
        painter: SwashCache::new(),
        names: HashMap::new(),
        has_all: false,
        version: 1,
    });
}

/// Adds a font of the project, if it is not known yet.
pub(super) fn add(file: &str, bytes: Arc<Vec<u8>>) {
    FONTS.with_borrow_mut(|fonts| {
        let stem = file.rsplit('/').next().unwrap_or(file);
        let stem = stem.split('.').next().unwrap_or(stem);
        let known = [file, stem].map(|name| name.trim().to_lowercase());
        if fonts.names.contains_key(&known[0]) {
            return;
        }
        let database = fonts.system.db_mut();
        let ids = database.load_font_source(Source::Binary(bytes));
        let face = ids.first().and_then(|id| database.face(*id));
        let Some((family, _)) = face.and_then(|face| face.families.first()).cloned() else {
            return;
        };
        for name in known {
            fonts.names.entry(name).or_insert_with(|| family.clone());
        }
        fonts.version += 1;
    });
}

/// How often fonts were added.
pub(super) fn version() -> u32 {
    FONTS.with_borrow(|fonts| fonts.version)
}

/// Gives a font of the project one more name. False if there is no such file.
pub(super) fn call_it(name: &str, file: &str) -> bool {
    let file = file.split(['?', '#']).next().unwrap_or(file);
    let file = file.rsplit('/').next().unwrap_or(file).to_lowercase();
    FONTS.with_borrow_mut(|fonts| {
        let ends = |known: &str| known.rsplit('/').next() == Some(file.as_str());
        let family = fonts.names.iter().find(|(known, _)| ends(known));
        let Some(family) = family.map(|(_, family)| family.clone()) else {
            return false;
        };
        let old = fonts.names.insert(name.trim().to_lowercase(), family);
        fonts.version += u32::from(old.is_none());
        true
    })
}

impl Fonts {
    /// The face of a family that comes closest.
    fn face(&self, family: &str, weight: u16, leans: bool) -> Option<Face> {
        let own = self.names.get(&family.to_lowercase());
        let family = own.map_or(family, |name| name.as_str());
        let faces = self.system.db().faces().filter_map(|face| {
            let mut names = face.families.iter();
            let (name, _) = names.find(|(name, _)| name.eq_ignore_ascii_case(family))?;
            let far = i32::from(face.weight.0) - i32::from(weight);
            // Of two that are as far away, bold text takes the bolder one.
            let wrong_way = (far < 0) == (weight >= BOLD) && far != 0;
            let other = (face.style == Style::Normal) == leans;
            let narrow = face.stretch != Stretch::Normal;
            let order = (other, narrow, far.abs() + i32::from(wrong_way));
            Some((order, name, face))
        });
        let (_, name, face) = faces.min_by_key(|(order, ..)| *order)?;
        Some(Face {
            id: face.id,
            family: name.clone(),
            weight: face.weight,
            style: face.style,
            stretch: face.stretch,
        })
    }

    /// The first font of a list as in CSS that there is.
    fn choose(&mut self, families: &str, weight: u16, leans: bool) -> Option<Face> {
        let wanted: Vec<&str> = families
            .split(',')
            .map(|name| name.trim().trim_matches(['"', '\'']))
            .filter(|name| !name.is_empty())
            .collect();
        for name in wanted.iter().copied().chain(["sans-serif"]) {
            let name = name.strip_prefix("ui-").unwrap_or(name);
            let general = GENERAL.iter().find(|(known, _)| *known == name);
            let names = general.map_or(std::slice::from_ref(&name), |(_, names)| names);
            // Those of the project first, because they look the same everywhere.
            let find = |fonts: &Self| {
                let mut names = names.iter();
                names.find_map(|name| fonts.face(name, weight, leans))
            };
            if let Some(face) = find(self) {
                return Some(face);
            }
            if self.load_all() {
                if let Some(face) = find(self) {
                    return Some(face);
                }
            }
        }
        let first = self.system.db().faces().next()?;
        let family = first.families.first()?.0.clone();
        self.face(&family, weight, leans)
    }

    /// Looks for the fonts of this computer, once. Browsers do not show theirs.
    fn load_all(&mut self) -> bool {
        if std::mem::replace(&mut self.has_all, true) {
            return false;
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.system.db_mut().load_system_fonts();
        true
    }
}

pub(super) fn arrange(fields: &BTreeMap<String, Data>) -> Words {
    let text = |name: &str| match fields.get(name) {
        Some(Data::Text(text)) => text.as_str(),
        _ => "",
    };
    let number = |name: &str, or: f32| match fields.get(name) {
        Some(Data::Number(value)) if value.is_finite() => *value as f32,
        _ => or,
    };
    let leans = matches!(fields.get("leans"), Some(Data::Bool(true)));
    let size = number("size", 10.0).clamp(0.01, LARGEST);
    let weight = number("weight", 400.0) as u16;
    let mut words = Words {
        path: Vec::new(),
        thicker: 0.0,
        width: 0.0,
        ascent: size * 0.9,
        descent: size * 0.2,
        above: size * 0.8,
        below: size * 0.2,
        area: None,
    };
    FONTS.with_borrow_mut(|fonts| {
        let Some(face) = fonts.choose(text("family"), weight, leans) else {
            return;
        };
        if weight >= BOLD && face.weight.0 < BOLD {
            words.thicker = size * THICKER;
        }
        let lean = match leans && face.style == Style::Normal {
            true => LEAN,
            false => 0.0,
        };
        if let Some(font) = fonts.system.get_font(face.id, face.weight) {
            let about = font.as_swash().metrics(&[]).scale(size);
            (words.ascent, words.descent) = (about.ascent, about.descent);
            let all = (about.ascent + about.descent).max(f32::EPSILON);
            words.above = about.ascent * size / all;
            words.below = about.descent * size / all;
        }
        let style = Attrs::new()
            .family(Family::Name(&face.family))
            .weight(face.weight)
            .style(face.style)
            .stretch(face.stretch)
            .letter_spacing(number("spacing", 0.0) / size);
        let mut buffer = Buffer::new_empty(Metrics::new(size, size * 1.5));
        buffer.set_wrap(Wrap::None);
        buffer.set_size(None, None);
        // A page's canvas has no lines of text.
        let text = text("text").replace(['\n', '\r', '\t', '\u{b}', '\u{c}'], " ");
        buffer.set_text(&text, &style, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut fonts.system, false);
        for run in buffer.layout_runs() {
            words.width = words.width.max(run.line_w);
            for glyph in run.glyphs {
                let (key, ..) = CacheKey::new(
                    glyph.font_id,
                    glyph.glyph_id,
                    glyph.font_size,
                    (0.0, 0.0),
                    glyph.font_weight,
                    CacheKeyFlags::DISABLE_HINTING,
                );
                let shape = fonts
                    .painter
                    .get_outline_commands_uncached(&mut fonts.system, key);
                let x = glyph.x + glyph.x_offset * glyph.font_size;
                let y = glyph.y - glyph.y_offset * glyph.font_size;
                let place = |p: &Point| Point::new(x + p.x + p.y * lean, y - p.y);
                let shape = shape.iter().flatten().map(|command| match command {
                    Command::MoveTo(a) => Command::MoveTo(place(a)),
                    Command::LineTo(a) => Command::LineTo(place(a)),
                    Command::QuadTo(a, b) => Command::QuadTo(place(a), place(b)),
                    Command::CurveTo(a, b, c) => Command::CurveTo(place(a), place(b), place(c)),
                    Command::Close => Command::Close,
                });
                words.path.extend(shape);
            }
        }
        if !words.path.is_empty() {
            words.area = Some(zeno::bounds(&words.path, zeno::Fill::NonZero, None));
        }
    });
    words
}
