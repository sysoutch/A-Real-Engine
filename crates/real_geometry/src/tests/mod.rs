//! Everything here runs without a graphics card.

mod check;
mod each;
mod examples;
mod names;
mod nodes;
mod store;

use std::collections::HashMap;
use std::sync::Arc;

use real_engine::prelude::*;

use crate::{from_markdown, Cache, Graph, Settings, Shape, Value};

fn graph(steps: &str) -> Graph {
    match from_markdown(steps) {
        Ok(made) => made.graph,
        Err(problems) => panic!("{problems:?}\n{steps}"),
    }
}

/// What the last node of some steps gives.
fn values(steps: &str) -> Result<Vec<Value>, String> {
    let graph = graph(steps);
    let last = *graph.nodes.keys().last().expect("there are nodes");
    let done = Cache::default().evaluate(&graph, &Settings::new(), last);
    done.map(|done| done.values(last).expect("it was made").to_vec())
        .map_err(|mistakes| mistakes[0].text.clone())
}

/// The shape that a node gives, written in one line.
fn shape(node: &str) -> Arc<Shape> {
    match values(&format!("- it = {node}")) {
        Ok(values) => match &values[0] {
            Value::Shape(shape) => shape.clone(),
            other => panic!("{node} gives {other:?}"),
        },
        Err(text) => panic!("{node}: {text}"),
    }
}

fn number(node: &str) -> f64 {
    match values(&format!("- it = {node}")) {
        Ok(values) => match values[0] {
            Value::Number(value) => value,
            ref other => panic!("{node} gives {other:?}"),
        },
        Err(text) => panic!("{node}: {text}"),
    }
}

fn failure(node: &str) -> String {
    values(&format!("- it = {node}")).expect_err(node)
}

#[track_caller]
fn near(a: f32, b: f32, most: f32) {
    assert!((a - b).abs() <= most, "{a} is not about {b}");
}

/// Closed, with its outside outside, also once it is made of triangles.
#[track_caller]
fn closed(shape: &Shape, what: &str) {
    assert_eq!(shape.open_edges(), 0, "{what} is open");
    assert!(shape.volume() > 0.0, "{what} is inside out");
    let mut triangles = 0;
    // Neighbors go along their edge in opposite directions, so the sum is 0.
    let mut edges: HashMap<[[u32; 3]; 2], i32> = HashMap::new();
    for part in shape.parts() {
        // Adding 0 makes 0 of -0.
        let at = |i: u32| {
            let place = part.mesh.vertices[i as usize].position;
            place.map(|along| (along + 0.0).to_bits())
        };
        for three in part.mesh.indices.as_chunks::<3>().0 {
            for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                let (a, b) = (at(three[a]), at(three[b]));
                *edges.entry([a.min(b), a.max(b)]).or_default() += if a < b { 1 } else { -1 };
            }
            triangles += 1;
        }
        for vertex in &part.mesh.vertices {
            let normal = Vec3::from(vertex.normal);
            assert!(normal.is_normalized(), "{what} has a normal {normal}");
        }
    }
    assert_eq!(triangles, shape.triangle_count(), "{what}");
    let ends = edges
        .iter()
        .filter(|(edge, sum)| edge[0] != edge[1] && **sum != 0);
    assert_eq!(ends.count(), 0, "{what} is torn into triangles");
}
