//! Playing the game, and what happens in every picture.

use super::{Pace, Play, Tab, Workspace};
use crate::document::Id;
use egui::Context;
use real_engine::prelude::*;
use real_engine::render::{Eye, Renderer};
use real_runtime::{follow_shaders, NetSettings, OnLayers, BUILTIN_MATERIALS, SHADER_LIST};
use real_scene::SaveStore;
use real_script::Saves;
use std::time::{Duration, Instant};
use winit::event::{ElementState, WindowEvent};

/// Frames until a scene that was just opened or saved is pictured for the hub,
/// so that opening stays quick and water and sky have settled.
pub(super) const PORTRAIT_AFTER: u32 = 30;

/// How often to look for files that were changed by other programs.
const LOOK_AFTER: Duration = Duration::from_secs(1);

impl Workspace {
    pub fn start(&mut self) {
        if self.prefab().is_some() {
            self.say("Go back to the scene to play it");
            return;
        }
        self.commit();
        self.live.follow(&self.document);
        let mut live = self
            .live
            .play(self.setup, &self.document, &self.scene_name, self.silent);
        // Trying the game out does not touch what a player of it has saved.
        let store = SaveStore::new(self.project.path(".editor/saves"));
        live.app.insert_resource(Saves::new(Some(store)));
        live.app.insert_resource(self.project.settings.frame_rate());
        self.use_input(&mut live.app.world);
        // An exported game brings the list along.
        let shaders = self.project.path(SHADER_LIST);
        let known = std::fs::read(&shaders).unwrap_or_default();
        follow_shaders(&mut live.app, known, shaders);
        live.app.insert_resource(NetSettings {
            game: self.project.settings.name.clone(),
            lobby: self.project.settings.lobby.clone(),
            relay_only: self.project.settings.relay_only,
            trouble: self.company.trouble(),
        });
        self.play = Some(Play {
            live,
            paused: false,
            step: false,
            pace: Pace::default(),
        });
        self.set_quality(self.quality);
        self.gizmo.release();
        self.rename = None;
        self.game_focus = true;
        self.room_starts();
        self.show = Some(Tab::Game);
        if let Err(problem) = self.invite() {
            log::error!("{problem}");
            self.say("The other players could not start, see the console");
        }
    }

    pub fn stop(&mut self) {
        self.company.close();
        if self.play.take().is_some() {
            self.game_focus = false;
            self.room_ends();
            self.show = Some(Tab::Scene);
        }
    }

    /// Whether the game wants to hide and hold the mouse.
    pub fn holds_mouse(&self) -> bool {
        self.game_focus
            && self.play.as_ref().is_some_and(|play| {
                let state = play.live.app.world.resource::<WindowState>();
                state.cursor_locked && !play.paused
            })
    }

    /// Passes input on to the running game.
    pub fn window_event(&mut self, event: &WindowEvent, pixels_per_point: f32) {
        self.input.listen_to(event);
        let (focus, rect) = (self.game_focus, self.game_rect);
        let Some(play) = &mut self.play else {
            return;
        };
        let mut input = play.live.app.world.resource_mut::<Input>();
        // Releases always arrive, so that no key stays down forever.
        let released = match event {
            WindowEvent::KeyboardInput { event, .. } => event.state == ElementState::Released,
            WindowEvent::MouseInput { state, .. } => *state == ElementState::Released,
            WindowEvent::Focused(_) => true,
            _ => false,
        };
        if focus || released {
            input.window_event(event);
        }
        let moves = matches!(
            event,
            WindowEvent::CursorMoved { .. } | WindowEvent::Touch(_)
        );
        if moves && focus {
            let corner = rect.min.to_vec2() * pixels_per_point;
            input.cursor -= Vec2::new(corner.x, corner.y);
        }
    }

