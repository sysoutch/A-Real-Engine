//! Reads GLSL from start to end and writes the same in WGSL. Every value
//! carries what kind it is, because WGSL is stricter about mixing them.

use std::collections::BTreeMap;
use std::fmt::Write;

use super::words::{strength, Placed, Word};
use super::{names, vector, Base, Failed, Picture, Shared, Stage, Type, BOOL, FLOAT, INT};

type Result<T> = std::result::Result<T, Failed>;

/// Where the values of a program are.
const SLOTS: &str = "glue_values.slots";

pub(super) struct Part {
    pub code: String,
    /// What has to happen before `main`.
    pub starts: String,
    pub passed: BTreeMap<String, Type>,
}

#[derive(Debug, Clone)]
struct Value {
    code: String,
    kind: Type,
    /// Several letters after a vector, such as `v.xz`: the vector and the
    /// letters. WGSL cannot write to those at once.
    letters: Option<(String, String)>,
    /// A list among the values of the program: where it begins.
    slot: Option<usize>,
}

impl Value {
    fn new(code: impl Into<String>, kind: Type) -> Self {
        Self {
            code: code.into(),
            kind,
            letters: None,
            slot: None,
        }
    }
}

#[derive(Debug, Clone)]
enum Global {
    Usual(Type),
    /// The kind as it was written, and how many.
    Uniform(Type, String, Option<usize>),
    Attribute(Type),
    Passed(Type),
    /// Another name for the color of a pixel.
    Pixel,
}

#[derive(Debug, Clone)]
struct Function {
    inputs: Vec<(Type, bool)>,
    result: Type,
    code: String,
}

pub(super) struct Writer<'a> {
    stage: Stage,
    words: Vec<Placed>,
    at: usize,
    shared: &'a mut Shared,
    globals: BTreeMap<String, Global>,
    /// Whole numbers that never change, for the sizes of lists.
    wholes: BTreeMap<String, String>,
    functions: BTreeMap<String, Vec<Function>>,
    structs: BTreeMap<String, Vec<(String, Type)>>,
    /// Names inside of functions, innermost last: what they are called, and
    /// their kind.
    scopes: Vec<BTreeMap<String, (String, Type)>>,
    /// What has to happen before the statement that is being read.
    before: Vec<String>,
    helpers: usize,
    out: String,
    starts: String,
    passed: BTreeMap<String, Type>,
}

impl<'a> Writer<'a> {
    pub fn new(stage: Stage, words: Vec<Placed>, shared: &'a mut Shared) -> Self {
        Self {
            stage,
            words,
            at: 0,
            shared,
            globals: BTreeMap::new(),
            wholes: BTreeMap::new(),
            functions: BTreeMap::new(),
            structs: BTreeMap::new(),
            scopes: Vec::new(),
            before: Vec::new(),
            helpers: 0,
            out: String::new(),
            starts: String::new(),
            passed: BTreeMap::new(),
        }
    }

    pub fn program(mut self) -> Result<Part> {
        while self.at < self.words.len() {
            self.outside()?;
        }
        if !self.functions.contains_key("main") {
            return Err(self.failed("there is no `main`"));
        }
        Ok(Part {
            code: self.out,
            starts: self.starts,
            passed: self.passed,
        })
    }

    // ------------------------------------------------------------- words

    fn failed(&self, message: impl Into<String>) -> Failed {
        let place = self.words.get(self.at).or(self.words.last());
        Failed::at(place.map_or(1, |word| word.line), message)
    }

    fn peek(&self) -> Option<&Word> {
        self.words.get(self.at).map(|placed| &placed.word)
    }

    fn sees(&self, sign: &str) -> bool {
        matches!(self.peek(), Some(Word::Sign(next)) if *next == sign)
    }

    fn sees_name(&self, ahead: usize) -> Option<&str> {
        match &self.words.get(self.at + ahead)?.word {
            Word::Name(name) => Some(name),
            _ => None,
        }
    }

    fn takes(&mut self, sign: &str) -> bool {
        let is = self.sees(sign);
        self.at += is as usize;
        is
    }

    fn takes_name(&mut self, name: &str) -> bool {
        let is = self.sees_name(0) == Some(name);
        self.at += is as usize;
        is
    }

    fn needs(&mut self, sign: &str) -> Result<()> {
        match self.takes(sign) {
            true => Ok(()),
            false => Err(self.failed(format!("a `{sign}` is missing"))),
        }
    }

    fn name(&mut self) -> Result<String> {
        let name = self.sees_name(0).map(String::from);
        self.at += 1;
        name.ok_or_else(|| {
            self.at -= 1;
            self.failed("a name is missing")
        })
    }

    fn helper(&mut self) -> String {
        self.helpers += 1;
        format!("t{}", self.helpers)
    }

    fn put(&mut self, text: impl AsRef<str>) {
        self.out.push_str(text.as_ref());
        self.out.push('\n');
    }

    /// Writes what has to happen first.
    fn put_before(&mut self) {
        for line in std::mem::take(&mut self.before) {
            self.put(line);
        }
    }

    // ------------------------------------------------------------- kinds

    fn kind_named(&self, name: &str) -> Option<Type> {
        Type::from_name(name).or_else(|| {
            let known = self.structs.contains_key(name);
            known.then(|| Type::Struct(name.into()))
        })
    }

    /// Words that say how exact something is and the like.
    fn skip_extras(&mut self) {
        while let Some("highp" | "mediump" | "lowp" | "invariant" | "smooth" | "centroid") =
            self.sees_name(0)
        {
            self.at += 1;
        }
    }

    fn kind(&mut self) -> Result<(Type, String)> {
        self.skip_extras();
        let name = self.name()?;
        let kind = self.kind_named(&name).ok_or_else(|| {
            self.at -= 1;
            self.failed(format!("`{name}` is not known"))
        })?;
        // `float[3] name`
        let kind = self.sizes(kind)?;
        Ok((kind, name))
    }

