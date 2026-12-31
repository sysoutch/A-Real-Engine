//! Values that differ for every place, face or point.

use super::*;
use crate::{mistakes, varying, Input, Node, Points};

/// The last line gives points.
fn points(steps: &str) -> Points {
    match &values(steps).unwrap_or_else(|text| panic!("{text}\n{steps}"))[0] {
        Value::Points(points) => Points::clone(points),
        other => panic!("{other:?}"),
    }
}

fn last_shape(steps: &str) -> Arc<Shape> {
    match &values(steps).unwrap_or_else(|text| panic!("{text}\n{steps}"))[0] {
        Value::Shape(shape) => shape.clone(),
        other => panic!("{other:?}"),
    }
}

fn stored(shape: &Shape, name: &str) -> Vec<f64> {
    let values = shape.stored.get(name).expect("it was stored").iter();
    let numbers = values.map(|value| match value {
        Value::Number(value) => *value,
        other => panic!("{other:?}"),
    });
    numbers.collect()
}

#[test]
fn math_takes_one_value_and_a_value_for_each_place() {
    // Each place moves by twice its own height, and by one.
    let shape = shape("move places(shape: box(), by: [0, split place(position).y * 2 + 1, 0])");
    let (low, high) = shape.bounds();
    assert_eq!((low.y, high.y), (-0.5, 2.5));
    // The same nodes with one value for everything.
    assert_eq!(number("split place([1, 2, 3]).y * 2 + 1"), 5.0);
    // A choice for each place: only the upper half moves.
    let steps = "- up = greater(a: split place(position).y, b: 0)\n- it = push(shape: box(), by: pick(condition: up, yes: 1, no: 0))";
    let (low, high) = last_shape(steps).bounds();
    assert_eq!(low.y, -0.5);
    near(high.y, 0.5 + 1.0 / 3f32.sqrt(), 1e-5);
    // The condition is one for everything: also shapes can be chosen.
    let steps = "- a = noise at()\n- b = pick(condition: true, yes: a, no: 5)\n- it = push(shape: box(), by: b)";
    assert_eq!(last_shape(steps).open_edges(), 0);
    let round = shape_volume("push(shape: ball(radius: 1, detail: 3), by: 0.5)");
    near(round, shape_volume("ball(radius: 1.5, detail: 3)"), 0.01);
}

fn shape_volume(node: &str) -> f32 {
    shape(node).volume()
}

#[test]
fn noise_that_differs_keeps_shapes_closed() {
    for node in [
        "push(shape: ball(), by: noise at(size: 0.3, high: 0.2))",
        "noise(shape: subdivide(shape: box(), steps: 3), strength: split place(position).y * 0.2)",
        "bevel(shape: store(shape: box(), value: place number), width: 0.1, steps: 2)",
        "subdivide(shape: store(shape: box(), value: position), steps: 2, round: true)",
    ] {
        closed(&shape(node), node);
    }
}

#[test]
fn faces_are_covered_one_by_one() {
    let steps = "- top = greater(a: split place(normal).y, b: 0.9)\n- wood = material(shape: box(), material: \"wood\")\n- it = material(shape: wood, material: \"grass\", where: top)";
    let parts = last_shape(steps).parts();
    let count = |i: usize| (&*parts[i].material, parts[i].mesh.indices.len());
    assert_eq!([count(0), count(1)], [("wood", 30), ("grass", 6)]);
    let steps = "- side = less(a: split place(normal).y, b: 0.5)\n- it = paint(shape: box(), color: pick(condition: side, yes: \"#ff0000\", no: \"#00ff00\"), on: \"faces\")";
    for vertex in &last_shape(steps).parts()[0].mesh.vertices {
        let is_top = vertex.normal[1] > 0.5;
        assert_eq!(vertex.color[1] == 255, is_top);
    }
    // On places, colors flow into each other: a corner has one color.
    let steps = "- high = split place(position).y + 0.5\n- it = paint(shape: box(), color: mix colors(part: high), where: greater(a: high, b: 0.5))";
    for vertex in &last_shape(steps).parts()[0].mesh.vertices {
        // The lower ones were not chosen, and stay white as well.
        assert_eq!(vertex.color, [255; 4]);
    }
}

