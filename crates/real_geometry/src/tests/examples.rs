//! Whole models: a fence along a curve, and a field of rocks.

use super::*;
use crate::{Curve, Property, EXAMPLE};

pub const ROCKS: &str = r##"# Rock field

## Variables
- size: number = 20, shown: "How wide the field is, in meters"
- many: number = 60, shown
- seed: number = 7, shown: "Another number gives another field"

## Steps
- ground = noise(shape: plane(width: size, depth: size, steps: 24), strength: 1.2, size: 7, way: "up", seed: seed)
- large = noise(shape: subdivide(shape: box(), steps: 3, round: true), strength: 0.35, size: 0.6, seed: seed)
- small = shade(shape: noise(shape: ball(radius: 0.3, detail: 1), strength: 0.15, size: 0.3, seed: seed + 1), angle: 0)
- places = scatter(shape: ground, count: many, apart: 0.7, steepest: 40, seed: seed)
- old = noise at(size: 5, layers: 1, seed: seed + 2)
- marked = store on points(points: places, name: "old", value: old)
- uneven = move points(points: marked, turn: [random each(low: -15, high: 15, seed: seed), random each(high: 360, seed: seed + 1), 0], size: 0.3 + old * 1.2)
- copies = place copies(points: uneven, shape_1: large, shape_2: small, seed: seed)
- rocks = paint(shape: copies, color: mix colors(a: "#c8c4b8", b: "#3a3833", part: stored number(name: "old")))
- result(shape: join shapes(shape_1: material(shape: ground, material: "earth"), shape_2: material(shape: rocks, material: "stone")))
"##;

#[test]
fn a_fence_follows_its_curve() {
    let graph = graph(EXAMPLE);
    let mut cache = Cache::default();
    let fence = cache
        .build(&graph, &Settings::new())
        .expect("it can be built");
    closed(&fence, "the fence");
    // 8.25 meters have 8 gaps between posts, and there are two rails.
    assert_eq!(fence.pieces(), 9 + 2);
    let (low, high) = fence.bounds();
    near(high.y, 1.2, 0.1);
    near(low.y, 0.0, 0.1);
    near(high.x, 8.0, 0.2);
    // An object of a scene draws another way.
    let path = vec![Vec3::ZERO, Vec3::new(0.0, 0.0, 3.0)];
    let settings = Settings::from([
        ("path".into(), Property::Curve(Curve::new(path, false))),
        ("height".into(), Property::Number(2.0)),
    ]);
    let other = cache.build(&graph, &settings).expect("it can be built");
    assert_eq!(other.pieces(), 4 + 2);
    near(other.bounds().1.y, 2.0, 0.12);
}

#[test]
fn rocks_lie_on_their_field() {
    let graph = graph(ROCKS);
    let mut cache = Cache::default();
    let field = cache
        .build(&graph, &Settings::new())
        .expect("it can be built");
    let parts = field.parts();
    let names: Vec<&str> = parts.iter().map(|part| &*part.material).collect();
    assert_eq!(names, ["earth", "stone"]);
    // One ground, and everything on it. Only the ground has an end.
    assert_eq!(field.pieces(), 1 + 60);
    assert_eq!(field.open_edges(), 4 * 24);
    let fewer = Settings::from([("many".into(), Property::Number(5.0))]);
    assert_eq!(
        cache.build(&graph, &fewer).expect("the same").pieces(),
        1 + 5
    );

    // One noise makes some rocks larger, and the same ones darker.
    let rocks = &parts[1].mesh;
    let mut sizes = Vec::new();
    let mut start = 0;
    while start < rocks.vertices.len() {
        let color = rocks.vertices[start].color;
        let same = rocks.vertices[start..].iter();
        let same: Vec<Vec3> = same
            .take_while(|vertex| vertex.color == color)
            .map(|vertex| vertex.position.into())
            .collect();
        let low = same.iter().copied().fold(Vec3::MAX, Vec3::min);
        let high = same.iter().copied().fold(Vec3::MIN, Vec3::max);
        sizes.push((color[0], (high - low).length(), same.len()));
        start += same.len();
    }
    assert!(sizes.len() > 40, "{}", sizes.len());
    // Of the same kind: a small one has fewer vertices, and two neighbors of
    // one color look like a larger one here.
    let small = 80 * 3;
    let single = sizes
        .iter()
        .map(|one| one.2)
        .filter(|count| *count > 2 * small);
    let single = single.min().expect("there are large ones");
    let mut large: Vec<_> = sizes.iter().filter(|one| one.2 == single).collect();
    assert!(large.len() > 10, "{sizes:?}");
    large.sort_by_key(|one| one.0);
    let (darkest, brightest) = (large[0], large[large.len() - 1]);
    assert!(
        darkest.0 < brightest.0 && darkest.1 > brightest.1 * 1.2,
        "{large:?}"
    );
}

#[test]
fn the_low_poly_look_has_fewer_sides_in_the_same_places() {
    let (fence, rocks) = (graph(EXAMPLE), graph(ROCKS));
    let mut cache = Cache::default();
    for graph in [&fence, &rocks] {
        let full = cache.build(graph, &Settings::new()).unwrap();
        let simple = cache.build_simple(graph, &Settings::new()).unwrap();
        assert!(simple.triangle_count() <= full.triangle_count());
        assert_eq!(simple.pieces(), full.pieces());
        assert_eq!(simple.parts().len(), full.parts().len());
        let (a, b) = (full.bounds(), simple.bounds());
        assert!(a.0.distance(b.0) < 0.3 && a.1.distance(b.1) < 0.3);
        // The full one is as it was.
        assert_eq!(cache.build(graph, &Settings::new()).unwrap(), full);
    }
    let simple = cache.build_simple(&rocks, &Settings::new()).unwrap();
    let full = cache.build(&rocks, &Settings::new()).unwrap();
    assert!(simple.triangle_count() < full.triangle_count());
    // Nothing about a box is round.
    let plain = self::graph("## Steps\n- result(shape: box())\n");
    assert!(cache.build_simple(&plain, &Settings::new()).is_none());
}

/// The library has the files, people change the descriptions.
#[test]
fn the_models_of_the_library_are_as_described() {
    let folder = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../games/tools/library/geometry"
    );
    let mut count = 0;
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|end| end != "md") {
            continue;
        }
        let read =
            |path: &std::path::Path| std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
        let graph = graph(&read(&path));
        let file = path.with_extension("geometry.ron");
        assert_eq!(read(&file), graph.write(), "run the example geometry_files");
        let shape = Cache::default().build(&graph, &Settings::new()).unwrap();
        assert!(shape.triangle_count() > 100);
        count += 1;
    }
    assert!(count > 0);
}
