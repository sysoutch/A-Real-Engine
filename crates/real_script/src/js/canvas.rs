//! Draws into pictures in memory, as the canvas of a web page does: areas,
//! lines, gradients, other pictures, shadows and clips. `three/canvas.js` keeps
//! the state that pages set and sends what to draw. Nothing here needs the
//! world, so promises can draw too.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::ops::{Add, Mul, Sub};
use std::rc::Rc;

use real_engine::prelude::*;
use zeno::{Bounds, Cap, Command, Fill, Join, Mask, Point, Stroke};

mod rows;
mod smaller;

use smaller::WORTH_HALVING;

use super::letters::{self, Words};
use super::three::Numbers;
use crate::data::Data;

/// Calls of `pour` from this number on are for canvases.
pub(super) const FIRST_OP: i32 = 20;
const PAINT: i32 = 20;
const PUT: i32 = 21;

/// The largest side of a canvas, as in browsers.
const LARGEST: u32 = 16384;
/// How finely a gradient is made once, instead of for each pixel.
const SHADES: usize = 1024;
/// The most samples for one pixel, along each side, of a picture made smaller.
const MOST_SAMPLES: f32 = 16.0;

/// A picture that lies this close to whole pixels is not smoothed.
const NEARLY_WHOLE: f32 = 0.002;

type Color = [f32; 4];

/// A part of a picture, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Area {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Area {
    fn of(width: u32, height: u32) -> Self {
        Self {
            left: 0,
            top: 0,
            right: width as i32,
            bottom: height as i32,
        }
    }

    fn within(self, other: Self) -> Option<Self> {
        let both = Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };
        (both.left < both.right && both.top < both.bottom).then_some(both)
    }

    fn grown(self, x: i32, y: i32) -> Self {
        Self {
            left: self.left - x,
            top: self.top - y,
            right: self.right + x,
            bottom: self.bottom + y,
        }
    }

    fn moved(self, x: i32, y: i32) -> Self {
        Self {
            left: self.left + x,
            top: self.top + y,
            right: self.right + x,
            bottom: self.bottom + y,
        }
    }

    fn joined(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    fn width(self) -> usize {
        (self.right - self.left) as usize
    }

    fn height(self) -> usize {
        (self.bottom - self.top) as usize
    }
}

/// How much of each pixel of an area is covered.
struct Cover {
    area: Area,
    shares: Vec<u8>,
}

impl Cover {
    fn at(&self, x: i32, y: i32) -> u8 {
        let area = self.area;
        if x < area.left || y < area.top || x >= area.right || y >= area.bottom {
            return 0;
        }
        self.shares[(y - area.top) as usize * area.width() + (x - area.left) as usize]
    }

    /// The shares from here on to the right, which have to lie within its area.
    fn row(&self, left: i32, y: i32, count: usize) -> &[u8] {
        let area = self.area;
        let start = (y - area.top) as usize * area.width() + (left - area.left) as usize;
        &self.shares[start..start + count]
    }

    /// Mixes the shares of its pixels with those of another one.
    fn change(&mut self, other: &Self, mix: impl Fn(u8, u8) -> u8) {
        let area = self.area;
        for (row, shares) in self
            .shares
            .chunks_exact_mut(area.width().max(1))
            .enumerate()
        {
            for (column, share) in shares.iter_mut().enumerate() {
                let (x, y) = (area.left + column as i32, area.top + row as i32);
                *share = mix(*share, other.at(x, y));
            }
        }
    }

    /// Whatever one of both covers.
    fn both(one: Option<Self>, other: Option<Self>) -> Option<Self> {
        let (one, other) = match (one, other) {
            (Some(one), Some(other)) => (one, other),
            (one, other) => return one.or(other),
        };
        let area = one.area.joined(other.area);
        let mut both = Self {
            area,
            shares: vec![0; area.width() * area.height()],
        };
        both.change(&one, |_, share| share);
        both.change(&other, u8::max);
        Some(both)
    }
}

/// A canvas, or a picture that can be drawn into one. Its colors are already
/// multiplied with their opacity.
struct Sheet {
    width: u32,
    height: u32,
    rgba: Rc<Vec<u8>>,
    clip: Option<Rc<Cover>>,
    clips: Vec<Option<Rc<Cover>>>,
}

impl Sheet {
    fn new(width: u32, height: u32) -> Self {
        let (width, height) = (width.min(LARGEST), height.min(LARGEST));
        Self {
            width,
            height,
            rgba: Rc::new(vec![0; width as usize * height as usize * 4]),
            clip: None,
            clips: Vec::new(),
        }
    }
}

/// All canvases of the scripts of a world.
#[derive(Default)]
pub(super) struct Studio {
    sheets: HashMap<u32, Sheet>,
    words: HashMap<u32, Rc<Words>>,
    smaller: smaller::Kept,
    next: u32,
}

thread_local! {
    /// The one of the scripts that ran last.
    static STUDIO: RefCell<Rc<RefCell<Studio>>> = RefCell::default();
}

pub(super) fn enter(studio: &Rc<RefCell<Studio>>) {
    STUDIO.with_borrow_mut(|current| {
        if !Rc::ptr_eq(current, studio) {
            *current = studio.clone();
        }
    });
}

fn with_studio<R>(run: impl FnOnce(&mut Studio) -> R) -> R {
    let studio = STUDIO.with_borrow(Rc::clone);
    let mut studio = studio.borrow_mut();
    run(&mut studio)
}

fn number(data: Option<&Data>) -> f32 {
    match data {
        Some(Data::Number(value)) if value.is_finite() => *value as f32,
        _ => 0.0,
    }
}

