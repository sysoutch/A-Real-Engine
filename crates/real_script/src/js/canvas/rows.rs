//! Draws shapes row by row. Pages paint their textures while they load, millions of
//! pixels at once, and most of those are plain areas, gradients and pictures in
//! their own size. The program for browsers is built to be small, so these loops
//! are written to need little for each pixel.

use super::*;

/// How the colors of a brush come row by row.
enum Way<'a> {
    Plain(Color),
    /// A gradient whose place changes by the same step from pixel to pixel.
    Line {
        shades: &'a [Color],
        /// Its place in the middle of the pixel at the corner of the canvas.
        first: f32,
        step: Vec2,
    },
    /// A picture in its own size, moved by whole pixels.
    Same {
        rgba: &'a [u8],
        width: i32,
        by: [i32; 2],
    },
    /// A picture that is only stretched: for each column the two pixels it lies
    /// between, and how far.
    Stretched {
        columns: Vec<(usize, usize, f32)>,
    },
    /// A picture that is turned.
    Turned,
    /// Every pixel for itself.
    Any,
}

pub(super) struct Rows<'a> {
    brush: &'a Brush,
    way: Way<'a>,
}

impl Brush {
    /// Its colors for this area.
    pub(super) fn rows(&self, area: Area) -> Rows<'_> {
        let way = self.way(area).unwrap_or(Way::Any);
        Rows { brush: self, way }
    }

    fn way(&self, area: Area) -> Option<Way<'_>> {
        match self {
            Self::Plain(color) => Some(Way::Plain(*color)),
            Self::Line {
                back,
                from,
                way,
                shades,
            } => Some(Way::Line {
                shades,
                first: (back.transform_point2(Vec2::splat(0.5)) - *from).dot(*way),
                step: Vec2::new(back.matrix2.x_axis.dot(*way), back.matrix2.y_axis.dot(*way)),
            }),
            Self::Picture {
                back,
                rgba,
                width,
                part,
                samples: [1, 1],
                smooth,
                repeats,
            } => {
                let (across, down) = (back.matrix2.x_axis, back.matrix2.y_axis);
                if across.y != 0.0 || down.x != 0.0 {
                    return smooth.then_some(Way::Turned);
                }
                let middle = back.translation + if *smooth { 0.0 } else { 0.5 };
                let by = middle.floor().as_ivec2();
                let is_whole = !*smooth || (middle - middle.floor()).max_element() < NEARLY_WHOLE;
                if (across.x, down.y) == (1.0, 1.0) && is_whole {
                    let wanted = area.moved(by.x, by.y);
                    return (wanted.within(*part) == Some(wanted)).then_some(Way::Same {
                        rgba,
                        width: *width,
                        by: by.to_array(),
                    });
                }
                if !*smooth || repeats.contains(&Beyond::Nothing) {
                    return None;
                }
                let columns = (area.left..area.right).map(|x| {
                    let at = across.x * (x as f32 + 0.5) + back.translation.x - 0.5;
                    let near = at.floor();
                    let place = |x| fit(x, part.left, part.right, repeats[0]).unwrap_or(part.left);
                    let (one, next) = (place(near as i32), place(near as i32 + 1));
                    (one as usize * 4, next as usize * 4, at - near)
                });
                Some(Way::Stretched {
                    columns: columns.collect(),
                })
            }
            _ => None,
        }
    }
}

impl Rows<'_> {
    /// The colors from here on to the right.
    pub(super) fn read(&self, left: i32, y: i32, to: &mut [Color]) {
        match &self.way {
            Way::Plain(color) => to.fill(*color),
            Way::Line {
                shades,
                first,
                step,
            } => {
                let start = first + step.y * y as f32;
                if step.x == 0.0 {
                    return to.fill(shade_at(shades, start));
                }
                for (x, to) in (left..).zip(to) {
                    *to = shade_at(shades, start + step.x * x as f32);
                }
            }
            Way::Same { .. } => {
                let from = self.bytes(left, y, to.len()).unwrap_or_default();
                for (to, from) in to.iter_mut().zip(from.as_chunks::<4>().0) {
                    *to = (color_of(from) / 255.0).to_array();
                }
            }
            Way::Stretched { columns } => {
                let Brush::Picture {
                    back,
                    rgba,
                    width,
                    part,
                    repeats,
                    ..
                } = self.brush
                else {
                    return;
                };
                let at = back.matrix2.y_axis.y * (y as f32 + 0.5) + back.translation.y - 0.5;
                let near = at.floor();
                let row = |y| {
                    let y = fit(y, part.top, part.bottom, repeats[1]).unwrap_or(part.top);
                    &rgba[(y * width) as usize * 4..((y + 1) * width) as usize * 4]
                };
                let (above, below) = (row(near as i32), row(near as i32 + 1));
                let down = at - near;
                for (to, (one, next, across)) in to.iter_mut().zip(columns) {
                    let mix = |row: &[u8]| {
                        color_of(&row[*one..*one + 4])
                            .lerp(color_of(&row[*next..*next + 4]), *across)
                    };
                    *to = (mix(above).lerp(mix(below), down) / 255.0).to_array();
                }
            }
            Way::Turned => {
                let Brush::Picture {
                    back,
                    rgba,
                    width,
                    part,
                    ..
                } = self.brush
                else {
                    return;
                };
                let middle = Vec2::new(0.5, y as f32 + 0.5);
                let (start, step) = (back.transform_point2(middle), back.matrix2.x_axis);
                let inside = (part.left..part.right - 1, part.top..part.bottom - 1);
                for (x, to) in (left..).zip(to) {
                    let place = start + step * x as f32;
                    let at = place - 0.5;
                    let corner = at.floor();
                    let (column, row) = (corner.x as i32, corner.y as i32);
                    if !inside.0.contains(&column) || !inside.1.contains(&row) {
                        *to = self.brush.pixel(place);
                        continue;
                    }
                    let share = at - corner;
                    let above = (row * width + column) as usize * 4;
                    let mix = |from: usize| {
                        let two = &rgba[from..from + 8];
                        color_of(&two[..4]).lerp(color_of(&two[4..]), share.x)
                    };
                    let color = mix(above).lerp(mix(above + *width as usize * 4), share.y);
                    *to = (color / 255.0).to_array();
                }
            }
            Way::Any => {
                for (x, to) in (left..).zip(to) {
                    *to = self.brush.at(x, y);
                }
            }
        }
    }

    /// The same pixels as they are in memory, if it is a picture in its own size.
    fn bytes(&self, left: i32, y: i32, count: usize) -> Option<&[u8]> {
        let Way::Same { rgba, width, by } = &self.way else {
            return None;
        };
        let start = ((y + by[1]) * width + left + by[0]) as usize * 4;
        Some(&rgba[start..start + count * 4])
    }
}

