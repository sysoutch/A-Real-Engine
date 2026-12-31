//! Each node, by what it is for.

use std::collections::BTreeSet;

use super::*;
use crate::{Catalogue, Input, Kind, Node, Usual};

const CLOSED: &[&str] = &[
    "box(size: [1, 2, 3])",
    "box(size: [-1, 2, 3])",
    "ball(radius: 1, detail: 2)",
    "cylinder(radius: 1, top: 0.5, height: 2, sides: 7)",
    "cylinder(radius: 1, top: 0, height: 2)",
    "ring(radius: 1, thick: 0.2)",
    "tube(curve: line(to: [0, 2, 0]), radius: 0.2)",
    "tube(curve: circle(radius: 2), radius: 0.2)",
    "tube(curve: spiral(), radius: 0.1, end_radius: 0)",
    "sweep(outline: rectangle(width: 0.2, height: 0.1), along: curve(point_1: [0, 0, 0], point_2: [2, 0, 0], point_3: [2, 1, 3]))",
    "sweep(outline: rectangle(width: 0.2, height: 0.1), along: circle(radius: 3))",
    "sweep(outline: circle(radius: 0.1, standing: true), along: spiral(turns: 3), end_size: 0.2)",
    "extrude(outline: circle(), by: [0, 2, 0])",
    "extrude(outline: circle(), by: [0.3, -2, 0])",
    "extrude(outline: curve(point_1: [0, 0, 0], point_2: [3, 0, 0], point_3: [3, 3, 0], point_4: [2, 3, 0], point_5: [2, 1, 0], point_6: [0, 1, 0], closed: true), by: [0, 0, 1])",
    "mirror(shape: box(), axis: \"y\", keep: false)",
    "transform(shape: cylinder(), move: [1, 2, 3], turn: [30, 40, 50], size: [-1, 2, 1])",
    "subdivide(shape: cylinder(sides: 5), steps: 2)",
    "subdivide(shape: box(), steps: 3, round: true)",
    "bevel(shape: box(), width: 0.1)",
    "bevel(shape: box(), width: 0.1, steps: 3)",
    "bevel(shape: box(), width: 100)",
    "bevel(shape: cylinder(), width: 0.05, steps: 2)",
    "bevel(shape: cylinder(sides: 5, top: 0), width: 0.03, steps: 2)",
    "bevel(shape: extrude(outline: curve(point_1: [0, 0, 0], point_2: [3, 0, 0], point_3: [3, 3, 0], point_4: [2, 3, 0], point_5: [2, 1, 0], point_6: [0, 1, 0], closed: true), by: [0, 0, 1]), width: 0.1, steps: 2)",
    "smooth(shape: subdivide(shape: box(), steps: 2))",
    "noise(shape: subdivide(shape: box(), steps: 3), strength: 0.2)",
    "noise(shape: ball(), strength: 0.2, way: \"up\")",
    "noise(shape: ball(), strength: 0.2, way: \"everywhere\")",
    "twist(shape: subdivide(shape: box(), steps: 2), degrees: 90)",
    "clean up(shape: join shapes(shape_1: box(size: [3, 1, 1]), shape_2: box(size: [1, 3, 1])))",
    "place copies(points: grid(), shape_1: box(size: [0.5, 0.5, 0.5]), shape_2: ball(radius: 0.2, detail: 1))",
    "paint(shape: material(shape: box(), material: \"wood\"), color: \"#f00\")",
    "lay picture(shape: shade(shape: cylinder(), angle: 0), size: 2)",
];

#[test]
fn closed_shapes_stay_closed() {
    for node in CLOSED {
        closed(&shape(node), node);
    }
}

/// So nobody forgets to try a new one: every node works with its usual values.
#[test]
fn every_node_does_something() {
    for definition in Catalogue::get().iter() {
        let mut graph = Graph::default();
        let mut node = Node::new(&definition.kind);
        let mut give = |socket: &str, kind: Kind| {
            if kind == Kind::Any {
                node.inputs.insert(socket.into(), Input::Number(1.0));
                return;
            }
            let kind = match kind {
                Kind::Shape => "box",
                Kind::Curve => "circle",
                Kind::Points => "row",
                _ => "place",
            };
            let mut other = Node::new(kind);
            if kind == "circle" {
                other = other.with("standing", Input::Flag(true));
            }
            let from = graph.add(other);
            node.inputs
                .insert(socket.into(), Input::From(from, "result".into()));
        };
        for socket in &definition.inputs {
            if socket.usual == Usual::Missing {
                give(&socket.name, socket.kind);
            }
        }
        if let Some(many) = &definition.many {
            give(&many.name.replace("_n", "_1"), many.kind);
            give(&many.name.replace("_n", "_2"), many.kind);
        }
        if definition.kind == "extrude" {
            node = node.with("by", Input::Place(0.0, 0.0, 1.0));
        }
        let id = graph.add(node);
        let done = Cache::default().evaluate(&graph, &Settings::new(), id);
        let done = done.unwrap_or_else(|text| panic!("{}: {text:?}", definition.kind));
        let values = done.values(id).expect("it was made");
        for (value, output) in values.iter().zip(&definition.outputs) {
            assert!(value.kind().fits(output.kind), "{}", definition.kind);
        }
        let outputs = definition.outputs.len().max(1);
        assert_eq!(values.len(), outputs, "{}", definition.kind);
        assert!(definition.help.len() > 5, "{}", definition.kind);
    }
    let kinds: BTreeSet<_> = Catalogue::get().iter().map(|one| &one.kind).collect();
    assert_eq!(
        kinds.len(),
        Catalogue::get().iter().count(),
        "two have one name"
    );
}

