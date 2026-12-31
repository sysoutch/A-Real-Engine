//! Shader files of a project: a few functions that change how the built-in
//! [`Surface::Lit`](super::Surface::Lit) looks or where its corners are, with
//! named values and images. Light, shadows and fog are not their business.
//!
//! ```text
//! value fill: f32 = 0.7 in 0.0..1.0;  // How full the glass is
//! value liquid: color = #c2410c;
//! image scratches;
//!
//! fn surface(at: Place, look: Look) -> Look { … }
//! fn vertex(point: Point) -> Point { … }
//! ```
//!
//! The file becomes the end of a program that starts with the engine's `shaders`, so its
//! mistakes can be told with the line in the author's own file. All names that it
//! declares get an [`OWN`] in front, or a new function of the engine could take
//! a name that a project already uses.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Display, Write};
use std::sync::{Arc, Mutex, PoisonError};

use bevy_ecs::prelude::Component;
use glam::Vec4;
use serde::{de, ser::SerializeTuple, Deserialize, Deserializer, Serialize, Serializer};
use wgpu::naga;

use super::scene::{srgb, Material};
use super::shaders;

/// How many values a file can have. Also in `shaders/own/surface.wgsl`.
pub const MAX_VALUES: usize = 16;
/// How many images. WebGL2 reads 16 in one program, corners and pixels together,
/// and the engine needs the others.
pub const MAX_IMAGES: usize = 2;

const OWN: &str = "own_";
const SURFACE: &str = "fn surface(at: Place, look: Look) -> Look";
const VERTEX: &str = "fn vertex(point: Point) -> Point";
/// The variables that hold the images. The first takes the place of the height
/// map, which a material with its own shader does not have.
const IMAGE_SLOTS: [&str; MAX_IMAGES] = ["height_texture", "glue_image_1"];

/// The numbers of a material that its own shader reads by name.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShaderValue {
    numbers: Vec4,
    count: usize,
}

impl ShaderValue {
    /// Takes the first four numbers.
    pub fn new(numbers: &[f32]) -> Self {
        let mut all = [0.0; 4];
        for (to, from) in all.iter_mut().zip(numbers) {
            *to = *from;
        }
        Self {
            numbers: all.into(),
            count: numbers.len().clamp(1, 4),
        }
    }

    pub fn numbers(&self) -> &[f32] {
        &AsRef::<[f32; 4]>::as_ref(&self.numbers)[..self.count]
    }

    pub fn numbers_mut(&mut self) -> &mut [f32] {
        &mut AsMut::<[f32; 4]>::as_mut(&mut self.numbers)[..self.count]
    }
}

impl From<f32> for ShaderValue {
    fn from(number: f32) -> Self {
        Self::new(&[number])
    }
}

impl From<Vec4> for ShaderValue {
    fn from(numbers: Vec4) -> Self {
        Self { numbers, count: 4 }
    }
}

/// A single number, or a tuple of two to four.
impl Serialize for ShaderValue {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self.numbers() {
            [number] => to.serialize_f32(*number),
            numbers => {
                let mut tuple = to.serialize_tuple(numbers.len())?;
                for number in numbers {
                    tuple.serialize_element(number)?;
                }
                tuple.end()
            }
        }
    }
}

impl<'de> Deserialize<'de> for ShaderValue {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Numbers;
        impl<'de> de::Visitor<'de> for Numbers {
            type Value = ShaderValue;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a number, or two to four in brackets")
            }

            fn visit_f64<E>(self, number: f64) -> Result<ShaderValue, E> {
                Ok((number as f32).into())
            }

            fn visit_i64<E>(self, number: i64) -> Result<ShaderValue, E> {
                Ok((number as f32).into())
            }

            fn visit_u64<E>(self, number: u64) -> Result<ShaderValue, E> {
                Ok((number as f32).into())
            }

            fn visit_i128<E>(self, number: i128) -> Result<ShaderValue, E> {
                Ok((number as f32).into())
            }

            fn visit_seq<A: de::SeqAccess<'de>>(
                self,
                mut list: A,
            ) -> Result<ShaderValue, A::Error> {
                let mut numbers = Vec::new();
                while let Some(number) = list.next_element::<f32>()? {
                    numbers.push(number);
                }
                match numbers.len() {
                    1..=4 => Ok(ShaderValue::new(&numbers)),
                    count => Err(de::Error::invalid_length(count, &self)),
                }
            }
        }
        from.deserialize_any(Numbers)
    }
}

/// Values of its own for one object, in place of those of its material. Scripts
/// change them while the game runs, such as how full a glass is.
#[derive(Component, Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ShaderValues(pub BTreeMap<String, ShaderValue>);

/// What a value of a shader file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderKind {
    Number,
    /// Two to four numbers.
    Vector(usize),
    /// Linear, with alpha.
    Color,
}

impl ShaderKind {
    pub fn count(self) -> usize {
        match self {
            Self::Number => 1,
            Self::Vector(count) => count,
            Self::Color => 4,
        }
    }

    /// A value as it is written in a file: `0.5`, `(1, 2)` or, for colors,
    /// `#c2410c`.
    pub fn read(self, text: &str) -> Option<ShaderValue> {
        usual_value(self, text.trim())
    }

    fn wgsl(self) -> &'static str {
        match self.count() {
            1 => "f32",
            2 => "vec2<f32>",
            3 => "vec3<f32>",
            _ => "vec4<f32>",
        }
    }
}

