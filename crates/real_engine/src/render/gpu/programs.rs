//! Which shader programs are built, and when.

use super::*;

/// After how many pictures it is looked again for things that nothing shows yet.
pub(super) const UNSEEN_EVERY: u32 = 10;

/// How long a picture may prepare what nothing needs yet.
const TIME_AHEAD: std::time::Duration = std::time::Duration::from_millis(3);

/// Stands for a number of materials when some were left for the next picture.
const SOME_LEFT: usize = usize::MAX;

/// The version of the shader file that a material needs.
fn version_of(world: &World, material: &Material) -> Option<u64> {
    let handle = material
        .shader
        .filter(|_| material.surface.takes_shader())?;
    let (shader, version) = world.resource::<Assets<Shader>>().versioned(handle.index)?;
    Some(shader.identity(version))
}

/// Which shader file a material is drawn with, and gets that ready. What a
/// graphics card or a browser finds wrong with it goes to the console.
pub(super) fn learn(
    pipelines: &mut Pipelines,
    device: &wgpu::Device,
    world: &World,
    material: &Material,
) -> Own {
    let shaders = world.resource::<Assets<Shader>>();
    let handle = material.shader.filter(|_| material.surface.takes_shader());
    let Some((handle, (shader, version))) =
        handle.and_then(|handle| Some((handle, shaders.versioned(handle.index)?)))
    else {
        return Own::None;
    };
    let version = shader.identity(version);
    let own = pipelines.learn(device, (Some(handle.index), version), shader);
    if own == Own::Broken {
        if let Some(problem) = pipelines.new_problem(version) {
            let name = shaders.name(handle).unwrap_or("a shader");
            log::error!("{name}: {problem}");
        }
    }
    own
}

impl Renderer {
    /// Now and then, looks for programs that something switched off would need.
    pub(super) fn look_for_unseen(&mut self, world: &mut World, quality: &Quality) {
        let preloads = self.arriving.is_some() || world.contains_resource::<Preload>();
        if preloads && !self.only_shown {
            self.since_unseen += 1;
            if self.since_unseen > UNSEEN_EVERY {
                self.since_unseen = 0;
                let look = allowed(world).look;
                let light = self.pipelines.keeps_light();
                self.prepare_unseen(world, light, &look, quality);
            }
        }
    }

    /// What a scene will show once all of it is there. Its materials arrive before its
    /// water does, and the first programs without water would be made for nothing.
    pub(super) fn expected(&self, world: &World) -> Features {
        if !self.pipelines.reads_slowly() {
            return Features::ALL;
        }
        let materials = world.resource::<Assets<Material>>();
        let mut lights = world.try_query::<&BouncedLight>();
        Features {
            clouds: allowed(world).skybox.clouds > 0.0,
            water: materials
                .iter()
                .any(|(_, material)| material.surface == Surface::Water),
            bounce: lights
                .as_mut()
                .is_some_and(|all| all.iter(world).any(|light| light.strength > 0.0)),
            mirrors: allowed(world).reflections,
        }
    }

