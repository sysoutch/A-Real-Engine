//! Brings large meshes and images to the graphics card while the game runs.
//! What has to be worked out for them happens in the background, and the bytes
//! are spread over several pictures, so no picture takes longer than others.

use std::collections::{HashSet, VecDeque};
use std::sync::Arc;

use bevy_ecs::prelude::{Resource, World};
use glam::Vec3;

use super::culling::{cut, Piece};
use super::packed::{self, pack, Packed};
use super::plants::Plants;
use super::texture::{Levels, Purpose, Sending};
use super::{Image, Material, Mesh};
use crate::assets::Handle;
use crate::background::{Task, Worker};

/// How long the work itself may take in each picture, in milliseconds. Only
/// browsers do it between pictures.
const WORK_FOR: f32 = 3.0;
/// How many bytes are sent with each picture.
const BYTES_PER_PICTURE: usize = 4 << 20;
/// Meshes and images with fewer bytes are sent right away, as long as all of
/// them in one picture have fewer than that.
const SMALL: usize = 200_000;
const SMALL_TOGETHER: usize = 1 << 20;
/// Flat pictures have no smaller copies to make, so only sending them counts.
const SMALL_PICTURE: usize = BYTES_PER_PICTURE;

/// Something that can be brought to the graphics card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Upload {
    Mesh(Handle<Mesh>),
    /// Together with its images.
    Material(Handle<Material>),
    /// For sprites and the interface.
    Picture(Handle<Image>),
}

/// Games with a window have this. In them, large things that are new come to
/// the graphics card little by little and show once they are there. Only the
/// first picture waits for everything.
#[derive(Resource, Debug, Default)]
pub struct Uploads {
    pub(super) wanted: Vec<Upload>,
    pub(super) there: HashSet<Upload>,
    /// Meshes that do not come little by little.
    pub(super) hurried: HashSet<u32>,
}

/// Worlds with this have everything on the graphics card before it is needed, also what
/// is switched off and what the other styles show. Games with a window do it anyway.
#[derive(Resource, Debug, Default)]
pub struct Preload;

impl Uploads {
    /// Brings things to the graphics card before anything shows them. Gives
    /// whether all of them are there. Ask again after the next picture. Their
    /// files have to be loaded: nobody waits for an image that is still empty.
    pub fn bring(&mut self, all: impl IntoIterator<Item = Upload>) -> bool {
        self.wanted = all.into_iter().collect();
        self.wanted.retain(|upload| !self.there.contains(upload));
        self.wanted.is_empty()
    }

    /// Sends meshes as soon as something shows them, however large they are. For those
    /// that take the place of others, which would leave a hole until they are there.
    pub fn hurry(world: &mut World, meshes: impl IntoIterator<Item = Handle<Mesh>>) {
        if let Some(mut uploads) = world.get_resource_mut::<Self>() {
            let meshes = meshes.into_iter().map(|mesh| mesh.index);
            uploads.hurried.extend(meshes);
        }
    }
}

/// What is on its way: a mesh by the number the renderer has for it, or an
/// image and what it is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Key {
    Mesh(u32),
    Image(u32, Purpose),
}

/// How the triangles of a mesh may be sorted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Order {
    /// As they are, for things that are see-through, where it shows, and for
    /// meshes that change all the time.
    Kept,
    /// In the order that is quickest to draw.
    Quick,
    /// For plants that thin out with the distance.
    Thins,
}

/// A mesh the way the graphics card gets it.
pub(super) struct Sorted {
    pub mesh: Arc<Mesh>,
    pub points: Vec<Packed>,
    /// In place of those of the mesh.
    pub indices: Option<Vec<u32>>,
    pub pieces: Vec<Piece>,
    pub plants: Option<Plants>,
    pub order: Order,
    /// Opposite corners of the box around it.
    pub low: Vec3,
    pub high: Vec3,
}