    /// The numbers in square brackets after a name or a kind.
    fn sizes(&mut self, mut kind: Type) -> Result<Type> {
        while self.takes("[") {
            let mut value = String::new();
            while !self.sees("]") {
                let word = self.peek().cloned();
                let word = word.ok_or_else(|| self.failed("a `]` is missing"))?;
                let text = match &word {
                    Word::Int(digits) => digits.clone(),
                    Word::Uint(digits) => digits.trim_end_matches('u').into(),
                    Word::Sign(sign) => sign.to_string(),
                    Word::Name(name) => self
                        .wholes
                        .get(name)
                        .cloned()
                        .ok_or_else(|| self.failed(format!("`{name}` is no fixed number")))?,
                    Word::Float(_) => return Err(self.failed("this size is no whole number")),
                };
                value += &text;
                self.at += 1;
            }
            self.needs("]")?;
            let count = whole(&value).filter(|count| (1..=1024).contains(count));
            let count = count.ok_or_else(|| self.failed("the size of this list is not known"))?;
            kind = Type::List(Box::new(kind), count as usize);
        }
        Ok(kind)
    }

    // ----------------------------------------------------------- outside

    /// One declaration or function.
    fn outside(&mut self) -> Result<()> {
        if self.takes(";") {
            return Ok(());
        }
        if self.takes_name("precision") {
            while !self.takes(";") {
                self.at += 1;
                if self.at > self.words.len() {
                    return Err(self.failed("a `;` is missing"));
                }
            }
            return Ok(());
        }
        if self.takes_name("layout") {
            while !self.takes(")") {
                self.at += 1;
                if self.at > self.words.len() {
                    return Err(self.failed("a `)` is missing"));
                }
            }
        }
        self.skip_extras();
        if self.takes_name("flat") {
            return Err(self.failed("`flat` values cannot go to pixels"));
        }
        if self.takes_name("struct") {
            return self.structure();
        }
        let corner = self.stage == Stage::Corner;
        let role = match self.sees_name(0) {
            Some(role @ ("uniform" | "attribute" | "varying" | "const")) => role.to_string(),
            Some("in") if corner => "attribute".into(),
            Some("out") if corner => "varying".into(),
            Some("in") => "varying".into(),
            Some("out") => "pixel".into(),
            _ => String::new(),
        };
        self.at += !role.is_empty() as usize;
        let (kind, written) = self.kind()?;
        if role.is_empty()
            && matches!(&self.words.get(self.at + 1), Some(next) if next.word == Word::Sign("("))
        {
            return self.function(kind);
        }
        loop {
            let name = self.name()?;
            let whole_kind = self.sizes(kind.clone())?;
            self.declare(&role, name, &written, whole_kind)?;
            if !self.takes(",") {
                return self.needs(";");
            }
        }
    }

    fn structure(&mut self) -> Result<()> {
        let name = self.name()?;
        self.needs("{")?;
        let mut parts = Vec::new();
        while !self.takes("}") {
            let (kind, _) = self.kind()?;
            loop {
                let part = self.name()?;
                let kind = self.sizes(kind.clone())?;
                parts.push((part, kind));
                if !self.takes(",") {
                    break;
                }
            }
            self.needs(";")?;
        }
        self.needs(";")?;
        let fields: Vec<_> = parts
            .iter()
            .map(|(part, kind)| format!("m_{part}: {}", kind.wgsl()))
            .collect();
        // Both parts of a program may have the same one.
        let known = format!("{}{name}", self.stage.start());
        self.put(format!("struct S_{known} {{ {} }};", fields.join(", ")));
        self.structs.insert(name, parts);
        Ok(())
    }

    /// How a kind is written, with the names of this part.
    fn written(&self, kind: &Type) -> String {
        match kind {
            Type::Struct(name) => format!("S_{}{name}", self.stage.start()),
            Type::List(of, count) => format!("array<{}, {count}>", self.written(of)),
            _ => kind.wgsl(),
        }
    }

    fn declare(&mut self, role: &str, name: String, written: &str, kind: Type) -> Result<()> {
        let code = format!("{}{name}", self.stage.start());
        match role {
            "uniform" => {
                let (of, count) = match kind {
                    Type::List(of, count) => (*of, Some(count)),
                    one => (one, None),
                };
                if of.numbers().is_none() && of != Type::Sampler {
                    return Err(self.failed(format!("`{name}` has parts, which are not read here")));
                }
                let made = Global::Uniform(of, written.into(), count);
                self.globals.insert(name, made);
            }
            "attribute" => {
                self.globals.insert(name, Global::Attribute(kind));
            }
            "varying" => {
                self.put(format!("var<private> {code}: {};", self.written(&kind)));
                self.globals.insert(name, Global::Passed(kind));
            }
            "pixel" => {
                self.globals.insert(name, Global::Pixel);
            }
            _ => {
                let kind_code = self.written(&kind);
                let value = match self.takes("=") {
                    true => Some(self.expression()?),
                    false => None,
                };
                if !self.before.is_empty() {
                    return Err(self.failed("this is too much for a value outside of functions"));
                }
                match value {
                    Some(value) if role == "const" && !matches!(kind, Type::List(..)) => {
                        if kind == INT {
                            let digits = value.code.replace("i32", "");
                            self.wholes.insert(name.clone(), digits);
                        }
                        self.put(format!("const {code}: {kind_code} = {};", value.code));
                    }
                    Some(value) => {
                        self.put(format!("var<private> {code}: {kind_code};"));
                        writeln!(self.starts, "{code} = {};", value.code)
                            .expect("text never fails");
                    }
                    None => self.put(format!("var<private> {code}: {kind_code};")),
                }
                self.globals.insert(name, Global::Usual(kind));
            }
        }
        Ok(())
    }

