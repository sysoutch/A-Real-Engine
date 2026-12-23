//! Rectangles on top of the finished picture, for user interfaces.

use bevy_ecs::prelude::*;
use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec4};

use super::Image;
use crate::assets::Handle;

/// A rectangle on the screen, in pixels from the top left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverlayQuad {
    pub min: Vec2,
    pub size: Vec2,
    /// Linear color. Multiplied with the image.
    pub color: Vec4,
    pub image: Option<Handle<Image>>,
    /// Part of the image to show: left, top, right, bottom in 0..1.
    pub region: Vec4,
    /// Radius of round corners.
    pub corner: f32,
    /// Width of a line along the inside of the edge.
    pub border: f32,
    pub border_color: Vec4,
    /// How many pixels the edge fades out over, half inside and half outside.
    /// For shadows.
    pub soft: f32,
    /// Only what is in here is drawn: left, top, right, bottom in pixels.
    pub clip: Vec4,
}

/// A `clip` that leaves out nothing.
const EVERYWHERE: Vec4 = Vec4::new(-1e6, -1e6, 1e6, 1e6);

impl Default for OverlayQuad {
    fn default() -> Self {
        Self {
            min: Vec2::ZERO,
            size: Vec2::ZERO,
            color: Vec4::ONE,
            image: None,
            region: Vec4::new(0.0, 0.0, 1.0, 1.0),
            corner: 0.0,
            border: 0.0,
            border_color: Vec4::ONE,
            soft: 0.0,
            clip: EVERYWHERE,
        }
    }
}

/// Drawn over what the cameras see, later ones on top. Stays until it is
/// changed. Not part of the pictures that tools take with their own
/// [`Eye`](super::Eye).
#[derive(Resource, Debug, Default)]
pub struct Overlay(pub Vec<OverlayQuad>);

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    rect: [f32; 4],
    region: [f32; 4],
    color: [f32; 4],
    border_color: [f32; 4],
    shape: [f32; 3],
    clip: [f32; 4],
}

/// The graphics card's side of an [`Overlay`].
pub(super) struct OverlayPass {
    pipeline: wgpu::RenderPipeline,
    screen: wgpu::Buffer,
    group: wgpu::BindGroup,
    instances: wgpu::Buffer,
}

fn make_instances(device: &wgpu::Device, count: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("overlay"),
        size: (count * size_of::<Instance>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl OverlayPass {
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        screen_layout: &wgpu::BindGroupLayout,
        image_layout: &wgpu::BindGroupLayout,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("overlay.wgsl"));
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("overlay"),
            bind_group_layouts: &[Some(screen_layout), Some(image_layout)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x3,
            5 => Float32x4
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("overlay"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_overlay"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                })],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_overlay"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let screen = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("overlay screen"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("overlay screen"),
            layout: screen_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: screen.as_entire_binding(),
            }],
        });
        Self {
            pipeline,
            screen,
            group,
            instances: make_instances(device, 256),
        }
    }

    /// Sends the rectangles to the graphics card.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: (u32, u32),
        encode: bool,
        quads: &[OverlayQuad],
    ) {
        let instances: Vec<Instance> = quads
            .iter()
            .map(|quad| Instance {
                rect: [quad.min.x, quad.min.y, quad.size.x, quad.size.y],
                region: quad.region.to_array(),
                color: quad.color.to_array(),
                border_color: quad.border_color.to_array(),
                shape: [
                    quad.corner
                        .clamp(0.0, quad.size.min_element().max(0.0) * 0.5),
                    quad.border,
                    quad.soft.max(0.0),
                ],
                clip: quad.clip.to_array(),
            })
            .collect();
        let bytes: &[u8] = bytemuck::cast_slice(&instances);
        if bytes.len() as u64 > self.instances.size() {
            self.instances = make_instances(device, instances.len().next_power_of_two());
        }
        queue.write_buffer(&self.instances, 0, bytes);
        let screen = [size.0 as f32, size.1 as f32, encode as u32 as f32, 0.0];
        queue.write_buffer(&self.screen, 0, bytemuck::cast_slice(&screen));
    }

    /// `image` finds the bind group of an image that was prepared before.
    pub fn draw<'a>(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        quads: &[OverlayQuad],
        image: impl Fn(Option<Handle<Image>>) -> Option<&'a wgpu::BindGroup>,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("overlay"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        let mut start = 0;
        for batch in quads.chunk_by(|a, b| a.image == b.image) {
            if let Some(group) = image(batch[0].image) {
                pass.set_bind_group(1, group, &[]);
                // WebGL2 cannot start at a later instance.
                let offset = (start * size_of::<Instance>()) as u64;
                pass.set_vertex_buffer(0, self.instances.slice(offset..));
                pass.draw(0..6, 0..batch.len() as u32);
            }
            start += batch.len();
        }
    }
}