    /// Building a program takes long enough to make a game stop for a
    /// moment, most of all in a browser. So the programs of all materials
    /// are built soon after the materials arrive, and not when something
    /// with a new look first comes into view. One per frame: all at once
    /// kept the first picture of a large scene away for many seconds
    /// where the browser has to translate every program first.
    pub(super) fn warm_programs(&mut self, world: &World, quality: &Quality) {
        let has_relief = self.has_relief(world);
        let materials = world.resource::<Assets<Material>>();
        if materials.count() != self.warmed {
            let is_first = std::mem::replace(&mut self.warmed, materials.count()) == 0;
            let spare = world.get_resource::<SpareMaterials>();
            let spare = spare.map_or(&[][..], |spare| &spare.0);
            let mut has_time = true;
            for (handle, material) in materials.iter() {
                if spare.contains(&handle) {
                    continue;
                }
                let is_new = version_of(world, material)
                    .is_some_and(|version| !self.pipelines.has_read(version));
                if is_new && self.pipelines.reads_slowly() {
                    if !has_time {
                        self.warmed = SOME_LEFT;
                        continue;
                    }
                    has_time = false;
                }
                let own = learn(&mut self.pipelines, &self.device, world, material);
                let mut look = Look::new(material, own, false, false).sketched(quality);
                // Without this, WebGL2 spent 20 seconds on a program that it
                // never uses.
                look.relief &= has_relief;
                let all = [
                    Some(Pipeline::Mesh(look)),
                    look.shadow(),
                    look.depth(false),
                    material.has_outline().then(|| look.outline()).flatten(),
                    material.has_fur().then(|| look.fur()).flatten(),
                ];
                for pipeline in all.into_iter().flatten() {
                    if !self.pipelines.is_made(pipeline) && !self.to_warm.contains(&pipeline) {
                        self.to_warm.push(pipeline);
                    }
                }
            }
            let melts = materials.iter().any(|(handle, material)| {
                matches!(material.surface, Surface::Rock | Surface::Melt)
                    && !world
                        .get_resource::<SpareMaterials>()
                        .is_some_and(|spare| spare.0.contains(&handle))
            });
            if melts {
                self.prepare_melt();
            }
            if is_first {
                // The first picture waits for it, as for all it needs. Otherwise the game stops
                // for a moment when its objects stand still for the first time, in the next one.
                self.pipelines.prepare(&self.device, Pipeline::StillShadows);
            }
        }
        if self.arriving.is_none() && world.contains_resource::<Uploads>() {
            self.arriving = Some(Arriving::default());
        }
        if self.only_shown {
            return;
        }
        if let Some(pipeline) = self.to_warm.pop() {
            match self.pipelines.has_to_wait(pipeline) {
                true => self.to_warm.insert(0, pipeline),
                false => self.pipelines.warm(&self.device, pipeline),
            }
            // Where threads make them, all of those that are free get one.
            while self.pipelines.makes_beside() {
                let Some(pipeline) = self.to_warm.pop() else {
                    break;
                };
                if self.pipelines.has_to_wait(pipeline) {
                    self.to_warm.push(pipeline);
                    break;
                }
                self.pipelines.warm(&self.device, pipeline);
            }
        } else if let Some((pipeline, light)) = self.unseen_to_warm.pop() {
            match self.pipelines.has_to_wait(pipeline) {
                true => self.unseen_to_warm.insert(0, (pipeline, light)),
                false => self.pipelines.warm_for(&self.device, pipeline, light),
            }
        } else if let Some(list) = world.get_resource::<ShadersAhead>() {
            self.build_ahead(list);
        }
    }

    /// Gives the threads what the game needed another time, as much as fits into a picture.
    fn build_ahead(&mut self, list: &ShadersAhead) {
        if !self.pipelines.makes_beside() {
            return;
        }
        if !self.ahead.as_ref().is_some_and(|(known, _)| known.is(list)) {
            self.ahead = Some((list.clone(), 0));
        }
        let Some((_, at)) = &mut self.ahead else {
            return;
        };
        let begun = web_time::Instant::now();
        while let Some((pipeline, light)) = list.uses().get(*at).copied() {
            if begun.elapsed() > TIME_AHEAD || self.pipelines.has_to_wait(pipeline) {
                return;
            }
            *at += 1;
            if let Some(mark) = pipeline.own() {
                let Some(shader) = list.of(mark) else {
                    continue;
                };
                self.pipelines.learn(&self.device, (None, mark), shader);
            }
            self.pipelines.warm_ahead(&self.device, (pipeline, light));
        }
    }

    /// Writes down what was needed.
    pub(super) fn note_shaders(&mut self, world: &mut World) {
        let Some(mut used) = world.get_resource_mut::<UsedShaders>() else {
            return;
        };
        let progress = self.pipelines.progress();
        if progress == self.noted {
            return;
        }
        self.noted = progress;
        if self.pipelines.note(&mut used.list) {
            used.changes += 1;
        }
    }

