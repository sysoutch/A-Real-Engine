//! The start screen in pixel art: the gem as it turns, and the name, in few pixels and few colors.

use real_engine::prelude::{Image, Vec2};

use super::gem::Gem;

/// How many pixels the gem has to each side.
const SIDE: usize = 38;
/// How many units a pixel is wide.
pub const PIXEL: f32 = 5.0;
/// The same for the small text above it, and how wide that gets at most.
const SMALL_PIXEL: f32 = 3.0;
const WIDEST: f32 = 660.0;

/// The colors of the gem in sRGB, from its darkest side to its brightest one.
const COLORS: [[u8; 3]; 7] = [
    [112, 52, 20],
    [156, 78, 20],
    [200, 112, 24],
    [232, 150, 36],
    [250, 188, 62],
    [255, 220, 112],
    [255, 243, 184],
];
const LINE: [u8; 3] = [66, 30, 22];
const WHITE: [u8; 3] = [255; 3];
/// Behind the name, for bright and for dark letters.
const SHADOWS: [[u8; 3]; 2] = [COLORS[0], [214, 178, 122]];

/// A star blinks on it: where, how often in seconds, and how it grows and goes again.
const STAR: (i32, i32) = (13, 12);
const STAR_EVERY: f32 = 1.5;
const STAR_FIRST: f32 = 0.7;
const STAR_STEP: f32 = 0.09;
const STAR_SIZES: [i32; 5] = [0, 1, 2, 1, 0];

/// The pixels of each letter: the letter itself, then its rows from top to bottom. Those that go
/// below the line have more than seven.
const LETTERS: &str = include_str!("letters.txt");
const ROWS: usize = 9;
/// Pixels between two letters, and those of a space.
const BETWEEN: usize = 1;
const SPACE: usize = 2;
const NAME: &str = "A Real Engine";

/// The gem, turned by some radians, so many seconds after the start.
pub fn gem(turn: f32, seconds: f32) -> Image {
    let gem = Gem::new(turn);
    let share = |at: i32| (at as f32 + 0.5) / SIDE as f32;
    let side = |x: i32, y: i32| gem.side(share(x), share(y));
    let star = star_size(seconds);
    let pixel = |x: i32, y: i32| -> [u8; 4] {
        let Some((own, bright)) = side(x, y) else {
            return [0; 4];
        };
        let (across, down) = ((x - STAR.0).abs(), (y - STAR.1).abs());
        if star.is_some_and(|size| across.min(down) == 0 && across.max(down) <= size) {
            return opaque(WHITE);
        }
        let near = [(-1, 0), (1, 0), (0, -1), (0, 1)].map(|(right, below)| {
            let found = side(x + right, y + below);
            found.map(|(other, _)| other)
        });
        if near.contains(&None) {
            return opaque(LINE);
        }
        // The brightest color is for edges only.
        let tones = COLORS.len() - 1;
        let tone = ((bright.powf(1.25) * tones as f32) as usize).min(tones - 1);
        // The edge between two sides catches the light, on the one that is nearer to it.
        let is_edge = near.iter().flatten().any(|&other| other > own);
        // Every other pixel is darker where a side runs away from the light.
        let from_light = share(x) * 0.5 + share(y) - bright * 0.35;
        let is_shaded = from_light > 0.62 && (x + y) % 2 == 0;
        let tone = match (is_edge, is_shaded) {
            (true, _) => tone + 1 + usize::from(tone + 2 < COLORS.len()),
            (_, true) => tone.saturating_sub(1),
            _ => tone,
        };
        opaque(COLORS[tone.min(COLORS.len() - 1)])
    };
    let count = SIDE as i32;
    let rows = (0..count).flat_map(|y| (0..count).map(move |x| (x, y)));
    Image {
        width: SIDE as u32,
        height: SIDE as u32,
        rgba: rows.flat_map(|(x, y)| pixel(x, y)).collect(),
        nearest: true,
    }
}

fn opaque([r, g, b]: [u8; 3]) -> [u8; 4] {
    [r, g, b, 255]
}

