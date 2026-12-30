//! What pages do with whole shapes, on computers. JavaScript is not compiled
//! there, so a loop over many points takes this part some thirty times less
//! time. Browsers are fast enough themselves, see `shapes` in `three/core.js`.
//!
//! All numbers come out as in JavaScript: it calculates with 64 bits, and keeps
//! 32 of them in the list.

use std::collections::HashMap;

use rquickjs::{Array, Ctx, Exception, TypedArray, Value};

type Answer<T> = rquickjs::Result<T>;

/// The memory of a typed list. Two of them may be the same one.
#[derive(Clone, Copy)]
struct Memory {
    start: *mut u8,
    bytes: usize,
}

impl Memory {
    /// Safety: no JavaScript may run as long as this is used.
    unsafe fn of(value: &Value) -> Option<Self> {
        let raw = if let Ok(list) = TypedArray::<f32>::from_value(value.clone()) {
            list.as_raw()
        } else if let Ok(list) = TypedArray::<u32>::from_value(value.clone()) {
            list.as_raw()
        } else if let Ok(list) = TypedArray::<u16>::from_value(value.clone()) {
            list.as_raw()
        } else if let Ok(list) = TypedArray::<u8>::from_value(value.clone()) {
            list.as_raw()
        } else {
            None
        }?;
        Some(Self {
            start: raw.as_ptr().cast(),
            bytes: raw.len(),
        })
    }

    /// Of a list of `Float32Array`, with room for so many points.
    unsafe fn points(value: &Value, count: usize) -> Option<Self> {
        TypedArray::<f32>::from_value(value.clone()).ok()?;
        let memory = unsafe { Self::of(value) }?;
        (count.checked_mul(12)? <= memory.bytes).then_some(memory)
    }

    unsafe fn get(self, at: usize) -> f64 {
        f64::from(unsafe { self.start.cast::<f32>().add(at).read_unaligned() })
    }

    unsafe fn set(self, at: usize, value: f64) {
        unsafe {
            self.start
                .cast::<f32>()
                .add(at)
                .write_unaligned(value as f32)
        };
    }

    unsafe fn point(self, index: usize) -> [f64; 3] {
        [0, 1, 2].map(|part| unsafe { self.get(index * 3 + part) })
    }

    unsafe fn put(self, index: usize, point: [f64; 3]) {
        for (part, value) in point.into_iter().enumerate() {
            unsafe { self.set(index * 3 + part, value) };
        }
    }
}

/// Which corners are where: numbers with 16 or 32 bits, or simply one after the other.
enum Order {
    Short(Memory),
    Long(Memory),
    None,
}

impl Order {
    unsafe fn of(value: &Value, count: usize) -> Option<Self> {
        if value.is_null() || value.is_undefined() {
            return Some(Self::None);
        }
        let memory = unsafe { Memory::of(value) }?;
        let (order, size) = if TypedArray::<u16>::from_value(value.clone()).is_ok() {
            (Self::Short(memory), 2)
        } else {
            TypedArray::<u32>::from_value(value.clone()).ok()?;
            (Self::Long(memory), 4)
        };
        (count.checked_mul(size)? <= memory.bytes).then_some(order)
    }

    unsafe fn at(&self, index: usize) -> usize {
        match self {
            Self::Short(memory) => unsafe {
                memory.start.cast::<u16>().add(index).read_unaligned() as usize
            },
            Self::Long(memory) => unsafe {
                memory.start.cast::<u32>().add(index).read_unaligned() as usize
            },
            Self::None => index,
        }
    }
}

/// `[…].hypot() || 1`, as in JavaScript.
fn length([x, y, z]: [f64; 3]) -> f64 {
    let length = (x * x + y * y + z * z).sqrt();
    match length > 0.0 {
        true => length,
        false => 1.0,
    }
}

/// Changes the lists and gives numbers back. `false` means that JavaScript has to do it.
pub(super) fn shapes<'js>(
    ctx: Ctx<'js>,
    what: String,
    lists: Array<'js>,
    numbers: Vec<f64>,
) -> Answer<Value<'js>> {
    let lists: Vec<Value> = lists.iter::<Value>().collect::<Answer<_>>()?;
    let count = numbers.first().copied().unwrap_or(0.0).max(0.0) as usize;
    let more = numbers.get(1..).unwrap_or_default();
    // Safety: nothing of JavaScript runs in it, and all lengths are looked at there.
    let done = unsafe { run(&what, &lists, count, more) };
    match done {
        Ok(Some(answer)) => {
            let list = Array::new(ctx)?;
            for (index, number) in answer.into_iter().enumerate() {
                list.set(index, number)?;
            }
            Ok(list.into_value())
        }
        Ok(None) => Ok(Value::new_bool(ctx, false)),
        Err(problem) => Err(Exception::throw_message(&ctx, problem)),
    }
}

