//! What three.js does for every object in every picture, on computers: matrices, and where all objects of a scene are.
//! JavaScript is not compiled there, so this takes a fraction of the time. Browsers are fast enough themselves.
//!
//! All numbers come out as in JavaScript. Whatever is not as usual, such as a method that a page replaced, is left to
//! JavaScript: these functions answer with `false` for that, or call it.

use std::ffi::CStr;
use std::ptr::NonNull;

use rquickjs::qjs::{self, JSAtom, JSContext, JSValue};
use rquickjs::{Array, Ctx, Function, Object, TypedArray, Value};

unsafe extern "C" {
    /// These two are in `vendor/rquickjs-sys/quickjs/quickjs.c`, see `CHANGES.md` there.
    fn JS_ReadNumbers(ctx: *mut JSContext, list: JSValue, to: *mut f64, wanted: u32) -> bool;
    fn JS_WriteNumbers(ctx: *mut JSContext, list: JSValue, from: *const f64, wanted: u32) -> bool;
}

type Matrix = [f64; 16];

/// Deeper than this JavaScript goes on, which knows how much room is left.
const MOST_DEEP: u32 = 64;

fn multiplied(a: &Matrix, b: &Matrix) -> Matrix {
    let mut to = [0.0; 16];
    for column in 0..4 {
        let [p, q, r, s] = [0, 1, 2, 3].map(|row| b[column * 4 + row]);
        for row in 0..4 {
            to[column * 4 + row] = a[row] * p + a[row + 4] * q + a[row + 8] * r + a[row + 12] * s;
        }
    }
    to
}

/// From a place, a turn and a size.
fn composed([px, py, pz, x, y, z, w, sx, sy, sz]: &[f64; 10]) -> Matrix {
    let (x2, y2, z2) = (x + x, y + y, z + z);
    let (xx, xy, xz) = (x * x2, x * y2, x * z2);
    let (yy, yz, zz) = (y * y2, y * z2, z * z2);
    let (wx, wy, wz) = (w * x2, w * y2, w * z2);
    [
        (1.0 - yy - zz) * sx,
        (xy + wz) * sx,
        (xz - wy) * sx,
        0.0,
        (xy - wz) * sy,
        (1.0 - xx - zz) * sy,
        (yz + wx) * sy,
        0.0,
        (xz + wy) * sz,
        (yz - wx) * sz,
        (1.0 - xx - yy) * sz,
        0.0,
        *px,
        *py,
        *pz,
        1.0,
    ]
}

fn inverted(e: &Matrix) -> Option<Matrix> {
    let two = |p: usize, q: usize, r: usize, s: usize| e[p] * e[q] - e[r] * e[s];
    let (a, b, c) = (two(0, 5, 1, 4), two(0, 6, 2, 4), two(0, 7, 3, 4));
    let (d, f, g) = (two(1, 6, 2, 5), two(1, 7, 3, 5), two(2, 7, 3, 6));
    let (h, i, j) = (two(8, 13, 9, 12), two(8, 14, 10, 12), two(8, 15, 11, 12));
    let (k, l, m) = (two(9, 14, 10, 13), two(9, 15, 11, 13), two(10, 15, 11, 14));
    let all = a * m - b * l + c * k + d * j - f * i + g * h;
    if all == 0.0 {
        return None;
    }
    let s = 1.0 / all;
    Some([
        (e[5] * m - e[6] * l + e[7] * k) * s,
        (e[2] * l - e[1] * m - e[3] * k) * s,
        (e[13] * g - e[14] * f + e[15] * d) * s,
        (e[10] * f - e[9] * g - e[11] * d) * s,
        (e[6] * j - e[4] * m - e[7] * i) * s,
        (e[0] * m - e[2] * j + e[3] * i) * s,
        (e[14] * c - e[12] * g - e[15] * b) * s,
        (e[8] * g - e[10] * c + e[11] * b) * s,
        (e[4] * l - e[5] * j + e[7] * h) * s,
        (e[1] * j - e[0] * l - e[3] * h) * s,
        (e[12] * f - e[13] * c + e[15] * a) * s,
        (e[9] * c - e[8] * f - e[11] * a) * s,
        (e[5] * i - e[4] * k - e[6] * h) * s,
        (e[0] * k - e[1] * i + e[2] * h) * s,
        (e[13] * b - e[12] * d - e[14] * a) * s,
        (e[8] * d - e[9] * b + e[10] * a) * s,
    ])
}