fn star_size(seconds: f32) -> Option<i32> {
    let since = seconds - STAR_FIRST;
    let step = (since.rem_euclid(STAR_EVERY) / STAR_STEP) as usize;
    let size = STAR_SIZES.get(step).copied();
    size.filter(|_| since >= 0.0)
}

/// How many pixels the gem is wide and high.
pub fn gem_size() -> Vec2 {
    Vec2::splat(SIDE as f32)
}

/// Which pixels of a text are set, line by line. `None` if there is no picture of one of its letters.
fn written(text: &str) -> Option<[Vec<bool>; ROWS]> {
    let mut lines: [Vec<bool>; ROWS] = Default::default();
    for (number, letter) in text.chars().enumerate() {
        let known = |line: &&str| line.starts_with(letter);
        let rows: Vec<&str> = match letter {
            ' ' => Vec::new(),
            _ => LETTERS.lines().find(known)?.split(' ').skip(1).collect(),
        };
        let wide = rows.first().map_or(SPACE, |row| row.len());
        for (y, line) in lines.iter_mut().enumerate() {
            if number > 0 {
                line.extend([false; BETWEEN]);
            }
            let row = rows.get(y).map_or(&[][..], |row| row.as_bytes());
            line.extend((0..wide).map(|x| row.get(x) == Some(&b'#')));
        }
    }
    Some(lines)
}

/// A text in a color, if there are pictures of all of its letters.
pub fn text(text: &str, color: [u8; 3]) -> Option<Image> {
    let lines = written(text)?;
    let pixels = lines.iter().flatten().flat_map(|&is_set| match is_set {
        true => opaque(color),
        false => [0; 4],
    });
    Some(Image {
        width: lines[0].len() as u32,
        height: ROWS as u32,
        rgba: pixels.collect(),
        nearest: true,
    })
}

/// How many units a pixel of the small text is wide. A long one gets smaller ones.
pub fn small_pixel(width: u32) -> f32 {
    SMALL_PIXEL.min(WIDEST / width.max(1) as f32)
}

/// How many pixels the name with its shadow is wide and high.
pub fn name_size() -> Vec2 {
    let wide = written(NAME).map_or(0, |lines| lines[0].len());
    Vec2::new(wide as f32, ROWS as f32) + 1.0
}

/// The name in a color, with a shadow to the lower right.
pub fn name(color: [u8; 3]) -> Image {
    let lines = written(NAME).expect("there are pictures of its letters");
    let (width, height) = (lines[0].len() + 1, ROWS + 1);
    let shadow = SHADOWS[usize::from(color[1] < 128)];
    let is_set = |x: Option<usize>, y: Option<usize>| {
        let found = || lines.get(y?)?.get(x?).copied();
        found().unwrap_or(false)
    };
    let pixel = |x: usize, y: usize| match (
        is_set(Some(x), Some(y)),
        is_set(x.checked_sub(1), y.checked_sub(1)),
    ) {
        (true, _) => opaque(color),
        (_, true) => opaque(shadow),
        _ => [0; 4],
    };
    let rows = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    Image {
        width: width as u32,
        height: height as u32,
        rgba: rows.flat_map(|(x, y)| pixel(x, y)).collect(),
        nearest: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_has_few_colors_and_a_dark_line_around() {
        let picture = gem(0.4, 0.0);
        let mut colors: Vec<_> = picture.rgba.chunks(4).collect();
        assert_eq!(colors[0], [0; 4], "clear around");
        colors.sort_unstable();
        colors.dedup();
        assert!(colors.len() > 4 && colors.len() <= COLORS.len() + 2);
        assert!(colors.contains(&opaque(LINE).as_slice()));
    }

    #[test]
    fn texts_are_written_in_pixels_as_far_as_the_letters_are_known() {
        let all: String = (' '..='~').collect();
        let picture = text(&all, WHITE).expect("all usual letters are there");
        assert_eq!(
            picture.rgba.len(),
            (picture.width * picture.height * 4) as usize
        );
        assert_eq!(text("ill", WHITE).unwrap().width, 5);
        assert!(text("Grüße, Zoë", WHITE).is_some());
        assert!(text("遊び", WHITE).is_none(), "these take a font");
        assert_eq!(name(WHITE).width as f32, name_size().x);
    }
}
