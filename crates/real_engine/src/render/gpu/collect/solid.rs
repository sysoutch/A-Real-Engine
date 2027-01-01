//! Models: which of their versions show, and what is drawn of them.

use super::scene::Hiding;
use super::*;

/// The room of what bones move, more than anything else gets.
const MOST_ROOM: f32 = MOVING_ROOM * 2.0;

/// The models that a camera sees, sorted by how they are drawn.
pub(super) struct Solid {
    /// Those that show reflections come last. The last number is for plants, how many
    /// layers show.
    pub batches: BTreeMap<BatchKey, Batch>,
    pub casters: Vec<Caster>,
    pub blended: Vec<Blended>,
    /// Something shows what is behind it, moved.
    pub glass: bool,
}

/// Which part of a large mesh is wanted.
pub(super) struct Wanted<'a> {
    pub within: &'a Frustum,
    /// Leave out what is behind something else.
    pub not_hidden: bool,
    /// Layers of plants, at most.
    pub layers: u8,
}

impl Shared<'_> {
    pub(super) fn models(&self, work: &mut Work, sight: &Sight) -> Solid {
        let models = &self.scene.models;
        let mut candidates: Vec<Candidate> = Vec::with_capacity(models.len());
        let mut occluders: Vec<Occluder> = Vec::new();
        for model in models.iter().filter(|model| sight.shows(model.layers)) {
            candidates.extend(self.candidate(work, sight, model, &mut occluders));
        }
        if self.hiding && sight.camera.sky {
            let hiding = self.scene.hiding.iter();
            occluders.extend(hiding.filter_map(|part| self.hidden_by(sight, part)));
        }
        let meshes = |mesh| self.meshes.versioned(mesh);
        work.hides =
            !occluders.is_empty() && work.hidden.draw(sight.clip, self.size, occluders, meshes);
        self.sort_out(work, sight, candidates)
    }

    /// A part of a joined mesh as something to hide others.
    fn hidden_by(&self, sight: &Sight, part: &Hiding) -> Option<Occluder> {
        // The version for far away can be smaller than the full one.
        let away = part.matrix.w_axis.truncate().distance(sight.position);
        let is_lighter = |low: LowPoly| low.shown(away, &self.quality);
        if self.versions.low_poly || part.low_poly.is_some_and(is_lighter) {
            return None;
        }
        let mesh = self.versions.shown(&part.renderer);
        let shape = self.renderer.meshes.get(&mesh)?;
        let center = part.matrix.transform_point3(shape.center);
        let radius = shape.radius * largest_scale(&part.matrix);
        let occluder = Occluder {
            mesh,
            matrix: part.matrix,
            double_sided: self.materials.get(part.renderer.material)?.double_sided,
            apparent: radius / center.distance(sight.position).max(0.01),
            triangles: shape.count as usize / 3,
        };
        (occluder.is_useful() && sight.seen.touches(center, radius)).then_some(occluder)
    }

    fn is_there(&self, renderer: &MeshRenderer) -> bool {
        let mesh = self.versions.shown(renderer);
        let gpu = self.renderer;
        gpu.meshes.contains_key(&mesh) && gpu.materials.contains_key(&renderer.material.index)
    }

    /// Which version of a model shows, and the variant of its material. In the
    /// low-poly style, and from where it is asked for, the lighter version takes the
    /// place of the full one.
    fn version_of(&self, sight: &Sight, model: &Model) -> (MeshRenderer, u32) {
        let matrix = &model.matrix;
        let mut renderer = model.renderer;
        let mut variant = model.variants[0];
        let is_there = |renderer: &MeshRenderer| self.is_there(renderer);
        if let Some(low_poly) = model.low_poly {
            let full = self.renderer.meshes.get(&self.versions.shown(&renderer));
            let center = full.map_or(Vec3::ZERO, |shape| shape.center);
            let distance = matrix.transform_point3(center).distance(sight.position);
            let mut other = MeshRenderer {
                mesh: low_poly.mesh,
                material: low_poly.material,
            };
            let mut other_variant = model.variants[1];
            if self.versions.low_poly || low_poly.shown(distance, &self.quality) {
                std::mem::swap(&mut renderer, &mut other);
                std::mem::swap(&mut variant, &mut other_variant);
            }
            // One stands in for the other while that is loaded.
            if !is_there(&renderer) && is_there(&other) {
                renderer = other;
                variant = other_variant;
            }
        }
        if self.versions.low_poly {
            let simple = self.versions.simple(renderer.mesh);
            let simple = simple.map(|mesh| MeshRenderer { mesh, ..renderer });
            renderer = simple.filter(is_there).unwrap_or(renderer);
        }
        (renderer, variant)
    }

    /// The version of a mesh that has enough triangles for its size on the screen. What
    /// waves or sinks in needs all its points.
    fn step_for(
        &self,
        work: &mut Work,
        sight: &Sight,
        full: u32,
        model: &Model,
        material: &Material,
        look: &Look,
    ) -> u32 {
        let matrix = &model.matrix;
        let mut mesh = full;
        let shape = self.renderer.meshes.get(&full);
        if let (true, Surface::Lit | Surface::Toon, Some(shape)) = (
            self.culling.steps && !model.exact && !look.bends(),
            material.surface,
            shape,
        ) {
            let scale = largest_scale(matrix);
            let center = matrix.transform_point3(shape.center);
            let away = center.distance(sight.position) - shape.radius * scale;
            let pixels = match sight.far_is_small {
                true => scale * sight.unit / away.max(1e-3),
                false => scale * sight.unit,
            };
            match &shape.steps {
                Some(errors) => {
                    // The crisp edge of a cartoon's shade shows
                    // every triangle. And of leaves there are
                    // many: a little less of each leaves a tree
                    // bare.
                    let pixels = match (material.surface, material.transparency) {
                        (Surface::Toon, _) | (_, Transparency::Cutout(_)) => pixels * 8.0,
                        _ => pixels,
                    };
                    let step = fitting(errors, pixels, self.quality.detail_reach());
                    mesh = step.map_or(full, |step| step_of(full, step));
                }
                None if pixels * shape.radius * 2.0 < LARGE => {
                    work.missing.insert(full);
                }
                None => {}
            }
        }
        mesh
    }

    /// Whether neither it nor its shadow can be seen, taken from a ball that is larger than any
    /// room it may need to move. Most things of a large world end here.
    fn is_far_off(
        &self,
        sight: &Sight,
        model: &Model,
        renderer: &MeshRenderer,
        material: &Material,
    ) -> bool {
        let Some(shape) = self.renderer.meshes.get(&self.versions.shown(renderer)) else {
            return false;
        };
        // Simpler versions are made before something comes into view.
        let waits = self.culling.steps
            && shape.steps.is_none()
            && matches!(material.surface, Surface::Lit | Surface::Toon);
        if model.always || waits {
            return false;
        }
        let center = model.matrix.transform_point3(shape.center);
        let radius = shape.radius * largest_scale(&model.matrix) * MOST_ROOM
            + MOVING_MARGIN * (MOST_ROOM - 1.0);
        let maps = &sight.maps;
        let shades = sight.shadows && model.shades && !self.around;
        let may_shade = || {
            let place = maps.place(center);
            (0..maps.len()).any(|map| maps.holds(map, place, radius))
        };
        (model.unseen || !sight.seen.touches(center, radius)) && !(shades && may_shade())
    }

    /// A model with everything that decides how it is drawn, or nothing if it is not
    /// loaded yet or nobody sees it.
    fn candidate(
        &self,
        work: &mut Work,
        sight: &Sight,
        model: &Model,
        occluders: &mut Vec<Occluder>,
    ) -> Option<Candidate> {
        let gpu = self.renderer;
        let (matrix, position) = (&model.matrix, sight.position);
        let (renderer, variant) = self.version_of(sight, model);
        let renderer = &renderer;
        if !self.is_there(renderer) {
            let mesh = self.meshes.get(renderer.mesh);
            if mesh.is_some_and(|mesh| !mesh.indices.is_empty()) {
                work.lacks = true;
            }
            return None;
        }
        let material = self.materials.get(renderer.material)?;
        if self.is_far_off(sight, model, renderer, material) {
            return None;
        }
        let instance = Instance {
            model: *matrix,
            color: model.tint,
            region: model.picked.unwrap_or(Vec4::new(
                model.bones.unwrap_or(0) as f32,
                model.object.x,
                model.object.y,
                // What shines on its own or is a flat picture
                // has no light to share.
                if material.unlit { 0.0 } else { model.object.z },
            )),
        };
        let (material_index, full) = (renderer.material.index, self.versions.shown(renderer));
        let prepared = gpu.materials.get(&material_index);
        let own = prepared.map_or(Own::None, |material| material.own);
        let inputs = prepared.and_then(|material| material.inputs.as_ref());
        let inputs = inputs.filter(|_| matches!(own, Own::Shader { .. }));
        let mut look = Look::new(
            material,
            own,
            matrix.determinant() < 0.0,
            model.bones.is_some(),
        )
        .sketched(&self.quality);
        look.relief &= self.has_relief;
        let sent = gpu.meshes.get(&full);
        if look.surface == Surface::Melt && sent.is_none_or(|mesh| mesh.heat.is_none()) {
            // Its program reads the heat, and this mesh has none.
            look.surface = Surface::Rock;
        }
        let extras = sent.and_then(|mesh| mesh.extras.as_ref());
        if look.extras() > 0 && extras.is_none_or(|(_, each)| *each != look.extras()) {
            // Its program needs numbers that this mesh does not bring.
            return None;
        }
        let full_count = sent.map_or(0, |mesh| mesh.count);
        let mesh = self.step_for(work, sight, full, model, material, &look);
        // A ball around the mesh, as large as its largest scale
        // makes it. Bones, wind and waves move things out of
        // their mesh, so those get room.
        let (in_view, room, center, radius, scale) = match gpu.meshes.get(&mesh) {
            Some(shape) => {
                let center = matrix.transform_point3(shape.center);
                let scale = largest_scale(matrix);
                let room = match (model.bones.is_some(), material.surface) {
                    _ if model.always => ROOM_EVERYWHERE,
                    (true, _) => MOST_ROOM,
                    (_, Surface::Grass | Surface::Water) => MOVING_ROOM,
                    _ if look.bends() => MOVING_ROOM,
                    _ => 1.0,
                };
                let hairs = if material.has_fur() {
                    material.fur.length * scale
                } else {
                    0.0
                };
                let radius = shape.radius * scale * room + MOVING_MARGIN * (room - 1.0) + hairs;
                let in_view = !model.unseen && sight.seen.touches(center, radius);
                // What bends in the wind, has holes or can be seen
                // through hides nothing.
                let solid = look.blend == Blend::None
                    && look.surface != Surface::Grass
                    && !look.bends()
                    && !look.skinned
                    && !model.always
                    && !model.joined;
                let occluder = Occluder {
                    mesh: full,
                    matrix: *matrix,
                    double_sided: look.double_sided,
                    apparent: radius / center.distance(position).max(0.01),
                    triangles: full_count as usize / 3,
                };
                if self.hiding && sight.camera.sky && in_view && solid && occluder.is_useful() {
                    occluders.push(occluder);
                }
                (in_view, room, center, radius, scale)
            }
            None => (!model.unseen, 1.0, Vec3::ZERO, 0.0, 1.0),
        };
        Some(Candidate {
            look,
            material: material_index,
            variant,
            mesh,
            instance,
            late: self.reflects()
                && (material.mirrors()
                    || inputs.is_some_and(|own| own.sets_roughness && !material.unlit)),
            room,
            in_view,
            full,
            center,
            radius,
            scale,
            shades: model.shades,
            solid_shadow: model.solid_shadow,
            order: model.order,
        })
    }

    /// Leaves out what is hidden, and sorts the rest.
    fn sort_out(&self, work: &mut Work, sight: &Sight, candidates: Vec<Candidate>) -> Solid {
        let gpu = self.renderer;
        let maps = &sight.maps;
        // Finding the right one among them is faster in this map. They are put in order below.
        let mut batches: FxHashMap<BatchKey, Batch> = FxHashMap::default();
        let mut casters: Vec<Caster> = Vec::new();
        let mut blended = Vec::new();
        let mut glass = false;
        // Images are often drawn once, or from ever new places.
        let keeps_shadows = self.culling.shadows && !gpu.is_picture;
        for candidate in candidates {
            let Candidate {
                look,
                material: material_index,
                variant,
                mesh,
                instance,
                late,
                room,
                mut in_view,
                full,
                center,
                radius,
                scale,
                shades,
                solid_shadow,
                order: (order, turn),
            } = candidate;
            let matrix = &instance.model;
            let shape = gpu.meshes.get(&mesh);
            if let (true, Some(shape), false) = (in_view, shape, look.skinned || look.on_top) {
                in_view = !work.is_hidden(matrix, (shape.low, shape.high), room, shape.count / 3);
            }
            let casts = if solid_shadow { look.solid() } else { look };
            if sight.shadows && shades && !self.around && casts.shadow().is_some() {
                let place = maps.place(center);
                if (0..maps.len()).any(|map| maps.holds(map, place, radius)) {
                    let version = gpu.meshes.get(&full).map_or(0, |mesh| mesh.version);
                    let group = gpu.materials.get(&material_index);
                    let versions = group.map_or([0; 8], |group| group.versions);
                    let number = [full as u64, version, material_index as u64]
                        .into_iter()
                        .chain(versions)
                        .chain([instance.region.x.to_bits() as u64])
                        .fold(number_of(matrix), mix);
                    casters.push(Caster {
                        look: casts,
                        material: material_index,
                        variant,
                        mesh: full,
                        instance,
                        room,
                        place,
                        radius,
                        scale,
                        number,
                        // What a shader file does can change all the
                        // time.
                        still: keeps_shadows
                            && !look.skinned
                            && casts.shadow().is_none_or(|shadow| shadow.own().is_none())
                            && work.kept.is_still(number),
                    });
                }
            }
            if !in_view {
                continue;
            }
            if look.blend.is_see_through() {
                let inputs = gpu.materials.get(&material_index);
                let inputs = inputs.and_then(|material| material.inputs.as_ref());
                glass |= look.own != Own::None && inputs.is_some_and(|own| own.looks_behind);
                let center = gpu.meshes.get(&mesh).map(|mesh| mesh.center);
                let center = matrix.transform_point3(center.unwrap_or_default());
                blended.push(Blended {
                    order: (look.on_top, order),
                    depth: sight.depth(center),
                    turn,
                    pipeline: Pipeline::Mesh(look),
                    binding: Binding::Material(material_index, variant),
                    mesh: Some(mesh),
                    instance,
                });
            } else {
                let plants = shape.filter(|shape| shape.plants.is_some());
                let layers =
                    plants.map_or(0, |shape| self.layers(sight, matrix, shape.low, shape.high));
                batches
                    .entry((late, look, (material_index, variant), mesh, layers))
                    .or_default()
                    .push((instance, room));
            }
        }
        Solid {
            batches: batches.into_iter().collect(),
            casters,
            blended,
            glass,
        }
    }

    /// How many layers of the plants in a box can show.
    fn layers(&self, sight: &Sight, matrix: &Mat4, low: Vec3, high: Vec3) -> u8 {
        let (low, high) = box_around(matrix, low, high);
        let away = sight.position.distance(sight.position.clamp(low, high));
        let (reach, blades) = sight.plants;
        let reach = match self.culling.steps {
            true => reach * largest_scale(matrix),
            false => 0.0,
        };
        layers_at(away, reach, blades)
    }

    /// The parts of a large mesh that any of its few copies shows. Nothing at all is
    /// `None`.
    pub(super) fn parts(
        &self,
        work: &mut Work,
        sight: &Sight,
        mesh: u32,
        batch: &[(Instance, f32)],
        wanted: Wanted,
    ) -> Option<Vec<Range<u32>>> {
        let (gpu, culling, within) = (self.renderer, &self.culling, wanted.within);
        let plants = gpu.meshes.get(&mesh).and_then(|mesh| mesh.plants.as_ref());
        if let Some(plants) = plants {
            if !culling.pieces || batch.len() > FEW {
                return Some(vec![plants.whole(wanted.layers)]);
            }
            let ranges = plants.parts(|low, high, triangles| {
                let shown = batch.iter().map(|(instance, room)| {
                    let matrix = &instance.model;
                    let (from, to) = box_around(matrix, low, high);
                    let radius = (to - from).length() * 0.5 + MOVING_MARGIN * (room - 1.0);
                    match within.touches((from + to) * 0.5, radius)
                        && !work.is_hidden(matrix, (low, high), *room, triangles)
                    {
                        true => self.layers(sight, matrix, low, high),
                        false => 0,
                    }
                });
                shown.max().unwrap_or(0)
            });
            return (!ranges.is_empty()).then_some(ranges);
        }
        let pieces = match gpu.meshes.get(&mesh) {
            Some(mesh) if culling.pieces && batch.len() <= FEW => &mesh.pieces,
            _ => return Some(Vec::new()),
        };
        if pieces.is_empty() {
            return Some(Vec::new());
        }
        let visible = pieces.iter().filter(|piece| {
            batch.iter().any(|(instance, room)| {
                let (low, high) = box_around(&instance.model, piece.low, piece.high);
                let radius = (high - low).length() * 0.5 + MOVING_MARGIN * (room - 1.0);
                within.touches((low + high) * 0.5, radius)
                    && !(wanted.not_hidden
                        && work.is_hidden(
                            &instance.model,
                            (piece.low, piece.high),
                            *room,
                            piece.indices.len() as u32 / 3,
                        ))
            })
        });
        let ranges = join(visible.map(|piece| piece.indices.clone()), MOST_RANGES);
        (!ranges.is_empty()).then_some(ranges)
    }

    pub(super) fn solid_draws(
        &self,
        work: &mut Work,
        sight: &Sight,
        batches: BTreeMap<BatchKey, Batch>,
    ) -> Vec<Draw> {
        let mut draws = Vec::new();
        for ((late, look, material, mesh, layers), batch) in batches {
            let wanted = Wanted {
                within: &sight.seen,
                not_hidden: true,
                layers,
            };
            let Some(ranges) = self.parts(work, sight, mesh, &batch, wanted) else {
                continue;
            };
            let start = work.instances.len() as u32;
            work.instances
                .extend(batch.into_iter().map(|(instance, _)| instance));
            let range = start..work.instances.len() as u32;
            let hairs = self.hairs(work, sight, &look, material, mesh, range.clone());
            let hairs = hairs.map(|(pipeline, instances)| Draw {
                pipeline,
                binding: Binding::Material(material.0, material.1),
                mesh: Some(mesh),
                instances,
                ranges: ranges.clone(),
                late: false,
            });
            let lined = self
                .materials
                .versioned(material.0)
                .is_some_and(|(material, _)| material.has_outline());
            // A simpler version gets the line of the full mesh.
            let whole = mesh & !(!0 << 28);
            let line = lined.then(|| look.outline()).flatten();
            let outline = line.map(|pipeline| Draw {
                ranges: match whole == mesh {
                    true => ranges.clone(),
                    false => Vec::new(),
                },
                pipeline,
                binding: Binding::Material(material.0, material.1),
                mesh: Some(whole),
                instances: range.clone(),
                // It mirrors nothing, so the first step is enough.
                late: false,
            });
            draws.push(Draw {
                ranges,
                pipeline: Pipeline::Mesh(look),
                binding: Binding::Material(material.0, material.1),
                mesh: Some(mesh),
                instances: range,
                late,
            });
            draws.extend(outline);
            draws.extend(hairs);
        }
        draws
    }

    /// The layers of hairs on copies of a mesh, as one more copy for each.
    fn hairs(
        &self,
        work: &mut Work,
        sight: &Sight,
        look: &Look,
        material: (u32, u32),
        mesh: u32,
        copies: Range<u32>,
    ) -> Option<(Pipeline, Range<u32>)> {
        let (material, _) = self.materials.versioned(material.0)?;
        if self.versions.low_poly || !material.has_fur() {
            return None;
        }
        let pipeline = look.fur()?;
        let shape = self.renderer.meshes.get(&mesh)?;
        let start = work.instances.len() as u32;
        for copy in copies {
            let copy = work.instances[copy as usize];
            let scale = largest_scale(&copy.model);
            let center = copy.model.transform_point3(shape.center);
            let away = center.distance(sight.position) - shape.radius * scale;
            let pixels = material.fur.length * scale * sight.unit;
            let pixels = match sight.far_is_small {
                true => pixels / away.max(0.05),
                false => pixels,
            };
            let count = Fur::layers(pixels, self.quality.level, self.around);
            // The outermost first: they hide most of the others.
            for layer in (1..=count).rev() {
                let mut instance = copy;
                instance.region.y = layer as f32 / count as f32;
                work.instances.push(instance);
            }
        }
        let layers = start..work.instances.len() as u32;
        (!layers.is_empty()).then_some((pipeline, layers))
    }
}
