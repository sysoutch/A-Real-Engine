//! Draws the editor's panels and the engine's pictures inside them.

use egui::epaint::textures::TexturesDelta;
use egui::ClippedPrimitive;
use egui_wgpu::ScreenDescriptor;
use real_engine::render::Renderer;

use crate::editor::Editor;

struct Picture {
    id: egui::TextureId,
    view: wgpu::TextureView,
    size: (u32, u32),
}

pub struct Screen {
    panels: egui_wgpu::Renderer,
    pictures: [Picture; 2],
}

fn make_view(renderer: &Renderer, (width, height): (u32, u32)) -> wgpu::TextureView {
    renderer
        .device()
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("editor view"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: renderer.format(),
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

impl Screen {
    pub fn new(renderer: &Renderer) -> Self {
        let device = renderer.device();
        let mut panels = egui_wgpu::Renderer::new(device, renderer.format(), Default::default());
        let pictures = [(); 2].map(|()| {
            let view = make_view(renderer, (1, 1));
            Picture {
                id: panels.register_native_texture(device, &view, wgpu::FilterMode::Linear),
                view,
                size: (1, 1),
            }
        });
        Self { panels, pictures }
    }

    /// Tells the panels which pictures to show.
    pub fn connect(&self, editor: &mut Editor) {
        if let Some(workspace) = &mut editor.workspace {
            for (view, picture) in workspace.views.iter_mut().zip(&self.pictures) {
                view.texture = picture.id;
            }
        }
    }

    /// Takes over new images. Must see every change, even in frames that are
    /// not drawn.
    pub fn update(&mut self, renderer: &Renderer, changes: &TexturesDelta) {
        for (id, changes) in &changes.set {
            for change in changes {
                self.panels
                    .update_texture(renderer.device(), renderer.queue(), *id, change);
            }
        }
    }

    pub fn draw(
        &mut self,
        renderer: &mut Renderer,
        editor: &mut Editor,
        shapes: &[ClippedPrimitive],
        pixels_per_point: f32,
        target: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        if let Some(workspace) = &mut editor.workspace {
            for (index, picture) in self.pictures.iter_mut().enumerate() {
                let wanted = workspace.views[index].size;
                if wanted.0 == 0 || wanted.1 == 0 {
                    continue;
                }
                if picture.size != wanted {
                    picture.size = wanted;
                    picture.view = make_view(renderer, wanted);
                    self.panels.update_egui_texture_from_wgpu_texture(
                        renderer.device(),
                        &picture.view,
                        wgpu::FilterMode::Linear,
                        picture.id,
                    );
                }
                workspace.render(index, renderer, &picture.view, wanted);
            }
        }

        let (device, queue) = (renderer.device(), renderer.queue());
        let descriptor = ScreenDescriptor {
            size_in_pixels: [size.0, size.1],
            pixels_per_point,
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut commands =
            self.panels
                .update_buffers(device, queue, &mut encoder, shapes, &descriptor);
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("editor"),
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
                })
                .forget_lifetime();
            self.panels.render(&mut pass, shapes, &descriptor);
        }
        commands.push(encoder.finish());
        queue.submit(commands);
    }

    /// Call after drawing, because the frame may still use old images.
    pub fn free(&mut self, mut changes: TexturesDelta) {
        for id in &changes.free {
            self.panels.free_texture(id);
        }
        // egui checks that nobody forgets these.
        changes.clear();
    }
}
