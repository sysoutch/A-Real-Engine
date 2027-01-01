//! What one picture consists of, and how it is given to the graphics card.

use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Binding {
    /// And which [`Variant`] of it.
    Material(u32, u32),
    Image(Option<u32>),
    /// The pictures of tiles, and which of them is where.
    Tiles(u32, u32),
}

pub(super) struct Draw {
    pub(super) pipeline: Pipeline,
    pub(super) binding: Binding,
    pub(super) mesh: Option<u32>,
    pub(super) instances: Range<u32>,
    /// The parts of a large mesh to draw. Empty means all of it.
    pub(super) ranges: Vec<Range<u32>>,
    /// Shows mirror images, so it is drawn after everything that does not.
    pub(super) late: bool,
}

/// Something that must be drawn back to front.
pub(super) struct Blended {
    /// Comes before the distance: on top of everything, and [`DrawOrder`].
    pub(super) order: (bool, i32),
    pub(super) depth: f32,
    /// See [`DrawTurn`].
    pub(super) turn: u32,
    pub(super) pipeline: Pipeline,
    pub(super) binding: Binding,
    pub(super) mesh: Option<u32>,
    pub(super) instance: Instance,
}

pub(super) struct View {
    /// Shows the world's [`Lines`].
    pub(super) lines: bool,
    pub(super) camera: Camera,
    /// Where the camera is.
    pub(super) place: Vec3,
    pub(super) globals: Globals,
    /// Nothing if none shines into the picture.
    pub(super) lamps: Option<Box<LampsUniform>>,
    pub(super) clear: Option<Vec4>,
    pub(super) sky: bool,
    /// What has to be drawn into the shadow maps, in this order.
    pub(super) shadow_passes: Vec<ShadowPass>,
    /// Draw solid things into the scene depth first.
    pub(super) depth: bool,
    /// Find how open every pixel is, from the scene depth.
    pub(super) occlusion: bool,
    /// Let things melt into each other where they touch.
    pub(super) seams: bool,
    /// Draw in steps: first everything solid without mirror images, then what
    /// reads that picture.
    pub(super) split: bool,
    /// Things that mirror are also drawn in the first step, without their mirror
    /// images, so that they show up in each other.
    pub(super) shiny_twice: bool,
    /// There is water to draw.
    pub(super) water: bool,
    /// Something shows what is behind it, moved.
    pub(super) glass: bool,
    pub(super) under_water: bool,
    /// Drawn at the size of the window, after the last step of the picture.
    pub(super) on_window: bool,
    pub(super) opaque: Vec<Draw>,
    pub(super) blended: Vec<Draw>,
}

/// Draws solid things that throw a shadow into what the camera sees. Not the
/// same as [`View::opaque`]: a tree behind the camera can shade what is in
/// front.
pub(super) struct ShadowPass {
    pub(super) map: usize,
    /// What the map sees.
    pub(super) matrix: Mat4,
    /// Draw the kept picture of still things, not the map that is read.
    pub(super) keep: bool,
    /// Start with the kept picture of still things.
    pub(super) from_kept: bool,
    pub(super) casters: Vec<Draw>,
}

/// A model with everything that decides whether and how a camera draws it.
pub(super) struct Candidate {
    pub(super) order: (i32, u32),
    pub(super) look: Look,
    pub(super) material: u32,
    pub(super) variant: u32,
    pub(super) mesh: u32,
    pub(super) instance: Instance,
    pub(super) late: bool,
    /// How much larger than its mesh it can get, see [`MOVING_ROOM`].
    pub(super) room: f32,
    pub(super) in_view: bool,
    /// The mesh in full, and the ball around it.
    pub(super) full: u32,
    pub(super) center: Vec3,
    pub(super) radius: f32,
    /// How far anything of it is from the middle, without the room to move.
    pub(super) scale: f32,
    pub(super) shades: bool,
    pub(super) solid_shadow: bool,
}

/// What to draw into a shadow map, each with the version of its mesh.
pub(super) type Casting<'a> = Vec<(u32, &'a Caster)>;

/// Something that throws a shadow.
pub(super) struct Caster {
    pub(super) look: Look,
    pub(super) material: u32,
    pub(super) variant: u32,
    pub(super) mesh: u32,
    pub(super) instance: Instance,
    pub(super) room: f32,
    /// In the shadow maps.
    pub(super) place: Vec3,
    pub(super) radius: f32,
    pub(super) scale: f32,
    /// Different for everything that looks different.
    pub(super) number: u64,
    pub(super) still: bool,
}

/// Whether it comes late, its look, its material with the variant of that, its
/// mesh and how many layers of plants show.
pub(super) type BatchKey = (bool, Look, (u32, u32), u32, u8);

/// Copies of a mesh, each with its [`Candidate::room`].
pub(super) type Batch = Vec<(Instance, f32)>;