fn number(value: JSValue) -> Option<f64> {
    // Safety: the tag says what is in it.
    unsafe {
        match qjs::JS_VALUE_GET_NORM_TAG(value) {
            qjs::JS_TAG_INT => Some(f64::from(qjs::JS_VALUE_GET_INT(value))),
            qjs::JS_TAG_FLOAT64 => Some(qjs::JS_VALUE_GET_FLOAT64(value)),
            _ => None,
        }
    }
}

fn yes(is: bool) -> JSValue {
    match is {
        true => qjs::JS_TRUE,
        false => qjs::JS_FALSE,
    }
}

unsafe fn read<const N: usize>(ctx: *mut JSContext, list: JSValue) -> Option<[f64; N]> {
    let mut numbers = [0.0; N];
    unsafe { JS_ReadNumbers(ctx, list, numbers.as_mut_ptr(), N as u32) }.then_some(numbers)
}

unsafe fn write(ctx: *mut JSContext, list: JSValue, numbers: &[f64]) -> bool {
    unsafe { JS_WriteNumbers(ctx, list, numbers.as_ptr(), numbers.len() as u32) }
}

/// QuickJS gives as many values as the function was made for, or more.
unsafe extern "C" fn copy(ctx: *mut JSContext, _: JSValue, _: i32, given: *mut JSValue) -> JSValue {
    let done = unsafe {
        let [to, from] = *given.cast::<[JSValue; 2]>();
        read::<16>(ctx, from).is_some_and(|from| write(ctx, to, &from))
    };
    yes(done)
}

unsafe extern "C" fn multiply(
    ctx: *mut JSContext,
    _: JSValue,
    _: i32,
    given: *mut JSValue,
) -> JSValue {
    let done = unsafe {
        let [to, a, b] = *given.cast::<[JSValue; 3]>();
        match (read(ctx, a), read(ctx, b)) {
            (Some(a), Some(b)) => write(ctx, to, &multiplied(&a, &b)),
            _ => false,
        }
    };
    yes(done)
}

unsafe extern "C" fn invert(
    ctx: *mut JSContext,
    _: JSValue,
    _: i32,
    given: *mut JSValue,
) -> JSValue {
    let done = unsafe {
        let to = *given;
        let inverse = read(ctx, to).and_then(|from| inverted(&from));
        inverse.is_some_and(|inverse| write(ctx, to, &inverse))
    };
    yes(done)
}

/// Compares what is in a list from a place on with the values that an object has under these names, and puts them there.
/// Says whether all of them were the same.
unsafe extern "C" fn noted(
    ctx: *mut JSContext,
    _: JSValue,
    _: i32,
    given: *mut JSValue,
) -> JSValue {
    unsafe {
        let [was, first, object, names] = *given.cast::<[JSValue; 4]>();
        let mut count = 0;
        if qjs::JS_GetLength(ctx, names, &mut count) < 0 {
            return qjs::JS_EXCEPTION;
        }
        let first = number(first).unwrap_or(0.0) as u32;
        let mut same = true;
        for index in 0..count as u32 {
            let name = Held(ctx, qjs::JS_GetPropertyUint32(ctx, names, index));
            let name = Name(ctx, qjs::JS_ValueToAtom(ctx, name.1));
            let now = Held(ctx, qjs::JS_GetProperty(ctx, object, name.1));
            let old = Held(ctx, qjs::JS_GetPropertyUint32(ctx, was, first + index));
            if qjs::JS_IsException(now.1) || qjs::JS_IsException(old.1) {
                return qjs::JS_EXCEPTION;
            }
            if !qjs::JS_IsStrictEqual(ctx, now.1, old.1) {
                same = false;
                let now = qjs::JS_DupValue(ctx, now.1);
                if qjs::JS_SetPropertyUint32(ctx, was, first + index, now) < 0 {
                    return qjs::JS_EXCEPTION;
                }
            }
        }
        yes(same)
    }
}

