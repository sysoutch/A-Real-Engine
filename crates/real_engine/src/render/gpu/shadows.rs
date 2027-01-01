//! The shadow maps of the sun.

use super::*;

/// Smaller shadow pictures are too blurred to be of use.
pub(super) const SMALLEST_SHADOWS: u32 = 256;
/// There are up to eight pictures of this size.
pub(super) const LARGEST_SHADOWS: u32 = 4096;

pub(super) struct ShadowMaps {
    pub(super) size: u32,
    pub(super) all: wgpu::TextureView,
    pub(super) each: Vec<wgpu::TextureView>,
}

impl ShadowMaps {
    pub(super) fn new(device: &wgpu::Device, label: &str, size: u32, count: usize) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: count as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SHADOW,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = |dimension, first, count| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(dimension),
                base_array_layer: first,
                array_layer_count: Some(count),
                ..Default::default()
            })
        };
        let count = count as u32;
        Self {
            size,
            all: view(wgpu::TextureViewDimension::D2Array, 0, count),
            each: (0..count)
                .map(|layer| view(wgpu::TextureViewDimension::D2, layer, 1))
                .collect(),
        }
    }
}

impl Renderer {
    /// Draws what throws shadows into a shadow map, as the sun sees it.
    pub(super) fn draw_shadows(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        shadows: &ShadowPass,
        slot: &ViewSlot,
    ) {
        let maps = match (shadows.keep, &self.still_shadows) {
            (true, Some(still)) => still,
            _ => &self.shadow_maps,
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shadow"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &maps.each[shadows.map],
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        let (_, group, still) = &slot.maps[shadows.map];
        if let (true, Some(still)) = (shadows.from_kept, still) {
            pass.set_pipeline(self.pipelines.get(Pipeline::StillShadows));
            pass.set_bind_group(0, still, &[]);
            pass.draw(0..3, 0..1);
        }
        pass.set_bind_group(0, group, &[]);
        for draw in &shadows.casters {
            let Pipeline::Mesh(look) = draw.pipeline else {
                continue;
            };
            let Some(pipeline) = look.shadow() else {
                continue;
            };
            let Some(material) = self.group(draw, pipeline) else {
                continue;
            };
            if !self.is_ready(pipeline) {
                continue;
            }
            pass.set_pipeline(self.pipelines.get(pipeline));
            let cutout = matches!(pipeline, Pipeline::Shadow { cutout: true, .. });
            if cutout || pipeline.own().is_some() {
                pass.set_bind_group(1, material, &[]);
            }
            self.draw_geometry(&mut pass, draw);
        }
    }

    /// All pictures share the shadow maps, but each keeps its own shadows of what rests. Those
    /// have to go if the maps became more, fewer or of another size while another picture was drawn.
    pub(super) fn leave_old_shadows(&mut self) {
        let fits = |still: &ShadowMaps| {
            still.size == self.shadow_maps.size && still.each.len() == self.shadow_maps.each.len()
        };
        if self
            .still_shadows
            .as_ref()
            .is_some_and(|still| !fits(still))
        {
            self.still_shadows = None;
            self.kept.forget();
        }
    }

    /// Makes the shadow maps as many and as large as asked for, or as the
    /// graphics card allows.
    pub(super) fn fit_shadows(&mut self, wanted: u32, count: usize) {
        let largest = LARGEST_SHADOWS.min(self.largest_image);
        let size = wanted.clamp(SMALLEST_SHADOWS, largest);
        if size != self.shadow_maps.size || count != self.shadow_maps.each.len() {
            self.shadow_maps = ShadowMaps::new(&self.device, "shadow maps", size, count);
            self.still_shadows = None;
            self.kept.forget();
            // They refer to the old maps.
            self.views.clear();
            self.renewed += 1;
            self.forget_around_slot();
        }
    }
}