/// A value that a shader file offers.
#[derive(Debug, Clone, PartialEq)]
pub struct ShaderField {
    pub name: String,
    pub kind: ShaderKind,
    /// Used where a material says nothing.
    pub usual: ShaderValue,
    pub range: Option<(f32, f32)>,
    /// The comment after it.
    pub help: String,
}

/// An image that a shader file offers. The file reads it like a function:
/// `scratches(at.uv)`.
#[derive(Debug, Clone, PartialEq)]
pub struct ShaderImage {
    pub name: String,
    /// Holds numbers such as directions or heights, not colors.
    pub data: bool,
    pub help: String,
}

/// Where a program reads what the corners of a mesh bring besides the usual. The
/// last two places are those of bones.
pub(super) const EXTRA_PLACES: [u32; 6] = [12, 13, 14, 15, 10, 11];
pub(super) const EXTRAS_WITH_BONES: usize = 4;

/// A program that a script brings instead of a file, such as those of pages
/// made with three.js. It is written in the language of the engine's `shaders`, declares
/// `struct GlueValues` with the `slots` that it reads, and does its work in
/// `page_corner` and `page_pixels`. `shaders/own/program.wgsl` has what it can use.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ShaderProgram {
    pub code: String,
    /// How many vectors go from corners to pixels, up to 9.
    pub passed: usize,
    /// How many vectors each corner of a mesh has to bring in
    /// [`Mesh::extras`](super::Mesh::extras), up to 6. Meshes with bones only
    /// bring the first 4.
    pub extras: usize,
    /// It is for many copies of one thing.
    pub copies: bool,
    /// Which image of the material it is, from 0 to 5, its name in
    /// [`Material::images`](super::Material::images), and whether it holds
    /// numbers instead of colors.
    pub images: Vec<(usize, String, bool)>,
    /// Leaves out some pixels.
    pub cuts: bool,
}

impl ShaderProgram {
    /// Stands for all of it. Those with the same mark are the same program, whoever brought it.
    pub(super) fn mark(&self) -> u64 {
        let rest = (
            self.passed,
            self.extras,
            self.copies,
            &self.images,
            self.cuts,
        );
        // Versions of assets count from 0, and never get as far as this bit.
        fingerprint([&self.code, &format!("{rest:?}")]) | 1 << 63
    }
}

