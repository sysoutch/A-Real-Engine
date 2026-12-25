//! Cleans up meshes that were put together from parts: what is buried inside
//! goes away, corners that lie on each other become one, and parts of the same
//! material become one mesh, which is one call to the graphics card.
//!
//! Everything here only works on numbers, so it needs no window, and the same
//! parts always give the same meshes. In one line:
//!
//! ```
//! use real_engine::clean::{clean_up, CleanUp, Part};
//! use real_engine::prelude::*;
//!
//! let long = Mesh::cuboid(Vec3::new(3.0, 1.0, 1.0));
//! let tall = Mesh::cuboid(Vec3::new(1.0, 3.0, 1.0));
//! let (meshes, report) = clean_up(&[Part::new(long, 0), Part::new(tall, 0)], &CleanUp::exact());
//! assert_eq!(meshes.len(), 1);
//! assert_eq!(report.open_edges, 0);
//! ```
//!
//! What is buried is judged by what is drawn. A sheet that is inside out is not
//! drawn, but the renderer still counts it for shadows and dark corners, so taking
//! it out can change the light around it a little.

mod cut;
mod fewer;
mod hidden;
mod shape;
mod shorten;
mod split;
#[cfg(test)]
mod tests;
mod tree;
mod weld;

use glam::{DVec3, Mat4};
use serde::{Deserialize, Serialize};

use crate::render::{Material, Mesh, Surface, Transparency};
use shape::Shape;
pub use split::{split, Half};

/// One mesh with its place among the others.
#[derive(Debug, Clone)]
pub struct Part {
    /// Bones are not looked at: leave out what moves with them.
    pub mesh: Mesh,
    pub place: Mat4,
    /// Any number. Parts with the same one are joined.
    pub material: u32,
    /// Its triangles also show from behind.
    pub both_sides: bool,
    /// What is behind it can be seen, so it hides nothing.
    pub see_through: bool,
    /// Something reads where each corner lies on a picture.
    pub pictured: bool,
}

impl Part {
    /// A solid part that already is where it belongs.
    pub fn new(mesh: Mesh, material: u32) -> Self {
        Self {
            mesh,
            place: Mat4::IDENTITY,
            material,
            both_sides: false,
            see_through: false,
            pictured: true,
        }
    }

    pub fn at(mut self, place: Mat4) -> Self {
        self.place = place;
        self
    }

    /// Takes from a material what decides what it hides.
    pub fn covered_with(mut self, material: &Material) -> Self {
        self.both_sides = material.double_sided;
        // Nobody knows what a shader of the project leaves open.
        self.see_through = material.transparency != Transparency::None
            || material.shader.is_some()
            || matches!(material.surface, Surface::Water | Surface::Grass);
        let pictures = [
            material.texture,
            material.normal_texture,
            material.surface_texture,
            material.emissive_texture,
            material.height_texture,
        ];
        self.pictured = material.shader.is_some()
            || !matches!(material.surface, Surface::Lit | Surface::Toon)
            || pictures.iter().any(Option::is_some);
        self
    }
}

/// What to do. [`CleanUp::light`] is for games, [`CleanUp::exact`] for a shape
/// without any inside, to go on working with.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CleanUp {
    /// Corners this close become one, in the unit of the mesh. Zero finds a
    /// distance that fits its size.
    pub weld: f32,
    /// Puts corners that lie on an open edge into that edge, so that no gap
    /// opens there.
    pub edges: bool,
    /// Removes triangles that nobody can see from outside.
    pub inner: bool,
    /// Cuts triangles where parts cross, so that only what shows is left of
    /// them. Without it no triangle is divided, which needs far fewer of them:
    /// those that go on inside of something are only made shorter.
    pub cut: bool,
    /// Leaves out cuts that would only take so little away, as a share of the
    /// length of everything: where thin ropes cross, nobody sees a difference,
    /// but each cut needs more triangles. With this, nothing is cut at all if
    /// that needs many more triangles. Zero makes every cut.
    pub spare: f32,
    /// Turns closed pieces around that show their inside. Not for rooms.
    pub turn: bool,
    /// Joins parts that share a material.
    pub join: bool,
    /// Forgets where a picture would lie on parts that have none, so that more
    /// triangles share their corners.
    pub plain: bool,
    /// So many ways are looked along from every place on a triangle. More find
    /// narrower gaps that something shows through.
    pub rays: u32,
}

impl Default for CleanUp {
    fn default() -> Self {
        Self::light()
    }
}

impl CleanUp {
    /// Few triangles that look the same, with an edge wherever parts meet.
    pub fn light() -> Self {
        Self {
            weld: 0.0,
            edges: true,
            inner: true,
            cut: true,
            spare: 1.5e-3,
            turn: false,
            join: true,
            plain: true,
            rays: 48,
        }
    }

    /// One closed surface around everything.
    pub fn exact() -> Self {
        Self {
            spare: 0.0,
            ..Self::light()
        }
    }
}

/// How much there is to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Amount {
    pub triangles: usize,
    pub vertices: usize,
    /// Meshes, each of which is one call to the graphics card.
    pub draws: usize,
}

