//! Reads the formulas in a line. What the names mean is not known here.

use super::{JOINING, RESERVED};

#[derive(Debug, Clone, PartialEq)]
pub enum Name {
    Plain(String),
    /// In backticks, so it is never one of the words with a meaning.
    Raw(String),
}

impl Name {
    pub fn text(&self) -> &str {
        match self {
            Self::Plain(text) | Self::Raw(text) => text,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Argument {
    pub name: Option<String>,
    pub value: Formula,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Formula {
    Number(f64),
    Text(String),
    Place(Vec<Formula>),
    /// Without brackets behind it.
    Name(Name),
    Call(Name, Vec<Argument>),
    /// A part of something: `.x`.
    Part(Box<Formula>, String),
    Not(Box<Formula>),
    Minus(Box<Formula>),
    Two(&'static str, Box<Formula>, Box<Formula>),
}

/// What a line does.
#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    Only(Formula),
    If(Formula),
    /// `name = formula`
    Is(Name, Formula),
    /// `name += formula`, or `-=`.
    Add(Name, Formula, bool),
    GoTo(Name),
}

type Read<T> = Result<T, String>;

/// Formulas inside of each other further than this are refused.
const MAX_DEPTH: usize = 200;

pub struct Parser<'a> {
    rest: &'a str,
    depth: usize,
}

fn is_part(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

impl<'a> Parser<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            rest: text,
            depth: 0,
        }
    }

    pub fn skip(&mut self) {
        self.rest = self.rest.trim_start();
    }

    pub fn is_over(&mut self) -> bool {
        self.skip();
        self.rest.is_empty()
    }

    pub fn take(&mut self, wanted: &str) -> bool {
        self.skip();
        match self.rest.strip_prefix(wanted) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    /// The rest, for saying where something is wrong.
    fn here(&self) -> String {
        let text = self.rest.trim();
        match text.char_indices().nth(24) {
            _ if text.is_empty() => "at its end".into(),
            Some((end, _)) => format!("at `{}…`", &text[..end]),
            None => format!("at `{text}`"),
        }
    }

    fn whole<T>(mut self, value: T) -> Read<T> {
        match self.is_over() {
            true => Ok(value),
            false => Err(format!("this is not understood {}", self.here())),
        }
    }

    pub fn line(mut self) -> Read<Line> {
        self.skip();
        let start = self.rest;
        let lower = start.to_ascii_lowercase();
        if lower.starts_with("if ") || lower.starts_with("if(") {
            self.rest = &start[2..];
            let condition = self.formula()?;
            return self.whole(Line::If(condition));
        }
        if lower.starts_with("go to ") {
            self.rest = &start[6..];
            let name = self.name().ok_or("`go to` needs the name of a step")?;
            return self.whole(Line::GoTo(name));
        }
        // Names of variables can be anything, so a sign decides.
        if let Some(name) = self.name() {
            for (sign, is_minus) in [("+=", false), ("-=", true)] {
                if self.take(sign) {
                    let value = self.formula()?;
                    return self.whole(Line::Add(name, value, is_minus));
                }
            }
            self.skip();
            if self.rest.starts_with('=') && !self.rest.starts_with("==") {
                self.take("=");
                let value = self.formula()?;
                return self.whole(Line::Is(name, value));
            }
        }
        self.rest = start;
        let formula = self.formula()?;
        self.whole(Line::Only(formula))
    }

    pub fn only(mut self) -> Read<Formula> {
        let formula = self.formula()?;
        self.whole(formula)
    }

    /// Words with single spaces between them, or anything in backticks.
    pub fn name(&mut self) -> Option<Name> {
        self.skip();
        let mut words: Vec<&str> = Vec::new();
        let mut is_raw = false;
        loop {
            let before = self.rest;
            self.skip();
            if let Some(rest) = self.rest.strip_prefix('`') {
                let Some((text, rest)) = rest.split_once('`') else {
                    self.rest = before;
                    break;
                };
                is_raw = words.is_empty();
                words.push(text.trim());
                self.rest = rest;
                continue;
            }
            let mut end = 0;
            let mut letters = self.rest.char_indices().peekable();
            while let Some((at, letter)) = letters.next() {
                let next = letters.peek().map(|(_, next)| *next);
                let joins = matches!(letter, '.' | ':')
                    && at > 0
                    && next.is_some_and(|next| next.is_alphabetic() || next == '_');
                if !is_part(letter) && !joins {
                    break;
                }
                end = at + letter.len_utf8();
            }
            let word = &self.rest[..end];
            let is_number = word.starts_with(|letter: char| letter.is_ascii_digit());
            let is_joining = JOINING.contains(&word) && !words.is_empty();
            if word.is_empty() || is_joining || (words.is_empty() && is_number) {
                self.rest = before;
                break;
            }
            is_raw = false;
            words.push(word);
            self.rest = &self.rest[end..];
        }
        match words.is_empty() {
            true => None,
            false if is_raw => Some(Name::Raw(words.join(" "))),
            false => Some(Name::Plain(words.join(" "))),
        }
    }

    pub fn formula(&mut self) -> Read<Formula> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err("this formula is too long. Give parts of it a name".into());
        }
        let formula = self.level(0);
        self.depth -= 1;
        formula
    }