fn color_of(pixel: &[u8]) -> Vec4 {
    Vec4::new(
        f32::from(pixel[0]),
        f32::from(pixel[1]),
        f32::from(pixel[2]),
        f32::from(pixel[3]),
    )
}

/// Lays a color over a pixel, as [`Mode::Over`] does.
fn lay(pixel: &mut [u8], color: Vec4, clip: f32) {
    let under = color_of(pixel) / 255.0;
    let mixed = (under * (1.0 - color.w) + color).min(Vec4::ONE);
    let value = (under + (mixed - under) * clip) * 255.0 + 0.5;
    pixel[0] = value.x as u8;
    pixel[1] = value.y as u8;
    pixel[2] = value.z as u8;
    pixel[3] = value.w as u8;
}

impl Target<'_> {
    pub(super) fn shape(&mut self, cover: &Cover, brush: &Brush, alpha: f32) {
        let Some(area) = cover.area.within(self.shown) else {
            return;
        };
        let rows = brush.rows(area);
        let wide = area.width();
        let is_over = self.mode == Mode::Over;
        // What covers all below it replaces it, and so does what takes all away.
        let solid = match brush {
            Brush::Plain(color) if color[3] * alpha >= 1.0 => match self.mode {
                Mode::Over => Some(color.map(|part| (part * 255.0 + 0.5) as u8)),
                Mode::UnderOut => Some([0; 4]),
                _ => None,
            },
            _ => None,
        };
        let mut colors = vec![[0.0; 4]; if solid.is_some() { 0 } else { wide }];
        for y in area.top..area.bottom {
            let shares = cover.row(area.left, y, wide);
            let start = (y as usize * self.width + area.left as usize) * 4;
            let is_full = self.clip.is_none() && alpha >= 1.0 && shares.iter().all(|s| *s == 255);
            if let (true, Some(solid)) = (is_full, solid) {
                for pixel in self.rgba[start..start + wide * 4].as_chunks_mut::<4>().0 {
                    pixel.copy_from_slice(&solid);
                }
                continue;
            }
            if let (true, true, Some(from)) = (is_full, is_over, rows.bytes(area.left, y, wide)) {
                let pixels = self.rgba[start..start + wide * 4].as_chunks_mut::<4>().0;
                for (pixel, from) in pixels.iter_mut().zip(from.as_chunks::<4>().0) {
                    match from[3] {
                        255 => pixel.copy_from_slice(from),
                        0 => {}
                        _ => lay(pixel, color_of(from) / 255.0, 1.0),
                    }
                }
                continue;
            }
            match solid {
                Some(_) => {}
                None => rows.read(area.left, y, &mut colors),
            }
            for (column, share) in shares.iter().enumerate() {
                if *share == 0 {
                    continue;
                }
                let x = area.left + column as i32;
                let clip = self.clip_at(x, y);
                let at = start + column * 4;
                if let (Some(solid), 255, true) = (solid, *share, clip == 1.0) {
                    self.rgba[at..at + 4].copy_from_slice(&solid);
                    continue;
                }
                if clip <= 0.0 {
                    continue;
                }
                let color = match brush {
                    Brush::Plain(color) => *color,
                    _ => colors[column],
                };
                let color = Vec4::from(color) * (f32::from(*share) / 255.0 * alpha);
                if is_over {
                    lay(&mut self.rgba[at..at + 4], color, clip);
                } else {
                    self.mix(x, y, color.to_array(), clip);
                }
            }
        }
    }
}

impl Layer {
    /// A shape on the side, with room around it.
    pub(super) fn of(cover: &Cover, brush: &Brush, alpha: f32, room: i32) -> Self {
        let area = cover.area.grown(room, room);
        let (own, wide) = (cover.area, cover.area.width());
        let mut colors = vec![[0.0; 4]; area.width() * area.height()];
        let rows = brush.rows(own);
        for y in own.top..own.bottom {
            let start = (y - area.top) as usize * area.width() + room as usize;
            let to = &mut colors[start..start + wide];
            rows.read(own.left, y, to);
            for (to, share) in to.iter_mut().zip(cover.row(own.left, y, wide)) {
                let share = f32::from(*share) / 255.0 * alpha;
                *to = (Vec4::from(*to) * share).to_array();
            }
        }
        Self { area, colors }
    }
}
