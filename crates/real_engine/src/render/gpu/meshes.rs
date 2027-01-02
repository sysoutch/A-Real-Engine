//! Meshes on the graphics card, with their simpler versions (LODs), edges and outlines.

use super::*;

/// Others have to stand still for so many seconds first.
pub(super) const STILL_FOR: f32 = 1.0;

pub(super) struct GpuMesh {
    pub(super) version: u64,
    pub(super) vertices: wgpu::Buffer,
    pub(super) indices: Indices,
    pub(super) count: u32,
    /// How its triangles were sorted.
    pub(super) order: Order,
    /// The edges of its triangles, for [`ViewMode::Wire`]. Made when first
    /// needed: most games never show them.
    pub(super) edges: Option<(Indices, u32)>,
    /// Its points for [`Pipeline::Outline`], see [`outline_vertices`]. Made
    /// when first needed.
    pub(super) outline: Option<wgpu::Buffer>,
    pub(super) center: Vec3,
    /// Opposite corners of the box around it.
    pub(super) low: Vec3,
    pub(super) high: Vec3,
    /// The distance from `center` to its farthest corner.
    pub(super) radius: f32,
    /// The parts of a large mesh, in the order of its indices.
    pub(super) pieces: Vec<Piece>,
    /// How its plants thin out. Only for the copies of [`plants_of`].
    pub(super) plants: Option<Plants>,
    /// For each vertex, the bones that hold it.
    pub(super) skin: Option<wgpu::Buffer>,
    /// What heat did to every vertex.
    pub(super) heat: Option<wgpu::Buffer>,
    /// More numbers for every vertex, and how many vectors each has.
    pub(super) extras: Option<(wgpu::Buffer, usize)>,
    /// In how many pictures simpler versions were missed.
    pub(super) missed: u32,
    /// How far the surface moves in each simpler version, once they are made.
    /// The versions are meshes of their own, see [`step_of`].
    pub(super) steps: Option<Vec<f32>>,
}

/// The points of a mesh for the line around it. Points at the same place all
/// move the same way, or the line would break open at every hard edge. How much
/// further a corner has to move than a flat side is in `uv`.
pub(super) fn outline_vertices(vertices: &[Vertex]) -> Vec<Vertex> {
    // Adding zero makes a negative zero an ordinary one.
    let place = |vertex: &Vertex| vertex.position.map(|part| (part + 0.0).to_bits());
    let mut sides: HashMap<[u32; 3], Vec<Vec3>> = HashMap::new();
    for vertex in vertices {
        let normal = Vec3::from(vertex.normal);
        let known = sides.entry(place(vertex)).or_default();
        if known.iter().all(|other| other.dot(normal) < 0.99) {
            known.push(normal);
        }
    }
    let moved = |sides: &Vec<Vec3>| {
        let way = sides.iter().sum::<Vec3>().normalize_or(sides[0]);
        let least = sides.iter().map(|side| side.dot(way)).fold(1.0, f32::min);
        (way, 1.0 / least.max(0.5))
    };
    let moved: HashMap<_, _> = sides
        .iter()
        .map(|(at, sides)| (*at, moved(sides)))
        .collect();
    vertices
        .iter()
        .map(|vertex| {
            let (way, further) = moved[&place(vertex)];
            Vertex {
                normal: way.into(),
                uv: [further, 0.0],
                ..*vertex
            }
        })
        .collect()
}

/// The number of a simpler version of a mesh.
pub(super) fn step_of(mesh: u32, step: usize) -> u32 {
    mesh | (step as u32 + 1) << 28
}

/// The part of these numbers that says which mesh it is.
pub(super) const FULL_MESH: u32 = (1 << 28) - 1;
/// A mesh gets simpler versions once it stayed the same for so many pictures
/// in which they would help.
pub(super) const STAYS: u32 = 10;
/// How long making simpler versions may take in each picture, in milliseconds.
/// One more round can follow, which takes about as long for a common model.
pub(super) const SIMPLIFY_FOR: f32 = 1.0;

impl GpuMesh {
    /// How many triangles the parts have. No parts mean all of it.
    pub(super) fn triangles(&self, ranges: &[Range<u32>]) -> u32 {
        match ranges {
            [] => self.count / 3,
            _ => ranges.iter().map(|range| range.len() as u32 / 3).sum(),
        }
    }
}

/// The number of the copy of a mesh whose plants thin out with the distance.
pub(super) fn plants_of(mesh: u32) -> u32 {
    mesh | 0xF << 28
}

