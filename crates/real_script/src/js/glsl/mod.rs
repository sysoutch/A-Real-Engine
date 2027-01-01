//! Shaders that pages of three.js bring, in the language of the engine.
//!
//! Such a page writes GLSL, either whole programs or pieces that it puts into
//! those of three.js. The programs that they go into are in `three/chunks.js`
//! and call the engine by names that begin with `engine`, for light, fog and
//! mirror images. What comes out is the second half of a program that starts
//! with `real_engine/src/render/shaders/own/program.wgsl`, see [`ShaderProgram`].

mod names;
#[cfg(test)]
mod tests;
mod words;
mod write;

use std::collections::BTreeMap;
use std::fmt::Write;

use real_engine::prelude::ShaderProgram;

use write::Writer;

/// Vectors that can go from corners to pixels. Also in `real_engine/src/render/shaders/own/program.wgsl`.
const MOST_PASSED: usize = 9;
/// Numbers that a corner can have besides those that every mesh has.
pub(super) const MOST_EXTRAS: usize = 24;

/// Why a shader cannot be shown.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Failed {
    pub line: usize,
    pub message: String,
}

impl Failed {
    fn at(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Base {
    Float,
    Int,
    Uint,
    Bool,
}

#[derive(Debug, Clone, PartialEq)]
enum Type {
    Void,
    One(Base),
    Vector(Base, usize),
    /// Square, and always of floats.
    Matrix(usize),
    Sampler,
    List(Box<Type>, usize),
    Struct(String),
}

const FLOAT: Type = Type::One(Base::Float);
const INT: Type = Type::One(Base::Int);
const BOOL: Type = Type::One(Base::Bool);

const fn vector(size: usize) -> Type {
    Type::Vector(Base::Float, size)
}

impl Base {
    fn wgsl(self) -> &'static str {
        match self {
            Self::Float => "f32",
            Self::Int => "i32",
            Self::Uint => "u32",
            Self::Bool => "bool",
        }
    }
}

impl Type {
    fn from_name(name: &str) -> Option<Self> {
        let sized = |rest: &str| match rest {
            "2" => Some(2),
            "3" => Some(3),
            "4" => Some(4),
            _ => None,
        };
        Some(match name {
            "void" => Self::Void,
            "float" => FLOAT,
            "int" => INT,
            "uint" => Self::One(Base::Uint),
            "bool" => BOOL,
            "sampler2D" => Self::Sampler,
            _ => {
                for (start, base) in [
                    ("vec", Base::Float),
                    ("ivec", Base::Int),
                    ("uvec", Base::Uint),
                    ("bvec", Base::Bool),
                ] {
                    if let Some(size) = name.strip_prefix(start).and_then(sized) {
                        return Some(Self::Vector(base, size));
                    }
                }
                return name.strip_prefix("mat").and_then(sized).map(Self::Matrix);
            }
        })
    }

    fn wgsl(&self) -> String {
        match self {
            Self::Void | Self::Sampler => String::new(),
            Self::One(base) => base.wgsl().into(),
            Self::Vector(base, size) => format!("vec{size}<{}>", base.wgsl()),
            Self::Matrix(size) => format!("mat{size}x{size}<f32>"),
            Self::List(of, count) => format!("array<{}, {count}>", of.wgsl()),
            Self::Struct(name) => format!("S_{name}"),
        }
    }

    /// How many numbers it is made of, if those are all it has.
    fn numbers(&self) -> Option<usize> {
        match self {
            Self::One(_) => Some(1),
            Self::Vector(_, size) => Some(*size),
            Self::Matrix(size) => Some(size * size),
            _ => None,
        }
    }

    fn base(&self) -> Option<Base> {
        match self {
            Self::One(base) | Self::Vector(base, _) => Some(*base),
            Self::Matrix(_) => Some(Base::Float),
            _ => None,
        }
    }

    /// How many vectors one of it takes among the values of a program.
    fn slots(&self) -> usize {
        match self {
            Self::Matrix(size) => *size,
            _ => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Corner,
    Pixel,
}

impl Stage {
    /// What names of this part begin with.
    fn start(self) -> &'static str {
        match self {
            Self::Corner => "v_",
            Self::Pixel => "f_",
        }
    }
}

/// An image that a shader reads by name.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Picture {
    pub name: String,
    /// Which of the images of a material it is. Those that a page adds get
    /// their place when they are read.
    pub at: Option<usize>,
    /// The page counts from the bottom, and the engine from the top.
    pub flipped: bool,
    /// Numbers instead of colors.
    pub data: bool,
    /// The material brings it in any case, such as `map`.
    pub usual: bool,
    /// Its pixels are squares, also from close by.
    pub sharp: bool,
    /// Pages find colors as screens want them in it, and the engine keeps light.
    pub from_screen: bool,
    /// It is what was drawn so far, so what is behind the surface.
    pub behind: bool,
}

/// The images of a material that a page can use for its own, in this order.
const PLACES: [usize; 6] = [4, 5, 3, 2, 1, 0];
/// What the place on an image is counted for where a page says nothing else.
const MAIN_PICTURE: &str = "map";
/// What `chunks.js` asks for, which image of a material it is, and how pages call it. The
/// engine keeps three of theirs in one.
const ASKED: [(&str, usize, &[&str]); 3] = [
    ("bump", 1, &["normalMap"]),
    ("surface", 2, &["roughnessMap", "metalnessMap", "aoMap"]),
    ("glow", 3, &["emissiveMap"]),
];

/// A value that the page gives to its shader.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Given {
    pub name: String,
    /// How it was written, such as `vec3`.
    pub kind: String,
    /// None for a single one.
    pub count: Option<usize>,
    /// The first of its vectors.
    pub slot: usize,
}

