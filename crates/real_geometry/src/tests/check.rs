//! Mistakes in graphs, and the two ways to write one.

use super::*;
use crate::Input;
use crate::*;

fn texts(graph: &Graph) -> Vec<(NodeId, String)> {
    let serious = mistakes(graph).into_iter().filter(|one| one.is_serious);
    serious.map(|one| (one.node, one.text)).collect()
}

fn from(id: NodeId, output: &str) -> Input {
    Input::From(id, output.into())
}

#[test]
fn wrong_wires_are_named() {
    let mut graph = Graph::default();
    let row = graph.add(Node::new("row"));
    let result = graph.add(Node::new(RESULT).with("shape", from(row, "result")));
    assert_eq!(
        texts(&graph),
        [(result, "Shape: this needs shape, not points".into())]
    );
    for (node, part) in [
        (Node::new("bix"), "no node named `bix`"),
        (
            Node::new("box").with("siz", Input::Number(1.0)),
            "no socket named `siz`, it has size",
        ),
        (
            Node::new("box").with("size", Input::Number(1.0)),
            "needs place, not number",
        ),
        (Node::new("stand"), "no node named"),
        (
            Node::new("put on ground"),
            "Shape is missing: connect something that gives shape",
        ),
        (
            Node::new("put on ground").with("shape", from(99, "result")),
            "comes from nowhere",
        ),
        (
            Node::new("put on ground").with("shape", from(1, "size")),
            "\"Row\" gives nothing named `size`",
        ),
        (
            Node {
                of: "wide".into(),
                ..Node::new(GET)
            },
            "no variable named `wide`",
        ),
        (
            Node::new("mirror")
                .with("axis", Input::Text("w".into()))
                .with("shape", from(5, "result")),
            "`w` is none of x, y, z",
        ),
    ] {
        let mut graph = Graph::default();
        graph.add(Node::new("row"));
        graph.nodes.insert(5, Node::new("box"));
        let id = graph.add(node);
        let found = texts(&graph);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].0 == id && found[0].1.contains(part), "{found:?}");
        // Working it out says the same.
        let result = Cache::default().evaluate(&graph, &Settings::new(), id);
        assert_eq!(result.expect_err("it is wrong")[0].text, found[0].1);
    }
}

#[test]
fn circles_are_found() {
    let mut graph = Graph::default();
    graph.add(Node::new("smooth").with("shape", from(3, "result")));
    graph.add(Node::new("subdivide").with("shape", from(1, "result")));
    graph.add(Node::new("noise").with("shape", from(2, "result")));
    let result = graph.add(Node::new(RESULT).with("shape", from(3, "result")));
    let found = texts(&graph);
    assert_eq!(found.len(), 1, "{found:?}");
    let text = "its wires go in a circle: Smooth (1) → Subdivide (2) → Noise (3) → Smooth (1)";
    assert_eq!(found[0].1, text);
    let failed = Cache::default().evaluate(&graph, &Settings::new(), result);
    assert!(failed.expect_err("a circle")[0].text.contains("circle"));
    assert!(to_markdown(&graph, "Circle").is_err());
    // A node that needs itself.
    let mut graph = Graph::default();
    graph.add(Node::new("smooth").with("shape", from(1, "result")));
    assert_eq!(texts(&graph).len(), 1);
    // A very long line is no circle, and does not fill the stack.
    let mut graph = Graph::default();
    graph.add(Node::new("number"));
    for before in 1..20_000 {
        graph.add(Node::new("number").with("value", from(before, "result")));
    }
    assert_eq!(texts(&graph), []);
}

#[test]
fn there_is_one_result() {
    let none = Cache::default().build(&graph("- it = box()"), &Settings::new());
    assert!(none.expect_err("no result")[0]
        .text
        .contains("no node `result`"));
    let two = graph("- result(shape: box())\n- result(shape: ball())");
    assert_eq!(texts(&two).len(), 1);
    assert!(Cache::default().build(&two, &Settings::new()).is_err());
    // What nothing needs is only a hint, and its mistakes hold up nothing.
    let mut spare = graph("- a = row()\n- result(shape: box())");
    spare.add(Node::new("bevel"));
    assert_eq!(
        mistakes(&spare)
            .iter()
            .filter(|one| !one.is_serious)
            .count(),
        2
    );
    assert!(Cache::default().build(&spare, &Settings::new()).is_ok());
}