pub(super) fn make_vertex_buffer<T>(device: &wgpu::Device, count: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("changing vertices"),
        size: (count * size_of::<T>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Renderer {
    /// Makes the list of edges of a mesh, each one once.
    pub(super) fn prepare_edges(&mut self, world: &World, index: u32) {
        self.prepare_mesh(world, index);
        if self
            .meshes
            .get(&index)
            .is_none_or(|mesh| mesh.edges.is_some())
        {
            return;
        }
        let Some((mesh, _)) = world.resource::<Assets<Mesh>>().versioned(index) else {
            return;
        };
        let edges = self.edges(&mesh.indices, mesh.vertices.len());
        if let Some(mesh) = self.meshes.get_mut(&index) {
            mesh.edges = Some(edges);
        }
    }

    pub(super) fn edges(&self, indices: &[u32], points: usize) -> (Indices, u32) {
        let mut seen = std::collections::HashSet::new();
        let mut edges: Vec<u32> = Vec::new();
        for triangle in indices.as_chunks::<3>().0 {
            for (from, to) in [(0, 1), (1, 2), (2, 0)] {
                let (a, b) = (triangle[from], triangle[to]);
                if seen.insert((a.min(b), a.max(b))) {
                    edges.extend([a, b]);
                }
            }
        }
        let count = edges.len() as u32;
        (Indices::new(&self.device, &edges, points), count)
    }

    /// Makes simpler versions of the meshes that were missing them, one mesh
    /// after the other and a little in each picture.
    pub(super) fn make_steps(&mut self, world: &World, missing: &BTreeSet<u32>) {
        for mesh in missing {
            if let Some(mesh) = self.meshes.get_mut(mesh) {
                mesh.missed += 1;
            }
        }
        let meshes = world.resource::<Assets<Mesh>>();
        let started = web_time::Instant::now();
        while started.elapsed().as_secs_f32() * 1000.0 < SIMPLIFY_FOR {
            let Some((index, version, mut simplifier)) = self.simplifying.take() else {
                let next = missing.iter().find(|index| {
                    let mesh = self.meshes.get(index);
                    mesh.is_some_and(|mesh| mesh.steps.is_none() && mesh.missed > STAYS)
                });
                let Some(&index) = next else { return };
                let found = meshes.versioned(index);
                self.simplifying = found.and_then(|(mesh, version)| {
                    Simplifier::new(mesh).map(|simplifier| (index, version, simplifier))
                });
                if self.simplifying.is_none() {
                    if let Some(mesh) = self.meshes.get_mut(&index) {
                        mesh.steps = Some(Vec::new());
                    }
                }
                continue;
            };
            // The mesh changed or is gone.
            let full = self.meshes.get(&index);
            let Some(full) = full.filter(|mesh| mesh.version == version) else {
                continue;
            };
            let Some(mut steps) = simplifier.go_on() else {
                self.simplifying = Some((index, version, simplifier));
                continue;
            };
            if full.order == Order::Quick {
                for step in &mut steps {
                    packed::order(&mut step.indices);
                }
            }
            let points = (full.vertices.size() / size_of::<Packed>() as u64) as usize;
            let made: Vec<GpuMesh> = steps
                .iter()
                .map(|step| GpuMesh {
                    outline: None,
                    version,
                    // The points are the same.
                    vertices: full.vertices.clone(),
                    indices: Indices::new(&self.device, &step.indices, points),
                    order: full.order,
                    count: step.indices.len() as u32,
                    edges: Some(self.edges(&step.indices, points)),
                    center: full.center,
                    low: full.low,
                    high: full.high,
                    radius: full.radius,
                    pieces: Vec::new(),
                    plants: None,
                    skin: full.skin.clone(),
                    heat: full.heat.clone(),
                    extras: full.extras.clone(),
                    missed: 0,
                    steps: Some(Vec::new()),
                })
                .collect();
            for (step, mesh) in made.into_iter().enumerate() {
                self.meshes.insert(step_of(index, step), mesh);
            }
            if let Some(full) = self.meshes.get_mut(&index) {
                full.steps = Some(steps.iter().map(|step| step.error).collect());
            }
        }
    }

    pub(super) fn prepare_outline(&mut self, world: &World, index: u32) {
        self.prepare_mesh(world, index);
        if self
            .meshes
            .get(&index)
            .is_none_or(|mesh| mesh.outline.is_some())
        {
            return;
        }
        let Some((mesh, _)) = world.resource::<Assets<Mesh>>().versioned(index) else {
            return;
        };
        let points = pack(&outline_vertices(&mesh.vertices));
        let buffer = self
            .device
            .create_filled_buffer(&wgpu::util::BufferInitDescriptor {
                label: Some("outline"),
                contents: bytemuck::cast_slice(&points),
                usage: wgpu::BufferUsages::VERTEX,
            });
        if let Some(mesh) = self.meshes.get_mut(&index) {
            mesh.outline = Some(buffer);
        }
    }

    /// Sends a mesh to the graphics card if it is new, also by the number of
    /// [`plants_of`].
    pub(super) fn prepare_mesh(&mut self, world: &World, number: u32) {
        let index = number & !plants_of(0);
        let Some((mesh, version)) = world.resource::<Assets<Mesh>>().shared(index) else {
            return;
        };
        let current = self.meshes.get(&number).map(|mesh| mesh.version);
        if mesh.indices.is_empty() {
            // It may have had triangles before, which must not stay.
            self.meshes.remove(&number);
            return;
        }
        if current == Some(version) {
            return;
        }
        let uploads = world.get_resource::<Uploads>();
        let is_hurried = uploads.is_some_and(|uploads| uploads.hurried.contains(&index));
        let order = match current {
            _ if number != index => Order::Thins,
            None if !is_hurried && !self.see_through.contains(&index) => Order::Quick,
            _ => Order::Kept,
        };
        if let (None, Some(arriving)) = (current, &mut self.arriving) {
            let key = Key::Mesh(number);
            if !is_hurried && !arriving.is_small(key, bytes_of(&mesh)) {
                let sorted = None;
                arriving.add(key, version, || Work::Mesh {
                    mesh,
                    order,
                    sorted,
                });
                return;
            }
        }
        self.send_mesh(number, version, Sorted::new(mesh, order));
    }

    /// Which triangle comes first shows on something see-through, so such a mesh
    /// goes back to its own order.
    pub(super) fn keep_order(&mut self, world: &World, number: u32) {
        let index = number & FULL_MESH;
        if number == plants_of(index) || !self.see_through.insert(index) {
            return;
        }
        let is_quick = |mesh: &GpuMesh| mesh.order == Order::Quick;
        if !self.meshes.get(&index).is_some_and(is_quick) {
            return;
        }
        if let Some((mesh, version)) = world.resource::<Assets<Mesh>>().shared(index) {
            self.send_mesh(index, version, Sorted::new(mesh, Order::Kept));
        }
    }

    pub(super) fn send_mesh(&mut self, number: u32, version: u64, sorted: Sorted) {
        let buffer = |contents, usage| {
            self.device
                .create_filled_buffer(&wgpu::util::BufferInitDescriptor {
                    label: Some("mesh"),
                    contents,
                    usage,
                })
        };
        let points: &[u8] = bytemuck::cast_slice(&sorted.points);
        let extras: &[u8] = bytemuck::cast_slice(&sorted.mesh.extras);
        let vertex = wgpu::BufferUsages::VERTEX;
        let count = sorted.points.len();
        // One that changed before will change again, such as cloth or smoke, and keeps its buffers.
        let (vertices, indices, extras) = match self.meshes.remove(&number) {
            Some(old) => {
                let to = (&self.device, &self.queue);
                let old_extras = old.extras.map(|(buffer, _)| buffer);
                (
                    refill(to, Some(old.vertices), points, vertex),
                    old.indices.renewed(to, sorted.indices(), count),
                    (!extras.is_empty()).then(|| refill(to, old_extras, extras, vertex)),
                )
            }
            None => (
                buffer(points, vertex),
                Indices::new(&self.device, sorted.indices(), count),
                (!extras.is_empty()).then(|| buffer(extras, vertex)),
            ),
        };
        let mesh = GpuMesh {
            version,
            center: (sorted.low + sorted.high) * 0.5,
            low: sorted.low,
            high: sorted.high,
            radius: (sorted.high - sorted.low).length() * 0.5,
            vertices,
            indices,
            order: sorted.order,
            count: sorted.mesh.indices.len() as u32,
            edges: None,
            outline: None,
            missed: 0,
            steps: None,
            skin: sorted.mesh.skin.as_ref().map(|skin| {
                buffer(
                    bytemuck::cast_slice(&skin.weights),
                    wgpu::BufferUsages::VERTEX,
                )
            }),
            heat: (!sorted.mesh.heat.is_empty()).then(|| {
                let heat = bytemuck::cast_slice(&sorted.mesh.heat);
                buffer(heat, wgpu::BufferUsages::VERTEX)
            }),
            extras: extras.map(|extras| (extras, sorted.mesh.extras_each())),
            pieces: sorted.pieces,
            plants: sorted.plants,
        };
        self.meshes.insert(number, mesh);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_around_a_box_has_no_gaps() {
        let points = outline_vertices(&Mesh::cuboid(Vec3::ONE).vertices);
        for point in &points {
            // The three sides that meet in a corner all move it to one place,
            // and each of them as far out as a flat side.
            let moved = Vec3::from(point.normal) * point.uv[0];
            let corner = Vec3::from(point.position).signum();
            assert!(moved.distance(corner) < 1e-3, "{corner} moves by {moved}");
        }
    }
}
