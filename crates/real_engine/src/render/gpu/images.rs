//! Images on the graphics card, sent bit by bit.

use super::*;

pub(super) const RESIZED_PER_FRAME: u32 = 1024 * 1024;

pub(super) struct GpuImage {
    pub(super) version: u64,
    /// How many times it was halved to save memory.
    pub(super) steps: u32,
    pub(super) view: wgpu::TextureView,
    pub(super) nearest: bool,
    pub(super) held: Held,
    /// How often it was replaced by another version, and when the last time.
    pub(super) changes: u32,
    pub(super) changed: web_time::Instant,
}

/// How the graphics card holds an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Held {
    /// As it is, for now.
    Exact,
    /// In blocks, see [`super::blocks`].
    Packed,
    /// As it is for good, because blocks would do it harm.
    AlwaysExact,
}

impl GpuImage {
    /// Changes with everything that materials have to hear of.
    pub(super) fn token(&self) -> u64 {
        (self.version * 8 + self.steps as u64) * 2 + (self.held == Held::Packed) as u64
    }
}

impl Renderer {
    pub(in crate::render) fn forget_image(&mut self, index: u32) {
        self.images.retain(|(image, _), _| *image != index);
    }

    /// Goes on with what is on its way to the graphics card, and with what the
    /// game wants to have there before it shows it.
    pub(super) fn go_on_loading(&mut self, world: &mut World) {
        let Some(arriving) = &mut self.arriving else {
            return;
        };
        for arrived in arriving.go_on(&self.device, &self.queue) {
            match arrived {
                Arrived::Mesh {
                    number,
                    version,
                    sorted,
                } => self.send_mesh(number, version, sorted),
                Arrived::Image {
                    key,
                    version,
                    steps,
                    nearest,
                    view,
                    again: false,
                } => {
                    let image = GpuImage {
                        version,
                        steps,
                        view,
                        nearest,
                        held: Held::Exact,
                        changes: 0,
                        changed: web_time::Instant::now(),
                    };
                    self.images.insert(key, image);
                }
                Arrived::Image {
                    key,
                    version,
                    steps,
                    view,
                    ..
                } => {
                    // It may have changed in the meantime.
                    let same =
                        |image: &&mut GpuImage| (image.version, image.steps) == (version, steps);
                    if let Some(image) = self.images.get_mut(&key).filter(same) {
                        (image.view, image.held) = (view, Held::Packed);
                    }
                }
                Arrived::StaysExact { key, version } => {
                    if let Some(image) = self.images.get_mut(&key) {
                        if image.version == version {
                            image.held = Held::AlwaysExact;
                        }
                    }
                }
            }
        }
        let Some(mut uploads) = world.get_resource_mut::<Uploads>() else {
            return;
        };
        let wanted = std::mem::take(&mut uploads.wanted);
        let there: Vec<Upload> = wanted
            .iter()
            .copied()
            .filter(|upload| self.bring(world, *upload))
            .collect();
        let mut uploads = world.resource_mut::<Uploads>();
        uploads.there.extend(there);
    }

    /// Gives whether it is there, or never will be.
    pub(super) fn bring(&mut self, world: &World, upload: Upload) -> bool {
        let is_broken = |renderer: &Self, key| {
            let arriving = renderer.arriving.as_ref();
            arriving.is_some_and(|arriving| arriving.is_broken(key))
        };
        let images = world.resource::<Assets<Image>>();
        let is_empty = |image: Handle<Image>| images.get(image).is_none_or(Image::is_empty);
        match upload {
            Upload::Mesh(mesh) => {
                self.prepare_mesh(world, mesh.index);
                let mesh_is_empty = world
                    .resource::<Assets<Mesh>>()
                    .get(mesh)
                    .is_none_or(|mesh| mesh.indices.is_empty());
                mesh_is_empty
                    || self.meshes.contains_key(&mesh.index)
                    || is_broken(self, Key::Mesh(mesh.index))
            }
            Upload::Material(material) => {
                self.prepare_material(world, material.index, None);
                let known = world.resource::<Assets<Material>>().get(material);
                self.materials.contains_key(&material.index)
                    || known.is_none_or(|known| {
                        let shader = known.shader.filter(|_| known.surface.takes_shader());
                        let shader = shader
                            .and_then(|shader| world.resource::<Assets<Shader>>().get(shader))
                            .filter(|shader| shader.problem.is_none());
                        images_of(known, shader)
                            .into_iter()
                            .any(|(image, purpose)| {
                                image.is_some_and(|image| {
                                    is_empty(image)
                                        || is_broken(self, Key::Image(image.index, purpose))
                                })
                            })
                    })
            }
            Upload::Picture(image) => {
                let there = self.prepare_image(world, Some(image.index), Purpose::Picture);
                there.is_some()
                    || is_empty(image)
                    || is_broken(self, Key::Image(image.index, Purpose::Picture))
            }
        }
    }