    /// Gets everything ready that the views draw: programs, the order of what is
    /// see-through, and outlines.
    pub(super) fn prepare_draws(&mut self, world: &World, views: &[View]) {
        let seams = views.iter().any(|view| view.seams);
        if seams {
            self.pipelines.prepare(&self.device, Pipeline::Seams);
        }
        for draw in views.iter().flat_map(|view| &view.blended) {
            if let Some(mesh) = draw.mesh {
                self.keep_order(world, mesh);
            }
        }
        for draw in views.iter().flat_map(|view| &view.opaque) {
            if let (Pipeline::Outline { .. }, Some(mesh)) = (draw.pipeline, draw.mesh) {
                self.prepare_outline(world, mesh);
            }
        }
        let passes = views.iter().flat_map(|view| &view.shadow_passes);
        for draw in passes.flat_map(|pass| &pass.casters) {
            if let Pipeline::Mesh(look) = draw.pipeline {
                if let Some(shadow) = look.shadow() {
                    self.pipelines.prepare(&self.device, shadow);
                }
            }
        }
        for draw in views
            .iter()
            .flat_map(|view| view.opaque.iter().chain(&view.blended))
        {
            self.pipelines.prepare(&self.device, draw.pipeline);
            if let Pipeline::Mesh(look) = draw.pipeline {
                let others = [
                    look.shadow(),
                    look.depth(false),
                    look.depth(true).filter(|_| seams),
                ];
                for other in others.into_iter().flatten() {
                    self.pipelines.prepare(&self.device, other);
                }
            }
        }
        for view in views.iter().filter(|view| view.shiny_twice) {
            for draw in view.opaque.iter().filter(|draw| draw.late) {
                if let Pipeline::Mesh(look) = draw.pipeline {
                    self.pipelines
                        .prepare(&self.device, look.mirrored_by_others());
                }
            }
        }
        if views
            .iter()
            .flat_map(|view| &view.shadow_passes)
            .any(|pass| pass.keep)
        {
            self.pipelines.prepare(&self.device, Pipeline::StillShadows);
            if self.still_shadows.is_none() {
                let ShadowMaps { size, each, .. } = &self.shadow_maps;
                let maps = ShadowMaps::new(&self.device, "still shadows", *size, each.len());
                self.still_shadows = Some(maps);
            }
        }
        if views.iter().any(|view| view.occlusion) {
            self.pipelines.prepare(&self.device, Pipeline::Occlusion);
            self.pipelines
                .prepare(&self.device, Pipeline::OcclusionBlur);
        }
    }

    /// Takes out of the views what has no program yet. What only lacks the one for its shadow is
    /// shown without a shadow. Says how many objects and shadows that are.
    pub(super) fn leave_out(&mut self, views: &mut [View]) -> u32 {
        let count =
            |draws: &[Draw]| -> usize { draws.iter().map(|draw| draw.instances.len()).sum() };
        let (mut things, mut shadows) = (0, 0);
        for view in views {
            let twice = view.shiny_twice;
            let is_ready = |draw: &Draw| match draw.pipeline {
                Pipeline::Mesh(look) => {
                    let has = |look| self.pipelines.has(Pipeline::Mesh(look));
                    let other = match look.mirrored_by_others() {
                        Pipeline::Mesh(other) if twice && draw.late => has(other),
                        _ => true,
                    };
                    has(look) && other
                }
                other => self.pipelines.has(other),
            };
            for draws in [&mut view.opaque, &mut view.blended] {
                things += count(draws);
                draws.retain(is_ready);
                things -= count(draws);
            }
            for pass in &mut view.shadow_passes {
                shadows += count(&pass.casters);
                pass.casters.retain(|draw| match draw.pipeline {
                    Pipeline::Mesh(look) => look
                        .shadow()
                        .is_none_or(|shadow| self.pipelines.has(shadow)),
                    _ => true,
                });
                shadows -= count(&pass.casters);
            }
        }
        if shadows > 0 {
            // Or the maps of what stands still would never get it.
            self.kept.forget();
        }
        (things + shadows) as u32
    }