/// Safety: no JavaScript may run meanwhile.
unsafe fn run(
    what: &str,
    lists: &[Value],
    count: usize,
    more: &[f64],
) -> Result<Option<Vec<f64>>, &'static str> {
    let Some(first) = lists.first() else {
        return Ok(None);
    };
    if what == "ray" {
        return Ok(unsafe { ray(lists, count, more) });
    }
    if what == "pick" {
        return Ok(unsafe { pick(lists, count, more) }.map(|()| Vec::new()));
    }
    if what == "weld" {
        return Ok(unsafe { weld(lists, count, more) });
    }
    if what == "spread" {
        return Ok(unsafe { spread(lists, count, more) }.map(|()| Vec::new()));
    }
    let Some(points) = (unsafe { Memory::points(first, count) }) else {
        return Ok(None);
    };
    unsafe {
        match (what, more) {
            ("move", [a, b, c, d, e, f, g, h, i, x, y, z]) => {
                for index in 0..count {
                    let [u, v, o] = points.point(index);
                    let place = [
                        a * u + d * v + g * o + x,
                        b * u + e * v + h * o + y,
                        c * u + f * v + i * o + z,
                    ];
                    points.put(index, place);
                }
            }
            ("turn", [a, b, c, d, e, f, g, h, i]) => {
                for index in 0..count {
                    let [u, v, o] = points.point(index);
                    let way = [
                        a * u + d * v + g * o,
                        b * u + e * v + h * o,
                        c * u + f * v + i * o,
                    ];
                    let length = length(way);
                    points.put(index, way.map(|part| part / length));
                }
            }
            ("normalize", _) => {
                for index in 0..count {
                    let way = points.point(index);
                    let length = length(way);
                    points.put(index, way.map(|part| part / length));
                }
            }
            ("box", _) => {
                let mut all = [f64::INFINITY; 6];
                all[3..].fill(f64::NEG_INFINITY);
                for index in 0..count {
                    for (part, value) in points.point(index).into_iter().enumerate() {
                        if value < all[part] {
                            all[part] = value;
                        }
                        if value > all[part + 3] {
                            all[part + 3] = value;
                        }
                    }
                }
                return Ok(Some(all.to_vec()));
            }
            ("far", [x, y, z]) => {
                let mut far = 0.0;
                for index in 0..count {
                    let [a, b, c] = points.point(index);
                    let (a, b, c) = (a - x, b - y, c - z);
                    let away = a * a + b * b + c * c;
                    if away > far {
                        far = away;
                    }
                }
                return Ok(Some(vec![far]));
            }
            ("normals", [corners]) => {
                let corners = *corners as usize;
                let (Some(to), Some(order)) = (
                    lists.get(1).and_then(|list| Memory::points(list, count)),
                    lists.get(2).and_then(|list| Order::of(list, corners)),
                ) else {
                    return Ok(None);
                };
                for first in (0..corners.saturating_sub(2)).step_by(3) {
                    let at = [0, 1, 2].map(|corner| order.at(first + corner));
                    if at.iter().any(|at| *at >= count) {
                        return Err("a triangle of this shape has a corner that is not there");
                    }
                    let [p, q, r] = at.map(|at| points.point(at));
                    let [ax, ay, az] = [r[0] - q[0], r[1] - q[1], r[2] - q[2]];
                    let [bx, by, bz] = [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
                    let way = [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx];
                    for at in at {
                        let [x, y, z] = to.point(at);
                        to.put(at, [x + way[0], y + way[1], z + way[2]]);
                    }
                }
            }
            _ => return Ok(None),
        }
    }
    Ok(Some(Vec::new()))
}

