//! Cameras that draw at the size of the window, such as those of an interface, while the
//! world below them has fewer or more pixels. See [`Camera::on_window`].
//!
//! The last step of the picture, which makes the world fit, starts the pass that they
//! draw into. So they blend with it as with any other picture, and have smooth edges.

use super::*;

/// What they are drawn into.
pub(super) struct WindowTargets {
    size: (u32, u32),
    /// None with one sample per pixel: then the window itself is drawn into.
    color: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
}

impl Renderer {
    /// Whether cameras that are made for it may draw at the size of the window now.
    pub(super) fn may_draw_on_window(&self, world: &mut World, copies: &[i32]) -> bool {
        if world.get_resource::<Ascii>().is_some_and(|ascii| ascii.0) {
            // Everything is made of letters, the interface too.
            return false;
        }
        let mut cameras = world.query::<&Camera>();
        let orders = cameras.iter(world).filter(|camera| camera.on_window);
        let Some(first) = orders.map(|camera| camera.order).min() else {
            return false;
        };
        // What is copied has to be in the smaller picture.
        copies.iter().all(|before| *before <= first)
    }

    /// Makes the programs for these views, which show colors and no true light. Until all
    /// are there, the views are drawn as part of the world: an interface that is blurred
    /// for a moment is better than none.
    pub(super) fn prepare_on_window(&mut self, views: &[View]) {
        if views.is_empty() {
            return;
        }
        let draws = views
            .iter()
            .flat_map(|view| view.opaque.iter().chain(&view.blended))
            .map(|draw| draw.pipeline)
            // Files with mistakes are never ready. They are left out either way.
            .filter(|pipeline| pipeline.own().is_none());
        let needed: HashSet<Pipeline> = draws.chain([Pipeline::Below]).collect();
        for pipeline in &needed {
            self.pipelines.warm_for(&self.device, *pipeline, false);
        }
        let has = |pipeline: &Pipeline| self.pipelines.has_for(*pipeline, false);
        self.on_window_ready = needed.iter().all(has);
    }

    pub(super) fn fit_window_targets(&mut self, size: (u32, u32)) {
        if self.on_window.as_ref().is_some_and(|now| now.size == size) {
            return;
        }
        let make = |label, format| make_target(&self.device, label, size, self.samples, format);
        self.on_window = Some(WindowTargets {
            size,
            color: (self.samples > 1).then(|| make("window color", self.format)),
            depth: make("window depth", DEPTH_STENCIL),
        });
    }

    /// Draws the last step of the picture `below`, and these views on top of it.
    pub(super) fn draw_on_window(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        (below, globals): (&wgpu::BindGroup, &wgpu::BindGroup),
        views: &[(&View, &ViewSlot)],
        target: &wgpu::TextureView,
        lines: u32,
    ) {
        let Some(targets) = &self.on_window else {
            return;
        };
        for (index, (view, slot)) in views.iter().enumerate() {
            for pass in &view.shadow_passes {
                self.draw_shadows(encoder, pass, slot);
            }
            let (first, last) = (index == 0, index + 1 == views.len());
            let (color, resolve_target) = match &targets.color {
                Some(color) => (color, last.then_some(target)),
                None => (target, None),
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("on window"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color,
                    depth_slice: None,
                    resolve_target,
                    ops: wgpu::Operations {
                        load: match first {
                            true => wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            false => wgpu::LoadOp::Load,
                        },
                        store: match last && targets.color.is_some() {
                            true => wgpu::StoreOp::Discard,
                            false => wgpu::StoreOp::Store,
                        },
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &targets.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0),
                        store: wgpu::StoreOp::Discard,
                    }),
                }),
                ..Default::default()
            });
            if first {
                pass.set_pipeline(self.pipelines.get(Pipeline::Below));
                pass.set_bind_group(0, globals, &[]);
                pass.set_bind_group(1, below, &[]);
                pass.draw(0..3, 0..1);
            }
            pass.set_bind_group(0, &slot.groups().main, &[]);
            for stage in [Stage::Plain, Stage::Shiny, Stage::Blended] {
                self.draw_stage(&mut pass, view, stage, lines);
            }
        }
    }
}
