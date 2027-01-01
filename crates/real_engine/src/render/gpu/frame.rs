//! Draws one picture, from the scene to the finished image.

use super::*;
use crate::render::pipelines::Without;
use crate::render::ScreenCopy;
use std::time::Duration;

/// How many dots high a letter is with the gap below it, see `letter_at` in the shader.
pub(super) const LETTER_PIXELS: f32 = 8.0;
/// Displays with at least so many pixels to a point are those of phones, which are held
/// closer. Letters are smaller there by [`LETTER_NEAR`].
pub(super) const LETTER_DENSE: f32 = 2.5;
pub(super) const LETTER_NEAR: f32 = 0.75;

/// Small pictures of a game in pixel art, such as its map, are drawn in between. They do as
/// its large ones do, so that not everything is made anew each time.
const GRID_KEPT: u32 = 8;

/// Pictures that a game draws into images, such as the face of a player in the interface,
/// get at least so many pixels across whatever the resolution is. Fewer would save nothing.
const PICTURE_KEPT: u32 = 400;

/// Looks at the world without needing a camera in it, for tools.
pub struct Eye<'a> {
    pub camera: Camera,
    /// Where the camera is.
    pub transform: Mat4,
    /// Drawn in addition to the world's [`Lines`].
    pub lines: &'a [Line],
    /// Drawn on top of the picture, in its pixels. Not the world's own [`Overlay`].
    pub overlay: &'a [OverlayQuad],
    /// Also mirror what is not in the picture. It is kept for the next picture,
    /// so this is for views that go on, and not for single small ones.
    pub surroundings: bool,
    /// Which [`Layers`] it sees.
    pub layers: u32,
}

/// How many pixels high a letter is on a display with so many pixels to a point. The size
/// of the window does not matter: a larger one shows more letters, not larger ones. Each
/// dot takes whole pixels, or it would be blurred.
pub(super) fn letter_height(scale: f32) -> f32 {
    let dot = match scale >= LETTER_DENSE {
        true => scale * LETTER_NEAR,
        false => scale,
    };
    dot.round().max(1.0) * LETTER_PIXELS
}

/// What decides about the last step of a picture.
struct Asked<'a> {
    eye: Option<&'a Eye<'a>>,
    look: &'a crate::render::Look,
    quality: &'a Quality,
    /// The picture keeps true light.
    light: bool,
    /// It is drawn at another size than it is shown.
    stretched: bool,
}

/// The last step of a picture.
struct Finish {
    /// The number of the view whose look the picture gets.
    view: usize,
    glows: bool,
    airs: bool,
    meters: bool,
}

/// A picture for which everything from the world is there. Only the renderer has to go on
/// with it, so that can happen on another thread while the game takes its next step.
pub(in crate::render) struct Rest {
    views: Vec<View>,
    instances: Vec<Instance>,
    copies: Vec<(u32, ScreenCopy)>,
    overlay: Vec<OverlayQuad>,
    finish: Option<Finish>,
    target: wgpu::TextureView,
    size: (u32, u32),
    window: (u32, u32),
    /// How many points the lines have.
    lines: u32,
    light: bool,
    on_window: bool,
    /// The first view that is drawn at the size of the window, or the number of views.
    below: usize,
}

/// Gives what is drawn onto, or nothing if the window cannot show anything now.
pub(in crate::render) type Target<'a> =
    &'a mut dyn FnMut(&wgpu::Device) -> Option<wgpu::TextureView>;

/// Where a view is drawn.
struct Onto<'a> {
    targets: &'a Targets,
    /// The picture once everything is in it.
    picture: &'a wgpu::TextureView,
    /// It is the first view of the picture.
    is_first: bool,
    /// How many points the lines have.
    lines: u32,
}

/// How long a picture of a game waits for the program of something new. Drivers that
/// know it from before mostly need less, and nobody notices a picture that is this late.
const SHORT: Duration = Duration::from_millis(12);

/// How long it waits when much is missing. No driver needs that long.
const LONGEST: Duration = Duration::from_secs(60);

impl Renderer {
    /// Draws what every camera in the world sees into `target`, and the
    /// [`Overlay`] on top.
    /// While a browser still translates what the picture needs, `target` stays as
    /// it is and [`Self::is_waiting`] is true.
    pub fn render(&mut self, world: &mut World, target: &wgpu::TextureView, size: (u32, u32)) {
        self.draw_pictures(world);
        self.draw_around(world, None, false);
        self.render_with(world, &mut |_| Some(target.clone()), size, None);
    }

