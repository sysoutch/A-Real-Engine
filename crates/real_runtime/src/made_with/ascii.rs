//! The start screen in ASCII: the gem as it turns, and the name of the engine, both as text.

use real_engine::prelude::Vec2;

use super::gem::Gem;

/// How many letters the gem is wide and high. A letter is half as wide as a line is high.
pub const COLUMNS: usize = 46;
pub const ROWS: usize = 22;
/// From dark to bright. Each stands for a side of the gem.
const SHADES: &[u8] = b".:;=+x*X#%@";
/// So many colors the letters have, from dark to bright. The last one is for the edges.
pub const TONES: usize = 5;
/// How long the letters take to appear, in seconds.
const TYPING: f32 = 0.9;
/// The size of the letters of both, in units.
pub const GEM_LETTERS: f32 = 11.0;
pub const NAME_LETTERS: f32 = 8.5;
/// There is less room around the gem than in its picture.
const CLOSER: f32 = 0.94;
/// How wide a letter and how high a line of the engine's monospace font is, for its size.
const WIDE: f32 = 0.602;
pub const HIGH: f32 = 1.25;

/// The name. Its strokes are as wide as they are high, so that it can be read when it is small.
const NAME: [&str; 5] = [
    " ####      #####   ######   ####   ##         ######  ##  ##   #####  ##  ##  ##  ######",
    "##  ##     ##  ##  ##      ##  ##  ##         ##      ### ##  ##      ##  ### ##  ##    ",
    "######     #####   ####    ######  ##         ####    ######  ## ###  ##  ######  ####  ",
    "##  ##     ##  ##  ##      ##  ##  ##         ##      ## ###  ##  ##  ##  ## ###  ##    ",
    "##  ##     ##  ##  ######  ##  ##  ######     ######  ##  ##   #####  ##  ##  ##  ######",
];

/// A letter with the number of its color.
type Cell = (char, usize);

/// A text, and which color each of its letters has: digits, laid out like the text.
#[derive(Debug, PartialEq)]
pub struct Written {
    pub text: String,
    pub colors: String,
}

/// How much room a text of so many letters and lines takes, in units.
fn room(columns: usize, lines: usize, letters: f32) -> Vec2 {
    // A little more, or a line that ends exactly there could be broken.
    Vec2::new((columns as f32 + 0.5) * WIDE, lines as f32 * HIGH) * letters
}

pub fn gem_size() -> Vec2 {
    room(COLUMNS, ROWS, GEM_LETTERS)
}

pub fn name_size() -> Vec2 {
    room(NAME[0].len(), NAME.len(), NAME_LETTERS)
}

/// The colors of the letters in sRGB, from dark to bright. On a light background they are deeper.
pub fn tones(is_light: bool) -> [[u8; 3]; TONES] {
    match is_light {
        true => [
            [198, 136, 40],
            [180, 112, 22],
            [156, 88, 14],
            [128, 66, 10],
            [82, 40, 8],
        ],
        false => [
            [146, 84, 24],
            [196, 124, 32],
            [236, 172, 52],
            [255, 212, 104],
            [255, 242, 206],
        ],
    }
}

/// How much of the letters is there after some seconds, from 0 to 1.
pub fn there(seconds: f32) -> f32 {
    super::smooth(seconds / TYPING)
}

/// The name, of which so much is typed, from 0 to 1.
pub fn name(typed: f32) -> String {
    let letters = (typed.clamp(0.0, 1.0) * NAME[0].len() as f32).round() as usize;
    NAME.map(|line| line[..letters].trim_end()).join("\n")
}

/// Letters appear one after the other all over the gem. This says when, from 0 to 1.
fn turn_of(column: usize, row: usize) -> f32 {
    let mixed = (column as u32 * 73 + row as u32 * 179 + 7).wrapping_mul(0x9e37_79b1);
    (mixed >> 16) as f32 / 65536.0
}

/// The gem, turned by some radians, of which so much is there, from 0 to 1.
pub fn gem(turn: f32, there: f32) -> Written {
    let gem = Gem::new(turn);
    let (mut text, mut colors) = (String::new(), String::new());
    for row in 0..ROWS {
        let (mut letters, mut numbers) = (String::new(), String::new());
        for column in 0..COLUMNS {
            let (letter, tone) = match turn_of(column, row) < there {
                true => cell(&gem, column, row),
                false => (' ', 0),
            };
            letters.push(letter);
            numbers.push(char::from(b'0' + tone as u8));
        }
        let end = letters.trim_end().len();
        text += &letters[..end];
        colors += &numbers[..end];
        if row + 1 < ROWS {
            text.push('\n');
            colors.push('\n');
        }
    }
    Written { text, colors }
}

/// The letter for one place.
fn cell(gem: &Gem, column: usize, row: usize) -> Cell {
    let inside = |share: f32| (share - 0.5) * CLOSER + 0.5;
    let look = |column: f32, row: f32| {
        gem.side(inside(column / COLUMNS as f32), inside(row / ROWS as f32))
    };
    let (x, y) = (column as f32 + 0.5, row as f32 + 0.5);
    let Some((own, bright)) = look(x, y) else {
        return (' ', 0);
    };
    // Which way another side, or nothing, lies.
    let (mut across, mut down, mut is_edge) = (0.0, 0.0, false);
    for (right, below) in AROUND {
        let other = look(x + right, y + below).map(|found| found.0);
        // The line between two sides belongs to one of them, or it would be double.
        if other.is_none_or(|other| other > own) {
            across += right;
            down += below;
            is_edge |= right == 0.0 || below == 0.0;
        }
    }
    // A place is twice as high as it is wide.
    down *= 0.5;
    if is_edge && (across != 0.0 || down != 0.0) {
        let steep = f32::abs(across) / f32::hypot(across, down);
        let letter = match across * down > 0.0 {
            _ if steep > 0.95 => '|',
            _ if steep < 0.40 && down > 0.0 => '_',
            _ if steep < 0.40 => '-',
            true => '/',
            false => '\\',
        };
        return (letter, TONES - 1);
    }
    let shade = (bright * SHADES.len() as f32) as usize;
    let tone = (bright * (TONES - 1) as f32) as usize;
    let letter = SHADES[shade.min(SHADES.len() - 1)] as char;
    (letter, tone.min(TONES - 2))
}

/// The places around one.
const AROUND: [(f32, f32); 8] = [
    (-1.0, 0.0),
    (1.0, 0.0),
    (0.0, -1.0),
    (0.0, 1.0),
    (-1.0, -1.0),
    (1.0, 1.0),
    (-1.0, 1.0),
    (1.0, -1.0),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_has_its_color_and_they_appear_bit_by_bit() {
        let count = |there: f32| {
            let written = gem(0.3, there);
            let lines = |text: &str| text.lines().map(str::len).collect::<Vec<_>>();
            assert_eq!(lines(&written.text), lines(&written.colors));
            let letters = written.text.chars();
            letters.filter(|letter| !letter.is_whitespace()).count()
        };
        assert_eq!(count(0.0), 0);
        assert!(count(0.5) > 100 && count(0.5) < count(1.0));
        assert_eq!(gem(0.3, 1.0).text.split('\n').count(), ROWS);
    }

    #[test]
    fn the_name_is_typed() {
        assert_eq!(name(0.0).trim(), "");
        assert_eq!(name(1.0).lines().count(), NAME.len());
        assert!(name(0.5).len() < name(1.0).len());
    }
}
