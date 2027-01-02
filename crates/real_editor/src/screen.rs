//! Draws the editor's panels and the engine's pictures inside them.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use egui::epaint::textures::{TextureOptions, TexturesDelta};
use egui::epaint::ImageData;
use egui::{ClippedPrimitive, ColorImage, TextureId};
use egui_wgpu::ScreenDescriptor;
use real_engine::render::Renderer;

use crate::editor::Editor;
use crate::hub::portraits;

/// How long a frame waits for programs of the graphics card. Then the window goes on
/// and answers the system, which else would say that it does not respond.
const LONGEST: Duration = Duration::from_millis(60);

struct Picture {
    id: egui::TextureId,
    view: wgpu::TextureView,
    size: (u32, u32),
}

/// The letters and pictures of the panels. egui hands each of them over once, and
/// all of them are needed again after the graphics card was lost.
#[derive(Default)]
pub struct Images(HashMap<TextureId, (TextureOptions, Arc<ColorImage>)>);

impl Images {
    fn follow(&mut self, changes: &TexturesDelta) {
        for (id, changes) in &changes.set {
            for change in changes {
                let ImageData::Color(image) = &change.image;
                let Some([left, top]) = change.pos else {
                    self.0.insert(*id, (change.options, image.clone()));
                    continue;
                };
                let Some((options, whole)) = self.0.get_mut(id) else {
                    continue;
                };
                *options = change.options;
                let (row, width) = (whole.width(), image.width());
                let pixels = Arc::make_mut(whole).pixels_mut();
                for (y, line) in image.pixels().chunks_exact(width.max(1)).enumerate() {
                    let from = (top + y) * row + left;
                    pixels[from..from + width].copy_from_slice(line);
                }
            }
        }
    }
}

pub struct Screen {
    panels: egui_wgpu::Renderer,
    images: Images,
    pictures: [Picture; 3],
    /// Small pictures of assets, and the project they belong to.
    thumbs: Vec<egui::TextureId>,
    thumbs_of: Option<std::path::PathBuf>,
    /// A view still shows its last picture, because programs for the next one
    /// are being made.
    pub is_waiting: bool,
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
    for pixel in rgba.as_chunks_mut::<4>().0 {
        if blue_first {
            pixel.swap(0, 2);
        }
        pixel[3] = 255;
    }
    image::RgbaImage::from_raw(size.0, size.1, rgba).ok_or_else(|| "no picture".into())
}

impl Screen {
    /// Shows what an earlier one had. Its renderer lost the graphics card.
    pub fn again(renderer: &Renderer, images: Images) -> Self {
        let mut screen = Self::new(renderer);
        for (id, (options, image)) in &images.0 {
            let whole = egui::epaint::ImageDelta::full(image.clone(), *options);
            let (device, queue) = (renderer.device(), renderer.queue());
            screen.panels.update_texture(device, queue, *id, &whole);
        }
        screen.images = images;
        screen
    }

    pub fn into_images(self) -> Images {
        self.images
    }

    pub fn new(renderer: &Renderer) -> Self {
        let device = renderer.device();
        let mut panels = egui_wgpu::Renderer::new(device, renderer.format(), Default::default());
        let pictures = [(); 3].map(|()| {
            let view = make_view(renderer, (1, 1));
            Picture {
                id: panels.register_native_texture(device, &view, wgpu::FilterMode::Linear),
                view,
                size: (1, 1),
            }
        });
        Self {
            panels,
            images: Images::default(),
            pictures,
            thumbs: Vec::new(),
            thumbs_of: None,
            is_waiting: false,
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
        self.images.follow(changes);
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
        renderer.hurry(Some(LONGEST));
        self.is_waiting = false;
        if let Some(workspace) = &mut editor.workspace {
            for (index, picture) in self.pictures.iter_mut().enumerate() {
                let wanted = workspace.views[index].size;
                if wanted.0 == 0 || wanted.1 == 0 {
                    continue;
                }
                let is_new = picture.size != wanted;
                if is_new {
                    picture.size = wanted;
                    picture.view = make_view(renderer, wanted);
                    self.panels.update_egui_texture_from_wgpu_texture(
                        renderer.device(),
                        &picture.view,
                        wgpu::FilterMode::Linear,
                        picture.id,
                    );
                }
                if index != crate::nodes::MODEL_VIEW {
                    workspace.render(index, renderer, &picture.view, wanted);
                } else if is_new || workspace.model_is_old(wanted) {
                    // It stands still most of the time.
                    workspace.render_model(renderer, &picture.view, wanted);
                } else {
                    continue;
                }
                self.is_waiting |= renderer.is_waiting();
            }
        }

        if !self.is_waiting {
            self.draw_thumb(renderer, editor);
        }
        renderer.hurry(None);
        if renderer.is_lost() {
            // The panels break off without a card, and nobody would see them.
            return;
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
        // The project closes after it, so it cannot be finished later.
        let is_last = workspace.left_pictured;
        match &mut workspace.portrait_in {
            // A running game needs the time for itself.
            None => return,
            Some(_) if workspace.play.is_some() => return,
            Some(_) if self.is_waiting && !is_last => return,
            Some(0) => {}
            Some(frames) => {
                *frames -= 1;
                return;
            }
        }
        let (width, height) = portraits::SIZE;
        let size = (width * 2, height * 2);
        renderer.hurry((!is_last).then_some(LONGEST));
        let picture = photo(renderer, size, |renderer, target| {
            workspace.render_portrait(renderer, target, size);
        });
        renderer.hurry(None);
        if renderer.is_waiting() {
            // The next frame goes on with it.
            return;
        }
        workspace.portrait_in = None;
        let picture = picture.map(|large| {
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
        if renderer.is_waiting() {
            // It is asked for again.
            return;
        }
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
            self.images.0.remove(id);
        }
        // egui checks that nobody forgets these.
        changes.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::epaint::ImageDelta;
    use egui::Color32;

    #[test]
    fn pictures_are_kept_with_their_changes() {
        let id = TextureId::Managed(3);
        let options = TextureOptions::LINEAR;
        let mut images = Images::default();
        let mut changes = TexturesDelta::default();
        let whole = ColorImage::filled([4, 3], Color32::BLACK);
        changes.push(id, ImageDelta::full(whole, options));
        let part = ColorImage::filled([2, 1], Color32::RED);
        changes.push(id, ImageDelta::partial([1, 2], part, options));
        images.follow(&changes);
        changes.clear();
        let red: Vec<usize> = (0..12)
            .filter(|at| images.0[&id].1.pixels()[*at] == Color32::RED)
            .collect();
        assert_eq!(red, [9, 10]);
    }
}
