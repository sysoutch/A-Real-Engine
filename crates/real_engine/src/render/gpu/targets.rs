//! The images that are drawn into, and what the passes of a view read.

use super::*;

pub(super) struct ViewSlot {
    pub(super) buffer: wgpu::Buffer,
    /// Holds a [`LampsUniform`].
    pub(super) lamps: wgpu::Buffer,
    /// Made for the [`Targets`] with this number, whose pictures they read.
    pub(super) main: Option<(u64, Groups)>,
    pub(super) shadow: wgpu::BindGroup,
    /// What each shadow map sees, and the same with the kept shadows.
    pub(super) maps: Vec<(wgpu::Buffer, wgpu::BindGroup, Option<wgpu::BindGroup>)>,
}

/// What the passes of one view read.
pub(super) struct Groups {
    /// For the shaders of the picture. Its scene color holds everything solid,
    /// without mirror images.
    pub(super) main: wgpu::BindGroup,
    /// The same without the scene color, for the step that draws it. The shader
    /// knows that step by the one pixel in its place.
    pub(super) early: wgpu::BindGroup,
    /// The same with mirror images in the scene color too, for water.
    pub(super) last: wgpu::BindGroup,
    /// For passes that only need the scene depth.
    pub(super) scene_depth: wgpu::BindGroup,
}

pub(super) struct Targets {
    /// Different for all that were ever made.
    pub(super) number: u64,
    pub(super) size: (u32, u32),
    /// Whether the pictures keep true light, see [`LIGHT`].
    pub(super) light: bool,
    /// None with one sample per pixel: then `resolved` is drawn into.
    pub(super) color: Option<wgpu::TextureView>,
    pub(super) depth: wgpu::TextureView,
    /// Solid things only, with one sample per pixel so that shaders can read it.
    pub(super) scene_depth: wgpu::TextureView,
    /// Which thing every pixel of `scene_depth` belongs to.
    pub(super) objects: wgpu::TextureView,
    /// How open the place behind every pixel is: first grainy, then blurred.
    pub(super) occlusion_raw: wgpu::TextureView,
    pub(super) occlusion_raw_group: wgpu::BindGroup,
    pub(super) occlusion: wgpu::TextureView,
    /// Everything solid without mirror images, finished, for water and shiny
    /// things to read.
    pub(super) scene_color: wgpu::TextureView,
    /// The same with mirror images, for water to read.
    pub(super) scene_color_shiny: wgpu::TextureView,
    /// The finished picture, when something still has to change it.
    pub(super) resolved: wgpu::TextureView,
    /// Lets a shader read `resolved` as if it were a material's color image,
    /// and the finished glow as its glow image.
    pub(super) resolved_group: wgpu::BindGroup,
    /// The light in the air, and one by the distance up to which it was looked for.
    pub(super) air: wgpu::TextureView,
    /// Whether `meter` holds something already.
    pub(super) metered: Cell<bool>,
    /// A single pixel: how bright the picture is, and how far away its middle.
    pub(super) meter: wgpu::TextureView,
    /// The same without the glow, for the step that starts drawing it.
    pub(super) resolved_alone: wgpu::BindGroup,
    /// Two pictures at a quarter of the size that the glow of bright places
    /// goes back and forth between, each with what lets a shader read it.
    pub(super) bloom: [(wgpu::TextureView, wgpu::BindGroup); 2],
}

/// Enough for the editor's views, without keeping every size of a window that
/// is being resized.
pub(super) const MAX_TARGETS: usize = 3;

pub(super) fn extent((width, height): (u32, u32)) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