    fn function(&mut self, result: Type) -> Result<()> {
        let name = self.name()?;
        self.needs("(")?;
        let mut inputs = Vec::new();
        let mut inside = BTreeMap::new();
        let mut copies = String::new();
        let mut heads = Vec::new();
        if self.sees_name(0) == Some("void") {
            self.at += 1;
        }
        while !self.takes(")") {
            self.takes_name("const");
            let changes = self.takes_name("out") || self.takes_name("inout");
            self.takes_name("in");
            self.takes_name("const");
            let (kind, _) = self.kind()?;
            let input = match self.sees_name(0) {
                Some(_) => self.name()?,
                None => format!("unused{}", inputs.len()),
            };
            let kind = self.sizes(kind)?;
            if kind == Type::Sampler {
                return Err(self.failed("images cannot be handed to functions"));
            }
            let code = self.written(&kind);
            match changes {
                true => {
                    heads.push(format!("p_{input}: ptr<function, {code}>"));
                    inside.insert(input.clone(), (format!("(*p_{input})"), kind.clone()));
                }
                false => {
                    heads.push(format!("i_{input}: {code}"));
                    writeln!(copies, "var p_{input} = i_{input};").expect("text never fails");
                    inside.insert(input.clone(), (format!("p_{input}"), kind.clone()));
                }
            }
            inputs.push((kind, changes));
            if !self.takes(",") {
                self.needs(")")?;
                break;
            }
        }
        let known = self.functions.entry(name.clone()).or_default();
        let same = |function: &&Function| function.inputs == inputs;
        let code = match known.iter().find(same) {
            Some(known) => known.code.clone(),
            None => {
                let number = match known.len() {
                    0 => String::new(),
                    others => format!("_{}", others + 1),
                };
                let code = format!("{}{name}{number}", self.stage.start());
                known.push(Function {
                    inputs,
                    result: result.clone(),
                    code: code.clone(),
                });
                code
            }
        };
        if self.takes(";") {
            return Ok(());
        }
        let gives = match &result {
            Type::Void => String::new(),
            kind => format!(" -> {}", self.written(kind)),
        };
        self.put(format!(
            "fn {code}({}){gives} {{\n{copies}",
            heads.join(", ")
        ));
        self.needs("{")?;
        self.scopes = vec![inside];
        self.until_closed()?;
        self.scopes.clear();
        self.put("}");
        Ok(())
    }

    // -------------------------------------------------------- statements

    fn until_closed(&mut self) -> Result<()> {
        while !self.takes("}") {
            if self.at >= self.words.len() {
                return Err(self.failed("a `}` is missing"));
            }
            self.statement()?;
        }
        Ok(())
    }

    /// A statement in curly brackets, whether it has them or not.
    fn block(&mut self) -> Result<()> {
        self.scopes.push(BTreeMap::new());
        self.put("{");
        match self.takes("{") {
            true => self.until_closed()?,
            false => self.statement()?,
        }
        self.put("}");
        self.scopes.pop();
        Ok(())
    }

    /// Something in brackets that is true or not.
    fn question(&mut self) -> Result<String> {
        self.needs("(")?;
        let value = self.expression()?;
        self.needs(")")?;
        Ok(value.code)
    }

    /// Loops ask again and again, so nothing can happen before.
    fn nothing_before(&self) -> Result<()> {
        match self.before.is_empty() {
            true => Ok(()),
            false => Err(self.failed("this is too much for the head of a loop")),
        }
    }

    fn statement(&mut self) -> Result<()> {
        if self.sees("{") {
            return self.block();
        }
        if self.takes(";") {
            return Ok(());
        }
        match self.sees_name(0) {
            Some("if") => {
                self.at += 1;
                let question = self.question()?;
                self.put_before();
                self.put(format!("if ({question})"));
                self.block()?;
                if self.takes_name("else") {
                    self.put("else {");
                    self.scopes.push(BTreeMap::new());
                    self.statement()?;
                    self.scopes.pop();
                    self.put("}");
                }
                return Ok(());
            }
            Some("for") => return self.for_loop(),
            Some("while") => {
                self.at += 1;
                let question = self.question()?;
                self.nothing_before()?;
                self.put(format!("while ({question})"));
                return self.block();
            }
            Some("do") => {
                self.at += 1;
                self.put("loop {");
                self.block()?;
                if !self.takes_name("while") {
                    return Err(self.failed("a `while` is missing after `do`"));
                }
                let question = self.question()?;
                self.nothing_before()?;
                self.put(format!("continuing {{ break if !({question}); }}\n}}"));
                return self.needs(";");
            }
            Some("return") => {
                self.at += 1;
                if self.takes(";") {
                    self.put("return;");
                    return Ok(());
                }
                let value = self.expression()?;
                self.put_before();
                self.put(format!("return {};", value.code));
                return self.needs(";");
            }
            Some(word @ ("break" | "continue" | "discard")) => {
                let word = format!("{word};");
                self.shared.cuts |= word == "discard;";
                self.at += 1;
                self.put(word);
                return self.needs(";");
            }
            Some("switch") => return Err(self.failed("`switch` is not known here, use `if`")),
            _ => {}
        }
        match self.is_declaration() {
            true => self.local()?,
            false => {
                self.expression_statement()?;
                self.put_before();
            }
        }
        self.needs(";")
    }

    fn is_declaration(&self) -> bool {
        match self.sees_name(0) {
            Some("const" | "highp" | "mediump" | "lowp") => true,
            Some(name) => {
                let next = self.words.get(self.at + 1).map(|next| &next.word);
                self.kind_named(name).is_some()
                    && matches!(next, Some(Word::Name(_) | Word::Sign("[")))
            }
            None => false,
        }
    }