    /// Signs that bind less come first.
    fn level(&mut self, level: usize) -> Read<Formula> {
        const LEVELS: [&[&str]; 5] = [
            &["or"],
            &["and"],
            &["==", "!=", ">=", "<=", ">", "<"],
            &["+", "-"],
            &["*", "/", "%"],
        ];
        let Some(signs) = LEVELS.get(level) else {
            return self.single();
        };
        if level == 2 && self.takes_not() {
            let one = self.level(2)?;
            return Ok(Formula::Not(Box::new(one)));
        }
        let mut whole = self.level(level + 1)?;
        while let Some(sign) = self.sign(signs) {
            let right = self.level(level + 1)?;
            whole = Formula::Two(sign, Box::new(whole), Box::new(right));
        }
        Ok(whole)
    }

    /// `not`, unless it begins the name of a node such as `not equal(…)`.
    fn takes_not(&mut self) -> bool {
        self.skip();
        if self.take("!") {
            return true;
        }
        let start = self.rest;
        let is_not = |rest: &str| !rest.starts_with(is_part);
        let Some(rest) = start.strip_prefix("not").filter(|rest| is_not(rest)) else {
            return false;
        };
        let is_node = self
            .name()
            .is_some_and(|name| name.text() == "not equal" && self.rest.starts_with('('));
        self.rest = if is_node { start } else { rest };
        // `not(…)` is the same with and without the space.
        !is_node
    }

    fn sign(&mut self, signs: &[&'static str]) -> Option<&'static str> {
        self.skip();
        signs.iter().copied().find(|sign| {
            let Some(rest) = self.rest.strip_prefix(sign) else {
                return false;
            };
            if sign.starts_with(is_part) && rest.starts_with(is_part) {
                return false;
            }
            self.rest = rest;
            true
        })
    }

    fn single(&mut self) -> Read<Formula> {
        if self.takes_not() {
            return Ok(Formula::Not(Box::new(self.nested()?)));
        }
        if self.take("-") {
            return Ok(match self.nested()? {
                Formula::Number(value) => Formula::Number(-value),
                other => Formula::Minus(Box::new(other)),
            });
        }
        let mut one = self.first()?;
        while let Some(rest) = self.rest.strip_prefix('.') {
            let end = rest.find(|letter: char| !is_part(letter));
            let (part, rest) = rest.split_at(end.unwrap_or(rest.len()));
            if part.is_empty() {
                break;
            }
            self.rest = rest;
            one = Formula::Part(Box::new(one), part.into());
        }
        Ok(one)
    }

    fn nested(&mut self) -> Read<Formula> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err("this formula is too long. Give parts of it a name".into());
        }
        let one = self.single();
        self.depth -= 1;
        one
    }