/// Writes the numbers of uniforms into a list, as `write` of `three/programs.js` does. `places` has three numbers for
/// each name: from which number on, how many numbers a part has, and whether it is a matrix.
/// Says no if a value is something else, and then JavaScript writes them all.
unsafe extern "C" fn fill(ctx: *mut JSContext, _: JSValue, _: i32, given: *mut JSValue) -> JSValue {
    unsafe {
        let [list, uniforms, names, places] = *given.cast::<[JSValue; 4]>();
        let (mut count, mut size) = (0, 0);
        if qjs::JS_GetLength(ctx, names, &mut count) < 0
            || qjs::JS_GetLength(ctx, list, &mut size) < 0
        {
            return qjs::JS_EXCEPTION;
        }
        let mut all = vec![0.0f32; size as usize];
        let value = Name(ctx, qjs::JS_NewAtomLen(ctx, c"value".as_ptr(), 5));
        for index in 0..count as u32 {
            let [first, size, is_matrix] = [0, 1, 2].map(|part| {
                let place = Held(
                    ctx,
                    qjs::JS_GetPropertyUint32(ctx, places, index * 3 + part),
                );
                number(place.1).unwrap_or(0.0) as usize
            });
            let name = Held(ctx, qjs::JS_GetPropertyUint32(ctx, names, index));
            let name = Name(ctx, qjs::JS_ValueToAtom(ctx, name.1));
            let uniform = Held(ctx, qjs::JS_GetProperty(ctx, uniforms, name.1));
            if !qjs::JS_IsObject(uniform.1) {
                continue;
            }
            let one = Held(ctx, qjs::JS_GetProperty(ctx, uniform.1, value.1));
            if qjs::JS_IsException(one.1) {
                return qjs::JS_EXCEPTION;
            }
            if qjs::JS_IsUndefined(one.1) || qjs::JS_IsNull(one.1) {
                continue;
            }
            let single = match qjs::JS_IsBool(one.1) {
                true => Some(f64::from(u8::from(qjs::JS_VALUE_GET_BOOL(one.1)))),
                false => number(one.1),
            };
            let is_matrix = is_matrix == 1;
            let (numbers, found) = match (single, is_matrix) {
                (Some(number), _) => (1, Some([number; 16])),
                (None, true) => (size * size, parts(ctx, one.1, size * size, true)),
                (None, false) => (size, parts(ctx, one.1, size, false)),
            };
            let Some(found) = found else {
                return yes(false);
            };
            for (at, number) in found.into_iter().take(numbers).enumerate() {
                let place = match is_matrix {
                    true => first + at / size * 4 + at % size,
                    false => first + at,
                };
                let Some(to) = all.get_mut(place) else {
                    return yes(false);
                };
                *to = number as f32;
            }
        }
        // Only now, as a getter of the page could have done something to the list.
        let list = Value::from_raw(
            Ctx::from_raw(NonNull::new_unchecked(ctx)),
            qjs::JS_DupValue(ctx, list),
        );
        let list = TypedArray::<f32>::from_value(list);
        let memory = list.as_ref().ok().and_then(TypedArray::as_raw);
        let Some(memory) = memory.filter(|memory| memory.len() == all.len() * 4) else {
            return yes(false);
        };
        std::ptr::copy_nonoverlapping(
            all.as_ptr().cast::<u8>(),
            memory.as_ptr().cast(),
            memory.len(),
        );
        yes(true)
    }
}

/// Whether two lists of `Float32Array` have the same numbers.
unsafe extern "C" fn same(ctx: *mut JSContext, _: JSValue, _: i32, given: *mut JSValue) -> JSValue {
    unsafe {
        let lists = (*given.cast::<[JSValue; 2]>()).map(|list| {
            let list = Value::from_raw(
                Ctx::from_raw(NonNull::new_unchecked(ctx)),
                qjs::JS_DupValue(ctx, list),
            );
            TypedArray::<f32>::from_value(list)
        });
        let [Ok(a), Ok(b)] = &lists else {
            return yes(false);
        };
        let (Some(a), Some(b)) = (a.as_raw(), b.as_raw()) else {
            return yes(false);
        };
        // Lists begin where a number can be, and nothing runs meanwhile.
        let numbers = |list: NonNull<[u8]>| {
            std::slice::from_raw_parts(list.as_ptr().cast::<f32>(), list.len() / 4)
        };
        yes(numbers(a) == numbers(b))
    }
}

