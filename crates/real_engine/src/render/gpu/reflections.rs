//! Pictures for reflections: the surroundings of the camera, and flat mirrors.

use super::*;

/// How many pixels of images may change their size per picture. The first one
/// always may.
/// How far from a flat mirror something may be to show its image, in meters.
pub(super) const MIRROR_NEAR: f32 = 0.02;
/// How many copies of one mesh are looked at to find a flat mirror.
pub(super) const MOST_MIRRORS: usize = 256;
/// How much water counts next to a polished floor of the same size.
pub(super) const WATER_MIRRORS: f32 = 0.4;

/// What is around the camera, for mirror images.
pub(super) struct Around {
    /// Editors draw several.
    pub(super) world: WorldId,
    pub(super) sides: Sides,
    /// All sides next to each other, three in a row.
    pub(super) map: wgpu::TextureView,
    pub(super) pixels: u32,
    /// What one side is drawn into.
    pub(super) canvas: Canvas,
    pub(super) samples: u32,
    /// How large the image of the flat mirror is, which is below the sides.
    pub(super) mirror_size: (u32, u32),
    /// What that is drawn into, as long as there is a mirror.
    pub(super) mirror_canvas: Option<Canvas>,
    /// The mirror in that image, and from where it was seen.
    pub(super) mirror: Option<(Mirror, Vec3)>,
}

impl Around {
    /// For the shaders: the plane, where its image is, and how far something
    /// may be from the plane. The place also tells how large the sides are.
    pub(super) fn mirror_uniforms(&self, mirror: Option<Mirror>) -> [Vec4; 3] {
        let (wide, high) = self.mirror_size;
        let top = (self.pixels * 2) as f32;
        [
            mirror.map_or(Vec4::ZERO, |mirror| mirror.plane),
            Vec4::new(0.0, top, wide as f32, high as f32),
            Vec4::new(
                MIRROR_NEAR + mirror.map_or(0.0, |mirror| mirror.waves.unwrap_or(0.0) * 2.0),
                mirror.is_some() as u32 as f32,
                0.0,
                0.0,
            ),
        ]
    }
}

/// What a picture for mirror images is drawn into.
pub(super) struct Canvas {
    pub(super) targets: Targets,
    pub(super) slot: Option<ViewSlot>,
}

/// A picture for mirror images, and where it goes.
pub(super) struct Aside<'a> {
    pub(super) eye: Eye<'a>,
    pub(super) map: &'a wgpu::TextureView,
    /// Left, top, width and height in the map.
    pub(super) place: (u32, u32, u32, u32),
    /// The part of it that is needed. For the image of a flat mirror.
    pub(super) only: Option<(u32, u32, u32, u32)>,
    /// Leaves out water, which would cover its own image from below.
    pub(super) dry: bool,
}

impl Renderer {
    /// Finds out what the picture can mirror, and tells the shaders.
    pub(super) fn show_reflections(
        &mut self,
        world: &World,
        eye: Option<&Eye>,
        size: (u32, u32),
        views: &mut [View],
        instances: &[Instance],
    ) {
        let full = eye.is_none_or(|eye| eye.surroundings);
        let flat_lit = views.iter().any(|view| view.globals.flat_counts.x > 0.0);
        if full {
            let mirrors = |view: &&View| {
                let perspective = matches!(view.camera.projection, Projection::Perspective { .. });
                let shown = view.globals.shadows.w > 0.5 && !view.under_water;
                shown && perspective && !flat_lit
            };
            let shown = views.iter().find(mirrors);
            self.mirrors_for = shown.map(|view| (world.id(), view.camera, view.place));
            self.mirror = match views.iter().find(mirrors) {
                Some(view) => self.find_mirror(world, view, instances),
                None => None,
            };
            self.size = size;
        }
        let known = |around: &Around| around.world == world.id();
        let shows_around = full && !flat_lit && self.around.as_ref().is_some_and(known);
        if shows_around != self.shows_around {
            self.shows_around = shows_around;
            self.renew_groups();
        }
        if !shows_around {
            for view in views.iter_mut() {
                view.globals.around = [Vec4::ZERO; around::SIDES];
            }
        } else if let Some(around) = &self.around {
            for view in views.iter_mut() {
                let shown = around.mirror.filter(|(_, from)| *from == view.place);
                view.globals.mirror = around.mirror_uniforms(shown.map(|(mirror, _)| mirror));
            }
        }
    }

