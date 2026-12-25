//! Filled places of a grid, as one shape without edges where two of them meet.

use real_engine::glam::{IVec2, Vec2};

/// Sides that are closer to this than to straight ahead are noise.
const NOISE: f32 = 0.02;
/// More places in one shape take too much memory.
const MOST: i64 = 4_000_000;

#[derive(Clone, Copy, PartialEq)]
enum Place {
    Empty,
    Own,
    /// Filled by somebody else.
    Border,
}

pub(crate) struct Grid {
    /// How large one place is.
    pub size: Vec2,
    low: IVec2,
    wide: IVec2,
    places: Vec<Place>,
}

impl Grid {
    /// `size` may be negative for what is mirrored.
    pub fn new(cells: &[IVec2], border: &[IVec2], size: Vec2) -> Option<Self> {
        if cells.is_empty() || !size.is_finite() || size.abs().min_element() <= 0.0 {
            return None;
        }
        let place = |at: IVec2| {
            IVec2::new(
                if size.x < 0.0 { -at.x - 1 } else { at.x },
                if size.y < 0.0 { -at.y - 1 } else { at.y },
            )
        };
        let all = || cells.iter().chain(border).map(|at| place(*at));
        let low = all().reduce(IVec2::min)?;
        let high = all().reduce(IVec2::max)?;
        let wide = high.as_i64vec2() - low.as_i64vec2() + 1;
        if wide.x.checked_mul(wide.y)? > MOST {
            log::warn!("a collider of cells is spread too far and is ignored");
            return None;
        }
        let wide = wide.as_ivec2();
        let mut grid = Self {
            size: size.abs(),
            low,
            wide,
            places: vec![Place::Empty; (wide.x * wide.y) as usize],
        };
        for (list, kind) in [(border, Place::Border), (cells, Place::Own)] {
            for at in list {
                let index = grid.index(place(*at));
                grid.places[index?] = kind;
            }
        }
        Some(grid)
    }

    fn index(&self, at: IVec2) -> Option<usize> {
        let at = at - self.low;
        let inside = at.cmpge(IVec2::ZERO).all() && at.cmplt(self.wide).all();
        inside.then(|| (at.y * self.wide.x + at.x) as usize)
    }

    fn get(&self, at: IVec2) -> Place {
        self.index(at)
            .map_or(Place::Empty, |index| self.places[index])
    }

    /// All places joined to few boxes: the left lower place and the one behind
    /// the right upper. Rows stay whole, so that floors are one piece.
    pub fn boxes(&self) -> Vec<(IVec2, IVec2)> {
        let mut done = Vec::new();
        let mut open: Vec<(IVec2, IVec2)> = Vec::new();
        for y in 0..=self.wide.y {
            let mut grown: Vec<(IVec2, IVec2)> = Vec::new();
            let mut start = None;
            for x in 0..=self.wide.x {
                let at = self.low + IVec2::new(x, y);
                match (self.get(at) == Place::Own, start) {
                    (true, None) => start = Some(at.x),
                    (false, Some(from)) => {
                        let same = open.iter().position(|(a, b)| (a.x, b.x) == (from, at.x));
                        let low = same.map(|index| open.swap_remove(index).0);
                        let low = low.unwrap_or(IVec2::new(from, at.y));
                        grown.push((low, IVec2::new(at.x, at.y + 1)));
                        start = None;
                    }
                    _ => {}
                }
            }
            done.append(&mut open);
            open = grown;
        }
        done
    }

    /// Own places that touch an area.
    pub fn within(&self, low: Vec2, high: Vec2) -> impl Iterator<Item = IVec2> + '_ {
        let last = self.low + self.wide - 1;
        let from = (low / self.size).floor().as_ivec2().max(self.low);
        let to = (high / self.size).floor().as_ivec2().min(last);
        let all = (from.y..=to.y).flat_map(move |y| (from.x..=to.x).map(move |x| IVec2::new(x, y)));
        all.filter(|at| self.get(*at) == Place::Own)
    }

    pub fn center(&self, at: IVec2) -> Vec2 {
        (at.as_vec2() + 0.5) * self.size
    }

    /// `normal` without the parts that point into a neighbour, if any is left.
    pub fn outwards(&self, at: IVec2, normal: Vec2) -> Option<Vec2> {
        let free = |way: IVec2| self.get(at + way) == Place::Empty;
        let part = |along: f32, way: IVec2| {
            let way = if along > 0.0 { way } else { -way };
            if free(way) {
                along
            } else {
                0.0
            }
        };
        let left = Vec2::new(part(normal.x, IVec2::X), part(normal.y, IVec2::Y));
        (left.length() > NOISE).then(|| left.normalize())
    }

    /// Whether something at `point` on the surface is really pushed along
    /// `normal`, or only by an edge between two places.
    pub fn is_real(&self, point: Vec2, normal: Vec2) -> bool {
        let inside = point - normal * self.size.min_element() * 0.25;
        // A point right on a corner may be a hair outside.
        let aside = normal.perp() * self.size.min_element() * 0.02;
        let mut near = [inside, inside - aside, inside + aside]
            .into_iter()
            .map(|point| (point / self.size).floor().as_ivec2())
            .filter(|at| self.get(*at) == Place::Own)
            .peekable();
        let real = |at| {
            let way = self.outwards(at, normal);
            way.is_some_and(|way| way.dot(normal) > 0.999)
        };
        near.peek().is_none() || near.any(real)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_become_few_boxes() {
        // Two rows of five, and one more on top of the second.
        let mut cells: Vec<IVec2> = (0..10).map(|i| IVec2::new(i % 5, i / 5)).collect();
        cells.push(IVec2::new(1, 2));
        let border = vec![IVec2::new(5, 1)];
        let grid = Grid::new(&cells, &border, Vec2::new(2.0, 1.0)).unwrap();
        assert_eq!(
            grid.boxes(),
            [
                (IVec2::ZERO, IVec2::new(5, 2)),
                (IVec2::new(1, 2), IVec2::new(2, 3))
            ]
        );
        assert_eq!(
            grid.within(Vec2::new(-9.0, 1.5), Vec2::new(3.0, 9.0))
                .count(),
            3
        );
        assert_eq!(grid.outwards(IVec2::new(4, 1), Vec2::X), None);
        assert_eq!(grid.outwards(IVec2::new(4, 0), Vec2::X), Some(Vec2::X));
        assert!(!grid.is_real(Vec2::new(10.0, 1.5), Vec2::X));
        assert!(!grid.is_real(Vec2::new(10.0, 2.0001), Vec2::X));
        assert!(grid.is_real(Vec2::new(10.0, 0.5), Vec2::X));
        assert!(grid.is_real(Vec2::new(4.0, 2.0), Vec2::Y));
        // What is mirrored counts the other way.
        let grid = Grid::new(&[IVec2::ZERO], &[], Vec2::new(-1.0, 1.0)).unwrap();
        assert_eq!(grid.boxes(), [(IVec2::new(-1, 0), IVec2::new(0, 1))]);
        assert!(Grid::new(&[IVec2::ZERO, IVec2::splat(1 << 30)], &[], Vec2::ONE).is_none());
    }
}