/// The numbers of a color, a vector, a list or a matrix.
unsafe fn parts(
    ctx: *mut JSContext,
    one: JSValue,
    count: usize,
    is_matrix: bool,
) -> Option<Matrix> {
    let mut all = [0.0; 16];
    unsafe {
        let get = |name: &CStr| Held(ctx, qjs::JS_GetPropertyStr(ctx, one, name.as_ptr()));
        if is_matrix {
            let elements = get(c"elements");
            let is_read = JS_ReadNumbers(ctx, elements.1, all.as_mut_ptr(), count as u32);
            return is_read.then_some(all);
        }
        if JS_ReadNumbers(ctx, one, all.as_mut_ptr(), count as u32) {
            return Some(all);
        }
        let names = match qjs::JS_ToBool(ctx, get(c"isColor").1) > 0 {
            true => &[c"r", c"g", c"b"][..],
            false => &[c"x", c"y", c"z", c"w"][..],
        };
        for (at, (to, name)) in all.iter_mut().zip(names).take(count).enumerate() {
            let value = get(name);
            match number(value.1) {
                Some(number) => *to = number,
                None if at > 0 && qjs::JS_IsUndefined(value.1) => {}
                None => return None,
            }
        }
    }
    Some(all)
}

/// The name of a property, as QuickJS keeps it.
struct Name(*mut JSContext, JSAtom);

impl Drop for Name {
    fn drop(&mut self) {
        // Safety: it is only made of names that belong to it.
        unsafe { qjs::JS_FreeAtom(self.0, self.1) };
    }
}

/// A value that is given back in the end.
struct Held(*mut JSContext, JSValue);

impl Drop for Held {
    fn drop(&mut self) {
        // Safety: it is only made of values that belong to it.
        unsafe { qjs::JS_FreeValue(self.0, self.1) };
    }
}

/// Something went wrong in JavaScript, and QuickJS keeps what.
struct Thrown;

type Step<T> = Result<T, Thrown>;

macro_rules! names {
    ($($name:ident $text:literal),* $(,)?) => {
        /// The names of what is read from every object, found once.
        #[derive(Clone, Copy)]
        struct Names { $($name: JSAtom),* }

        impl Names {
            unsafe fn new(ctx: *mut JSContext) -> Self {
                Self { $($name: unsafe { qjs::JS_NewAtomLen(ctx, $text.as_ptr().cast(), $text.len() as _) }),* }
            }
        }
    };
}

names! {
    auto "matrixAutoUpdate", world_auto "matrixWorldAutoUpdate", needed "matrixWorldNeedsUpdate",
    update "updateMatrix", follow "updateMatrixWorld", position "position", quaternion "quaternion", scale "scale",
    made "_made", own "_own", moves "_moves", matrix "matrix", world "matrixWorld", elements "elements",
    id "id", parent "parent", children "children", multiply "multiplyMatrices", copy "copy",
    visible "visible", layers "layers", mask "mask",
    is_mesh "isMesh", is_light "isLight", is_sky "isSky", is_line "isLine", is_points "isPoints",
    is_sprite "isSprite", is_lod "isLOD",
    quick "_quick", geometry "geometry", material "material", order "renderOrder", culled "frustumCulled",
    casts "castShadow", receives "receiveShadow", depth "customDepthMaterial", before "onBeforeRender", after "onAfterRender", shades "shades", shadowed "shadowed",
    look "look", shape "shape", entry "entry", mesh "mesh", record "record", triangles "triangles",
    seen "seen", stamp "stamp", gone "gone", late "late", ways "ways", used "used",
    stayed "stayed", base "base",
    x "x", y "y", z "z", turn_x "_x", turn_y "_y", turn_z "_z", turn_w "_w",
}

/// Reads objects by the names above.
struct Look(*mut JSContext, Names);

impl Look {
    unsafe fn get(&self, object: JSValue, name: JSAtom) -> Step<Held> {
        let value = unsafe { qjs::JS_GetProperty(self.0, object, name) };
        match unsafe { qjs::JS_IsException(value) } {
            true => Err(Thrown),
            false => Ok(Held(self.0, value)),
        }
    }

    unsafe fn is(&self, object: JSValue, name: JSAtom) -> Step<bool> {
        let value = unsafe { self.get(object, name) }?;
        Ok(unsafe { qjs::JS_ToBool(self.0, value.1) } > 0)
    }
}

struct Tree {
    look: Look,
    /// The methods that all objects have, unless a page or a kind of object has its own.
    follow: JSValue,
    update: JSValue,
}

/// Safety: `ctx` runs right now, and all values belong to it.
impl Tree {
    unsafe fn get(&self, object: JSValue, name: JSAtom) -> Step<Held> {
        unsafe { self.look.get(object, name) }
    }

