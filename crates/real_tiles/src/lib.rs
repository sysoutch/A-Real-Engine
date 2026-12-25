//! Levels painted with tiles.
//!
//! ```
//! use real_engine::glam::IVec2;
//! use real_engine::prelude::*;
//! use real_tiles::{Layer, Solid, TileInfo, TileMap, Tilemap, Tileset, Turn};
//!
//! let mut app = App::new();
//! app.add_plugin(real_tiles::plugin);
//!
//! // Usually both come from files, see `from_ron`.
//! let mut tileset = Tileset { image: "meadow.png".into(), ..Default::default() };
//! tileset.tiles.push(TileInfo { solid: Solid::Full, ..TileInfo::new("grass", (0, 0)) });
//! app.world.resource_mut::<Assets<Tileset>>().add_named("meadow", tileset);
//!
//! let mut map = TileMap::new("meadow", 1.0);
//! map.layers.push(Layer::new("Ground", 0.0));
//! let grass = map.cell("grass", Turn::default()).unwrap();
//! map.fill(0, IVec2::new(-10, -3), IVec2::new(10, -1), grass);
//! let map = app.world.resource_mut::<Assets<TileMap>>().add(map);
//! app.world.spawn(Tilemap::new(map));
//! app.tick(1.0 / 60.0);
//!
//! // While the game runs:
//! let place = Vec3::new(0.5, -0.5, 0.0);
//! assert!(real_tiles::is_solid(&mut app.world, place));
//! assert_eq!(real_tiles::remove(&mut app.world, place, 0.0, None), Ok(1));
//! assert!(!real_tiles::is_solid(&mut app.world, place));
//! ```
//!
//! [`TileMap`] is the level as an asset and [`Tileset`] says what its tiles are.
//! Every object with a [`Tilemap`] changes a copy of its own, so a scene that
//! starts again has its walls back. Collisions are made by `real_runtime` from
//! the [`TilePart`]s below the object.

mod component;
mod looks;
mod map;
mod solids;
#[cfg(test)]
mod tests;
mod tileset;

pub use component::{
    center, changes, current, fill, find, forget_changes, get, has_tilemap, is_solid, map_of,
    plugin, refresh, remove, restore, size, TilePart, Tilemap,
};
pub use looks::{parts, shape_for, Look, Sheet, AROUND};
pub use map::{read, say, Cell, Layer, TileMap, Turn, MOST_AT_ONCE, REACH, SIDE};
pub use solids::Solids;
pub use tileset::{check_name, place_of, Joins, Solid, TileInfo, Tileset};