    pub(super) fn forget_around_slot(&mut self) {
        if let Some(around) = &mut self.around {
            around.canvas.slot = None;
            if let Some(canvas) = &mut around.mirror_canvas {
                canvas.slot = None;
            }
        }
    }

    /// Draws the side of the surroundings that needs it most, or `all` of them.
    /// Only when the last picture had mirror images. It uses the programs of the
    /// picture, so it waits for those that are not made yet.
    pub(super) fn draw_around(&mut self, world: &mut World, eye: Option<&Eye>, all: bool) {
        let quality = quality_of(world);
        let detail = quality.part(QualityPart::Reflections);
        let is_plain = world.get_resource::<ViewMode>() == Some(&ViewMode::Wire)
            || world.get_resource::<ViewMode>() == Some(&ViewMode::Solid);
        if detail < Detail::High || !allowed(world).reflections {
            if self.around.take().is_some() {
                self.renew_groups();
            }
            return;
        }
        let known = |(of, ..): &(WorldId, Camera, Vec3)| *of == world.id() && !is_plain;
        let Some((_, camera, place)) = self.mirrors_for.filter(known) else {
            return;
        };
        let (light, samples) = (self.light, self.samples);
        // A small picture in between may have used the other programs.
        self.pipelines.set_light(&self.device, light);
        let pixels = around::pixels(detail == Detail::Ultra);
        let mirror_size = self.mirror_size(detail, pixels);
        let fits = |around: &Around| {
            let made = (around.canvas.targets.light, around.samples, around.pixels);
            around.world == world.id()
                && made == (light, samples, pixels)
                && around.mirror_size == mirror_size
        };
        if quality.samples() != samples {
            return;
        }
        if !self.around.as_ref().is_some_and(fits) {
            let format = if light { LIGHT } else { self.format };
            let size = ((pixels * 3).max(mirror_size.0), pixels * 2 + mirror_size.1);
            let around = Around {
                world: world.id(),
                sides: Sides::default(),
                map: make_target(&self.device, "surroundings", size, 1, format),
                pixels,
                canvas: self.make_canvas((pixels, pixels), light),
                samples,
                mirror_size,
                mirror_canvas: None,
                mirror: None,
            };
            self.around = Some(around);
            self.renew_groups();
        }
        // Taken out, because the rest of the renderer is needed to draw it.
        let Some(mut around) = self.around.take() else {
            return;
        };
        self.read_models = None;
        let mut next = around.sides.next(place);
        if all {
            next = Some(0);
        }
        while let Some(side) = next {
            if !self.draw_side(world, &mut around, (camera, place), side) {
                break;
            }
            around.sides.set(side, place);
            next = (all && side + 1 < around::SIDES).then_some(side + 1);
        }
        self.draw_mirror(world, &mut around, eye);
        self.around = Some(around);
    }

    pub(super) fn make_canvas(&mut self, size: (u32, u32), light: bool) -> Canvas {
        Canvas {
            targets: self.make_targets(size, light),
            slot: None,
        }
    }

    /// How large the image of a flat mirror is, for a picture like the last one.
    pub(super) fn mirror_size(&self, detail: Detail, pixels: u32) -> (u32, u32) {
        let (wide, high) = self.size;
        let part = if detail == Detail::Ultra { 1 } else { 2 };
        let largest = self.largest_image;
        (
            wide.div_ceil(part).clamp(1, largest),
            high.div_ceil(part).clamp(1, largest - pixels * 2),
        )
    }