    unsafe fn is(&self, object: JSValue, name: JSAtom) -> Step<bool> {
        unsafe { self.look.is(object, name) }
    }

    unsafe fn set(&self, object: JSValue, name: JSAtom, value: JSValue) -> Step<()> {
        match unsafe { qjs::JS_SetProperty(self.look.0, object, name, value) } < 0 {
            true => Err(Thrown),
            false => Ok(()),
        }
    }

    unsafe fn call(&self, object: JSValue, run: JSValue, given: &mut [JSValue]) -> Step<()> {
        let count = given.len() as i32;
        let answer = unsafe { qjs::JS_Call(self.look.0, run, object, count, given.as_mut_ptr()) };
        let answer = Held(self.look.0, answer);
        match unsafe { qjs::JS_IsException(answer.1) } {
            true => Err(Thrown),
            false => Ok(()),
        }
    }

    unsafe fn numbers<const N: usize>(
        &self,
        object: JSValue,
        names: [JSAtom; N],
    ) -> Step<Option<[f64; N]>> {
        let mut all = [0.0; N];
        for (name, to) in names.into_iter().zip(&mut all) {
            let Some(value) = number(unsafe { self.get(object, name) }?.1) else {
                return Ok(None);
            };
            *to = value;
        }
        Ok(Some(all))
    }

    unsafe fn elements(&self, object: JSValue, name: JSAtom) -> Step<Held> {
        unsafe {
            let matrix = self.get(object, name)?;
            self.get(matrix.1, self.look.1.elements)
        }
    }

    /// `updateMatrix` of `Object3D`. Says no if something in it is not as usual.
    unsafe fn update(&self, object: JSValue) -> Step<bool> {
        let n = &self.look.1;
        unsafe {
            let position = self.get(object, n.position)?;
            let Some(position) = self.numbers(position.1, [n.x, n.y, n.z])? else {
                return Ok(false);
            };
            let turn = self.get(object, n.quaternion)?;
            let turn = self.numbers(turn.1, [n.turn_x, n.turn_y, n.turn_z, n.turn_w])?;
            let scale = self.get(object, n.scale)?;
            let scale = self.numbers(scale.1, [n.x, n.y, n.z])?;
            let (Some(turn), Some(scale)) = (turn, scale) else {
                return Ok(false);
            };
            let made = self.get(object, n.made)?;
            let elements = self.elements(object, n.matrix)?;
            let (Some(old), Some(matrix)) = (
                read::<10>(self.look.0, made.1),
                read::<16>(self.look.0, elements.1),
            ) else {
                return Ok(false);
            };
            let mut now = [0.0; 10];
            now[..3].copy_from_slice(&position);
            now[3..7].copy_from_slice(&turn);
            now[7..].copy_from_slice(&scale);
            // Whether somebody else wrote into the matrix since it was made, see `_foreign`.
            let sum = |matrix: &Matrix| matrix[0] + matrix[5] + matrix[12];
            if now == old && number(self.get(object, n.own)?.1) == Some(sum(&matrix)) {
                return Ok(true);
            }
            let matrix = composed(&now);
            write(self.look.0, made.1, &now);
            write(self.look.0, elements.1, &matrix);
            self.set(object, n.own, qjs::JS_NewFloat64(sum(&matrix)))?;
            self.set(object, n.needed, yes(true))?;
        }
        Ok(true)
    }

    /// Puts an object where its parent and its own matrix say.
    unsafe fn place(&self, object: JSValue) -> Step<()> {
        let n = &self.look.1;
        unsafe {
            let parent = self.get(object, n.parent)?;
            let own = self.elements(object, n.matrix)?;
            let to = self.elements(object, n.world)?;
            let mut place = read::<16>(self.look.0, own.1);
            let has_parent = qjs::JS_IsObject(parent.1);
            if has_parent {
                let above = self.elements(parent.1, n.world)?;
                let above = read(self.look.0, above.1);
                place = above
                    .zip(place)
                    .map(|(above, own)| multiplied(&above, &own));
            }
            if place.is_some_and(|place| write(self.look.0, to.1, &place)) {
                return Ok(());
            }
            let world = self.get(object, n.world)?;
            let own = self.get(object, n.matrix)?;
            if has_parent {
                let above = self.get(parent.1, n.world)?;
                let run = self.get(world.1, n.multiply)?;
                self.call(world.1, run.1, &mut [above.1, own.1])
            } else {
                let run = self.get(world.1, n.copy)?;
                self.call(world.1, run.1, &mut [own.1])
            }
        }
    }

