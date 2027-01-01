//! A window that is drawn into.

use super::*;

/// The format for a window, out of those that it can show. Wayland also offers
/// ones with 10 or 16 bits per color, and can name them first. Their colors
/// would look pale, and [`Renderer::read`] needs four bytes per pixel.
pub(super) fn window_format(
    offered: &[wgpu::TextureFormat],
    srgb: bool,
) -> Option<wgpu::TextureFormat> {
    use wgpu::TextureFormat::{Bgra8Unorm, Rgba8Unorm};
    let usual = |format: &&wgpu::TextureFormat| {
        matches!(format.remove_srgb_suffix(), Bgra8Unorm | Rgba8Unorm)
    };
    let mut usual = offered.iter().filter(usual);
    let first = usual.clone().next();
    usual
        .find(|format| format.is_srgb() == srgb)
        .or(first)
        .copied()
}

/// A picture of the window that is not shown yet.
struct Next {
    frame: wgpu::SurfaceTexture,
    view: wgpu::TextureView,
    /// The surface no longer fits the window well.
    stale: bool,
}

/// A picture of a game that only needs the renderer and the window's surface any more.
pub struct Ready {
    rest: frame::Rest,
    next: Next,
}

/// The window's drawable area.
pub struct WindowSurface {
    pub(super) surface: wgpu::Surface<'static>,
    pub(super) config: wgpu::SurfaceConfiguration,
    /// The configuration changed since the surface got it.
    changed: bool,
}

impl WindowSurface {
    /// `srgb` lets the graphics card convert linear colors when it can. Turn it
    /// off to mix the engine's picture with tools that write sRGB themselves.
    pub async fn open(
        window: Arc<winit::window::Window>,
        srgb: bool,
    ) -> Result<(Renderer, Self), String> {
        let size = window.inner_size();
        #[cfg(target_arch = "wasm32")]
        let backends = wgpu::Backends::all();
        #[cfg(not(target_arch = "wasm32"))]
        let backends = crate::starting::allowed();
        let instance = open_instance(backends).await;
        let surface = instance
            .create_surface(window)
            .map_err(|error| error.to_string())?;
        let adapter = find_adapter(&instance, Some(&surface)).await?;
        #[cfg(not(target_arch = "wasm32"))]
        crate::starting::note(&format!("graphics: {:?}", adapter.get_info()));
        let opened = open_device(&adapter, true).await?;
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("this graphics card cannot draw to the window")?;
        let formats = surface.get_capabilities(&adapter).formats;
        if let Some(format) = window_format(&formats, srgb) {
            config.format = format;
        }
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&opened.device, &config);
        let renderer = Renderer::new(&adapter, opened, config.format);
        let window = Self {
            surface,
            config,
            changed: false,
        };
        Ok((renderer, window))
    }

    /// Whether pictures are shown at once instead of waiting for the display. Has no effect
    /// in a browser, and where the graphics card only offers the other.
    pub fn set_free(&mut self, free: bool) {
        let mode = match free && cfg!(not(target_arch = "wasm32")) {
            true => wgpu::PresentMode::AutoNoVsync,
            false => wgpu::PresentMode::AutoVsync,
        };
        self.changed |= mode != self.config.present_mode;
        self.config.present_mode = mode;
    }

    /// Gets the next picture, lets `paint` fill it, and shows it. Skips the
    /// frame when the window cannot show anything. When [`Renderer::is_lost`]
    /// says so, drop both and open the window's surface again.
    pub fn draw(
        &mut self,
        renderer: &mut Renderer,
        (width, height): (u32, u32),
        paint: impl FnOnce(&mut Renderer, &wgpu::TextureView),
    ) {
        if !self.is_ready(renderer, (width, height)) {
            return;
        }
        let lost = renderer.lost.clone();
        if let Some(frame) = self.next(&renderer.device, &lost) {
            paint(renderer, &frame.view);
            self.show(renderer, frame);
        }
    }

    /// The same for what the cameras of a world see. While a browser still translates
    /// what that needs, the page keeps showing the last picture.
    ///
    /// This does what needs the world, and waits until the window can show another picture.
    /// Give the result to [`Self::finish`], on whatever thread. It has to be done before the
    /// next picture begins.
    pub fn begin(
        &mut self,
        renderer: &mut Renderer,
        world: &mut World,
        size: (u32, u32),
    ) -> Option<Ready> {
        if !self.is_ready(renderer, size) {
            return None;
        }
        let lost = renderer.lost.clone();
        let mut next = None;
        let mut target = |device: &wgpu::Device| {
            next = self.next(device, &lost);
            next.as_ref().map(|next| next.view.clone())
        };
        let rest = renderer.begin_game(world, &mut target, size)?;
        Some(Ready { rest, next: next? })
    }

    /// Draws a picture that was begun, and shows it.
    pub fn finish(&mut self, renderer: &mut Renderer, ready: Ready) {
        renderer.go_on_with(ready.rest);
        self.show(renderer, ready.next);
    }

    /// Fits the surface to the window. False if the graphics card is gone.
    fn is_ready(&mut self, renderer: &mut Renderer, (width, height): (u32, u32)) -> bool {
        #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
        lose_on_wish(renderer);
        if renderer.is_lost() {
            return false;
        }
        if (self.config.width, self.config.height) != (width, height) {
            self.config.width = width;
            self.config.height = height;
            self.changed = true;
        }
        if std::mem::take(&mut self.changed) {
            self.surface.configure(&renderer.device, &self.config);
        }
        true
    }

    /// The next picture of the window, if it can show one now.
    fn next(&self, device: &wgpu::Device, lost: &AtomicBool) -> Option<Next> {
        use wgpu::CurrentSurfaceTexture as Current;
        let (frame, stale) = match self.surface.get_current_texture() {
            Current::Success(frame) => (frame, false),
            Current::Suboptimal(frame) => (frame, true),
            Current::Outdated | Current::Lost => {
                self.surface.configure(device, &self.config);
                return None;
            }
            Current::Timeout | Current::Occluded => return None,
            Current::Validation => {
                if !lost.load(Ordering::Relaxed) {
                    log::error!("the window surface is not valid");
                }
                return None;
            }
        };
        let view = frame.texture.create_view(&Default::default());
        Some(Next { frame, view, stale })
    }

    fn show(&self, renderer: &Renderer, next: Next) {
        if renderer.is_lost() {
            return;
        }
        renderer.queue.present(next.frame);
        #[cfg(not(target_arch = "wasm32"))]
        crate::starting::shown();
        if next.stale {
            self.surface.configure(&renderer.device, &self.config);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_get_a_format_with_four_bytes_per_pixel() {
        use wgpu::TextureFormat::*;
        // What Hyprland offers on an Intel card.
        let wayland = [
            Bgra8UnormSrgb,
            Rgba8UnormSrgb,
            Rgba16Float,
            Rgba16Unorm,
            Rgb10a2Unorm,
            Bgra8Unorm,
            Rgba8Unorm,
        ];
        assert_eq!(window_format(&wayland, false), Some(Bgra8Unorm));
        assert_eq!(window_format(&wayland, true), Some(Bgra8UnormSrgb));
        let few = [Rgba16Float, Rgba8UnormSrgb];
        assert_eq!(window_format(&few, false), Some(Rgba8UnormSrgb));
        assert_eq!(window_format(&[Rgba16Float], false), None);
    }
}