/// What both parts of a program share.
#[derive(Default)]
struct Shared {
    pictures: Vec<Picture>,
    values: Vec<Given>,
    slots: usize,
    /// Numbers that corners bring, where each begins, and how many it has.
    extras: Vec<(String, usize, usize)>,
    /// Pixels need to know where the object is and how it is turned.
    pixels_need_model: bool,
    cuts: bool,
}

impl Shared {
    fn value(&mut self, name: &str, kind: &str, of: &Type, count: Option<usize>) -> usize {
        if let Some(known) = self.values.iter().find(|value| value.name == name) {
            return known.slot;
        }
        let slot = self.slots;
        self.slots += of.slots() * count.unwrap_or(1);
        self.values.push(Given {
            name: name.into(),
            kind: kind.into(),
            count,
            slot,
        });
        slot
    }

    /// The place of an image, or none if there is no more room.
    fn place(&mut self, index: usize) -> Option<usize> {
        if let Some(at) = self.pictures[index].at {
            return Some(at);
        }
        let taken = |place: usize, by_usual: bool| {
            let mut all = self.pictures.iter();
            all.any(|one| one.at == Some(place) && (by_usual || !one.usual || place == 0))
        };
        // Without room, those of the page go before the usual ones, except for the first.
        let free = |by_usual: bool| PLACES.into_iter().find(|place| !taken(*place, by_usual));
        let free = free(true).or_else(|| free(false))?;
        self.pictures[index].at = Some(free);
        Some(free)
    }

    /// None if there is no more room.
    fn extra(&mut self, name: &str, size: usize) -> Option<usize> {
        if let Some((_, at, _)) = self.extras.iter().find(|(known, ..)| known == name) {
            return Some(*at);
        }
        let used = self.extras.last().map_or(0, |(_, at, size)| at + size);
        // None of them goes on in the next vector.
        let at = match used % 4 + size > 4 {
            true => used.next_multiple_of(4),
            false => used,
        };
        if at + size > MOST_EXTRAS {
            return None;
        }
        self.extras.push((name.into(), at, size));
        Some(at)
    }
}

pub(super) struct Translated {
    pub program: ShaderProgram,
    /// In the order in which the program wants them.
    pub values: Vec<Given>,
    /// How many vectors those are.
    pub slots: usize,
    /// Names, and how many numbers each corner has of it.
    pub extras: Vec<(String, usize, usize)>,
}