    /// `updateMatrixWorld` of `Object3D`, for an object and all below it.
    unsafe fn follow(&self, object: JSValue, mut force: bool, deep: u32) -> Step<()> {
        let n = &self.look.1;
        unsafe {
            if self.is(object, n.auto)? {
                let update = self.get(object, n.update)?;
                let is_usual = qjs::JS_IsStrictEqual(self.look.0, update.1, self.update);
                if !is_usual || !self.update(object)? {
                    self.call(object, update.1, &mut [])?;
                }
            }
            if self.is(object, n.needed)? || force {
                if self.is(object, n.world_auto)? {
                    self.place(object)?;
                    let moves = number(self.get(object, n.moves)?.1).unwrap_or(0.0);
                    self.set(object, n.moves, qjs::JS_NewFloat64(moves + 1.0))?;
                }
                self.set(object, n.needed, yes(false))?;
                force = true;
            }
            let children = self.get(object, n.children)?;
            let mut index = 0;
            loop {
                // Looked at anew each time, as a page can change it meanwhile.
                let mut count = 0;
                if qjs::JS_GetLength(self.look.0, children.1, &mut count) < 0 {
                    return Err(Thrown);
                }
                if index >= count {
                    return Ok(());
                }
                let child = qjs::JS_GetPropertyUint32(self.look.0, children.1, index as u32);
                let child = Held(self.look.0, child);
                let follow = self.get(child.1, n.follow)?;
                let is_usual = qjs::JS_IsStrictEqual(self.look.0, follow.1, self.follow);
                if is_usual && deep < MOST_DEEP {
                    self.follow(child.1, force, deep + 1)?;
                } else {
                    let force = yes(force);
                    self.call(child.1, follow.1, &mut [force])?;
                }
                index += 1;
            }
        }
    }
}

/// How things are drawn in this picture, to find those that stayed as they were.
struct Still<'a> {
    round: f64,
    layer: i32,
    shadows: bool,
    /// `isAsBefore` of `three/render.js`, for the first with a material or a shape in this picture.
    ask: JSValue,
    /// Numbers and places of those that only moved.
    ids: &'a mut Vec<u32>,
    places: &'a mut Vec<f32>,
    calls: u32,
    triangles: f64,
}