#[test]
fn shapes_have_the_right_size() {
    near(shape("box(size: [1, 2, 3])").volume(), 6.0, 1e-5);
    near(shape("ball(radius: 1, detail: 5)").volume(), 4.19, 0.02);
    near(
        shape("cylinder(radius: 1, top: 1, height: 2, sides: 200)").volume(),
        std::f32::consts::TAU,
        0.01,
    );
    // A mitered corner keeps the width of what comes before and after it.
    let bend = "sweep(outline: rectangle(width: 0.2, height: 0.1), along: curve(point_1: [0, 0, 0], point_2: [2, 0, 0], point_3: [2, 0, 2]))";
    near(shape(bend).volume(), 4.0 * 0.02, 1e-5);
    let (low, high) = shape(bend).bounds();
    near(high.x, 2.1, 1e-5);
    near(low.z, -0.1, 1e-5);
    let (low, _) = shape("put on ground(shape: ball(radius: 2))").bounds();
    near(low.y, 0.0, 1e-5);
    // Twelve edges with a cut of 45 degrees, and eight corners.
    let cut = shape("bevel(shape: box(), width: 0.1)");
    assert_eq!(cut.faces().len(), 6 + 12 + 8);
    near(
        cut.volume(),
        1.0 - 12.0 * 0.005 * 0.8 - 8.0 * (0.001 - 0.001 / 6.0),
        1e-5,
    );
    let (low, high) = cut.bounds();
    assert!((low + 0.5).abs().max_element() < 1e-6 && (high - 0.5).abs().max_element() < 1e-6);
    let rounder = shape("bevel(shape: box(), width: 0.1, steps: 3)");
    assert!(rounder.volume() < cut.volume());
    assert!(rounder.volume() > 0.9);
    // A plane faces up, and a fence of flat things has its two ends.
    let flat = shape("plane(width: 2, depth: 3, steps: 4)");
    assert_eq!((flat.faces().len(), flat.open_edges()), (16, 16));
    assert!(flat
        .faces()
        .all(|(_, corners)| flat.normal(corners).y > 0.99));
    // Dividing alone does not change anything.
    near(
        shape("subdivide(shape: box(), steps: 3)").volume(),
        1.0,
        1e-5,
    );
}

#[test]
fn light_flows_over_soft_edges_only() {
    let vertices = |node: &str| shape(node).parts()[0].mesh.vertices.len();
    assert_eq!(vertices("box()"), 24);
    // Eight sides turn 45 degrees at each edge, which is still an edge.
    assert_eq!(vertices("cylinder(sides: 8)"), 2 * 8 + 4 * 8);
    let round = vertices("cylinder(sides: 16)");
    assert_eq!(round, 2 * 16 + 2 * 17);
    let flat = vertices("shade(shape: cylinder(sides: 16), angle: 0)");
    assert_eq!(flat, 2 * 16 + 4 * 16);
}

#[test]
fn looks_are_kept_apart() {
    let both = "join shapes(shape_1: paint(shape: material(shape: box(), material: \"wood\"), color: \"#ff0000\"), shape_2: ball(), shape_3: material(shape: ball(), material: \"wood\"))";
    let parts = shape(both).parts();
    let names: Vec<&str> = parts.iter().map(|part| &*part.material).collect();
    assert_eq!(names, ["", "wood"]);
    assert_eq!(parts[1].mesh.vertices[0].color, [255, 0, 0, 255]);
    assert!(failure("paint(shape: box(), color: \"red\")").contains("#8a5a2b"));
    let shape = shape("paint by height(shape: box(), low: \"#000\", high: \"#fff\")");
    for vertex in &shape.parts()[0].mesh.vertices {
        let bright = if vertex.position[1] > 0.0 { 255 } else { 0 };
        assert_eq!(vertex.color[0], bright);
    }
}

fn points(node: &str) -> crate::Points {
    match &values(&format!("- it = {node}")).unwrap_or_else(|text| panic!("{text}"))[0] {
        Value::Points(points) => crate::Points::clone(points),
        other => panic!("{other:?}"),
    }
}

