//! Models put together from parts with measurements: the way in which an
//! assistant builds what is on a picture. The list of parts is kept beside the
//! model, so that it can be changed later.

mod cut;
mod flat;
mod form;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use real_engine::clean::{clean_up, CleanUp, Part};
use real_engine::model::{Model, ModelNode};
use real_engine::prelude::*;
use real_engine::render::Vertex;
use serde::{Deserialize, Serialize};

use crate::shape::{self, Shape, Skin, SKINS};
use crate::{shown, surface};
use form::Raw;

/// The part that holds everything without a group.
const BODY: &str = "Body";
/// More than these is a mistake, or a model that no game can draw.
const MOST_PARTS: usize = 400;
const MOST_COPIES: usize = 3000;
const MOST_TRIANGLES: usize = 400_000;
/// In meters, to both sides.
const FARTHEST: f32 = 500.0;
/// How much lighter edges are if a part does not say so.
const WORN: f32 = 0.12;
/// So much of the smallest side a part that is made by hand is off, at most.
const UNEVEN: f32 = 0.22;

/// A whole model.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ModelRecipe {
    /// What it is, for whoever changes it later.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub about: String,
    /// The picture that it was built after, a file of the project.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// Colors with a name, so that one change reaches all parts that use it.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub colors: BTreeMap<String, String>,
    /// Another number moves uneven parts another way.
    #[serde(skip_serializing_if = "is_usual")]
    pub seed: u32,
    /// Lids, doors, wheels: what a game moves by itself.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<PartGroup>,
    pub parts: Vec<ModelPart>,
}

/// Parts that move together, as an object of their own.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PartGroup {
    pub name: String,
    /// Around which place it turns, such as the hinge.
    pub at: Vec3,
    /// How it is turned at the start, in degrees.
    #[serde(skip_serializing_if = "is_usual")]
    pub turn: Vec3,
    /// Another group that carries it, such as the arm that a hand is on.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub inside: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PartShape {
    /// `size`, around its middle.
    #[default]
    Box,
    /// A cylinder or cone: `height`, `radius`, `top`, around its middle.
    Round,
    /// `size`, around its middle.
    Ball,
    /// `line` turned around the upright axis, such as a vase.
    Turned,
    /// Along `points` with a `radius`, such as a handle or a pipe.
    Tube,
    /// `outline` with `holes`, `depth` thick, such as a wall with a window.
    Outline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    fn way(self) -> Vec3 {
        match self {
            Self::X => Vec3::X,
            Self::Y => Vec3::Y,
            Self::Z => Vec3::Z,
        }
    }
}

/// The same part again: in a row, or around an axis.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Copies {
    /// How many there are, with the first one.
    pub count: usize,
    /// From one to the next, for a row.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<Vec3>,
    /// The axis that they stand around.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub around: Option<Axis>,
    /// Where that axis is.
    #[serde(skip_serializing_if = "is_usual")]
    pub center: Vec3,
    /// How far around they go, in degrees. 360 if left out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub angle: Option<f32>,
}

/// What is taken out of a part, in the space of that part.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Cut {
    pub shape: PartShape,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<Vec3>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sides: Option<usize>,
    #[serde(skip_serializing_if = "is_usual")]
    pub at: Vec3,
    #[serde(skip_serializing_if = "is_usual")]
    pub turn: Vec3,
}

/// One piece of a model. Which measurements it needs depends on its shape.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ModelPart {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub shape: PartShape,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<Vec3>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<f32>,
    /// The radius at the upper end of a round part or at the end of a tube. For
    /// a box how many times as wide its upper side is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top: Option<f32>,
    /// Distance from the axis and height, from the bottom to the top.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub line: Vec<Vec2>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<Vec3>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub outline: Vec<Vec2>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<Vec<Vec2>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub depth: Option<f32>,
    /// A soft line through the points instead of corners.
    #[serde(skip_serializing_if = "is_usual")]
    pub smooth: bool,
    /// How round its edges are, in meters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub round: Option<f32>,
    /// Up to 6 give flat sides.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sides: Option<usize>,
    #[serde(skip_serializing_if = "is_usual")]
    pub at: Vec3,
    /// In degrees around X, Y and Z, as everywhere in the editor.
    #[serde(skip_serializing_if = "is_usual")]
    pub turn: Vec3,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<Vec3>,
    pub color: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skin: Option<Skin>,
    /// How much lighter its edges are. 0 for new things.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worn: Option<f32>,
    /// From 0 to 1, how much it looks made by hand.
    #[serde(skip_serializing_if = "is_usual")]
    pub uneven: f32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cuts: Vec<Cut>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub copies: Vec<Copies>,
    /// Also on the other side: of the middle of the model along these axes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mirror: Vec<Axis>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub group: String,
    /// Too small to matter in the low-poly version.
    #[serde(skip_serializing_if = "is_usual")]
    pub fine_only: bool,
}