    /// Like [`Self::render`], but asks for the target only when there is something to
    /// draw onto it. A browser with WebGPU shows a black picture for one that was asked
    /// for and left empty.
    ///
    /// Threads make the programs, several at once, so a game does not stand still each time
    /// that something new shows up: that appears a moment later. Only when much is missing,
    /// as at the start of a scene, the picture waits for all of it.
    ///
    /// This only does what needs the world. [`Self::go_on_with`] does the rest.
    pub(in crate::render) fn begin_game(
        &mut self,
        world: &mut World,
        target: Target,
        size: (u32, u32),
    ) -> Option<Rest> {
        // An image that has to wait keeps what it showed.
        self.hurry(Some(LONGEST));
        self.pipelines.be_impatient(SHORT, Without::Picture);
        self.draw_pictures(world);
        self.draw_around(world, None, false);
        self.pipelines.be_impatient(SHORT, Without::Things);
        let rest = self.begin(world, target, size, None);
        if rest.is_none() {
            self.hurry(None);
        }
        rest
    }

    /// Both at once.
    #[cfg(not(target_arch = "wasm32"))]
    pub(in crate::render) fn render_game(
        &mut self,
        world: &mut World,
        target: Target,
        size: (u32, u32),
    ) {
        if let Some(rest) = self.begin_game(world, target, size) {
            self.go_on_with(rest);
        }
    }

    /// Draws what [`Self::begin_game`] began.
    pub(in crate::render) fn go_on_with(&mut self, rest: Rest) {
        self.draw_rest(rest);
        self.hurry(None);
    }

    /// From now on, pictures wait only so long in all for programs of the graphics
    /// card, which threads make. Those that need more are left out as in browsers,
    /// and [`Self::is_waiting`] is true. Without a time, every picture gets all it
    /// needs, which can take many seconds at a first start.
    pub fn hurry(&mut self, longest: Option<std::time::Duration>) {
        self.pipelines.hurry(longest);
    }

    /// Whether the last picture was left out, because programs for it are not
    /// ready. Only happens in browsers without WebGPU, and after [`Self::hurry`].
    pub fn is_waiting(&self) -> bool {
        self.waiting
    }

    /// Whether threads still make programs. Dropping the renderer waits for them,
    /// so a window had better be gone before that.
    pub fn is_making(&mut self) -> bool {
        self.pipelines.is_making()
    }

    /// Draws what `eye` sees into `target`, ignoring the world's cameras.
    pub fn render_eye(
        &mut self,
        world: &mut World,
        target: &wgpu::TextureView,
        size: (u32, u32),
        eye: &Eye,
    ) {
        if eye.surroundings {
            self.draw_pictures(world);
            self.draw_around(world, Some(eye), false);
        }
        self.render_from(world, target, size, Some(eye));
    }

    pub(in crate::render) fn render_from(
        &mut self,
        world: &mut World,
        target: &wgpu::TextureView,
        window: (u32, u32),
        eye: Option<&Eye>,
    ) {
        self.render_with(world, &mut |_| Some(target.clone()), window, eye);
    }

    fn render_with(
        &mut self,
        world: &mut World,
        target: Target,
        window: (u32, u32),
        eye: Option<&Eye>,
    ) {
        if let Some(rest) = self.begin(world, target, window, eye) {
            self.draw_rest(rest);
        }
    }