/// Safety: `ctx` runs right now, and all values belong to it.
impl Still<'_> {
    /// What `showObject` of `three/render.js` does for something that is as it was in the last picture, and at most
    /// somewhere else. Says no if there is more to do, and has done nothing then.
    unsafe fn show(&mut self, tree: &Look, object: JSValue) -> Step<bool> {
        let (ctx, n) = (tree.0, &tree.1);
        unsafe {
            let quick = tree.get(object, n.quick)?;
            if !qjs::JS_IsObject(quick.1) {
                return Ok(false);
            }
            for name in [
                n.material, n.geometry, n.order, n.culled, n.receives, n.before, n.after,
            ] {
                let (now, was) = (tree.get(object, name)?, tree.get(quick.1, name)?);
                if !qjs::JS_IsStrictEqual(ctx, now.1, was.1) {
                    return Ok(false);
                }
            }
            let shades = tree.get(quick.1, n.shades)?;
            if !qjs::JS_IsBool(shades.1)
                || qjs::JS_VALUE_GET_BOOL(shades.1) != (self.shadows && tree.is(object, n.casts)?)
                || tree.is(quick.1, n.shadowed)? != self.shadows
                || tree.is(object, n.depth)?
            {
                return Ok(false);
            }
            if !self.is_usual(tree, quick.1)? {
                let is_usual = Held(
                    ctx,
                    qjs::JS_Call(ctx, self.ask, qjs::JS_UNDEFINED, 1, [object].as_mut_ptr()),
                );
                if qjs::JS_IsException(is_usual.1) {
                    return Err(Thrown);
                }
                if qjs::JS_ToBool(ctx, is_usual.1) <= 0 {
                    return Ok(false);
                }
            }

            let record = tree.get(quick.1, n.record)?;
            let moves = tree.get(object, n.moves)?;
            let moved = number(tree.get(record.1, n.moves)?.1) != number(moves.1);
            if moved || !tree.is(object, n.world_auto)? {
                let world = tree.get(object, n.world)?;
                let world = tree.get(world.1, n.elements)?;
                let id = number(tree.get(quick.1, n.id)?.1);
                let (Some(world), Some(id)) = (read::<16>(ctx, world.1), id) else {
                    return Ok(false);
                };
                self.ids.push(id as u32);
                self.places.extend(world.map(|number| number as f32));
                self.set(tree, record.1, n.moves, number(moves.1).unwrap_or(0.0))?;
            }
            self.set(tree, record.1, n.seen, self.round)?;
            let mut base = 0;
            if number(tree.get(record.1, n.stayed)?.1) == Some(self.round) {
                base = number(tree.get(record.1, n.base)?.1).unwrap_or(0.0) as i64 as i32;
            } else {
                self.set(tree, record.1, n.stayed, self.round)?;
            }
            self.set(tree, record.1, n.base, f64::from(base | self.layer))?;
            self.calls += 1;
            self.triangles += number(tree.get(quick.1, n.triangles)?.1).unwrap_or(0.0);
        }
        Ok(true)
    }

    /// Whether its material and its shape were looked at in this picture, and are what they were.
    unsafe fn is_usual(&self, tree: &Look, quick: JSValue) -> Step<bool> {
        let (ctx, n) = (tree.0, &tree.1);
        unsafe {
            let (look, shape) = (tree.get(quick, n.look)?, tree.get(quick, n.shape)?);
            for part in [&look, &shape] {
                if number(tree.get(part.1, n.seen)?.1) != Some(self.round) {
                    return Ok(false);
                }
            }
            let (entry, mesh) = (tree.get(quick, n.entry)?, tree.get(quick, n.mesh)?);
            if !qjs::JS_IsStrictEqual(ctx, tree.get(look.1, n.entry)?.1, entry.1)
                || tree.is(entry.1, n.gone)?
                || tree.is(entry.1, n.late)?
                || tree.is(mesh.1, n.gone)?
            {
                return Ok(false);
            }
            for (one, other, name) in [(&entry, quick, n.ways), (&shape, mesh.1, n.stamp)] {
                if number(tree.get(one.1, name)?.1) != number(tree.get(other, name)?.1) {
                    return Ok(false);
                }
            }
            self.set(tree, mesh.1, n.used, self.round)?;
        }
        Ok(true)
    }

    unsafe fn set(&self, tree: &Look, object: JSValue, name: JSAtom, value: f64) -> Step<()> {
        let value = match value == f64::from(value as i32) {
            true => qjs::JS_MKVAL(qjs::JS_TAG_INT, value as i32),
            false => qjs::JS_NewFloat64(value),
        };
        match unsafe { qjs::JS_SetProperty(tree.0, object, name, value) } < 0 {
            true => Err(Thrown),
            false => Ok(()),
        }
    }
}