impl Sorted {
    pub fn new(mesh: Arc<Mesh>, order: Order) -> Self {
        let corners = mesh.vertices.iter();
        let corners = corners.map(|vertex| Vec3::from(vertex.position));
        let mut sorted = Self {
            low: corners.clone().reduce(Vec3::min).unwrap_or_default(),
            high: corners.reduce(Vec3::max).unwrap_or_default(),
            points: Vec::new(),
            indices: None,
            pieces: Vec::new(),
            plants: None,
            order,
            mesh,
        };
        if order == Order::Thins {
            let (plants, vertices, indices) = Plants::new(&sorted.mesh);
            sorted.plants = Some(plants);
            sorted.points = pack(&vertices);
            sorted.indices = Some(indices);
            return sorted;
        }
        sorted.points = pack(&sorted.mesh.vertices);
        if let Some((indices, pieces)) = cut(&sorted.mesh) {
            (sorted.indices, sorted.pieces) = (Some(indices), pieces);
        }
        if order == Order::Quick {
            let mesh = &sorted.mesh;
            let indices = sorted.indices.get_or_insert_with(|| mesh.indices.clone());
            match &sorted.pieces[..] {
                [] => packed::order(indices),
                pieces => {
                    for piece in pieces {
                        let part = piece.indices.start as usize..piece.indices.end as usize;
                        packed::order(&mut indices[part]);
                    }
                }
            }
        }
        sorted
    }

    pub fn indices(&self) -> &[u32] {
        self.indices.as_ref().unwrap_or(&self.mesh.indices)
    }
}

pub(super) fn bytes_of(mesh: &Mesh) -> usize {
    size_of_val(&mesh.vertices[..]) + size_of_val(&mesh.indices[..]) + size_of_val(&mesh.extras[..])
}

pub(super) enum Work {
    Mesh {
        mesh: Arc<Mesh>,
        order: Order,
        sorted: Option<Sorted>,
    },
    Image {
        levels: Box<Levels>,
        /// How many times it is halved to save memory.
        steps: u32,
        nearest: bool,
        /// It is there already, and only comes again in blocks.
        again: bool,
    },
}

pub(super) struct Making {
    pub key: Key,
    pub version: u64,
    pub work: Work,
}

impl Task for Making {
    fn step(&mut self) -> bool {
        match &mut self.work {
            Work::Mesh {
                mesh,
                order,
                sorted,
            } => {
                *sorted = Some(Sorted::new(mesh.clone(), *order));
                true
            }
            Work::Image { levels, .. } => levels.step(),
        }
    }
}

/// Something that is complete on the graphics card, or a mesh that can be sent
/// in one go.
pub(super) enum Arrived {
    Mesh {
        number: u32,
        version: u64,
        sorted: Sorted,
    },
    Image {
        key: (u32, Purpose),
        version: u64,
        steps: u32,
        nearest: bool,
        view: wgpu::TextureView,
        /// Takes the place of the same image that was sent as it is.
        again: bool,
    },
    /// Blocks would do this image harm.
    StaysExact { key: (u32, Purpose), version: u64 },
}

/// An image that is being sent.
struct Travelling {
    key: (u32, Purpose),
    version: u64,
    steps: u32,
    nearest: bool,
    again: bool,
    sending: Sending,
}

#[derive(Default)]
pub(super) struct Arriving {
    worker: Worker<Making>,
    made: VecDeque<Making>,
    travelling: Option<Travelling>,
    coming: HashSet<Key>,
    /// Images that come again in blocks. They are there already, so everything
    /// else goes first.
    later: VecDeque<Making>,
    packing: HashSet<Key>,
    /// Could not be made, so nobody should wait for them.
    broken: HashSet<Key>,
    /// Bytes of small things that this picture sent right away.
    small: usize,
}

