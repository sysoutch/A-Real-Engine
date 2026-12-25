//! Pathfinding for Real Engine: where figures can walk, and ways around walls.
//!
//! Tell [`Nav`] what is solid, and it works out where a [`Figure`] can stand:
//! on several floors, up ramps and steps, under bridges, and in flat worlds
//! seen from above. Changes are worked out again in the background, and only
//! around them.
//!
//! ```
//! use real_engine::glam::{Mat4, Vec3};
//! use real_nav::{Figure, Nav, Shape, Solid};
//!
//! let mut nav = Nav::default();
//! let mut add = |id, size: Vec3, at: Vec3| {
//!     let shape = Shape::cuboid(size).into();
//!     nav.set_solid(id, Solid { shape, place: Mat4::from_translation(at) }, false);
//! };
//! add(1, Vec3::new(20.0, 1.0, 20.0), Vec3::new(0.0, -0.5, 0.0));
//! add(2, Vec3::new(1.0, 2.0, 8.0), Vec3::new(0.0, 1.0, 0.0));
//! let (from, to) = (Vec3::new(-4.0, 0.0, 0.0), Vec3::new(4.0, 0.0, 0.0));
//! let way = nav.way(&Figure::default(), from, to).unwrap();
//! assert!(way.complete && way.length() > 11.0);
//! ```
//!
//! A [`NavAgent`] walks such ways by itself, and around others that move.

mod agent;
mod avoid;
mod figure;
mod link;
mod mesh;
mod nav;
mod obstacle;
mod search;
mod solid;
#[cfg(test)]
mod tests;
mod tile;

pub use agent::{Goal, NavAgent, NavBody, NavState};
pub use figure::Figure;
pub use link::{LinkKind, NavLink};
pub use mesh::{Mesh, Quad};
pub use nav::{Link, Nav, Way};
pub use obstacle::{NavBlocks, NavObstacle, Obstacle, Obstacles};
pub use solid::{Shape, Solid};

use bevy_ecs::prelude::*;
use real_engine::app::{App, EngineSet, Stage};
use real_engine::transform::GlobalTransform;

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NavSet {
    /// In `FixedPost`: agents decide how fast they go where. Whoever moves
    /// their bodies comes after it.
    Think,
    /// In `PreUpdate`: agents without a body move.
    Glide,
    /// In `PostUpdate`, after transforms: goes on with what changed.
    Work,
}

pub fn plugin(app: &mut App) {
    app.world.init_resource::<Nav>();
    app.world.init_resource::<Obstacles>();
    app.add_systems(Stage::FixedPost, agent::think.in_set(NavSet::Think));
    app.add_systems(
        Stage::PreUpdate,
        (agent::follow, agent::glide).chain().in_set(NavSet::Glide),
    );
    app.add_systems(
        Stage::PostUpdate,
        (find_links, work)
            .chain()
            .in_set(NavSet::Work)
            .after(EngineSet::Transforms),
    );
}

/// Where a link begins and ends in the world.
pub fn link_of(link: &NavLink, place: &GlobalTransform) -> Link {
    Link {
        from: place.0.transform_point3(real_engine::glam::Vec3::ZERO),
        to: place.0.transform_point3(link.to),
        both_ways: link.both_ways,
        kind: link.kind,
        height: link.height,
        cost: link.cost,
    }
}

/// Tells the navigation about all links of the world.
pub fn find_links(mut nav: ResMut<Nav>, links: Query<(&NavLink, &GlobalTransform)>) {
    if nav.is_used() {
        let links = links.iter().map(|(link, place)| link_of(link, place));
        nav.set_links(links.collect());
    }
}

fn work(mut nav: ResMut<Nav>, agents: Query<&GlobalTransform, With<NavAgent>>) {
    if nav.is_used() {
        let middles: Vec<_> = agents
            .iter()
            .map(|place| place.0.w_axis.truncate())
            .collect();
        nav.work(&middles);
    }
}
