//! A small game made by an assistant, with scripts of nodes only.

use super::*;

const HERO: &str = "(shape: Sphere(radius: 0.5))";

fn made(hands: &mut Hands, script: Value) {
    let answer = hands.ok("nodes_change", script);
    assert!(answer.contains("No mistakes."), "{answer}");
}

/// A player, a coin, a door and a platform.
fn scripts(hands: &mut Hands) {
    made(
        hands,
        json!({ "script": "player", "create": true,
            "variables": [{ "name": "speed", "first": 6, "shown": true }, { "name": "points" }],
            "nodes": {
                "step": { "kind": "on step", "next": "go" },
                "go": { "kind": "set object.velocity", "with": { "value": { "from": "way" } } },
                "way": { "kind": "place", "with": {
                    "x": { "from": "right" }, "y": { "from": "fall", "output": "y" } } },
                "right": { "kind": "multiply", "with": {
                    "a": { "from": "keys", "output": "x" }, "b": { "from": "speed" } } },
                "keys": { "kind": "split place", "with": { "place": { "from": "asked" } } },
                "asked": { "kind": "input.direction" },
                "speed": { "kind": "get", "of": "speed" },
                "fall": { "kind": "split place", "with": { "place": { "from": "now" } } },
                "now": { "kind": "object.velocity" },
                "told": { "kind": "on message", "with": { "message": "got_coin" }, "next": "more" },
                "more": { "kind": "change", "of": "points", "with": { "by": 1 }, "next": "show" },
                "show": { "kind": "set object.text", "with": {
                    "object": { "from": "label" }, "value": { "from": "words" } } },
                "label": { "kind": "find", "with": { "name": "Points" } },
                "words": { "kind": "join", "with": { "a": "Points: ", "b": { "from": "points" } } },
                "points": { "kind": "get", "of": "points" }
            },
            "frames": [{ "text": "Runs", "nodes": ["step", "go", "way"], "color": 1 }]
        }),
    );
    made(
        hands,
        json!({ "script": "coin", "create": true, "nodes": {
            "touch": { "kind": "on touch", "next": "who" },
            "who": { "kind": "branch", "with": { "condition": { "from": "same" } }, "next": { "yes": "tell" } },
            "same": { "kind": "equal", "with": { "a": { "from": "name" }, "b": "Player" } },
            "name": { "kind": "object.name", "with": { "object": { "from": "touch" } } },
            "tell": { "kind": "send", "with": { "object": { "from": "touch" }, "message": "got_coin" }, "next": "gone" },
            "gone": { "kind": "object:destroy" }
        }}),
    );
    made(
        hands,
        json!({ "script": "door", "create": true, "nodes": {
            "frame": { "kind": "on frame", "next": "all" },
            "all": { "kind": "branch", "with": { "condition": { "from": "none" } }, "next": { "yes": "open" } },
            "none": { "kind": "equal", "with": { "a": { "from": "left" }, "b": 0 } },
            "left": { "kind": "count", "with": { "list": { "from": "coins" } } },
            "coins": { "kind": "find_all", "with": { "name": "Coin" } },
            "open": { "kind": "move towards", "with": { "place": [3, 6, 0], "step": 0.1 } }
        }}),
    );
    made(
        hands,
        json!({ "script": "platform", "create": true, "nodes": {
            "begin": { "kind": "on start", "next": "there" },
            "there": { "kind": "glide", "with": { "seconds": 0.5 }, "next": { "each": "move", "done": "back" } },
            "move": { "kind": "set object.position", "with": { "value": { "from": "way" } } },
            "way": { "kind": "mix places", "with": { "a": [0, 3, -4], "b": [4, 3, -4],
                "part": { "from": "there" } } },
            "back": { "kind": "glide", "with": { "seconds": 0.5 }, "next": { "each": "home", "done": "there" } },
            "home": { "kind": "set object.position", "with": { "value": { "from": "way back" } } },
            "way back": { "kind": "mix places", "with": { "a": [4, 3, -4], "b": [0, 3, -4],
                "part": { "from": "back" } } }
        }}),
    );
}

