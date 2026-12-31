//! Cameras that draw into an image instead of onto the screen: mirrors,
//! screens, portals, small pictures of things.

use bevy_ecs::prelude::*;
use glam::Vec2;
use wgpu::util::DeviceExt;

use super::gpu::{Eye, Renderer};
use super::scene::{Camera, Environment, FrameStats, Line, PlainLight};
use super::Image;
use crate::assets::Handle;
use crate::transform::GlobalTransform;

/// Which layers something is on, one bit for each. Without it, objects are on
/// the first one and cameras see only that one. Lights without it shine for
/// every camera.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layers(pub u32);

impl Layers {
    /// Where everything is that has no [`Layers`].
    pub const FIRST: u32 = 1;
}

impl Default for Layers {
    fn default() -> Self {
        Self(Self::FIRST)
    }
}

/// Which see-through things come first, whatever their distance is: smaller
/// numbers do. Without it, it is 0.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DrawOrder(pub i32);

/// Which of the see-through things that are exactly as far away comes last, and
/// so lies on top: the one with the highest number. Without it, it is 0, and
/// those that look alike are drawn together.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DrawTurn(pub u32);

/// When a [`PictureCamera`] draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Drawing {
    #[default]
    Always,
    /// One time, as soon as everything it shows is loaded. Then it becomes
    /// [`Self::Done`].
    Once,
    /// Not any more. Its image stays.
    Done,
}

/// A camera that draws into an image, which materials and sprites can show like
/// any other. Its [`GlobalTransform`] says where it is, and its [`Layers`] what
/// it sees.
#[derive(Component, Debug, Clone)]
pub struct PictureCamera {
    pub camera: Camera,
    /// What the image itself contains is not shown.
    pub image: Handle<Image>,
    /// In pixels.
    pub size: (u32, u32),
    pub drawing: Drawing,
    /// The sky, the fog and the light from everywhere, if they are not those of
    /// the world.
    pub surroundings: Option<Box<(Environment, Option<PlainLight>)>>,
    /// The world's [`super::Lines`] are only on the screen.
    pub lines: Vec<Line>,
}

/// Puts what is on the screen so far into the image of the [`PictureCamera`] on the same
/// entity, one time, and is gone then. That camera does not draw for it: the picture is
/// copied, which costs next to nothing.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct ScreenCopy {
    /// Without what cameras of this [`Camera::order`] and higher ones draw.
    pub before: i32,
    /// The upper left corner of the part that is copied, as a share of the screen.
    pub corner: Vec2,
    /// How large that part is, as a share of the screen.
    pub size: Vec2,
}

/// After that many pictures, one that is wanted once does without what is still
/// missing.
const PATIENCE: u32 = 600;

/// An image that a camera draws into, on the graphics card.
pub(super) struct Drawn {
    size: (u32, u32),
    /// Changes when it is another texture. Images of the project have smaller
    /// numbers.
    pub version: u64,
    /// What materials read.
    pub view: wgpu::TextureView,
    /// What is drawn. A picture can show itself, as it was before.
    canvas: wgpu::TextureView,
    group: wgpu::BindGroup,
    tries: u32,
    own: super::gpu::OfPicture,
}

/// Puts what was drawn into the image that others read, with its colors the way
/// images have them.
pub(super) struct Copier {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    screen: ScreenCopier,
}

/// Copies parts of the screen, which may be drawn at another size than its copy.
struct ScreenCopier {
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// For a picture with the colors of the window.
    pipeline: wgpu::RenderPipeline,
    /// For one that keeps true light.
    of_light: wgpu::RenderPipeline,
}

const COPY: &str = "
@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var smooth_between: sampler;
@group(0) @binding(2) var<uniform> part: vec4<f32>;
override IS_ENCODED: bool = false;

@vertex
fn corner(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let at = vec2<f32>(f32(index & 1u), f32(index >> 1u)) * 4.0 - 1.0;
    return vec4<f32>(at, 0.0, 1.0);
}

@fragment
fn copy(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return decoded(textureLoad(picture, vec2<i32>(at.xy), 0));
}