fn is_usual<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// What came out.
#[derive(Debug, Clone, Default)]
pub struct BuiltModel {
    pub model: Model,
    pub triangles: usize,
    pub low: Vec3,
    pub high: Vec3,
}

fn turned(degrees: Vec3) -> Quat {
    let [x, y, z] = degrees.to_array().map(f32::to_radians);
    Quat::from_euler(EulerRot::YXZ, y, x, z)
}

/// `#8a5a2b` as the light that it means.
fn hex(text: &str) -> Option<Vec3> {
    let digits = text.strip_prefix('#')?;
    if !digits.is_ascii() {
        return None;
    }
    let part = |at: usize, long: usize| {
        let value = u32::from_str_radix(digits.get(at * long..(at + 1) * long)?, 16).ok()?;
        Some(value as f32 / if long == 1 { 15.0 } else { 255.0 })
    };
    let long = match digits.len() {
        3 => 1,
        6 => 2,
        _ => return None,
    };
    let color = srgb(part(0, long)?, part(1, long)?, part(2, long)?);
    Some(color.truncate())
}

impl ModelPart {
    /// How it is called in a message.
    fn label(&self, index: usize) -> String {
        match self.name.as_str() {
            "" => format!("part {}", index + 1),
            name => format!("part {} ({name})", index + 1),
        }
    }

    fn form(&self, fine: bool) -> Result<Raw, String> {
        let worn = 1.0 + self.worn.unwrap_or(WORN);
        let mut raw = form::raw(self, fine, worn)?;
        for (index, cut) in self.cuts.iter().enumerate() {
            let own = ModelPart {
                shape: cut.shape,
                size: cut.size,
                height: cut.height,
                radius: cut.radius,
                top: cut.top,
                sides: cut.sides,
                round: Some(0.0),
                ..Default::default()
            };
            let label = |problem| format!("cut {}: {problem}", index + 1);
            if !matches!(
                cut.shape,
                PartShape::Box | PartShape::Round | PartShape::Ball
            ) {
                return Err(label("only box, round and ball can be cut out".to_string()));
            }
            let mut out = form::raw(&own, fine, 1.0).map_err(label)?;
            out.place(Mat4::from_rotation_translation(turned(cut.turn), cut.at));
            raw = cut::take_out(raw, &out);
        }
        Ok(raw)
    }

    /// Where it stands, with all of its copies.
    fn places(&self) -> Result<Vec<Mat4>, String> {
        let scale = self.scale.unwrap_or(Vec3::ONE);
        if scale.abs().min_element() < 1e-4 {
            return Err("`scale` must not be 0".into());
        }
        let own = Mat4::from_scale_rotation_translation(scale, turned(self.turn), self.at);
        let mut places = vec![own];
        for copies in &self.copies {
            if copies.count == 0 || copies.count * places.len() > MOST_COPIES {
                return Err(format!("`copies` need a `count` from 1 to {MOST_COPIES}"));
            }
            let next = |index: usize| match (copies.step, copies.around) {
                (Some(step), None) => Ok(Mat4::from_translation(step * index as f32)),
                (None, Some(axis)) => {
                    let whole = copies.angle.unwrap_or(360.0);
                    // A full circle ends where it began, an arc does not.
                    let gaps = match (whole.abs() - 360.0).abs() < 0.01 {
                        true => copies.count,
                        false => copies.count.max(2) - 1,
                    };
                    let angle = whole.to_radians() * index as f32 / gaps as f32;
                    Ok(Mat4::from_translation(copies.center)
                        * Mat4::from_quat(Quat::from_axis_angle(axis.way(), angle))
                        * Mat4::from_translation(-copies.center))
                }
                _ => Err("`copies` need either `step` or `around`"),
            };
            let moves: Result<Vec<Mat4>, _> = (0..copies.count).map(next).collect();
            let moves = moves?;
            places = moves
                .iter()
                .flat_map(|by| places.iter().map(move |place| *by * *place))
                .collect();
        }
        for axis in &self.mirror {
            let flip = Mat4::from_scale(Vec3::ONE - axis.way() * 2.0);
            let other: Vec<Mat4> = places.iter().map(|place| flip * *place).collect();
            places.extend(other);
        }
        Ok(places)
    }