/// A number for some texts, which is the same in every run (FNV-1a).
pub(super) fn fingerprint<const N: usize>(texts: [&str; N]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325;
    for text in texts {
        // A byte that no text has keeps them apart.
        for byte in text.bytes().chain([0xff]) {
            hash = (hash ^ byte as u64).wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
}

/// What is wrong with a shader file.
#[derive(Debug, Clone, PartialEq)]
pub struct ShaderProblem {
    /// In the author's file, from 1.
    pub line: Option<usize>,
    pub message: String,
}

impl ShaderProblem {
    fn at(line: usize, message: impl Into<String>) -> Self {
        Self {
            line: Some(line),
            message: message.into(),
        }
    }
}

impl Display for ShaderProblem {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self.line {
            Some(line) => write!(f, "line {line}: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

/// A shader file, read and checked. See the module's text for how it is written.
#[derive(Debug, Clone, Default)]
pub struct Shader {
    pub fields: Vec<ShaderField>,
    pub images: Vec<ShaderImage>,
    /// Objects with a broken shader get a pattern that nobody overlooks.
    pub problem: Option<ShaderProblem>,
    /// What the engine adds for this file.
    glue: String,
    /// The author's text with other names, and as many lines as before.
    code: String,
    /// Where its two functions are.
    surface: Option<usize>,
    vertex: Option<usize>,
    /// Uses `behind`.
    pub(super) looks_behind: bool,
    /// May be smoother than its material says.
    pub(super) sets_roughness: bool,
    /// A program instead of a file.
    pub(super) whole: Option<Arc<ShaderProgram>>,
    /// The one of `whole`.
    mark: u64,
    /// The program for the picture as the check read it. Reading takes long in
    /// browsers, so the first renderer takes this instead of doing it again.
    read: Arc<Mutex<Option<naga::Module>>>,
}

/// Which program of a shader file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    Picture,
    /// For shadows and the scene depth. They cannot read as much.
    Depth,
}

impl Shader {
    /// Reads a file. One with mistakes is still a shader, see
    /// [`Shader::problem`].
    pub fn new(source: &str) -> Self {
        let mut shader = Self::default();
        if let Err(problem) = shader.read(source).and_then(|()| shader.check()) {
            shader.problem = Some(problem);
        }
        shader
    }

    /// A whole program. Its values are in
    /// [`Material::numbers`](super::Material::numbers).
    pub fn whole(program: impl Into<Arc<ShaderProgram>>) -> Self {
        let program = program.into();
        let mut shader = Self {
            sets_roughness: program.code.contains("page_light("),
            looks_behind: program.code.contains("page_behind("),
            mark: program.mark(),
            whole: Some(program),
            ..Self::default()
        };
        if let Err(problem) = shader.check() {
            shader.problem = Some(problem);
        }
        shader
    }

    /// What programs of the graphics card are kept by. `version` is that of the asset, which files
    /// go by because they change while the editor is open.
    pub(super) fn identity(&self, version: u64) -> u64 {
        match self.whole {
            Some(_) => self.mark,
            None => version,
        }
    }

    /// Stands for a file that is not there.
    pub fn missing(name: &str) -> Self {
        Self {
            problem: Some(ShaderProblem {
                line: None,
                message: format!("there is no shader `{name}`"),
            }),
            ..Self::default()
        }
    }

    /// Whether it moves the corners of meshes.
    pub fn has_vertex(&self) -> bool {
        self.vertex.is_some() || self.whole.is_some()
    }

    pub fn field(&self, name: &str) -> Option<&ShaderField> {
        self.fields.iter().find(|field| field.name == name)
    }

    /// The values as the program reads them. Those of the object come before
    /// those of the material, and what fits nothing is left out.
    pub(super) fn pack(&self, material: &Material, object: Option<&ShaderValues>) -> Vec<Vec4> {
        if let Some(whole) = &self.whole {
            let mut slots = material.numbers.clone();
            slots.resize(whole.slots(), Vec4::ZERO);
            return slots;
        }
        let material = &material.values;
        let mut slots = vec![Vec4::ZERO; MAX_VALUES];
        for (slot, field) in slots.iter_mut().zip(&self.fields) {
            let own = object.and_then(|values| values.0.get(&field.name));
            let fitting = [own, material.get(&field.name)];
            let mut fitting = fitting.into_iter().flatten();
            let value = fitting.find(|value| value.count == field.kind.count());
            *slot = value.unwrap_or(&field.usual).numbers;
        }
        slots
    }

    fn read(&mut self, source: &str) -> Result<(), ShaderProblem> {
        let source = source.trim_start_matches('\u{feff}');
        let mut code = String::with_capacity(source.len() + 256);
        let mut depth = 0i32;
        let mut in_comment = 0u32;
        for (index, line) in source.lines().enumerate() {
            let number = index + 1;
            let outside = depth == 0 && in_comment == 0;
            let plain = without_comments(line, &mut in_comment);
            let (word, rest) = split_word(&plain);
            match word {
                "value" | "image" if outside => {
                    let help = line.split_once("//").map_or("", |(_, help)| help.trim());
                    self.declare(word, rest, help)
                        .map_err(|message| ShaderProblem::at(number, message))?;
                }
                _ => {
                    for letter in plain.chars() {
                        depth += match letter {
                            '{' => 1,
                            '}' => -1,
                            _ => 0,
                        };
                    }
                    code.push_str(&plain);
                }
            }
            code.push('\n');
        }
        let tokens = tokens(&code);
        self.check_words(&code, &tokens)?;
        let mut own: BTreeSet<&str> = BTreeSet::new();
        for (index, token) in tokens.iter().enumerate() {
            let next = declared(&tokens, index);
            let (true, Some(name)) = (token.depth == 0, next) else {
                continue;
            };
            let line = line_of(&code, token.start);
            match (token.text, name) {
                ("fn", "surface") => self.surface = Some(line),
                ("fn", "vertex") => self.vertex = Some(line),
                _ => {}
            }
            let fields = self.fields.iter().map(|field| &field.name);
            let mut names = fields.chain(self.images.iter().map(|image| &image.name));
            if !own.insert(name) || names.any(|known| known == name) {
                let message = format!("the name `{name}` is used twice");
                return Err(ShaderProblem::at(line, message));
            }
        }
        if self.surface.is_none() && self.vertex.is_none() {
            return Err(ShaderProblem {
                line: None,
                message: format!("there is no `{SURFACE}` and no `{VERTEX}`"),
            });
        }
        let used = |name: &str| tokens.iter().any(|token| token.text == name);
        self.looks_behind = used("behind") && !own.contains("behind");
        self.sets_roughness = used("roughness");
        own.extend(self.fields.iter().map(|field| field.name.as_str()));
        own.extend(self.images.iter().map(|image| image.name.as_str()));
        self.code = renamed(&code, &tokens, &own);
        self.glue = self.make_glue();
        Ok(())
    }

    /// Reads what follows `value` or `image` in its line.
    fn declare(&mut self, word: &str, rest: &str, help: &str) -> Result<(), String> {
        let rest = rest.trim();
        let rest = rest.strip_suffix(';').ok_or_else(|| {
            format!("this needs a `;` at the end of the same line: {word} {rest}")
        })?;
        let (name, more) = split_word(rest);
        let is_name = name.chars().next().is_some_and(|c| c.is_ascii_alphabetic());
        if !is_name || name.contains("__") {
            return Err(format!("a name is missing after `{word}`"));
        }
        let fields = self.fields.iter().map(|field| &field.name);
        let mut names = fields.chain(self.images.iter().map(|image| &image.name));
        if names.any(|known| known == name) {
            return Err(format!("the name `{name}` is used twice"));
        }
        let more = more.trim();
        if word == "image" {
            let data = match more.strip_prefix(':').map(str::trim) {
                Some("data") => true,
                Some("color") => false,
                None if more.is_empty() => false,
                _ => return Err(format!("write `image {name};` or `image {name}: data;`")),
            };
            if self.images.len() == MAX_IMAGES {
                return Err(format!("a shader can have {MAX_IMAGES} images"));
            }
            self.images.push(ShaderImage {
                name: name.into(),
                data,
                help: help.into(),
            });
            return Ok(());
        }
        let example = format!("write it like `value {name}: f32 = 0.5 in 0.0..1.0;`");
        let more = more.strip_prefix(':').ok_or_else(|| example.clone())?;
        let (more, range) = match more.rsplit_once(" in ") {
            Some((more, range)) => (more, Some(range)),
            None => (more, None),
        };
        let (kind, usual) = match more.split_once('=') {
            Some((kind, usual)) => (kind.trim(), Some(usual.trim())),
            None => (more.trim(), None),
        };
        let kind = match kind.trim_end_matches("<f32>") {
            "f32" => ShaderKind::Number,
            "color" => ShaderKind::Color,
            "vec2" | "vec2f" => ShaderKind::Vector(2),
            "vec3" | "vec3f" => ShaderKind::Vector(3),
            "vec4" | "vec4f" => ShaderKind::Vector(4),
            other => {
                return Err(format!(
                    "a value can be f32, vec2, vec3, vec4 or color, not `{other}`"
                ))
            }
        };
        let usual = match usual {
            Some(text) => usual_value(kind, text)
                .ok_or_else(|| format!("`{text}` is no {}; {example}", kind.wgsl()))?,
            None if kind == ShaderKind::Color => Vec4::ONE.into(),
            None => ShaderValue::new(&[0.0; 4][..kind.count()]),
        };
        let range = range
            .map(|range| {
                let (low, high) = range.split_once("..")?;
                let number = |text: &str| text.trim().parse::<f32>().ok();
                Some((number(low)?, number(high)?)).filter(|(low, high)| low < high)
            })
            .map(|range| range.ok_or_else(|| example.clone()))
            .transpose()?;
        if self.fields.len() == MAX_VALUES {
            return Err(format!("a shader can have {MAX_VALUES} values"));
        }
        self.fields.push(ShaderField {
            name: name.into(),
            kind,
            usual,
            range,
            help: help.into(),
        });
        Ok(())
    }

    /// Finds what belongs into whole programs only.
    fn check_words(&self, code: &str, tokens: &[Token]) -> Result<(), ShaderProblem> {
        for (index, token) in tokens.iter().enumerate() {
            let attribute = code[..token.start].ends_with('@');
            let message = match token.text {
                "group" | "binding" if attribute => {
                    "a shader file cannot have bindings. Use `value name: f32;` and `image name;`"
                }
                "vertex" | "fragment" | "compute" if attribute => {
                    "a shader file has no entry points, only the functions `surface` and `vertex`"
                }
                "enable" | "requires" | "diagnostic" | "override"
                    if token.depth == 0 && declared(tokens, index).is_none() =>
                {
                    "this cannot be used in a shader file"
                }
                _ => continue,
            };
            return Err(ShaderProblem::at(line_of(code, token.start), message));
        }
        Ok(())
    }

    fn make_glue(&self) -> String {
        let mut text = String::new();
        let mut load = String::new();
        for (index, field) in self.fields.iter().enumerate() {
            let (name, kind) = (&field.name, field.kind.wgsl());
            let part = [".x", ".xy", ".xyz", ""][field.kind.count() - 1];
            writeln!(text, "var<private> {OWN}{name}: {kind};").expect("text never fails");
            writeln!(load, "{OWN}{name} = glue_values.slots[{index}]{part};").expect("same");
        }
        for (image, slot) in self.images.iter().zip(IMAGE_SLOTS) {
            writeln!(
                text,
                "fn {OWN}{}(uv: vec2<f32>) -> vec4<f32> {{ return textureSample({slot}, color_sampler, uv); }}",
                image.name
            )
            .expect("same");
        }
        let surface = match self.surface {
            Some(_) => "own_surface(at, look)",
            None => "look",
        };
        let vertex = match self.vertex {
            Some(_) => "own_vertex(point)",
            None => "point",
        };
        writeln!(
            text,
            "fn glue_load() {{\n{load}}}\n\
             fn glue_surface(at: Place, look: Look) -> Look {{ return {surface}; }}\n\
             fn glue_vertex(point: Point) -> Point {{ return {vertex}; }}"
        )
        .expect("same");
        text
    }

    /// A whole program, and how many lines come before the author's.
    pub(super) fn program(&self, part: Part) -> (String, usize) {
        let mut text = String::from(
            // Images may be read inside of an `if`. Browsers refuse that
            // otherwise, and Windows does not, so authors would not notice.
            "diagnostic(off, derivative_uniformity);\n",
        );
        if let Some(whole) = &self.whole {
            let ending = match part {
                Part::Picture => shaders::PROGRAM_PICTURE,
                Part::Depth => shaders::PROGRAM_DEPTH,
            };
            let glue = whole.glue();
            let around = [shaders::PROGRAM, ending, &glue];
            text.push_str(&shaders::needed_by(&[&around[..], &[&whole.code]].concat()));
            text.extend(around);
            let before = text.matches('\n').count();
            text.push_str(&whole.code);
            return (text, before);
        }
        let ending = match part {
            Part::Picture => shaders::SURFACE_PICTURE,
            Part::Depth => shaders::SURFACE_DEPTH,
        };
        let around = [shaders::SURFACE, ending, &self.glue];
        text.push_str(&shaders::needed_by(&[&around[..], &[&self.code]].concat()));
        text.extend(around);
        let before = text.matches('\n').count();
        text.push_str(&self.code);
        (text, before)
    }

    /// The same, read already. `None` if it has mistakes.
    pub(super) fn module(&self, part: Part) -> Option<naga::Module> {
        let kept = match part {
            Part::Picture => self.take_read(),
            Part::Depth => None,
        };
        kept.or_else(|| naga::front::wgsl::parse_str(&self.program(part).0).ok())
    }

    /// What the check kept, which is gone from here then.
    pub(super) fn take_read(&self) -> Option<naga::Module> {
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        read.take()
    }

    /// Finds mistakes without a graphics card.
    fn check(&self) -> Result<(), ShaderProblem> {
        let (text, before) = self.program(Part::Picture);
        let line = |location: Option<naga::SourceLocation>| {
            location.map(|location| location.line_number as usize)
        };
        let module = naga::front::wgsl::parse_str(&text).map_err(|error| {
            // The first label often says more, such as what was expected.
            let label = error.labels().next().map(|(_, label)| label.to_string());
            let mut message = error.message().to_string();
            if let Some(label) = label.filter(|label| {
                let says_more = !label.is_empty() && !label.starts_with("invalid");
                says_more && !message.contains(label.as_str())
            }) {
                write!(message, " ({label})").expect("text never fails");
            }
            self.problem_at(line(error.location(&text)), before, &message)
        })?;
        let flags = naga::valid::ValidationFlags::all();
        let can = naga::valid::Capabilities::empty();
        let checked = naga::valid::Validator::new(flags, can).validate(&module);
        if let (Ok(_), Some(line)) = (&checked, mixed_logic(&text)) {
            let message = "`&&` and `||` next to each other need parentheses, or browsers \
                refuse the shader";
            return Err(self.problem_at(Some(line), before, message));
        }
        if checked.is_ok() {
            let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
            *read = Some(module);
        }
        checked.map(|_| ()).map_err(|error| {
            // The innermost reason is the one an author can do something about.
            let mut reasons = vec![error.as_inner().to_string()];
            let mut inner: Option<&dyn std::error::Error> =
                std::error::Error::source(error.as_inner());
            while let Some(reason) = inner {
                reasons.push(reason.to_string());
                inner = reason.source();
            }
            let tail = reasons.split_off(reasons.len().saturating_sub(2));
            // The first place is often a whole function, the smallest is right.
            let places = error.spans().map(|(span, _)| span);
            let smallest = places
                .filter_map(|span| Some((span.to_range()?.len(), span)))
                .filter(|(length, _)| *length > 0)
                .min_by_key(|(length, _)| *length);
            let place = smallest.map(|(_, span)| span.location(&text));
            self.problem_at(line(place), before, &in_plain_words(&tail.join(": ")))
        })
    }

    /// A problem that a compiler found. `line` is in the whole program.
    pub(super) fn problem_at(
        &self,
        line: Option<usize>,
        before: usize,
        message: &str,
    ) -> ShaderProblem {
        let message = message.replace(OWN, "");
        let message = message.trim();
        match line {
            Some(line) if line > before => ShaderProblem::at(line - before, message),
            // The engine calls the two functions. When that does not fit, they
            // are not written as they should be.
            Some(line) if line + self.glue.matches('\n').count() > before => {
                let (at, wanted) = match (self.surface, self.vertex) {
                    (_, Some(at)) if message.contains("vertex") || self.surface.is_none() => {
                        (at, VERTEX)
                    }
                    (at, _) => (at.unwrap_or(1), SURFACE),
                };
                ShaderProblem::at(at, format!("this has to be `{wanted}`. {message}"))
            }
            _ => ShaderProblem {
                line: None,
                message: message.into(),
            },
        }
    }
}

impl ShaderProgram {
    /// How many vectors of values it reads.
    fn slots(&self) -> usize {
        let start = "slots: array<vec4<f32>, ";
        let count = self.code.split_once(start).map(|(_, rest)| rest);
        let count = count.and_then(|rest| rest.split('>').next()?.parse().ok());
        count.unwrap_or(1)
    }

    /// Its connections, which depend on how much it brings along.
    fn glue(&self) -> String {
        let mut text = format!("const PAGE_COPIES: bool = {};\n", self.copies);
        let mut put = |line: std::fmt::Arguments| {
            text.write_fmt(line).expect("text never fails");
            text.push('\n');
        };
        put(format_args!(
            "struct PageVaryings {{\n\
             @builtin(position) clip: vec4<f32>,\n\
             @location(0) world: vec3<f32>,\n\
             @location(1) normal: vec3<f32>,\n\
             @location(2) @interpolate(perspective, centroid) uv: vec2<f32>,\n\
             @location(3) color: vec4<f32>,\n\
             @location(4) origin: vec3<f32>,\n\
             @location(5) @interpolate(flat) object: vec3<f32>,"
        ));
        for at in 0..self.passed {
            let location = at + 6;
            put(format_args!("@location({location}) more_{at}: vec4<f32>,"));
        }
        put(format_args!(
            "}};\nfn page_packed(made: PageVaryings) -> PageVaryings {{"
        ));
        put(format_args!("var out = made;"));
        for at in 0..self.passed {
            put(format_args!("out.more_{at} = page_pass[{at}];"));
        }
        put(format_args!(
            "return out;\n}}\nfn page_unpacked(in: PageVaryings) {{"
        ));
        for at in 0..self.passed {
            put(format_args!("page_pass[{at}] = in.more_{at};"));
        }
        put(format_args!("}}"));
        let read = |most: usize| {
            let (mut inputs, mut load) = (String::new(), String::new());
            for (at, place) in EXTRA_PLACES[..most].iter().take(self.extras).enumerate() {
                write!(inputs, ", @location({place}) extra_{at}: vec4<f32>").expect("same");
                write!(load, "page_extra[{at}] = extra_{at}; ").expect("same");
            }
            (inputs, load)
        };
        let (inputs, load) = read(EXTRA_PLACES.len());
        let (bone_inputs, bone_load) = read(EXTRAS_WITH_BONES);
        put(format_args!(
            "@vertex\n\
             fn vs_own(v: VertexIn, i: InstanceIn{inputs}) -> PageVaryings {{\n\
             {load}return page_vertex(v, i, model_matrix(i));\n}}\n\
             @vertex\n\
             fn vs_own_skinned(v: VertexIn, i: InstanceIn, bones: BonesIn{bone_inputs}) -> PageVaryings {{\n\
             {bone_load}return page_vertex(v, i, skin_matrix(i, bones));\n}}"
        ));
        text
    }
}

/// The checker counts expressions and functions, which means nothing to anybody
/// who only sees the file.
fn in_plain_words(message: &str) -> String {
    for (theirs, ours) in [
        (
            "doesn't match the type stored in",
            "this is of another type than what it is put into",
        ),
        (
            "does not match the declared return type",
            "what is returned is of another type than the function says",
        ),
    ] {
        if message.contains(theirs) {
            return ours.into();
        }
    }
    // Leaves out numbers such as `[127]`.
    let mut text = String::with_capacity(message.len());
    let mut rest = message;
    while let Some(start) = rest.find('[') {
        let (before, from) = rest.split_at(start);
        let end = from[1..].find(|c: char| !c.is_ascii_digit()).unwrap_or(0) + 1;
        text.push_str(before);
        if end > 1 && from[end..].starts_with(']') {
            text.truncate(text.trim_end().len());
            rest = &from[end + 1..];
        } else {
            text.push('[');
            rest = &from[1..];
        }
    }
    text + rest
}

/// `0.5`, `(1, 2)`, `vec2(1.0, 2.0)` or, for colors, `#c2410c`.
fn usual_value(kind: ShaderKind, text: &str) -> Option<ShaderValue> {
    if let (ShaderKind::Color, Some(code)) = (kind, text.strip_prefix('#')) {
        if !code.is_ascii() || !matches!(code.len(), 6 | 8) {
            return None;
        }
        let part = |at: usize| match code.get(at..at + 2) {
            Some(pair) => u8::from_str_radix(pair, 16).ok(),
            None => Some(255),
        };
        let [r, g, b, a] = [part(0)?, part(2)?, part(4)?, part(6)?].map(|c| c as f32 / 255.0);
        return Some(srgb(r, g, b).truncate().extend(a).into());
    }
    let inside = match text.split_once('(') {
        Some((before, rest)) if before.is_empty() || before.starts_with("vec") => {
            rest.trim_end().strip_suffix(')')?
        }
        Some(_) => return None,
        None => text,
    };
    let numbers = inside.split(',').map(|part| part.trim().parse::<f32>());
    let mut numbers = numbers.collect::<Result<Vec<_>, _>>().ok()?;
    if kind == ShaderKind::Color && numbers.len() == 3 {
        numbers.push(1.0);
    }
    let fits = numbers.len() == kind.count() && numbers.iter().all(|n| n.is_finite());
    fits.then(|| ShaderValue::new(&numbers))
}

/// The first word, and what follows it.
fn split_word(text: &str) -> (&str, &str) {
    let text = text.trim_start();
    let end = text.find(|c: char| !c.is_ascii_alphanumeric() && c != '_');
    text.split_at(end.unwrap_or(text.len()))
}

/// Puts spaces in the place of comments, so that everything stays where it is.
/// `open` counts comments that go on in the next line.
fn without_comments(line: &str, open: &mut u32) -> String {
    let mut text = String::with_capacity(line.len());
    let mut letters = line.chars().peekable();
    while let Some(letter) = letters.next() {
        match (letter, letters.peek()) {
            ('/', Some('/')) if *open == 0 => break,
            ('/', Some('*')) => {
                letters.next();
                *open += 1;
                text.push_str("  ");
            }
            ('*', Some('/')) if *open > 0 => {
                letters.next();
                *open -= 1;
                text.push_str("  ");
            }
            _ if *open > 0 => text.push(' '),
            _ => text.push(letter),
        }
    }
    text
}

struct Token<'a> {
    text: &'a str,
    start: usize,
    /// How many `{` are open.
    depth: u32,
    /// The name of a part of something: `look.color`, or in a `struct`.
    is_part: bool,
}

/// All words of a program without comments.
fn tokens(code: &str) -> Vec<Token<'_>> {
    let mut found: Vec<Token> = Vec::new();
    let mut depth = 0u32;
    let mut in_struct = false;
    let mut before = ' ';
    let mut at = 0;
    while let Some(letter) = code[at..].chars().next() {
        if letter.is_alphabetic() || letter == '_' {
            let rest = &code[at..];
            let end = rest.find(|c: char| !c.is_alphanumeric() && c != '_');
            let text = &rest[..end.unwrap_or(rest.len())];
            let next = rest[text.len()..].trim_start().chars().next();
            in_struct |= depth == 0 && text == "struct";
            found.push(Token {
                text,
                start: at,
                depth,
                is_part: before == '.' || (in_struct && depth > 0 && next == Some(':')),
            });
            at += text.len();
            before = 'a';
            continue;
        }
        if letter.is_ascii_digit() {
            // With what belongs to it, such as in `1.0f` or `0xff`.
            let rest = &code[at..];
            let end = rest.find(|c: char| !c.is_ascii_alphanumeric());
            at += end.unwrap_or(rest.len());
            before = '0';
            continue;
        }
        match letter {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                in_struct &= depth > 0;
            }
            _ => {}
        }
        if !letter.is_whitespace() {
            before = letter;
        }
        at += letter.len_utf8();
    }
    found
}

/// The name that a word such as `fn` or `const` declares.
fn declared<'a>(tokens: &[Token<'a>], index: usize) -> Option<&'a str> {
    let next = |by: usize| tokens.get(index + by).map(|token| token.text);
    match tokens[index].text {
        "fn" | "const" | "struct" | "alias" => next(1),
        // `var<private> name`
        "var" => match next(1) {
            Some("private" | "workgroup" | "storage" | "uniform") => next(2),
            name => name,
        },
        _ => None,
    }
}