/// What canvases ask for besides drawing.
pub(super) fn command(data: &[Data]) -> Result<Data, String> {
    let [Data::Text(name), values @ ..] = data else {
        return Err("this needs a name".into());
    };
    let whole = |at: usize| number(values.get(at)).max(0.0) as u32;
    match name.as_str() {
        "make" => {
            let id = with_studio(|studio| {
                studio.next += 1;
                let sheet = Sheet::new(whole(0), whole(1));
                studio.sheets.insert(studio.next, sheet);
                studio.next
            });
            return Ok(Data::Number(id.into()));
        }
        "size" => with_studio(|studio| {
            studio
                .sheets
                .insert(whole(0), Sheet::new(whole(1), whole(2)));
        }),
        "drop" => with_studio(|studio| {
            studio.sheets.remove(&whole(0));
            studio.smaller.forget(whole(0));
        }),
        "save" => with_studio(|studio| {
            if let Some(sheet) = studio.sheets.get_mut(&whole(0)) {
                sheet.clips.push(sheet.clip.clone());
            }
        }),
        "restore" => with_studio(|studio| {
            if let Some(sheet) = studio.sheets.get_mut(&whole(0)) {
                sheet.clip = sheet.clips.pop().flatten();
            }
        }),
        "words" => {
            let nothing = BTreeMap::new();
            let fields = match values.first() {
                Some(Data::Map(fields)) => fields,
                _ => &nothing,
            };
            let words = letters::arrange(fields);
            let about = [
                ("width", words.width),
                ("ascent", words.ascent),
                ("descent", words.descent),
                ("above", words.above),
                ("below", words.below),
                ("left", words.area.map_or(0.0, |area| area.min.x)),
                ("right", words.area.map_or(0.0, |area| area.max.x)),
                ("top", words.area.map_or(0.0, |area| area.min.y)),
                ("bottom", words.area.map_or(0.0, |area| area.max.y)),
            ];
            let id = with_studio(|studio| {
                studio.next += 1;
                studio.words.insert(studio.next, Rc::new(words));
                studio.next
            });
            let about = about.map(|(name, value)| (name.to_string(), Data::from(value)));
            let id = ("id".to_string(), Data::Number(id.into()));
            return Ok(Data::Map(about.into_iter().chain([id]).collect()));
        }
        "forget words" => with_studio(|studio| studio.words.clear()),
        // A picture of what the canvas shows now.
        "copy" => {
            let id = with_studio(|studio| {
                let from = studio.sheets.get(&whole(0))?;
                let mut sheet = Sheet::new(0, 0);
                (sheet.width, sheet.height) = (from.width, from.height);
                sheet.rgba = from.rgba.clone();
                studio.next += 1;
                studio.sheets.insert(studio.next, sheet);
                Some(studio.next)
            });
            return Ok(id.map_or(Data::Nil, |id| Data::Number(id.into())));
        }
        "font" => {
            let text = |at: usize| match values.get(at) {
                Some(Data::Text(text)) => text.as_str(),
                _ => "",
            };
            return Ok(letters::call_it(text(0), text(1)).into());
        }
        "fonts" => return Ok(Data::Number(letters::version().into())),
        _ => return Err(format!("there is no command `{name}`")),
    }
    Ok(Data::Nil)
}

/// Keeps a picture, so that it can be drawn. Returns its number.
pub(super) fn keep(image: &Image) -> u32 {
    let mut sheet = Sheet::new(0, 0);
    (sheet.width, sheet.height) = (image.width, image.height);
    let mut rgba = image.rgba.clone();
    rgba.resize(image.width as usize * image.height as usize * 4, 0);
    multiply(&mut rgba);
    sheet.rgba = Rc::new(rgba);
    with_studio(|studio| {
        studio.next += 1;
        studio.sheets.insert(studio.next, sheet);
        studio.next
    })
}

/// The pixels of a canvas as a page would read them.
pub(super) fn picture(id: u32) -> Option<(u32, u32, Vec<u8>)> {
    let (width, height, rgba) = with_studio(|studio| {
        let sheet = studio.sheets.get(&id)?;
        Some((sheet.width, sheet.height, sheet.rgba.clone()))
    })?;
    let mut rgba = Rc::unwrap_or_clone(rgba);
    divide(&mut rgba);
    Some((width, height, rgba))
}

fn multiply(rgba: &mut [u8]) {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let share = u32::from(pixel[3]);
        if share < 255 {
            for part in &mut pixel[..3] {
                *part = ((u32::from(*part) * share + 127) / 255) as u8;
            }
        }
    }
}

fn divide(rgba: &mut [u8]) {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let share = u32::from(pixel[3]);
        if share > 0 && share < 255 {
            for part in &mut pixel[..3] {
                *part = ((u32::from(*part) * 255 + share / 2) / share).min(255) as u8;
            }
        }
    }
}

/// A part of a canvas, for `getImageData`. `about` has its number, the place and
/// the size.
pub(super) fn read(about: &str) -> Result<Numbers, String> {
    let all: Vec<i32> = about
        .split(',')
        .filter_map(|part| part.parse().ok())
        .collect();
    let [id, x, y, width, height] = all[..] else {
        return Err("this needs five numbers".into());
    };
    let (width, height) = (width.max(0) as usize, height.max(0) as usize);
    let mut part = vec![0; width * height * 4];
    with_studio(|studio| {
        let Some(sheet) = studio.sheets.get(&(id as u32)) else {
            return;
        };
        let wanted = Area::of(width as u32, height as u32).moved(x, y);
        let Some(area) = wanted.within(Area::of(sheet.width, sheet.height)) else {
            return;
        };
        let long = area.width() * 4;
        for row in area.top..area.bottom {
            let from = (row as usize * sheet.width as usize + area.left as usize) * 4;
            let to = ((row - y) as usize * width + (area.left - x) as usize) * 4;
            part[to..to + long].copy_from_slice(&sheet.rgba[from..from + long]);
        }
    });
    divide(&mut part);
    Ok(Numbers::Bytes(part))
}

/// Many numbers for a canvas at once.
pub(super) fn pour(op: i32, lists: &[Numbers]) -> Result<Data, String> {
    let floats = |at: usize| match lists.get(at) {
        Some(Numbers::Floats(list)) => &list[..],
        _ => &[],
    };
    match op {
        PAINT => {
            let head = Head::read(floats(0)).ok_or("this needs more numbers")?;
            let (path, brush) = (path_of(floats(1)), floats(2));
            with_studio(|studio| paint(studio, &head, path, brush, floats(3), floats(4)));
        }
        PUT => {
            let Some(Numbers::Bytes(bytes)) = lists.get(1) else {
                return Err("this needs pixels".into());
            };
            with_studio(|studio| put(studio, floats(0), bytes));
        }
        _ => return Err("there is no such list".into()),
    }
    Ok(Data::Nil)
}