#[test]
fn an_assistant_makes_a_game_of_nodes_and_plays_it() {
    let folder = Folder::new("nodes");
    let mut hands = Hands::new();
    hands.ok(
        "project_create",
        json!({ "folder": folder.0, "kind": "3D", "game": "Empty" }),
    );
    let list = hands.ok("nodes_catalog", json!({}));
    assert!(
        list.contains("on touch") && list.contains("audio.play"),
        "{list}"
    );
    let some = hands.ok("nodes_catalog", json!({ "search": "touch" }));
    assert!(some.contains("other: object"), "{some}");

    scripts(&mut hands);
    // Nothing is left of what does not work.
    for (wrong, says) in [
        (json!({ "script": "nope", "nodes": {} }), "create"),
        (
            json!({ "script": "new", "create": true, "nodes": { "a": { "kind": "on tuch" } } }),
            "nodes_catalog",
        ),
        (
            json!({ "script": "coin", "nodes": { "a": { "kind": "branch", "next": { "maybe": 1 } } } }),
            "yes, no",
        ),
        (
            json!({ "script": "coin", "nodes": { "a": { "kind": "print", "with": { "text": 1 } } } }),
            "value",
        ),
    ] {
        let before = hands.ok("nodes_get", json!({ "script": "coin" }));
        let problem = hands.run("nodes_change", wrong).unwrap_err();
        assert!(problem.contains(says), "{problem}");
        assert_eq!(hands.ok("nodes_get", json!({ "script": "coin" })), before);
    }
    assert!(hands.run("nodes_get", json!({ "script": "new" })).is_err());
    let lua = hands.ok("nodes_get", json!({ "script": "coin", "as": "lua" }));
    assert!(
        lua.contains("on_touch") && lua.contains("got_coin"),
        "{lua}"
    );

    let script = |name: &str| json!([format!("scripts/{name}.nodes.ron")]);
    hands.ok(
        "objects_create",
        json!({ "objects": [
            { "kind": "Sphere", "name": "Player", "position": [-3, 1, 4], "scripts": script("player"),
              "components": { "Collider": HERO, "CharacterController": "()" } },
            { "kind": "Sphere", "name": "Coin", "position": [0, 0.6, 4], "scripts": script("coin"),
              "components": { "Collider": "(shape: Sphere(radius: 0.5), sensor: true)" } },
            { "kind": "Cube", "name": "Door", "position": [3, 1, 0], "scripts": script("door") },
            { "kind": "Cube", "name": "Lift", "position": [0, 3, -4], "scripts": script("platform") },
            { "kind": "Text", "name": "Points" }
        ]}),
    );
    hands.ok("game_start", json!({}));
    for _ in 0..40 {
        hands.robot.wait(1);
    }
    let place = |hands: &mut Hands, name: &str| {
        let world = &mut hands
            .robot
            .workspace()
            .play
            .as_mut()
            .unwrap()
            .live
            .app
            .world;
        let mut all = world.query::<(
            &real_engine::prelude::Name,
            &real_engine::prelude::Transform,
        )>();
        let mut all = all.iter(world);
        let found = all.find(|(known, _)| known.as_str() == name);
        found.map(|(_, at)| at.translation)
    };
    let lift = place(&mut hands, "Lift").unwrap();
    assert!(lift.x > 0.2 || lift.z != -4.0, "{lift}");
    let input = |hands: &mut Hands, on| {
        let world = &mut hands
            .robot
            .workspace()
            .play
            .as_mut()
            .unwrap()
            .live
            .app
            .world;
        let mut input = world.resource_mut::<real_engine::prelude::Input>();
        input.set_key(real_engine::prelude::KeyCode::ArrowRight, on);
    };
    input(&mut hands, true);
    hands.robot.wait(60);
    input(&mut hands, false);
    hands.robot.wait(60);
    assert!(place(&mut hands, "Player").unwrap().x > 1.0);
    assert_eq!(place(&mut hands, "Coin"), None);
    assert!(place(&mut hands, "Door").unwrap().y > 4.0);
    assert!(hands.ok("game_status", json!({})).contains("Points: 1"));
    let now = hands.ok("nodes_get", json!({ "script": "player" }));
    assert!(now.contains("points = 1"), "{now}");
    // A change while the game runs counts at once.
    made(
        &mut hands,
        json!({ "script": "door", "nodes": { "extra": { "kind": "on start" } } }),
    );
    hands.robot.wait(5);
    let errors = hands.ok("console_read", json!({ "level": "warnings" }));
    assert!(!errors.contains("nodes.ron"), "{errors}");
    hands.ok("game_stop", json!({}));
}
