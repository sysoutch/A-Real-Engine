//! Finds out what does not have to be drawn: what is outside of the picture,
//! and what is hidden behind something else.

use std::collections::HashMap;
use std::ops::Range;

use glam::{Mat4, Vec3, Vec4, Vec4Swizzles};

use super::Mesh;

/// The six sides of what a camera or the sun sees, each as a direction that
/// points inwards and a distance.
pub(super) struct Frustum([Vec4; 6]);

impl Frustum {
    /// From a matrix that turns places into clip space with depth from 0 to 1.
    pub fn new(clip: Mat4) -> Self {
        let rows = clip.transpose();
        let (x, y, z, w) = (rows.x_axis, rows.y_axis, rows.z_axis, rows.w_axis);
        Self([w + x, w - x, w + y, w - y, z, w - z].map(|side| {
            let length = side.truncate().length();
            if length > 0.0 {
                side / length
            } else {
                side
            }
        }))
    }

    /// Only what shows in a part of a picture of this size: left, top, width and height.
    pub fn of_part(clip: Mat4, part: (u32, u32, u32, u32), size: (u32, u32)) -> Self {
        let (left, top, wide, high) = part;
        let along = |pixel: u32, all: u32| pixel as f32 / all.max(1) as f32 * 2.0 - 1.0;
        let (from, to) = (along(left, size.0), along(left + wide, size.0));
        // Pixels are counted from the top.
        let (high_y, low_y) = (-along(top, size.1), -along(top + high, size.1));
        // Moves and stretches that part over the whole picture.
        let stretch = |from: f32, to: f32| 2.0 / (to - from).max(1e-6);
        let (x, y) = (stretch(from, to), stretch(low_y, high_y));
        let shift = Vec4::new(-from * x - 1.0, -low_y * y - 1.0, 0.0, 1.0);
        let zoom = Mat4::from_cols(Vec4::X * x, Vec4::Y * y, Vec4::Z, shift);
        Self::new(zoom * clip)
    }

    /// Whether any part of a ball can be inside.
    pub fn touches(&self, center: Vec3, radius: f32) -> bool {
        self.0
            .iter()
            .all(|side| side.truncate().dot(center) + side.w >= -radius)
    }
}

/// Meshes with fewer triangles are drawn whole.
const WORTH_PIECES: usize = 8_000;
/// How many triangles a piece has, roughly.
const PIECE: usize = 2_500;
const MOST_PIECES: usize = 64;
/// Neighbouring pieces share a call. If the visible ones lie apart, this many
/// calls are allowed, and the smallest gaps are drawn too.
pub(super) const MOST_RANGES: usize = 4;

/// A part of a large mesh that is left out on its own.
#[derive(Debug, Clone)]
pub(super) struct Piece {
    /// Opposite corners of the box around it.
    pub low: Vec3,
    pub high: Vec3,
    pub indices: Range<u32>,
}

/// The block each triangle lies in, for about `wanted` blocks with equal
/// sides. Blocks that are close to each other get close numbers.
pub(super) fn blocks_of(mesh: &Mesh, wanted: usize) -> Vec<u32> {
    let place = |index: u32| Vec3::from(mesh.vertices[index as usize].position);
    let corners = || mesh.indices.iter().map(|&index| place(index));
    let low = corners().fold(Vec3::MAX, Vec3::min);
    let size = corners().fold(Vec3::MIN, Vec3::max) - low;
    let longest = size.max_element();
    if wanted < 2 || longest <= 0.0 || !longest.is_finite() {
        return vec![0; mesh.indices.len() / 3];
    }
    let mut along = 1;
    let blocks = |along: usize| {
        let side = longest / along as f32;
        (size / side).ceil().max(Vec3::ONE).element_product() as usize
    };
    while blocks(along) < wanted {
        along += 1;
    }
    let side = longest / along as f32;
    let number = |triangle: &[u32; 3]| {
        let middle = (place(triangle[0]) + place(triangle[1]) + place(triangle[2])) / 3.0;
        let block = ((middle - low) / side).as_uvec3();
        (0..8).fold(0u32, |number, bit| {
            let pick = |value: u32, shift: u32| (value >> bit & 1) << (bit * 3 + shift);
            number | pick(block.x, 0) | pick(block.z, 1) | pick(block.y, 2)
        })
    };
    mesh.indices.as_chunks::<3>().0.iter().map(number).collect()
}