/// Finds triangles that a ray meets. `lists` are the points and the order, `more`
/// how many corners there are, from which one to which it looks, whose back does
/// not count (1), whose front does not (-1), or neither (0), where the ray begins
/// and where it goes. Answers with the first corner of each.
///
/// This is `intersectTriangle` of `three/math.js`.
///
/// Safety: no JavaScript may run meanwhile.
unsafe fn ray(lists: &[Value], count: usize, more: &[f64]) -> Option<Vec<f64>> {
    let ([points, order], [corners, start, end, side, ox, oy, oz, dx, dy, dz]) = (lists, more)
    else {
        return None;
    };
    let (points, order) = unsafe {
        (
            Memory::points(points, count)?,
            Order::of(order, *corners as usize)?,
        )
    };
    let mut found = Vec::new();
    for first in (*start as usize..(end.min(*corners) as usize).saturating_sub(2)).step_by(3) {
        let at = [0, 1, 2].map(|corner| unsafe { order.at(first + corner) });
        // JavaScript would calculate with `undefined` there.
        if at.iter().any(|at| *at >= count) {
            return None;
        }
        let [mut a, b, mut c] = at.map(|at| unsafe { points.point(at) });
        if *side < 0.0 {
            std::mem::swap(&mut a, &mut c);
        }
        let [e1x, e1y, e1z] = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let [e2x, e2y, e2z] = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let (px, py, pz) = (
            dy * e2z - dz * e2y,
            dz * e2x - dx * e2z,
            dx * e2y - dy * e2x,
        );
        let all = e1x * px + e1y * py + e1z * pz;
        if (if *side == 0.0 { all.abs() } else { all }) < 1e-12 {
            continue;
        }
        let (sx, sy, sz) = (ox - a[0], oy - a[1], oz - a[2]);
        let u = (sx * px + sy * py + sz * pz) / all;
        if !(0.0..=1.0).contains(&u) {
            continue;
        }
        let (qx, qy, qz) = (
            sy * e1z - sz * e1y,
            sz * e1x - sx * e1z,
            sx * e1y - sy * e1x,
        );
        let v = (dx * qx + dy * qy + dz * qz) / all;
        if v < 0.0 || u + v > 1.0 || (e2x * qx + e2y * qy + e2z * qz) / all < 0.0 {
            continue;
        }
        found.push(first as f64);
    }
    Some(found)
}

/// Puts what belongs to each point into a list with room for more. `lists` are
/// where to and from where, `more` how much the first has for each point, where
/// it goes there, how much of it, how much the second has, and what one is worth.
///
/// Safety: no JavaScript may run meanwhile.
unsafe fn spread(lists: &[Value], count: usize, more: &[f64]) -> Option<()> {
    let ([to, list], [each, at, size, own, unit]) = (lists, more) else {
        return None;
    };
    let [each, at, size, own] = [each, at, size, own].map(|number| *number as usize);
    if count == 0 || size == 0 {
        return Some(());
    }
    TypedArray::<f32>::from_value(to.clone()).ok()?;
    let (to, from) = unsafe { (Memory::of(to)?, Memory::of(list)?) };
    let last =
        |stride: usize, start: usize| (count - 1).checked_mul(stride)?.checked_add(start + size);
    let bytes = if TypedArray::<u8>::from_value(list.clone()).is_ok() {
        1
    } else if TypedArray::<u16>::from_value(list.clone()).is_ok() {
        2
    } else {
        4
    };
    if last(each, at)?.checked_mul(4)? > to.bytes || last(own, 0)?.checked_mul(bytes)? > from.bytes
    {
        return None;
    }
    let is_whole = TypedArray::<f32>::from_value(list.clone()).is_err();
    for index in 0..count {
        for part in 0..size {
            let place = index * own + part;
            let value = unsafe {
                match (bytes, is_whole) {
                    (1, _) => f64::from(from.start.add(place).read()),
                    (2, _) => f64::from(from.start.cast::<u16>().add(place).read_unaligned()),
                    (_, true) => f64::from(from.start.cast::<u32>().add(place).read_unaligned()),
                    _ => from.get(place),
                }
            };
            unsafe { to.set(index * each + at + part, value * unit) };
        }
    }
    Some(())
}