#[test]
fn points_follow_what_differs() {
    // All on the right half, and still as many.
    let steps = "- right = greater(a: split place(position).x, b: 0)\n- it = scatter(shape: plane(width: 10, depth: 10), count: 50, density: pick(condition: right, yes: 1, no: 0))";
    let right = points(steps);
    assert_eq!(right.len(), 50);
    assert!(right.iter().all(|point| point.at.x > 0.0));
    assert_eq!(
        points("- it = scatter(shape: plane(), density: 0)").len(),
        0
    );
    let few = points("- it = thin out(points: row(count: 9), keep: pick(condition: less(a: place number, b: 4), yes: 1, no: 0))");
    assert_eq!(few.len(), 4);
    let turned = points("- it = move points(points: row(count: 3), turn: [0, place number * 90, 0], size: place number + 1)");
    near((turned[1].turn * Vec3::Z).x, 1.0, 1e-5);
    assert_eq!(turned[2].size, Vec3::splat(3.0));
    // Copies: how large each one is, and which shape.
    let copies = shape("place copies(points: row(count: 3, step: [10, 0, 0]), shape_1: box(), shape_2: ball(detail: 0), size: place number + 1, choice: remainder(a: place number, b: 2) + 1)");
    assert_eq!(copies.faces().len(), 6 + 20 + 6);
    near(copies.bounds().1.y, 1.5, 1e-5);
    let text = failure("place copies(points: row(), shape_1: box(), choice: 2)");
    assert!(text.contains("no shape 2, only 1 to 1"), "{text}");
}

#[test]
fn stored_values_come_along() {
    let marked = "store(shape: box(), name: \"a\", value: split place(position).y)";
    let heights = |shape: &Shape| {
        shape
            .places()
            .iter()
            .map(|at| at.y as f64)
            .collect::<Vec<_>>()
    };
    // In between lies what is in between.
    let divided = shape(&format!("subdivide(shape: {marked}, steps: 2)"));
    assert_eq!(stored(&divided, "a"), heights(&divided));
    let cut = shape(&format!("bevel(shape: {marked}, width: 0.1)"));
    let values = stored(&cut, "a");
    assert_eq!(values.len(), cut.places().len());
    for (value, height) in values.iter().zip(heights(&cut)) {
        assert!(value.abs() == 0.5 && value.signum() == height.signum());
    }
    // It is the value from before, also when the shape moved since.
    let moved = shape(&format!("transform(shape: {marked}, move: [0, 7, 0])"));
    assert_eq!(stored(&moved, "a")[0], -0.5);
    // The other shape has none.
    let both = shape(&format!(
        "join shapes(shape_1: ball(detail: 0), shape_2: {marked})"
    ));
    let values = stored(&both, "a");
    assert!(values.len() == 20 && values[..12].iter().all(|value| *value == 0.0));
    assert_eq!(values[12..], stored(&shape(marked), "a"));
    let welded = shape(&format!("weld(shape: mirror(shape: {marked}))"));
    assert_eq!(stored(&welded, "a").len(), welded.places().len());
    // From a surface to points, and from points to copies.
    let steps = "- field = store(shape: plane(width: 4, depth: 4), name: \"x\", value: split place(position).x)\n- it = scatter(shape: field, count: 20)";
    let found = points(steps);
    let values = found.stored.get("x").expect("it came along");
    for (value, point) in values.iter().zip(found.iter()) {
        assert!(matches!(value, Value::Number(x) if (*x as f32 - point.at.x).abs() < 1e-5));
    }
    let copies = last_shape(&format!(
        "{steps}\n- all = place copies(points: it, shape_1: box())"
    ));
    let values = stored(&copies, "x");
    assert_eq!(values.len(), 20 * 8);
    assert!(values
        .chunks(8)
        .all(|copy| copy.iter().all(|value| *value == copy[0])));
    let kept = shape("clean up(shape: store(shape: box(), value: 1))");
    assert!(kept.stored.is_empty());
}

