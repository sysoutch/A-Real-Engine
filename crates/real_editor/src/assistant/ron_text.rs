//! Changes single fields of something that is written as in a scene file,
//! such as `(mesh: "cube", material: "default")`, and leaves the rest alone.

/// The fields of `(name: value, ...)`. `None` if the text is something else:
/// a number, a list, a tuple without names, or a choice such as `Sphere(...)`.
pub fn fields(text: &str) -> Option<Vec<(String, String)>> {
    let inner = text.trim().strip_prefix('(')?.strip_suffix(')')?;
    let mut fields = Vec::new();
    let (mut depth, mut in_text, mut escaped, mut start) = (0, false, false, 0);
    let mut parts = Vec::new();
    for (index, letter) in inner.char_indices() {
        if in_text {
            match letter {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_text = false,
                _ => {}
            }
            continue;
        }
        match letter {
            '"' => in_text = true,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&inner[start..index]);
                start = index + 1;
            }
            _ => {}
        }
        if depth < 0 {
            return None;
        }
    }
    parts.push(&inner[start..]);
    for part in parts {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let (name, value) = part.split_once(':')?;
        let name = name.trim();
        let simple = |letter: char| letter.is_ascii_alphanumeric() || letter == '_';
        let starts_well = name.starts_with(|letter: char| !letter.is_ascii_digit());
        if name.is_empty() || !starts_well || !name.chars().all(simple) {
            return None;
        }
        fields.push((name.to_string(), value.trim().to_string()));
    }
    Some(fields)
}

/// `old` with the fields of `change` put over it. Where both have fields
/// inside a field, those are joined the same way. Anything else in `change`
/// replaces what was there.
pub fn merge(old: &str, change: &str) -> String {
    let (Some(mut all), Some(new)) = (fields(old), fields(change)) else {
        return change.trim().to_string();
    };
    for (name, value) in new {
        match all.iter_mut().find(|(known, _)| *known == name) {
            Some((_, known)) => *known = merge(known, &value),
            None => all.push((name, value)),
        }
    }
    let parts: Vec<String> = all
        .iter()
        .map(|(name, value)| format!("{name}: {value}"))
        .collect();
    format!("({})", parts.join(", "))
}

/// The names in `change` that `result` does not have, which means the type
/// has no such field and the change was silently dropped.
pub fn unknown(change: &str, result: &str) -> Vec<String> {
    let (Some(new), Some(all)) = (fields(change), fields(result)) else {
        return Vec::new();
    };
    let mut unknown = Vec::new();
    for (name, value) in new {
        match all.iter().find(|(known, _)| *known == name) {
            Some((_, known)) => {
                let inner = unknown_in(&name, &value, known);
                unknown.extend(inner);
            }
            None => unknown.push(name),
        }
    }
    unknown
}

fn unknown_in(name: &str, change: &str, result: &str) -> Vec<String> {
    let inner = unknown(change, result);
    inner
        .into_iter()
        .map(|field| format!("{name}.{field}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_fields_change_and_the_rest_stays() {
        let old = r#"(mesh: "cube", material: "a, (b)", shadows: true)"#;
        let merged = merge(old, r#"(material: "water")"#);
        assert_eq!(
            merged,
            r#"(mesh: "cube", material: "water", shadows: true)"#
        );
        let look = merge(
            "(fog: 1.0, look: (exposure: 1.0, bloom: 0.2))",
            "(look: (bloom: 0.5))",
        );
        assert_eq!(look, "(fog: 1.0, look: (exposure: 1.0, bloom: 0.5))");
        // Tuples and choices are replaced as a whole.
        assert_eq!(
            merge("(shape: Sphere(radius: 0.5))", "(shape: Cuboid)"),
            "(shape: Cuboid)"
        );
        assert_eq!(merge("(1.0, 2.0)", "(3.0, 4.0)"), "(3.0, 4.0)");
        assert_eq!(
            unknown(
                "(colour: 1, look: (blom: 2))",
                "(color: 1, look: (bloom: 2))"
            ),
            ["colour", "look.blom"]
        );
    }
}
