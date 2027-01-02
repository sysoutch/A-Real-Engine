//! The shadows of the sun: where its maps lie, from sharp ones close to the
//! camera to wide ones far away, and which of them have to be drawn anew.

use rustc_hash::FxHashMap;

use glam::camera::rh::proj::directx::orthographic;
use glam::{Mat4, Vec2, Vec3, Vec3Swizzles, Vec4};

use super::Detail;

/// Also in `shaders/shadows.wgsl`.
pub(super) const MAX_CASCADES: usize = 4;
/// How far each map reaches, next to the shadow distance.
const REACHES: [f32; MAX_CASCADES] = [1.0 / 9.0, 1.0 / 3.0, 1.0, 3.0];
/// From here to `BLEND_END`, the next wider map takes over. As a share of
/// the way from the middle of a map to its edge. Also in `shaders/shadows.wgsl`.
const BLEND_START: f32 = 0.8;
/// How far the middle of a map lies in front of the camera, next to its reach.
const AHEAD: f32 = 0.7;
/// A map follows the camera in steps of this many of its pixels, or shadows
/// would crawl and none could be kept. A sixteenth of its width.
const STEPS: f32 = 16.0;
/// The maps see this far along the light, up and down, at least.
const DEPTH: f32 = 150.0;
/// So many pictures long something has to stay as it is to count as still.
const STILL: u64 = 8;
/// When the still things of a map changed twice in so many pictures, they are
/// expected to change again, and are not worth keeping.
const RESTLESS: u64 = 5;

/// How many maps there are.
pub(super) fn count(detail: Detail) -> usize {
    match detail {
        Detail::Off | Detail::Low => 2,
        Detail::Medium => 3,
        Detail::High | Detail::Ultra => 4,
    }
}

/// How far each of the maps reaches, in meters. Small ones are sharp, so soft
/// shadows get wider ones, and need fewer.
fn reaches(distance: f32, softness: f32, detail: Detail) -> Vec<f32> {
    let distance = distance.max(0.1);
    let soft = softness.clamp(1.0, 3.0);
    let wanted = match detail {
        Detail::Off | Detail::Low => &REACHES[1..3],
        Detail::Medium => &REACHES[..3],
        Detail::High | Detail::Ultra => &REACHES[..],
    };
    let mut reaches: Vec<f32> = wanted
        .iter()
        .map(|&share| match share {
            // Threefold softness is as soft as with a single map.
            share if share < 0.2 => distance * share * soft * soft,
            share if share < 1.0 => distance * share * soft,
            share => distance * share,
        })
        .collect();
    let mut index = 0;
    while index + 1 < reaches.len() {
        match reaches[index] > reaches[index + 1] * 0.7 {
            true => drop(reaches.remove(index)),
            false => index += 1,
        }
    }
    reaches
}

/// The maps of the sun for one camera.
#[derive(Clone)]
pub(super) struct SunMaps {
    /// Turns the world so that the light shines along Z.
    turn: Mat4,
    /// The middle of each map after that, and how far it reaches.
    maps: Vec<(Vec2, f32)>,
    /// The middle along the light, and how far they see from there.
    middle: f32,
    depth: f32,
    /// The width of a map in pixels.
    size: f32,
    softness: f32,
}

impl SunMaps {
    /// Turns places in the world into places in the maps, in meters, with
    /// depth from 0 to 1.
    pub fn matrix(&self) -> Mat4 {
        orthographic(-1.0, 1.0, -1.0, 1.0, -self.depth, self.depth)
            * Mat4::from_translation(Vec3::new(0.0, 0.0, -self.middle))
            * self.turn
    }

    /// What a map sees.
    pub fn matrix_of(&self, map: usize) -> Mat4 {
        let (center, reach) = self.maps[map];
        Mat4::from_scale(Vec3::new(1.0 / reach, 1.0 / reach, 1.0))
            * Mat4::from_translation(-center.extend(0.0))
            * self.matrix()
    }

    pub fn len(&self) -> usize {
        self.maps.len()
    }

    /// For shaders: the middle, one by the reach (zero for none), and how far
    /// in front of its shadow map something lies that is still lit.
    pub fn uniforms(&self) -> [Vec4; MAX_CASCADES] {
        let mut uniforms = [Vec4::ZERO; MAX_CASCADES];
        for (uniform, (center, reach)) in uniforms.iter_mut().zip(&self.maps) {
            let bias = 0.02 + self.texel(*reach) * 2.0 * self.softness.max(1.0);
            *uniform = center.extend(1.0 / reach).extend(bias / (2.0 * self.depth));
        }
        uniforms
    }