    /// Declares names inside of a function.
    fn local(&mut self) -> Result<()> {
        self.takes_name("const");
        let (kind, _) = self.kind()?;
        loop {
            let name = self.name()?;
            let kind = self.sizes(kind.clone())?;
            let value = match self.takes("=") {
                true => Some(self.expression()?),
                false => None,
            };
            self.put_before();
            let written = self.written(&kind);
            let scope = self.scopes.last_mut().expect("there is a function");
            // The same name may be there from before, such as `float n` in a
            // piece that is put in twice.
            let code = format!("p_{name}");
            scope.insert(name, (code.clone(), kind));
            match value {
                Some(value) => self.put(format!("var {code}: {written} = {};", value.code)),
                None => self.put(format!("var {code}: {written};")),
            }
            if !self.takes(",") {
                return Ok(());
            }
        }
    }

    fn for_loop(&mut self) -> Result<()> {
        self.at += 1;
        self.needs("(")?;
        self.put("{");
        self.scopes.push(BTreeMap::new());
        if !self.sees(";") {
            match self.is_declaration() {
                true => self.local()?,
                false => self.expression_statement()?,
            }
            self.put_before();
        }
        self.needs(";")?;
        let question = match self.sees(";") {
            true => "true".into(),
            false => self.expression()?.code,
        };
        self.nothing_before()?;
        self.needs(";")?;
        if !self.sees(")") {
            self.expression_statement()?;
            while self.takes(",") {
                self.expression_statement()?;
            }
        }
        let step = std::mem::take(&mut self.before);
        self.needs(")")?;
        self.put("loop {");
        self.put(format!("if (!({question})) {{ break; }}"));
        self.block()?;
        self.put(format!("continuing {{ {} }}\n}}\n}}", step.join(" ")));
        self.scopes.pop();
        Ok(())
    }

    /// Something that is done for what it changes. It ends up in `before`.
    fn expression_statement(&mut self) -> Result<()> {
        // `i++` would keep the old number for nobody.
        let value = self.assignment(true)?;
        // What gives nothing or is only read was already dealt with.
        let _ = value;
        Ok(())
    }

    // ------------------------------------------------------- expressions

    fn expression(&mut self) -> Result<Value> {
        self.assignment(false)
    }

