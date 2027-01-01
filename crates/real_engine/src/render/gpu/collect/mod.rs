//! Reads the scene and builds the list of what every camera draws.

mod flat;
mod scene;
mod shadows;
mod solid;

use super::*;
use flat::merge;
use scene::{largest_scale, Scene, Seer};
pub(super) use scene::{layers_of, ReadModels};
use solid::Solid;

/// How much larger than its mesh something is taken to be when bones, wind or
/// waves move it, and how many meters are added on top.
pub(super) const MOVING_ROOM: f32 = 1.5;
/// For things that a shader puts anywhere, see [`AlwaysDrawn`].
pub(super) const ROOM_EVERYWHERE: f32 = 1e4;
pub(super) const MOVING_MARGIN: f32 = 2.0;
/// Things larger than this on the screen, in pixels, are shown in full anyway.
pub(super) const LARGE: f32 = 700.0;
/// How many of the same large mesh are drawn in pieces. More of them see
/// nearly every piece anyway.
pub(super) const FEW: usize = 4;

/// Left, top, width and height in pixels, or all of it.
pub(super) type Part = Option<(u32, u32, u32, u32)>;

/// What is the same for all cameras of a picture.
struct Shared<'a> {
    renderer: &'a Renderer,
    world: &'a World,
    scene: &'a Scene,
    surroundings: &'a Surroundings,
    materials: &'a Assets<Material>,
    meshes: &'a Assets<Mesh>,
    size: (u32, u32),
    /// The first camera that draws at the size of the window, and that size.
    on_window: Option<(usize, (u32, u32))>,
    quality: Quality,
    allowed: Environment,
    culling: Culling,
    /// Draws the surroundings of the camera for reflections, small and plain.
    around: bool,
    /// Only this part of the picture is wanted.
    part: Part,
    versions: Versions<'a>,
    /// Leaves out what is behind something else.
    hiding: bool,
    has_relief: bool,
}

/// What collecting changes on the way.
struct Work<'a> {
    hidden: &'a mut Hidden,
    /// There is something in `hidden` to be behind.
    hides: bool,
    kept: &'a mut Kept,
    instances: &'a mut Vec<Instance>,
    /// Meshes that are small on the screen and have no simpler versions yet.
    missing: BTreeSet<u32>,
    /// Something is not loaded yet.
    lacks: bool,
    sun_maps: Option<SunMaps>,
}

impl Work<'_> {
    /// Whether a box of a mesh is behind something else.
    fn is_hidden(
        &mut self,
        matrix: &Mat4,
        (low, high): (Vec3, Vec3),
        room: f32,
        triangles: u32,
    ) -> bool {
        let (low, high) = box_around(matrix, low, high);
        let margin = Vec3::splat(MOVING_MARGIN * (room - 1.0));
        let is_hidden = self.hides && self.hidden.hides(low - margin, high + margin);
        if is_hidden {
            self.hidden.count(triangles);
        }
        is_hidden
    }
}

/// How one camera sees the scene.
struct Sight<'a> {
    camera: &'a Camera,
    transform: Mat4,
    /// The layers that it sees.
    layers: u32,
    position: Vec3,
    forward: Vec3,
    clip: Mat4,
    /// What it cannot see is left out.
    seen: Frustum,
    maps: SunMaps,
    shadows: bool,
    /// How far plants grow, and how many of their blades show.
    plants: (f32, f32),
    /// How many pixels one unit covers, one unit away.
    unit: f32,
    /// Without perspective, that is the same everywhere.
    far_is_small: bool,
}

impl Sight<'_> {
    fn shows(&self, layers: u32) -> bool {
        layers & self.layers != 0
    }

    /// How far ahead a place is.
    fn depth(&self, place: Vec3) -> f32 {
        // Adding zero makes one of its two zeros out of both, which are sorted apart.
        (place - self.position).dot(self.forward) + 0.0
    }
}