    /// Everything that happens after the panels were shown.
    pub fn finish_frame(&mut self, context: &Context, delta: f32) {
        let busy = context.egui_is_using_pointer() || context.text_edit_focused();
        if !busy {
            self.commit();
            self.save_theme();
            self.save_input();
        }
        self.finish_input();
        self.work_on_library(context, delta);
        self.finish_nodes();
        self.settle();
        let document = &self.document;
        self.selection.retain(|&id| document.get(id).is_some());
        if let Some(name) = &self.material {
            let known = BUILTIN_MATERIALS.contains(&name.as_str());
            let known = known || name.contains('#');
            if !known && !document.materials.contains_key(name) {
                self.material = None;
            }
        }
        self.live.follow(document);
        self.live.light(!self.opened.is_empty());
        if self.play.is_none() {
            let world = &mut self.live.app.world;
            if self.was_animated && !self.animate {
                real_animation::reset(world);
            }
            self.was_animated = self.animate;
            real_animation::preview(world, self.animate.then_some(delta));
            let eye = self.camera.transform().w_axis.truncate();
            if real_terrain::refresh(world, Some(eye)) {
                context.request_repaint();
            }
            // Before the paths, which can lie on it.
            if real_runtime::refresh_geometry(world, false) {
                context.request_repaint();
            }
            real_paths::refresh(world);
            real_tiles::refresh(world);
            if real_runtime::refresh_pictures(world, delta) {
                self.collect_names();
            }
            real_runtime::refresh_fake_3d(&mut self.live.app.world);
        }
        self.live.app.update_transforms();

        let pixels = context.pixels_per_point();
        let size = self.interface_size(pixels);
        let world = &mut self.shown().app.world;
        let mut state = world.resource_mut::<WindowState>();
        (state.width, state.height) = size;
        state.scale_factor = pixels;
        let (is_screen, was_turned) = self.screen_for_game();
        let mut wants_screen = is_screen;
        if let Some(play) = &mut self.play {
            let world = &mut play.live.app.world;
            let mut state = world.resource_mut::<WindowState>();
            state.fullscreen = is_screen;
            state.focused = self.game_focus;
            state.cursor_held = state.cursor_locked && state.focused && !play.paused;
            let step = std::mem::take(&mut play.step);
            let result = match (play.paused, step) {
                (false, _) => {
                    let start = Instant::now();
                    let result = play.live.tick(delta);
                    let work = start.elapsed().as_secs_f32() * 1000.0;
                    play.pace.add(delta, work);
                    result
                }
                (true, true) => play.live.tick(1.0 / 60.0),
                (true, false) => Ok(()),
            };
            let file = self
                .opened
                .last()
                .map_or(&self.scene_name, |open| &open.name);
            crate::console::find_objects(|entity| play.live.about(entity, file));
            if !was_turned {
                wants_screen = play.live.app.world.resource::<WindowState>().fullscreen;
            }
            let ended = play.live.app.should_exit();
            if let Err(problem) = result {
                log::error!("the game crashed: {problem}");
                self.say("The game crashed, see the console");
                self.stop();
            } else if ended {
                self.stop();
            }
        } else {
            let world = &mut self.live.app.world;
            // Water and grass move while editing.
            world.resource_mut::<Time>().elapsed += delta as f64;
            real_particles::preview(world, delta);
            real_ui::arrange(world);
        }
        if self.play.is_some() {
            self.screen_from_game(wants_screen);
        }
        self.show_walking(context);
        self.autosave();
        if self.looked.elapsed() > LOOK_AFTER {
            self.refresh();
        }
    }

    /// Whether something moves in the views although nobody touches anything.
    pub fn moves(&mut self) -> bool {
        if self.play.as_ref().is_some_and(|play| !play.paused) {
            return true;
        }
        if self.views.iter().all(|view| view.size.0 == 0) {
            return false;
        }
        let animate = self.animate;
        let world = &mut self.shown().app.world;
        let sky = &world.resource::<Environment>().skybox;
        if sky.clouds > 0.0 && sky.cloud_speed != 0.0 || sky.stars > 0.0 || sky.aurora > 0.0 {
            return true;
        }
        let mut particles = world.query::<&real_particles::ParticleEmitter>();
        if particles.iter(world).next().is_some() {
            return true;
        }
        let mut figures = world.query::<&real_animation::AnimationPlayer>();
        let mut sprites = world.query::<&real_animation::SpriteAnimation>();
        if animate && (figures.iter(world).next().is_some() || sprites.iter(world).next().is_some())
        {
            return true;
        }
        let mut shapes = world.query::<&MeshRenderer>();
        let materials = world.resource::<Assets<Material>>();
        shapes.iter(world).any(|shape| {
            materials.get(shape.material).is_some_and(|material| {
                matches!(material.surface, Surface::Water | Surface::Grass)
                    || material.shader.is_some()
            })
        })
    }

