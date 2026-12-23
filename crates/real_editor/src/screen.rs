//! Draws the editor's panels and the engine's pictures inside them.

use egui::epaint::textures::TexturesDelta;
use egui::ClippedPrimitive;
use egui_wgpu::ScreenDescriptor;
use real_engine::render::Renderer;

use crate::editor::Editor;
use crate::hub::portraits;

struct Picture {
    id: egui::TextureId,
    view: wgpu::TextureView,
    size: (u32, u32),
}

pub struct Screen {
    panels: egui_wgpu::Renderer,
    pictures: [Picture; 2],
    /// Small pictures of assets, and the project they belong to.
    thumbs: Vec<egui::TextureId>,
    thumbs_of: Option<std::path::PathBuf>,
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

/// Draws into a picture of its own and reads it back.
pub fn photo(
    renderer: &mut Renderer,
    size: (u32, u32),
    draw: impl FnOnce(&mut Renderer, &wgpu::TextureView),
) -> Result<image::RgbaImage, String> {
    let texture = renderer.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("photo"),
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: renderer.format(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    draw(renderer, &texture.create_view(&Default::default()));
    let mut rgba = renderer.read(&texture)?.rgba;
    let blue_first = matches!(
        renderer.format(),
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
    );
    for pixel in rgba.chunks_exact_mut(4) {
        if blue_first {
            pixel.swap(0, 2);
        }
        pixel[3] = 255;
    }
    image::RgbaImage::from_raw(size.0, size.1, rgba).ok_or_else(|| "no picture".into())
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
        Self {
            panels,
            pictures,
            thumbs: Vec::new(),
            thumbs_of: None,
        }
    }

    /// Tells the panels which pictures to show.
    pub fn connect(&self, editor: &mut Editor) {
        if let Some(workspace) = &mut editor.workspace {
            workspace.is_drawn = true;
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

        self.draw_thumb(renderer, editor);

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

    /// Pictures the open scene for the hub, when it is time for it. Call it
    /// once per frame.
    pub fn take_portrait(&self, renderer: &mut Renderer, editor: &mut Editor) {
        let Some(workspace) = &mut editor.workspace else {
            return;
        };
        if workspace.prefab().is_some() {
            // The picture is of the scene, which waits below.
            return;
        }
        match &mut workspace.portrait_in {
            // A running game needs the time for itself.
            None => return,
            Some(_) if workspace.play.is_some() => return,
            Some(0) => workspace.portrait_in = None,
            Some(frames) => {
                *frames -= 1;
                return;
            }
        }
        let (width, height) = portraits::SIZE;
        let size = (width * 2, height * 2);
        let picture = photo(renderer, size, |renderer, target| {
            workspace.render_portrait(renderer, target, size);
        })
        .map(|large| {
            // Made smaller, its edges get smooth.
            image::imageops::resize(&large, width, height, image::imageops::FilterType::Triangle)
        });
        let folder = workspace.project.folder.clone();
        match picture {
            Ok(picture) => editor.hub.picture_of(&folder, picture),
            Err(error) => log::warn!("could not picture the scene for the hub: {error}"),
        }
    }

    /// Makes one small picture of an asset, if one is missing.
    fn draw_thumb(&mut self, renderer: &mut Renderer, editor: &mut Editor) {
        let folder = editor.workspace.as_ref().map(|open| &open.project.folder);
        if self.thumbs_of.as_ref() != folder {
            // Nothing shows those of the last project any more.
            for id in self.thumbs.drain(..) {
                self.panels.free_texture(&id);
            }
            self.thumbs_of = folder.cloned();
        }
        let Some(workspace) = &mut editor.workspace else {
            return;
        };
        let Some((job, view)) = workspace.draw_thumb(renderer, make_view) else {
            return;
        };
        let device = renderer.device();
        let filter = wgpu::FilterMode::Linear;
        let id = match job.before {
            Some(id) => {
                self.panels
                    .update_egui_texture_from_wgpu_texture(device, &view, filter, id);
                id
            }
            None => {
                let id = self.panels.register_native_texture(device, &view, filter);
                self.thumbs.push(id);
                id
            }
        };
        job.finish(workspace, Some(id));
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
