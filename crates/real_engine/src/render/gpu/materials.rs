//! Materials, sprites and tiles: their numbers and images for the shaders.

use super::*;

/// An image that was replaced this often is one that scripts draw into, and is
/// not put into blocks any more.
pub(super) const MOST_CHANGES: u32 = 3;
/// After so many seconds without a change, counting starts anew: another
/// project in the editor also changes all images.
pub(super) const FORGOTTEN_AFTER: f32 = 5.0;

pub(super) struct GpuMaterial {
    /// Of the material, its images and its shader file.
    pub(super) versions: [u64; 8],
    pub(super) group: wgpu::BindGroup,
    pub(super) own: Own,
    /// What its shader file reads.
    pub(super) inputs: Option<OwnInputs>,
    /// The material without its numbers, if a program reads those. Often only
    /// they change, from picture to picture.
    pub(super) besides: Option<Box<Material>>,
    /// Its color and other numbers, with what else its group was made from.
    pub(super) uniform: Option<(wgpu::Buffer, MadeFrom)>,
}

/// What the bind group of a material was made from besides its numbers. While that stays, other numbers are written
/// into the same buffer, because things often fade or change their color in every picture.
#[derive(PartialEq)]
pub(super) struct MadeFrom {
    surface: Surface,
    images: [(Option<u32>, Purpose); 6],
    shader: Option<Handle<Shader>>,
}

impl GpuMaterial {
    pub(super) fn new(versions: [u64; 8], group: wgpu::BindGroup) -> Self {
        Self {
            versions,
            group,
            own: Own::None,
            inputs: None,
            besides: None,
            uniform: None,
        }
    }
}

/// What the shader file of a material reads.
pub(super) struct OwnInputs {
    pub(super) material: wgpu::Buffer,
    pub(super) images: [wgpu::TextureView; 6],
    pub(super) sampler: wgpu::Sampler,
    /// Shows what is behind it.
    pub(super) looks_behind: bool,
    /// Its roughness can be anything.
    pub(super) sets_roughness: bool,
    /// The first has the values of the material itself. The others are for
    /// objects with values of their own, in this picture.
    pub(super) variants: Vec<Variant>,
    pub(super) used: usize,
    /// Objects with the same values share one, so they are drawn together.
    pub(super) by_values: HashMap<Vec<u32>, u32>,
}

/// A material with one set of values for its shader file.
pub(super) struct Variant {
    pub(super) values: Vec<Vec4>,
    pub(super) buffer: wgpu::Buffer,
    pub(super) group: wgpu::BindGroup,
}

/// The quality in use. Worlds made without an app have none, and get the
/// usual one.
impl OwnInputs {
    /// Gives a variant its values.
    pub(super) fn set(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        variant: usize,
        values: Vec<Vec4>,
    ) {
        if let Some(known) = self.variants.get_mut(variant) {
            if known.values != values {
                queue.write_buffer(&known.buffer, 0, bytemuck::cast_slice(&values));
                known.values = values;
            }
            return;
        }
        let buffer = device.create_filled_buffer(&wgpu::util::BufferInitDescriptor {
            label: Some("values of a shader file"),
            contents: bytemuck::cast_slice(&values),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let mut entries = vec![
            wgpu::BindGroupEntry {
                binding: 0,
                resource: self.material.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(&self.sampler),
            },
            wgpu::BindGroupEntry {
                binding: 9,
                resource: buffer.as_entire_binding(),
            },
        ];
        let images = self.images.iter().zip([1, 3, 4, 5, 6, 7]);
        entries.extend(images.map(|(image, binding)| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(image),
        }));
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("material with its own shader"),
            layout,
            entries: &entries,
        });
        self.variants.push(Variant {
            values,
            buffer,
            group,
        });
    }
}