    /// Brings the layer that shows where figures can walk up to date.
    fn show_walking(&mut self, context: &Context) {
        let (editing, two_d) = (self.play.is_none(), self.camera.two_d);
        let eye = self.camera.transform().w_axis.truncate();
        let live = match &mut self.play {
            Some(play) => &mut play.live,
            None => &mut self.live,
        };
        let is_agent = |id: &Id| {
            let entity = live.entity(*id)?;
            live.app.world.get::<real_nav::NavAgent>(entity)?;
            Some(entity)
        };
        let chosen = self.selection.iter().find_map(is_agent);
        if self.walking.refresh(live, editing, chosen, eye, two_d) {
            context.request_repaint();
        }
    }

    /// Asks for a last picture before the scene is left, if it is worth one.
    /// Changes that were not saved do not belong into it, nor does a prefab.
    pub fn wants_last_portrait(&mut self) -> bool {
        let wanted = self.is_drawn
            && self.prefab().is_none()
            && !self.left_pictured
            && (self.portrait_in.is_some() || !self.is_changed());
        if wanted {
            self.left_pictured = true;
            self.portrait_in = Some(0);
        }
        wanted
    }

    /// Draws the scene for the hub, as the editor showed it last. In 2D the
    /// game's own camera frames it better.
    pub fn render_portrait(
        &mut self,
        renderer: &mut Renderer,
        target: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        self.live.follow(&self.document);
        let eye = self.camera.transform().w_axis.truncate();
        real_terrain::refresh(&mut self.live.app.world, Some(eye));
        real_runtime::refresh_geometry(&mut self.live.app.world, true);
        real_paths::refresh(&mut self.live.app.world);
        real_tiles::refresh(&mut self.live.app.world);
        real_runtime::refresh_pictures(&mut self.live.app.world, 0.0);
        self.live.app.update_transforms();
        let world = &mut self.live.app.world;
        let mut cameras = world.query::<(&Camera, &GlobalTransform)>();
        let two_d = self.camera.two_d;
        let first = cameras
            .iter(world)
            .filter(|_| two_d)
            .min_by_key(|(camera, _)| camera.order)
            .map(|(camera, transform)| (*camera, transform.0));
        let (camera, transform) = first.unwrap_or((self.camera.camera(), self.camera.transform()));
        let eye = Eye {
            camera,
            transform,
            lines: &[],
            overlay: &[],
            surroundings: false,
            layers: Layers::FIRST,
        };
        write_letters(world, &eye, size);
        renderer.render_eye(world, target, size, &eye);
    }

    /// Draws the game as a window of `size` pixels would show it, with the
    /// interface laid out for that size.
    pub fn render_game_as(
        &mut self,
        renderer: &mut Renderer,
        target: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        let before = self.arrange_game_for(size, 1.0);
        self.render(1, renderer, target, size);
        self.arrange_game_for((before.0, before.1), before.2);
    }

    /// Lays the interface out for a window, and says what the window was.
    pub fn arrange_game_for(&mut self, size: (u32, u32), scale: f32) -> (u32, u32, f32) {
        let world = &mut self.shown().app.world;
        let mut state = world.resource_mut::<WindowState>();
        let before = (state.width, state.height, state.scale_factor);
        (state.width, state.height, state.scale_factor) = (size.0, size.1, scale);
        real_ui::arrange(world);
        before
    }

    /// Draws one of [`Self::views`].
    pub fn render(
        &mut self,
        view: usize,
        renderer: &mut Renderer,
        target: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        let interface = match view {
            0 => self.interface_quads(size),
            _ => Vec::new(),
        };
        let eye = Eye {
            camera: self.camera.camera(),
            transform: self.camera.transform(),
            lines: &self.lines,
            overlay: &interface,
            surroundings: true,
            layers: OnLayers::ALL | crate::walking::LAYER,
        };
        let live = match &mut self.play {
            Some(play) => &mut play.live,
            None => &mut self.live,
        };
        let world = &mut live.app.world;
        if view == 0 {
            write_letters(world, &eye, size);
            renderer.render_eye(world, target, size, &eye);
        } else {
            real_ui::write(world);
            renderer.render(world, target, size);
        }
    }
}

/// Texts in the world are painted for the camera that looks at them.
fn write_letters(world: &mut World, eye: &Eye, size: (u32, u32)) {
    let screen = Vec2::new(size.0 as f32, size.1 as f32);
    real_ui::write_for(world, Some((eye.camera, eye.transform)), screen);
}
