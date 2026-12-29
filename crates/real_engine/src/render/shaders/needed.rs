//! Leaves out of the engine's shaders what a program does not use. Shader files of
//! games need little of them, and all of it is read anew for each file: in a
//! browser that made a game stand still.

use std::collections::HashMap;
use std::sync::LazyLock;

use super::BASE;

/// A function, a type or a variable, with the comments above it.
struct Declaration {
    text: &'static str,
    /// Empty for what has none, such as the end of the text.
    name: &'static str,
    /// Without a name, or a constant that is set from outside: that is an error if
    /// the program does not have it.
    always: bool,
    /// Others that it uses, by their place in the list.
    uses: Vec<usize>,
}

static DECLARATIONS: LazyLock<Vec<Declaration>> = LazyLock::new(|| {
    let mut all: Vec<Declaration> = split(BASE)
        .map(|text| {
            let name = name_of(text);
            Declaration {
                text,
                name,
                always: name.is_empty() || words(text).any(|word| word == "override"),
                uses: Vec::new(),
            }
        })
        .collect();
    let places = places(&all);
    for declaration in &mut all {
        declaration.uses = words(declaration.text)
            .filter_map(|word| places.get(word).copied())
            .collect();
    }
    all
});

static PLACES: LazyLock<HashMap<&'static str, usize>> = LazyLock::new(|| places(&DECLARATIONS));

fn places(all: &[Declaration]) -> HashMap<&'static str, usize> {
    let named = all.iter().enumerate();
    named.map(|(place, one)| (one.name, place)).collect()
}

/// What the engine's shaders have to have for these texts, in the usual order.
pub fn needed_by(texts: &[&str]) -> String {
    let all = &*DECLARATIONS;
    let mut stays = vec![false; all.len()];
    let words = texts.iter().flat_map(|text| words(text));
    let mut open: Vec<usize> = words
        .filter_map(|word| PLACES.get(word).copied())
        .chain((0..all.len()).filter(|place| all[*place].always))
        .collect();
    while let Some(place) = open.pop() {
        if !std::mem::replace(&mut stays[place], true) {
            open.extend(all[place].uses.iter().filter(|used| !stays[**used]));
        }
    }
    let kept = all.iter().zip(stays).filter(|(_, stays)| *stays);
    kept.map(|(one, _)| one.text).collect()
}

/// The length of the comment that the text begins with, or zero.
fn comment(text: &str) -> usize {
    if text.starts_with("//") {
        return text.find('\n').unwrap_or(text.len());
    }
    if !text.starts_with("/*") {
        return 0;
    }
    // They may contain others.
    let (mut depth, mut at) = (0, 0);
    let bytes = text.as_bytes();
    while at < bytes.len() {
        match &bytes[at..bytes.len().min(at + 2)] {
            b"/*" => depth += 1,
            b"*/" => depth -= 1,
            _ => {
                at += 1;
                continue;
            }
        }
        at += 2;
        if depth == 0 {
            return at;
        }
    }
    text.len()
}

/// The declarations one after the other. Together they are the whole text.
fn split(mut text: &str) -> impl Iterator<Item = &str> {
    std::iter::from_fn(move || {
        if text.is_empty() {
            return None;
        }
        let (mut depth, mut at) = (0, 0);
        let bytes = text.as_bytes();
        while at < bytes.len() {
            if bytes[at] == b'/' {
                let length = comment(&text[at..]);
                if length > 0 {
                    at += length;
                    continue;
                }
            }
            let byte = bytes[at];
            at += 1;
            match byte {
                b'{' | b'(' | b'[' => depth += 1,
                b')' | b']' => depth -= 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                b';' if depth == 0 => break,
                _ => {}
            }
        }
        // The rest of the line is not the next one's.
        at += text[at..].starts_with(';') as usize;
        let (one, rest) = text.split_at(at);
        text = rest;
        Some(one)
    })
}

/// All names in a text, without comments, numbers and the parts of values.
fn words(text: &str) -> impl Iterator<Item = &str> {
    let bytes = text.as_bytes();
    let is_letter = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    let mut at = 0;
    std::iter::from_fn(move || {
        while at < bytes.len() {
            if bytes[at] == b'/' {
                let length = comment(&text[at..]);
                if length > 0 {
                    at += length;
                    continue;
                }
            }
            if !is_letter(bytes[at]) {
                at += 1;
                continue;
            }
            let start = at;
            while at < bytes.len() && is_letter(bytes[at]) {
                at += 1;
            }
            let is_part = start > 0 && bytes[start - 1] == b'.';
            if !is_part && !bytes[start].is_ascii_digit() {
                return Some(&text[start..at]);
            }
        }
        None
    })
}

fn name_of(text: &str) -> &str {
    // `var` says in brackets where it lives: `var<uniform> name`.
    let mut words = words(text).skip_while(|word| {
        !matches!(
            *word,
            "fn" | "struct" | "alias" | "const" | "override" | "var"
        )
    });
    match words.next() {
        Some("var") => words
            .find(|word| {
                !matches!(
                    *word,
                    "uniform" | "storage" | "private" | "workgroup" | "read" | "read_write"
                )
            })
            .unwrap_or(""),
        Some(_) => words.next().unwrap_or(""),
        None => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_lost_when_it_is_split() {
        assert_eq!(split(BASE).collect::<String>(), BASE);
        let unnamed = DECLARATIONS.iter().filter(|one| one.name.is_empty());
        for one in unnamed {
            assert_eq!(words(one.text).next(), None, "{}", one.text);
        }
        assert!(DECLARATIONS.len() > 100);
    }

    #[test]
    fn what_is_used_through_others_stays() {
        let few = needed_by(&["let color = film(vec3<f32>(1.0)); // fs_water"]);
        assert!(few.contains("fn film("));
        assert!(few.contains("override SHOWS_RELIEF"), "set from outside");
        assert!(!few.contains("fn fs_water("), "a comment uses nothing");
        assert!(few.len() < BASE.len() / 4);
        // The whole of it is found from its entry points.
        let module = wgpu::naga::front::wgsl::parse_str(&needed_by(&["fs_water vs_water"]));
        assert!(module.is_ok(), "{module:?}");
    }
}