    /// Lets the browser of this canvas translate programs on the side.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn make_programs_aside(&mut self, canvas: &wasm_bindgen::JsValue) {
        use super::aside::Aside;
        let aside = match self.device.adapter_info().backend {
            wgpu::Backend::Gl => Aside::webgl(canvas),
            _ => {
                let device = self.device.as_webgpu();
                device.and_then(|device| Aside::webgpu(wasm_bindgen::JsValue::from(device)))
            }
        };
        if let Some(aside) = aside {
            self.pipelines.make_aside(&self.device, aside);
        }
    }

    #[cfg(test)]
    pub(in crate::render) fn act_like_browser(&mut self, exact: bool) {
        let aside = super::aside::Aside { exact };
        self.pipelines.make_aside(&self.device, aside);
    }

    /// As if threads never finished a program, until it is called again.
    #[cfg(test)]
    pub(in crate::render) fn hold_programs(&mut self, held: bool) {
        self.pipelines.hold(held);
    }

    /// Brings to the graphics card what no picture shows yet, but the next one might:
    /// objects that are switched off, and what the other styles show instead of others.
    /// So nothing stops when a game switches. Large things come little by little.
    pub(super) fn prepare_unseen(
        &mut self,
        world: &mut World,
        light: bool,
        look: &crate::render::Look,
        quality: &Quality,
    ) {
        let mut shapes = world
            .query_filtered::<(&MeshRenderer, Option<&LowPoly>, Has<Disabled>), Allow<Disabled>>();
        let shapes: Vec<(MeshRenderer, Option<LowPoly>, bool)> = shapes
            .iter(world)
            .map(|(shown, low, off)| (*shown, low.copied(), off))
            .collect();
        let mut sprites = world.query_filtered::<&Sprite, (Without<Standing>, Allow<Disabled>)>();
        let mut images: HashSet<Option<Handle<Image>>> =
            sprites.iter(world).map(|sprite| sprite.image).collect();
        let mut tiles = world.query_filtered::<&TileBlock, Allow<Disabled>>();
        let mut tiles: Vec<TileBlock> = tiles.iter(world).copied().collect();
        let world = &*world;

        let materials = world.resource::<Assets<Material>>();
        let is_grass = |handle| {
            let material = materials.get(handle);
            material.is_some_and(|material| material.surface == Surface::Grass)
        };
        let simple = world.get_resource::<SimpleMeshes>();
        let mut meshes: BTreeSet<u32> = BTreeSet::new();
        let mut used: BTreeSet<u32> = BTreeSet::new();
        for (shown, low, _) in &shapes {
            let pairs = [
                Some((shown.mesh, shown.material)),
                low.map(|low| (low.mesh, low.material)),
            ];
            for (mesh, material) in pairs.into_iter().flatten() {
                let instead = simple.and_then(|simple| simple.get(mesh));
                let grass = is_grass(material);
                meshes.insert(match grass {
                    true => plants_of(mesh.index),
                    false => mesh.index,
                });
                if let Some(instead) = instead {
                    meshes.insert(instead.index);
                } else if grass && low.is_none_or(|low| low.mesh == mesh) {
                    meshes.insert(mesh.index);
                }
                used.insert(material.index);
            }
        }
        if let Some(parts) = world.get_resource::<StandingParts>() {
            let (shapes, looks) = parts.all();
            meshes.extend(shapes.map(|mesh| mesh.index));
            used.extend(looks.map(|material| material.index));
        }
        if let Some(pixels) = world.get_resource::<PixelImages>() {
            let others = images.iter().filter_map(|image| pixels.get((*image)?));
            let others: Vec<_> = others.map(Some).collect();
            images.extend(others);
            let others = tiles.iter().filter_map(|block| {
                let pictures = pixels.get(block.pictures)?;
                Some(TileBlock { pictures, ..*block })
            });
            let others: Vec<_> = others.collect();
            tiles.extend(others);
        }
        for mesh in meshes {
            self.prepare_mesh(world, mesh);
        }
        for material in &used {
            self.prepare_material(world, *material, None);
        }
        for image in &images {
            self.prepare_sprite(world, image.map(|image| image.index));
        }
        for block in &tiles {
            self.prepare_tiles(world, block);
        }

        // A world without a sky is drawn into another kind of picture than one with it,
        // and each needs programs of its own.
        let mut wanted = Vec::new();
        let steps = [BloomStep::Bright, BloomStep::Across, BloomStep::Down];
        let is_off = |(.., off): &(MeshRenderer, Option<LowPoly>, bool)| *off;
        if !light && self.wants_light(look, quality) && shapes.iter().any(is_off) {
            let has_relief = self.has_relief(world);
            for index in &used {
                let Some((material, _)) = materials.versioned(*index) else {
                    continue;
                };
                let own = learn(&mut self.pipelines, &self.device, world, material);
                let mut look = Look::new(material, own, false, false).sketched(quality);
                look.relief &= has_relief;
                wanted.push((Pipeline::Mesh(look), true));
            }
            wanted.push((Pipeline::Sky, true));
            wanted.extend(steps.map(|step| (Pipeline::Bloom(step), true)));
        }
        let kinds = match light || self.wants_light(look, quality) {
            true => &[true, false][..],
            false => &[false][..],
        };
        for kind in kinds {
            if !images.is_empty() {
                wanted.push((Pipeline::Sprite, *kind));
            }
            if !tiles.is_empty() {
                wanted.push((Pipeline::Tiles, *kind));
            }
        }
        if !images.is_empty() || !tiles.is_empty() {
            let flat = [
                Pipeline::Lines,
                Pipeline::Billboard { additive: false },
                Pipeline::Billboard { additive: true },
            ];
            wanted.extend(flat.map(|pipeline| (pipeline, false)));
            wanted.extend(steps.map(|step| (Pipeline::Bloom(step), false)));
        }
        // It also makes pictures of letters.
        wanted.push((Pipeline::Finish, false));
        for pipeline in wanted {
            if self.unseen.insert(pipeline) {
                self.unseen_to_warm.push(pipeline);
            }
        }
    }

    /// Whether a view with a sky would keep true light.
    pub(super) fn wants_light(&self, look: &crate::render::Look, quality: &Quality) -> bool {
        let glow = quality.part(QualityPart::Glow) != Detail::Off;
        let needed = self.airy
            || !look.is_plain()
                && (look.bloom > 0.0
                    || look.exposure != 1.0
                    || look.blur > 0.0
                    || look.adaptation > 0.0);
        let stays = self.light && (glow || quality.auto_tune);
        self.can_light && (stays || (glow && needed))
    }

    /// Whether this picture of a world keeps true light. Only glow and exposure
    /// need it. It does not go back and forth: building the programs for the
    /// other kind takes a browser seconds, so a scene keeps what it has when
    /// the look turns plain or a slow computer steps down by itself.
    pub(super) fn keeps_light(
        &mut self,
        views: &[View],
        look: &crate::render::Look,
        quality: &Quality,
    ) -> bool {
        let wanted = self.wants_light(look, quality);
        if wanted == self.light {
            return wanted;
        }
        let slow = matches!(
            self.device.adapter_info().backend,
            wgpu::Backend::Gl | wgpu::Backend::BrowserWebGpu
        );
        if slow && self.pipelines.knows(self.light) {
            // In a browser one program per picture, and the change once all of
            // them are there.
            self.pipelines.set_light(&self.device, wanted);
            let draws = views
                .iter()
                .flat_map(|view| view.opaque.iter().chain(&view.blended))
                .map(|draw| draw.pipeline);
            let needed: Vec<Pipeline> = draws.chain([Pipeline::Seams]).collect();
            let mut missing = needed
                .into_iter()
                .filter(|pipeline| !self.pipelines.is_made(*pipeline));
            if let Some(pipeline) = missing.next() {
                self.pipelines.warm(&self.device, pipeline);
                return self.light;
            }
        }
        self.light = wanted;
        // The other materials follow.
        self.warmed = 0;
        wanted
    }

    /// Whether the ground looks deep now: programs with relief take the longest
    /// to build, so they are only made where they are used.
    pub(super) fn has_relief(&self, world: &World) -> bool {
        self.can_relief
            && allowed(world).relief > 0.0
            && world.get_resource::<ArtStyle>() != Some(&ArtStyle::LowPoly)
    }
}
