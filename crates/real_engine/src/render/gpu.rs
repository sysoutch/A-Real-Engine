//! Turns the scene into GPU work.

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::sync::Arc;

use bevy_ecs::prelude::*;
use bytemuck::{Pod, Zeroable};
use glam::camera::rh::proj::directx::orthographic;
use glam::camera::rh::view::look_at_mat4;
use glam::{Mat4, Quat, Vec3, Vec4};
use wgpu::util::DeviceExt;

use super::overlay::OverlayPass;
use super::*;
use crate::assets::Assets;
use crate::time::Time;
use crate::transform::GlobalTransform;

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;
const SHADOW_SIZE: u32 = 2048;
const MAX_POINTS: usize = 8;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PointUniform {
    position_range: Vec4,
    color: Vec4,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view_proj: Mat4,
    inv_view_proj: Mat4,
    light_view_proj: Mat4,
    camera: Vec4,
    sun_direction: Vec4,
    sun_color: Vec4,
    sky: Vec4,
    horizon: Vec4,
    counts: Vec4,
    points: [PointUniform; MAX_POINTS],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MaterialUniform {
    color: Vec4,
    color2: Vec4,
    emissive: Vec4,
    params: Vec4,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    model: Mat4,
    color: Vec4,
    region: Vec4,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct LineVertex {
    position: [f32; 3],
    color: [f32; 4],
}

/// Looks at the world without needing a camera in it, for tools.
pub struct Eye<'a> {
    pub camera: Camera,
    /// Where the camera is.
    pub transform: Mat4,
    /// Drawn in addition to the world's [`Lines`].
    pub lines: &'a [Line],
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Pipeline {
    Surface(Surface),
    Sprite { additive: bool },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Binding {
    Material(u32),
    Image(Option<u32>),
}

struct Draw {
    pipeline: Pipeline,
    binding: Binding,
    mesh: Option<u32>,
    instances: Range<u32>,
}

/// Something that must be drawn back to front.
struct Blended {
    depth: f32,
    pipeline: Pipeline,
    binding: Binding,
    mesh: Option<u32>,
    instance: Instance,
}

struct View {
    globals: Globals,
    clear: Option<Vec4>,
    sky: bool,
    shadows: bool,
    opaque: Vec<Draw>,
    blended: Vec<Draw>,
}

struct GpuMesh {
    version: u64,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

struct GpuImage {
    version: u64,
    view: wgpu::TextureView,
    nearest: bool,
}

struct GpuMaterial {
    versions: (u64, u64),
    group: wgpu::BindGroup,
}

struct ViewSlot {
    buffer: wgpu::Buffer,
    main: wgpu::BindGroup,
    shadow: wgpu::BindGroup,
}

struct Targets {
    size: (u32, u32),
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
}

pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    globals_layout: wgpu::BindGroupLayout,
    shadow_layout: wgpu::BindGroupLayout,
    material_layout: wgpu::BindGroupLayout,
    pipelines: HashMap<Pipeline, wgpu::RenderPipeline>,
    sky_pipeline: wgpu::RenderPipeline,
    shadow_pipeline: wgpu::RenderPipeline,
    line_pipeline: wgpu::RenderPipeline,
    overlay: OverlayPass,
    shadow_view: wgpu::TextureView,
    shadow_sampler: wgpu::Sampler,
    smooth: wgpu::Sampler,
    nearest: wgpu::Sampler,
    white: wgpu::TextureView,
    meshes: HashMap<u32, GpuMesh>,
    images: HashMap<u32, GpuImage>,
    materials: HashMap<u32, GpuMaterial>,
    sprites: HashMap<Option<u32>, GpuMaterial>,
    views: Vec<ViewSlot>,
    instances: wgpu::Buffer,
    lines: wgpu::Buffer,
    /// One per picture size in use, most recent last.
    targets: Vec<Targets>,
}

/// Enough for the editor's views, without keeping every size of a window that
/// is being resized.
const MAX_TARGETS: usize = 3;

fn is_blended(surface: Surface) -> bool {
    surface == Surface::Water
}

fn casts_shadow(surface: Surface) -> bool {
    matches!(surface, Surface::Lit | Surface::SnowIce)
}

async fn open_device(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<(wgpu::Adapter, wgpu::Device, wgpu::Queue), String> {
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            ..Default::default()
        })
        .await
        .map_err(|error| error.to_string())?;
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("engine"),
            // Asking only for WebGL2 limits means that anything working on
            // desktop also works on the web and on phones.
            required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                .using_resolution(adapter.limits()),
            ..Default::default()
        })
        .await
        .map_err(|error| error.to_string())?;
    log::info!("graphics: {:?}", adapter.get_info());
    Ok((adapter, device, queue))
}