/// Cuts a large mesh into blocks by sorting its triangles. Gives the sorted
/// indices and the pieces, or nothing if the mesh is small.
pub(super) fn cut(mesh: &Mesh) -> Option<(Vec<u32>, Vec<Piece>)> {
    let count = mesh.indices.len() / 3;
    if count < WORTH_PIECES || mesh.skin.is_some() {
        return None;
    }
    let place = |index: u32| Vec3::from(mesh.vertices[index as usize].position);
    let wanted = (count / PIECE).clamp(2, MOST_PIECES);
    let numbers = blocks_of(mesh, wanted).into_iter();
    let mut triangles: Vec<(u32, &[u32; 3])> =
        numbers.zip(mesh.indices.as_chunks::<3>().0).collect();
    triangles.sort_by_key(|(number, _)| *number);

    let mut indices = Vec::with_capacity(count * 3);
    let mut pieces: Vec<Piece> = Vec::new();
    let mut current = None;
    for (number, triangle) in triangles {
        let start = indices.len() as u32;
        if current != Some(number) {
            current = Some(number);
            pieces.push(Piece {
                low: Vec3::MAX,
                high: Vec3::MIN,
                indices: start..start,
            });
        }
        if let Some(piece) = pieces.last_mut() {
            for &index in triangle {
                piece.low = piece.low.min(place(index));
                piece.high = piece.high.max(place(index));
            }
            piece.indices.end = start + 3;
        }
        indices.extend_from_slice(triangle);
    }
    Some((indices, pieces))
}

/// Joins the ranges of visible pieces, which come in order, into `most` at the
/// most.
pub(super) fn join(visible: impl Iterator<Item = Range<u32>>, most: usize) -> Vec<Range<u32>> {
    let mut ranges: Vec<Range<u32>> = Vec::new();
    for range in visible {
        match ranges.last_mut() {
            Some(last) if last.end == range.start => last.end = range.end,
            _ => ranges.push(range),
        }
    }
    while ranges.len() > most {
        let gap = |index: &usize| ranges[index + 1].start - ranges[*index].end;
        let Some(smallest) = (0..ranges.len() - 1).min_by_key(gap) else {
            break;
        };
        ranges[smallest].end = ranges[smallest + 1].end;
        ranges.remove(smallest + 1);
    }
    ranges
}

/// The box around a box that was moved, turned and scaled.
pub(super) fn box_around(matrix: &Mat4, low: Vec3, high: Vec3) -> (Vec3, Vec3) {
    let middle = matrix.transform_point3((low + high) * 0.5);
    let half = (high - low) * 0.5;
    let reach = matrix.x_axis.xyz().abs() * half.x
        + matrix.y_axis.xyz().abs() * half.y
        + matrix.z_axis.xyz().abs() * half.z;
    (middle - reach, middle + reach)
}

/// What hides others has to be simple enough to draw on the processor.
const MOST_TRIANGLES: usize = 10_000;
/// All that hide others in one picture.
const TRIANGLES_PER_PICTURE: usize = 16_000;
/// How many things hide others in one picture, the largest first.
const MOST_OCCLUDERS: usize = 40;
/// How large something must look to hide others: its radius by its distance.
const SMALLEST: f32 = 0.06;
/// Pixels of the small depth picture from left to right.
const WIDTH: usize = 192;
/// How much nearer than a box its cover has to be, as depth. The surface of
/// something large is only known this well, and must not hide itself.
const ROUNDING: f32 = 4e-6;
/// So many triangles have to be saved, or the graphics card would have drawn
/// them faster than it takes to find out.
const WORTH_IT: u64 = 20_000;
/// Pictures that saved too little after which it is only tried now and then.
const PATIENCE: u32 = 30;
const PAUSE: u32 = 12;