/// The form of the file must not change by itself: it is under version control.
#[test]
fn the_file_stays_as_it_is() {
    const FILE: &str = r##"(
    variables: [
        (name: "length", kind: Number, usual: Some(Number(6.0)), shown: true, about: "How long the fence is"),
        (name: "path", kind: Curve, usual: Some(Curve((points: [(0.0, 0.0, 0.0), (1.0, 0.5, 0.0)])))),
    ],
    nodes: {
        1: (kind: "get", of: "length", at: (0.0, 0.0)),
        2: (kind: "row", at: (240.0, 0.0), with: {"count": From(1, "value"), "step": Place(1.0, 0.0, 0.0)}),
        3: (kind: "box", at: (240.0, 160.0), with: {"size": Place(0.1, 1.0, 0.1)}),
        10: (kind: "place copies", at: (480.0, 0.0), with: {"points": From(2, "result"), "shape_1": From(3, "result")}),
        11: (kind: "result", at: (720.0, 0.0), with: {"shape": From(10, "result")}),
    },
    frames: [
        (text: "Posts", at: (0.0, -40.0), size: (600.0, 400.0), color: 2),
    ],
)
"##;
    let graph = Graph::read(FILE).expect("the file is right");
    assert_eq!(graph.write(), FILE);
    assert_eq!(texts(&graph), []);
    let shape = Cache::default().build(&graph, &Settings::new());
    assert_eq!(shape.expect("it can be built").pieces(), 6);
    assert_eq!(Graph::read(&Graph::default().write()), Ok(Graph::default()));
    assert!(Graph::read("(nods: {})").is_err());
}

#[test]
fn markdown_comes_back_the_same() {
    for text in [EXAMPLE, examples::ROCKS] {
        let made = from_markdown(text).unwrap_or_else(|problems| panic!("{problems:?}"));
        assert_eq!(texts(&made.graph), []);
        let name = made.name.expect("it has a heading");
        let written = to_markdown(&made.graph, &name).expect("it has no circle");
        let again = from_markdown(&written).unwrap_or_else(|text| panic!("{text:?}\n{written}"));
        assert_eq!(to_markdown(&again.graph, &name), Ok(written));
        assert_eq!(again.graph.nodes.len(), made.graph.nodes.len());
        let build = |graph| Cache::default().build(graph, &Settings::new());
        assert_eq!(build(&again.graph), build(&made.graph));
    }
    let all = instructions("A lamp");
    assert!(all.contains("A lamp") && all.contains("`bevel(shape: shape, width: number = 0.05"));
    assert!(all.contains("shape_n: shape"), "{all}");
}

#[test]
fn problems_name_their_line() {
    let text = "# A\n\n## Variables\n- n: numbr\n- s: shape\n\n## Steps\n- a = bix()\n- b = box(siz: 1)\n- c = ghost\n- box()\n- d = box(\n- e = 1 + [1, 2, 3]\n- f = 1\n- f = 2\n- g = box() box\n- h = measure(box()).wide\n";
    let found = from_markdown(text).expect_err("all is wrong");
    let lines: Vec<usize> = found.iter().map(|one| one.line).collect();
    assert_eq!(
        lines,
        [4, 5, 8, 9, 10, 11, 12, 13, 15, 16, 17],
        "{found:#?}"
    );
    // Whatever comes in, nothing breaks.
    for odd in [
        "",
        "words",
        "- (",
        "- a = \"",
        "- a = [1",
        "- =",
        "- a = -",
        "- a = `",
        "- a = b.",
        "- é = ü(",
        "- a = box(size: ",
        "- a = 1e",
        "- a = \"\\",
        "- a = result(shape: box())",
    ] {
        let _ = from_markdown(odd);
    }
    let deep = format!("- a = {}1{}", "(".repeat(5000), ")".repeat(5000));
    assert!(from_markdown(&deep).is_err());
    let deep = format!("- a = {}1", "-".repeat(50_000));
    assert!(from_markdown(&deep).is_err());
}
