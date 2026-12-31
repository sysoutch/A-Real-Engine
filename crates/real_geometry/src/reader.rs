//! Reads short texts bit by bit: how nodes describe their sockets, and the
//! lines of a graph as Markdown.

pub struct Reader<'a> {
    pub rest: &'a str,
}

fn is_letter(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl<'a> Reader<'a> {
    pub fn new(text: &'a str) -> Self {
        Self { rest: text }
    }

    pub fn is_done(&mut self) -> bool {
        self.rest = self.rest.trim_start();
        self.rest.is_empty()
    }

    pub fn take(&mut self, wanted: &str) -> bool {
        self.rest = self.rest.trim_start();
        match self.rest.strip_prefix(wanted) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    fn word(&mut self) -> Option<&'a str> {
        let text = self.rest.trim_start();
        if !text.starts_with(|c: char| c.is_alphabetic() || c == '_') {
            return None;
        }
        let end = text.find(|c| !is_letter(c)).unwrap_or(text.len());
        let (word, rest) = text.split_at(end);
        self.rest = rest;
        Some(word)
    }

    /// One or several words, such as `place copies`, or anything in backticks.
    pub fn name(&mut self) -> Option<String> {
        if self.take("`") {
            let (name, rest) = self.rest.split_once('`')?;
            self.rest = rest;
            return Some(name.into());
        }
        let mut name = String::from(self.word()?);
        loop {
            // After the first word there may be numbers, as in `box 2`.
            let text = self.rest.trim_start();
            let end = text.find(|c| !is_letter(c)).unwrap_or(text.len());
            if end == 0 {
                return Some(name);
            }
            name.push(' ');
            name.push_str(&text[..end]);
            self.rest = &text[end..];
        }
    }

    /// A text in quotes.
    pub fn quoted(&mut self) -> Option<String> {
        if !self.take("\"") {
            return None;
        }
        let mut text = String::new();
        let mut letters = self.rest.char_indices();
        while let Some((at, letter)) = letters.next() {
            match letter {
                '"' => {
                    self.rest = &self.rest[at + 1..];
                    return Some(text);
                }
                '\\' => match letters.next()?.1 {
                    'n' => text.push('\n'),
                    't' => text.push('\t'),
                    other => text.push(other),
                },
                letter => text.push(letter),
            }
        }
        None
    }

    /// Without a sign.
    pub fn number(&mut self) -> Option<f64> {
        let text = self.rest.trim_start();
        let bytes = text.as_bytes();
        let digits = |from: usize| {
            let digits = bytes[from..].iter();
            from + digits.take_while(|c| c.is_ascii_digit()).count()
        };
        let mut end = digits(0);
        if bytes.get(end) == Some(&b'.') {
            end = digits(end + 1);
        }
        if matches!(bytes.get(end), Some(b'e' | b'E')) {
            let sign = matches!(bytes.get(end + 1), Some(b'+' | b'-')) as usize;
            let last = digits(end + 1 + sign);
            if last > end + 1 + sign {
                end = last;
            }
        }
        let value = text[..end].parse().ok()?;
        self.rest = &text[end..];
        Some(value)
    }

    pub fn signed(&mut self) -> Option<f64> {
        let sign = if self.take("-") { -1.0 } else { 1.0 };
        Some(self.number()? * sign)
    }

    /// `[1, 2, 3]`, only with numbers.
    pub fn place(&mut self) -> Option<(f32, f32, f32)> {
        self.take("[").then_some(())?;
        let mut parts = [0.0; 3];
        for (i, part) in parts.iter_mut().enumerate() {
            if i > 0 {
                self.take(",").then_some(())?;
            }
            *part = self.signed()? as f32;
        }
        self.take("]").then_some(())?;
        Some(parts.into())
    }
}

/// A text in quotes, as it can be read again.
pub fn quote(text: &str) -> String {
    let mut words = String::from("\"");
    for letter in text.chars() {
        match letter {
            '"' => words += "\\\"",
            '\\' => words += "\\\\",
            '\n' => words += "\\n",
            '\t' => words += "\\t",
            letter => words.push(letter),
        }
    }
    words.push('"');
    words
}
