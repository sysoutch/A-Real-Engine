//! Pictures as files, and how long they take.

use super::*;

impl Renderer {
    /// A renderer without a window that takes pictures and films. Unlike a game, it gets nothing
    /// ready that might be shown later: one program for each picture took many times as long as
    /// drawing it.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn for_pictures() -> Result<Self, String> {
        let mut renderer = Self::headless(false).await?;
        renderer.only_shown = true;
        Ok(renderer)
    }

    /// Draws the world `frames` times without showing it, and returns the
    /// average time per picture in milliseconds, with the graphics card's work.
    /// For measuring what something costs.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn time_frames(&mut self, world: &mut World, size: (u32, u32), frames: u32) -> f32 {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("timing"),
            size: extent(size),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let finish = |renderer: &mut Self, world: &mut World| {
            renderer.render(world, &view, size);
            let _ = renderer.device.poll(wgpu::PollType::wait_indefinitely());
        };
        // The first pictures build programs and send meshes, which is not
        // what a running game pays.
        for _ in 0..3 {
            finish(self, world);
        }
        let started = web_time::Instant::now();
        for _ in 0..frames.max(1) {
            finish(self, world);
        }
        started.elapsed().as_secs_f32() * 1000.0 / frames.max(1) as f32
    }

    /// Draws a picture that nobody sees, as a running game does, and says how many milliseconds the processor
    /// needed for it and how long the graphics card then still was at work. For finding out how fast a game is.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn draw_timed(&mut self, world: &mut World, size: (u32, u32)) -> (f32, f32) {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("timed"),
            size: extent(size),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let begin = web_time::Instant::now();
        self.render_game(world, &mut |_| Some(view.clone()), size);
        let prepared = begin.elapsed();
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        let ms = |time: std::time::Duration| time.as_secs_f32() * 1000.0;
        (ms(prepared), ms(begin.elapsed() - prepared))
    }

    /// Draws the world to an image. Only for renderers made with [`Self::headless`].
    #[cfg(not(target_arch = "wasm32"))]
    pub fn capture(&mut self, world: &mut World, width: u32, height: u32) -> Result<Image, String> {
        self.capture_with(world, (width, height), true)
    }

    /// The same for the next picture of a film. What mirrors show follows from one picture to the
    /// next, as in a game, instead of being drawn from all sides for each.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn capture_next(&mut self, world: &mut World, size: (u32, u32)) -> Result<Image, String> {
        self.capture_with(world, size, self.around.is_none())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn capture_with(
        &mut self,
        world: &mut World,
        (width, height): (u32, u32),
        all_around: bool,
    ) -> Result<Image, String> {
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
        if all_around && self.mirrors_for.is_some() && !self.waiting {
            // A game has its surroundings after some pictures.
            self.draw_around(world, None, true);
            self.render_from(world, &view, (width, height), None);
        }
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
        let mut rgba = Vec::with_capacity(width as usize * 4 * height as usize);
        for line in data.chunks(row as usize) {
            rgba.extend_from_slice(&line[..width as usize * 4]);
        }
        Ok(Image {
            width,
            height,
            rgba,
            nearest: false,
        })
    }
}