/// `putImageData`: replaces pixels and looks at nothing else.
fn put(studio: &mut Studio, head: &[f32], bytes: &[u8]) {
    let [id, x, y, width, height, left, top, wide, high] = head[..] else {
        return;
    };
    let Some(sheet) = studio.sheets.get_mut(&(id as u32)) else {
        return;
    };
    let (x, y) = (x as i32, y as i32);
    let all = Area::of(width as u32, height as u32);
    let part = Area::of(wide as u32, high as u32).moved(left as i32, top as i32);
    let canvas = Area::of(sheet.width, sheet.height);
    let area = part.within(all).map(|part| part.moved(x, y));
    let Some(area) = area.and_then(|area| area.within(canvas)) else {
        return;
    };
    if bytes.len() < all.width() * all.height() * 4 {
        return;
    }
    let long = area.width() * 4;
    let across = sheet.width as usize;
    let rgba = Rc::make_mut(&mut sheet.rgba);
    for row in area.top..area.bottom {
        let from = ((row - y) as usize * all.width() + (area.left - x) as usize) * 4;
        let to = (row as usize * across + area.left as usize) * 4;
        rgba[to..to + long].copy_from_slice(&bytes[from..from + long]);
        multiply(&mut rgba[to..to + long]);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum What {
    Fill,
    /// Where areas overlap twice, there is a hole.
    EvenOdd,
    Stroke,
    Clip,
    ClipEvenOdd,
}

/// How colors come together, in the order of `MODES` in `canvas.js`.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    Over,
    In,
    Out,
    Atop,
    UnderOver,
    UnderIn,
    UnderOut,
    UnderAtop,
    Lighter,
    Copy,
    Xor,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    Dodge,
    Burn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
}

const MODES: [Mode; 22] = [
    Mode::Over,
    Mode::In,
    Mode::Out,
    Mode::Atop,
    Mode::UnderOver,
    Mode::UnderIn,
    Mode::UnderOut,
    Mode::UnderAtop,
    Mode::Lighter,
    Mode::Copy,
    Mode::Xor,
    Mode::Multiply,
    Mode::Screen,
    Mode::Overlay,
    Mode::Darken,
    Mode::Lighten,
    Mode::Dodge,
    Mode::Burn,
    Mode::HardLight,
    Mode::SoftLight,
    Mode::Difference,
    Mode::Exclusion,
];

impl Mode {
    /// Whether it also changes what the new shape does not touch.
    fn is_everywhere(self) -> bool {
        matches!(
            self,
            Self::In | Self::Out | Self::UnderIn | Self::UnderAtop | Self::Copy
        )
    }

    /// Both colors are already multiplied with their opacity.
    fn mix(self, under: Color, over: Color) -> Color {
        let (ua, oa) = (under[3], over[3]);
        let shares = |under_share: f32, over_share: f32| {
            let part = |i: usize| (under[i] * under_share + over[i] * over_share).min(1.0);
            [part(0), part(1), part(2), part(3)]
        };
        match self {
            Self::Over => shares(1.0 - oa, 1.0),
            Self::In => shares(0.0, ua),
            Self::Out => shares(0.0, 1.0 - ua),
            Self::Atop => shares(1.0 - oa, ua),
            Self::UnderOver => shares(1.0, 1.0 - ua),
            Self::UnderIn => shares(oa, 0.0),
            Self::UnderOut => shares(1.0 - oa, 0.0),
            Self::UnderAtop => shares(oa, 1.0 - ua),
            Self::Lighter => shares(1.0, 1.0),
            Self::Copy => over,
            Self::Xor => shares(1.0 - oa, 1.0 - ua),
            _ => {
                let mut mixed = shares(1.0 - oa, 1.0 - ua);
                if ua > 0.0 && oa > 0.0 {
                    for i in 0..3 {
                        mixed[i] += ua * oa * self.blend(under[i] / ua, over[i] / oa);
                    }
                }
                mixed[3] = ua + oa - ua * oa;
                mixed
            }
        }
    }

    /// One part of a color on another, both without their opacity.
    fn blend(self, under: f32, over: f32) -> f32 {
        let hard = |a: f32, b: f32| match b <= 0.5 {
            true => a * 2.0 * b,
            false => a + (2.0 * b - 1.0) - a * (2.0 * b - 1.0),
        };
        match self {
            Self::Multiply => under * over,
            Self::Screen => under + over - under * over,
            Self::Overlay => hard(over, under),
            Self::Darken => under.min(over),
            Self::Lighten => under.max(over),
            Self::Dodge if under == 0.0 => 0.0,
            Self::Dodge if over >= 1.0 => 1.0,
            Self::Dodge => (under / (1.0 - over)).min(1.0),
            Self::Burn if under >= 1.0 => 1.0,
            Self::Burn if over <= 0.0 => 0.0,
            Self::Burn => 1.0 - ((1.0 - under) / over).min(1.0),
            Self::HardLight => hard(under, over),
            Self::SoftLight if over <= 0.5 => under - (1.0 - 2.0 * over) * under * (1.0 - under),
            Self::SoftLight => {
                let more = match under <= 0.25 {
                    true => ((16.0 * under - 12.0) * under + 4.0) * under,
                    false => under.sqrt(),
                };
                under + (2.0 * over - 1.0) * (more - under)
            }
            Self::Difference => (under - over).abs(),
            Self::Exclusion => under + over - 2.0 * under * over,
            _ => over,
        }
    }
}

/// Everything about drawing one shape that is a simple number, in the order of
/// `_paint` in `canvas.js`.
struct Head {
    canvas: u32,
    what: What,
    mode: Mode,
    alpha: f32,
    matrix: Affine2,
    width: f32,
    cap: Cap,
    join: Join,
    miter: f32,
    dash_offset: f32,
    shadow: Color,
    blur: f32,
    shadow_offset: Vec2,
    brush: u8,
    smooth: bool,
    words: u32,
    words_at: Vec2,
    words_scale: f32,
}

const HEAD: usize = 28;

impl Head {
    fn read(n: &[f32]) -> Option<Self> {
        if n.len() < HEAD || n.iter().any(|n| !n.is_finite()) {
            return None;
        }
        Some(Self {
            canvas: n[0] as u32,
            what: match n[1] as u8 {
                0 => What::Fill,
                1 => What::EvenOdd,
                2 => What::Stroke,
                3 => What::Clip,
                _ => What::ClipEvenOdd,
            },
            mode: MODES.get(n[2] as usize).copied().unwrap_or(Mode::Over),
            alpha: n[3].clamp(0.0, 1.0),
            matrix: Affine2::from_cols_slice(&n[4..10]),
            width: n[10],
            cap: [Cap::Butt, Cap::Round, Cap::Square][(n[11] as usize).min(2)],
            join: [Join::Miter, Join::Round, Join::Bevel][(n[12] as usize).min(2)],
            miter: n[13],
            dash_offset: n[14],
            shadow: [n[15], n[16], n[17], n[18]],
            blur: n[19].max(0.0),
            shadow_offset: Vec2::new(n[20], n[21]),
            brush: n[22] as u8,
            smooth: n[23] != 0.0,
            words: n[24] as u32,
            words_at: Vec2::new(n[25], n[26]),
            words_scale: n[27],
        })
    }
}

/// Reads a path: a number for the kind of piece, then its points.
fn path_of(numbers: &[f32]) -> Vec<Command> {
    let mut path = Vec::with_capacity(numbers.len() / 3);
    let mut rest = numbers;
    while let [kind, more @ ..] = rest {
        let count = [2, 2, 4, 6, 0].get(*kind as usize).copied().unwrap_or(0);
        if more.len() < count {
            break;
        }
        let (own, after) = more.split_at(count);
        rest = after;
        if own.iter().any(|n| !n.is_finite()) {
            continue;
        }
        let point = |at: usize| Point::new(own[at * 2], own[at * 2 + 1]);
        path.push(match *kind as usize {
            0 => Command::MoveTo(point(0)),
            1 => Command::LineTo(point(0)),
            2 => Command::QuadTo(point(0), point(1)),
            3 => Command::CurveTo(point(0), point(1), point(2)),
            _ => Command::Close,
        });
    }
    path
}

/// The matrices of `zeno` do not turn and invert as they should.
fn moved(path: &[Command], by: Affine2) -> Vec<Command> {
    let to = |point: &Point| {
        let place = by.transform_point2(Vec2::new(point.x, point.y));
        Point::new(place.x, place.y)
    };
    let command = |command: &Command| match command {
        Command::MoveTo(a) => Command::MoveTo(to(a)),
        Command::LineTo(a) => Command::LineTo(to(a)),
        Command::QuadTo(a, b) => Command::QuadTo(to(a), to(b)),
        Command::CurveTo(a, b, c) => Command::CurveTo(to(a), to(b), to(c)),
        Command::Close => Command::Close,
    };
    path.iter().map(command).collect()
}

/// The way back, unless the matrix makes everything flat.
fn back_from(matrix: Affine2) -> Option<Affine2> {
    let back = matrix.inverse();
    (matrix.matrix2.determinant() != 0.0 && back.is_finite()).then_some(back)
}

/// The area inside of a path, if it is an upright rectangle.
fn upright(path: &[Command]) -> Option<Bounds> {
    let [Command::MoveTo(a), Command::LineTo(b), Command::LineTo(c), Command::LineTo(d), Command::Close] =
        path
    else {
        return None;
    };
    let one = a.y == b.y && b.x == c.x && c.y == d.y && d.x == a.x;
    let other = a.x == b.x && b.y == c.y && c.x == d.x && d.y == a.y;
    (one || other).then(|| {
        Bounds::new(Point::new(a.x.min(c.x), a.y.min(c.y)), {
            Point::new(a.x.max(c.x), a.y.max(c.y))
        })
    })
}

fn pixels(bounds: Bounds) -> Area {
    // Far beyond every canvas, and still a number that can be added to.
    let far = |value: f32| value.clamp(-1e6, 1e6) as i32;
    Area {
        left: far(bounds.min.x.floor()),
        top: far(bounds.min.y.floor()),
        right: far(bounds.max.x.ceil()),
        bottom: far(bounds.max.y.ceil()),
    }
}

/// How much of each pixel within `limits` a path covers.
fn cover(path: &[Command], fill: Fill, limits: Area) -> Option<Cover> {
    if path.is_empty() {
        return None;
    }
    if let Some(bounds) = upright(path) {
        let area = pixels(bounds).within(limits)?;
        let share = |at: i32, from: f32, to: f32| {
            (to.min(at as f32 + 1.0) - from.max(at as f32)).clamp(0.0, 1.0)
        };
        let across: Vec<f32> = (area.left..area.right)
            .map(|x| share(x, bounds.min.x, bounds.max.x) * 255.0)
            .collect();
        let row = |high: f32| -> Vec<u8> {
            let row = across.iter().map(|wide| (wide * high + 0.5) as u8);
            row.collect()
        };
        // Most rows are the same.
        let whole = row(1.0);
        let mut shares = Vec::with_capacity(area.width() * area.height());
        for y in area.top..area.bottom {
            match share(y, bounds.min.y, bounds.max.y) {
                1.0 => shares.extend_from_slice(&whole),
                high => shares.extend_from_slice(&row(high)),
            }
        }
        return Some(Cover { area, shares });
    }
    let bounds = zeno::bounds(path, fill, None);
    let area = pixels(bounds).within(limits)?;
    let mut shares = vec![0; area.width() * area.height()];
    Mask::new(&path)
        .style(fill)
        .size(area.width() as u32, area.height() as u32)
        .offset((-area.left as f32, -area.top as f32))
        .render_into(&mut shares, None);
    Some(Cover { area, shares })
}

/// What a line with a width covers. Its outline is made before the matrix turns
/// or stretches it, and large enough that its round corners stay round.
fn line_cover(path: &[Command], head: &Head, dashes: &[f32], limits: Area) -> Option<Cover> {
    let sides = head.matrix.matrix2;
    let scale = sides.x_axis.length().max(sides.y_axis.length());
    if scale <= 0.0 || head.width <= 0.0 {
        return None;
    }
    let larger = Affine2::from_scale(Vec2::splat(scale));
    let to_canvas = head.matrix * larger.inverse();
    let path = moved(path, larger);
    let dashes: Vec<f32> = dashes.iter().map(|dash| dash * scale).collect();
    let width = head.width * scale;
    let mut stroke = Stroke::new(width);
    stroke
        .cap(head.cap)
        .join(head.join)
        .miter_limit(head.miter)
        .dash(&dashes, head.dash_offset * scale);
    let mut line = Vec::new();
    zeno::apply(&path, stroke, None, &mut line);
    let line = cover(&moved(&line, to_canvas), Fill::NonZero, limits);
    if head.join != Join::Miter || !dashes.is_empty() {
        return line;
    }
    let mut tips = None;
    for tip in tips_of(&path, width / 2.0, head.miter) {
        let tip = cover(&moved(&tip, to_canvas), Fill::NonZero, limits);
        tips = Cover::both(tips, tip);
    }
    Cover::both(line, tips)
}

/// The points of corners that turn by more than a right angle, which `zeno` cuts
/// off.
fn tips_of(path: &[Command], half: f32, limit: f32) -> Vec<[Command; 5]> {
    let mut tips = Vec::new();
    let vector = |point: &Point| Vec2::new(point.x, point.y);
    let mut corner = |at: Vec2, before: Vec2, after: Vec2| {
        let turn = before.dot(after);
        let middle = before - after;
        // Half of the angle between both lines.
        let sin = ((1.0 + turn) / 2.0).max(0.0).sqrt();
        if turn >= 0.0 || sin * limit < 1.0 || middle == Vec2::ZERO {
            return;
        }
        let side = -before.perp_dot(after).signum();
        let edge = |way: Vec2| at + way.perp() * side * half;
        let tip = at + middle.normalize() * (half / sin);
        let point = |at: Vec2| Point::new(at.x, at.y);
        tips.push([
            Command::MoveTo(point(at)),
            Command::LineTo(point(edge(before))),
            Command::LineTo(point(tip)),
            Command::LineTo(point(edge(after))),
            Command::Close,
        ]);
    };
    let (mut start, mut pen) = (Vec2::ZERO, Vec2::ZERO);
    let mut first = None;
    let mut last: Option<Vec2> = None;
    for command in path {
        let points: Vec<Vec2> = match command {
            Command::MoveTo(a) => {
                (start, pen) = (vector(a), vector(a));
                (first, last) = (None, None);
                continue;
            }
            Command::LineTo(a) => vec![pen, vector(a)],
            Command::QuadTo(a, b) => vec![pen, vector(a), vector(b)],
            Command::CurveTo(a, b, c) => vec![pen, vector(a), vector(b), vector(c)],
            Command::Close => vec![pen, start],
        };
        // Where it leaves and where it arrives, without points on one another.
        let mut ways = points
            .windows(2)
            .filter_map(|two| (two[1] - two[0]).try_normalize());
        if let Some(leaves) = ways.next() {
            if let Some(last) = last {
                corner(pen, last, leaves);
            }
            first = first.or(Some(leaves));
            last = Some(ways.next_back().unwrap_or(leaves));
        }
        pen = points[points.len() - 1];
        if let (Command::Close, Some(first), Some(end)) = (command, first, last) {
            corner(pen, end, first);
            last = None;
        }
    }
    tips
}

/// What is beyond the edges of a picture.
#[derive(Clone, Copy, PartialEq)]
enum Beyond {
    /// The same as at the edge.
    Edge,
    /// The picture once more.
    Again,
    Nothing,
}

impl Beyond {
    fn read(number: f32) -> Self {
        match number as u8 {
            0 => Self::Edge,
            1 => Self::Again,
            _ => Self::Nothing,
        }
    }
}

/// Where a shape gets its colors from.
enum Brush {
    Plain(Color),
    /// The way from one point to another.
    Line {
        back: Affine2,
        from: Vec2,
        way: Vec2,
        shades: Vec<Color>,
    },
    /// From one circle to another.
    Circles {
        back: Affine2,
        from: Vec3,
        way: Vec3,
        shades: Vec<Color>,
    },
    /// Around a point.
    Turn {
        back: Affine2,
        around: Vec2,
        start: f32,
        shades: Vec<Color>,
    },
    Picture {
        back: Affine2,
        rgba: Rc<Vec<u8>>,
        width: i32,
        /// The part of it that is used.
        part: Area,
        repeats: [Beyond; 2],
        smooth: bool,
        samples: [u32; 2],
    },
}

fn color_at(n: &[f32]) -> Color {
    [n[0] * n[3], n[1] * n[3], n[2] * n[3], n[3]]
}

/// All colors of a gradient. Its numbers are a place and a color each.
fn shades(stops: &[f32]) -> Vec<Color> {
    let (stops, _) = stops.as_chunks::<5>();
    let (Some(first), Some(last)) = (stops.first(), stops.last()) else {
        return vec![[0.0; 4]; SHADES];
    };
    let shade = |at: usize| {
        let at = at as f32 / (SHADES - 1) as f32;
        let next = stops.partition_point(|stop| stop[0] <= at);
        let color = match next {
            0 => &first[1..],
            _ if next == stops.len() => &last[1..],
            _ => {
                let (a, b) = (stops[next - 1], stops[next]);
                let part = (at - a[0]) / (b[0] - a[0]).max(1e-6);
                let mixed: Vec<f32> = (1..5).map(|i| a[i] + (b[i] - a[i]) * part).collect();
                return color_at(&mixed);
            }
        };
        color_at(color)
    };
    (0..SHADES).map(shade).collect()
}

fn shade_at(shades: &[Color], at: f32) -> Color {
    shades[(at.clamp(0.0, 1.0) * (SHADES - 1) as f32 + 0.5) as usize]
}

impl Brush {
    fn read(studio: &mut Studio, head: &Head, n: &[f32]) -> Option<Self> {
        let back = back_from(head.matrix);
        Some(match head.brush {
            1 if n.len() >= 4 => {
                let from = Vec2::new(n[0], n[1]);
                let way = Vec2::new(n[2], n[3]) - from;
                if way == Vec2::ZERO {
                    return None;
                }
                Self::Line {
                    back: back?,
                    from,
                    way: way / way.length_squared(),
                    shades: shades(&n[4..]),
                }
            }
            2 if n.len() >= 6 => {
                let from = Vec3::new(n[0], n[1], n[2]);
                let way = Vec3::new(n[3], n[4], n[5]) - from;
                if way == Vec3::ZERO {
                    return None;
                }
                Self::Circles {
                    back: back?,
                    from,
                    way,
                    shades: shades(&n[6..]),
                }
            }
            3 if n.len() >= 3 => Self::Turn {
                back: back?,
                around: Vec2::new(n[1], n[2]),
                start: n[0],
                shades: shades(&n[3..]),
            },
            4 if n.len() >= 13 => {
                let id = n[0] as u32;
                let sheet = studio.sheets.get(&id)?;
                let own = Affine2::from_cols_slice(&n[3..9]);
                let mut back = back_from(head.matrix * own)?;
                let part = Area {
                    left: n[9].floor() as i32,
                    top: n[10].floor() as i32,
                    right: n[11].ceil() as i32,
                    bottom: n[12].ceil() as i32,
                };
                let whole = Area::of(sheet.width, sheet.height);
                let mut part = part.within(whole)?;
                let (mut rgba, mut width) = (sheet.rgba.clone(), sheet.width);
                let steps = |back: &Affine2| [back.matrix2.x_axis, back.matrix2.y_axis];
                let step = steps(&back).map(Vec2::length);
                let halved = match head.smooth && part == whole {
                    true => smaller::halved(step[0].min(step[1]), (sheet.width, sheet.height)),
                    false => 0,
                };
                if halved > 0 {
                    rgba = studio.smaller.of(id, sheet, halved);
                    width >>= halved;
                    part = Area::of(width, sheet.height >> halved);
                    back = Affine2::from_scale(Vec2::splat(0.5f32.powi(halved as i32))) * back;
                }
                // What is left between two halves is smooth enough with one look at it.
                let samples = |step: Vec2| match halved > 0 && step.length() < WORTH_HALVING {
                    true => 1,
                    false => (step.length() - 0.01).ceil().clamp(1.0, MOST_SAMPLES) as u32,
                };
                Self::Picture {
                    back,
                    rgba,
                    width: width as i32,
                    part,
                    repeats: [n[1], n[2]].map(Beyond::read),
                    smooth: head.smooth,
                    samples: steps(&back).map(samples),
                }
            }
            0 if n.len() >= 4 => Self::Plain(color_at(n)),
            _ => return None,
        })
    }

    /// The color in the middle of a pixel.
    fn at(&self, x: i32, y: i32) -> Color {
        let middle = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
        let own = |back: &Affine2| back.transform_point2(middle);
        match self {
            Self::Plain(color) => *color,
            Self::Line {
                back,
                from,
                way,
                shades,
            } => shade_at(shades, (own(back) - *from).dot(*way)),
            Self::Circles {
                back,
                from,
                way,
                shades,
            } => circle_at(own(back), *from, *way).map_or([0.0; 4], |at| shade_at(shades, at)),
            Self::Turn {
                back,
                around,
                start,
                shades,
            } => {
                let to = own(back) - *around;
                let turn = (to.y.atan2(to.x) - start) / std::f32::consts::TAU;
                shade_at(shades, turn.rem_euclid(1.0))
            }
            Self::Picture { back, samples, .. } => {
                let [across, down] = *samples;
                if across == 1 && down == 1 {
                    return self.pixel(own(back));
                }
                let mut sum = Vec4::ZERO;
                for row in 0..down {
                    for column in 0..across {
                        let point = back.transform_point2(Vec2::new(
                            x as f32 + (column as f32 + 0.5) / across as f32,
                            y as f32 + (row as f32 + 0.5) / down as f32,
                        ));
                        sum += Vec4::from(self.pixel(point));
                    }
                }
                (sum / (across * down) as f32).to_array()
            }
        }
    }

    /// The color of a picture at a place in it.
    fn pixel(&self, at: Vec2) -> Color {
        let Self::Picture {
            rgba,
            width,
            part,
            repeats,
            smooth,
            ..
        } = self
        else {
            return [0.0; 4];
        };
        let one = |x: i32, y: i32| {
            let x = fit(x, part.left, part.right, repeats[0]);
            let y = fit(y, part.top, part.bottom, repeats[1]);
            let (Some(x), Some(y)) = (x, y) else {
                return Vec4::ZERO;
            };
            let at = (y * width + x) as usize * 4;
            Vec4::from([0, 1, 2, 3].map(|i| f32::from(rgba[at + i])))
        };
        let color = if *smooth {
            let at = at - 0.5;
            let (corner, share) = (at.floor(), at - at.floor());
            let (x, y) = (corner.x as i32, corner.y as i32);
            // Most often a picture is drawn as large as it is.
            if share.max_element() < NEARLY_WHOLE {
                one(x, y)
            } else {
                let above = one(x, y).lerp(one(x + 1, y), share.x);
                let below = one(x, y + 1).lerp(one(x + 1, y + 1), share.x);
                above.lerp(below, share.y)
            }
        } else {
            one(at.x.floor() as i32, at.y.floor() as i32)
        };
        (color / 255.0).to_array()
    }
}

/// Which pixel of a picture shows at a place that may lie beside it.
fn fit(value: i32, from: i32, to: i32, beyond: Beyond) -> Option<i32> {
    match beyond {
        Beyond::Again => Some(from + (value - from).rem_euclid(to - from)),
        Beyond::Edge => Some(value.clamp(from, to - 1)),
        Beyond::Nothing => (from..to).contains(&value).then_some(value),
    }
}

/// How far a point is on the way from one circle to another.
fn circle_at(point: Vec2, from: Vec3, way: Vec3) -> Option<f32> {
    let to = point - from.truncate();
    let a = way.truncate().length_squared() - way.z * way.z;
    let b = to.dot(way.truncate()) + from.z * way.z;
    let c = to.length_squared() - from.z * from.z;
    let fits = |at: f32| (from.z + at * way.z >= 0.0).then_some(at);
    if a.abs() < 1e-6 {
        return (b != 0.0).then_some(c / (2.0 * b)).and_then(fits);
    }
    let root = (b * b - a * c).max(-1.0);
    if root < 0.0 {
        return None;
    }
    let root = root.sqrt();
    let (one, other) = ((b + root) / a, (b - root) / a);
    fits(one.max(other)).or_else(|| fits(one.min(other)))
}

/// Something drawn on the side: colors that are multiplied with their opacity.
struct Layer {
    area: Area,
    colors: Vec<Color>,
}

impl Layer {
    fn blur(&mut self, size: f32) {
        if size <= 0.0 {
            return;
        }
        let (width, height) = (self.area.width(), self.area.height());
        for weights in blurs(size) {
            blur_lines::<_, Vec4>(&mut self.colors, width, height, &weights);
        }
    }

    /// What `filter` of pages does with colors, one after the other.
    fn change(&mut self, changes: &[f32]) {
        for change in changes.as_chunks::<2>().0 {
            let (kind, by) = (change[0] as u8, change[1]);
            if kind == 0 {
                self.blur(by);
                continue;
            }
            for color in &mut self.colors {
                let share = color[3];
                if share <= 0.0 {
                    continue;
                }
                let own = Vec3::new(color[0], color[1], color[2]) / share;
                let gray = own.dot(Vec3::new(0.2126, 0.7152, 0.0722));
                let new = match kind {
                    1 => own * by,
                    2 => (own - 0.5) * by + 0.5,
                    3 => Vec3::splat(gray).lerp(own, by),
                    4 => own.lerp(Vec3::splat(gray), by.min(1.0)),
                    5 => own.lerp(1.0 - own, by.min(1.0)),
                    6 => turn_hue(own, by),
                    7 => {
                        let warm = Vec3::new(
                            own.dot(Vec3::new(0.393, 0.769, 0.189)),
                            own.dot(Vec3::new(0.349, 0.686, 0.168)),
                            own.dot(Vec3::new(0.272, 0.534, 0.131)),
                        );
                        own.lerp(warm, by.min(1.0))
                    }
                    _ => own,
                };
                let share = if kind == 8 {
                    share * by.min(1.0)
                } else {
                    share
                };
                let new = new.clamp(Vec3::ZERO, Vec3::ONE) * share;
                *color = [new.x, new.y, new.z, share];
            }
        }
    }
}

fn turn_hue(color: Vec3, angle: f32) -> Vec3 {
    let (sin, cos) = angle.sin_cos();
    let axis = Vec3::splat(1.0 / 3f32.sqrt());
    let gray = Vec3::new(0.213, 0.715, 0.072);
    let turned = color * cos + axis.cross(color) * sin + axis * axis.dot(color) * (1.0 - cos);
    // Keeps how bright it is.
    turned + (color - turned).dot(gray)
}

/// What a blur mixes, one after the other: a bell for small ones, and three
/// boxes that come close to one for others.
fn blurs(size: f32) -> Vec<Blur> {
    if size < 2.0 {
        let far = (size * 3.0).ceil() as i32;
        let bell = (-far..=far).map(|at| (-((at * at) as f32) / (2.0 * size * size)).exp());
        let bell: Vec<f32> = bell.collect();
        let sum: f32 = bell.iter().sum();
        return vec![Blur::Weights(bell.iter().map(|part| part / sum).collect())];
    }
    let wide = (size * 3.0 * std::f32::consts::TAU.sqrt() / 4.0 + 0.5) as usize;
    match wide % 2 {
        1 => vec![Blur::Box(wide / 2, wide / 2); 3],
        _ => vec![
            Blur::Box(wide / 2, wide / 2 - 1),
            Blur::Box(wide / 2 - 1, wide / 2),
            Blur::Box(wide / 2, wide / 2),
        ],
    }
}

#[derive(Clone)]
enum Blur {
    Weights(Vec<f32>),
    /// How many before and after count the same.
    Box(usize, usize),
}

/// What can be blurred: colors, or only how much of a pixel is covered.
trait Soft: Copy + Default + Add<Output = Self> + Sub<Output = Self> + Mul<f32, Output = Self> {
    /// Without the tiny negative numbers that adding and taking away leaves.
    fn positive(self) -> Self;
}

impl Soft for Vec4 {
    fn positive(self) -> Self {
        self.max(Self::ZERO)
    }
}

impl Soft for f32 {
    fn positive(self) -> Self {
        self.max(0.0)
    }
}

impl Blur {
    fn line<T: Soft>(&self, from: &[T], to: &mut [T]) {
        let get = |at: i32| match at >= 0 {
            true => from.get(at as usize).copied().unwrap_or_default(),
            false => T::default(),
        };
        match self {
            Self::Weights(weights) => {
                let far = weights.len() as i32 / 2;
                for (at, to) in to.iter_mut().enumerate() {
                    let near = weights.iter().zip(at as i32 - far..);
                    *to = near.fold(T::default(), |sum, (weight, at)| sum + get(at) * *weight);
                }
            }
            Self::Box(before, after) => {
                let (before, after) = (*before as i32, *after as i32);
                let share = 1.0 / (before + after + 1) as f32;
                let mut sum = (0..after).fold(T::default(), |sum, at| sum + get(at));
                for (at, to) in to.iter_mut().enumerate() {
                    let at = at as i32;
                    sum = sum + get(at + after);
                    *to = (sum * share).positive();
                    sum = sum - get(at - before);
                }
            }
        }
    }
}

fn blur_lines<T: Copy, S: Soft + From<T> + Into<T>>(
    pixels: &mut [T],
    width: usize,
    height: usize,
    blur: &Blur,
) {
    let long = width.max(height);
    let (mut from, mut to) = (vec![S::default(); long], vec![S::default(); long]);
    for row in pixels.chunks_exact_mut(width) {
        for (from, pixel) in from.iter_mut().zip(&*row) {
            *from = S::from(*pixel);
        }
        blur.line(&from[..width], &mut to[..width]);
        for (pixel, to) in row.iter_mut().zip(&to) {
            *pixel = (*to).into();
        }
    }
    for column in 0..width {
        for (row, from) in from[..height].iter_mut().enumerate() {
            *from = S::from(pixels[row * width + column]);
        }
        blur.line(&from[..height], &mut to[..height]);
        for (row, to) in to[..height].iter().enumerate() {
            pixels[row * width + column] = (*to).into();
        }
    }
}

/// How far a blur reaches.
fn reach(size: f32) -> i32 {
    (size * 3.0).ceil().clamp(0.0, 4096.0) as i32
}

fn paint(
    studio: &mut Studio,
    head: &Head,
    path: Vec<Command>,
    brush: &[f32],
    dashes: &[f32],
    filter: &[f32],
) {
    let Some(sheet) = studio.sheets.get(&head.canvas) else {
        return;
    };
    let canvas = Area::of(sheet.width, sheet.height);
    let clip = sheet.clip.clone();
    let shown = match &clip {
        Some(clip) => clip.area.within(canvas),
        None => canvas.within(canvas),
    };
    let is_clip = matches!(head.what, What::Clip | What::ClipEvenOdd);
    let Some(shown) = shown else {
        return;
    };

    // Colors that change their surroundings count beyond the canvas as well.
    let has_shadow =
        head.shadow[3] > 0.0 && (head.blur > 0.0 || head.shadow_offset != Vec2::ZERO) && !is_clip;
    let soft: f32 = filter
        .as_chunks::<2>()
        .0
        .iter()
        .filter(|change| change[0] == 0.0)
        .map(|change| change[1])
        .sum();
    let offset = head.shadow_offset.round().as_ivec2();
    let mut limits = shown.grown(reach(soft), reach(soft));
    if has_shadow {
        let far = reach(head.blur / 2.0);
        limits = limits.joined(limits.moved(-offset.x, -offset.y).grown(far, far));
    }

    let words = studio.words.get(&head.words).cloned();
    let made = match &words {
        Some(words) => {
            let narrow = Vec2::new(head.words_scale, 1.0);
            let place = Affine2::from_scale_angle_translation(narrow, 0.0, head.words_at);
            let letters = moved(&words.path, place);
            if head.what == What::Stroke {
                line_cover(&letters, head, dashes, limits)
            } else {
                let all = cover(&moved(&letters, head.matrix), Fill::NonZero, limits);
                let edges = (words.thicker > 0.0).then(|| {
                    // Fonts without bold letters get thicker edges.
                    let edge = Head {
                        width: words.thicker,
                        join: Join::Round,
                        ..*head
                    };
                    line_cover(&letters, &edge, &[], limits)
                });
                Cover::both(all, edges.flatten())
            }
        }
        None => match head.what {
            What::Stroke => {
                let Some(back) = back_from(head.matrix) else {
                    return;
                };
                line_cover(&moved(&path, back), head, dashes, limits)
            }
            What::EvenOdd | What::ClipEvenOdd => cover(&path, Fill::EvenOdd, limits),
            _ => cover(&path, Fill::NonZero, limits),
        },
    };

    if is_clip {
        let mut made = made.unwrap_or(Cover {
            area: Area::of(0, 0),
            shares: Vec::new(),
        });
        if let Some(old) = clip {
            made.change(&old, |new, old| {
                ((u32::from(new) * u32::from(old) + 127) / 255) as u8
            });
        }
        if let Some(sheet) = studio.sheets.get_mut(&head.canvas) {
            sheet.clip = Some(Rc::new(made));
        }
        return;
    }

    let brush = made.as_ref().and_then(|_| Brush::read(studio, head, brush));
    let shape = made.zip(brush);
    if shape.is_none() && !head.mode.is_everywhere() {
        return;
    }
    let Some(sheet) = studio.sheets.get_mut(&head.canvas) else {
        return;
    };
    let mut target = Target {
        width: sheet.width as usize,
        rgba: Rc::make_mut(&mut sheet.rgba).as_mut_slice(),
        clip: clip.as_deref(),
        shown,
        mode: head.mode,
    };
    if !has_shadow && filter.is_empty() {
        match shape {
            Some((cover, brush)) if !head.mode.is_everywhere() => {
                target.shape(&cover, &brush, head.alpha);
            }
            Some((cover, brush)) => target.everywhere(|x, y| {
                let share = f32::from(cover.at(x, y)) / 255.0 * head.alpha;
                match share > 0.0 {
                    true => brush.at(x, y).map(|part| part * share),
                    false => [0.0; 4],
                }
            }),
            None => target.everywhere(|_, _| [0.0; 4]),
        }
        return;
    }

    let Some((cover, brush)) = shape else {
        target.everywhere(|_, _| [0.0; 4]);
        return;
    };
    let mut layer = Layer::of(&cover, &brush, head.alpha, reach(soft));
    layer.change(filter);
    if has_shadow {
        let far = reach(head.blur / 2.0);
        let area = layer.area.grown(far, far);
        // It has one color, so only its opacity is blurred.
        let mut shares = vec![0.0f32; area.width() * area.height()];
        for (row, colors) in layer.colors.chunks_exact(layer.area.width()).enumerate() {
            let start = (row + far as usize) * area.width() + far as usize;
            for (to, from) in shares[start..].iter_mut().zip(colors) {
                *to = from[3];
            }
        }
        if head.blur > 0.0 {
            for blur in blurs(head.blur / 2.0) {
                blur_lines::<_, f32>(&mut shares, area.width(), area.height(), &blur);
            }
        }
        let [r, g, b, a] = head.shadow;
        let color = Vec4::new(r, g, b, 1.0) * a;
        let colors = shares.iter().map(|share| (color * *share).to_array());
        let shadow = Layer {
            area: area.moved(offset.x, offset.y),
            colors: colors.collect(),
        };
        target.layer(&shadow);
    }
    target.layer(&layer);
}

/// The canvas that is drawn into.
struct Target<'a> {
    width: usize,
    rgba: &'a mut [u8],
    clip: Option<&'a Cover>,
    shown: Area,
    mode: Mode,
}