#[test]
fn what_cannot_differ_says_so() {
    for (node, part) in [
        ("ball(radius: noise at())", "Radius: this needs one value for everything"),
        ("push(shape: box(), by: stored number(name: \"a\"))", "nothing named `a` is stored in this shape"),
        ("push(shape: store(shape: box(), name: \"a\", value: normal), by: stored number(name: \"a\"))", "`a` was stored as place, not as number"),
        ("push(shape: box(), by: 1 / place number)", "\"Divide\", for one of the places: nothing can be divided by 0"),
        ("pick(condition: greater(a: place number, b: 1), yes: box(), no: ball())", "shape cannot be chosen for each place"),
        ("pick(condition: greater(a: place number, b: 1), yes: 1, no: true)", "of the same kind"),
        ("store(shape: box(), value: \"red\")", "is not a color"),
        ("store(shape: box(), value: box())", "shape cannot be stored"),
    ] {
        let text = failure(node);
        assert!(text.contains(part), "{node}: {text}");
    }
    // Before anything is worked out too, and also behind other nodes.
    let graph = graph("- far = place number * 2 + 1\n- one = 5 + 1\n- it = ball(radius: far)\n- result(shape: it)");
    let found = mistakes(&graph);
    assert!(
        found
            .iter()
            .any(|one| one.is_serious && one.text.contains("Radius")),
        "{found:?}"
    );
    let kinds: Vec<&str> = varying(&graph)
        .iter()
        .map(|id| &*graph.nodes[id].kind)
        .collect();
    assert_eq!(kinds, ["place number", "multiply", "add"]);
}

#[test]
fn a_very_long_calculation_does_not_fill_the_stack() {
    let mut graph = Graph::default();
    graph.add(Node::new("place number"));
    for before in 1..5000 {
        graph.add(Node::new("add").with("a", Input::From(before, "result".into())));
    }
    let done = Cache::default().evaluate(&graph, &Settings::new(), 5000);
    assert!(done.expect_err("too long")[0].text.contains("300 steps"));
}

/// The key of a rule has to cover everything that it is made of.
#[test]
fn the_cache_knows_rules() {
    let text = "## Variables\n- seed: number = 1\n- high: number = 0.2\n\n## Steps\n- by = noise at(size: 0.5, high: high, seed: seed) * 2\n- result(shape: push(shape: ball(), by: by))";
    let graph = graph(text);
    let mut cache = Cache::default();
    let mut build = |name: &str, value: f64| {
        let settings = Settings::from([(name.into(), crate::Property::Number(value))]);
        let last = *graph.nodes.keys().last().expect("there are nodes");
        let done = cache
            .evaluate(&graph, &settings, last)
            .expect("nothing is wrong");
        let kinds: Vec<&str> = done.made.iter().map(|id| &*graph.nodes[id].kind).collect();
        let fresh = Cache::default().build(&graph, &settings).expect("the same");
        match done.values(last) {
            Some([Value::Shape(shape)]) => assert_eq!(*shape, fresh),
            other => panic!("{other:?}"),
        }
        (kinds.join(", "), fresh)
    };
    let (_, first) = build("seed", 1.0);
    let (kinds, second) = build("seed", 2.0);
    assert_eq!(kinds, "noise at, multiply, push, result");
    assert_ne!(first, second);
    let (kinds, third) = build("high", 0.3);
    assert_eq!(kinds, "noise at, multiply, push, result");
    assert_ne!(first, third);
    assert_eq!(build("seed", 1.0).0, "");
    // One value and a value for each place of the same number are two things.
    assert_ne!(
        shape("push(shape: box(), by: 0)"),
        shape("push(shape: box(), by: place number)")
    );
}