/// Goes through a scene for a camera, as `walk` of `three/render.js` does, and notes what there is to see or gives light.
/// Those that `still` can show are left out.
/// Says no if something decides only on the way what is below it.
unsafe fn seen(
    tree: &Look,
    object: JSValue,
    mask: i32,
    deep: u32,
    all: &mut Vec<Held>,
    still: &mut Option<Still>,
) -> Step<bool> {
    let (ctx, n) = (tree.0, &tree.1);
    unsafe {
        // Only `false` hides something, as in JavaScript.
        let visible = tree.get(object, n.visible)?;
        if qjs::JS_IsBool(visible.1) && !qjs::JS_VALUE_GET_BOOL(visible.1) {
            return Ok(true);
        }
        if deep == MOST_DEEP * 4 || tree.is(object, n.is_lod)? {
            return Ok(false);
        }
        let layers = tree.get(object, n.layers)?;
        let own = number(tree.get(layers.1, n.mask)?.1).unwrap_or(0.0);
        if own as i64 as i32 & mask != 0 {
            for kind in [
                n.is_mesh,
                n.is_light,
                n.is_sprite,
                n.is_line,
                n.is_points,
                n.is_sky,
            ] {
                if tree.is(object, kind)? {
                    if kind == n.is_mesh {
                        if let Some(still) = still {
                            if still.show(tree, object)? {
                                break;
                            }
                        }
                    }
                    all.push(Held(ctx, qjs::JS_DupValue(ctx, object)));
                    break;
                }
            }
        }
        let children = tree.get(object, n.children)?;
        let mut count = 0;
        if qjs::JS_GetLength(ctx, children.1, &mut count) < 0 {
            return Err(Thrown);
        }
        for index in 0..count as u32 {
            let child = Held(ctx, qjs::JS_GetPropertyUint32(ctx, children.1, index));
            if !seen(tree, child.1, mask, deep + 1, all, still)? {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

/// What `three/math.js` and `three/core.js` find as `$engine.maths`.
pub(super) fn maths<'js>(ctx: &Ctx<'js>) -> rquickjs::Result<Object<'js>> {
    let all = Object::new(ctx.clone())?;
    let raw = ctx.as_raw().as_ptr();
    type Run = unsafe extern "C" fn(*mut JSContext, JSValue, i32, *mut JSValue) -> JSValue;
    let plain: [(&CStr, Run, i32); 6] = [
        (c"copy", copy, 2),
        (c"multiply", multiply, 3),
        (c"invert", invert, 1),
        (c"noted", noted, 4),
        (c"fill", fill, 4),
        (c"same", same, 2),
    ];
    for (name, run, count) in plain {
        // Safety: they take as many values as they say here.
        let function = unsafe {
            let kind = qjs::JSCFunctionEnum_JS_CFUNC_generic;
            let function = qjs::JS_NewCFunction2(raw, Some(run), name.as_ptr(), count, kind, 0);
            Value::from_raw(ctx.clone(), function)
        };
        all.set(name.to_str().expect("plain letters"), function)?;
    }
    // Safety: the context is there. The names stay as long as it is.
    let names = unsafe { Names::new(raw) };
    let follow = move |ctx: Ctx<'js>,
                       object: Object<'js>,
                       force: bool,
                       follow: Function<'js>,
                       update: Function<'js>| {
        let tree = Tree {
            look: Look(ctx.as_raw().as_ptr(), names),
            follow: follow.as_raw(),
            update: update.as_raw(),
        };
        // Safety: all of them belong to this context and are held until the end.
        unsafe { tree.follow(object.as_raw(), force, 0) }
            .map_err(|Thrown| rquickjs::Error::Exception)
    };
    let look = move |ctx: Ctx<'js>,
                     scene: Object<'js>,
                     mask: f64,
                     how: Value<'js>|
          -> rquickjs::Result<Value<'js>> {
        let look = Look(ctx.as_raw().as_ptr(), names);
        let how = how.into_object();
        let (mut found, mut ids, mut places) = (Vec::new(), Vec::new(), Vec::new());
        let ask = how.as_ref().map(|how| how.get::<_, Function>("ask"));
        let ask = ask.transpose()?;
        let mut still = match (&how, &ask) {
            (Some(how), Some(ask)) => Some(Still {
                round: how.get("round")?,
                layer: how.get::<_, f64>("layer")? as i64 as i32,
                shadows: how.get("shadows")?,
                ask: ask.as_raw(),
                ids: &mut ids,
                places: &mut places,
                calls: 0,
                triangles: 0.0,
            }),
            _ => None,
        };
        // Safety: all of them belong to this context, and what is found is held.
        let is_whole = unsafe {
            seen(
                &look,
                scene.as_raw(),
                mask as i64 as i32,
                0,
                &mut found,
                &mut still,
            )
        };
        let is_whole = is_whole.map_err(|Thrown| rquickjs::Error::Exception)?;
        let counted = still.map(|still| (still.calls, still.triangles));
        if let (Some(how), Some((calls, triangles))) = (&how, counted) {
            // Also of a walk that JavaScript begins anew, as their places are noted as sent.
            how.set("ids", TypedArray::new(ctx.clone(), ids)?)?;
            how.set("places", TypedArray::new(ctx.clone(), places)?)?;
            how.set("calls", calls)?;
            how.set("triangles", triangles)?;
        }
        if !is_whole {
            return Ok(Value::new_bool(ctx, false));
        }
        let list = Array::new(ctx)?;
        for (index, object) in found.into_iter().enumerate() {
            // Safety: the list takes a value of its own.
            let object = unsafe {
                let ctx = list.ctx().clone();
                let raw = qjs::JS_DupValue(ctx.as_raw().as_ptr(), object.1);
                Value::from_raw(ctx, raw)
            };
            list.set(index, object)?;
        }
        Ok(list.into_value())
    };
    all.set("seen", Function::new(ctx.clone(), look)?)?;
    all.set("follow", Function::new(ctx.clone(), follow)?)?;
    Ok(all)
}
