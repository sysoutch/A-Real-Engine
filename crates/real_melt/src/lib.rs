//! Rock that melts: heat spreads through it, cools down and runs along, and
//! where it gets too hot the rock is gone. What is left glows, then stays
//! scorched and glassy.
//!
//! ```
//! use real_engine::prelude::*;
//! use real_melt::{Heat, Meltable};
//!
//! let mut app = App::new();
//! app.add_plugin(real_melt::plugin);
//! let mesh = app.world.resource_mut::<Assets<Mesh>>().add(Mesh::sphere(1.0));
//! let gray = Material::lit(srgb(0.5, 0.5, 0.5));
//! let material = app.world.resource_mut::<Assets<Material>>().add(gray);
//! let rock = app.world.spawn((Meltable::default(), MeshRenderer { mesh, material })).id();
//!
//! let hole = Heat { melt: 1.5, ..Heat::ball(Vec3::X, 0.6, 2.0) };
//! assert!(real_melt::heat(&mut app.world, &hole));
//! app.tick(0.05);
//! assert!(real_melt::gone(&mut app.world, rock) > 0.01);
//! ```
//!
//! The heat lives in a small grid on the processor and is only worked out where
//! something is hot. The surface is a mesh of its own as soon as something is
//! hit, so depth, shadows, mirror images and collisions work as for everything
//! else, in browsers with WebGL2 too. Before that, nothing costs anything.

mod body;
mod component;
mod heat;
mod noise;
mod shape;
#[cfg(test)]
mod tests;

pub use component::{
    gone, heat, is_hot, plugin, ray, restore, temperature, Carved, Crumbs, Found, Heat, MeltPart,
    Meltable,
};
pub use shape::Shape;