    /// The flat thing in the picture that mirrors most.
    pub(super) fn find_mirror(
        &mut self,
        world: &World,
        view: &View,
        instances: &[Instance],
    ) -> Option<Mirror> {
        let meshes = world.resource::<Assets<Mesh>>();
        let materials = world.resource::<Assets<Material>>();
        let mut all = Vec::new();
        for draw in view.opaque.iter().chain(&view.blended) {
            let (Some(number), Binding::Material(material, _)) = (draw.mesh, draw.binding) else {
                continue;
            };
            let Some((material, _)) = materials.versioned(material) else {
                continue;
            };
            let is_water = material.surface == Surface::Water;
            if !draw.late && !is_water {
                continue;
            }
            let Some((mesh, version)) = meshes.versioned(number) else {
                continue;
            };
            let known = self.flats.entry(number).or_insert((0, Vec::new()));
            if known.0 != version + 1 {
                let sides = match is_water {
                    true => mirror::whole_side(mesh).into_iter().collect(),
                    false => mirror::flat_sides(mesh),
                };
                *known = (version + 1, sides);
            }
            // Waves are as high as this, and the image has to begin below them.
            let (worth, waves) = match is_water {
                true => (WATER_MIRRORS, Some(material.params.x.max(0.0))),
                false => {
                    let rough = (material.params.y / MIRROR_ROUGHEST).clamp(0.0, 1.0);
                    (1.0 - rough, None)
                }
            };
            let start = draw.instances.start as usize;
            let end = (draw.instances.end as usize).min(start + MOST_MIRRORS);
            for instance in instances.get(start..end).unwrap_or_default() {
                all.extend(known.1.iter().filter_map(|flat| {
                    let sight = view.globals.view_proj;
                    Mirror::new(flat, instance.model, sight, view.place, (worth, waves))
                }));
            }
        }
        Mirror::best(all.into_iter(), self.mirror.as_ref())
    }

    /// Draws what the flat mirror of the last picture shows from here.
    pub(super) fn draw_mirror(
        &mut self,
        world: &mut World,
        around: &mut Around,
        eye: Option<&Eye>,
    ) {
        around.mirror = None;
        let Some(mirror) = self.mirror else {
            around.mirror_canvas = None;
            return;
        };
        let seen = match eye {
            Some(eye) => Some((eye.camera, eye.transform, eye.layers)),
            None => {
                let mut cameras = world.query::<(&Camera, &GlobalTransform, Option<&Layers>)>();
                let of_world = |camera: &Camera| {
                    camera.sky && matches!(camera.projection, Projection::Perspective { .. })
                };
                cameras
                    .iter(world)
                    .filter(|(camera, ..)| of_world(camera))
                    .min_by_key(|(camera, ..)| camera.order)
                    .map(|(camera, place, layers)| (*camera, place.0, layers_of(layers)))
            }
        };
        let Some((camera, place, layers)) = seen else {
            return;
        };
        let from = place.w_axis.truncate();
        if camera.near_plane.is_some() || mirror.plane.dot(from.extend(1.0)) <= 0.0 {
            return;
        }
        let (camera, transform) = mirror.eye(camera, place);
        let size = around.mirror_size;
        let mut canvas = match around.mirror_canvas.take() {
            Some(canvas) => canvas,
            None => self.make_canvas(size, around.canvas.targets.light),
        };
        let aside = Aside {
            eye: Eye {
                camera,
                transform,
                lines: &[],
                overlay: &[],
                surroundings: false,
                layers,
            },
            map: &around.map,
            place: (0, around.pixels * 2, size.0, size.1),
            only: Some(mirror.area(size)),
            dry: mirror.waves.is_some(),
        };
        if self.draw_aside(world, &mut canvas, &aside) {
            around.mirror = Some((mirror, from));
        }
        around.mirror_canvas = Some(canvas);
    }