impl Renderer {
    /// Reads the scene, uploads new assets, and builds a draw list per camera.
    pub(super) fn collect(
        &mut self,
        world: &mut World,
        // The size of the picture, and that of the window if cameras may draw at that.
        (size, window): ((u32, u32), Option<(u32, u32)>),
        (eye, grid): (Option<&Eye>, Option<PixelGrid>),
        // Draws the surroundings of the camera for reflections, small and plain.
        aside: Option<Part>,
        instances: &mut Vec<Instance>,
        bones: &mut Vec<Vec4>,
    ) -> Vec<View> {
        let kept_models = self.read_models.take();
        let around = aside.is_some();
        let mut scene = Scene::read(world, kept_models, eye, grid);
        if !around {
            let kept = self.kept_rays.get_mut();
            kept.expect("no one stopped halfway").next_picture();
        }
        let world = &*world;
        scene.place_bones(world, bones);
        let has_water = self.prepare_scene(world, &mut scene);
        let surroundings = Surroundings {
            waters: match has_water {
                true => self.waters_in(world, &scene),
                false => Vec::new(),
            },
            presences: std::mem::take(&mut scene.presences),
        };

        let has_relief = self.has_relief(world);
        let culling = world.get_resource::<Culling>().copied().unwrap_or_default();
        // Taken out, because the rest of the renderer is only read below.
        let mut hidden = std::mem::take(&mut self.hidden);
        let mut kept = std::mem::take(&mut self.kept);
        if !around {
            hidden.begin();
            kept.begin();
        }
        let versions = Versions::new(world);
        // Something has to lie below.
        let over = |(camera, ..): &Seer| camera.on_window && camera.clear.is_none();
        let first = scene
            .cameras
            .iter()
            .position(over)
            .filter(|first| *first > 0);
        let shared = Shared {
            renderer: self,
            world,
            scene: &scene,
            surroundings: &surroundings,
            materials: world.resource(),
            meshes: world.resource(),
            size,
            on_window: first.zip(window),
            quality: quality_of(world),
            allowed: allowed(world),
            culling,
            around,
            part: aside.flatten(),
            versions,
            hiding: !around && culling.hidden && !versions.wireframe && hidden.is_worth_it(),
            has_relief,
        };
        let mut work = Work {
            hidden: &mut hidden,
            hides: false,
            kept: &mut kept,
            instances,
            missing: BTreeSet::new(),
            lacks: false,
            sun_maps: None,
        };
        let cameras = scene.cameras.iter().enumerate();
        let views = cameras
            .map(|(index, seer)| shared.view(&mut work, index, seer))
            .collect();
        let Work {
            missing,
            lacks,
            sun_maps,
            ..
        } = work;
        if !around {
            hidden.finish();
        }
        self.lacks |= lacks;
        self.hidden = hidden;
        self.kept = kept;
        self.sun_maps = sun_maps;
        self.make_steps(world, &missing);
        // The picture itself comes last.
        self.read_models = around.then(|| scene.keep());
        views
    }

    /// Sends the meshes, materials and images that the scene shows. Returns whether any of it
    /// is water.
    fn prepare_scene(&mut self, world: &World, scene: &mut Scene) -> bool {
        let versions = Versions::new(world);
        for inputs in self.materials.values_mut().flat_map(|m| &mut m.inputs) {
            inputs.used = 1;
            inputs.by_values.clear();
        }
        // Many objects share a mesh and a material, so each pair is looked at once.
        let mut ready: BTreeSet<u32> = BTreeSet::new();
        let mut pairs: FxHashSet<[u32; 4]> = FxHashSet::default();
        let mut last = None;
        let mut has_water = false;
        for model in &mut scene.models {
            model.variants = [0; 2];
            let low = model
                .low_poly
                .map(|low| (low.mesh.index, low.material.index));
            let (low_mesh, low_material) = low.unwrap_or((u32::MAX, u32::MAX));
            let MeshRenderer { mesh, material } = model.renderer;
            let pair = [mesh.index, material.index, low_mesh, low_material];
            let is_known = last.replace(pair) == Some(pair) || !pairs.insert(pair);
            if is_known && model.values.is_none() {
                continue;
            }
            let shown = versions.materials.get(material);
            has_water |= shown.is_some_and(|material| material.surface == Surface::Water);
            self.prepare_mesh(world, versions.shown(&model.renderer));
            let values = model.values.as_ref();
            let index = model.renderer.material.index;
            if ready.insert(index) || values.is_some() {
                model.variants[0] = self.prepare_material(world, index, values);
            }
            if let Some(low_poly) = model.low_poly {
                let low_poly = MeshRenderer {
                    mesh: low_poly.mesh,
                    material: low_poly.material,
                };
                self.prepare_mesh(world, versions.shown(&low_poly));
                let index = low_poly.material.index;
                if ready.insert(index) || values.is_some() {
                    model.variants[1] = self.prepare_material(world, index, values);
                }
            }
            if versions.low_poly {
                let meshes = [
                    Some(model.renderer.mesh),
                    model.low_poly.map(|low| low.mesh),
                ];
                for simple in meshes
                    .into_iter()
                    .flatten()
                    .filter_map(|mesh| versions.simple(mesh))
                {
                    self.prepare_mesh(world, simple.index);
                }
            }
        }
        let shown = scene.sprites.iter().map(|(sprite, ..)| sprite.image);
        let billboards = &world.resource::<Billboards>().0;
        let shown = shown.chain(billboards.iter().map(|billboard| billboard.image));
        // Letters and particles in a row mostly have the same image.
        let mut last = None;
        for image in shown.map(|image| image.map(|image| image.index)) {
            if last.replace(image) != Some(image) {
                self.prepare_sprite(world, image);
            }
        }
        for (block, ..) in &scene.tiles {
            self.prepare_tiles(world, block);
        }
        has_water
    }