    /// Sends an image if it is new and gives its version, or nothing while it
    /// is on its way.
    pub(super) fn prepare_image(
        &mut self,
        world: &World,
        index: Option<u32>,
        purpose: Purpose,
    ) -> Option<u64> {
        let Some(index) = index else {
            return Some(0);
        };
        let Some((image, version)) = world.resource::<Assets<Image>>().shared(index) else {
            return Some(0);
        };
        let key = (index, purpose);
        if let Some(picture) = self.pictures.get(&index) {
            // A camera draws it.
            let sent = self.images.get(&key).map(|image| image.version);
            if sent != Some(picture.version) {
                let image = GpuImage {
                    version: picture.version,
                    steps: 0,
                    view: picture.view.clone(),
                    nearest: image.nearest,
                    held: Held::AlwaysExact,
                    changes: 0,
                    changed: web_time::Instant::now(),
                };
                self.images.insert(key, image);
            }
            return Some(picture.version);
        }
        if image.is_empty() {
            return None;
        }
        let mut steps = quality_of(world).texture_steps();
        if purpose == Purpose::Picture
            || image.nearest
            || image.width.min(image.height) <= super::texture::SMALLEST
        {
            steps = 0;
        }
        let limit = self.largest_image;
        let known = self.images.get(&key);
        let changes = known.map_or(0, |known| {
            // Only then it asks for the time: browsers take long to say it, and this
            // runs for every image of every picture.
            let is_long_ago = || known.changed.elapsed().as_secs_f32() > FORGOTTEN_AFTER;
            match known.version != version {
                true if is_long_ago() => 1,
                true => known.changes + 1,
                false => known.changes,
            }
        });
        let allowed = world
            .get_resource::<ImageCompression>()
            .is_none_or(|compression| compression.allows(index));
        let family = self
            .family
            .filter(|_| allowed && changes < MOST_CHANGES && suits(&image, purpose, steps, limit));
        // In a window, images are shown as they are first, because blocks take
        // time that nobody should wait for.
        let packs_later = self.arriving.is_some() || world.contains_resource::<Uploads>();
        if let Some(known) = known.filter(|known| known.version == version) {
            let fits = match known.held {
                Held::Packed => family.is_some(),
                Held::Exact => family.is_none() || packs_later,
                Held::AlwaysExact => true,
            };
            if fits && known.steps == steps {
                let token = known.token();
                // Whether it stays as it is asks for the time, so that comes last.
                let may_pack = known.held == Held::Exact && family.is_some();
                if may_pack
                    && (known.changes == 0 || known.changed.elapsed().as_secs_f32() > STILL_FOR)
                {
                    if let (Some(family), Some(arriving)) = (family, &mut self.arriving) {
                        arriving.pack_later(Key::Image(index, purpose), version, || Work::Image {
                            nearest: image.nearest,
                            levels: Box::new({
                                let mut levels = Levels::new(image, purpose, steps, limit);
                                levels.pack(family);
                                levels
                            }),
                            steps,
                            again: true,
                        });
                    }
                }
                return Some(token);
            }
            // Another size of the same image can wait, so that a change of
            // quality does not stop the game: one large image per picture.
            if self.resized >= RESIZED_PER_FRAME {
                return Some(known.token());
            }
            self.resized += image.width * image.height;
        }
        if let (None, Some(arriving)) = (known, &mut self.arriving) {
            let key = Key::Image(index, purpose);
            if !arriving.is_small(key, image.rgba.len()) {
                arriving.add(key, version, || Work::Image {
                    nearest: image.nearest,
                    levels: Box::new(Levels::new(image, purpose, steps, limit)),
                    steps,
                    again: false,
                });
                return None;
            }
        }
        let nearest = image.nearest;
        let now = family.filter(|_| !packs_later);
        let (view, is_packed) = upload(&self.device, &self.queue, image, purpose, steps, now);
        let sent = GpuImage {
            version,
            steps,
            view,
            nearest,
            held: match (is_packed, now) {
                (true, _) => Held::Packed,
                // It was tried.
                (false, Some(_)) => Held::AlwaysExact,
                (false, None) => Held::Exact,
            },
            changes,
            changed: web_time::Instant::now(),
        };
        // Another size is something new for the materials that use it.
        let token = sent.token();
        self.images.insert(key, sent);
        Some(token)
    }

    pub(super) fn image_of(&self, (index, purpose): (Option<u32>, Purpose)) -> Option<&GpuImage> {
        self.images.get(&(index?, purpose))
    }
}