/// Whether two materials only differ in what they give to a program.
pub(super) fn same_besides_numbers(one: &Material, other: &Material) -> bool {
    one.color == other.color
        && one.color2 == other.color2
        && one.emissive == other.emissive
        && one.params == other.params
        && one.extra == other.extra
        && one.outline == other.outline
        && (one.uv, one.uv_slant) == (other.uv, other.uv_slant)
        && one.bump_scale == other.bump_scale
        && one.anisotropy == other.anisotropy
        && (one.fur, one.fur_texture) == (other.fur, other.fur_texture)
        && one.depth_offset == other.depth_offset
        && one.cuts == other.cuts
        && one.views == other.views
        && one.texture == other.texture
        && one.normal_texture == other.normal_texture
        && one.surface_texture == other.surface_texture
        && one.emissive_texture == other.emissive_texture
        && one.covers == other.covers
        && one.stencil == other.stencil
        && one.plain_shadow == other.plain_shadow
        && one.no_shadows == other.no_shadows
        && one.no_fog == other.no_fog
        && one.images == other.images
        && one.surface == other.surface
        && one.transparency == other.transparency
        && (one.unlit, one.tone_mapped, one.on_top, one.adds)
            == (other.unlit, other.tone_mapped, other.on_top, other.adds)
}

/// The images of a material and what they are for: color, normals, surface,
/// glow, and height or the two that a shader file names.
pub(super) fn images_of(
    material: &Material,
    shader: Option<&Shader>,
) -> [(Option<Handle<Image>>, Purpose); 6] {
    let named = |at: usize| {
        let Some(image) = shader.and_then(|shader| shader.images.get(at)) else {
            return (None, Purpose::Data);
        };
        let purpose = match image.data {
            true => Purpose::Data,
            false => Purpose::Color,
        };
        (material.images.get(&image.name).copied(), purpose)
    };
    if let Some(whole) = shader.and_then(|shader| shader.whole.as_ref()) {
        let usual = [
            (material.texture, Purpose::Color),
            (material.normal_texture, Purpose::Normals),
            (material.surface_texture, Purpose::Data),
            (material.emissive_texture, Purpose::Color),
        ];
        return std::array::from_fn(|at| {
            match whole.images.iter().find(|(place, ..)| *place == at) {
                Some((_, name, data)) => {
                    let purpose = match data {
                        true => Purpose::Data,
                        false => Purpose::Color,
                    };
                    (material.images.get(name).copied(), purpose)
                }
                None => usual.get(at).copied().unwrap_or((None, Purpose::Data)),
            }
        });
    }
    // Ground and rock keep more in this image than directions.
    // So do pictures from all around, where alpha is the depth.
    let normals = match material.surface {
        _ if material.views.is_some() => Purpose::Depth,
        Surface::Lit | Surface::Toon => Purpose::Normals,
        _ => Purpose::Data,
    };
    [
        (material.texture, Purpose::Color),
        (material.normal_texture, normals),
        (material.surface_texture, Purpose::Data),
        (material.emissive_texture, Purpose::Color),
        match shader {
            Some(_) => named(0),
            None if material.has_fur() && material.fur_texture.is_some() => {
                (material.fur_texture, Purpose::Data)
            }
            None => (material.height_texture, Purpose::Data),
        },
        named(1),
    ]
}

impl Renderer {
    /// Sends a material if it is new. Returns the [`Variant`] of it that has
    /// these values for its shader file.
    pub(super) fn prepare_material(
        &mut self,
        world: &World,
        index: u32,
        values: Option<&ShaderValues>,
    ) -> u32 {
        let materials = world.resource::<Assets<Material>>();
        let Some((material, version)) = materials.versioned(index) else {
            return 0;
        };
        let own = learn(&mut self.pipelines, &self.device, world, material);
        let shaders = world.resource::<Assets<Shader>>();
        let shader = match (own, material.shader) {
            (Own::Shader { .. }, Some(handle)) => shaders.versioned(handle.index),
            _ => None,
        };
        let changed = self.prepare_images_of(world, index, (material, version), shader, own);
        let (Some((shader, _)), Some(material_of_gpu)) = (shader, self.materials.get_mut(&index))
        else {
            return 0;
        };
        let Some(inputs) = &mut material_of_gpu.inputs else {
            return 0;
        };
        if changed {
            let packed = shader.pack(material, None);
            inputs.set(&self.device, &self.queue, &self.layouts.own, 0, packed);
        }
        let Some(values) = values.filter(|values| !values.0.is_empty()) else {
            return 0;
        };
        let packed = shader.pack(material, Some(values));
        if packed == inputs.variants[0].values {
            return 0;
        }
        let key = bytemuck::cast_slice(&packed).to_vec();
        if let Some(&known) = inputs.by_values.get(&key) {
            return known;
        }
        let variant = inputs.used;
        inputs.used += 1;
        inputs.by_values.insert(key, variant as u32);
        inputs.set(
            &self.device,
            &self.queue,
            &self.layouts.own,
            variant,
            packed,
        );
        variant as u32
    }

