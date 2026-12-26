//! Ground made of volume: with caves, tunnels, arches and overhangs, and
//! players can dig in it.
//!
//! ```
//! use real_engine::prelude::*;
//! use real_terrain::{Form, Layer, Start, StartShape, Terrain, Volume};
//!
//! let mut app = App::new();
//! app.add_plugin(real_terrain::plugin);
//! let start = Start { shape: StartShape::Hills, ..Default::default() };
//! let volume = real_terrain::make(&start);
//! let volume = app.world.resource_mut::<Assets<Volume>>().add(volume);
//! let material = app.world.resource_mut::<Assets<Material>>().add(Material::terrain());
//! app.world.spawn(Terrain::new(volume, material));
//! app.tick(1.0 / 60.0);
//!
//! // While the game runs:
//! let hole = Form::Ball { at: Vec3::ZERO, radius: 2.0 };
//! let amount = real_terrain::dig(&mut app.world, &hole, 0.5);
//! assert!(amount >= 0.0 && !real_terrain::is_solid(&mut app.world, Vec3::ZERO));
//! ```
//!
//! [`Volume`] is the ground as an asset, which files keep ([`Volume::to_bytes`]).
//! Every object with a [`Terrain`] digs in a copy of its own, so a scene that
//! starts again has its ground back. Collisions are made by `real_runtime` from
//! the [`TerrainPart`]s below the object.

mod brush;
mod component;
mod file;
mod grass;
mod mesher;
mod noise;
mod shapes;
#[cfg(test)]
mod tests;
mod volume;

pub use brush::{Brush, Change, Form, Tool};
pub use component::{
    add, brush, changes, depth_at, dig, floor_below, forget_changes, has_terrain, is_solid,
    layer_at, paint, plugin, refresh, restore, Terrain, TerrainPart,
};
pub use mesher::Shape;
pub use shapes::{make, paint_all, shaped, sights, Paint, Sights, Start, StartShape};
pub use volume::{Layer, Region, Volume, MOST_BLOCKS, SIDE};
