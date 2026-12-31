//! Colors as they are written, `#8a5a2b`, and as the light that they mean.

use real_engine::prelude::*;

/// What stands where a color is missing.
pub const WHITE: &str = "#ffffff";

/// Linear light.
pub fn light(text: &str) -> Result<Vec3, String> {
    let wrong = || format!("`{text}` is not a color. Write it as `#8a5a2b`");
    let digits = text.strip_prefix('#').ok_or_else(wrong)?;
    let mut parts = [0; 6];
    let mut count = 0;
    for digit in digits.chars() {
        let value = digit.to_digit(16).ok_or_else(wrong)?;
        *parts.get_mut(count).ok_or_else(wrong)? = value;
        count += 1;
    }
    let [a, b, c, d, e, f] = parts;
    let [r, g, b] = match count {
        3 => [a, b, c].map(|part| part * 17),
        6 => [a * 16 + b, c * 16 + d, e * 16 + f],
        _ => return Err(wrong()),
    }
    .map(|part| part as f32 / 255.0);
    Ok(srgb(r, g, b).truncate())
}

/// The other way around.
pub fn written(light: Vec3) -> String {
    let [r, g, b] = light.to_array().map(|part| {
        let part = part.clamp(0.0, 1.0);
        let bright = match part <= 0.003_130_8 {
            true => part * 12.92,
            false => 1.055 * part.powf(1.0 / 2.4) - 0.055,
        };
        (bright * 255.0).round() as u8
    });
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// As in a vertex.
pub fn bytes(light: Vec3) -> [u8; 4] {
    let [r, g, b] = light.to_array().map(|part| (part * 255.0).round() as u8);
    [r, g, b, u8::MAX]
}