/// A mesh as something to hide behind: corners that share a place are one.
struct Shape {
    places: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
    /// Two corners and the triangles on both sides. The second is missing
    /// where the surface ends.
    edges: Vec<([u32; 2], u32, Option<u32>)>,
}

impl Shape {
    fn new(mesh: &Mesh) -> Self {
        let mut numbers: HashMap<[u32; 3], u32> = HashMap::new();
        let mut places = Vec::new();
        let welded: Vec<u32> = mesh
            .vertices
            .iter()
            .map(|vertex| {
                // Adding zero makes -0 and 0 the same.
                let key = vertex.position.map(|value| (value + 0.0).to_bits());
                *numbers.entry(key).or_insert_with(|| {
                    places.push(Vec3::from(vertex.position));
                    places.len() as u32 - 1
                })
            })
            .collect();
        let triangles: Vec<[u32; 3]> = mesh
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|corner| [corner[0], corner[1], corner[2]].map(|index| welded[index as usize]))
            .filter(|[a, b, c]| a != b && b != c && c != a)
            .collect();
        let mut sides: HashMap<[u32; 2], Vec<u32>> = HashMap::new();
        for (index, [a, b, c]) in triangles.iter().copied().enumerate() {
            for (from, to) in [(a, b), (b, c), (c, a)] {
                let edge = [from.min(to), from.max(to)];
                sides.entry(edge).or_default().push(index as u32);
            }
        }
        let edges = sides
            .into_iter()
            .map(|(edge, triangles)| match triangles[..] {
                [one, other] => (edge, one, Some(other)),
                // Where three meet, no one can say what is open.
                _ => (edge, triangles[0], None),
            })
            .collect();
        Self {
            places,
            triangles,
            edges,
        }
    }
}

/// Something solid that others may be behind.
pub(super) struct Occluder {
    pub mesh: u32,
    pub matrix: Mat4,
    pub double_sided: bool,
    /// Its radius by its distance from the camera.
    pub apparent: f32,
    pub triangles: usize,
}

impl Occluder {
    pub fn is_useful(&self) -> bool {
        self.apparent > SMALLEST && self.triangles <= MOST_TRIANGLES
    }
}

/// A small depth picture of the largest solid things, drawn on the processor
/// before anything goes to the graphics card. What is behind it everywhere is
/// left out. It errs on the side of showing too much: the outlines of things
/// count as open, so nothing disappears that can be seen through a gap.
#[derive(Default)]
pub(super) struct Hidden {
    shapes: HashMap<u32, (u64, Shape)>,
    size: (usize, usize),
    clip: Mat4,
    /// The farthest depth that is covered in each pixel. 1 is nothing.
    depth: Vec<f32>,
    /// The same for one thing, before it is added.
    single: Vec<f32>,
    open: Vec<bool>,
    /// Where `open` was set.
    lined: Vec<Range<usize>>,
    corners: Vec<Vec4>,
    fronts: Vec<bool>,
    /// Pictures in a row that saved too little.
    in_vain: u32,
    /// Things that were hidden in this picture, and their triangles.
    pub found: u32,
    saved: u64,
}

impl Hidden {
    /// Whether the next picture is worth the effort.
    pub fn is_worth_it(&self) -> bool {
        self.in_vain < PATIENCE || self.in_vain.is_multiple_of(PAUSE)
    }

    /// Call it before every picture.
    pub fn begin(&mut self) {
        self.found = 0;
        self.saved = 0;
    }

    /// Call it after every picture.
    pub fn finish(&mut self) {
        self.in_vain = match self.saved >= WORTH_IT {
            true => 0,
            false => self.in_vain.wrapping_add(1).max(1),
        };
    }

    /// Notes something that [`Self::hides`] found, with its triangles.
    pub fn count(&mut self, triangles: u32) {
        self.found += 1;
        self.saved += triangles as u64;
    }