    /// Everything about a picture that needs the world. Nothing if it has to wait.
    fn begin(
        &mut self,
        world: &mut World,
        target: Target,
        window: (u32, u32),
        eye: Option<&Eye>,
    ) -> Option<Rest> {
        let started = web_time::Instant::now();
        let quality = quality_of(world);
        self.waiting = false;
        if !self.is_picture {
            self.lacks = false;
        }
        self.pipelines.go_on(&self.device);
        let grid = match eye {
            Some(_) => None,
            None => pixel_grid(world, window),
        };
        self.since_grid = match grid {
            Some(_) => 0,
            None => self.since_grid.saturating_add(1),
        };
        self.go_by_quality(world, &quality);
        if eye.is_none() {
            self.look_for_unseen(world, &quality);
        }
        let size = grid.map_or_else(|| self.inner_size(window, &quality), |grid| grid.size);
        self.upload_trails(world);
        self.resized = 0;
        self.go_on_loading(world);
        self.prepare_sky(world);
        self.prepare_bounce(world, eye);
        let copies = match eye {
            Some(_) => Vec::new(),
            None => self.wanted_copies(world),
        };

        let orders: Vec<i32> = copies.iter().map(|(.., copy)| copy.before).collect();
        let on_window = eye.is_none()
            && grid.is_none()
            && size != window
            && self.may_draw_on_window(world, &orders);
        let ready = self.on_window_ready || self.pipelines.waits_for_all();
        let sharp = (on_window && ready).then_some(window);

        let mut instances = Vec::new();
        let mut bones = Vec::new();
        let seen = (eye, grid);
        let mut views = self.collect(world, (size, sharp), seen, None, &mut instances, &mut bones);
        if let Some(grid) = grid {
            let corner = grid.corner.as_vec2();
            for view in &mut views {
                view.globals.pixels = Vec4::new(grid.times as f32, corner.x, corner.y, 0.0);
            }
        }
        let world_now = &*world;
        let mode = world_now.get_resource::<ViewMode>();
        let mode = mode.copied().unwrap_or_default();
        if mode != ViewMode::Material {
            self.show_as(world_now, mode, &mut views);
        }
        self.upload_bones(bones);
        let lines = self.upload_lines(world_now, eye);
        let overlay = match eye {
            Some(eye) => eye.overlay,
            None => &world_now.resource::<Overlay>().0,
        };
        self.prepare_overlay(world_now, window, overlay);

        let environment = allowed(world_now);
        let look = environment.look;
        self.airy = environment.air_light > 0.0;
        let light = mode == ViewMode::Material
            && views.iter().any(|view| view.sky)
            && self.keeps_light(&views, &look, &quality);
        let features = views.iter().map(|view| view.globals.features());
        let features = features.fold(self.expected(world_now), Features::and);
        self.pipelines.grow(&self.device, features);
        self.pipelines.set_light(&self.device, light);
        for view in &mut views {
            view.globals.detail.w = (light && !view.on_window) as u32 as f32;
        }
        self.warm_programs(world_now, &quality);
        let below = views.iter().position(|view| view.on_window);
        let below = below.unwrap_or(views.len());
        self.prepare_draws(world_now, &views[..below]);
        if below < views.len() {
            self.pipelines.draw_light(false);
            self.prepare_draws(world_now, &views[below..]);
            self.pipelines.prepare(&self.device, Pipeline::Below);
            self.pipelines.draw_light(light);
        } else if on_window {
            let first = views.iter().position(|view| view.camera.on_window);
            self.prepare_on_window(&views[first.unwrap_or(views.len())..]);
        }
        self.show_reflections(world_now, eye, size, &mut views, &instances);
        let finish = Asked {
            eye,
            look: &look,
            quality: &quality,
            light,
            stretched: size != window,
        };
        let finish = self.plan_finish(world_now, &mut views, finish);
        // Half of a picture would look broken.
        self.waiting = self.pipelines.is_missing(&self.device);
        let left_out = match self.pipelines.is_leaving_out() {
            true => {
                let (world_views, over) = views.split_at_mut(below);
                let count = self.leave_out(world_views);
                self.pipelines.draw_light(false);
                let count = count + self.leave_out(over);
                self.pipelines.draw_light(light);
                count
            }
            false => 0,
        };
        let target = match self.waiting {
            true => None,
            false => target(&self.device),
        };
        let Some(target) = target else {
            // What was already sent to the graphics card is kept, only shadows that
            // were about to be drawn are not.
            self.kept.forget();
            self.queue.submit([]);
            let mut stats = world.get_resource_or_insert_with(FrameStats::default);
            stats.missing = stats.missing.max(1);
            return None;
        };
        let overlay = overlay.to_vec();
        let mut stats = self.count(&views);
        stats.missing += left_out;
        let glows = finish.as_ref().is_some_and(|finish| finish.glows);
        stats.passes += finish.as_ref().map_or(0, |_| 1 + 3 * glows as u32);
        for (entity, ..) in &copies {
            world.entity_mut(*entity).remove::<ScreenCopy>();
        }
        let before = world.get_resource::<FrameStats>();
        let before = before.map_or(0, |stats| stats.pictures);
        stats.pictures = before.wrapping_add(!self.is_picture as u32);
        // What follows is known only later, so that is from the picture before.
        stats.prepare_ms = started.elapsed().as_secs_f32() * 1000.0 + self.rest_ms;
        world.insert_resource(stats);
        if eye.is_none() {
            self.note_shaders(world);
        }
        Some(Rest {
            views,
            instances,
            copies: copies
                .into_iter()
                .map(|(_, image, copy)| (image, copy))
                .collect(),
            overlay,
            finish,
            target,
            size,
            window,
            lines,
            light,
            on_window,
            below,
        })
    }