impl Renderer {
    /// A renderer without a window, for tools and tests. See
    /// [`WindowSurface::open`] for `srgb`.
    pub async fn headless(srgb: bool) -> Result<Self, String> {
        let instance = wgpu::util::new_instance_with_webgpu_detection(
            wgpu::InstanceDescriptor::new_without_display_handle(),
        )
        .await;
        let (_, device, queue) = open_device(&instance, None).await?;
        let format = if srgb {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };
        Ok(Self::new(device, queue, format))
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// What targets passed to [`Self::render`] must be made of.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    fn new(device: wgpu::Device, queue: wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));

        let uniform = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let texture = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let sampler = |binding, kind| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(kind),
            count: None,
        };
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let globals_layout = layout(
            "globals",
            &[
                uniform(0),
                texture(1, wgpu::TextureSampleType::Depth),
                sampler(2, wgpu::SamplerBindingType::Comparison),
            ],
        );
        let shadow_layout = layout("shadow globals", &[uniform(0)]);
        let material_layout = layout(
            "material",
            &[
                uniform(0),
                texture(1, wgpu::TextureSampleType::Float { filterable: true }),
                sampler(2, wgpu::SamplerBindingType::Filtering),
            ],
        );

        let pipeline_layout = |groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let main_layout = pipeline_layout(&[Some(&globals_layout), Some(&material_layout)]);
        let sky_layout = pipeline_layout(&[Some(&globals_layout)]);
        let depth_layout = pipeline_layout(&[Some(&shadow_layout)]);

