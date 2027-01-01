//! The picture of the sky, and light that bounces.

use super::*;

/// Bounced light of the place that the camera is at. See [`BouncedLight`].
pub(super) struct Bounce {
    /// The grid that is on the card, and its version.
    pub(super) source: Option<(u32, u64)>,
    pub(super) view: wgpu::TextureView,
    /// Its lowest corner, and how strong it is.
    pub(super) low: Vec4,
    /// One by its size, and how far a surface looks into the open, in meters.
    pub(super) size: Vec4,
}

/// Of how many skies the light is remembered. One that is painted anew all the time
/// is a new one each time.
const SKIES_KNOWN: usize = 8;

/// The picture of the sky, and the light that comes from it.
pub(super) struct SkyImage {
    /// The image and its version.
    pub(super) source: Option<(u32, u64)>,
    /// It is only mirrored, and the sky has its colors.
    pub(super) is_mirror: bool,
    pub(super) view: wgpu::TextureView,
    /// Which image that is, and its token. It stays while something without a sky is drawn, such as a
    /// small picture for the interface, or everything would be bound anew each time.
    pub(super) bound: Option<(u32, u64, u64)>,
    /// The light from above and around, of the images shown lately.
    pub(super) known: HashMap<(u32, u64), (Vec3, Vec3)>,
    pub(super) above: Vec3,
    pub(super) around: Vec3,
}

/// The light from a part of a picture of the sky, between two heights from 0 at
/// the top to 1 at the bottom.
pub(super) fn average(image: &Image, from: f32, to: f32) -> Vec3 {
    let row = |part: f32| (part * image.height as f32) as u32;
    let rows = row(from)..row(to).max(row(from) + 1).min(image.height);
    // A few thousand looks are enough.
    let (across, down) = ((image.width / 128).max(1), (image.height / 128).max(1));
    let (mut sum, mut count) = (Vec3::ZERO, 0.0);
    for y in rows.step_by(down as usize) {
        for x in (0..image.width).step_by(across as usize) {
            let at = (y * image.width + x) as usize * 4;
            let [r, g, b] = [0, 1, 2].map(|c| image.rgba[at + c] as f32 / 255.0);
            // As `sky_picture` in the shader does it.
            let light = srgb(r, g, b).truncate().to_array().map(|y| {
                let (a, b) = (2.51 - 2.43 * y, 0.03 - 0.59 * y);
                ((b * b + 0.56 * a * y).sqrt() - b) / (1.6 * a)
            });
            sum += Vec3::from(light).min(Vec3::splat(3.0));
            count += 1.0;
        }
    }
    sum / f32::max(count, 1.0)
}

impl Renderer {
    /// Sends the picture of the sky, if there is one and it is new.
    pub(super) fn prepare_sky(&mut self, world: &World) {
        let name = &world.resource::<Environment>().skybox.image;
        let images = world.resource::<Assets<Image>>();
        let plain = world.get_resource::<PlainLight>();
        let mirrored = match plain.and_then(|plain| plain.mirrored).map(|it| it.picture) {
            Some(MirroredPicture::Image(image, _)) if name.is_empty() => Some(image),
            _ => None,
        };
        let wanted = (!name.is_empty())
            .then(|| images.find(name))
            .flatten()
            .or(mirrored)
            .and_then(|handle| {
                let (image, version) = images.versioned(handle.index)?;
                (image.width > 0 && image.height > 0).then_some((handle.index, version, image))
            });
        let source = wanted.map(|(index, version, _)| (index, version));
        if source == self.sky.source {
            return;
        }
        if source.is_none() {
            // Nothing reads the picture then, see `sky_more`.
            self.sky.source = None;
            return;
        }
        // The old sky stays until the new one is there.
        let index = source.map(|(index, _)| index);
        let Some(token) = self.prepare_image(world, index, Purpose::Picture) else {
            return;
        };
        self.sky.source = source;
        self.sky.is_mirror = mirrored.is_some();
        if let (Some(key), Some((_, _, image))) = (source, wanted) {
            if self.sky.known.len() >= SKIES_KNOWN && !self.sky.known.contains_key(&key) {
                self.sky.known.clear();
            }
            let light = || (average(image, 0.0, 0.4), average(image, 0.42, 0.5));
            (self.sky.above, self.sky.around) = *self.sky.known.entry(key).or_insert_with(light);
        }
        let bound = source.map(|(index, version)| (index, version, token));
        if self.sky.bound == bound {
            return;
        }
        self.sky.bound = bound;
        self.sky.view = self.white.clone();
        if let Some((index, ..)) = wanted {
            if let Some(sent) = self.images.get(&(index, Purpose::Picture)) {
                self.sky.view = sent.view.clone();
            }
        }
        self.renew_groups();
        self.forget_around_slot();
    }

    /// Sends the bounced light around the camera, if it is another one than before.
    pub(super) fn prepare_bounce(&mut self, world: &mut World, eye: Option<&Eye>) {
        let mut cameras = world.query::<(&Camera, &GlobalTransform)>();
        let camera = cameras.iter(world).min_by_key(|(camera, _)| camera.order);
        let place = match (eye, camera) {
            (Some(eye), _) => eye.transform.w_axis.truncate(),
            (None, Some((_, place))) => place.0.w_axis.truncate(),
            (None, None) => Vec3::ZERO,
        };
        let mut all = world.query::<(&BouncedLight, &GlobalTransform)>();
        let grids = world.resource::<Assets<LightGrid>>();
        let nearest = all
            .iter(world)
            .filter(|(light, _)| light.strength > 0.0)
            .filter_map(|(light, at)| {
                let handle = light.grid?;
                let (grid, version) = grids.versioned(handle.index)?;
                let middle = at.0.w_axis.truncate();
                let outside = ((place - middle).abs() - light.size * 0.5).max(Vec3::ZERO);
                let rank = (outside.length(), light.size.element_product());
                (!grid.is_empty()).then_some((rank, handle.index, version, grid, middle, light))
            })
            .min_by(|a, b| a.0 .0.total_cmp(&b.0 .0).then(a.0 .1.total_cmp(&b.0 .1)));
        let Some((_, index, version, grid, middle, light)) = nearest else {
            self.bounce.low = Vec4::ZERO;
            return;
        };
        // It goes along with its object, such as a ship.
        let low = middle - grid.size() * 0.5;
        self.bounce.low = low.extend(light.strength);
        self.bounce.size = grid.size().recip().extend(grid.outwards());
        if self.bounce.source != Some((index, version)) {
            self.bounce.source = Some((index, version));
            self.bounce.view = grid.send(&self.device, &self.queue);
            self.renew_groups();
            self.forget_around_slot();
        }
    }
}