    /// Whether anything had to be sent.
    pub(super) fn prepare_images_of(
        &mut self,
        world: &World,
        index: u32,
        (material, version): (&Material, u64),
        shader: Option<(&Shader, u64)>,
        own: Own,
    ) -> bool {
        let images = images_of(material, shader.map(|(shader, _)| shader))
            .map(|(image, purpose)| (image.map(|image| image.index), purpose));
        // All of them at once, so that they arrive together.
        let known = images.map(|(image, purpose)| self.prepare_image(world, image, purpose));
        let [Some(a), Some(b), Some(c), Some(d), Some(e), Some(f)] = known else {
            return false;
        };
        let of_shader = shader.map_or(0, |(_, version)| version);
        let versions = [version, a, b, c, d, e, f, of_shader];
        if let Some(known) = self.materials.get_mut(&index) {
            if known.versions == versions {
                known.own = own;
                return false;
            }
            let besides = known.besides.as_deref();
            if known.versions[1..] == versions[1..]
                && besides.is_some_and(|before| same_besides_numbers(before, material))
            {
                known.versions = versions;
                known.own = own;
                return true;
            }
        }
        let (cutout, blend) = match material.transparency {
            // What shows through everything is blended, so its alpha has to be its own.
            Transparency::None => (0.0, material.on_top as u32 as f32),
            // Zero would mean that there is no limit.
            Transparency::Cutout(limit) => (limit.max(0.001), 0.0),
            Transparency::Blend => (0.0, 1.0),
        };
        let mut params = material.params;
        if material.surface == Surface::Grass && material.texture.is_none() {
            // Without a picture of the ground there is no color to take from it.
            params.w = 0.0;
        }
        let mut extra = material.extra;
        if material.surface == Surface::Lit {
            let hairy = material.has_fur() && material.fur_texture.is_some();
            let deep = shader.is_none() && material.height_texture.is_some() && !hairy;
            extra.z = deep as u32 as f32;
            extra.w = material.normal_texture.is_some() as u32 as f32;
        }
        let sway = match material.surface {
            Surface::Lit | Surface::Toon => material.color2.w,
            Surface::Ground => material.color2.w.min(0.0),
            _ => 0.0,
        };
        let cut = &material.cuts[..material.cuts.len().min(Material::MOST_CUTS)];
        let cut = if material.is_cut() { cut } else { &[] };
        let mut cuts = [Vec4::ZERO; Material::MOST_CUTS];
        cuts[..cut.len()].copy_from_slice(cut);
        // Below zero, it is no number of planes but says what is in their place.
        let mut count = cut.len() as f32;
        if let Some(views) = material.views {
            cuts[..views.len()].copy_from_slice(&views);
            count = -1.0;
        }
        let uniform = MaterialUniform {
            color: material.color,
            color2: material.color2,
            emissive: material.emissive.extend(sway),
            params,
            extra,
            options: Vec4::new(
                cutout,
                match (material.unlit, material.tone_mapped) {
                    (false, _) => 0.0,
                    (true, false) => 1.0,
                    (true, true) => 2.0,
                },
                blend,
                material.texture.is_some() as u32 as f32,
            ),
            outline: material.outline,
            uv: material.uv,
            slant: material.uv_slant.extend(count).extend(
                match (material.no_fog && material.unlit, material.no_shadows) {
                    (true, _) => 2.0,
                    (_, shaded) => f32::from(u8::from(shaded)),
                },
            ),
            cuts,
            bumps: material
                .bump_scale
                .extend(material.anisotropy)
                .extend(material.fur.strands.max(0.0)),
            fur: match material.has_fur() {
                // The images of a shader file take the place of the one for hairs.
                true => material
                    .fur
                    .numbers(shader.is_none() && material.fur_texture.is_some()),
                false => [Vec4::ZERO; 4],
            },
        };
        let has_numbers = shader.is_some_and(|(shader, _)| shader.whole.is_some());
        let besides = has_numbers.then(|| {
            Box::new(Material {
                numbers: Vec::new(),
                ..material.clone()
            })
        });
        let from = MadeFrom {
            surface: material.surface,
            images,
            shader: shader.and(material.shader),
        };
        if let Some(known) = self.materials.get_mut(&index) {
            let same = known.uniform.as_ref().filter(|(_, was)| *was == from);
            if let (true, Some((buffer, _))) = (known.versions[1..] == versions[1..], same) {
                let bytes = bytemuck::bytes_of(&uniform);
                self.queue.write_buffer(buffer, 0, bytes);
                known.versions = versions;
                (known.own, known.besides) = (own, besides);
                return true;
            }
        }
        let buffer = self.make_uniform(uniform);
        let kept = Some((buffer.clone(), from));
        let [a, b, c, d, e, _] = images;
        let group = match material.surface {
            Surface::Terrain => self.make_terrain_group(&buffer, [a, b, c, d, e]),
            Surface::Rock | Surface::Melt => self.make_melt_group(&buffer, [a, b, c, d]),
            _ => self.make_material_group(&buffer, [a, b, c, d, e]),
        };
        let inputs = shader.map(|(shader, _)| {
            let first = self.image_of(images[0]);
            let mut at = 0;
            let views = images.map(|image| {
                let usual = match at {
                    1 => &self.even,
                    // Even too, if it is one with directions in it.
                    4.. if image.1 == Purpose::Data => &self.even,
                    _ => &self.white,
                };
                at += 1;
                self.image_of(image)
                    .map_or(usual, |image| &image.view)
                    .clone()
            });
            OwnInputs {
                material: buffer,
                images: views,
                sampler: self.sampler_for(first).clone(),
                looks_behind: shader.looks_behind,
                sets_roughness: shader.sets_roughness,
                variants: Vec::new(),
                used: 1,
                by_values: HashMap::new(),
            }
        });
        let mut made = GpuMaterial::new(versions, group);
        (made.own, made.inputs) = (own, inputs);
        (made.besides, made.uniform) = (besides, kept);
        self.materials.insert(index, made);
        true
    }