/// A mesh to draw, and where.
pub(super) struct Model {
    pub(super) renderer: MeshRenderer,
    /// Its lighter version, if it has one.
    pub(super) low_poly: Option<LowPoly>,
    /// Values for the shader files of its materials, and which [`Variant`] they
    /// make of the material and of the lighter one.
    pub(super) values: Option<ShaderValues>,
    pub(super) variants: [u32; 2],
    pub(super) matrix: Mat4,
    pub(super) tint: Vec4,
    /// Casts a shadow.
    pub(super) shades: bool,
    /// See [`FullShadow`].
    pub(super) solid_shadow: bool,
    /// Only its shadow is shown.
    pub(super) unseen: bool,
    /// See [`AllTriangles`].
    pub(super) exact: bool,
    /// See [`AlwaysDrawn`].
    pub(super) always: bool,
    /// A joined mesh leaves it to its parts to hide what is behind them.
    pub(super) joined: bool,
    /// Where its bones start.
    pub(super) bones: Option<u32>,
    pub(super) layers: u32,
    /// See [`DrawOrder`] and [`DrawTurn`].
    pub(super) order: (i32, u32),
    /// The number of the thing it is a part of, and how much that blends.
    pub(super) object: Vec3,
    /// Which pictures it shows, see `SpriteViews`.
    pub(super) picked: Option<Vec4>,
}

/// The parts of a picture, in the order they are drawn.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
pub(super) enum Stage {
    /// The sky and solid things. Those that mirror others have no mirror images
    /// yet, see `shiny_twice` in [`View`].
    Plain,
    /// Solid things that mirror others, with their mirror images.
    Shiny,
    /// Water and everything else that is drawn back to front.
    Blended,
}

impl Renderer {
    /// What a program reads of the material or image that something has.
    pub(super) fn group(&self, draw: &Draw, pipeline: Pipeline) -> Option<&wgpu::BindGroup> {
        match draw.binding {
            Binding::Material(index, variant) => {
                let material = self.materials.get(&index)?;
                match (pipeline.own(), &material.inputs) {
                    (Some(_), Some(own)) => Some(&own.variants.get(variant as usize)?.group),
                    (Some(_), None) => None,
                    (None, _) => Some(&material.group),
                }
            }
            Binding::Image(index) => Some(&self.sprites.get(&index)?.group),
            Binding::Tiles(pictures, cells) => Some(&self.tiles.get(&(pictures, cells))?.group),
        }
    }

    /// Browsers take a moment to look at a shader file. Until then, what it
    /// belongs to is left out: a program that turns out to be wrong would make
    /// the whole picture black.
    pub(super) fn is_ready(&self, pipeline: Pipeline) -> bool {
        match pipeline.own() {
            Some(_) => self.pipelines.is_made(pipeline),
            // Everything else is there, unless this picture goes on without some things.
            None => !self.pipelines.is_leaving_out() || self.pipelines.has(pipeline),
        }
    }

    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass, draw: &Draw, pipeline: Pipeline) {
        let Some(group) = self.group(draw, pipeline) else {
            return;
        };
        if !self.is_ready(pipeline) {
            return;
        }
        pass.set_pipeline(self.pipelines.get(pipeline));
        if let Pipeline::Mesh(Look {
            stencil: Some(stencil),
            ..
        }) = pipeline
        {
            pass.set_stencil_reference(stencil.reference.into());
        }
        pass.set_bind_group(1, group, &[]);
        self.draw_geometry(pass, draw);
    }

    pub(super) fn draw_geometry(&self, pass: &mut wgpu::RenderPass, draw: &Draw) {
        // WebGL2 cannot start at a later instance, so offset the buffer instead.
        let offset = draw.instances.start as u64 * size_of::<Instance>() as u64;
        let count = draw.instances.len() as u32;
        match draw.mesh {
            Some(mesh) => {
                let Some(mesh) = self.meshes.get(&mesh) else {
                    return;
                };
                let points = match (draw.pipeline, &mesh.outline) {
                    (Pipeline::Outline { .. }, Some(points)) => points,
                    (Pipeline::Outline { .. }, None) => return,
                    _ => &mesh.vertices,
                };
                pass.set_vertex_buffer(0, points.slice(..));
                pass.set_vertex_buffer(1, self.instances.slice(offset..));
                if let Some(more) = mesh.skin.as_ref().or(mesh.heat.as_ref()) {
                    pass.set_vertex_buffer(2, more.slice(..));
                }
                if let (Some((extras, _)), 1..) = (&mesh.extras, draw.pipeline.extras()) {
                    let after = 2 + mesh.skin.is_some() as u32;
                    pass.set_vertex_buffer(after, extras.slice(..));
                }
                let wire =
                    matches!(draw.pipeline, Pipeline::Mesh(look) if look.view == ViewMode::Wire);
                let (indices, indexed) = match (wire, &mesh.edges) {
                    (true, Some((edges, edge_count))) => (edges, *edge_count),
                    (true, None) => return,
                    (false, _) => (&mesh.indices, mesh.count),
                };
                indices.set(pass);
                if wire || draw.ranges.is_empty() {
                    pass.draw_indexed(0..indexed, 0, 0..count);
                } else {
                    for range in &draw.ranges {
                        pass.draw_indexed(range.clone(), 0, 0..count);
                    }
                }
            }
            None => {
                pass.set_vertex_buffer(0, self.instances.slice(offset..));
                pass.draw(0..6, 0..count);
            }
        }
    }

    pub(super) fn clear_color(&self, color: Vec4) -> wgpu::Color {
        let encode = |c: f32| {
            if self.format.is_srgb() {
                c as f64
            } else if c <= 0.003_130_8 {
                c as f64 * 12.92
            } else {
                1.055 * (c as f64).powf(1.0 / 2.4) - 0.055
            }
        };
        wgpu::Color {
            r: encode(color.x),
            g: encode(color.y),
            b: encode(color.z),
            a: color.w as f64,
        }
    }
}