    /// Draws the depth picture. Gives whether there is anything to be behind.
    pub fn draw<'a>(
        &mut self,
        clip: Mat4,
        size: (u32, u32),
        mut occluders: Vec<Occluder>,
        mesh: impl Fn(u32) -> Option<(&'a Mesh, u64)>,
    ) -> bool {
        occluders.sort_by(|a, b| b.apparent.total_cmp(&a.apparent));
        let height = (WIDTH as f32 * size.1 as f32 / size.0.max(1) as f32) as usize;
        self.size = (WIDTH, height.clamp(16, WIDTH * 3));
        self.clip = clip;
        let pixels = self.size.0 * self.size.1;
        self.depth.clear();
        self.depth.resize(pixels, 1.0);
        // These two stay clear between things.
        self.single.resize(pixels, 1.0);
        self.open.resize(pixels, false);
        occluders.truncate(MOST_OCCLUDERS);
        let mut room = TRIANGLES_PER_PICTURE;
        let mut any = false;
        for occluder in occluders {
            if occluder.triangles > room {
                continue;
            }
            let Some((mesh, version)) = mesh(occluder.mesh) else {
                continue;
            };
            room -= occluder.triangles;
            let known = self.shapes.get(&occluder.mesh).map(|shape| shape.0);
            if known != Some(version) {
                self.shapes
                    .insert(occluder.mesh, (version, Shape::new(mesh)));
            }
            any |= self.add(&occluder);
        }
        any
    }

    /// A place in clip space as pixels and depth. There is one more pixel on
    /// every side than the camera sees.
    fn pixel(&self, clip: Vec4) -> Vec3 {
        let (width, height) = (self.size.0 as f32, self.size.1 as f32);
        let w = clip.w.max(1e-6);
        Vec3::new(
            1.0 + (clip.x / w * 0.5 + 0.5) * (width - 2.0),
            1.0 + (clip.y / w * 0.5 + 0.5) * (height - 2.0),
            clip.z / w,
        )
    }

    fn add(&mut self, occluder: &Occluder) -> bool {
        // Taken out while it is drawn, and put back below.
        let Some((version, shape)) = self.shapes.remove(&occluder.mesh) else {
            return false;
        };
        let (width, height) = self.size;
        let to_clip = self.clip * occluder.matrix;
        let mirrored = occluder.matrix.determinant() < 0.0;
        self.corners.clear();
        self.corners.extend(
            shape
                .places
                .iter()
                .map(|&place| to_clip * place.extend(1.0)),
        );
        self.fronts.clear();
        // The pixels it touches.
        let mut area = [width, height, 0, 0];

        for triangle in &shape.triangles {
            let [a, b, c] = triangle.map(|index| self.corners[index as usize]);
            // Turns counter-clockwise on the screen, also behind the camera.
            let turn = a.xyw().dot(b.xyw().cross(c.xyw()));
            let front = (turn > 0.0) != mirrored;
            self.fronts.push(front);
            if !(front || occluder.double_sided) || a.z.max(b.z).max(c.z) <= 0.0 {
                continue;
            }
            if a.z >= 0.0 && b.z >= 0.0 && c.z >= 0.0 {
                self.fill([a, b, c].map(|corner| self.pixel(corner)), &mut area);
                continue;
            }
            // Cut off what is too close to the camera. The cut is an outline.
            let mut kept = Vec::with_capacity(4);
            let mut cut = Vec::with_capacity(2);
            for (from, to) in [(a, b), (b, c), (c, a)] {
                if from.z >= 0.0 {
                    kept.push(from);
                }
                if (from.z >= 0.0) != (to.z >= 0.0) {
                    let place = from.lerp(to, from.z / (from.z - to.z));
                    kept.push(place);
                    cut.push(place);
                }
            }
            for index in 2..kept.len() {
                let corners = [kept[0], kept[index - 1], kept[index]];
                self.fill(corners.map(|corner| self.pixel(corner)), &mut area);
            }
            if let [from, to] = cut[..] {
                self.outline(from, to);
            }
        }
        for &([from, to], one, other) in &shape.edges {
            let front = |triangle: u32| self.fronts[triangle as usize];
            if other.is_some_and(|other| front(one) == front(other)) {
                continue;
            }
            self.outline(self.corners[from as usize], self.corners[to as usize]);
        }
        self.shapes.insert(occluder.mesh, (version, shape));

        // A pixel counts if it and all around it are covered, with the
        // farthest depth among them.
        let [left, bottom, right, top] = area;
        let mut any = false;
        for y in bottom.max(1)..top.min(height - 1) {
            for x in left.max(1)..right.min(width - 1) {
                let index = y * width + x;
                if self.open[index] || self.single[index] >= self.depth[index] {
                    continue;
                }
                let mut farthest = 0.0f32;
                for row in [index - width, index, index + width] {
                    for &depth in &self.single[row - 1..=row + 1] {
                        farthest = farthest.max(depth);
                    }
                }
                if farthest < self.depth[index] {
                    self.depth[index] = farthest;
                    any = true;
                }
            }
        }
        // Only what was touched has to be cleared for the next one.
        for y in bottom..top {
            self.single[y * width + left..y * width + right].fill(1.0);
        }
        for range in self.lined.drain(..) {
            self.open[range].fill(false);
        }
        any
    }