#[test]
fn points_lie_where_they_should() {
    let along = points("points along(curve: line(to: [3, 0, 0]), apart: 1)");
    let places: Vec<f32> = along.iter().map(|point| point.at.x).collect();
    assert_eq!(places, [0.0, 1.0, 2.0, 3.0]);
    // They look along the curve.
    near((along[0].turn * Vec3::Z).x, 1.0, 1e-5);
    let closed =
        points("points along(curve: rectangle(width: 2, height: 2, standing: false), apart: 1)");
    assert_eq!(closed.len(), 8);
    let steep = points("points along(curve: line(to: [0, 3, 3]), apart: 1, upright: false)");
    near((steep[1].turn * Vec3::Z).y, 0.5f32.sqrt(), 1e-5);
    let steep = points("points along(curve: line(to: [0, 3, 3]), apart: 1)");
    near((steep[1].turn * Vec3::Y).y, 1.0, 1e-5);

    let spread = points("scatter(shape: plane(width: 10, depth: 10), count: 40, apart: 0.8)");
    assert_eq!(spread.len(), 40);
    for (i, a) in spread.iter().enumerate() {
        assert!(a.at.abs().max_element() <= 5.0 && a.at.y == 0.0);
        assert!(spread[..i].iter().all(|b| a.at.distance(b.at) >= 0.8));
    }
    // Only the upper side of a box is flat enough.
    let top = points("scatter(shape: box(), count: 30, steepest: 20)");
    assert!(top.len() == 30 && top.iter().all(|point| (point.at.y - 0.5).abs() < 1e-6));
    let leaning = points("scatter(shape: ball(radius: 1), count: 30, upright: false)");
    assert!(leaning
        .iter()
        .all(|point| (point.turn * Vec3::Y).dot(point.at.normalize()) > 0.98));

    let varied =
        points("vary points(points: row(count: 50), move: [0, 0, 0.5], smallest: 0.5, largest: 2)");
    for (i, point) in varied.iter().enumerate() {
        assert!(point.at.x == i as f32 && point.at.z.abs() <= 0.5);
        assert!((0.5..=2.0).contains(&point.size.x));
    }
    let few = points("thin out(points: row(count: 1000), keep: 0.3)").len();
    assert!((240..360).contains(&few), "{few}");
    assert_eq!(points("thin out(points: row(count: 9), keep: 1)").len(), 9);
}

#[test]
fn numbers_are_calculated() {
    for (node, wanted) in [
        ("1 + 2 * 3 - 4 / 2", 5.0),
        ("-(2 + 3) * -2", 10.0),
        ("remainder(a: -1, b: 3)", 2.0),
        ("limit(value: 5, high: 2)", 2.0),
        ("mix(a: 10, b: 20, part: 0.25)", 12.5),
        ("round(2.5)", 3.0),
        ("split place([1, 2, 3] * 2 - [0, 1, 0]).y + 0", 3.0),
        (
            "pick(condition: greater(a: 2, b: 1), yes: 7, no: 8) + 0",
            7.0,
        ),
        (
            "length(pick(condition: false, yes: [1, 0, 0], no: [0, 2, 0]) * 3)",
            6.0,
        ),
        (
            "curve length(circle(radius: 1, sides: 4))",
            4.0 * 2f64.sqrt(),
        ),
        ("count points(grid(columns: 3, rows: 4))", 12.0),
        ("length(measure(box(size: [2, 3, 6])).size)", 7.0),
    ] {
        near(number(node) as f32, wanted as f32, 1e-5);
    }
    let die: BTreeSet<i32> = (0..100)
        .map(|seed| number(&format!("random whole(seed: {seed})")) as i32)
        .collect();
    assert_eq!(die.into_iter().collect::<Vec<_>>(), [1, 2, 3, 4, 5, 6]);
}

#[test]
fn what_makes_no_sense_is_said_in_words() {
    for (node, part) in [
        ("1 / 0", "divided by 0"),
        ("root(-1)", "square root"),
        ("row(count: 1000000)", "100000 are the most"),
        (
            "place copies(points: row(count: 90000), shape_1: ball(detail: 5))",
            "are the most",
        ),
        (
            "subdivide(shape: ball(detail: 6), steps: 6)",
            "are the most",
        ),
        ("sweep(outline: circle(), along: line())", "stand upright"),
        (
            "tube(curve: line(from: [1, 1, 1], to: [1, 1, 1]))",
            "two different places",
        ),
        ("extrude(outline: line())", "has to be closed"),
        (
            "extrude(outline: circle(), by: [1, 0, 0])",
            "away from the outline",
        ),
        ("even curve(curve: line(), apart: 0)", "greater than 0"),
        ("noise(shape: box(), size: 0)", "greater than 0"),
        ("place copies(points: row())", "at least one shape"),
        ("power(a: 10, b: 1000)", "too large"),
        (
            "tube(curve: pick(condition: true, yes: box(), no: line()))",
            "needs curve, not shape",
        ),
    ] {
        let text = failure(node);
        assert!(text.contains(part), "{node}: {text}");
    }
}