    fn waters_in(&self, world: &World, scene: &Scene) -> Vec<Water> {
        let materials = world.resource::<Assets<Material>>();
        scene
            .models
            .iter()
            .filter_map(|model| {
                let material = materials.get(model.renderer.material)?;
                let mesh = self.meshes.get(&model.renderer.mesh.index)?;
                (material.surface == Surface::Water).then(|| {
                    let corners = (0..8).map(|corner| {
                        let pick = |bit: u32, low: f32, high: f32| match corner >> bit & 1 {
                            0 => low,
                            _ => high,
                        };
                        model.matrix.transform_point3(Vec3::new(
                            pick(0, mesh.low.x, mesh.high.x),
                            pick(1, mesh.low.y, mesh.high.y),
                            pick(2, mesh.low.z, mesh.high.z),
                        ))
                    });
                    Water {
                        low: corners.clone().reduce(Vec3::min).unwrap_or_default(),
                        high: corners.reduce(Vec3::max).unwrap_or_default(),
                        color: material.color,
                        deep: material.color2,
                        params: material.params,
                        extra: material.extra,
                    }
                })
            })
            .collect()
    }
}

/// Which meshes stand in for others.
#[derive(Clone, Copy)]
struct Versions<'a> {
    materials: &'a Assets<Material>,
    simple: Option<&'a SimpleMeshes>,
    low_poly: bool,
    /// One looks through the wireframe.
    wireframe: bool,
}

impl<'a> Versions<'a> {
    fn new(world: &'a World) -> Self {
        Self {
            materials: world.resource(),
            simple: world.get_resource(),
            low_poly: world.get_resource::<ArtStyle>() == Some(&ArtStyle::LowPoly),
            wireframe: world.get_resource::<ViewMode>() == Some(&ViewMode::Wire),
        }
    }

    fn simple(&self, mesh: Handle<Mesh>) -> Option<Handle<Mesh>> {
        self.simple?.get(mesh)
    }

    /// The number of the mesh that shows something. Plants have a copy of theirs that
    /// thins out with the distance. The low-poly style has few of them, and draws them
    /// as they are.
    fn shown(&self, renderer: &MeshRenderer) -> u32 {
        let material = self.materials.get(renderer.material);
        let grass = material.is_some_and(|material| material.surface == Surface::Grass);
        match grass && !self.low_poly && !self.wireframe {
            true => plants_of(renderer.mesh.index),
            false => renderer.mesh.index,
        }
    }
}