        let vertex_attributes =
            wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2];
        let instance_attributes = wgpu::vertex_attr_array![
            3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4,
            7 => Float32x4, 8 => Float32x4
        ];
        let vertex_buffer = wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &vertex_attributes,
        };
        let instance_buffer = wgpu::VertexBufferLayout {
            array_stride: size_of::<Instance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &instance_attributes,
        };
        let mesh_buffers = [Some(vertex_buffer), Some(instance_buffer.clone())];
        let sprite_buffers = [Some(instance_buffer)];

        struct Spec<'a> {
            label: &'a str,
            layout: &'a wgpu::PipelineLayout,
            vertex: &'a str,
            fragment: Option<&'a str>,
            buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
            blend: Option<wgpu::BlendState>,
            cull: bool,
            depth_write: bool,
            depth_compare: wgpu::CompareFunction,
            topology: wgpu::PrimitiveTopology,
        }
        let triangles = wgpu::PrimitiveTopology::TriangleList;
        let build = |spec: Spec| {
            let shadow = spec.fragment.is_none();
            let targets = [Some(wgpu::ColorTargetState {
                format,
                blend: spec.blend,
                write_mask: wgpu::ColorWrites::ALL,
            })];
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(spec.label),
                layout: Some(spec.layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(spec.vertex),
                    compilation_options: Default::default(),
                    buffers: spec.buffers,
                },
                primitive: wgpu::PrimitiveState {
                    topology: spec.topology,
                    cull_mode: spec.cull.then_some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(spec.depth_write),
                    depth_compare: Some(spec.depth_compare),
                    stencil: Default::default(),
                    bias: if shadow {
                        wgpu::DepthBiasState {
                            constant: 2,
                            slope_scale: 2.0,
                            clamp: 0.0,
                        }
                    } else {
                        Default::default()
                    },
                }),
                multisample: wgpu::MultisampleState {
                    count: if shadow { 1 } else { SAMPLES },
                    ..Default::default()
                },
                fragment: spec.fragment.map(|entry| wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &targets,
                }),
                multiview_mask: None,
                cache: None,
            })
        };

        let surface = |label, vertex, fragment, cull, blend| {
            build(Spec {
                label,
                layout: &main_layout,
                vertex,
                fragment: Some(fragment),
                buffers: &mesh_buffers,
                blend,
                cull,
                depth_write: blend.is_none(),
                depth_compare: wgpu::CompareFunction::Less,
                topology: triangles,
            })
        };
        let sprite = |label, blend| {
            build(Spec {
                label,
                layout: &main_layout,
                vertex: "vs_sprite",
                fragment: Some("fs_sprite"),
                buffers: &sprite_buffers,
                blend: Some(blend),
                cull: false,
                depth_write: false,
                depth_compare: wgpu::CompareFunction::LessEqual,
                topology: triangles,
            })
        };
        let alpha = wgpu::BlendState::ALPHA_BLENDING;
        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };
        let pipelines = HashMap::from([
            (
                Pipeline::Surface(Surface::Lit),
                surface("lit", "vs_mesh", "fs_lit", true, None),
            ),
            (
                Pipeline::Surface(Surface::Water),
                surface("water", "vs_water", "fs_water", false, Some(alpha)),
            ),
            (
                Pipeline::Surface(Surface::SnowIce),
                surface("snow and ice", "vs_mesh", "fs_snow_ice", true, None),
            ),
            (
                Pipeline::Surface(Surface::Grass),
                surface("grass", "vs_grass", "fs_grass", false, None),
            ),
            (
                Pipeline::Sprite { additive: false },
                sprite("sprite", alpha),
            ),
            (
                Pipeline::Sprite { additive: true },
                sprite("additive sprite", additive),
            ),
        ]);
        let sky_pipeline = build(Spec {
            label: "sky",
            layout: &sky_layout,
            vertex: "vs_sky",
            fragment: Some("fs_sky"),
            buffers: &[],
            blend: None,
            cull: false,
            depth_write: false,
            depth_compare: wgpu::CompareFunction::Always,
            topology: triangles,
        });
        let line_attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4];
        let line_pipeline = build(Spec {
            label: "lines",
            layout: &sky_layout,
            vertex: "vs_line",
            fragment: Some("fs_line"),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<LineVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &line_attributes,
            })],
            blend: Some(alpha),
            cull: false,
            depth_write: false,
            depth_compare: wgpu::CompareFunction::LessEqual,
            topology: wgpu::PrimitiveTopology::LineList,
        });
        let shadow_pipeline = build(Spec {
            label: "shadow",
            layout: &depth_layout,
            vertex: "vs_shadow",
            fragment: None,
            buffers: &mesh_buffers,
            blend: None,
            cull: false,
            depth_write: true,
            depth_compare: wgpu::CompareFunction::Less,
            topology: triangles,
        });

        let shadow_view = make_target(&device, "shadow map", (SHADOW_SIZE, SHADOW_SIZE), 1, DEPTH);
        let make_sampler = |filter, compare| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: if compare {
                    wgpu::AddressMode::ClampToEdge
                } else {
                    wgpu::AddressMode::Repeat
                },
                address_mode_v: if compare {
                    wgpu::AddressMode::ClampToEdge
                } else {
                    wgpu::AddressMode::Repeat
                },
                mag_filter: filter,
                min_filter: filter,
                compare: compare.then_some(wgpu::CompareFunction::LessEqual),
                ..Default::default()
            })
        };
        let shadow_sampler = make_sampler(wgpu::FilterMode::Linear, true);
        let smooth = make_sampler(wgpu::FilterMode::Linear, false);
        let nearest = make_sampler(wgpu::FilterMode::Nearest, false);
        let white = upload_image(
            &device,
            &queue,
            &Image {
                width: 1,
                height: 1,
                rgba: vec![255; 4],
                nearest: false,
            },
        );
        let instances = make_vertex_buffer::<Instance>(&device, 1024);
        let overlay = OverlayPass::new(&device, format, &shadow_layout, &material_layout);
        let lines = make_vertex_buffer::<LineVertex>(&device, 256);

        Self {
            device,
            queue,
            format,
            globals_layout,
            shadow_layout,
            material_layout,
            pipelines,
            sky_pipeline,
            shadow_pipeline,
            line_pipeline,
            overlay,
            shadow_view,
            shadow_sampler,
            smooth,
            nearest,
            white,
            meshes: HashMap::new(),
            images: HashMap::new(),
            materials: HashMap::new(),
            sprites: HashMap::new(),
            views: Vec::new(),
            instances,
            lines,
            targets: Vec::new(),
        }
    }

    /// Draws what every camera in the world sees into `target`, and the
    /// [`Overlay`] on top.
    pub fn render(&mut self, world: &mut World, target: &wgpu::TextureView, size: (u32, u32)) {
        self.render_from(world, target, size, None);
    }

    /// Draws what `eye` sees into `target`, ignoring the world's cameras.
    pub fn render_eye(
        &mut self,
        world: &mut World,
        target: &wgpu::TextureView,
        size: (u32, u32),
        eye: &Eye,
    ) {
        self.render_from(world, target, size, Some(eye));
    }

    fn render_from(
        &mut self,
        world: &mut World,
        target: &wgpu::TextureView,
        size: (u32, u32),
        eye: Option<&Eye>,
    ) {
        let mut instances = Vec::new();
        let views = self.collect(world, size, eye, &mut instances);
        let lines: Vec<LineVertex> = world
            .resource::<Lines>()
            .0
            .iter()
            .chain(eye.map_or(&[][..], |eye| eye.lines))
            .flat_map(|line| [(line.from, line.color), (line.to, line.color)])
            .map(|(position, color)| LineVertex {
                position: position.into(),
                color: color.into(),
            })
            .collect();
        let bytes: &[u8] = bytemuck::cast_slice(&lines);
        if bytes.len() as u64 > self.lines.size() {
            let count = lines.len().next_power_of_two();
            self.lines = make_vertex_buffer::<LineVertex>(&self.device, count);
        }
        self.queue.write_buffer(&self.lines, 0, bytes);

        let overlay = match eye {
            Some(_) => &[][..],
            None => &world.resource::<Overlay>().0,
        };
        if !overlay.is_empty() {
            for quads in overlay.chunk_by(|a, b| a.image == b.image) {
                self.prepare_sprite(world, quads[0].image.map(|image| image.index));
            }
            let encode = !self.format.is_srgb();
            self.overlay
                .prepare(&self.device, &self.queue, size, encode, overlay);
        }

        let bytes: &[u8] = bytemuck::cast_slice(&instances);
        if bytes.len() as u64 > self.instances.size() {
            let count = instances.len().next_power_of_two();
            self.instances = make_vertex_buffer::<Instance>(&self.device, count);
        }
        self.queue.write_buffer(&self.instances, 0, bytes);
        while self.views.len() < views.len() {
            let slot = self.make_view_slot();
            self.views.push(slot);
        }
        for (view, slot) in views.iter().zip(&self.views) {
            self.queue
                .write_buffer(&slot.buffer, 0, bytemuck::bytes_of(&view.globals));
        }
        let targets = match self.targets.iter().position(|t| t.size == size) {
            Some(index) => self.targets.remove(index),
            None => Targets {
                size,
                color: make_target(&self.device, "color", size, SAMPLES, self.format),
                depth: make_target(&self.device, "depth", size, SAMPLES, DEPTH),
            },
        };
        if self.targets.len() == MAX_TARGETS {
            self.targets.remove(0);
        }
        self.targets.push(targets);
        let targets = &self.targets[self.targets.len() - 1];

        let mut encoder = self.device.create_command_encoder(&Default::default());
        for (index, (view, slot)) in views.iter().zip(&self.views).enumerate() {
            if view.shadows {
                self.draw_shadows(&mut encoder, view, slot);
            }
            let load = match view.clear {
                Some(color) => wgpu::LoadOp::Clear(self.clear_color(color)),
                None if index == 0 => wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                None => wgpu::LoadOp::Load,
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.color,
                    depth_slice: None,
                    resolve_target: Some(target),
                    ops: wgpu::Operations {
                        load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &targets.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &slot.main, &[]);
            if view.sky {
                pass.set_pipeline(&self.sky_pipeline);
                pass.draw(0..3, 0..1);
            }
            for draw in view.opaque.iter().chain(&view.blended) {
                self.draw(&mut pass, draw);
            }
            if !lines.is_empty() {
                pass.set_pipeline(&self.line_pipeline);
                pass.set_vertex_buffer(0, self.lines.slice(..));
                pass.draw(0..lines.len() as u32, 0..1);
            }
        }
        if views.is_empty() {
            // Without a camera, still show a defined picture.
            encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("clear"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
        }
        if !overlay.is_empty() {
            self.overlay.draw(&mut encoder, target, overlay, |image| {
                let group = self.sprites.get(&image.map(|image| image.index));
                group.map(|material| &material.group)
            });
        }
        self.queue.submit([encoder.finish()]);
    }

    fn draw_shadows(&self, encoder: &mut wgpu::CommandEncoder, view: &View, slot: &ViewSlot) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shadow"),
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.shadow_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.shadow_pipeline);
        pass.set_bind_group(0, &slot.shadow, &[]);
        for draw in &view.opaque {
            if matches!(draw.pipeline, Pipeline::Surface(surface) if casts_shadow(surface)) {
                self.draw_geometry(&mut pass, draw);
            }
        }
    }

    fn draw(&self, pass: &mut wgpu::RenderPass, draw: &Draw) {
        let group = match draw.binding {
            Binding::Material(index) => self.materials.get(&index),
            Binding::Image(index) => self.sprites.get(&index),
        };
        let Some(group) = group else {
            return;
        };
        pass.set_pipeline(&self.pipelines[&draw.pipeline]);
        pass.set_bind_group(1, &group.group, &[]);
        self.draw_geometry(pass, draw);
    }

    fn draw_geometry(&self, pass: &mut wgpu::RenderPass, draw: &Draw) {
        // WebGL2 cannot start at a later instance, so offset the buffer instead.
        let offset = draw.instances.start as u64 * size_of::<Instance>() as u64;
        let count = draw.instances.len() as u32;
        match draw.mesh {
            Some(mesh) => {
                let Some(mesh) = self.meshes.get(&mesh) else {
                    return;
                };
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_vertex_buffer(1, self.instances.slice(offset..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.count, 0, 0..count);
            }
            None => {
                pass.set_vertex_buffer(0, self.instances.slice(offset..));
                pass.draw(0..6, 0..count);
            }
        }
    }

    fn clear_color(&self, color: Vec4) -> wgpu::Color {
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

    /// Reads the scene, uploads new assets, and builds a draw list per camera.
    fn collect(
        &mut self,
        world: &mut World,
        size: (u32, u32),
        eye: Option<&Eye>,
        instances: &mut Vec<Instance>,
    ) -> Vec<View> {
        let mut cameras: Vec<(Camera, Mat4)> = match eye {
            Some(eye) => vec![(eye.camera, eye.transform)],
            None => world
                .query::<(&Camera, &GlobalTransform)>()
                .iter(world)
                .map(|(camera, transform)| (*camera, transform.0))
                .collect(),
        };
        cameras.sort_by_key(|(camera, _)| camera.order);
        let sun = world
            .query::<(&DirectionalLight, &GlobalTransform)>()
            .iter(world)
            .next()
            .map(|(light, transform)| (*light, transform.0));
        let points: Vec<(PointLight, Vec3)> = world
            .query::<(&PointLight, &GlobalTransform)>()
            .iter(world)
            .map(|(light, transform)| (*light, transform.translation()))
            .collect();
        let models: Vec<(MeshRenderer, Mat4)> = world
            .query::<(&MeshRenderer, &GlobalTransform)>()
            .iter(world)
            .map(|(renderer, transform)| (*renderer, transform.0))
            .collect();
        let sprites: Vec<(Sprite, Mat4)> = world
            .query::<(&Sprite, &GlobalTransform)>()
            .iter(world)
            .map(|(sprite, transform)| (*sprite, transform.0))
            .collect();

        let world = &*world;
        let materials = world.resource::<Assets<Material>>();
        let billboards = &world.resource::<Billboards>().0;
        for (renderer, _) in &models {
            self.prepare_mesh(world, renderer.mesh.index);
            self.prepare_material(world, renderer.material.index);
        }
        for (sprite, _) in &sprites {
            self.prepare_sprite(world, sprite.image.map(|image| image.index));
        }
        for billboard in billboards {
            self.prepare_sprite(world, billboard.image.map(|image| image.index));
        }

        cameras
            .iter()
            .map(|(camera, transform)| {
                let shadows = camera.sky && sun.is_some_and(|(light, _)| light.shadows);
                let globals =
                    self.globals(world, size, (camera, *transform), sun, &points, shadows);
                let position = transform.w_axis.truncate();
                let forward = -transform.z_axis.truncate().normalize_or(Vec3::Z);

                let mut batches: BTreeMap<(Surface, u32, u32), Vec<Instance>> = BTreeMap::new();
                let mut blended = Vec::new();
                for (renderer, model) in &models {
                    let Some(material) = materials.get(renderer.material) else {
                        continue;
                    };
                    let instance = Instance {
                        model: *model,
                        color: Vec4::ONE,
                        region: Vec4::ZERO,
                    };
                    let (material_index, mesh) = (renderer.material.index, renderer.mesh.index);
                    if is_blended(material.surface) {
                        blended.push(Blended {
                            depth: (model.w_axis.truncate() - position).dot(forward),
                            pipeline: Pipeline::Surface(material.surface),
                            binding: Binding::Material(material_index),
                            mesh: Some(mesh),
                            instance,
                        });
                    } else {
                        batches
                            .entry((material.surface, material_index, mesh))
                            .or_default()
                            .push(instance);
                    }
                }
                let opaque = batches
                    .into_iter()
                    .map(|((surface, material, mesh), batch)| {
                        let start = instances.len() as u32;
                        instances.extend(batch);
                        Draw {
                            pipeline: Pipeline::Surface(surface),
                            binding: Binding::Material(material),
                            mesh: Some(mesh),
                            instances: start..instances.len() as u32,
                        }
                    })
                    .collect();

                for (sprite, model) in &sprites {
                    let mut region = sprite.region;
                    if sprite.flip_x {
                        (region.x, region.z) = (region.z, region.x);
                    }
                    if sprite.flip_y {
                        (region.y, region.w) = (region.w, region.y);
                    }
                    blended.push(Blended {
                        depth: (model.w_axis.truncate() - position).dot(forward),
                        pipeline: Pipeline::Sprite { additive: false },
                        binding: Binding::Image(sprite.image.map(|image| image.index)),
                        mesh: None,
                        instance: Instance {
                            model: *model * Mat4::from_scale(sprite.size.extend(1.0)),
                            color: sprite.color,
                            region,
                        },
                    });
                }
                let facing = Quat::from_mat4(transform);
                for billboard in billboards {
                    let mut scale = Vec3::splat(billboard.size);
                    let mut angle = billboard.rotation;
                    if billboard.stretch != Vec3::ZERO {
                        let seen = facing.inverse() * billboard.stretch;
                        scale.x += seen.x.hypot(seen.y);
                        angle = seen.y.atan2(seen.x);
                    }
                    blended.push(Blended {
                        depth: (billboard.position - position).dot(forward),
                        pipeline: Pipeline::Sprite {
                            additive: billboard.additive,
                        },
                        binding: Binding::Image(billboard.image.map(|image| image.index)),
                        mesh: None,
                        instance: Instance {
                            model: Mat4::from_scale_rotation_translation(
                                scale,
                                facing * Quat::from_rotation_z(angle),
                                billboard.position - billboard.stretch * 0.5,
                            ),
                            color: billboard.color,
                            region: billboard.region,
                        },
                    });
                }

                blended.sort_by(|a, b| b.depth.total_cmp(&a.depth));
                let mut draws: Vec<Draw> = Vec::new();
                for item in blended {
                    let index = instances.len() as u32;
                    instances.push(item.instance);
                    match draws.last_mut() {
                        Some(last)
                            if last.pipeline == item.pipeline
                                && last.binding == item.binding
                                && last.mesh == item.mesh =>
                        {
                            last.instances.end = index + 1;
                        }
                        _ => draws.push(Draw {
                            pipeline: item.pipeline,
                            binding: item.binding,
                            mesh: item.mesh,
                            instances: index..index + 1,
                        }),
                    }
                }

                View {
                    globals,
                    clear: camera.clear,
                    sky: camera.sky,
                    shadows,
                    opaque,
                    blended: draws,
                }
            })
            .collect()
    }

    fn globals(
        &self,
        world: &World,
        size: (u32, u32),
        (camera, transform): (&Camera, Mat4),
        sun: Option<(DirectionalLight, Mat4)>,
        points: &[(PointLight, Vec3)],
        shadows: bool,
    ) -> Globals {
        let environment = world.resource::<Environment>();
        let position = transform.w_axis.truncate();
        let forward = -transform.z_axis.truncate().normalize_or(Vec3::Z);
        let view_proj = camera.matrix(size.0 as f32 / size.1 as f32) * transform.inverse();

        let (to_sun, sun_color) = match sun {
            Some((light, transform)) => (
                transform.z_axis.truncate().normalize_or(Vec3::Y),
                light.color * light.intensity,
            ),
            None => (Vec3::Y, Vec3::ZERO),
        };
        let extent = environment.shadow_distance;
        let up = if to_sun.y.abs() > 0.99 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let turn = look_at_mat4(Vec3::ZERO, -to_sun, up);
        let mut center = turn.transform_point3(position + forward * extent * 0.7);
        // Moving in whole shadow pixels keeps shadow edges from crawling.
        let texel = 2.0 * extent / SHADOW_SIZE as f32;
        center.x = (center.x / texel).round() * texel;
        center.y = (center.y / texel).round() * texel;
        let light_view_proj = orthographic(-extent, extent, -extent, extent, -150.0, 150.0)
            * Mat4::from_translation(-center)
            * turn;

        let mut nearest = points.to_vec();
        nearest.sort_by(|a, b| {
            a.1.distance_squared(position)
                .total_cmp(&b.1.distance_squared(position))
        });
        nearest.truncate(MAX_POINTS);
        let mut uniforms = [PointUniform::zeroed(); MAX_POINTS];
        for (uniform, (light, position)) in uniforms.iter_mut().zip(&nearest) {
            uniform.position_range = position.extend(light.range.max(0.01));
            uniform.color = (light.color * light.intensity).extend(0.0);
        }

        Globals {
            view_proj,
            inv_view_proj: view_proj.inverse(),
            light_view_proj,
            camera: position.extend(world.resource::<Time>().elapsed as f32),
            sun_direction: to_sun.extend(shadows as u32 as f32),
            sun_color: sun_color.extend(0.0),
            sky: environment
                .sky
                .truncate()
                .extend(!self.format.is_srgb() as u32 as f32),
            horizon: environment
                .horizon
                .truncate()
                .extend(environment.fog_density),
            counts: Vec4::new(nearest.len() as f32, environment.ambient, 0.0, 0.0),
            points: uniforms,
        }
    }

    fn prepare_mesh(&mut self, world: &World, index: u32) {
        let Some((mesh, version)) = world.resource::<Assets<Mesh>>().versioned(index) else {
            return;
        };
        let current = self.meshes.get(&index).map(|mesh| mesh.version);
        if current == Some(version) || mesh.indices.is_empty() {
            return;
        }
        let buffer = |contents, usage| {
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("mesh"),
                    contents,
                    usage,
                })
        };
        let mesh = GpuMesh {
            version,
            vertices: buffer(
                bytemuck::cast_slice(&mesh.vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: buffer(
                bytemuck::cast_slice(&mesh.indices),
                wgpu::BufferUsages::INDEX,
            ),
            count: mesh.indices.len() as u32,
        };
        self.meshes.insert(index, mesh);
    }

    /// Uploads an image if needed and returns its version.
    fn prepare_image(&mut self, world: &World, index: Option<u32>) -> u64 {
        let Some(index) = index else {
            return 0;
        };
        let Some((image, version)) = world.resource::<Assets<Image>>().versioned(index) else {
            return 0;
        };
        if self.images.get(&index).map(|image| image.version) != Some(version) {
            let view = upload_image(&self.device, &self.queue, image);
            self.images.insert(
                index,
                GpuImage {
                    version,
                    view,
                    nearest: image.nearest,
                },
            );
        }
        version
    }

    fn prepare_material(&mut self, world: &World, index: u32) {
        let Some((material, version)) = world.resource::<Assets<Material>>().versioned(index)
        else {
            return;
        };
        let texture = material.texture.map(|texture| texture.index);
        let versions = (version, self.prepare_image(world, texture));
        if self.materials.get(&index).map(|m| m.versions) == Some(versions) {
            return;
        }
        let uniform = MaterialUniform {
            color: material.color,
            color2: material.color2,
            emissive: material.emissive.extend(0.0),
            params: material.params,
        };
        let group = self.make_material_group(uniform, texture);
        self.materials
            .insert(index, GpuMaterial { versions, group });
    }

    fn prepare_sprite(&mut self, world: &World, image: Option<u32>) {
        let versions = (0, self.prepare_image(world, image));
        if self.sprites.get(&image).map(|m| m.versions) == Some(versions) {
            return;
        }
        let group = self.make_material_group(MaterialUniform::zeroed(), image);
        self.sprites.insert(image, GpuMaterial { versions, group });
    }

    fn make_material_group(&self, uniform: MaterialUniform, image: Option<u32>) -> wgpu::BindGroup {
        let buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("material"),
                contents: bytemuck::bytes_of(&uniform),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let image = image.and_then(|index| self.images.get(&index));
        let sampler = match image {
            Some(image) if image.nearest => &self.nearest,
            _ => &self.smooth,
        };
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("material"),
            layout: &self.material_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(
                        image.map_or(&self.white, |image| &image.view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }

    fn make_view_slot(&self) -> ViewSlot {
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let main = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &self.globals_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&self.shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.shadow_sampler),
                },
            ],
        });
        let shadow = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow globals"),
            layout: &self.shadow_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        ViewSlot {
            buffer,
            main,
            shadow,
        }
    }

    /// Draws the world to an image. Only for renderers made with [`Self::headless`].
    #[cfg(not(target_arch = "wasm32"))]
    pub fn capture(&mut self, world: &mut World, width: u32, height: u32) -> Result<Image, String> {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("capture"),
            size: extent((width, height)),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        self.render(world, &view, (width, height));
        self.read(&texture)
    }

    /// Copies a texture back from the graphics card. It needs `COPY_SRC` usage
    /// and four bytes per pixel.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read(&self, texture: &wgpu::Texture) -> Result<Image, String> {
        let (width, height) = (texture.width(), texture.height());
        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("capture"),
            size: (row * height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            extent((width, height)),
        );
        self.queue.submit([encoder.finish()]);
        buffer.map_async(wgpu::MapMode::Read, .., |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| error.to_string())?;
        let data = buffer
            .get_mapped_range(..)
            .map_err(|error| error.to_string())?;
        let rgba = data
            .chunks(row as usize)
            .flat_map(|line| &line[..width as usize * 4])
            .copied()
            .collect();
        Ok(Image {
            width,
            height,
            rgba,
            nearest: false,
        })
    }
}