struct Spot {
    @builtin(position) at: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn corner_of_part(@builtin(vertex_index) index: u32) -> Spot {
    let share = vec2<f32>(f32(index & 1u), f32(index >> 1u)) * 2.0;
    let at = vec4<f32>(share.x * 2.0 - 1.0, 1.0 - share.y * 2.0, 0.0, 1.0);
    return Spot(at, part.xy + share * part.zw);
}

@fragment
fn copy_part(spot: Spot) -> @location(0) vec4<f32> {
    return decoded(textureSampleLevel(picture, smooth_between, spot.uv, 0.0));
}

fn decoded(color: vec4<f32>) -> vec4<f32> {
    if !IS_ENCODED {
        return color;
    }
    let bright = pow((color.rgb + 0.055) / 1.055, vec3<f32>(2.4));
    return vec4<f32>(select(bright, color.rgb / 12.92, color.rgb <= vec3<f32>(0.04045)), color.a);
}
";

const SHOWN: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

impl Copier {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("picture"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("picture"),
            source: wgpu::ShaderSource::Wgsl(COPY.into()),
        });
        let all = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("picture"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let screen = ScreenCopier::new(device, &module, format);
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("picture"),
            layout: Some(&all),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("corner"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("copy"),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &[("IS_ENCODED", !format.is_srgb() as u32 as f64)],
                    ..Default::default()
                },
                targets: &[Some(SHOWN.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            layout,
            pipeline,
            screen,
        }
    }

    fn copy(&self, encoder: &mut wgpu::CommandEncoder, picture: &Drawn) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("picture"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &picture.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &picture.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

impl ScreenCopier {
    fn new(
        device: &wgpu::Device,
        module: &wgpu::ShaderModule,
        format: wgpu::TextureFormat,
    ) -> Self {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("screen copy"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(
                    1,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                entry(
                    2,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
            ],
        });
        let all = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("screen copy"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let make = |is_encoded: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("screen copy"),
                layout: Some(&all),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("corner_of_part"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some("copy_part"),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: &[("IS_ENCODED", is_encoded as u32 as f64)],
                        ..Default::default()
                    },
                    targets: &[Some(SHOWN.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            pipeline: make(!format.is_srgb()),
            of_light: make(false),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("screen copy"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            layout,
        }
    }
}

type Around = (Environment, Option<PlainLight>);

/// Gives the world other surroundings, and gives back those it had.
fn exchange(world: &mut World, (environment, plain): Around) -> Around {
    let old = std::mem::replace(&mut *world.resource_mut::<Environment>(), environment);
    let old_plain = world.remove_resource::<PlainLight>();
    if let Some(plain) = plain {
        world.insert_resource(plain);
    }
    (old, old_plain)
}

impl Renderer {
    /// Draws the images of all [`PictureCamera`]s that want it.
    pub(super) fn draw_pictures(&mut self, world: &mut World) {
        let mut all = world.query::<(Entity, &PictureCamera)>();
        let cameras: Vec<(Entity, u32, (u32, u32))> = all
            .iter(world)
            .map(|(entity, about)| (entity, about.image.index, about.size))
            .collect();
        if cameras.is_empty() && self.pictures.is_empty() {
            return;
        }
        let gone: Vec<u32> = self.pictures.keys().copied().collect();
        for index in gone {
            if !cameras.iter().any(|(_, image, _)| *image == index) {
                self.pictures.remove(&index);
                self.forget_image(index);
            }
        }
        if self.copier.is_none() {
            self.copier = Some(Copier::new(self.device(), self.format()));
        }
        // All of them are there before the first one is drawn, because they can
        // show each other.
        for &(_, index, size) in &cameras {
            let largest = self.device().limits().max_texture_dimension_2d;
            let size = (size.0.clamp(1, largest), size.1.clamp(1, largest));
            if self.pictures.get(&index).is_none_or(|old| old.size != size) {
                let made = self.make_drawn(size);
                self.pictures.insert(index, made);
            }
        }
        for (entity, index, _) in cameras {
            self.draw_picture(world, entity, index);
        }
    }

    /// Every image that wants a copy of the screen now, and of what.
    pub(super) fn wanted_copies(&self, world: &mut World) -> Vec<(Entity, u32, ScreenCopy)> {
        let mut all = world.query::<(Entity, &PictureCamera, &ScreenCopy)>();
        all.iter(world)
            .map(|(entity, about, copy)| (entity, about.image.index, *copy))
            .filter(|(_, image, _)| self.pictures.contains_key(image))
            .collect()
    }

    /// Copies a part of `picture`, which keeps true light or has the colors of the window.
    pub(super) fn copy_screen(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        (picture, light): (&wgpu::TextureView, bool),
        image: u32,
        copy: &ScreenCopy,
    ) {
        let (Some(into), Some(copier)) = (self.pictures.get(&image), &self.copier) else {
            return;
        };
        let part = [copy.corner.x, copy.corner.y, copy.size.x, copy.size.y];
        let buffer = self
            .device()
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("screen copy"),
                contents: bytemuck::cast_slice(&part),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let screen = &copier.screen;
        let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let group = self.device().create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("screen copy"),
            layout: &screen.layout,
            entries: &[
                entry(0, wgpu::BindingResource::TextureView(picture)),
                entry(1, wgpu::BindingResource::Sampler(&screen.sampler)),
                entry(2, buffer.as_entire_binding()),
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("screen copy"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &into.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(match light {
            true => &screen.of_light,
            false => &screen.pipeline,
        });
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }

    fn make_drawn(&mut self, size: (u32, u32)) -> Drawn {
        let copier = self.copier.as_ref().expect("made before");
        let texture = |format| super::gpu::make_target(self.device(), "picture", size, 1, format);
        let canvas = texture(self.format());
        let view = texture(SHOWN);
        let group = self.device().create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("picture"),
            layout: &copier.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&canvas),
            }],
        });
        self.pictures_made += 1;
        Drawn {
            size,
            version: (1 << 48) + self.pictures_made,
            view,
            canvas,
            group,
            tries: 0,
            own: Default::default(),
        }
    }

    fn draw_picture(&mut self, world: &mut World, entity: Entity, index: u32) {
        let Some(mut about) = world.get_mut::<PictureCamera>(entity) else {
            return;
        };
        if about.drawing == Drawing::Done {
            return;
        }
        let (camera, drawing) = (about.camera, about.drawing);
        // Taken out for as long as they are used, which costs less than copies.
        let surroundings = about.surroundings.take();
        let lines = std::mem::take(&mut about.lines);
        let place = world.get::<GlobalTransform>(entity);
        let transform = place.map(|place| place.0).unwrap_or_default();
        let layers = world.get::<Layers>(entity).copied().unwrap_or_default().0;
        let Some(mut picture) = self.pictures.remove(&index) else {
            return;
        };
        // It is still there for things that show it.
        let shown = Drawn {
            size: picture.size,
            version: picture.version,
            view: picture.view.clone(),
            canvas: picture.canvas.clone(),
            group: picture.group.clone(),
            tries: 0,
            own: Default::default(),
        };
        self.pictures.insert(index, shown);

        let before = surroundings.map(|own| exchange(world, *own));
        self.swap_picture(&mut picture.own);
        self.is_picture = true;
        self.lacks = false;
        let eye = Eye {
            camera,
            transform,
            lines: &lines,
            overlay: &[],
            surroundings: false,
            layers,
        };
        self.render_from(world, &picture.canvas, picture.size, Some(&eye));
        self.is_picture = false;
        self.swap_picture(&mut picture.own);
        let own = before.map(|before| Box::new(exchange(world, before)));

        let mut done = false;
        if !self.is_waiting() {
            let mut encoder = self.device().create_command_encoder(&Default::default());
            if let Some(copier) = &self.copier {
                copier.copy(&mut encoder, &picture);
            }
            self.queue().submit([encoder.finish()]);
            picture.tries += 1;
            done = !self.lacks || picture.tries > PATIENCE;
            if let Some(stats) = world.get_resource::<FrameStats>() {
                self.add_stats(stats);
            }
        }
        if done {
            picture.tries = 0;
        }
        self.pictures.insert(index, picture);
        if let Some(mut about) = world.get_mut::<PictureCamera>(entity) {
            about.surroundings = own;
            about.lines = lines;
            if done && drawing == Drawing::Once {
                about.drawing = Drawing::Done;
            }
        }
    }
}