impl Shared<'_> {
    /// Everything that one camera draws.
    fn view(&self, work: &mut Work, index: usize, seer: &Seer) -> View {
        let (camera, transform, own_light, sees) = seer;
        let on_window = self.on_window.filter(|(first, _)| index >= *first);
        let size = on_window.map_or(self.size, |(_, window)| window);
        let (around, allowed, quality) = (self.around, &self.allowed, &self.quality);
        let shines = |layers: &u32| layers & sees != 0;
        let sun = self.scene.suns.iter().find(|(_, layers)| shines(layers));
        let sun = sun.map(|(sun, _)| *sun);
        let points = self.scene.lamps.iter().filter(|(_, layers)| shines(layers));
        let points: Vec<Lamp> = points.map(|(lamp, _)| *lamp).collect();
        let shadows = (camera.sky || self.world.contains_resource::<PlainLight>())
            && sun.is_some_and(|(light, _)| light.shadows)
            && quality.part(QualityPart::Shadows) != Detail::Off;
        let position = transform.w_axis.truncate();
        let forward = -transform.z_axis.truncate().normalize_or(Vec3::Z);
        // Around the camera, the shadows of the last picture do.
        let last = self.renderer.sun_maps.clone().filter(|_| around);
        let shadows = shadows && (!around || last.is_some());
        let maps = last.unwrap_or_else(|| {
            work.kept.maps(
                (position, forward),
                to_sun(sun),
                (allowed.shadow_distance, allowed.shadow_softness),
                quality.part(QualityPart::Shadows),
                self.renderer.shadow_maps.size,
            )
        });
        if shadows && index == 0 {
            work.sun_maps = Some(maps.clone());
        }
        let mut globals = self.renderer.globals(
            self.world,
            size,
            (camera, *transform, own_light.as_ref()),
            sun,
            shadows.then_some(&maps),
            self.surroundings,
        );
        let shining = LampsUniform::new(&points, position, globals.view_proj);
        let lamps = shining.map(|(lamps, count)| {
            globals.counts.x = count as f32;
            lamps
        });
        if around {
            globals.detail.x = 0.0;
            globals.detail.z *= 0.5;
            globals.plants.x *= 0.5;
        } else if index < LIT_VIEWS {
            let flat = &self.scene.flat;
            self.renderer
                .light_sprites(&mut globals, flat, (camera, *transform), size, index);
        }
        let (unit, far_is_small) = match camera.projection {
            Projection::Perspective { fov_y, .. } => {
                (size.1 as f32 * 0.5 / (fov_y * 0.5).tan(), true)
            }
            Projection::Orthographic { height, .. } => (size.1 as f32 / height, false),
        };
        let sight = Sight {
            camera,
            transform: *transform,
            layers: *sees,
            position,
            forward,
            clip: globals.view_proj,
            seen: match self.part {
                Some(part) => Frustum::of_part(globals.view_proj, part, size),
                None => Frustum::new(globals.view_proj),
            },
            maps,
            shadows,
            plants: (globals.plants.x, globals.detail.z),
            unit,
            far_is_small,
        };

        let Solid {
            batches,
            casters,
            mut blended,
            glass,
        } = self.models(work, &sight);
        let opaque = self.solid_draws(work, &sight, batches);
        let shadow_passes = match shadows {
            true => self.shadow_passes(work, &sight, &casters),
            false => Vec::new(),
        };
        self.add_sprites(&sight, &mut blended);
        self.add_tiles(&sight, &mut blended);
        let soft = self.add_billboards(&sight, &mut blended);
        let blended = merge(blended, work.instances);

        // The scene depth is only worth drawing when something reads it.
        let occlusion = camera.sky && allowed.ambient_occlusion > 0.0 && !around;
        // Flat facets are meant to have hard edges.
        let blending = camera.sky && allowed.edge_blend > 0.0 && !self.versions.low_poly && !around;
        let waters = &self.surroundings.waters;
        let mirrors = camera.sky
            && self.reflects()
            && (!waters.is_empty() || opaque.iter().any(|draw| draw.late));
        let glass = glass && quality.level > QualityLevel::Low && !around;
        // Glass shows what is behind it for any camera, such as those of pages.
        // There is none of the picture that is made to fit already.
        let depth = on_window.is_none()
            && (camera.sky || glass)
            && camera.near_plane.is_none()
            && !opaque.is_empty()
            && (occlusion
                || around
                || mirrors
                || glass
                || blending
                || !waters.is_empty()
                || ((globals.lens.x > 0.0 || globals.air.x > 0.0) && !around)
                || (soft && quality.level > QualityLevel::Low));
        let split = depth && (mirrors || glass);
        // A single thing that mirrors has no other to show up in.
        let shiny = opaque.iter().filter(|draw| draw.late);
        let shiny_twice =
            depth && mirrors && shiny.map(|draw| draw.instances.len()).sum::<usize>() > 1;
        globals.shadows.w = (depth && mirrors) as u32 as f32;
        globals.flat_counts.z = (depth && glass) as u32 as f32;
        globals.occlusion.z = depth as u32 as f32;
        globals.occlusion.w = (depth && occlusion) as u32 as f32;
        View {
            camera: *camera,
            place: position,
            split,
            shiny_twice,
            seams: depth && blending,
            water: !waters.is_empty(),
            glass: depth && glass,
            occlusion: depth && occlusion,
            on_window: on_window.is_some(),
            under_water: camera.sky && globals.counts.w > 0.5,
            globals,
            lamps,
            clear: camera.clear,
            sky: camera.sky,
            shadow_passes,
            depth,
            lines: self.renderer.is_picture || shines(&Layers::FIRST),
            opaque,
            blended,
        }
    }

    /// Whether anything can mirror what is on the screen.
    fn reflects(&self) -> bool {
        self.allowed.reflections && !self.around
    }
}
