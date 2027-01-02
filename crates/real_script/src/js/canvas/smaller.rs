//! Pictures that are drawn much smaller than they are. Instead of mixing many of
//! their pixels for each one of the canvas, every time, halves of them are made once
//! and kept, as the graphics card does with mipmaps.

use std::rc::Weak;

use super::*;

/// A picture is halved once more as long as this many of its pixels fall on one.
pub(super) const WORTH_HALVING: f32 = 1.7;

/// How often a picture is halved, if this many of its pixels fall on one of the canvas.
pub(super) fn halved(mut step: f32, (mut width, mut height): (u32, u32)) -> u32 {
    let mut times = 0;
    while step >= WORTH_HALVING && width % 2 == 0 && height % 2 == 0 && width.min(height) >= 2 {
        step /= 2.0;
        (width, height) = (width / 2, height / 2);
        times += 1;
    }
    times
}

struct Halves {
    /// The pixels they were made of. Gone as soon as somebody draws into them.
    from: Weak<Vec<u8>>,
    all: Vec<Rc<Vec<u8>>>,
}

/// The halves of the pictures of a studio.
#[derive(Default)]
pub(super) struct Kept(HashMap<u32, Halves>);

impl Kept {
    pub(super) fn forget(&mut self, id: u32) {
        self.0.remove(&id);
    }

    /// The pixels of a picture that was halved this many times, at least once.
    pub(super) fn of(&mut self, id: u32, sheet: &Sheet, times: u32) -> Rc<Vec<u8>> {
        let halves = self.0.entry(id).or_insert_with(|| Halves {
            from: Weak::new(),
            all: Vec::new(),
        });
        let is_same = |known: Rc<Vec<u8>>| Rc::ptr_eq(&known, &sheet.rgba);
        if !halves.from.upgrade().is_some_and(is_same) {
            *halves = Halves {
                from: Rc::downgrade(&sheet.rgba),
                all: Vec::new(),
            };
        }
        while halves.all.len() < times as usize {
            let done = halves.all.len();
            let last = halves.all.last().unwrap_or(&sheet.rgba);
            let half = half_of(last, (sheet.width >> done) as usize);
            halves.all.push(Rc::new(half));
        }
        halves.all[times as usize - 1].clone()
    }
}

/// Each pixel is the mean of four.
fn half_of(rgba: &[u8], width: usize) -> Vec<u8> {
    let mut half = Vec::with_capacity(rgba.len() / 4);
    for rows in rgba.chunks_exact(width * 8) {
        let (above, below) = rows.split_at(width * 4);
        for (above, below) in above
            .as_chunks::<8>()
            .0
            .iter()
            .zip(below.as_chunks::<8>().0)
        {
            let sum = |i: usize| {
                let four = [above[i], above[i + 4], below[i], below[i + 4]];
                four.iter().map(|&part| u16::from(part)).sum::<u16>()
            };
            half.extend([0, 1, 2, 3].map(|i| ((sum(i) + 2) / 4) as u8));
        }
    }
    half
}