/// Finds corners that are the same but for `tolerance`. `lists` are where the
/// new corners go, where the first of each go, the order, and what belongs to
/// the corners. Says how many are left.
///
/// Safety: no JavaScript may run meanwhile.
unsafe fn weld(lists: &[Value], corners: usize, more: &[f64]) -> Option<Vec<f64>> {
    let ([to, first, order, parts @ ..], [count, tolerance, sizes @ ..]) = (lists, more) else {
        return None;
    };
    let count = *count as usize;
    let order = unsafe { Order::of(order, corners)? };
    let (Order::Long(to), Order::Long(first)) =
        (unsafe { (Order::of(to, corners)?, Order::of(first, count)?) })
    else {
        return None;
    };
    let mut all = Vec::with_capacity(parts.len());
    for (part, size) in parts.iter().zip(sizes) {
        TypedArray::<f32>::from_value(part.clone()).ok()?;
        let (part, size) = (unsafe { Memory::of(part)? }, *size as usize);
        if count.checked_mul(size)?.checked_mul(4)? > part.bytes {
            return None;
        }
        all.push((part, size));
    }
    let width = all.iter().map(|(_, size)| size).sum();
    let mut known: HashMap<Box<[u64]>, u32> = HashMap::with_capacity(count);
    let mut new_of = vec![u32::MAX; count];
    let mut row = Vec::with_capacity(width);
    for corner in 0..corners {
        let from = unsafe { order.at(corner) };
        let new = match *new_of.get(from)? {
            u32::MAX => {
                row.clear();
                for (part, size) in &all {
                    for index in from * size..(from + 1) * size {
                        // As `Math.round`. Zero is added so that -0 is 0.
                        let value = (unsafe { part.get(index) } / tolerance + 0.5).floor() + 0.0;
                        row.push(value.to_bits());
                    }
                }
                let next = known.len() as u32;
                let new = match known.get(row.as_slice()) {
                    Some(new) => *new,
                    None => {
                        known.insert(row.as_slice().into(), next);
                        unsafe {
                            first
                                .start
                                .cast::<u32>()
                                .add(next as usize)
                                .write(from as u32)
                        };
                        next
                    }
                };
                new_of[from] = new;
                new
            }
            new => new,
        };
        unsafe { to.start.cast::<u32>().add(corner).write(new) };
    }
    Some(vec![known.len() as f64])
}

/// Copies what belongs to each corner. `lists` are where to, from where, and the order.
///
/// Safety: no JavaScript may run meanwhile.
unsafe fn pick(lists: &[Value], count: usize, more: &[f64]) -> Option<()> {
    let ([to, from, order], [size, kind]) = (lists, more) else {
        return None;
    };
    let (to, from, order) =
        unsafe { (Memory::of(to)?, Memory::of(from)?, Order::of(order, count)?) };
    let bytes = (*size as usize).checked_mul(*kind as usize)?;
    if count.checked_mul(bytes)? > to.bytes {
        return None;
    }
    for index in 0..count {
        let start = unsafe { order.at(index) } * bytes;
        // JavaScript would find `undefined` there.
        if start + bytes > from.bytes {
            return None;
        }
        unsafe { std::ptr::copy(from.start.add(start), to.start.add(index * bytes), bytes) };
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rquickjs::{Context, Function, Runtime};

    /// Lists of whole numbers are read as what they stand for, and nothing is
    /// written past the end of one.
    #[test]
    fn numbers_are_spread_over_a_wider_list() {
        let context = Context::full(&Runtime::new().unwrap()).unwrap();
        context.with(|ctx| {
            let run = Function::new(ctx.clone(), shapes).unwrap();
            ctx.globals().set("shapes", run).unwrap();
            let said: String = ctx
                .eval(
                    r#"
                    const said = [];
                    for (const [Kind, unit] of [[Uint8Array, 0.5], [Uint16Array, 1], [Uint32Array, 1], [Float32Array, 1]]) {
                      const all = new Float32Array(6);
                      shapes("spread", [all, Kind.of(1, 2, 200, 4)], [2, 3, 1, 2, 2, unit]);
                      said.push(all.join());
                    }
                    const small = new Float32Array(5);
                    said.push(shapes("spread", [small, Uint8Array.of(1, 2, 3, 4)], [2, 3, 1, 2, 2, 1]), small.join());
                    said.push(shapes("spread", [new Float32Array(6), Int16Array.of(1, 2, 3, 4)], [2, 3, 1, 2, 2, 1]));
                    said.join(" ")
                    "#,
                )
                .unwrap();
            let same = "0,1,2,0,200,4";
            assert_eq!(
                said,
                format!("0,0.5,1,0,100,2 {same} {same} {same} false 0,0,0,0,0 false")
            );
        });
    }
}