    fn is_finite(&self) -> bool {
        let far = |at: Vec3| at.is_finite() && at.abs().max_element() <= FARTHEST;
        let flat = |at: &Vec2| far(at.extend(0.0));
        far(self.at)
            && self.turn.is_finite()
            && self.size.is_none_or(far)
            && self.scale.is_none_or(far)
            && self.uneven.is_finite()
            && self.points.iter().all(|at| far(*at))
            && self.line.iter().all(flat)
            && self.outline.iter().all(flat)
            && self.holes.iter().flatten().all(flat)
            && self.copies.iter().all(|copies| {
                copies.step.is_none_or(far)
                    && far(copies.center)
                    && copies.angle.is_none_or(f32::is_finite)
            })
    }
}

impl ModelRecipe {
    fn color(&self, wanted: &str) -> Result<Vec3, String> {
        if wanted.is_empty() {
            return Err("it has no `color`. Write one such as #8a5a2b".into());
        }
        let text = self.colors.get(wanted).map_or(wanted, String::as_str);
        hex(text).ok_or_else(|| {
            let known: Vec<&str> = self.colors.keys().map(String::as_str).collect();
            format!(
                "`{wanted}` is no color. Write it as #8a5a2b, or as one of `colors`: {}",
                match known.is_empty() {
                    true => "there are none".into(),
                    false => known.join(", "),
                }
            )
        })
    }

    /// The groups with the number of the one that carries each, in an order in
    /// which that comes first. The body is the first one.
    fn ordered(&self) -> Result<Vec<(PartGroup, Option<usize>)>, String> {
        let mut ordered = vec![(
            PartGroup {
                name: BODY.into(),
                ..Default::default()
            },
            None,
        )];
        let mut left: Vec<&PartGroup> = self.groups.iter().collect();
        for (index, group) in left.iter().enumerate() {
            let is_double = left[..index].iter().any(|other| other.name == group.name);
            if group.name.trim().is_empty() || group.name == BODY || is_double {
                return Err(format!(
                    "groups need names of their own, other than {BODY}: `{}`",
                    group.name
                ));
            }
        }
        while !left.is_empty() {
            let before = left.len();
            left.retain(|group| {
                let carrier = match group.inside.as_str() {
                    "" => Some(0),
                    name => ordered.iter().position(|(known, _)| known.name == name),
                };
                if let Some(carrier) = carrier {
                    ordered.push(((*group).clone(), Some(carrier)));
                }
                carrier.is_none()
            });
            if left.len() == before {
                let group = left[0];
                return Err(format!(
                    "group `{}` is inside `{}`, which is no group that could carry it",
                    group.name, group.inside
                ));
            }
        }
        Ok(ordered)
    }