    fn assignment(&mut self, unused: bool) -> Result<Value> {
        let left = self.choice(unused)?;
        let Some(Word::Sign(sign)) = self.peek() else {
            return Ok(left);
        };
        let how = match *sign {
            "=" => "",
            "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "<<=" | ">>=" => {
                &sign[..sign.len() - 1]
            }
            _ => return Ok(left),
        };
        self.at += 1;
        let right = self.assignment(false)?;
        let right = match how {
            "" => right,
            how => self.pair(left.clone(), how, right)?,
        };
        self.assign(&left, right.code);
        Ok(left)
    }

    fn assign(&mut self, to: &Value, code: String) {
        let Some((vector, letters)) = &to.letters else {
            self.before.push(format!("{} = {code};", to.code));
            return;
        };
        let helper = self.helper();
        self.before.push(format!("let {helper} = {code};"));
        for (at, letter) in letters.chars().enumerate() {
            let from = &"xyzw"[at..][..1];
            self.before
                .push(format!("{vector}.{letter} = {helper}.{from};"));
        }
    }

    fn choice(&mut self, unused: bool) -> Result<Value> {
        let question = self.pairs(0, unused)?;
        if !self.takes("?") {
            return Ok(question);
        }
        let yes = self.assignment(false)?;
        self.needs(":")?;
        let no = self.assignment(false)?;
        let (yes, no) = self.alike(yes, no);
        if yes.kind != no.kind {
            return Err(self.failed("the two sides of `?` are of different kinds"));
        }
        if matches!(yes.kind, Type::One(_) | Type::Vector(..)) {
            let code = format!("select({}, {}, {})", no.code, yes.code, question.code);
            return Ok(Value::new(code, yes.kind));
        }
        let helper = self.helper();
        let (yes_code, no_code) = (yes.code, no.code);
        self.before.push(format!(
            "var {helper} = {no_code};\nif ({}) {{ {helper} = {yes_code}; }}",
            question.code
        ));
        Ok(Value::new(helper, yes.kind))
    }

    fn pairs(&mut self, least: u8, unused: bool) -> Result<Value> {
        let mut left = self.sign_before(unused)?;
        while let Some(Word::Sign(sign)) = self.peek() {
            let sign = *sign;
            let Some(strength) = strength(sign).filter(|strength| *strength > least) else {
                break;
            };
            self.at += 1;
            let right = self.pairs(strength, false)?;
            left = self.pair(left, sign, right)?;
        }
        Ok(left)
    }

    /// Two sides of the same kind, if one of them is a number that can become
    /// that of the other. Some drivers let `2 * x` through.
    fn alike(&self, left: Value, right: Value) -> (Value, Value) {
        let turned = |value: Value, other: &Value| match (value.kind.base(), other.kind.base()) {
            (Some(Base::Int), Some(Base::Float)) if value.kind == INT => {
                Value::new(format!("f32({})", value.code), FLOAT)
            }
            _ => value,
        };
        let new_left = turned(left, &right);
        let new_right = turned(right, &new_left);
        (new_left, new_right)
    }

    fn pair(&mut self, left: Value, sign: &str, right: Value) -> Result<Value> {
        let (left, right) = self.alike(left, right);
        let (a, b) = (&left.code, &right.code);
        let is_vector = |kind: &Type| matches!(kind, Type::Vector(..));
        let wrong = |me: &Self| Err(me.failed(format!("`{sign}` does not fit between these two")));
        Ok(match sign {
            "&&" | "||" => Value::new(format!("({a} {sign} {b})"), BOOL),
            "^^" => Value::new(format!("({a} != {b})"), BOOL),
            "==" | "!=" => {
                if left.kind != right.kind || left.kind.numbers().is_none() {
                    return wrong(self);
                }
                let all = if sign == "==" { "all" } else { "any" };
                match is_vector(&left.kind) {
                    true => Value::new(format!("{all}({a} {sign} {b})"), BOOL),
                    false => Value::new(format!("({a} {sign} {b})"), BOOL),
                }
            }
            "<" | ">" | "<=" | ">=" => {
                if left.kind != right.kind || is_vector(&left.kind) {
                    return wrong(self);
                }
                Value::new(format!("({a} {sign} {b})"), BOOL)
            }
            "<<" | ">>" => Value::new(format!("({a} {sign} u32({b}))"), left.kind),
            _ => {
                let kind = match (&left.kind, sign, &right.kind) {
                    (Type::Matrix(size), "*", Type::Vector(Base::Float, other))
                    | (Type::Vector(Base::Float, other), "*", Type::Matrix(size))
                        if size == other =>
                    {
                        vector(*size)
                    }
                    (Type::Matrix(_), "/", &FLOAT) => {
                        let code = format!("({a} * (1.0 / {b}))");
                        return Ok(Value::new(code, left.kind));
                    }
                    (Type::Matrix(_), "*", &FLOAT) => left.kind.clone(),
                    (&FLOAT, "*", Type::Matrix(_)) => right.kind.clone(),
                    (one, _, other) if one == other && one.numbers().is_some() => one.clone(),
                    (Type::Vector(base, _), _, Type::One(other)) if base == other => {
                        left.kind.clone()
                    }
                    (Type::One(base), _, Type::Vector(other, _)) if base == other => {
                        right.kind.clone()
                    }
                    _ => return wrong(self),
                };
                Value::new(format!("({a} {sign} {b})"), kind)
            }
        })
    }

    fn sign_before(&mut self, unused: bool) -> Result<Value> {
        let sign = match self.peek() {
            Some(Word::Sign(sign @ ("+" | "-" | "!" | "~" | "++" | "--"))) => *sign,
            _ => return self.after(unused),
        };
        self.at += 1;
        let value = self.sign_before(false)?;
        Ok(match sign {
            "+" => value,
            "++" | "--" => {
                self.step(&value, sign);
                value
            }
            _ => Value::new(format!("({sign}{})", value.code), value.kind),
        })
    }

    fn step(&mut self, value: &Value, sign: &str) {
        let one = match value.kind.base() {
            Some(Base::Float) => "1.0",
            Some(Base::Uint) => "1u",
            _ => "1",
        };
        let code = format!("{} {} {one}", value.code, &sign[..1]);
        self.assign(value, code);
    }

    /// A value and what follows it: letters, places in lists, `++`.
    fn after(&mut self, unused: bool) -> Result<Value> {
        let mut value = self.first()?;
        loop {
            if self.takes(".") {
                let name = self.name()?;
                value = self.part(value, &name)?;
            } else if self.takes("[") {
                let place = self.expression()?;
                self.needs("]")?;
                value = self.element(value, &place.code)?;
            } else if self.sees("++") || self.sees("--") {
                let sign = if self.sees("++") { "++" } else { "--" };
                self.at += 1;
                if unused {
                    self.step(&value, sign);
                    return Ok(value);
                }
                let helper = self.helper();
                self.before.push(format!("let {helper} = {};", value.code));
                self.step(&value, sign);
                return Ok(Value::new(helper, value.kind));
            } else {
                return Ok(value);
            }
        }
    }

    fn part(&mut self, value: Value, name: &str) -> Result<Value> {
        if let Type::Struct(of) = &value.kind {
            let parts = self.structs.get(of);
            let kind = parts.and_then(|parts| parts.iter().find(|(part, _)| part == name));
            let kind = kind.map(|(_, kind)| kind.clone());
            let kind = kind.ok_or_else(|| self.failed(format!("there is no part `{name}`")))?;
            return Ok(Value::new(format!("{}.m_{name}", value.code), kind));
        }
        if name == "length" {
            if let (Type::List(_, count), true) = (&value.kind, self.takes("(")) {
                let count = count.to_string();
                self.needs(")")?;
                return Ok(Value::new(count, INT));
            }
        }
        let Type::Vector(base, size) = value.kind else {
            return Err(self.failed(format!("`.{name}` does not fit here")));
        };
        let letter = |letter: char| {
            let sets = ["xyzw", "rgba", "stpq"];
            sets.iter().find_map(|set| set.find(letter))
        };
        let places: Option<Vec<usize>> = name.chars().map(letter).collect();
        let places = places.filter(|all| all.len() <= 4 && all.iter().all(|at| *at < size));
        let places = places.ok_or_else(|| self.failed(format!("`.{name}` does not fit here")))?;
        let letters: String = places.iter().map(|at| &"xyzw"[*at..][..1]).collect();
        let code = format!("{}.{letters}", value.code);
        Ok(match places.len() {
            1 => Value::new(code, Type::One(base)),
            count => Value {
                letters: Some(match &value.letters {
                    // `v.xyz.xy`
                    Some((vector, before)) => {
                        let all = places.iter().map(|at| &before[*at..][..1]);
                        (vector.clone(), all.collect())
                    }
                    None => (value.code, letters),
                }),
                ..Value::new(code, Type::Vector(base, count))
            },
        })
    }

    fn element(&mut self, value: Value, place: &str) -> Result<Value> {
        let kind = match &value.kind {
            Type::List(of, _) => (**of).clone(),
            Type::Matrix(size) => vector(*size),
            Type::Vector(base, _) => Type::One(*base),
            _ => return Err(self.failed("this is no list")),
        };
        if let Some(slot) = value.slot {
            let step = kind.slots();
            let first = match step {
                1 => format!("{slot} + i32({place})"),
                _ => format!("{slot} + {step} * i32({place})"),
            };
            return Ok(Value::new(from_slots(&kind, &first), kind));
        }
        let element = Value::new(format!("{}[{place}]", value.code), kind);
        Ok(element)
    }

    fn first(&mut self) -> Result<Value> {
        let word = self.peek().cloned();
        let word = word.ok_or_else(|| self.failed("something is missing at the end"))?;
        self.at += 1;
        Ok(match word {
            Word::Float(digits) => Value::new(digits, FLOAT),
            Word::Int(digits) => Value::new(digits, INT),
            Word::Uint(digits) => Value::new(digits, Type::One(Base::Uint)),
            Word::Sign("(") => {
                let value = self.expression()?;
                self.needs(")")?;
                Value {
                    letters: value.letters,
                    slot: value.slot,
                    ..Value::new(format!("({})", value.code), value.kind)
                }
            }
            Word::Sign(sign) => {
                self.at -= 1;
                return Err(self.failed(format!("`{sign}` is not expected here")));
            }
            Word::Name(name) if name == "true" || name == "false" => Value::new(name, BOOL),
            Word::Name(name) => {
                let is_kind = self.kind_named(&name).is_some();
                if is_kind && (self.sees("(") || self.sees("[")) {
                    self.at -= 1;
                    let kind = match self.sees_list() {
                        Some(kind) => kind?,
                        None => self.kind()?.0,
                    };
                    self.needs("(")?;
                    let inputs = self.inputs()?;
                    return self.construct(kind, inputs);
                }
                match self.takes("(") {
                    true => self.call(&name)?,
                    false => self.named(&name)?,
                }
            }
        })
    }

    /// `float[](1.0, 2.0)` says by its numbers how long it is.
    fn sees_list(&mut self) -> Option<Result<Type>> {
        let is = |ahead: usize, sign| {
            let next = self.words.get(self.at + ahead);
            next.is_some_and(|next| next.word == Word::Sign(sign))
        };
        if !(is(1, "[") && is(2, "]")) {
            return None;
        }
        let kind = self.kind_named(self.sees_name(0)?)?;
        self.at += 3;
        // Counts what is between the brackets.
        let (mut open, mut count, mut at) = (0, 1, self.at);
        loop {
            match self.words.get(at).map(|placed| &placed.word) {
                Some(Word::Sign("(" | "[")) => open += 1,
                Some(Word::Sign(")" | "]")) => open -= 1,
                Some(Word::Sign(",")) if open == 1 => count += 1,
                None => return Some(Err(self.failed("a `)` is missing"))),
                _ => {}
            }
            at += 1;
            if open == 0 {
                return Some(Ok(Type::List(Box::new(kind), count)));
            }
        }
    }

    fn inputs(&mut self) -> Result<Vec<Value>> {
        let mut all = Vec::new();
        self.takes_name("void");
        while !self.takes(")") {
            all.push(self.expression()?);
            if !self.takes(",") {
                self.needs(")")?;
                break;
            }
        }
        Ok(all)
    }

    // ------------------------------------------------------------- names

    fn named(&mut self, name: &str) -> Result<Value> {
        for scope in self.scopes.iter().rev() {
            if let Some((code, kind)) = scope.get(name) {
                return Ok(Value::new(code.clone(), kind.clone()));
            }
        }
        let known = names::known(self.stage, name);
        let global = self.globals.get(name).cloned();
        if let Some(known) = known.filter(|known| known.always || global.is_none()) {
            self.shared.pixels_need_model |= known.of_model;
            return Ok(Value::new(known.code, known.kind));
        }
        if name == "clippingPlanes" && global.is_none() {
            let kind = Type::List(Box::new(vector(4)), 4);
            return Ok(Value::new("page_planes()", kind));
        }
        let code = format!("{}{name}", self.stage.start());
        Ok(match global {
            Some(Global::Usual(kind)) => Value::new(code, kind),
            Some(Global::Pixel) => Value::new("page_pixel", vector(4)),
            Some(Global::Passed(kind)) => {
                self.passed.insert(name.into(), kind.clone());
                Value::new(code, kind)
            }
            Some(Global::Attribute(kind)) => {
                let size = kind.numbers().filter(|size| *size <= 4);
                let base = kind.base();
                let (Some(size), Some(base)) = (size, base) else {
                    return Err(self.failed(format!("corners cannot bring `{name}`")));
                };
                let at = self.shared.extra(name, size);
                let at = at.ok_or_else(|| self.failed("corners bring too many numbers"))?;
                let letters = &"xyzw"[at % 4..][..size];
                let code = format!("page_extra[{}].{letters}", at / 4);
                match base {
                    Base::Float => Value::new(code, kind),
                    _ => Value::new(format!("{}({code})", kind.wgsl()), kind),
                }
            }
            Some(Global::Uniform(Type::Sampler, ..)) => {
                return Err(self.failed(format!("the image `{name}` can only be read")));
            }
            Some(Global::Uniform(kind, written, count)) => {
                let slot = self.shared.value(name, &written, &kind, count);
                match count {
                    None => Value::new(from_slots(&kind, &slot.to_string()), kind),
                    Some(count) => Value {
                        slot: Some(slot),
                        ..Value::new(name, Type::List(Box::new(kind), count))
                    },
                }
            }
            None => {
                self.at -= 1;
                return Err(self.failed(format!("`{name}` is not known")));
            }
        })
    }

    // ------------------------------------------------------------- calls

    /// `vec3(…)`, `float(…)` and the like.
    fn construct(&mut self, kind: Type, inputs: Vec<Value>) -> Result<Value> {
        let written = self.written(&kind);
        let codes = |inputs: &[Value]| {
            let all: Vec<_> = inputs.iter().map(|input| input.code.as_str()).collect();
            all.join(", ")
        };
        let code = match (&kind, &inputs[..]) {
            (_, []) => return Err(self.failed("something is missing between the brackets")),
            (Type::One(_), [one]) => match &one.kind {
                Type::Vector(..) => format!("{written}({}.x)", one.code),
                Type::One(_) => format!("{written}({})", one.code),
                _ => return Err(self.failed("this cannot become a number")),
            },
            (Type::Vector(_, size), [one]) => match &one.kind {
                Type::Vector(_, given) if given > size => {
                    format!("{written}({}.{})", one.code, &"xyzw"[..*size])
                }
                // All the same. WGSL wants the right kind of number for that.
                Type::One(base) if Some(*base) != kind.base() => {
                    let to = kind.base().expect("vectors have one").wgsl();
                    format!("{written}({to}({}))", one.code)
                }
                _ => format!("{written}({})", one.code),
            },
            (Type::Vector(base, _), several) => {
                let parts = several.iter().map(|part| match &part.kind {
                    kind if kind.base() == Some(*base) => part.code.clone(),
                    Type::Vector(_, size) => {
                        format!("{}({})", Type::Vector(*base, *size).wgsl(), part.code)
                    }
                    _ => format!("{}({})", base.wgsl(), part.code),
                });
                format!("{written}({})", parts.collect::<Vec<_>>().join(", "))
            }
            (Type::Matrix(size), [one]) => match &one.kind {
                Type::Matrix(given) if given == size => one.code.clone(),
                Type::Matrix(given) if given > size => {
                    let letters = &"xyzw"[..*size];
                    let columns = (0..*size).map(|at| format!("{}[{at}].{letters}", one.code));
                    format!("{written}({})", columns.collect::<Vec<_>>().join(", "))
                }
                Type::One(_) => {
                    let cells = (0..size * size).map(|at| match at % (size + 1) {
                        0 => format!("f32({})", one.code),
                        _ => "0.0".into(),
                    });
                    format!("{written}({})", cells.collect::<Vec<_>>().join(", "))
                }
                _ => return Err(self.failed("this cannot become a matrix")),
            },
            (Type::Matrix(_) | Type::Struct(_) | Type::List(..), several) => {
                format!("{written}({})", codes(several))
            }
            _ => return Err(self.failed("this cannot be made like that")),
        };
        Ok(Value::new(code, kind))
    }

    fn call(&mut self, name: &str) -> Result<Value> {
        if name.starts_with("texture") || name == "texelFetch" {
            return self.image(name);
        }
        let inputs = self.inputs()?;
        if let Some(own) = self.functions.get(name) {
            let fits = |function: &&Function| {
                let kinds = function.inputs.iter().map(|(kind, _)| kind);
                kinds.eq(inputs.iter().map(|input| &input.kind))
            };
            let Some(function) = own.iter().find(fits).cloned() else {
                return Err(self.failed(format!("`{name}` does not take these")));
            };
            return Ok(self.call_own(&function, &inputs));
        }
        if let Some((code, kinds, result)) = names::engine(name) {
            if !kinds.iter().eq(inputs.iter().map(|input| &input.kind)) {
                return Err(self.failed(format!("`{name}` does not take these")));
            }
            let function = Function {
                inputs: kinds.iter().map(|kind| (kind.clone(), false)).collect(),
                result,
                code: code.into(),
            };
            return Ok(self.call_own(&function, &inputs));
        }
        self.built_in(name, inputs)
    }

    fn call_own(&mut self, function: &Function, inputs: &[Value]) -> Value {
        let mut codes = Vec::new();
        let mut back = Vec::new();
        for (input, (_, changes)) in inputs.iter().zip(&function.inputs) {
            if !changes {
                codes.push(input.code.clone());
                continue;
            }
            let helper = self.helper();
            self.before.push(format!("var {helper} = {};", input.code));
            codes.push(format!("&{helper}"));
            back.push((input.clone(), helper));
        }
        let code = format!("{}({})", function.code, codes.join(", "));
        if function.result == Type::Void {
            self.before.push(format!("{code};"));
        }
        if back.is_empty() || function.result == Type::Void {
            for (to, from) in back {
                self.assign(&to, from);
            }
            return Value::new(code, function.result.clone());
        }
        let helper = self.helper();
        self.before.push(format!("let {helper} = {code};"));
        for (to, from) in back {
            self.assign(&to, from);
        }
        Value::new(helper, function.result.clone())
    }

    fn image(&mut self, call: &str) -> Result<Value> {
        let name = self.name()?;
        let is_image = matches!(
            self.globals.get(&name),
            Some(Global::Uniform(Type::Sampler, ..))
        );
        let mut pictures = self.shared.pictures.iter();
        let known = pictures.position(|picture| picture.name == name);
        let Some(known) = known else {
            self.at -= 1;
            return Err(self.failed(match is_image {
                true => format!("the image `{name}` was not given"),
                false => format!("`{name}` is no image"),
            }));
        };
        let Picture {
            flipped,
            sharp,
            from_screen,
            behind,
            ..
        } = self.shared.pictures[known];
        // What is behind is no image of the material.
        let at = match behind {
            true => 0,
            false => (self.shared.place(known))
                .ok_or_else(|| self.failed("a material has no room for so many images"))?,
        };
        let mut inputs = Vec::new();
        while self.takes(",") {
            inputs.push(self.expression()?);
        }
        self.needs(")")?;
        if self.stage == Stage::Corner {
            return Err(self.failed("corners cannot read images here"));
        }
        if call == "textureSize" {
            let code = match behind {
                true => "page_behind_size()".into(),
                false => format!("page_size_{at}()"),
            };
            return Ok(Value::new(code, Type::Vector(Base::Int, 2)));
        }
        let place = match &inputs[..] {
            [place, ..] if place.kind == vector(2) => &place.code,
            _ => return Err(self.failed(format!("`{call}` needs a place on the image"))),
        };
        let place = match flipped {
            true => format!("page_flip({place})"),
            false => place.clone(),
        };
        let level = match call {
            "textureLod" | "texture2DLod" | "texture2DLodEXT" => inputs.get(1),
            "texture2D" | "texture" => None,
            _ => return Err(self.failed(format!("`{call}` is not known here"))),
        };
        let level = level.map(|level| level.code.as_str());
        let code = match level {
            _ if behind => format!("page_behind({place})"),
            None if sharp => format!("page_image_sharp_{at}({place})"),
            None => format!("page_image_{at}({place})"),
            Some(level) => format!("page_image_at_{at}({place}, {level})"),
        };
        let code = match from_screen {
            true => format!("page_as_on_screen({code})"),
            false => code,
        };
        Ok(Value::new(code, vector(4)))
    }

    fn built_in(&mut self, name: &str, inputs: Vec<Value>) -> Result<Value> {
        let needed = match name {
            "min" | "max" | "mod" | "pow" | "step" | "dot" | "cross" | "distance" | "reflect"
            | "lessThan" | "lessThanEqual" | "greaterThan" | "greaterThanEqual" | "equal"
            | "notEqual" => 2,
            "clamp" | "mix" | "smoothstep" | "refract" | "faceforward" => 3,
            "atan" => inputs.len().clamp(1, 2),
            _ => 1,
        };
        if inputs.len() != needed {
            return Err(self.failed(format!("`{name}` is not known with these inputs")));
        }
        // Single numbers next to vectors count for all their parts.
        let widest = inputs
            .iter()
            .fold(FLOAT, |widest, input| match &input.kind {
                Type::Vector(Base::Bool, _) => widest,
                Type::Vector(..) => input.kind.clone(),
                Type::One(base) if !matches!(widest, Type::Vector(..)) && *base != Base::Bool => {
                    input.kind.clone()
                }
                _ => widest,
            });
        let spread = |value: &Value| match (&widest, &value.kind) {
            (Type::Vector(..), Type::One(_)) => format!("{}({})", widest.wgsl(), value.code),
            (&FLOAT, &INT) => format!("f32({})", value.code),
            _ => value.code.clone(),
        };
        let size = widest.numbers().unwrap_or(1);
        let all = |inputs: &[Value]| inputs.iter().map(spread).collect::<Vec<_>>().join(", ");
        let first = &inputs[0];
        let same = |code: String| Ok(Value::new(code, first.kind.clone()));
        let one = |code: String, kind| Ok(Value::new(code, kind));
        let compare = |sign: &str| {
            let code = format!("({} {sign} {})", inputs[0].code, inputs[1].code);
            Ok(Value::new(code, Type::Vector(Base::Bool, size)))
        };
        match name {
            "sin" | "cos" | "tan" | "asin" | "acos" | "sinh" | "cosh" | "tanh" | "exp" | "log"
            | "exp2" | "log2" | "sqrt" | "abs" | "sign" | "floor" | "ceil" | "fract" | "round"
            | "trunc" | "radians" | "degrees" | "normalize" | "transpose" => {
                same(format!("{name}({})", first.code))
            }
            "inversesqrt" => same(format!("inverseSqrt({})", first.code)),
            "dFdx" => same(format!("dpdx({})", first.code)),
            // Pictures begin at the bottom there.
            "dFdy" => same(format!("(-dpdy({}))", first.code)),
            "fwidth" => same(format!("fwidth({})", first.code)),
            "isnan" => one(format!("({0} != {0})", first.code), BOOL),
            "length" | "determinant" => one(format!("{name}({})", first.code), FLOAT),
            "dot" | "distance" => one(format!("{name}({})", all(&inputs)), FLOAT),
            "cross" | "reflect" | "refract" => {
                let codes: Vec<_> = inputs.iter().map(|input| input.code.as_str()).collect();
                same(format!("{name}({})", codes.join(", ")))
            }
            "faceforward" => same(format!("faceForward({})", all(&inputs))),
            "any" | "all" => one(format!("{name}({})", first.code), BOOL),
            "not" => same(format!("(!{})", first.code)),
            "lessThan" => compare("<"),
            "lessThanEqual" => compare("<="),
            "greaterThan" => compare(">"),
            "greaterThanEqual" => compare(">="),
            "equal" => compare("=="),
            "notEqual" => compare("!="),
            "atan" if inputs.len() == 1 => same(format!("atan({})", first.code)),
            "atan" => one(format!("atan2({})", all(&inputs)), widest.clone()),
            "min" | "max" | "clamp" | "step" | "pow" => {
                one(format!("{name}({})", all(&inputs)), widest.clone())
            }
            "mix" if inputs[2].kind.base() == Some(Base::Bool) => one(
                format!("select({}, {})", all(&inputs[..2]), inputs[2].code),
                widest.clone(),
            ),
            "mix" => one(format!("mix({})", all(&inputs)), widest.clone()),
            // These two differ between the languages, or between browsers.
            "mod" => one(format!("page_mod_{size}({})", all(&inputs)), widest.clone()),
            "smoothstep" => one(
                format!("page_smoothstep_{size}({})", all(&inputs)),
                widest.clone(),
            ),
            _ => Err(self.failed(format!("`{name}` is not known here"))),
        }
    }
}

/// How one of the values of a program is read, from its first vector on.
fn from_slots(kind: &Type, first: &str) -> String {
    let slot = format!("{SLOTS}[{first}]");
    match kind {
        Type::One(Base::Float) => format!("{slot}.x"),
        Type::One(Base::Bool) => format!("({slot}.x != 0.0)"),
        Type::One(base) => format!("{}({slot}.x)", base.wgsl()),
        Type::Vector(Base::Float, 4) => slot,
        Type::Vector(Base::Float, size) => format!("{slot}.{}", &"xyzw"[..*size]),
        Type::Vector(_, size) => format!("{}({slot}.{})", kind.wgsl(), &"xyzw"[..*size]),
        Type::Matrix(size) => {
            let letters = &"xyzw"[..*size];
            let columns = (0..*size).map(|at| format!("{SLOTS}[{first} + {at}].{letters}"));
            format!(
                "{}({})",
                kind.wgsl(),
                columns.collect::<Vec<_>>().join(", ")
            )
        }
        _ => slot,
    }
}

/// The number that a few whole numbers and signs come to.
fn whole(text: &str) -> Option<i64> {
    super::words::whole(text).ok()
}