pub(in crate::render) fn make_target(
    device: &wgpu::Device,
    label: &str,
    size: (u32, u32),
    samples: u32,
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
    if samples == 1 {
        usage |= wgpu::TextureUsages::TEXTURE_BINDING;
        if !format.is_depth_stencil_format() {
            usage |= wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST;
        }
    }
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: extent(size),
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

impl ViewSlot {
    pub(super) fn groups(&self) -> &Groups {
        &self.main.as_ref().expect("made by `fit_targets`").1
    }
}

impl Renderer {
    /// Sends what the shaders have to know about every view.
    pub(super) fn send_views(&mut self, views: &[View]) {
        while self.views.len() < views.len() {
            let slot = self.make_view_slot();
            self.views.push(slot);
        }
        for (view, slot) in views.iter().zip(&self.views) {
            self.send_view(view, slot);
            for pass in &view.shadow_passes {
                let mut globals = view.globals;
                globals.view_proj = pass.matrix;
                globals.shadows.w = pass.map as f32;
                self.queue
                    .write_buffer(&slot.maps[pass.map].0, 0, bytemuck::bytes_of(&globals));
            }
        }
        if let Some(still) = &self.still_shadows {
            for (view, slot) in views.iter().zip(&mut self.views) {
                for pass in view.shadow_passes.iter().filter(|pass| pass.from_kept) {
                    let (buffer, _, group) = &mut slot.maps[pass.map];
                    group.get_or_insert_with(|| {
                        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                            label: Some("still shadows"),
                            layout: &self.layouts.still,
                            entries: &[
                                wgpu::BindGroupEntry {
                                    binding: 0,
                                    resource: buffer.as_entire_binding(),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 7,
                                    resource: wgpu::BindingResource::Sampler(&self.samplers.depth),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 15,
                                    resource: wgpu::BindingResource::TextureView(&still.all),
                                },
                            ],
                        })
                    });
                }
            }
        }
    }

    /// Makes sure that the last of the targets has this size, and that this many
    /// views can read it.
    pub(super) fn fit_targets(&mut self, size: (u32, u32), light: bool, views: usize) {
        let targets = match self
            .targets
            .iter()
            .position(|t| t.size == size && t.light == light)
        {
            Some(index) => self.targets.remove(index),
            None => self.make_targets(size, light),
        };
        if self.targets.len() == MAX_TARGETS {
            self.targets.remove(0);
        }
        self.targets.push(targets);
        let targets = &self.targets[self.targets.len() - 1];
        for index in 0..views {
            let current = self.views[index].main.as_ref().map(|groups| groups.0);
            if current != Some(targets.number) {
                let slot = &self.views[index];
                let buffer = (&slot.buffer, &slot.lamps);
                let groups = Groups {
                    main: self.make_main_group(buffer, targets, &targets.scene_color, true),
                    early: self.make_main_group(buffer, targets, &self.white, false),
                    last: self.make_main_group(buffer, targets, &targets.scene_color_shiny, true),
                    scene_depth: self.make_scene_depth_group(&slot.buffer, targets),
                };
                self.views[index].main = Some((targets.number, groups));
            }
        }
    }

    pub(super) fn make_targets(&mut self, size: (u32, u32), light: bool) -> Targets {
        let nothing = self.make_uniform(MaterialUniform::zeroed());
        self.targets_made += 1;
        let format = if light { LIGHT } else { self.format };
        let resolved = make_target(&self.device, "resolved", size, 1, format);
        let occlusion_raw = make_target(&self.device, "occlusion", size, 1, OCCLUSION);
        let half = ((size.0 / 2).max(1), (size.1 / 2).max(1));
        let air = make_target(&self.device, "air", half, 1, format);
        let meter = make_target(&self.device, "meter", (1, 1), 1, format);
        let quarter = ((size.0 / 4).max(1), (size.1 / 4).max(1));
        let bloom = [(); 2].map(|_| make_target(&self.device, "bloom", quarter, 1, format));
        Targets {
            number: self.targets_made,
            size,
            light,
            occlusion_raw_group: self.make_group(
                &nothing,
                [Some(&occlusion_raw), None, None, None, None],
                &self.samplers.smooth,
            ),
            occlusion_raw,
            occlusion: make_target(&self.device, "blurred occlusion", size, 1, OCCLUSION),
            scene_color: make_target(&self.device, "scene color", size, 1, format),
            scene_color_shiny: make_target(&self.device, "scene color", size, 1, format),
            color: (self.samples > 1)
                .then(|| make_target(&self.device, "color", size, self.samples, format)),
            depth: make_target(&self.device, "depth", size, self.samples, DEPTH_STENCIL),
            scene_depth: make_target(&self.device, "scene depth", size, 1, DEPTH),
            objects: make_target(&self.device, "objects", size, 1, OBJECTS),
            resolved_group: self.make_group(
                &nothing,
                [
                    Some(&resolved),
                    Some(&meter),
                    Some(&air),
                    Some(&bloom[0]),
                    None,
                ],
                &self.samplers.smooth,
            ),
            meter,
            air,
            metered: Cell::new(false),
            resolved_alone: self.make_group(
                &nothing,
                [Some(&resolved), None, None, None, None],
                &self.samplers.smooth,
            ),
            bloom: bloom.map(|view| {
                let images = [Some(&view), None, None, None, None];
                let group = self.make_group(&nothing, images, &self.samplers.smooth);
                (view, group)
            }),
            resolved,
        }
    }

    /// What the shaders of the picture read: the camera, and the pictures that
    /// were drawn before it.
    pub(super) fn make_main_group(
        &self,
        (buffer, lamps): (&wgpu::Buffer, &wgpu::Buffer),
        targets: &Targets,
        scene_color: &wgpu::TextureView,
        // Whether it can show mirror images.
        mirrors: bool,
    ) -> wgpu::BindGroup {
        let around = self
            .around
            .as_ref()
            .filter(|_| mirrors && self.shows_around);
        let bones = self.bones.create_view(&Default::default());
        let trails = self.trails.create_view(&Default::default());
        // Browsers with WebGL have no room for both. See `extra_map`.
        let extra = match around {
            Some(around) => around.map.clone(),
            None => self.flat_rays.create_view(&Default::default()),
        };
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &self.layouts.globals,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&self.shadow_maps.all),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.samplers.shadow),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&bones),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&targets.scene_depth),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&trails),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::Sampler(&self.samplers.trail),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::Sampler(&self.samplers.depth),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(&targets.occlusion),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::TextureView(scene_color),
                },
                wgpu::BindGroupEntry {
                    binding: 10,
                    resource: wgpu::BindingResource::TextureView(&targets.objects),
                },
                wgpu::BindGroupEntry {
                    binding: 12,
                    resource: wgpu::BindingResource::TextureView(&self.sky.view),
                },
                wgpu::BindGroupEntry {
                    binding: 13,
                    resource: wgpu::BindingResource::Sampler(&self.samplers.sky),
                },
                wgpu::BindGroupEntry {
                    binding: 14,
                    resource: wgpu::BindingResource::TextureView(&extra),
                },
                wgpu::BindGroupEntry {
                    binding: 16,
                    resource: lamps.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 17,
                    resource: wgpu::BindingResource::TextureView(&self.bounce.view),
                },
            ],
        })
    }

    /// For passes that only read the camera and the scene depth.
    pub(super) fn make_scene_depth_group(
        &self,
        buffer: &wgpu::Buffer,
        targets: &Targets,
    ) -> wgpu::BindGroup {
        let bones = self.bones.create_view(&Default::default());
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene depth"),
            layout: &self.layouts.scene_depth,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&bones),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&targets.scene_depth),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::Sampler(&self.samplers.depth),
                },
            ],
        })
    }

    pub(super) fn send_view(&self, view: &View, slot: &ViewSlot) {
        self.queue
            .write_buffer(&slot.buffer, 0, bytemuck::bytes_of(&view.globals));
        if let Some(lamps) = &view.lamps {
            self.queue
                .write_buffer(&slot.lamps, 0, bytemuck::bytes_of(&**lamps));
        }
    }

    pub(super) fn make_view_slot(&self) -> ViewSlot {
        let bones = self.bones.create_view(&Default::default());
        let make = || {
            let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("globals"),
                size: size_of::<Globals>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("shadow globals"),
                layout: &self.layouts.shadow,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(&bones),
                    },
                ],
            });
            (buffer, group)
        };
        let (buffer, shadow) = make();
        let lamps = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lamps"),
            size: size_of::<LampsUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        ViewSlot {
            buffer,
            lamps,
            main: None,
            shadow,
            maps: (0..self.shadow_maps.each.len())
                .map(|_| {
                    let (buffer, group) = make();
                    (buffer, group, None)
                })
                .collect(),
        }
    }
}