    fn first(&mut self) -> Read<Formula> {
        self.skip();
        let first = self.rest.chars().next();
        match first {
            None => Err("something is missing at its end".into()),
            Some('"') | Some('“') | Some('\'') => self.text().map(Formula::Text),
            Some('[') => {
                self.take("[");
                let mut parts = Vec::new();
                while !self.take("]") {
                    parts.push(self.formula()?);
                    if !self.take(",") {
                        match self.take("]") {
                            true => break,
                            false => return Err(format!("`]` is missing {}", self.here())),
                        }
                    }
                }
                Ok(Formula::Place(parts))
            }
            Some('(') => {
                self.take("(");
                let inner = self.formula()?;
                match self.take(")") {
                    true => Ok(inner),
                    false => Err(format!("`)` is missing {}", self.here())),
                }
            }
            Some(letter) if letter.is_ascii_digit() => self.number(),
            _ => {
                let start = self.here();
                let name = self
                    .name()
                    .ok_or_else(|| format!("this is not understood {start}"))?;
                let is_word = matches!(&name, Name::Plain(text) if RESERVED.contains(&&**text));
                if !is_word && self.rest.starts_with('(') {
                    self.take("(");
                    return Ok(Formula::Call(name, self.arguments()?));
                }
                Ok(Formula::Name(name))
            }
        }
    }

    fn number(&mut self) -> Read<Formula> {
        let mut end = 0;
        let letters: Vec<(usize, char)> = self.rest.char_indices().collect();
        for (index, (at, letter)) in letters.iter().enumerate() {
            let next = letters.get(index + 1).map(|(_, next)| *next);
            let before = index.checked_sub(1).map(|index| letters[index].1);
            let is_in = match letter {
                '0'..='9' => true,
                '.' => next.is_some_and(|next| next.is_ascii_digit()),
                'e' | 'E' => next.is_some_and(|next| next.is_ascii_digit() || next == '-'),
                '-' => matches!(before, Some('e' | 'E')),
                _ => false,
            };
            if !is_in {
                break;
            }
            end = at + 1;
        }
        let (number, rest) = self.rest.split_at(end);
        self.rest = rest;
        let number = number.parse();
        number
            .map(Formula::Number)
            .map_err(|_| "a number cannot be read".into())
    }

    fn text(&mut self) -> Read<String> {
        let mut letters = self.rest.char_indices();
        let end = match letters.next() {
            Some((_, '“')) => '”',
            Some((_, first)) => first,
            None => return Err("a text is missing".into()),
        };
        let mut text = String::new();
        while let Some((at, letter)) = letters.next() {
            match letter {
                '\\' => match letters.next() {
                    Some((_, 'n')) => text.push('\n'),
                    Some((_, 't')) => text.push('\t'),
                    Some((_, 'r')) => text.push('\r'),
                    Some((_, other)) => text.push(other),
                    None => break,
                },
                letter if letter == end => {
                    self.rest = &self.rest[at + letter.len_utf8()..];
                    return Ok(text);
                }
                letter => text.push(letter),
            }
        }
        Err("a text has no `\"` at its end".into())
    }

    /// The name in front of a value: `sound: "coin"`.
    fn label(&mut self) -> Option<String> {
        self.skip();
        let start = self.rest;
        if let Some(Name::Plain(text) | Name::Raw(text)) = self.name() {
            self.skip();
            let is_sign = self.rest.starts_with('=') && !self.rest.starts_with("==");
            if self.rest.starts_with(':') || is_sign {
                self.rest = &self.rest[1..];
                return Some(text);
            }
        }
        // `by:speed` without a space reads like the name of a method.
        self.rest = start;
        let end = start.find(|letter: char| !is_part(letter) && letter != ' ')?;
        let name = &start[..end];
        let rest = start[end..].strip_prefix(':')?;
        let after = rest.trim_start_matches(|letter: char| is_part(letter) || letter == '.');
        if name.is_empty() || name.contains(' ') || after.starts_with('(') {
            return None;
        }
        self.rest = rest;
        Some(name.into())
    }

    fn arguments(&mut self) -> Read<Vec<Argument>> {
        let mut all = Vec::new();
        while !self.take(")") {
            let name = self.label();
            let value = self.formula()?;
            all.push(Argument { name, value });
            if !self.take(",") {
                match self.take(")") {
                    true => break,
                    false => return Err(format!("`)` is missing {}", self.here())),
                }
            }
        }
        Ok(all)
    }
}