    pub(super) fn prepare_sprite(&mut self, world: &World, image: Option<u32>) {
        let normals = image.and_then(|image| world.get_resource::<NormalImages>()?.of(image));
        let Some(version) = self.prepare_image(world, image, Purpose::Picture) else {
            return;
        };
        // Until they are there, it is lit as if it was flat.
        let bumps = self.prepare_image(world, normals, Purpose::Normals);
        let normals = normals.filter(|_| bumps.is_some());
        let bumps = bumps.unwrap_or(0);
        let versions = [
            version,
            bumps,
            normals.map_or(0, |index| index as u64 + 1),
            0,
            0,
            0,
            0,
            0,
        ];
        if self.sprites.get(&image).map(|m| m.versions) == Some(versions) {
            return;
        }
        let mut images = [(None, Purpose::Data); 5];
        images[0] = (image, Purpose::Picture);
        images[1] = (normals, Purpose::Normals);
        let hard = self
            .images
            .get(&(image.unwrap_or(u32::MAX), Purpose::Picture));
        let hard = hard.is_some_and(|image| image.nearest);
        let uniform = MaterialUniform {
            options: Vec4::new(
                normals.is_some() as u32 as f32,
                hard as u32 as f32,
                0.0,
                0.0,
            ),
            ..MaterialUniform::zeroed()
        };
        let group = self.make_material_group(&self.make_uniform(uniform), images);
        self.sprites
            .insert(image, GpuMaterial::new(versions, group));
    }