    fn texel(&self, reach: f32) -> f32 {
        2.0 * reach / self.size
    }

    /// Where something is in the maps.
    pub fn place(&self, world: Vec3) -> Vec3 {
        self.turn.transform_point3(world)
    }

    /// Whether a ball can throw a shadow into a map that one can see.
    pub fn holds(&self, map: usize, place: Vec3, radius: f32) -> bool {
        let (center, reach) = self.maps[map];
        let away = (place.xy() - center).abs().max_element();
        away < reach + radius
            && (place.z - self.middle).abs() < self.depth + radius
            && radius * 2.0 > self.texel(reach)
    }

    /// Whether nobody looks at this part of a map, because a sharper one shows
    /// it.
    pub fn is_covered(&self, map: usize, place: Vec3, radius: f32) -> bool {
        let Some((center, inner)) = map.checked_sub(1).map(|before| self.maps[before]) else {
            return false;
        };
        let margin = self.texel(self.maps[map].1) * (4.0 + 2.0 * self.softness);
        (place.xy() - center).abs().max_element() + radius + margin < inner * BLEND_START
    }

    /// How many pixels of a map one meter covers.
    pub fn pixels(&self, map: usize) -> f32 {
        1.0 / self.texel(self.maps[map].1)
    }
}

/// What has to be drawn for a map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Redraw {
    /// It is as it should be.
    Nothing,
    /// Everything, straight into the map.
    All,
    /// The moving things, on top of the kept picture of the still ones. That
    /// one may have to be drawn first.
    Moving { keep: bool },
}

/// What a map shows now.
#[derive(Debug, Clone, Copy, Default)]
struct State {
    /// The number of the still things in it, see [`Kept::redraw`].
    shown: Option<u64>,
    /// There are moving things in it too.
    moving: bool,
    /// The number of the still things in the kept picture.
    kept: Option<u64>,
    /// What was asked for last, and the picture in which that changed.
    last: u64,
    changed: u64,
}

/// Remembers from picture to picture what the maps show, and what stood still.
#[derive(Default)]
pub(super) struct Kept {
    picture: u64,
    /// The first and the last picture that something was in, as it is.
    seen: FxHashMap<u64, (u64, u64)>,
    states: [State; MAX_CASCADES],
    turn: Mat4,
    maps: Vec<(Vec2, f32)>,
    middle: f32,
}

impl Kept {
    /// To be called once for each picture.
    pub fn begin(&mut self) {
        self.picture += 1;
        let picture = self.picture;
        if picture.is_multiple_of(64) {
            self.seen.retain(|_, (_, last)| *last + 1 >= picture);
        }
    }

    /// The maps are new and empty.
    pub fn forget(&mut self) {
        self.states = Default::default();
    }

    /// Finds the places of the maps for a camera.
    pub fn maps(
        &mut self,
        (position, forward): (Vec3, Vec3),
        to_sun: Vec3,
        (distance, softness): (f32, f32),
        detail: Detail,
        size: u32,
    ) -> SunMaps {
        let up = match to_sun.y.abs() > 0.99 {
            true => Vec3::Z,
            false => Vec3::Y,
        };
        let turn = glam::camera::rh::view::look_at_mat4(Vec3::ZERO, -to_sun, up);
        let reaches = reaches(distance, softness, detail);
        // A camera that moves back and forth at a border stays with one place.
        let follow = |old: Option<f32>, wanted: f32, step: f32| match old {
            Some(old) if (old - wanted).abs() < step * 0.75 => old,
            _ => (wanted / step).round() * step,
        };
        let same = self.turn == turn && self.maps.len() == reaches.len();
        let maps: Vec<(Vec2, f32)> = reaches
            .iter()
            .enumerate()
            .map(|(index, &reach)| {
                let wanted = turn.transform_point3(position + forward * reach * AHEAD);
                let old = self.maps.get(index).filter(|old| same && old.1 == reach);
                let step = 2.0 * reach / STEPS;
                let center = Vec2::new(
                    follow(old.map(|old| old.0.x), wanted.x, step),
                    follow(old.map(|old| old.0.y), wanted.y, step),
                );
                (center, reach)
            })
            .collect();
        let widest = reaches.last().copied().unwrap_or(1.0);
        let depth = DEPTH.max(widest * 1.5);
        let wanted = turn.transform_point3(position + forward * widest * AHEAD).z;
        let old = same.then_some(self.middle);
        let middle = follow(old, wanted, depth / 4.0);
        (self.turn, self.maps, self.middle) = (turn, maps.clone(), middle);
        SunMaps {
            turn,
            maps,
            middle,
            depth,
            size: size as f32,
            softness,
        }
    }

