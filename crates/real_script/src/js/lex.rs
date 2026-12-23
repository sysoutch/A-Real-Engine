//! Cuts JavaScript and TypeScript into words and signs. Whether a `/` starts a
//! regular expression only the parser knows, so it asks for that and for
//! templates itself.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    End,
    /// Names and keywords.
    Name,
    /// `#name`
    Private,
    Number,
    Text,
    Sign,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Token {
    pub kind: Kind,
    pub start: usize,
    pub end: usize,
    /// Whether it is on another line than the one before it.
    pub newline: bool,
}

/// What is wrong, and where in the text.
#[derive(Debug)]
pub(super) struct Problem {
    pub at: usize,
    pub text: String,
}

pub(super) fn problem<T>(at: usize, text: impl Into<String>) -> Result<T, Problem> {
    Err(Problem {
        at,
        text: text.into(),
    })
}

/// Longer ones first, so that `=>` is not read as `=`.
const SIGNS: [&str; 57] = [
    ">>>=", "...", "===", "!==", "**=", "<<=", ">>=", ">>>", "&&=", "||=", "??=", "=>", "==", "!=",
    "<=", ">=", "&&", "||", "??", "?.", "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=",
    "<<", ">>", "**", "{", "}", "(", ")", "[", "]", ";", ",", "<", ">", "+", "-", "*", "/", "%",
    "&", "|", "^", "!", "~", "?", ":", "=", ".",
];

fn starts_name(letter: char) -> bool {
    letter.is_alphabetic() || matches!(letter, '$' | '_' | '\\')
}

fn in_name(letter: char) -> bool {
    letter.is_alphanumeric()
        || matches!(letter, '$' | '_' | '\\' | '\u{200c}' | '\u{200d}')
        // Accents that are letters of their own.
        || ('\u{300}'..='\u{36f}').contains(&letter)
}

fn is_newline(letter: char) -> bool {
    matches!(letter, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// The end of a string or regular expression that starts at `start`.
fn quoted(text: &str, start: usize, what: &str) -> Result<usize, Problem> {
    let mut letters = text[start..].char_indices();
    let (_, quote) = letters.next().expect("the caller saw the quote");
    let mut in_class = false;
    while let Some((at, letter)) = letters.next() {
        match letter {
            '\\' => {
                // Also skips a line break, which strings may have here.
                if let Some((_, '\r')) = letters.next() {
                    if text[start..].as_bytes().get(at + 2) == Some(&b'\n') {
                        letters.next();
                    }
                }
            }
            '\n' | '\r' => break,
            '[' if quote == '/' => in_class = true,
            ']' if quote == '/' => in_class = false,
            _ if letter == quote && !in_class => return Ok(start + at + letter.len_utf8()),
            _ => {}
        }
    }
    problem(start, format!("this {what} has no end"))
}

/// A regular expression with its flags.
pub(super) fn regex(text: &str, start: usize) -> Result<usize, Problem> {
    let end = quoted(text, start, "regular expression")?;
    let flags = text[end..].find(|c: char| !in_name(c));
    Ok(flags.map_or(text.len(), |length| end + length))
}

/// Skips the text of a template. Returns where it goes on, and whether an
/// expression follows.
pub(super) fn template(text: &str, start: usize) -> Result<(usize, bool), Problem> {
    let bytes = text.as_bytes();
    let mut at = start;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 2,
            b'`' => return Ok((at + 1, false)),
            b'$' if bytes.get(at + 1) == Some(&b'{') => return Ok((at + 2, true)),
            _ => at += 1,
        }
    }
    problem(start.min(text.len()), "this text in ` ` has no end")
}

fn number(text: &str, start: usize) -> usize {
    let bytes = text.as_bytes();
    let at = |index: usize| bytes.get(index).copied().unwrap_or(0);
    let mut end = start;
    let digits = |mut end: usize| {
        while at(end).is_ascii_digit() || at(end) == b'_' {
            end += 1;
        }
        end
    };
    if at(start) == b'0' && matches!(at(start + 1), b'x' | b'X' | b'b' | b'B' | b'o' | b'O') {
        while at(end).is_ascii_alphanumeric() || at(end) == b'_' {
            end += 1;
        }
        return end;
    }
    end = digits(end);
    if at(end) == b'.' {
        end = digits(end + 1);
    }
    if matches!(at(end), b'e' | b'E') {
        let signed = matches!(at(end + 1), b'+' | b'-') as usize;
        if at(end + 1 + signed).is_ascii_digit() {
            end = digits(end + 1 + signed);
        }
    }
    end + (at(end) == b'n') as usize
}

/// The next token from `from` on.
pub(super) fn next(text: &str, from: usize) -> Result<Token, Problem> {
    let mut start = from;
    let mut newline = false;
    loop {
        let rest = &text[start..];
        let Some(letter) = rest.chars().next() else {
            break;
        };
        if is_newline(letter) {
            newline = true;
            start += letter.len_utf8();
        } else if letter.is_whitespace() || letter == '\u{feff}' {
            start += letter.len_utf8();
        } else if rest.starts_with("//") {
            start += rest.find(is_newline).unwrap_or(rest.len());
        } else if let Some(inside) = rest.strip_prefix("/*") {
            let Some(length) = inside.find("*/") else {
                return problem(start, "this comment has no end");
            };
            newline |= inside[..length].contains(is_newline);
            start += length + 4;
        } else {
            break;
        }
    }
    let token = |kind, end| {
        Ok(Token {
            kind,
            start,
            end,
            newline,
        })
    };
    let rest = &text[start..];
    let name_end = |from: usize| {
        let mut at = from;
        while let Some(letter) = text[at..].chars().next().filter(|c| in_name(*c)) {
            at += letter.len_utf8();
            // `\u{1f600}`
            if letter == '\\' && text[at..].starts_with("u{") {
                at += text[at..].find('}').map_or(1, |length| length + 1);
            }
        }
        at
    };
    let Some(letter) = rest.chars().next() else {
        return token(Kind::End, start);
    };
    let second = rest.as_bytes().get(1).copied().unwrap_or(0);
    if starts_name(letter) {
        return token(Kind::Name, name_end(start));
    }
    if letter == '#' {
        let end = name_end(start + 1);
        if end > start + 1 {
            return token(Kind::Private, end);
        }
    }
    if letter.is_ascii_digit() || (letter == '.' && second.is_ascii_digit()) {
        return token(Kind::Number, number(text, start));
    }
    if matches!(letter, '"' | '\'') {
        return token(Kind::Text, quoted(text, start, "text")?);
    }
    if letter == '`' || letter == '@' {
        return token(Kind::Sign, start + 1);
    }
    // `a?.5:b` is not `a?.b`.
    if rest.starts_with("?.") && rest.as_bytes().get(2).is_some_and(u8::is_ascii_digit) {
        return token(Kind::Sign, start + 1);
    }
    match SIGNS.iter().find(|sign| rest.starts_with(**sign)) {
        Some(sign) => token(Kind::Sign, start + sign.len()),
        None => problem(start, format!("`{letter}` does not belong here")),
    }
}