    /// Builds the model. `low` gives the simple shapes for the low-poly look,
    /// with the same objects in the same order.
    pub fn build(&self, low: bool) -> Result<BuiltModel, String> {
        let fine = !low;
        if self.parts.is_empty() || self.parts.len() > MOST_PARTS {
            return Err(format!("a model needs from 1 to {MOST_PARTS} parts"));
        }
        let groups = self.ordered()?;
        let mut shapes: Vec<Shape> = groups.iter().map(|_| Shape::new(fine, 0)).collect();
        // Which skins the fine version has, as the other one needs the same objects.
        let mut skins = vec![[false; SKINS]; groups.len()];
        let mut triangles = 0;
        for (index, part) in self.parts.iter().enumerate() {
            let label = |problem: String| format!("{}: {problem}", part.label(index));
            if !part.is_finite() {
                return Err(label(format!(
                    "a number is not between -{FARTHEST} and {FARTHEST}"
                )));
            }
            let color = self.color(&part.color).map_err(label)?;
            let group = match part.group.as_str() {
                "" => 0,
                name => {
                    let found = groups.iter().position(|(group, _)| group.name == name);
                    found.ok_or_else(|| label(format!("there is no group `{name}` in `groups`")))?
                }
            };
            let skin = part.skin.unwrap_or(Skin::Paint);
            skins[group][skin as usize] = true;
            let places = part.places().map_err(label)?;
            if low && part.fine_only {
                continue;
            }
            let raw = part.form(fine).map_err(label)?;
            triangles += raw.triangles.len() * places.len();
            if triangles > MOST_TRIANGLES {
                return Err(label(format!(
                    "the model has more than {MOST_TRIANGLES} triangles here. Use fewer copies or sides"
                )));
            }
            let mut dice = real_engine::dice::Dice::new(self.seed ^ ((index as u32 + 1) * 7919));
            for place in places {
                let mut one = raw.clone();
                let light = one.shake(part.uneven.clamp(0.0, 1.0) * UNEVEN, &mut dice);
                let shift = Vec2::new(dice.roll(), dice.roll());
                one.place(Mat4::from_translation(-groups[group].0.at) * place);
                one.put_into(
                    &mut shapes[group].meshes[skin as usize],
                    color * light,
                    shift,
                );
            }
        }
        let mut built = BuiltModel {
            low: Vec3::INFINITY,
            high: Vec3::NEG_INFINITY,
            ..Default::default()
        };
        let mut materials = [None; SKINS];
        let mut nodes = Vec::new();
        for (((group, carrier), mut shape), skins) in groups.into_iter().zip(shapes).zip(skins) {
            // What is buried inside of other parts goes.
            let parts = shape.meshes.iter_mut().enumerate();
            let parts: Vec<Part> = parts
                .map(|(skin, mesh)| Part::new(std::mem::take(mesh), skin as u32))
                .filter(|part| !part.mesh.indices.is_empty())
                .collect();
            for cleaned in clean_up(&parts, &CleanUp::light()).0 {
                shape.meshes[cleaned.material as usize] = cleaned.mesh;
            }
            let model = &mut built.model;
            let number = model.nodes.len();
            nodes.push((number, group.at));
            let carrier = carrier.map(|index: usize| nodes[index]);
            let transform = Transform {
                translation: group.at - carrier.map_or(Vec3::ZERO, |(_, at)| at),
                rotation: turned(group.turn),
                ..Default::default()
            };
            model.nodes.push(ModelNode {
                name: group.name.clone(),
                parent: carrier.map(|(node, _)| node),
                transform,
                mesh: None,
                material: None,
            });
            let points = shape.meshes.iter().flat_map(|mesh| &mesh.vertices);
            let points = points.map(|vertex| Vec3::from(vertex.position) + group.at);
            let (from, to) = points.fold((built.low, built.high), |(low, high), at| {
                (low.min(at), high.max(at))
            });
            (built.low, built.high) = (from, to);
            let floor = from.is_finite().then_some(from.y - group.at.y);
            for (skin, mesh) in shape.done_even(floor).into_iter().enumerate() {
                if !skins[skin] {
                    continue;
                }
                built.triangles += mesh.indices.len() / 3;
                let skin = shape::ALL[skin];
                let material = *materials[skin as usize].get_or_insert_with(|| {
                    let saved = surface::saved(skin, low, &mut model.images);
                    model.materials.push(saved);
                    model.materials.len() - 1
                });
                let name = format!("{} {skin:?}", group.name);
                model.meshes.push((name.clone(), shown(mesh)));
                model.nodes.push(ModelNode {
                    name,
                    parent: Some(number),
                    transform: Transform::default(),
                    mesh: Some(model.meshes.len() - 1),
                    material: Some(material),
                });
            }
        }
        if !built.low.is_finite() {
            return Err("nothing of the model can be seen".into());
        }
        Ok(built)
    }
}

impl Raw {
    /// Adds it to a mesh in one color.
    fn put_into(&self, mesh: &mut Mesh, color: Vec3, shift: Vec2) {
        let first = mesh.vertices.len() as u32;
        mesh.vertices.extend(self.points.iter().map(|point| {
            let mut vertex = Vertex::new(point.at, point.normal, point.uv + shift);
            vertex.color = shape::bytes(color * point.light);
            vertex
        }));
        let indices = self.triangles.iter().flatten();
        mesh.indices.extend(indices.map(|index| first + index));
    }
}