/// What was done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Report {
    pub before: Amount,
    pub after: Amount,
    /// Triangles without a size, tiny loose ones, and those that were there twice.
    pub useless: usize,
    /// Triangles that were buried inside.
    pub buried: usize,
    /// Triangles that were cut, because only a part of them shows.
    pub cut: usize,
    /// Cuts were left out, because they would need many more triangles.
    pub left_whole: bool,
    /// Triangles that were made shorter, because they went on inside of something.
    pub shortened: usize,
    /// Corners that were put into an edge.
    pub joints: usize,
    /// Closed pieces that were turned around.
    pub turned: usize,
    /// Edges with only one triangle. A closed shape has none.
    pub open_edges: usize,
}

/// A finished mesh, in the space that the places of the parts are in.
#[derive(Debug, Clone)]
pub struct Cleaned {
    pub material: u32,
    pub mesh: Mesh,
}

/// Cleans up parts that belong together, and gives one mesh for each material,
/// in the order in which these first came. Without `join` it gives one for each
/// part. What has nothing left to show is not among them.
pub fn clean_up(parts: &[Part], options: &CleanUp) -> (Vec<Cleaned>, Report) {
    let cut = work(parts, options);
    let most = cut.1.before.triangles as f32 * MOST_FOR_CUTS + FREE_FOR_CUTS;
    if options.spare <= 0.0 || cut.1.cut == 0 || cut.1.after.triangles as f32 <= most {
        return cut;
    }
    // Small parts all over each other can need many times the triangles.
    let options = CleanUp {
        cut: false,
        edges: false,
        ..*options
    };
    let (meshes, mut report) = work(parts, &options);
    report.left_whole = true;
    (meshes, report)
}

fn work(parts: &[Part], options: &CleanUp) -> (Vec<Cleaned>, Report) {
    let mut report = Report::default();
    for part in parts {
        report.before.triangles += part.mesh.indices.len() / 3;
        report.before.vertices += part.mesh.vertices.len();
        report.before.draws += !part.mesh.indices.is_empty() as usize;
    }
    let mut shape = Shape::new(parts, options.join, options.plain);
    let size = shape.size();
    if size <= 0.0 {
        return (Vec::new(), report);
    }
    let near = match options.weld > 0.0 {
        true => options.weld as f64,
        false => (size * NEAR).min(MOST_NEAR),
    };
    weld::corners(&mut shape, near);
    report.useless += shape.remove_useless(size * FLAT);
    if options.turn {
        report.turned = shape.turn_closed();
    }
    let known = fewer::Known::new(&shape);
    if options.inner || options.cut {
        let kept = hidden::look(&shape, options, size, near);
        report.buried = kept.buried;
        report.cut = kept.cut;
        report.shortened = kept.shortened;
        shape = kept.shape;
        if kept.cut + kept.shortened > 0 {
            weld::corners(&mut shape, near);
            report.useless += shape.remove_useless(size * FLAT);
        }
    }
    if options.edges {
        report.joints = weld::into_edges(&mut shape, near);
        report.useless += shape.remove_useless(size * FLAT);
    }
    if options.cut {
        if options.edges {
            weld::close_slits(&mut shape, near * SLIT);
        }
        if options.inner {
            report.buried += hidden::rooms(&mut shape, options, size, near);
        }
        report.useless += shape.remove_crumbs(near * CRUMB);
        fewer::fewer(&mut shape, &known, near * FAR);
    }
    report.open_edges = shape.open_edges().len();
    let meshes = shape.meshes();
    for cleaned in &meshes {
        report.after.triangles += cleaned.mesh.indices.len() / 3;
        report.after.vertices += cleaned.mesh.vertices.len();
        report.after.draws += 1;
    }
    (meshes, report)
}

/// The same for a single mesh.
pub fn clean_mesh(mesh: Mesh, options: &CleanUp) -> (Mesh, Report) {
    let (mut meshes, report) = clean_up(&[Part::new(mesh, 0)], options);
    let mesh = meshes.pop().map(|cleaned| cleaned.mesh);
    (mesh.unwrap_or_default(), report)
}

/// Where cuts can be left out, there may be so many times the triangles of before.
const MOST_FOR_CUTS: f32 = 1.1;
/// So many triangles more than that cost nothing.
const FREE_FOR_CUTS: f32 = 200.0;
/// Corners closer than this share of the size of everything are the same.
const NEAR: f64 = 1e-4;
/// But no more than this, or small things in a large one would lose their shape.
const MOST_NEAR: f64 = 1e-3;
/// Triangles lower than this share are only a line.
const FLAT: f64 = 1e-8;
/// Loose pieces up to so many times as large as the welded distance are what
/// cutting left behind.
const CRUMB: f64 = 4.0;

/// What is thinner than so many times the welded distance is too thin to say
/// whether it shows, so what is around it decides.
const SLIT: f64 = 4.0;

/// Cutting may move the surface so many times as far as the welded distance, to
/// need fewer corners.
const FAR: f64 = 2.0;

/// The box around some places.
fn bounds(places: impl IntoIterator<Item = DVec3>) -> (DVec3, DVec3) {
    places
        .into_iter()
        .fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(low, high), at| {
            (low.min(at), high.max(at))
        })
}
