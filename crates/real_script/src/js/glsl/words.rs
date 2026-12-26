//! Splits GLSL into words, after `#define`, `#ifdef` and the like did their work.

use std::collections::BTreeMap;

use super::Failed;

/// How deep macros may use each other.
const DEEPEST: usize = 32;

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Word {
    Name(String),
    /// Written so that it can only be read as one kind of number.
    Float(String),
    Int(String),
    Uint(String),
    Sign(&'static str),
}

#[derive(Debug, Clone)]
pub(super) struct Placed {
    pub word: Word,
    pub line: usize,
}

/// Longer ones first.
const SIGNS: [&str; 45] = [
    "<<=", ">>=", "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "==", "!=", "<=",
    ">=", "&&", "||", "^^", "<<", ">>", "+", "-", "*", "/", "%", "=", "<", ">", "!", "~", "&", "|",
    "^", "?", ":", ";", ",", ".", "(", ")", "[", "]", "{", "}",
];

struct Macro {
    /// None if it is used without brackets.
    inputs: Option<Vec<String>>,
    body: Vec<Word>,
}

pub(super) fn words(source: &str) -> Result<Vec<Placed>, Failed> {
    let source = without_comments(source).replace("\\\n", " ");
    let mut macros: BTreeMap<String, Macro> = BTreeMap::new();
    // For every open `#if`: whether its lines count, and whether any part did.
    let mut open: Vec<(bool, bool)> = Vec::new();
    let mut all = Vec::new();
    // A use of a macro may go on in the next line, so text is collected first.
    let mut waiting: Vec<Placed> = Vec::new();
    for (index, line) in source.lines().enumerate() {
        let line_number = index + 1;
        let failed = |message: String| Failed::at(line_number, message);
        let counts = open.iter().all(|(counts, _)| *counts);
        let Some(order) = line.trim_start().strip_prefix('#') else {
            if counts {
                let words = split(line).map_err(failed)?;
                waiting.extend(words.into_iter().map(|word| Placed {
                    word,
                    line: line_number,
                }));
            }
            continue;
        };
        all.extend(expand(&waiting, &macros, 0)?);
        waiting.clear();
        let order = order.trim();
        let end = order.find(|c: char| !c.is_ascii_alphabetic());
        let (order, rest) = order.split_at(end.unwrap_or(order.len()));
        let rest = rest.trim();
        let truth = |macros: &BTreeMap<String, Macro>| condition(rest, macros).map_err(failed);
        match order {
            "ifdef" | "ifndef" | "if" => {
                let is = match order {
                    _ if !counts => false,
                    "ifdef" => macros.contains_key(rest),
                    "ifndef" => !macros.contains_key(rest),
                    _ => truth(&macros)?,
                };
                open.push((is, is));
            }
            "elif" | "else" | "endif" => {
                let (_, any) = open
                    .pop()
                    .ok_or_else(|| failed(format!("`#{order}` without an `#if`")))?;
                if order != "endif" {
                    let outside = open.iter().all(|(counts, _)| *counts);
                    let is = outside && !any && (order == "else" || truth(&macros)?);
                    open.push((is, any || is));
                }
            }
            _ if !counts => {}
            "define" => {
                let (name, made) = define(rest).map_err(failed)?;
                macros.insert(name, made);
            }
            "undef" => {
                macros.remove(rest);
            }
            "error" => return Err(failed(rest.into())),
            // What it says to drivers means nothing here.
            _ => {}
        }
    }
    all.extend(expand(&waiting, &macros, 0)?);
    Ok(all)
}

/// Keeps line breaks, so that lines are still counted right.
fn without_comments(source: &str) -> String {
    let mut text = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(at) = rest.find("/*").into_iter().chain(rest.find("//")).min() {
        text.push_str(&rest[..at]);
        let comment = &rest[at..];
        let end = match comment.starts_with("//") {
            true => comment.find('\n'),
            false => comment.find("*/").map(|end| end + 2),
        };
        let (comment, after) = comment.split_at(end.unwrap_or(comment.len()));
        text.push(' ');
        text.extend(comment.chars().filter(|c| *c == '\n'));
        rest = after;
    }
    text + rest
}

fn define(text: &str) -> Result<(String, Macro), String> {
    let end = text.find(|c: char| !c.is_ascii_alphanumeric() && c != '_');
    let (name, rest) = text.split_at(end.unwrap_or(text.len()));
    if name.is_empty() {
        return Err("a name is missing after `#define`".into());
    }
    let (inputs, body) = match rest.strip_prefix('(') {
        Some(rest) => {
            let (inputs, body) = rest.split_once(')').ok_or("a `)` is missing")?;
            let names = inputs.split(',').map(|name| name.trim().to_string());
            (Some(names.filter(|name| !name.is_empty()).collect()), body)
        }
        None => (None, rest),
    };
    let body = split(body)?;
    Ok((name.into(), Macro { inputs, body }))
}

fn split(line: &str) -> Result<Vec<Word>, String> {
    let mut all = Vec::new();
    let mut rest = line.trim_start();
    while let Some(first) = rest.chars().next() {
        let taken = if first.is_ascii_alphabetic() || first == '_' {
            let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_');
            let end = end.unwrap_or(rest.len());
            all.push(Word::Name(rest[..end].into()));
            end
        } else if first.is_ascii_digit()
            || first == '.' && rest[1..].starts_with(|c: char| c.is_ascii_digit())
        {
            let (word, end) = number(rest)?;
            all.push(word);
            end
        } else {
            let sign = SIGNS.iter().find(|sign| rest.starts_with(**sign));
            let sign = sign.ok_or_else(|| format!("`{first}` is not understood"))?;
            all.push(Word::Sign(sign));
            sign.len()
        };
        rest = rest[taken..].trim_start();
    }
    Ok(all)
}

fn number(text: &str) -> Result<(Word, usize), String> {
    if text.starts_with("0x") || text.starts_with("0X") {
        let end = text[2..].find(|c: char| !c.is_ascii_hexdigit());
        let end = end.map_or(text.len(), |end| end + 2);
        let digits = text[..end].to_ascii_lowercase();
        return Ok(match text[end..].starts_with(['u', 'U']) {
            true => (Word::Uint(digits + "u"), end + 1),
            false => (Word::Int(digits), end),
        });
    }
    let digits = |from: usize| {
        let end = text[from..].find(|c: char| !c.is_ascii_digit());
        end.map_or(text.len(), |end| from + end)
    };
    let mut end = digits(0);
    let mut is_float = false;
    if text[end..].starts_with('.') {
        is_float = true;
        end = digits(end + 1);
    }
    if text[end..].starts_with(['e', 'E']) {
        let sign = text[end + 1..].starts_with(['+', '-']) as usize;
        let after = digits(end + 1 + sign);
        if after > end + 1 + sign {
            is_float = true;
            end = after;
        }
    }
    let after = &text[end..];
    if is_float || after.starts_with(['f', 'F']) {
        let value: f64 = text[..end].parse().map_err(|_| "this is no number")?;
        let extra = after.starts_with(['f', 'F']) as usize;
        return Ok((Word::Float(format!("{value:?}")), end + extra));
    }
    Ok(match after.starts_with(['u', 'U']) {
        true => (Word::Uint(format!("{}u", &text[..end])), end + 1),
        false => (Word::Int(text[..end].into()), end),
    })
}

fn expand(
    words: &[Placed],
    macros: &BTreeMap<String, Macro>,
    depth: usize,
) -> Result<Vec<Placed>, Failed> {
    let mut all = Vec::with_capacity(words.len());
    let mut at = 0;
    while let Some(placed) = words.get(at) {
        at += 1;
        let line = placed.line;
        let found = match &placed.word {
            Word::Name(name) => macros.get(name),
            _ => None,
        };
        let Some(found) = found else {
            all.push(placed.clone());
            continue;
        };
        if depth > DEEPEST {
            return Err(Failed::at(line, "a `#define` uses itself"));
        }
        let mut given: Vec<Vec<Placed>> = Vec::new();
        if found.inputs.is_some() {
            if words.get(at).map(|next| &next.word) != Some(&Word::Sign("(")) {
                all.push(placed.clone());
                continue;
            }
            at += 1;
            let mut open = 1;
            given.push(Vec::new());
            while open > 0 {
                let next = words
                    .get(at)
                    .ok_or_else(|| Failed::at(line, "a `)` is missing"))?;
                at += 1;
                match next.word {
                    Word::Sign("(") => open += 1,
                    Word::Sign(")") => open -= 1,
                    Word::Sign(",") if open == 1 => {
                        given.push(Vec::new());
                        continue;
                    }
                    _ => {}
                }
                if open > 0 {
                    given.last_mut().expect("one was put in").push(next.clone());
                }
            }
        }
        let names = found.inputs.as_deref().unwrap_or_default();
        let body = found.body.iter().flat_map(|word| {
            let input = match word {
                Word::Name(name) => names.iter().position(|input| input == name),
                _ => None,
            };
            match input.and_then(|input| given.get(input)) {
                Some(given) => given.clone(),
                None => vec![Placed {
                    word: word.clone(),
                    line,
                }],
            }
        });
        all.extend(expand(&body.collect::<Vec<_>>(), macros, depth + 1)?);
    }
    Ok(all)
}

/// Whether what follows an `#if` is true.
fn condition(text: &str, macros: &BTreeMap<String, Macro>) -> Result<bool, String> {
    let mut words = Vec::new();
    let mut raw = split(text)?.into_iter().peekable();
    // `defined` asks for the name itself, not for what it stands for.
    while let Some(word) = raw.next() {
        if word != Word::Name("defined".into()) {
            words.push(Placed { word, line: 1 });
            continue;
        }
        let bracket = raw.next_if_eq(&Word::Sign("(")).is_some();
        let Some(Word::Name(name)) = raw.next() else {
            return Err("a name is missing after `defined`".into());
        };
        if bracket {
            raw.next();
        }
        let known = macros.contains_key(&name) as u8;
        words.push(Placed {
            word: Word::Int(known.to_string()),
            line: 1,
        });
    }
    let words = expand(&words, macros, 0).map_err(|failed| failed.message)?;
    let words: Vec<Word> = words.into_iter().map(|placed| placed.word).collect();
    let mut at = 0;
    let value = sum(&words, &mut at, 0)?;
    match at == words.len() {
        true => Ok(value != 0),
        false => Err(format!("`#if {text}` is not understood")),
    }
}

/// What whole numbers and signs come to.
pub(super) fn whole(text: &str) -> Result<i64, String> {
    let words = split(text)?;
    let mut at = 0;
    let value = sum(&words, &mut at, 0)?;
    match at == words.len() {
        true => Ok(value),
        false => Err(format!("`{text}` is no number")),
    }
}

/// How strongly a sign ties its two sides together. More is stronger.
pub(super) fn strength(sign: &str) -> Option<u8> {
    Some(match sign {
        "||" => 1,
        "^^" => 2,
        "&&" => 3,
        "|" => 4,
        "^" => 5,
        "&" => 6,
        "==" | "!=" => 7,
        "<" | ">" | "<=" | ">=" => 8,
        "<<" | ">>" => 9,
        "+" | "-" => 10,
        "*" | "/" | "%" => 11,
        _ => return None,
    })
}

fn sum(words: &[Word], at: &mut usize, least: u8) -> Result<i64, String> {
    let word = words.get(*at).ok_or("something is missing after `#if`")?;
    *at += 1;
    let mut left = match word {
        Word::Int(digits) | Word::Uint(digits) => {
            let digits = digits.trim_end_matches('u');
            digits.parse().map_err(|_| "this number is too large")?
        }
        // Names that nobody defined count as zero.
        Word::Name(_) => 0,
        Word::Float(digits) => digits.parse::<f64>().unwrap_or(0.0) as i64,
        Word::Sign("(") => {
            let value = sum(words, at, 0)?;
            *at += 1;
            value
        }
        Word::Sign("!") => (sum(words, at, 12)? == 0) as i64,
        Word::Sign("-") => -sum(words, at, 12)?,
        Word::Sign(sign) => return Err(format!("`{sign}` does not fit after `#if`")),
    };
    while let Some(Word::Sign(sign)) = words.get(*at) {
        let Some(strength) = strength(sign).filter(|strength| *strength > least) else {
            break;
        };
        *at += 1;
        let right = sum(words, at, strength)?;
        left = match *sign {
            "||" => (left != 0 || right != 0) as i64,
            "&&" => (left != 0 && right != 0) as i64,
            "==" => (left == right) as i64,
            "!=" => (left != right) as i64,
            "<" => (left < right) as i64,
            ">" => (left > right) as i64,
            "<=" => (left <= right) as i64,
            ">=" => (left >= right) as i64,
            "+" => left.wrapping_add(right),
            "-" => left.wrapping_sub(right),
            "*" => left.wrapping_mul(right),
            "/" => left.checked_div(right).unwrap_or(0),
            "%" => left.checked_rem(right).unwrap_or(0),
            _ => return Err(format!("`{sign}` does not fit after `#if`")),
        };
    }
    Ok(left)
}