    /// The groups of all views have to read other pictures from now on.
    pub(super) fn renew_groups(&mut self) {
        self.renewed += 1;
        for view in &mut self.views {
            view.main = None;
        }
    }

    pub(super) fn draw_side(
        &mut self,
        world: &mut World,
        around: &mut Around,
        (camera, place): (Camera, Vec3),
        side: usize,
    ) -> bool {
        let pixels = around.pixels;
        let (camera, transform) = around::eye(camera, place, side, pixels);
        let (column, row) = (side as u32 % 3, side as u32 / 3);
        let aside = Aside {
            eye: Eye {
                camera,
                transform,
                lines: &[],
                overlay: &[],
                surroundings: false,
                layers: Layers::FIRST,
            },
            map: &around.map,
            place: (column * pixels, row * pixels, pixels, pixels),
            only: None,
            dry: false,
        };
        self.draw_aside(world, &mut around.canvas, &aside)
    }

    /// False if programs for it are missing.
    pub(super) fn draw_aside(
        &mut self,
        world: &mut World,
        canvas: &mut Canvas,
        aside: &Aside,
    ) -> bool {
        let (left, top, wide, high) = aside.place;
        let size = (wide, high);
        let (mut instances, mut bones) = (Vec::new(), Vec::new());
        let mut views = self.collect(
            world,
            (size, None),
            (Some(&aside.eye), None),
            Some(aside.only),
            &mut instances,
            &mut bones,
        );
        let Some(mut view) = views.pop() else {
            return false;
        };
        view.globals.detail.w = canvas.targets.light as u32 as f32;
        view.globals.around = [Vec4::ZERO; around::SIDES];
        if aside.only.is_some() {
            // Behind a mirror one is not under water.
            view.globals.counts.w = 0.0;
        }
        if aside.dry {
            let materials = world.resource::<Assets<Material>>();
            let is_dry = |draw: &Draw| match draw.binding {
                Binding::Material(material, _) => materials
                    .versioned(material)
                    .is_none_or(|(material, _)| material.surface != Surface::Water),
                _ => true,
            };
            view.opaque.retain(is_dry);
            view.blended.retain(is_dry);
        }
        let mut needed = vec![Pipeline::Sky, Pipeline::Around];
        for draw in view.opaque.iter().chain(&view.blended) {
            needed.push(draw.pipeline);
            if let Pipeline::Mesh(look) = draw.pipeline {
                needed.extend(look.depth(false));
            }
        }
        let mut is_ready = true;
        for pipeline in needed {
            if pipeline.own().is_none() && !self.pipelines.is_made(pipeline) {
                self.pipelines.warm(&self.device, pipeline);
                is_ready &= self.pipelines.is_made(pipeline);
            }
        }
        if !is_ready {
            return false;
        }
        for draw in &view.opaque {
            if let (Pipeline::Outline { .. }, Some(mesh)) = (draw.pipeline, draw.mesh) {
                self.prepare_outline(world, mesh);
            }
        }
        let before = self.bones.height();
        self.upload_bones(bones);
        if self.bones.height() != before {
            canvas.slot = None;
        }
        let bytes: &[u8] = bytemuck::cast_slice(&instances);
        if bytes.len() as u64 > self.instances.size() {
            let count = instances.len().next_power_of_two();
            self.instances = make_vertex_buffer::<Instance>(&self.device, count);
        }
        self.queue.write_buffer(&self.instances, 0, bytes);

        let targets = &canvas.targets;
        let (into, resolve_target) = match &targets.color {
            Some(color) => (color, Some(&targets.scene_color)),
            None => (&targets.scene_color, None),
        };
        let mut slot = canvas.slot.take().unwrap_or_else(|| self.make_view_slot());
        if slot.main.is_none() {
            let buffers = (&slot.buffer, &slot.lamps);
            let groups = Groups {
                main: self.make_main_group(buffers, targets, &targets.scene_color, false),
                early: self.make_main_group(buffers, targets, &self.white, false),
                last: self.make_main_group(buffers, targets, &self.white, false),
                scene_depth: self.make_scene_depth_group(&slot.buffer, targets),
            };
            slot.main = Some((targets.number, groups));
        }
        let groups = &slot.main.as_ref().expect("made above").1;
        self.send_view(&view, &slot);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        if view.depth {
            self.draw_scene_depth(&mut encoder, &view, &slot, targets);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("surroundings"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: into,
                    depth_slice: None,
                    resolve_target,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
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
            if let Some((x, y, wide, high)) = aside.only {
                pass.set_scissor_rect(x, y, wide, high);
            }
            pass.set_bind_group(0, &groups.early, &[]);
            pass.set_pipeline(self.pipelines.get(Pipeline::Sky));
            pass.draw(0..3, 0..1);
            for draw in view.opaque.iter().chain(&view.blended) {
                self.draw(&mut pass, draw, draw.pipeline);
            }
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("side of the surroundings"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: aside.map,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            let [x, y, w, h] = [left, top, wide, high].map(|number| number as f32);
            pass.set_viewport(x, y, w, h, 0.0, 1.0);
            if let Some((x, y, wide, high)) = aside.only {
                pass.set_scissor_rect(left + x, top + y, wide, high);
            }
            pass.set_pipeline(self.pipelines.get(Pipeline::Around));
            pass.set_bind_group(0, &groups.main, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
        canvas.slot = Some(slot);

        let stats = &mut self.around_stats;
        stats.passes += 2 + view.depth as u32;
        for (draws, times) in [(&view.opaque, 1 + view.depth as u32), (&view.blended, 1)] {
            for draw in draws {
                let count = draw.instances.len() as u32;
                let mesh = draw.mesh.and_then(|mesh| self.meshes.get(&mesh));
                let triangles = mesh.map_or(2, |mesh| mesh.triangles(&draw.ranges));
                stats.draws += times * draw.ranges.len().max(1) as u32;
                stats.objects += count * times;
                stats.triangles += (triangles * count * times) as u64;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_picture_between_two_others_does_not_harm_mirrors() {
        use crate::prelude::{srgb, App, Transform};
        let Ok(mut renderer) = pollster::block_on(Renderer::headless(false)) else {
            return;
        };
        let mut world = App::new().world;
        world.insert_resource(Quality {
            level: QualityLevel::Ultra,
            ..Default::default()
        });
        let mut environment = Environment {
            reflections: true,
            ..Default::default()
        };
        // Glow keeps true light, which needs another kind of picture.
        environment.look.bloom = 0.5;
        world.insert_resource(environment);
        let mesh = world
            .resource_mut::<Assets<Mesh>>()
            .add(Mesh::plane(20.0, 1));
        let metal = Material::lit(srgb(0.8, 0.8, 0.8)).metallic_roughness(1.0, 0.05);
        let material = world.resource_mut::<Assets<Material>>().add(metal);
        world.spawn((MeshRenderer { mesh, material }, Transform::default()));
        let place = Transform::from_xyz(0.0, 3.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y);
        world.spawn((Camera::perspective(), place));
        renderer.capture(&mut world, 64, 64).unwrap();
        assert!(renderer.light && renderer.mirrors_for.is_some());

        let target = make_target(&renderer.device, "small", (32, 32), 1, renderer.format);
        let eye = Eye {
            camera: Camera {
                sky: false,
                ..Camera::perspective()
            },
            transform: place.matrix(),
            lines: &[],
            overlay: &[],
            surroundings: false,
            layers: Layers::FIRST,
        };
        renderer.render_eye(&mut world, &target, (32, 32), &eye);
        // Without the right programs, the graphics card stops the test here.
        renderer.draw_around(&mut world, None, true);
    }
}