fn extent((width, height): (u32, u32)) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

fn make_target(
    device: &wgpu::Device,
    label: &str,
    size: (u32, u32),
    samples: u32,
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
    if samples == 1 {
        usage |= wgpu::TextureUsages::TEXTURE_BINDING;
    }
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: extent(size),
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

fn make_vertex_buffer<T>(device: &wgpu::Device, count: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("changing vertices"),
        size: (count * size_of::<T>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn upload_image(device: &wgpu::Device, queue: &wgpu::Queue, image: &Image) -> wgpu::TextureView {
    device
        .create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("image"),
                size: extent((image.width, image.height)),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &image.rgba,
        )
        .create_view(&Default::default())
}

/// The window's drawable area.
pub struct WindowSurface {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

impl WindowSurface {
    /// `srgb` lets the graphics card convert linear colors when it can. Turn it
    /// off to mix the engine's picture with tools that write sRGB themselves.
    pub async fn open(
        window: Arc<winit::window::Window>,
        srgb: bool,
    ) -> Result<(Renderer, Self), String> {
        let size = window.inner_size();
        let instance = wgpu::util::new_instance_with_webgpu_detection(
            wgpu::InstanceDescriptor::new_without_display_handle(),
        )
        .await;
        let surface = instance
            .create_surface(window)
            .map_err(|error| error.to_string())?;
        let (adapter, device, queue) = open_device(&instance, Some(&surface)).await?;
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("this graphics card cannot draw to the window")?;
        let formats = surface.get_capabilities(&adapter).formats;
        if let Some(format) = formats.iter().find(|format| format.is_srgb() == srgb) {
            config.format = *format;
        }
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&device, &config);
        let renderer = Renderer::new(device, queue, config.format);
        Ok((renderer, Self { surface, config }))
    }

    /// Gets the next picture, lets `paint` fill it, and shows it. Skips the
    /// frame when the window cannot show anything.
    pub fn draw(
        &mut self,
        renderer: &mut Renderer,
        (width, height): (u32, u32),
        paint: impl FnOnce(&mut Renderer, &wgpu::TextureView),
    ) {
        if (self.config.width, self.config.height) != (width, height) {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&renderer.device, &self.config);
        }
        use wgpu::CurrentSurfaceTexture as Current;
        let (frame, stale) = match self.surface.get_current_texture() {
            Current::Success(frame) => (frame, false),
            Current::Suboptimal(frame) => (frame, true),
            Current::Outdated | Current::Lost => {
                self.surface.configure(&renderer.device, &self.config);
                return;
            }
            Current::Timeout | Current::Occluded => return,
            Current::Validation => {
                log::error!("the window surface is not valid");
                return;
            }
        };
        let view = frame.texture.create_view(&Default::default());
        paint(renderer, &view);
        renderer.queue.present(frame);
        if stale {
            self.surface.configure(&renderer.device, &self.config);
        }
    }
}