    /// Covers the pixels whose middle is in the triangle.
    fn fill(&mut self, [a, b, c]: [Vec3; 3], area: &mut [usize; 4]) {
        let (width, height) = self.size;
        let low = a.min(b).min(c);
        let high = a.max(b).max(c);
        let first = |value: f32| (value - 0.5).ceil().max(0.0) as usize;
        let last = |value: f32, size: usize| ((value + 0.5).floor().max(0.0) as usize).min(size);
        let (left, bottom) = (first(low.x), first(low.y));
        let (right, top) = (last(high.x, width), last(high.y, height));
        if left >= right || bottom >= top {
            return;
        }
        let (ab, ac) = (b - a, c - a);
        let turn = ab.x * ac.y - ab.y * ac.x;
        if turn.abs() < 1e-9 {
            return;
        }
        *area = [
            area[0].min(left),
            area[1].min(bottom),
            area[2].max(right),
            area[3].max(top),
        ];
        // How the depth changes from pixel to pixel.
        let across = (ab.z * ac.y - ac.z * ab.y) / turn;
        let up = (ac.z * ab.x - ab.z * ac.x) / turn;
        let bias = (across.abs() + up.abs()) * 0.5;
        let sign = turn.signum();
        let edges = [(a, b), (b, c), (c, a)].map(|(from, to)| {
            let way = (to - from) * sign;
            (-way.y, way.x, way.y * from.x - way.x * from.y)
        });
        for y in bottom..top {
            let middle_y = y as f32 + 0.5;
            for x in left..right {
                let middle_x = x as f32 + 0.5;
                if edges
                    .iter()
                    .any(|(dx, dy, start)| dx * middle_x + dy * middle_y + start < 0.0)
                {
                    continue;
                }
                let depth = a.z + (middle_x - a.x) * across + (middle_y - a.y) * up + bias;
                let pixel = &mut self.single[y * width + x];
                *pixel = pixel.min(depth.min(high.z));
            }
        }
    }

    /// Opens all pixels a line goes through.
    fn outline(&mut self, mut from: Vec4, mut to: Vec4) {
        if from.z < 0.0 && to.z < 0.0 {
            return;
        }
        if from.z < 0.0 {
            from = from.lerp(to, from.z / (from.z - to.z));
        } else if to.z < 0.0 {
            to = to.lerp(from, to.z / (to.z - from.z));
        }
        let (width, height) = self.size;
        let (from, to) = (self.pixel(from), self.pixel(to));
        let (from, to) = if from.y <= to.y {
            (from, to)
        } else {
            (to, from)
        };
        let rows = to.y - from.y;
        let first = from.y.floor().max(0.0) as usize;
        let last = to.y.floor().min(height as f32 - 1.0);
        if last < 0.0 {
            return;
        }
        for y in first..=last as usize {
            // Where the line enters and leaves this row.
            let at = |y: f32| match rows > 1e-6 {
                true => from.x + (to.x - from.x) * ((y - from.y) / rows).clamp(0.0, 1.0),
                false => from.x,
            };
            let (enters, leaves) = match rows > 1e-6 {
                true => (at(y as f32), at(y as f32 + 1.0)),
                false => (from.x, to.x),
            };
            let left = enters.min(leaves).floor().max(0.0) as usize;
            let right = enters.max(leaves).floor().min(width as f32 - 1.0);
            if right < 0.0 || left > right as usize {
                continue;
            }
            let range = y * width + left..y * width + right as usize + 1;
            self.open[range.clone()].fill(true);
            self.lined.push(range);
        }
    }

