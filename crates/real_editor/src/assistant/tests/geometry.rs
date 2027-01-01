//! An assistant builds models of geometry nodes.

use real_geometry::EXAMPLE;

use super::*;

#[test]
fn an_assistant_builds_a_model_of_geometry_nodes() {
    let folder = Folder::new("geometry-markdown");
    let mut hands = Hands::new();
    hands.ok(
        "project_create",
        json!({ "folder": folder.0, "kind": "3D", "game": "Empty" }),
    );
    let rules = hands.ok("geometry_from_markdown", json!({ "wish": "a gate" }));
    assert!(rules.contains("a gate") && rules.contains("place copies("));

    let answer = hands.ok("geometry_from_markdown", json!({ "markdown": EXAMPLE }));
    let file = "models/fence.geometry.ron";
    assert!(answer.starts_with(&format!("Made {file}.")), "{answer}");
    assert!(answer.contains("triangles"), "{answer}");
    assert_eq!(hands.ok("geometry_get", json!({})), file);
    hands.ok(
        "objects_create",
        json!({ "objects": [{ "name": "Fence", "components": {
            "GeometryNodes": format!("(file: {file:?})") } }] }),
    );

    // Reading and writing it again changes nothing.
    let shown = hands.ok("geometry_get", json!({ "file": "fence" }));
    let markdown = shown.split("The model has").next().unwrap();
    let before = std::fs::read_to_string(folder.0.join(file)).unwrap();
    let again = json!({ "file": "fence", "markdown": markdown });
    let answer = hands.ok("geometry_from_markdown", again);
    assert!(answer.starts_with("Changed"), "{answer}");
    assert_eq!(hands.ok("geometry_get", json!({ "file": "fence" })), shown);

    // What does not work never replaces what does.
    let now = std::fs::read_to_string(folder.0.join(file)).unwrap();
    assert_eq!(now.len(), before.len());
    for wrong in ["- result(shape: bax())", "- a = box()", "- result()"] {
        let wrong = json!({ "file": "fence", "markdown": format!("## Steps\n{wrong}\n") });
        let problem = hands.run("geometry_from_markdown", wrong).unwrap_err();
        assert!(problem.starts_with("Nothing was made."), "{problem}");
    }
    assert_eq!(std::fs::read_to_string(folder.0.join(file)).unwrap(), now);

    // A file that cannot be read any more can still be replaced.
    std::fs::write(folder.0.join(file), "broken").unwrap();
    let whole = json!({ "file": "fence", "markdown": markdown });
    hands.ok("geometry_from_markdown", whole);
    assert_eq!(hands.ok("geometry_get", json!({ "file": "fence" })), shown);

    // The same name without saying so makes a second one.
    let answer = hands.ok("geometry_from_markdown", json!({ "markdown": EXAMPLE }));
    assert!(answer.starts_with("Made models/fence 2"), "{answer}");
    let outside = json!({ "file": "../gate", "markdown": EXAMPLE });
    assert!(hands.run("geometry_from_markdown", outside).is_err());
}
