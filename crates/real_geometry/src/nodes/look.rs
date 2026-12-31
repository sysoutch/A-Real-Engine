//! Colors, materials and light.

use real_engine::prelude::*;

use super::{node, one, sum, Builtin, With, LOOK};
use crate::color::{bytes, light, written};
use crate::field::{On, OnFaces, OnPlaces};
use crate::value::Value;

#[rustfmt::skip]
pub const ALL: &[Builtin] = &[
    node(("paint", "Paint", LOOK), "(shape: shape, color: each color = \"#ffffff\", where: each yes or no = true, on: \"places\" | \"faces\"): shape",
        "Gives it a color (a vertex color), which the material is multiplied with. On places, colors flow into each other. On faces, each face has one", paint),
    sum(("mix colors", "Between two colors", LOOK), "(a: color = \"#000000\", b: color = \"#ffffff\", part: number = 0.5): text",
        "A at part 0, B at part 1, and what lies between", mix_colors),
    node(("paint by height", "Paint by height", LOOK),
        "(shape: shape, low: color = \"#4a3a2a\", high: color = \"#ffffff\"): shape",
        "One color at the bottom that turns into another one towards the top", paint_by_height),
    node(("material", "Material", LOOK), "(shape: shape, material: each material, where: each yes or no = true): shape",
        "Covers it, or some of its faces, with a material of the project. Without one it has that of its object", material),
    node(("shade", "Soft or hard edges", LOOK), "(shape: shape, angle: each number = 40): shape",
        "Light flows over edges that turn less than this many degrees. 0 gives every face a hard edge, as in low-poly models", shade),
    node(("lay picture", "Lay a picture on it", LOOK), "(shape: shape, size: number = 1): shape",
        "Lays pictures on it from six sides (box projection), so many meters wide each. For shapes whose pictures are stretched", lay_picture),
];

fn paint(with: &With) -> Result<Vec<Value>, String> {
    let mut shape = with.shape("shape").clone();
    let on_faces = with.text("on") == "faces";
    let on: &dyn On = match on_faces {
        true => &OnFaces(&shape),
        false => &OnPlaces(&shape),
    };
    let (color, chosen) = (with.each("color", on)?, with.each("where", on)?);
    let color = |i: usize| light(color.text(i)).map(bytes);
    let mut new: Vec<Option<[u8; 4]>> = Vec::with_capacity(on.count());
    for i in 0..on.count() {
        new.push(chosen.flag(i).then(|| color(i)).transpose()?);
    }
    let numbers: Vec<usize> = shape
        .faces()
        .enumerate()
        .flat_map(|(face, (_, corners))| {
            let number = move |place: u32| if on_faces { face } else { place as usize };
            corners.iter().map(move |corner| number(corner.place))
        })
        .collect();
    for (corner, number) in shape.corners_mut().iter_mut().zip(numbers) {
        corner.color = new[number].unwrap_or(corner.color);
    }
    one(shape)
}

fn mix_colors(with: &With) -> Result<Vec<Value>, String> {
    let (a, b) = (light(with.text("a"))?, light(with.text("b"))?);
    let part = with.size("part").clamp(0.0, 1.0);
    one(Value::Text(written(a.lerp(b, part))))
}

fn paint_by_height(with: &With) -> Result<Vec<Value>, String> {
    let (below, above) = (light(with.text("low"))?, light(with.text("high"))?);
    let mut shape = with.shape("shape").clone();
    let (low, high) = shape.bounds();
    let tall = (high.y - low.y).max(f32::MIN_POSITIVE);
    let places = shape.places().iter();
    let heights: Vec<f32> = places.map(|at| (at.y - low.y) / tall).collect();
    for corner in shape.corners_mut() {
        corner.color = bytes(below.lerp(above, heights[corner.place as usize]));
    }
    one(shape)
}

fn material(with: &With) -> Result<Vec<Value>, String> {
    let mut shape = with.shape("shape").clone();
    let on = OnFaces(&shape);
    let (material, chosen) = (with.each("material", &on)?, with.each("where", &on)?);
    for i in 0..shape.faces.len() {
        if chosen.flag(i) {
            let number = shape.material(material.text(i));
            shape.faces[i].look.material = number;
        }
    }
    one(shape)
}

fn shade(with: &With) -> Result<Vec<Value>, String> {
    let mut shape = with.shape("shape").clone();
    let angle = with.each("angle", &OnFaces(&shape))?;
    for (i, face) in shape.faces.iter_mut().enumerate() {
        face.look.smooth = angle.size(i).clamp(0.0, 180.0);
    }
    one(shape)
}

fn lay_picture(with: &With) -> Result<Vec<Value>, String> {
    let size = with.size("size");
    if size <= 0.0 {
        return Err("the size of the picture has to be greater than 0".into());
    }
    let mut shape = with.shape("shape").clone();
    let uvs: Vec<Vec2> = shape
        .faces()
        .flat_map(|(_, corners)| {
            let normal = shape.normal(corners);
            let corners = corners.iter().map(|corner| shape.at(corner));
            corners
                .map(|at| from_side(at, normal) / size)
                .collect::<Vec<_>>()
        })
        .collect();
    for (corner, uv) in shape.corners_mut().iter_mut().zip(uvs) {
        corner.uv = uv;
    }
    one(shape)
}

/// Where something lies on a picture that is looked at from the side that a
/// face looks to most. Pictures begin at the top.
fn from_side(at: Vec3, normal: Vec3) -> Vec2 {
    let away = normal.abs();
    let side = |value: f32| if value < 0.0 { -1.0 } else { 1.0 };
    if away.y >= away.x && away.y >= away.z {
        Vec2::new(at.x, at.z * side(normal.y))
    } else if away.x >= away.z {
        Vec2::new(-at.z * side(normal.x), -at.y)
    } else {
        Vec2::new(at.x * side(normal.z), -at.y)
    }
}
