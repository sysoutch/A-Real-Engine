//! What the cache keeps, and that the same always gives the same.

use super::*;
use crate::{NodeId, Property};

const STEPS: &str = "
## Variables
- sides: number = 5, shown
- wide: number = 1, shown

## Steps
- body = cylinder(sides: sides)
- divided = subdivide(shape: body, steps: 2)
- bent = noise(shape: divided, strength: 0.1)
- result(shape: transform(shape: bent, size: [wide, 1, 1]))
";

fn made(cache: &mut Cache, graph: &Graph, settings: &Settings) -> Vec<String> {
    let last = *graph.nodes.keys().last().expect("there are nodes");
    let done = cache
        .evaluate(graph, settings, last)
        .expect("nothing is wrong");
    let kind = |id: &NodeId| graph.nodes[id].kind.clone();
    done.made.iter().map(kind).collect()
}

fn with(name: &str, value: f64) -> Settings {
    Settings::from([(name.into(), Property::Number(value))])
}

#[test]
fn only_what_changed_is_made_again() {
    let mut graph = graph(STEPS);
    let mut cache = Cache::default();
    let usual = Settings::new();
    assert_eq!(made(&mut cache, &graph, &usual).len(), 6);
    assert_eq!(made(&mut cache, &graph, &usual), [""; 0]);
    // Only what comes after the setting.
    let wider = with("wide", 2.0);
    assert_eq!(
        made(&mut cache, &graph, &wider),
        ["place", "transform", "result"]
    );
    // Both objects stay in the cache.
    assert_eq!(made(&mut cache, &graph, &usual), [""; 0]);
    assert_eq!(made(&mut cache, &graph, &wider), [""; 0]);
    // The same value in another way changes nothing.
    assert_eq!(made(&mut cache, &graph, &with("wide", 1.0)), [""; 0]);
    // Moving nodes in the editor neither.
    for node in graph.nodes.values_mut() {
        node.at.0 += 50.0;
    }
    assert_eq!(made(&mut cache, &graph, &usual), [""; 0]);
    let all = made(&mut cache, &graph, &with("sides", 6.0));
    assert_eq!(
        all,
        ["cylinder", "subdivide", "noise", "transform", "result"]
    );
    // Of the wrong kind, or unknown: the usual value.
    let odd = Settings::from([
        ("wide".into(), Property::Bool(true)),
        ("gone".into(), Property::Number(1.0)),
    ]);
    assert_eq!(made(&mut cache, &graph, &odd), [""; 0]);
}

#[test]
fn a_small_cache_lets_go() {
    let graph = graph(STEPS);
    let mut cache = Cache::with_bytes(100_000);
    let mut whole = Cache::default();
    for sides in 3..30 {
        let settings = with("sides", sides as f64);
        let small = cache.build(&graph, &settings);
        assert_eq!(small, whole.build(&graph, &settings));
        assert!(cache.bytes() <= 100_000);
    }
    assert!(whole.bytes() > 100_000);
    cache.clear();
    assert_eq!(cache.bytes(), 0);
}

#[test]
fn a_seed_always_gives_the_same() {
    let field = |seed: u32| {
        shape(&format!(
            "place copies(points: vary points(points: scatter(shape: plane(width: 9, depth: 9), seed: {seed}), turn: [0, 180, 0], seed: {seed}), shape_1: noise(shape: ball(detail: 1), seed: {seed}), shape_2: box(), seed: {seed})"
        ))
    };
    assert_eq!(field(4), field(4));
    assert_ne!(field(4).places, field(5).places);
    let parts = field(4).parts();
    let again = field(4).parts();
    assert_eq!(parts[0].mesh.indices, again[0].mesh.indices);
}
