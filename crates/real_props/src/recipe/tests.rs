use real_clean::clean_mesh;

use super::*;

fn recipe(json: &str) -> ModelRecipe {
    serde_json::from_str(json).unwrap()
}

fn part(json: &str) -> ModelRecipe {
    recipe(&format!(
        r##"{{ "parts": [{{ "color": "#808080", {json} }}] }}"##
    ))
}

/// The volume of a single part, which also has to be closed.
fn volume(json: &str) -> f32 {
    let recipe = part(json);
    let mut last = 0.0;
    for fine in [true, false] {
        let raw = recipe.parts[0].form(fine).unwrap();
        for point in &raw.points {
            assert!(point.at.is_finite(), "{json}");
            assert!((point.normal.length() - 1.0).abs() < 0.01, "{json}");
        }
        let mut mesh = Mesh::default();
        raw.put_into(&mut mesh, Vec3::ONE, Vec2::ZERO);
        let options = CleanUp {
            inner: false,
            ..CleanUp::light()
        };
        let (mesh, report) = clean_mesh(mesh, &options);
        assert_eq!(report.open_edges, 0, "fine {fine}: {json}");
        let corner = |index: u32| Vec3::from(mesh.vertices[index as usize].position);
        let all = mesh.indices.as_chunks::<3>().0.iter().map(|three| {
            let [a, b, c] = [three[0], three[1], three[2]].map(corner);
            a.dot(b.cross(c)) / 6.0
        });
        last = all.sum();
        assert!(last > 0.0, "{json} is inside out: {last}");
    }
    last
}

fn is_about(value: f32, wanted: f32, off: f32) {
    assert!((value / wanted - 1.0).abs() < off, "{value}, not {wanted}");
}