/// Both parts as one program of the engine.
pub(super) fn translate(
    corners: &str,
    pixels: &str,
    pictures: Vec<Picture>,
) -> Result<Translated, String> {
    let mut shared = Shared {
        pictures,
        ..Shared::default()
    };
    let mut part = |stage: Stage, source: &str| {
        let words = words::words(source).map_err(|failed| told(stage, source, &failed))?;
        Writer::new(stage, words, &mut shared)
            .program()
            .map_err(|failed| told(stage, source, &failed))
    };
    let corner = part(Stage::Corner, corners)?;
    let pixel = part(Stage::Pixel, pixels)?;

    let mut code = corner.code + &pixel.code;
    let passed = pass(&corner.passed, &pixel.passed, shared.pixels_need_model)?;
    let put = |code: &mut String, text: std::fmt::Arguments| {
        code.write_fmt(text).expect("text never fails");
    };
    put(
        &mut code,
        format_args!(
            "struct GlueValues {{ slots: array<vec4<f32>, {}> }};\n\
             fn page_corner() {{\n{}v_main();\n{}}}\n\
             fn page_pixels() {{\n{}{}f_main();\n}}\n",
            shared.slots.max(1),
            corner.starts,
            passed.pack,
            passed.unpack,
            pixel.starts,
        ),
    );
    let main = (shared.pictures.iter()).find(|picture| picture.name == MAIN_PICTURE);
    let upright = match main.is_none_or(|picture| picture.flipped) {
        true => "page_flip(page_in.uv)",
        false => "page_in.uv",
    };
    put(
        &mut code,
        format_args!("fn page_map_uv() -> vec2<f32> {{ return {upright}; }}\n"),
    );
    for (what, at, names) in ASKED {
        // Each image of a page can count from another side.
        let mut all = shared.pictures.iter();
        let picture = all.find(|picture| names.contains(&picture.name.as_str()));
        let place = match picture.is_none_or(|picture| picture.flipped) {
            true => "page_flip(place)",
            false => "place",
        };
        let (kind, read) = match what {
            "bump" => (
                "vec3<f32>",
                format!("read_bump(page_image_{at}({place}).xyz)"),
            ),
            _ => ("vec4<f32>", format!("page_image_{at}({place})")),
        };
        put(
            &mut code,
            format_args!("fn page_{what}(place: vec2<f32>) -> {kind} {{ return {read}; }}\n"),
        );
    }
    let own = shared.pictures.iter().filter(|picture| !picture.usual);
    let images = own.filter_map(|one| Some((one.at?, one.name.clone(), one.data)));
    let extras = shared.extras.last().map_or(0, |(_, at, size)| at + size);
    Ok(Translated {
        program: ShaderProgram {
            code,
            passed: passed.count,
            extras: extras.div_ceil(4),
            images: images.collect(),
            cuts: shared.cuts,
            ..ShaderProgram::default()
        },
        values: shared.values,
        slots: shared.slots,
        extras: shared.extras,
    })
}

/// A message with the line that it is about, because the page put that line
/// together from many pieces and has no file to look at.
fn told(stage: Stage, source: &str, failed: &Failed) -> String {
    let part = match stage {
        Stage::Corner => "vertexShader",
        Stage::Pixel => "fragmentShader",
    };
    let line = source.lines().nth(failed.line.saturating_sub(1));
    let line = line.unwrap_or_default().trim();
    format!("{} in the {part}: {line}", failed.message)
}

struct Passed {
    count: usize,
    pack: String,
    unpack: String,
}

/// What goes from corners to pixels, put into as few vectors as possible.
fn pass(
    corner: &BTreeMap<String, Type>,
    pixel: &BTreeMap<String, Type>,
    model: bool,
) -> Result<Passed, String> {
    let mut parts: Vec<(String, String, usize)> = Vec::new();
    for (name, kind) in pixel {
        let written = corner.get(name);
        if written.is_some_and(|other| other != kind) {
            return Err(format!("`{name}` is of two kinds in the two shaders"));
        }
        let from = match written {
            Some(_) => format!("v_{name}"),
            None => format!("{}()", kind.wgsl()),
        };
        match kind {
            &FLOAT => parts.push((from, format!("f_{name}"), 1)),
            Type::Vector(Base::Float, size) => parts.push((from, format!("f_{name}"), *size)),
            Type::Matrix(size) => parts.extend(
                (0..*size).map(|at| (format!("{from}[{at}]"), format!("f_{name}[{at}]"), *size)),
            ),
            Type::List(of, count) if of.base() == Some(Base::Float) => {
                let size = of.numbers().filter(|size| *size <= 4);
                let size = size.ok_or_else(|| format!("`{name}` cannot go to pixels"))?;
                parts.extend(
                    (0..*count)
                        .map(|at| (format!("{from}[{at}]"), format!("f_{name}[{at}]"), size)),
                );
            }
            _ => return Err(format!("`{name}` cannot go to pixels")),
        }
    }
    if model {
        parts.extend((0..4).map(|at| {
            let name = format!("page_model[{at}]");
            (name.clone(), name, 4)
        }));
    }
    // The largest first, then the others fill what is left.
    parts.sort_by_key(|(_, _, size)| std::cmp::Reverse(*size));
    let mut used: Vec<usize> = Vec::new();
    let (mut pack, mut unpack) = (String::new(), String::new());
    for (from, to, size) in parts {
        let free = used.iter().position(|used| used + size <= 4);
        let vector = free.unwrap_or_else(|| {
            used.push(0);
            used.len() - 1
        });
        for letter in 0..size {
            let place = &"xyzw"[used[vector] + letter..][..1];
            let part = match size {
                1 => String::new(),
                _ => format!(".{}", &"xyzw"[letter..][..1]),
            };
            writeln!(pack, "page_pass[{vector}].{place} = {from}{part};").expect("same");
            writeln!(unpack, "{to}{part} = page_pass[{vector}].{place};").expect("same");
        }
        used[vector] += size;
    }
    if used.len() > MOST_PASSED {
        return Err(format!(
            "a shader can hand {MOST_PASSED} vectors from corners to pixels, and this one has {}",
            used.len()
        ));
    }
    Ok(Passed {
        count: used.len(),
        pack,
        unpack,
    })
}