    /// Sends a picture to the graphics card and has it drawn there.
    fn draw_rest(&mut self, rest: Rest) {
        let started = web_time::Instant::now();
        let Rest {
            views,
            instances,
            copies,
            overlay,
            finish,
            target,
            size,
            window,
            lines,
            light,
            on_window,
            below,
        } = rest;
        let target = &target;

        self.send_instances(&instances);
        self.send_views(&views);
        self.fit_targets(size, light, views.len());
        if below < views.len() {
            self.fit_window_targets(window);
        } else if !on_window {
            self.on_window = None;
        }
        let targets = &self.targets[self.targets.len() - 1];
        // The picture goes through one more step when a camera is under water.
        let picture = match finish {
            Some(_) => &targets.resolved,
            None => target,
        };
        let mut encoder = self.device.create_command_encoder(&Default::default());
        for (index, (view, slot)) in views[..below].iter().zip(&self.views).enumerate() {
            let next = views.get(index + 1).map(|next| next.camera.order);
            let due = copies.iter().filter(|(_, copy)| {
                copy.before > view.camera.order && next.is_none_or(|next| copy.before <= next)
            });
            let due: Vec<_> = due.collect();
            let onto = Onto {
                targets,
                // What a window shows cannot be read, so it goes where it can be first.
                picture: match due.is_empty() {
                    true => picture,
                    false => &targets.resolved,
                },
                is_first: index == 0,
                lines,
            };
            self.draw_view(&mut encoder, view, slot, &onto);
            for (image, copy) in &due {
                self.copy_screen(&mut encoder, (&targets.resolved, light), *image, copy);
            }
            if let (false, None, None, Some(color)) =
                (due.is_empty(), next, &finish, &targets.color)
            {
                resolve(&mut encoder, color, picture);
            }
        }
        if views.is_empty() {
            // Without a camera, still show a defined picture.
            encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("clear"),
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
            });
        }
        if let Some(finish) = &finish {
            let passed = views[finish.view].globals.lens.w;
            let fits = below == views.len();
            self.draw_finish(
                &mut encoder,
                finish,
                targets,
                fits.then_some(target),
                passed,
            );
            if !fits {
                let over: Vec<_> = views.iter().zip(&self.views).skip(below).collect();
                let globals = &self.views[finish.view].groups().early;
                let step = (&targets.resolved_group, globals);
                self.pipelines.draw_light(false);
                self.draw_on_window(&mut encoder, step, &over, target, lines);
                self.pipelines.draw_light(light);
            }
        }
        if !overlay.is_empty() {
            self.overlay.draw(&mut encoder, target, &overlay, |image| {
                let group = self.sprites.get(&image.map(|image| image.index));
                group.map(|material| &material.group)
            });
        }
        self.queue.submit([encoder.finish()]);
        self.rest_ms = started.elapsed().as_secs_f32() * 1000.0;
    }

    /// Makes shadow maps and samples as the quality asks for.
    fn go_by_quality(&mut self, world: &World, quality: &Quality) {
        self.fit_shadows(
            allowed(world).shadow_resolution,
            shadow::count(quality.part(QualityPart::Shadows)),
        );
        // Soft edges would be large blurred pixels once the picture is enlarged.
        let samples = match self.since_grid < GRID_KEPT {
            true => 1,
            false => quality.samples(),
        };
        if samples != self.samples {
            self.samples = samples;
            self.pipelines.set_samples(self.samples);
            self.targets.clear();
            self.on_window = None;
            self.on_window_ready = false;
            // The programs of all materials follow, one per frame.
            self.warmed = 0;
            self.unseen.clear();
            self.unseen_to_warm.clear();
            self.ahead = None;
            self.since_unseen = UNSEEN_EVERY;
        }
    }

    /// How large the picture is drawn. A smaller or larger one is made to fit at the
    /// end.
    fn inner_size(&self, window: (u32, u32), quality: &Quality) -> (u32, u32) {
        let largest = self.largest_image as f32;
        let across = window.0.max(window.1).max(1) as f32;
        let least = match self.is_picture {
            true => (PICTURE_KEPT as f32 / across).min(1.0),
            false => 0.0,
        };
        let scale = quality.render_scale().max(least).min(largest / across);
        match scale == 1.0 {
            true => window,
            false => (
                ((window.0 as f32 * scale) as u32).max(1),
                ((window.1 as f32 * scale) as u32).max(1),
            ),
        }
    }

    /// Shows the shape of things instead of their materials.
    fn show_as(&mut self, world: &World, mode: ViewMode, views: &mut [View]) {
        for view in views {
            view.opaque.retain(|draw| {
                !matches!(
                    draw.pipeline,
                    Pipeline::Outline { .. } | Pipeline::Fur { .. }
                )
            });
            for draw in view.opaque.iter_mut().chain(&mut view.blended) {
                if let Pipeline::Mesh(look) = &mut draw.pipeline {
                    look.view = mode;
                    if let (ViewMode::Wire, Some(mesh)) = (mode, draw.mesh) {
                        self.prepare_edges(world, mesh);
                    }
                }
            }
            // A calm background instead of the sky, as modelling programs
            // have it.
            view.sky = false;
            view.clear = Some(Vec4::new(0.028, 0.03, 0.036, 1.0));
        }
    }

    /// Sends the lines and says how many points they have.
    fn upload_lines(&mut self, world: &World, eye: Option<&Eye>) -> u32 {
        let lines: Vec<LineVertex> = world
            .resource::<Lines>()
            .0
            .iter()
            .filter(|_| !self.is_picture)
            .chain(eye.map_or(&[][..], |eye| eye.lines))
            .flat_map(|line| [(line.from, line.color), (line.to, line.color)])
            .map(|(position, color)| LineVertex {
                position: position.into(),
                color: color.into(),
            })
            .collect();
        let bytes: &[u8] = bytemuck::cast_slice(&lines);
        if bytes.len() as u64 > self.lines.size() {
            let count = lines.len().next_power_of_two();
            self.lines = make_vertex_buffer::<LineVertex>(&self.device, count);
        }
        self.queue.write_buffer(&self.lines, 0, bytes);
        lines.len() as u32
    }

    fn prepare_overlay(&mut self, world: &World, window: (u32, u32), overlay: &[OverlayQuad]) {
        if overlay.is_empty() {
            return;
        }
        for quads in overlay.chunk_by(|a, b| a.image == b.image) {
            self.prepare_sprite(world, quads[0].image.map(|image| image.index));
        }
        let encode = !self.format.is_srgb();
        self.overlay
            .prepare(&self.device, &self.queue, window, encode, overlay);
    }

    /// Decides whether the picture needs a last step, and what that does.
    fn plan_finish(&mut self, world: &World, views: &mut [View], asked: Asked) -> Option<Finish> {
        let Asked {
            eye,
            look,
            quality,
            light,
            stretched,
        } = asked;
        let airy = self.airy;
        // The view whose camera is below water, if any.
        let dived = views.iter().position(|view| view.under_water);
        // Bumps that are painted into a flat surface have edges in its middle,
        // where the usual smoothing of outlines does not look.
        let painted_edges = views.iter().position(|view| {
            view.sky
                && view.opaque.iter().any(
                    |draw| matches!(draw.pipeline, Pipeline::Mesh(look) if look.relief && look.view == ViewMode::Material),
                )
        });
        if let Some(index) = painted_edges {
            views[index].globals.look_grain.w = 1.0;
        }
        // How many pixels high a letter is, if the picture is made of them.
        let in_letters = world.get_resource::<Ascii>().is_some_and(|ascii| ascii.0);
        if in_letters {
            let scale = world.get_resource::<WindowState>();
            let height = letter_height(scale.map_or(1.0, |window| window.scale_factor));
            for view in views.iter_mut() {
                view.globals.light_below.w = height;
            }
        }
        // The view whose look the finished picture gets: the one below water,
        // or else the first that shows a world.
        let finished = dived
            .or_else(|| {
                // A flat world has no sky. Small pictures of single things
                // are made without one too, and stay as they are.
                let is_world = |camera: &Camera| {
                    camera.sky || matches!(camera.projection, Projection::Orthographic { .. })
                };
                let plain = look.is_plain() && !in_letters && !airy;
                if plain || eye.is_some_and(|eye| !is_world(&eye.camera)) {
                    return None;
                }
                let with_sky = views.iter().position(|view| view.sky);
                with_sky.or((!views.is_empty()).then_some(0))
            })
            .or(painted_edges.filter(|_| eye.is_none_or(|eye| eye.camera.sky)))
            // The last step is also the one that stretches a smaller picture,
            // and the one that smooths edges when nothing else does.
            .or(((stretched || self.samples == 1) && !views.is_empty()).then_some(0))
            // And the one that turns true light into a picture for the screen.
            .or(light
                .then(|| views.iter().position(|view| view.sky))
                .flatten());
        if let Some(index) = finished {
            let smooth = &mut views[index].globals.look_grain.w;
            match quality.part(QualityPart::Antialiasing) {
                Detail::Off => *smooth = 0.0,
                Detail::Low | Detail::Ultra => *smooth = 1.0,
                _ => {}
            }
        }
        let glows = finished.is_some() && !look.is_plain() && look.bloom > 0.0;
        let airs = airy && light && finished.is_some_and(|index| views[index].depth);
        if let Some(index) = finished {
            views[index].globals.air.z = airs as u32 as f32;
        }
        // Only pictures that keep true light tell how bright things are.
        let meters = finished.is_some()
            && light
            && (look.adaptation > 0.0 || (look.blur > 0.0 && look.focus <= 0.0));
        if let (Some(index), true) = (finished, meters) {
            let now = world.resource::<Time>().elapsed;
            let key = (world.id(), views[index].camera.order);
            let before = self.metered.filter(|(known, _)| *known == key);
            let passed = before.map_or(f32::MAX, |(_, then)| (now - then).max(0.0) as f32);
            self.metered = Some((key, now));
            views[index].globals.lens.w = passed;
        } else if let Some(index) = finished {
            // Without the meter, as if everything were as usual.
            views[index].globals.lens.w = -1.0;
        }
        let view = finished?;
        let steps = [BloomStep::Bright, BloomStep::Across, BloomStep::Down].map(Pipeline::Bloom);
        let more = [(Pipeline::Meter, meters), (Pipeline::Air, airs)];
        let more = more
            .into_iter()
            .filter(|(_, used)| *used)
            .map(|(step, _)| step);
        for pipeline in steps.into_iter().chain([Pipeline::Finish]).chain(more) {
            self.pipelines.prepare(&self.device, pipeline);
        }
        Some(Finish {
            view,
            glows,
            airs,
            meters,
        })
    }

    fn send_instances(&mut self, instances: &[Instance]) {
        let bytes: &[u8] = bytemuck::cast_slice(instances);
        if bytes.len() as u64 > self.instances.size() {
            let count = instances.len().next_power_of_two();
            self.instances = make_vertex_buffer::<Instance>(&self.device, count);
        }
        self.queue.write_buffer(&self.instances, 0, bytes);
    }

    /// Draws everything that one camera sees, but not the last step.
    fn draw_view(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &View,
        slot: &ViewSlot,
        onto: &Onto,
    ) {
        let targets = onto.targets;
        for pass in &view.shadow_passes {
            self.draw_shadows(encoder, pass, slot);
        }
        if view.depth {
            self.draw_scene_depth(encoder, view, slot, targets);
        }
        if view.occlusion {
            self.draw_occlusion(encoder, slot, targets);
        }
        let load = match view.clear {
            // A plain color is no light.
            Some(color) if targets.light => {
                wgpu::LoadOp::Clear(self.clear_color(color.truncate().extend(0.0)))
            }
            Some(color) => wgpu::LoadOp::Clear(self.clear_color(color)),
            None if onto.is_first => wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            None => wgpu::LoadOp::Load,
        };
        // With mirrors the picture is drawn in steps, and each step can
        // read what the ones before it drew: first everything solid, then
        // shiny things again with what they mirror, then water and other
        // see-through things.
        // Each entry is where a step ends, and what it reads.
        let groups = slot.groups();
        let shiny = view.opaque.iter().any(|draw| draw.late);
        // Blending edges is a step too: it reads the picture of all solid
        // things, and see-through ones come on top.
        let after = view.water || view.seams || view.glass;
        let steps: &[(Stage, &wgpu::BindGroup)] = match (view.split, shiny, after) {
            (false, ..) if view.seams => &[
                (Stage::Shiny, &groups.early),
                (Stage::Blended, &groups.main),
            ],
            (false, ..) => &[(Stage::Blended, &groups.main)],
            (true, true, true) => &[
                (Stage::Plain, &groups.early),
                (Stage::Shiny, &groups.main),
                (Stage::Blended, &groups.last),
            ],
            (true, ..) => &[
                (Stage::Plain, &groups.early),
                (Stage::Blended, &groups.main),
            ],
        };
        let mut next = Stage::Plain;
        for (index, &(end, group)) in steps.iter().enumerate() {
            let (first, last) = (index == 0, index + 1 == steps.len());
            let kept = match index {
                0 => &targets.scene_color,
                _ => &targets.scene_color_shiny,
            };
            // With one sample there is nothing to resolve. The picture is
            // drawn in its place, and copied for the steps that read it.
            let (view_of_color, resolve_target) = match &targets.color {
                Some(color) => (color, Some(if last { onto.picture } else { kept })),
                None => (&targets.resolved, None),
            };
            if targets.color.is_none() && index > 0 {
                let before = match index {
                    1 => &targets.scene_color,
                    _ => &targets.scene_color_shiny,
                };
                encoder.copy_texture_to_texture(
                    targets.resolved.texture().as_image_copy(),
                    before.texture().as_image_copy(),
                    extent(targets.size),
                );
            }
            let store = match last {
                true => wgpu::StoreOp::Discard,
                false => wgpu::StoreOp::Store,
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: view_of_color,
                    depth_slice: None,
                    resolve_target,
                    ops: wgpu::Operations {
                        load: if first { load } else { wgpu::LoadOp::Load },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &targets.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: if first {
                            wgpu::LoadOp::Clear(1.0)
                        } else {
                            wgpu::LoadOp::Load
                        },
                        store,
                    }),
                    stencil_ops: Some(wgpu::Operations {
                        load: match first {
                            true => wgpu::LoadOp::Clear(0),
                            false => wgpu::LoadOp::Load,
                        },
                        store,
                    }),
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, group, &[]);
            let stages = [Stage::Plain, Stage::Shiny, Stage::Blended];
            for stage in stages
                .into_iter()
                .filter(|stage| (next..=end).contains(stage))
            {
                self.draw_stage(&mut pass, view, stage, onto.lines);
            }
            next = match end {
                Stage::Plain => Stage::Shiny,
                _ => Stage::Blended,
            };
        }
    }

    pub(super) fn draw_stage(
        &self,
        pass: &mut wgpu::RenderPass,
        view: &View,
        stage: Stage,
        lines: u32,
    ) {
        match stage {
            Stage::Plain => {
                if view.sky {
                    pass.set_pipeline(self.pipelines.get(Pipeline::Sky));
                    pass.draw(0..3, 0..1);
                }
                for draw in &view.opaque {
                    match (draw.late, draw.pipeline) {
                        (false, pipeline) => self.draw(pass, draw, pipeline),
                        (true, Pipeline::Mesh(look)) if view.shiny_twice => {
                            self.draw(pass, draw, look.mirrored_by_others());
                        }
                        _ => {}
                    }
                }
            }
            Stage::Shiny => {
                for draw in view.opaque.iter().filter(|draw| draw.late) {
                    self.draw(pass, draw, draw.pipeline);
                }
            }
            Stage::Blended => {
                if view.seams {
                    pass.set_pipeline(self.pipelines.get(Pipeline::Seams));
                    pass.draw(0..3, 0..1);
                }
                for draw in &view.blended {
                    self.draw(pass, draw, draw.pipeline);
                }
                if lines > 0 && view.lines {
                    pass.set_pipeline(self.pipelines.get(Pipeline::Lines));
                    pass.set_vertex_buffer(0, self.lines.slice(..));
                    pass.draw(0..lines, 0..1);
                }
            }
        }
    }

    /// Puts bloom, light in the air and the look onto the picture.
    fn draw_finish(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        finish: &Finish,
        targets: &Targets,
        // None leaves out the very last step.
        target: Option<&wgpu::TextureView>,
        passed: f32,
    ) {
        let globals = &self.views[finish.view].groups().early;
        let [(first, first_group), (second, second_group)] = &targets.bloom;
        // The glow: what is bright, spread sideways, then up and down. The
        // last step always runs and adds the result to the picture.
        let mut steps = Vec::new();
        if finish.meters {
            self.draw_meter(encoder, globals, targets, passed);
        }
        if finish.glows {
            steps = vec![
                (
                    Pipeline::Bloom(BloomStep::Bright),
                    first,
                    &targets.resolved_alone,
                ),
                (Pipeline::Bloom(BloomStep::Across), second, first_group),
                (Pipeline::Bloom(BloomStep::Down), first, second_group),
            ];
        }
        steps.extend(target.map(|target| (Pipeline::Finish, target, &targets.resolved_group)));
        if finish.airs {
            steps.insert(0, (Pipeline::Air, &targets.air, &targets.resolved_alone));
        }
        for (pipeline, into, image) in steps {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("finish"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: into,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(self.pipelines.get(pipeline));
            pass.set_bind_group(0, globals, &[]);
            pass.set_bind_group(1, image, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    /// Sends the part of the snow trails that changed.
    pub(super) fn upload_trails(&mut self, world: &mut World) {
        let Some(mut trails) = world.get_resource_mut::<SnowTrails>() else {
            return;
        };
        let trails = trails.bypass_change_detection();
        if !std::mem::replace(&mut self.has_trails, true) {
            trails.send_all();
        }
        let Some(update) = trails.take_update() else {
            return;
        };
        let [left, top, right, bottom] = update.changed;
        let texel = self.trails.format().block_copy_size(None).unwrap_or(2);
        let row = update.resolution * texel;
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                origin: wgpu::Origin3d {
                    x: left,
                    y: top,
                    z: 0,
                },
                ..self.trails.as_image_copy()
            },
            update.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: (top * row + left * texel) as u64,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
            extent((right - left, bottom - top)),
        );
    }

    pub(super) fn upload_bones(&mut self, mut bones: Vec<Vec4>) {
        if bones.is_empty() {
            return;
        }
        let height = (bones.len() as u32).div_ceil(BONES_WIDTH);
        bones.resize((height * BONES_WIDTH) as usize, Vec4::ZERO);
        if NOISE_ROWS + height > self.bones.height() {
            let rows = height.next_power_of_two();
            self.bones = make_bone_texture(&self.device, &self.queue, rows);
            // They refer to the old texture.
            self.views.clear();
            self.renewed += 1;
            self.forget_around_slot();
        }
        write_rows(&self.queue, &self.bones, NOISE_ROWS, &bones);
    }
}

/// Puts what was drawn with several samples per pixel onto another picture once more.
fn resolve(encoder: &mut wgpu::CommandEncoder, from: &wgpu::TextureView, onto: &wgpu::TextureView) {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("resolve"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: from,
            depth_slice: None,
            resolve_target: Some(onto),
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
}

/// How the first camera draws pixel art, if it does. The picture in letters has a grid of
/// its own.
fn pixel_grid(world: &mut World, window: (u32, u32)) -> Option<PixelGrid> {
    if world.get_resource::<Ascii>().is_some_and(|ascii| ascii.0) {
        return None;
    }
    let mut cameras = world.query::<(&Camera, &GlobalTransform)>();
    let first = cameras
        .iter(world)
        .min_by_key(|(camera, _)| camera.order)
        .map(|(camera, place)| (*camera, place.0));
    let (camera, place) = first?;
    let place = place.w_axis.truncate().truncate();
    PixelGrid::new(&camera, place, window, shows_pixels(world))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_go_by_the_display() {
        // Usual displays, dense ones, and phones.
        for (scale, height) in [
            (0.0, 8.0),
            (1.0, 8.0),
            (1.25, 8.0),
            (1.5, 16.0),
            (2.0, 16.0),
            (2.625, 16.0),
            (3.0, 16.0),
            (4.0, 24.0),
        ] {
            assert_eq!(letter_height(scale), height, "{scale}");
        }
    }
}