#[test]
fn every_shape_is_closed_and_as_large_as_it_should_be() {
    is_about(volume(r#""shape": "box", "size": [2, 1, 0.5]"#), 1.0, 1e-3);
    // Half as wide at the top.
    is_about(
        volume(r#""shape": "box", "size": [1, 1, 1], "top": 0.5"#),
        7.0 / 12.0,
        1e-3,
    );
    is_about(
        volume(r#""shape": "box", "size": [1, 1, 1], "round": 0.3"#),
        1.0,
        1e-3,
    );
    is_about(
        volume(r#""shape": "round", "height": 2, "radius": 0.5"#),
        1.57,
        0.2,
    );
    is_about(
        volume(r#""shape": "round", "height": 3, "radius": 1, "top": 0"#),
        std::f32::consts::PI,
        0.2,
    );
    is_about(volume(r#""shape": "ball", "size": [1, 1, 1]"#), 0.52, 0.35);
    let vase = r#""shape": "turned", "smooth": true, "line": [[0.2, 0], [0.4, 0.3], [0.2, 0.7],
        [0.25, 0.8], [0.2, 0.8], [0.15, 0.7], [0.3, 0.3], [0.1, 0.06], [0, 0.06]]"#;
    assert!(volume(vase) < 0.2);
    // From the top to the bottom is as good.
    is_about(
        volume(r#""shape": "turned", "line": [[1, 1], [1, 0]]"#),
        std::f32::consts::PI,
        0.2,
    );
    let tire =
        r#""shape": "turned", "line": [[0.8, -0.1], [1, -0.1], [1, 0.1], [0.8, 0.1], [0.8, -0.1]]"#;
    is_about(volume(tire), 0.226, 0.2);
    let handle = r#""shape": "tube", "smooth": true, "radius": 0.05, "points": [[0, 0, 0], [0.3, 0.4, 0], [0.6, 0, 0]]"#;
    is_about(volume(handle), 0.0078, 0.4);
    let ring = r#""shape": "tube", "smooth": true, "radius": 0.05, "points": [[0.5, 0, 0], [0, 0.5, 0], [-0.5, 0, 0], [0, -0.5, 0], [0.5, 0, 0]]"#;
    assert!(volume(ring) > 0.01);
    let wall = r#""shape": "outline", "depth": 0.2, "outline": [[0, 0], [4, 0], [4, 3], [2, 4], [0, 3]],
        "holes": [[[1, 1], [2, 1], [2, 2], [1, 2]], [[2.5, 0.5], [2.5, 2], [3.5, 2], [3.5, 0.5]]]"#;
    is_about(volume(wall), (14.0 - 1.0 - 1.5) * 0.2, 1e-3);
    let star = r#""shape": "outline", "depth": 0.1, "round": 0.05, "outline": [[0, 1], [-0.25, 0.3], [-1, 0.3],
        [-0.4, -0.15], [-0.6, -0.9], [0, -0.4], [0.6, -0.9], [0.4, -0.15], [1, 0.3], [0.25, 0.3]]"#;
    assert!(volume(star) > 0.05);
}

#[test]
fn a_cut_takes_out_as_much_as_it_covers() {
    let door = r#""shape": "box", "size": [2, 2, 0.4], "round": 0, "cuts": [
        { "shape": "box", "size": [0.8, 1.2, 1], "at": [0, -0.4, 0] }]"#;
    is_about(volume(door), 1.6 - 0.8 * 1.2 * 0.4, 1e-3);
    // Not all the way through, and flush with a side.
    let step = r#""shape": "box", "size": [1, 1, 1], "round": 0, "cuts": [
        { "shape": "box", "size": [0.5, 0.5, 1], "at": [0.25, 0.25, 0] }]"#;
    is_about(volume(step), 0.75, 1e-3);
    let bowl = r#""shape": "ball", "size": [1, 1, 1], "sides": 8, "cuts": [
        { "shape": "box", "size": [2, 1, 2], "at": [0, 0.5, 0] },
        { "shape": "ball", "size": [0.8, 0.8, 0.8], "sides": 8 }]"#;
    let whole = volume(r#""shape": "ball", "size": [1, 1, 1], "sides": 8"#);
    is_about(volume(bowl), whole * 0.5 * (1.0 - 0.8f32.powi(3)), 0.02);
    let pipe = r#""shape": "round", "height": 1, "radius": 0.5, "sides": 24, "cuts": [
        { "shape": "round", "height": 3, "radius": 0.2, "sides": 12, "turn": [90, 0, 0] }]"#;
    assert!(volume(pipe) < 0.75);
    // What it does not reach stays whole.
    let apart = r#""shape": "box", "size": [1, 1, 1], "round": 0, "cuts": [
        { "shape": "box", "size": [1, 1, 1], "at": [3, 0, 0] }]"#;
    is_about(volume(apart), 1.0, 1e-3);
}

const CHEST: &str = r##"{
    "colors": { "wood": "#8a5a2b", "iron": "#333a44" },
    "groups": [
        { "name": "Lid", "at": [0, 0.5, -0.3], "turn": [-40, 0, 0] },
        { "name": "Knob", "at": [0, 0.6, 0.3], "inside": "Lid" }
    ],
    "parts": [
        { "name": "Board", "shape": "box", "size": [1, 0.12, 0.05], "at": [0, 0.06, 0.3], "color": "wood",
          "skin": "wood", "uneven": 0.4, "copies": [{ "count": 4, "step": [0, 0.122, 0] }], "mirror": ["z"] },
        { "name": "Side", "shape": "box", "size": [0.05, 0.5, 0.56], "at": [0.48, 0.25, 0], "color": "wood",
          "skin": "wood", "mirror": ["x"] },
        { "name": "Lid", "shape": "box", "size": [1.04, 0.08, 0.66], "at": [0, 0.54, 0], "color": "wood",
          "skin": "wood", "group": "Lid" },
        { "name": "Nail", "shape": "ball", "size": [0.03, 0.03, 0.03], "at": [0.4, 0.59, 0.25], "color": "iron",
          "skin": "iron", "group": "Lid", "fine_only": true, "copies": [{ "count": 5, "step": [-0.2, 0, 0] }] },
        { "name": "Knob", "shape": "round", "height": 0.1, "radius": 0.04, "at": [0, 0.6, 0.3], "color": "#fc3",
          "skin": "gold", "group": "Knob" }
    ]
}"##;

#[test]
fn both_versions_have_the_same_objects() {
    let chest = recipe(CHEST);
    let (fine, plain) = (chest.build(false).unwrap(), chest.build(true).unwrap());
    let names = |built: &BuiltModel| -> Vec<String> {
        let nodes = built.model.nodes.iter();
        nodes.map(|node| node.name.clone()).collect()
    };
    assert_eq!(names(&fine), names(&plain));
    assert_eq!(
        names(&fine),
        [
            "Body",
            "Body Wood",
            "Lid",
            "Lid Wood",
            "Lid Iron",
            "Knob",
            "Knob Gold"
        ]
    );
    assert!(plain.triangles * 3 < fine.triangles);
    assert!(
        fine.low.abs_diff_eq(Vec3::new(-0.52, 0.0, -0.33), 0.03),
        "{}",
        fine.low
    );
    // A hand's width above the hinge of the lid that carries it.
    let knob = &fine.model.nodes[5];
    assert_eq!(knob.parent, Some(2));
    assert!(knob
        .transform
        .translation
        .abs_diff_eq(Vec3::new(0.0, 0.1, 0.6), 1e-4));
    for built in [fine, plain] {
        let read = Model::from_bytes(&built.model.to_bytes().unwrap()).unwrap();
        assert_eq!(read.nodes.len(), 7);
    }
    // What is written can be read again, and is short.
    let text = serde_json::to_string(&chest).unwrap();
    assert_eq!(recipe(&text), chest);
    assert!(!text.contains("null") && !text.contains("holes"), "{text}");
}

#[test]
fn copies_stand_around_an_axis() {
    let mut wheel = part(
        r#""shape": "box", "size": [0.1, 1, 0.1], "at": [0, 1, 0], "copies": [
            { "count": 4, "around": "z" }, { "count": 2, "step": [0, 0, 3] }]"#,
    );
    let places = wheel.parts[0].places().unwrap();
    let middle = |index: usize| places[index].transform_point3(Vec3::ZERO);
    assert_eq!(places.len(), 8);
    assert!(middle(1).abs_diff_eq(Vec3::NEG_X, 1e-5), "{}", middle(1));
    assert!(middle(4).abs_diff_eq(Vec3::new(0.0, 1.0, 3.0), 1e-5));
    // An arc has one at both ends.
    wheel.parts[0].copies[0].angle = Some(180.0);
    let places = wheel.parts[0].places().unwrap();
    assert!(places[3]
        .transform_point3(Vec3::ZERO)
        .abs_diff_eq(Vec3::NEG_Y, 1e-5));
}

#[test]
fn mistakes_name_the_part() {
    let wrong = |json: &str, said: &str| {
        let problem = part(json).build(false).unwrap_err();
        assert!(problem.contains(said), "{problem}");
        assert!(problem.starts_with("part 1 (Leg)"), "{problem}");
    };
    wrong(r#""name": "Leg", "shape": "box""#, "needs `size`");
    wrong(
        r#""name": "Leg", "shape": "box", "size": [1, 0, 1]"#,
        "above 0",
    );
    wrong(
        r#""name": "Leg", "shape": "round", "radius": 1"#,
        "needs `height`",
    );
    wrong(
        r#""name": "Leg", "shape": "box", "size": [1, 1, 1], "group": "Lid""#,
        "no group",
    );
    wrong(
        r#""name": "Leg", "shape": "box", "size": [1, 1, 1], "copies": [{ "count": 3 }]"#,
        "either `step` or `around`",
    );
    wrong(
        r#""name": "Leg", "shape": "outline", "depth": 1, "outline": [[0, 0], [2, 2], [2, 0], [0, 2]]"#,
        "cross",
    );
    let mut color = part(r#""name": "Leg", "shape": "box", "size": [1, 1, 1]"#);
    color.parts[0].color = "brown".into();
    assert!(color
        .build(false)
        .unwrap_err()
        .contains("`brown` is no color"));
    assert!(ModelRecipe::default().build(false).is_err());
    let mut chest = recipe(CHEST);
    chest.groups[0].inside = "Knob".into();
    assert!(chest
        .build(false)
        .unwrap_err()
        .contains("no group that could carry it"));
}