fn line_of(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

fn renamed(code: &str, tokens: &[Token], own: &BTreeSet<&str>) -> String {
    let mut text = String::with_capacity(code.len() + tokens.len());
    let mut done = 0;
    for token in tokens {
        if !token.is_part && own.contains(token.text) {
            text.push_str(&code[done..token.start]);
            text.push_str(OWN);
            done = token.start;
        }
    }
    text.push_str(&code[done..]);
    text
}

/// The line where `&&` and `||` meet without parentheses. Only browsers insist
/// on them, so nobody would notice on a computer.
fn mixed_logic(text: &str) -> Option<usize> {
    // What was used so far, for each bracket that is open.
    let mut used = vec![None];
    for (index, line) in text.lines().enumerate() {
        let code = line.split("//").next().unwrap_or_default().as_bytes();
        let mut at = 0;
        while at < code.len() {
            match code[at] {
                b'(' | b'[' => used.push(None),
                b')' | b']' if used.len() > 1 => {
                    used.pop();
                }
                b';' | b'{' | b'}' => used = vec![None],
                b',' | b'=' if code.get(at + 1) != Some(&b'=') => {
                    // Not the end of `==`, `<=` and the like, which are parts of a condition.
                    let compares = code[at] == b'='
                        && at > 0
                        && matches!(code[at - 1], b'=' | b'!' | b'<' | b'>');
                    if let (false, Some(last)) = (compares, used.last_mut()) {
                        *last = None;
                    }
                }
                sign @ (b'&' | b'|') if code.get(at + 1) == Some(&sign) => {
                    let last = used.last_mut().expect("one is always left");
                    if last.is_some_and(|other| other != sign) {
                        return Some(index + 1);
                    }
                    *last = Some(sign);
                    at += 1;
                }
                _ => {}
            }
            at += 1;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problem(source: &str) -> String {
        let shader = Shader::new(source);
        shader.problem.expect("it has a mistake").to_string()
    }

    const GOOD: &str = "\
// Everything a file can have, with names the engine uses too.
value fill: f32 = 0.7 in 0.0..1.0;  // How full it is
value tilt: vec2 = (0.5, -1);
value color: color = #ff8000;
value foam: color = (1, 0.5, 0.25);
image noise;
image bumps: data; // Directions

const waves: f32 = 3.0;
struct Material { color: vec3<f32>, fill: f32, };
/* fn surface() {
*/
fn shade(m: Material) -> vec3<f32> {
    return m.color * m.fill;
}

fn surface(at: Place, look: Look) -> Look {
    var out = look;
    out.color = shade(Material(color.rgb, fill * waves)) + foam.rgb * noise(at.uv).rgb;
    if at.front {
        out.normal = bumped(at, bumps(at.uv * tilt).xyz * 2.0 - 1.0);
    }
    out.behind = behind(at, tilt) * fbm(at.uv);
    return out;
}

fn vertex(point: Point) -> Point {
    var out = point;
    out.position.y += sin(point.time) * fill;
    return out;
}
";

    #[test]
    fn browsers_get_parentheses_between_and_and_or() {
        for text in [
            &*shaders::engine(false),
            shaders::OVERLAY,
            shaders::PROGRAM,
            shaders::PROGRAM_PICTURE,
            shaders::PROGRAM_DEPTH,
        ] {
            assert_eq!(mixed_logic(text), None);
        }
        assert_eq!(mixed_logic("a\nb = c && d\n  || e;"), Some(3));
        assert_eq!(mixed_logic("a = (b && c) || d; e = f && g;"), None);
        assert_eq!(mixed_logic("f(a && b, c || d);"), None);
        assert_eq!(mixed_logic("a && b == c || d"), Some(1));
        let source = "fn surface(at: Place, look: Look) -> Look {
            var out = look;
            if at.front && look.color.x > 0.5 || look.color.y > 0.5 { out.color *= 2.0; }
            return out;
        }";
        let problem = Shader::new(source).problem.expect("a browser refuses it");
        assert_eq!(problem.line, Some(3));
        assert!(
            problem.message.contains("parentheses"),
            "{}",
            problem.message
        );
    }

    /// Graphics cards may read more, so only a browser would notice.
    #[test]
    fn webgl_has_room_for_all_images() {
        let source = format!("image a;\nimage b;\n{SURFACE} {{ return look; }}");
        let (text, _) = Shader::new(&source).program(Part::Picture);
        let module = naga::front::wgsl::parse_str(&text).unwrap();
        let images = module.global_variables.iter().filter(|(_, variable)| {
            // The kept shadows are for a pass of their own, and the bones for the
            // program of the corners, which has as much room again.
            let elsewhere = ["still_shadows", "bone_texture"];
            let kept = variable
                .name
                .as_deref()
                .is_some_and(|name| elsewhere.contains(&name));
            let kind = &module.types[variable.ty].inner;
            matches!(kind, naga::TypeInner::Image { .. }) && !kept
        });
        assert!(images.count() <= 16);
    }

    #[test]
    fn good_files_are_read_with_values_images_and_help() {
        for source in [GOOD.to_string(), GOOD.replace('\n', "\r\n")] {
            let shader = Shader::new(&source);
            assert_eq!(shader.problem, None);
            let names: Vec<_> = shader.fields.iter().map(|f| f.name.as_str()).collect();
            assert_eq!(names, ["fill", "tilt", "color", "foam"]);
            let fill = shader.field("fill").unwrap();
            assert_eq!(fill.range, Some((0.0, 1.0)));
            assert_eq!(fill.help, "How full it is");
            assert_eq!(shader.fields[1].usual.numbers(), [0.5, -1.0]);
            assert_eq!(shader.fields[2].usual.numbers()[2..], [0.0, 1.0]);
            assert!(shader.images[1].data && !shader.images[0].data);
            assert!(shader.has_vertex() && shader.looks_behind);
        }
    }

    #[test]
    fn the_program_for_shadows_is_right_too() {
        let shader = Shader::new(GOOD);
        let (text, before) = shader.program(Part::Depth);
        let module = naga::front::wgsl::parse_str(&text).unwrap();
        let flags = naga::valid::ValidationFlags::all();
        let can = naga::valid::Capabilities::empty();
        naga::valid::Validator::new(flags, can)
            .validate(&module)
            .unwrap();
        // The author's first line comes right after the engine's.
        let line = GOOD.lines().position(|line| line.starts_with("const"));
        let line = text.lines().nth(before + line.unwrap()).unwrap();
        assert_eq!(line, "const own_waves: f32 = 3.0;");
    }

    #[test]
    fn problems_name_the_line_in_the_file() {
        let body = |line: &str| {
            format!("fn surface(at: Place, look: Look) -> Look {{\n    var out = look;\n    {line}\n    return out;\n}}\n")
        };
        for (line, words) in [
            ("out.colour = vec3(1.0);", "colour"),
            ("out.color = tint;", "tint"),
            ("out.color = 1.0;", ""),
            ("out.alpha = 1.0", ""),
            ("out.color = vec3(1.0) * at.front;", ""),
        ] {
            let text = problem(&body(line));
            println!("{text}");
            assert!(text.contains(words), "{text}");
            // A missing `;` is noticed at the next word.
            let expected = ["line 3: ", "line 4: "];
            assert!(expected.iter().any(|e| text.starts_with(e)), "{text}");
            assert!(!text.contains("own_") && !text.contains("glue_"), "{text}");
        }
    }

    #[test]
    fn mistakes_around_the_functions_are_explained() {
        let good = "fn surface(at: Place, look: Look) -> Look { return look; }";
        for (source, words) in [
            ("", "there is no `fn surface"),
            (
                "\nfn surface(at: Place) -> f32 { return 1.0; }",
                "line 2: this has to be `fn surface",
            ),
            (
                "fn vertex(p: Point) -> f32 { return 1.0; }",
                "line 1: this has to be `fn vertex",
            ),
            (
                &format!("value a: f32 = 1\n{good}"),
                "line 1: this needs a `;`",
            ),
            (
                &format!("value a: float = 1;\n{good}"),
                "line 1: a value can be",
            ),
            (
                &format!("value a: vec2 = 1;\n{good}"),
                "line 1: `1` is no vec2",
            ),
            (
                &format!("value a: f32 = 1 in 3;\n{good}"),
                "line 1: write it like",
            ),
            (
                &format!("value a: f32;\nvalue a: f32;\n{good}"),
                "line 2: the name `a`",
            ),
            (
                &format!("value a: f32;\n{good}\nfn a() {{}}"),
                "line 3: the name `a`",
            ),
            (
                &format!("{good}\n@group(0) @binding(3) var x: sampler;"),
                "line 2: a shader file cannot have bindings",
            ),
            (
                &format!("{good}\n@fragment fn fs() {{}}"),
                "line 2: a shader file has no entry",
            ),
            (
                &format!("image a;\nimage b;\nimage c;\n{good}"),
                "line 3: a shader can have 2",
            ),
        ] {
            let text = problem(source);
            assert!(text.contains(words), "{text}\ninstead of {words}");
        }
    }

    #[test]
    fn values_of_an_object_come_before_those_of_its_material() {
        let shader = Shader::new(
            "value a: f32 = 1;\nvalue b: f32 = 2;\nvalue c: vec2 = (3, 3);\n\
             fn surface(at: Place, look: Look) -> Look { return look; }",
        );
        let values = BTreeMap::from([
            ("a".to_string(), 10.0.into()),
            // Of another kind than the file wants by now.
            ("c".to_string(), 5.0.into()),
        ]);
        let material = Material {
            values,
            ..Material::lit(Vec4::ONE)
        };
        let object = ShaderValues(BTreeMap::from([("b".into(), 20.0.into())]));
        let packed = shader.pack(&material, Some(&object));
        assert_eq!([packed[0].x, packed[1].x, packed[2].x], [10.0, 20.0, 3.0]);
    }
}