impl Arriving {
    /// Whether something new can be sent right away. If not, it has to be
    /// [`added`](Self::add).
    pub fn is_small(&mut self, key: Key, bytes: usize) -> bool {
        let limit = match key {
            Key::Image(_, Purpose::Picture) => SMALL_PICTURE,
            _ => SMALL,
        };
        if self.coming.contains(&key) || bytes > limit {
            return false;
        }
        // One always fits, or it would never be sent.
        if self.small > 0 && self.small + bytes > SMALL_TOGETHER {
            return false;
        }
        self.small += bytes;
        true
    }

    /// `work` is only asked for if it is not on its way already.
    pub fn add(&mut self, key: Key, version: u64, work: impl FnOnce() -> Work) {
        if self.coming.insert(key) {
            let work = work();
            self.worker.add(Making { key, version, work });
        }
    }

    /// Puts an image that is there already into blocks, once there is nothing
    /// else to do.
    pub fn pack_later(&mut self, key: Key, version: u64, work: impl FnOnce() -> Work) {
        if self.packing.insert(key) {
            let work = work();
            self.later.push_back(Making { key, version, work });
        }
    }

    pub fn is_broken(&self, key: Key) -> bool {
        self.broken.contains(&key)
    }

    /// How many things are not shown yet because they are still on their way.
    pub fn count(&self) -> usize {
        self.coming.difference(&self.broken).count()
    }

    /// Goes on with everything. Call it once before each picture.
    pub fn go_on(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<Arrived> {
        self.small = 0;
        if self.worker.waiting() == 0 && self.made.is_empty() && self.travelling.is_none() {
            if let Some(next) = self.later.pop_front() {
                self.worker.add(next);
            }
        }
        for end in self.worker.collect(WORK_FOR) {
            let again = matches!(end.task.work, Work::Image { again: true, .. });
            if end.broken && again {
                log::error!("could not compress {:?}", end.task.key);
            } else if end.broken {
                log::error!("could not prepare {:?} for the graphics card", end.task.key);
                self.broken.insert(end.task.key);
            } else {
                self.made.push_back(end.task);
            }
        }
        let mut arrived = Vec::new();
        let mut room = BYTES_PER_PICTURE;
        while room > 0 {
            if let Some(mut image) = self.travelling.take() {
                room = room.saturating_sub(image.sending.go_on(queue, room));
                if !image.sending.is_done() {
                    self.travelling = Some(image);
                    continue;
                }
                let key = Key::Image(image.key.0, image.key.1);
                match image.again {
                    true => self.packing.remove(&key),
                    false => self.coming.remove(&key),
                };
                arrived.push(Arrived::Image {
                    key: image.key,
                    version: image.version,
                    steps: image.steps,
                    nearest: image.nearest,
                    again: image.again,
                    view: image.sending.texture.create_view(&Default::default()),
                });
                continue;
            }
            let Some(Making { key, version, work }) = self.made.pop_front() else {
                break;
            };
            match (key, work) {
                (Key::Mesh(number), Work::Mesh { sorted, .. }) => {
                    self.coming.remove(&key);
                    let Some(sorted) = sorted else { continue };
                    room = room.saturating_sub(bytes_of(&sorted.mesh));
                    arrived.push(Arrived::Mesh {
                        number,
                        version,
                        sorted,
                    });
                }
                (Key::Image(index, purpose), Work::Image { levels, again, .. })
                    if again && !levels.is_packed() =>
                {
                    self.packing.remove(&key);
                    let key = (index, purpose);
                    arrived.push(Arrived::StaysExact { key, version });
                }
                (
                    Key::Image(index, purpose),
                    Work::Image {
                        levels,
                        steps,
                        nearest,
                        again,
                    },
                ) => {
                    self.travelling = Some(Travelling {
                        key: (index, purpose),
                        version,
                        steps,
                        nearest,
                        again,
                        sending: Sending::new(device, *levels),
                    });
                }
                _ => {}
            }
        }
        arrived
    }
}