    /// Whether everything in a box in the world is behind something else.
    pub fn hides(&self, low: Vec3, high: Vec3) -> bool {
        let mut least = Vec3::MAX;
        let mut most = Vec3::MIN;
        for corner in 0..8 {
            let pick = |bit: u32, low: f32, high: f32| match corner >> bit & 1 {
                0 => low,
                _ => high,
            };
            let place = Vec3::new(
                pick(0, low.x, high.x),
                pick(1, low.y, high.y),
                pick(2, low.z, high.z),
            );
            let clip = self.clip * place.extend(1.0);
            if clip.z <= 0.0 {
                return false;
            }
            let pixel = self.pixel(clip);
            least = least.min(pixel);
            most = most.max(pixel);
        }
        // Without the extra pixels at the border, which the camera cannot see.
        let (width, height) = self.size;
        let left = least.x.floor().max(1.0) as usize;
        let bottom = least.y.floor().max(1.0) as usize;
        let right = (most.x.floor().max(0.0) as usize + 1).min(width - 1);
        let top = (most.y.floor().max(0.0) as usize + 1).min(height - 1);
        if left >= right || bottom >= top {
            return false;
        }
        (bottom..top).all(|y| {
            self.depth[y * width + left..y * width + right]
                .iter()
                .all(|&depth| depth + ROUNDING < least.z)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::Camera;

    #[test]
    fn a_part_of_a_picture_sees_only_what_is_in_it() {
        let clip = glam::camera::rh::proj::directx::perspective(1.0, 1.0, 0.1, 100.0);
        // The quarter at the top on the right.
        let part = Frustum::of_part(clip, (50, 0, 50, 50), (100, 100));
        let sees = |x: f32, y: f32| part.touches(Vec3::new(x, y, -10.0), 0.1);
        assert!(sees(2.0, 2.0));
        assert!(!sees(-2.0, 2.0) && !sees(2.0, -2.0) && !sees(8.0, 2.0));
        let whole = Frustum::of_part(clip, (0, 0, 100, 100), (100, 100));
        assert!(whole.touches(Vec3::new(-2.0, -2.0, -10.0), 0.1));
        assert!(!whole.touches(Vec3::new(8.0, 0.0, -10.0), 0.1));
    }

    #[test]
    fn only_what_a_camera_can_see_touches_its_frustum() {
        let camera = Camera::perspective();
        // At the origin, looking down -Z.
        let seen = Frustum::new(camera.matrix(16.0 / 9.0));
        assert!(seen.touches(Vec3::new(0.0, 0.0, -10.0), 1.0));
        assert!(!seen.touches(Vec3::new(0.0, 0.0, 10.0), 1.0), "behind");
        assert!(
            !seen.touches(Vec3::new(40.0, 0.0, -10.0), 1.0),
            "to the side"
        );
        assert!(!seen.touches(Vec3::new(0.0, 0.0, -600.0), 1.0), "too far");
        // Its middle is outside, but it is large enough to reach in.
        assert!(seen.touches(Vec3::new(40.0, 0.0, -10.0), 40.0));
    }

    /// What a camera at the origin sees behind boxes of a size at places.
    fn behind(boxes: &[(Vec3, Vec3)]) -> Hidden {
        let mesh = Mesh::cuboid(Vec3::ONE);
        let mut hidden = Hidden::default();
        let occluders = boxes
            .iter()
            .map(|&(place, size)| Occluder {
                mesh: 0,
                matrix: Mat4::from_translation(place) * Mat4::from_scale(size),
                double_sided: false,
                apparent: 1.0,
                triangles: 12,
            })
            .collect();
        let clip = Camera::perspective().matrix(16.0 / 9.0);
        hidden.draw(clip, (1920, 1080), occluders, |_| Some((&mesh, 1)));
        hidden
    }

    fn hides(hidden: &Hidden, place: Vec3) -> bool {
        hidden.hides(place - Vec3::splat(0.5), place + Vec3::splat(0.5))
    }

    #[test]
    fn a_wall_hides_what_is_behind_it_and_nothing_else() {
        let wall = (Vec3::new(0.0, 0.0, -5.0), Vec3::new(4.0, 4.0, 0.2));
        let hidden = behind(&[wall]);
        assert!(hides(&hidden, Vec3::new(0.0, 0.0, -12.0)));
        assert!(!hides(&hidden, Vec3::new(0.0, 0.0, -3.0)), "in front");
        assert!(!hides(&hidden, Vec3::new(5.0, 0.0, -12.0)), "peeks out");
        assert!(!hides(&hidden, wall.0), "the wall itself");
        // From inside, only the backs of its sides are there, which nobody
        // sees.
        let inside = behind(&[(Vec3::ZERO, Vec3::splat(6.0))]);
        assert!(!hides(&inside, Vec3::new(0.0, 0.0, -12.0)));
    }

    #[test]
    fn nothing_large_hides_itself() {
        // Their corners are far outside of the picture, where rounding counts.
        for step in 0..400 {
            let far = 2.0 + step as f32 * 0.17;
            let place = Vec3::new(step as f32 * 0.03 - 6.0, 6.9, -far);
            for size in [Vec3::new(60.0, 24.0, 0.2), Vec3::new(300.0, 90.0, 2.0)] {
                let hidden = behind(&[(place, size)]);
                let half = size * 0.5;
                assert!(!hidden.hides(place - half, place + half), "{far} away");
            }
        }
    }

    #[test]
    fn a_thin_gap_between_walls_stays_open() {
        // Much thinner than a pixel of the small depth picture.
        for shift in [0.0, 0.01, 0.02, 0.03] {
            let wall = |x: f32| {
                let place = Vec3::new(x + shift, 0.0, -5.0);
                (place, Vec3::new(4.0, 4.0, 0.2))
            };
            let hidden = behind(&[wall(-2.005), wall(2.005)]);
            assert!(!hides(&hidden, Vec3::new(0.0, 0.0, -12.0)));
            assert!(hides(&hidden, Vec3::new(3.0, 0.0, -12.0)));
        }
    }

    #[test]
    fn a_large_mesh_is_cut_into_pieces_that_make_the_whole() {
        assert!(cut(&Mesh::plane(10.0, 8)).is_none(), "small");
        let mesh = Mesh::plane(40.0, 120);
        let (indices, pieces) = cut(&mesh).expect("28800 triangles");
        assert!(pieces.len() > 4);
        let sorted = |indices: &[u32]| {
            let mut all: Vec<Vec<u32>> = indices.chunks(3).map(<[u32]>::to_vec).collect();
            all.sort();
            all
        };
        assert_eq!(sorted(&indices), sorted(&mesh.indices));
        assert_eq!(pieces[0].indices.start, 0);
        assert!(pieces
            .windows(2)
            .all(|pair| pair[0].indices.end == pair[1].indices.start));
        assert_eq!(pieces.last().unwrap().indices.end, indices.len() as u32);
        assert!(pieces.iter().all(|piece| piece.high.x - piece.low.x < 20.0));

        let parts = [0..3, 3..6, 9..12, 30..33, 60..63, 90..93];
        let joined = join(parts.into_iter(), MOST_RANGES);
        assert_eq!(joined, [0..12, 30..33, 60..63, 90..93]);
    }
}