    /// Whether something with this number has been there for a while.
    pub fn is_still(&mut self, number: u64) -> bool {
        let picture = self.picture;
        let (first, last) = self.seen.entry(number).or_insert((picture, picture));
        if *last + 1 < picture {
            *first = picture;
        }
        *last = picture;
        picture - *first >= STILL
    }

    /// Decides what to draw for a map. `still` is a number that is another one
    /// whenever anything about the still things or the place of the map is
    /// different, or none if there are no still things.
    pub fn redraw(&mut self, map: usize, still: Option<u64>, moving: bool) -> Redraw {
        let state = &mut self.states[map];
        let number = still.unwrap_or(0);
        let calm = state.last == number || self.picture > state.changed + RESTLESS;
        if state.last != number {
            (state.last, state.changed) = (number, self.picture);
        }
        if !moving && !state.moving && state.shown == Some(number) {
            return Redraw::Nothing;
        }
        let keep = state.kept != Some(number);
        let from_kept = still.is_some() && (!keep || (moving && calm));
        (state.shown, state.moving) = (Some(number), moving);
        if !from_kept {
            return Redraw::All;
        }
        state.kept = still;
        Redraw::Moving { keep }
    }
}

/// Makes one number of many. Not for secrets, but fast.
pub(super) fn mix(number: u64, next: u64) -> u64 {
    let mixed = (number ^ next).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    mixed ^ (mixed >> 29)
}

pub(super) fn number_of(matrix: &Mat4) -> u64 {
    matrix
        .to_cols_array()
        .as_chunks::<2>()
        .0
        .iter()
        .fold(1, |number, pair| {
            let pair = (pair[0].to_bits() as u64) << 32 | pair[1].to_bits() as u64;
            mix(number, pair)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soft_shadows_use_wide_maps() {
        let near = |softness| reaches(90.0, softness, Detail::High);
        assert_eq!(near(1.0), [10.0, 30.0, 90.0, 270.0]);
        assert_eq!(near(0.0), near(1.0));
        assert_eq!(near(3.0), [90.0, 270.0]);
        assert_eq!(reaches(90.0, 1.0, Detail::Low), [30.0, 90.0]);
    }

    #[test]
    fn maps_move_in_whole_pixels_and_rarely() {
        let mut kept = Kept::default();
        let mut moves = 0;
        let mut before: Option<Vec4> = None;
        for step in 0..1000 {
            let eye = Vec3::new(step as f32 * 0.01, 2.0, 0.0);
            let sun = Vec3::new(0.3, 0.8, 0.2).normalize();
            let maps = kept.maps((eye, Vec3::X), sun, (90.0, 1.0), Detail::High, 2048);
            let place = maps.uniforms()[1];
            let moved = before.map_or(Vec4::ZERO, |before| place - before);
            let pixels = moved * maps.pixels(1);
            assert!((pixels.x - pixels.x.round()).abs() < 0.01);
            moves += (moved != Vec4::ZERO) as u32;
            before = Some(place);
            // What is in front of the camera is always in the sharpest map.
            assert!(maps.holds(0, maps.place(eye + Vec3::X * 5.0), 0.1));
        }
        assert!(moves < 8, "{moves} moves in ten meters");
    }

    #[test]
    fn still_things_are_drawn_once() {
        let mut kept = Kept::default();
        let mut next = |still, moving| {
            kept.begin();
            kept.redraw(0, still, moving)
        };
        assert_eq!(next(Some(1), false), Redraw::All);
        assert_eq!(next(Some(1), false), Redraw::Nothing);
        // Something walks in.
        assert_eq!(next(Some(1), true), Redraw::Moving { keep: true });
        assert_eq!(next(Some(1), true), Redraw::Moving { keep: false });
        // It leaves, and has to be wiped out.
        assert_eq!(next(Some(1), false), Redraw::Moving { keep: false });
        assert_eq!(next(Some(1), false), Redraw::Nothing);
        // Under a moving sun, keeping would be for nothing.
        for number in 2..5 {
            next(Some(number), true);
        }
        assert_eq!(next(Some(5), true), Redraw::All);
        assert_eq!(next(None, true), Redraw::All);
    }

    #[test]
    fn what_moves_is_not_still() {
        let mut kept = Kept::default();
        let mut still = 0;
        for picture in 0..20 {
            kept.begin();
            still += kept.is_still(7) as u32;
            assert!(!kept.is_still(100 + picture));
        }
        assert_eq!(still, 20 - STILL as u32);
    }
}