    pub(super) fn prepare_tiles(&mut self, world: &World, block: &TileBlock) {
        let (pictures, cells) = (block.pictures.index, block.cells.index);
        let normals = world.get_resource::<NormalImages>();
        let normals = normals.and_then(|normals| normals.of(pictures));
        let known = [
            (Some(pictures), Purpose::Color),
            (Some(cells), Purpose::Data),
            (normals, Purpose::Data),
        ]
        .map(|(image, purpose)| self.prepare_image(world, image, purpose));
        let [Some(a), Some(b), bumps] = known else {
            return;
        };
        let normals = normals.filter(|_| bumps.is_some());
        let of_normals = normals.map_or(0, |index| index as u64 + 1);
        let grid = (block.grid.0 as u64) << 32 | block.grid.1 as u64;
        let versions = [a, b, bumps.unwrap_or(0), of_normals, grid, 0, 0, 0];
        let key = (pictures, cells);
        if self.tiles.get(&key).map(|known| known.versions) == Some(versions) {
            return;
        }
        let images = [
            (Some(pictures), Purpose::Color),
            (normals, Purpose::Data),
            (Some(cells), Purpose::Data),
            (None, Purpose::Data),
            (None, Purpose::Data),
        ];
        let hard = self.image_of(images[0]).is_some_and(|image| image.nearest);
        let uniform = MaterialUniform {
            options: Vec4::new(
                normals.is_some() as u32 as f32,
                hard as u32 as f32,
                block.grid.0 as f32,
                block.grid.1 as f32,
            ),
            ..MaterialUniform::zeroed()
        };
        let group = self.make_material_group(&self.make_uniform(uniform), images);
        self.tiles.insert(key, GpuMaterial::new(versions, group));
    }

    /// Ground made of volume has images of its own, unless the material brings
    /// others.
    pub(super) fn make_terrain_group(
        &mut self,
        uniform: &wgpu::Buffer,
        images: [(Option<u32>, Purpose); 5],
    ) -> wgpu::BindGroup {
        let maps = self.terrain.take().unwrap_or_else(|| {
            super::terrain::images().map(|image| {
                let image = Arc::new(image);
                upload(&self.device, &self.queue, image, Purpose::Data, 0, None).0
            })
        });
        let own = |index: usize| {
            let (image, purpose) = images[index];
            Some(&self.images.get(&(image?, purpose))?.view)
        };
        let [rock, sand, turf] = &maps;
        let views = [
            None,
            own(1).or(Some(rock)),
            own(2).or(Some(sand)),
            None,
            own(4).or(Some(turf)),
        ];
        let group = self.make_group(uniform, views, &self.samplers.smooth);
        self.terrain = Some(maps);
        group
    }

    /// What melts looks as usual, with broken stone in place of heights.
    pub(super) fn make_melt_group(
        &mut self,
        uniform: &wgpu::Buffer,
        images: [(Option<u32>, Purpose); 4],
    ) -> wgpu::BindGroup {
        self.prepare_melt();
        let [a, b, c, d] = images.map(|image| self.image_of(image));
        let view = |image: Option<&'_ GpuImage>| image.map(|image| image.view.clone());
        let views = [view(a), view(b), view(c), view(d), self.melt.clone()];
        self.make_group(
            uniform,
            views.each_ref().map(Option::as_ref),
            self.sampler_for(a),
        )
    }

    pub(super) fn prepare_melt(&mut self) {
        if self.melt.is_none() {
            let image = Arc::new(super::terrain::broken_stone());
            let sent = upload(&self.device, &self.queue, image, Purpose::Data, 0, None);
            self.melt = Some(sent.0);
        }
    }

    /// The images are color, normals, surface and emissive.
    pub(super) fn make_material_group(
        &self,
        uniform: &wgpu::Buffer,
        images: [(Option<u32>, Purpose); 5],
    ) -> wgpu::BindGroup {
        let images = images.map(|image| self.image_of(image));
        self.make_group(
            uniform,
            images.map(|image| image.map(|image| &image.view)),
            self.sampler_for(images[0]),
        )
    }

    pub(super) fn sampler_for(&self, image: Option<&GpuImage>) -> &wgpu::Sampler {
        match image {
            Some(image) if image.nearest => &self.samplers.nearest,
            _ => &self.samplers.smooth,
        }
    }

    pub(super) fn make_uniform(&self, uniform: MaterialUniform) -> wgpu::Buffer {
        self.device
            .create_filled_buffer(&wgpu::util::BufferInitDescriptor {
                label: Some("material"),
                contents: bytemuck::bytes_of(&uniform),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            })
    }

    /// Missing images are replaced by ones that change nothing.
    pub(super) fn make_group(
        &self,
        uniform: &wgpu::Buffer,
        images: [Option<&wgpu::TextureView>; 5],
        sampler: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        let view = |index: usize, other| {
            wgpu::BindingResource::TextureView(images[index].unwrap_or(other))
        };
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("material"),
            layout: &self.layouts.material,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: view(0, &self.white),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: view(1, &self.even),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: view(2, &self.white),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: view(3, &self.white),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: view(4, &self.white),
                },
            ],
        })
    }
}