impl Target<'_> {
    fn clip_at(&self, x: i32, y: i32) -> f32 {
        self.clip
            .map_or(1.0, |clip| f32::from(clip.at(x, y)) / 255.0)
    }

    fn mix(&mut self, x: i32, y: i32, color: Color, clip: f32) {
        let at = (y as usize * self.width + x as usize) * 4;
        let pixel = &mut self.rgba[at..at + 4];
        let under = [0, 1, 2, 3].map(|i| f32::from(pixel[i]) / 255.0);
        let mixed = self.mode.mix(under, color);
        for i in 0..4 {
            let value = under[i] + (mixed[i] - under[i]) * clip;
            pixel[i] = (value * 255.0 + 0.5) as u8;
        }
    }

    fn everywhere(&mut self, color: impl Fn(i32, i32) -> Color) {
        let area = self.shown;
        for y in area.top..area.bottom {
            for x in area.left..area.right {
                let clip = self.clip_at(x, y);
                if clip > 0.0 {
                    self.mix(x, y, color(x, y), clip);
                }
            }
        }
    }

    fn layer(&mut self, layer: &Layer) {
        let own = layer.area;
        let color = |x: i32, y: i32| {
            let inside = x >= own.left && y >= own.top && x < own.right && y < own.bottom;
            match inside {
                true => {
                    layer.colors[(y - own.top) as usize * own.width() + (x - own.left) as usize]
                }
                false => [0.0; 4],
            }
        };
        if self.mode.is_everywhere() {
            return self.everywhere(color);
        }
        let Some(area) = own.within(self.shown) else {
            return;
        };
        for y in area.top..area.bottom {
            for x in area.left..area.right {
                let color = color(x, y);
                let clip = self.clip_at(x, y);
                if color[3] > 0.0 && clip > 0.0 {
                    self.mix(x, y, color, clip);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
