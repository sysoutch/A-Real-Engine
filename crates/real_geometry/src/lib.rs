//! Geometry nodes: 3D models that a graph of connected steps builds. Each node
//! makes or changes geometry and hands it on, so the model stays editable.
//!
//! A [`Graph`] is what the file holds, in the same form as scripts made of
//! nodes. [`Catalogue`] knows every node there is, [`mistakes`] finds what is
//! wrong with a graph, and a [`Cache`] works it out, but only the nodes whose
//! inputs changed. Everything runs on the processor and needs no window:
//!
//! ```
//! use real_geometry::{from_markdown, Cache, Settings};
//!
//! # // The documentation takes one # away from each heading.
//! let fence = "
//! ### Variables
//! - length: number = 6, shown
//!
//! ### Steps
//! - posts = row(count: length, step: [1, 0, 0])
//! - post = box(size: [0.1, 1, 0.1])
//! - result(shape: place copies(points: posts, shape_1: post))
//! ";
//! let graph = from_markdown(fence).unwrap().graph;
//! let shape = Cache::default().build(&graph, &Settings::new()).unwrap();
//! assert_eq!(shape.pieces(), 6);
//! assert_eq!(shape.parts().len(), 1);
//! ```

mod catalogue;
mod check;
mod color;
mod curve;
mod edit;
mod evaluate;
mod field;
mod graph;
mod markdown;
mod nodes;
mod points;
mod reader;
mod shape;
mod simple;
mod stored;
#[cfg(test)]
mod tests;
mod value;

pub use catalogue::{readable, Catalogue, Definition, Names, Socket, Usual, GET, RESULT};
pub use check::{mistakes, varying, Mistake};
pub use curve::Curve;
pub use evaluate::{Cache, Evaluated, Settings};
pub use field::{Field, Source};
pub use graph::{Frame, Graph, Input, Node, NodeId, Variable, Wire, GEOMETRY_END};
pub use markdown::{from_markdown, instructions, to_markdown, FromMarkdown, Problem, EXAMPLE};
pub use points::{Point, Points};
pub use shape::{Corner, Face, Look, Part, Shape};
pub use stored::Stored;
pub use value::{Kind, Property, Value};
