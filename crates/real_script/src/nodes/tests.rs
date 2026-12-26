use super::{Input, *};
use crate::tests::{add, app, notes, write, x};
use crate::*;

fn catalogue(app: &App) -> Catalogue {
    Catalogue::new(app.world.resource::<ScriptApi>())
}

/// Runs it on one object for some frames of a tenth of a second.
fn notes_of(text: &str, frames: u32) -> Vec<String> {
    let mut app = app(&[("a.nodes.ron", text)]);
    let graph = Graph::read(text).unwrap();
    let wrong = mistakes(&graph, &catalogue(&app));
    let wrong: Vec<_> = wrong.iter().filter(|one| one.is_serious).collect();
    assert!(wrong.is_empty(), "{wrong:?}");
    add(&mut app, "a", "a.nodes.ron");
    for _ in 0..frames {
        app.tick(0.1);
    }
    notes(&mut app)
}

#[test]
fn every_function_of_the_engine_is_a_node() {
    let app = app(&[]);
    let api = app.world.resource::<ScriptApi>();
    let catalogue = catalogue(&app);
    for item in api.items() {
        let kind = match item.kind {
            crate::api::Kind::Function => item.name.to_string(),
            crate::api::Kind::Method => format!("object:{}", item.name),
            crate::api::Kind::Get => format!("object.{}", item.name),
            crate::api::Kind::Set => format!("set object.{}", item.name),
        };
        let definition = catalogue.get(&kind);
        let definition = definition.unwrap_or_else(|| panic!("no node for {kind}"));
        assert!(!definition.title.is_empty(), "{kind}");
        let mut names = std::collections::BTreeSet::new();
        for socket in &definition.inputs {
            assert!(
                names.insert(&socket.name),
                "{kind} has two of {}",
                socket.name
            );
        }
    }
    let mut titles = std::collections::BTreeMap::new();
    for definition in catalogue.iter() {
        assert!(
            !definition.help.is_empty(),
            "{} has no help",
            definition.kind
        );
        if let Some(other) = titles.insert(&definition.title, &definition.kind) {
            panic!(
                "{other} and {} are both {}",
                definition.kind, definition.title
            );
        }
    }
}

#[test]
fn files_read_the_way_they_were_written() {
    let text = r##"(
    variables: [
        (name: "points", kind: Number, usual: Some(Number(3.0)), shown: true),
        (name: "found", kind: List),
    ],
    functions: [
        (name: "add up", takes: [("a", Number), ("b", Number)], gives: Some(Number)),
    ],
    nodes: {
        1: (kind: "on start", at: (0.0, 0.0), next: {"then": 2}),
        2: (kind: "set", of: "points", at: (240.0, 0.0), with: {"value": From(3, "result")}),
        3: (kind: "add", at: (40.0, 120.5), with: {"a": Number(1.5), "b": From(1, "x")}),
        4: (kind: "place", at: (-1.0, 9.0), with: {"x": Text("a \"b\"\n#")}),
    },
    frames: [
        (text: "Begin", at: (0.0, 0.0), size: (10.0, 20.0), color: 2),
    ],
)
"##;
    let graph = Graph::read(text).unwrap();
    assert_eq!(graph.write(), text);
    assert_eq!(Graph::read(&Graph::default().write()), Ok(Graph::default()));

    // A copy is connected inside, and loses the wires that lead out.
    let mut copy = graph.clone();
    let new = copy.insert(&graph.part(&[2, 3]), (10.0, 0.0));
    assert_eq!(new, [5, 6]);
    assert_eq!(
        copy.nodes[&5].inputs["value"],
        Input::From(6, "result".into())
    );
    assert!(!copy.nodes[&6].inputs.contains_key("b"));
    copy.remove(&[3, 5, 6]);
    assert!(copy.nodes[&2].inputs.is_empty());
}

#[test]
fn steps_loops_and_functions() {
    // note("1".."3"), leave a loop, a function that calls itself, a sequence.
    let text = r#"(
    functions: [(name: "faculty", takes: [("n", Number)], gives: Some(Number))],
    nodes: {
        1: (kind: "on start", at: (0, 0), next: {"then": 2}),
        2: (kind: "sequence", at: (0, 0), next: {"first": 3, "second": 5, "third": 9}),
        3: (kind: "repeat", at: (0, 0), next: {"each": 4, "done": 20}),
        4: (kind: "note", at: (0, 0), with: {"text": From(3, "number")}),
        5: (kind: "while", at: (0, 0), with: {"condition": Flag(true)}, next: {"each": 6, "done": 8}),
        6: (kind: "once", at: (0, 0), next: {"then": 7}),
        7: (kind: "stop loop", at: (0, 0)),
        8: (kind: "note", at: (0, 0), with: {"text": Text("left")}),
        9: (kind: "call", of: "faculty", at: (0, 0), with: {"n": Number(5)}, next: {"then": 10}),
        10: (kind: "note", at: (0, 0), with: {"text": From(9, "result")}),
        11: (kind: "function", of: "faculty", at: (0, 0), next: {"then": 12}),
        12: (kind: "branch", at: (0, 0), with: {"condition": From(13, "result")}, next: {"yes": 14, "no": 15}),
        13: (kind: "at most", at: (0, 0), with: {"a": From(11, "n"), "b": Number(1)}),
        14: (kind: "give back", of: "faculty", at: (0, 0), with: {"result": Number(1)}),
        15: (kind: "call", of: "faculty", at: (0, 0), with: {"n": From(16, "result")}, next: {"then": 17}),
        16: (kind: "subtract", at: (0, 0), with: {"a": From(11, "n"), "b": Number(1)}),
        17: (kind: "give back", of: "faculty", at: (0, 0), with: {"result": From(18, "result")}),
        18: (kind: "multiply", at: (0, 0), with: {"a": From(11, "n"), "b": From(15, "result")}),
        20: (kind: "note", at: (0, 0), with: {"text": Text("done")}),
    },
)"#;
    assert_eq!(notes_of(text, 1), ["1", "2", "3", "done", "left", "120"]);
}

#[test]
fn waiting_holds_up_nothing_else() {
    let text = r#"(nodes: {
        1: (kind: "on start", at: (0, 0), next: {"then": 2}),
        2: (kind: "together", at: (0, 0), next: {"first": 3, "second": 5}),
        3: (kind: "wait", at: (0, 0), with: {"seconds": Number(0.25)}, next: {"then": 4}),
        4: (kind: "note", at: (0, 0), with: {"text": Text("waited")}),
        5: (kind: "glide", at: (0, 0), with: {"seconds": Number(0.2), "ease": Text("linear")}, next: {"each": 6, "done": 7}),
        6: (kind: "note", at: (0, 0), with: {"text": From(5, "part")}),
        7: (kind: "note", at: (0, 0), with: {"text": Text("there")}),
        8: (kind: "every", at: (0, 0), with: {"seconds": Number(0.35)}, next: {"then": 9}),
        9: (kind: "note", at: (0, 0), with: {"text": Text("again")}),
    })"#;
    assert_eq!(notes_of(text, 5), ["0.5", "1", "there", "waited", "again"]);
}

#[test]
fn mistakes_name_the_node_and_endless_loops_stop() {
    let endless = r#"(nodes: {
        1: (kind: "on start", at: (0, 0), next: {"then": 2}),
        2: (kind: "while", at: (0, 0), with: {"condition": Flag(true)}, next: {"each": 3}),
        3: (kind: "set object.position", at: (0, 0)),
    })"#;
    let mut app = app(&[("a.nodes.ron", endless)]);
    let entity = add(&mut app, "a", "a.nodes.ron");
    app.tick(0.1);
    let failure = failure_of(&app.world, entity, "a.nodes.ron").unwrap();
    assert!(failure.text.contains("too long"), "{failure:?}");

    // It runs again once the file is better, and says what is wrong if not.
    let text = r#"(nodes: {
        1: (kind: "on frame", at: (0, 0), next: {"then": 2}),
        2: (kind: "scene.load", at: (0, 0)),
        3: (kind: "add", at: (0, 0), with: {"a": From(4, "result")}),
        4: (kind: "add", at: (0, 0), with: {"a": From(3, "result")}),
        5: (kind: "note", at: (0, 0), with: {"text": From(3, "result")}),
        6: (kind: "nonsense", at: (0, 0)),
    })"#;
    write(&mut app, "a.nodes.ron", text);
    app.tick(0.1);
    let failure = failure_of(&app.world, entity, "a.nodes.ron").unwrap();
    assert_eq!((failure.node, &*failure.text), (2, "Name is missing"));
    let found = mistakes(&Graph::read(text).unwrap(), &catalogue(&app));
    let serious = found.iter().filter(|one| one.is_serious);
    let nodes: Vec<_> = serious.map(|one| one.node).collect();
    assert_eq!(nodes, [2, 6, 3]);
    let hints = found.iter().filter(|one| !one.is_serious);
    assert_eq!(hints.map(|one| one.node).collect::<Vec<_>>(), [5]);
}

#[test]
fn nodes_talk_to_other_languages() {
    let mut app = app(&[
        (
            "a.nodes.ron",
            r#"(
            variables: [(name: "door", kind: Text, usual: Some(Text("b")), shown: true)],
            nodes: {
                1: (kind: "on start", at: (0, 0), next: {"then": 2}),
                2: (kind: "send", at: (0, 0), with: {"object": From(3, "result"), "message": Text("open door"), "first": Number(2)}),
                3: (kind: "find", at: (0, 0), with: {"name": From(4, "value")}),
                4: (kind: "get", of: "door", at: (0, 0)),
                5: (kind: "on message", at: (0, 0), with: {"message": Text("thank you")}, next: {"then": 6}),
                6: (kind: "note", at: (0, 0), with: {"text": From(5, "first")}),
            })"#,
        ),
        (
            "b.lua",
            "local B = {} function B:open_door(by) note('lua ' .. by) find('a'):send('thank_you', 'lua') end return B",
        ),
        (
            "c.js",
            "export default class C extends Script { openDoor(by) { note(`js ${by}`); find('a').send('thankYou', 'js'); } }",
        ),
        (
            "d.nodes.ron",
            r#"(functions: [(name: "open door", takes: [("by", Number)])], nodes: {
                1: (kind: "function", of: "open door", at: (0, 0), next: {"then": 2}),
                2: (kind: "note", at: (0, 0), with: {"text": From(3, "result")}),
                3: (kind: "join", at: (0, 0), with: {"a": Text("nodes "), "b": From(1, "by")}),
            })"#,
        ),
    ]);
    add(&mut app, "a", "a.nodes.ron");
    let b = add(&mut app, "b", "b.lua");
    let mut scripts = app.world.get_mut::<Scripts>(b).unwrap();
    scripts.0.push(Script::new("c.js"));
    scripts.0.push(Script::new("d.nodes.ron"));
    for _ in 0..4 {
        app.tick(0.1);
    }
    let mut found = notes(&mut app);
    found.sort();
    assert_eq!(found, ["js", "js 2", "lua", "lua 2.0", "nodes 2"]);
    let shown = crate::properties(&mut app.world, "a.nodes.ron").unwrap();
    assert_eq!(shown, [("door".into(), Property::Text("b".into()))]);
}

#[test]
fn changes_while_it_runs_keep_what_it_holds() {
    let text = |by: u32| {
        format!(
            r#"(variables: [(name: "way", kind: Number)], nodes: {{
            1: (kind: "on frame", at: (0, 0), next: {{"then": 2}}),
            2: (kind: "change", of: "way", at: (0, 0), with: {{"by": Number({by})}}, next: {{"then": 3}}),
            3: (kind: "set object.position", at: (0, 0), with: {{"value": From(4, "result")}}),
            4: (kind: "place", at: (0, 0), with: {{"x": From(2, "value")}}),
            5: (kind: "on start", at: (0, 0), next: {{"then": 6}}),
            6: (kind: "wait", at: (0, 0), with: {{"seconds": Number(0.25)}}, next: {{"then": 7}}),
            7: (kind: "note", at: (0, 0), with: {{"text": Text("by {by}")}}),
        }})"#
        )
    };
    let mut app = app(&[("a.nodes.ron", &text(1))]);
    let entity = add(&mut app, "a", "a.nodes.ron");
    app.world
        .resource_mut::<NodeWatch>()
        .follow(Some(entity), "a.nodes.ron");
    app.tick(0.1);
    app.tick(0.1);
    write(&mut app, "a.nodes.ron", &text(10));
    app.tick(0.1);
    // A file that cannot be read changes nothing.
    write(&mut app, "a.nodes.ron", "(nodes: {");
    app.tick(0.1);
    assert_eq!(x(&app, entity), 22.0);
    assert_eq!(notes(&mut app), ["by 10"]);
    let watch = app.world.resource::<NodeWatch>();
    assert_eq!(watch.values[&(2, 0)], Data::Number(22.0));
    assert!(watch.taken.contains_key(&(1, 0)));
    let held = variables_of(&app.world, entity, "a.nodes.ron").unwrap();
    assert_eq!(held, [("way".into(), Data::Number(22.0))]);
}

/// Uses most nodes, with values that several of them need.
const MUCH: &str = r##"(
    variables: [
        (name: "points", kind: Number, usual: Some(Number(2.0)), shown: true),
        (name: "end", kind: Text, usual: Some(Text("so"))),
        (name: "things", kind: List),
    ],
    functions: [
        (name: "add up", takes: [("a", Number), ("b", Number)], gives: Some(Number)),
        (name: "slowly", takes: [("word", Text)]),
    ],
    nodes: {
        1: (kind: "on start", at: (0, 0), next: {"then": 2}),
        2: (kind: "sequence", at: (0, 0), next: {"first": 3, "second": 10, "third": 30}),
        3: (kind: "call", of: "add up", at: (0, 0), with: {"a": From(4, "value"), "b": Number(-3)}, next: {"then": 5}),
        4: (kind: "get", of: "points", at: (0, 0)),
        5: (kind: "note", at: (0, 0), with: {"text": From(3, "result")}, next: {"then": 6}),
        6: (kind: "change", of: "points", at: (0, 0), with: {"by": Number(0.5)}, next: {"then": 7}),
        7: (kind: "note", at: (0, 0), with: {"text": From(8, "result")}),
        8: (kind: "join", at: (0, 0), with: {"a": Text("p\"1\" "), "b": From(4, "value"), "c": From(9, "value")}),
        9: (kind: "get", of: "end", at: (0, 0)),

        10: (kind: "repeat", at: (0, 0), with: {"times": Number(9)}, next: {"each": 11, "done": 16}),
        11: (kind: "set", of: "things", at: (0, 0), with: {"value": From(12, "result")}, next: {"then": 13}),
        12: (kind: "with item", at: (0, 0), with: {"list": From(14, "value"), "item": From(15, "result")}),
        13: (kind: "branch", at: (0, 0), with: {"condition": From(21, "result")}, next: {"yes": 22}),
        14: (kind: "get", of: "things", at: (0, 0)),
        15: (kind: "remainder", at: (0, 0), with: {"a": From(10, "number"), "b": Number(3)}),
        16: (kind: "for each", at: (0, 0), with: {"list": From(14, "value")}, next: {"each": 17, "done": 19}),
        17: (kind: "note", at: (0, 0), with: {"text": From(18, "result")}),
        18: (kind: "join", at: (0, 0), with: {"a": From(16, "item"), "b": Text(" at "), "c": From(16, "number")}),
        19: (kind: "note", at: (0, 0), with: {"text": From(20, "result")}),
        20: (kind: "count", at: (0, 0), with: {"list": From(14, "value")}),
        21: (kind: "equal", at: (0, 0), with: {"a": From(10, "number"), "b": Number(4)}),
        22: (kind: "stop loop", at: (0, 0)),

        30: (kind: "together", at: (0, 0), next: {"first": 31, "second": 33}),
        31: (kind: "call", of: "slowly", at: (0, 0), with: {"word": Text("slow")}, next: {"then": 32}),
        32: (kind: "note", at: (0, 0), with: {"text": Text("over")}),
        33: (kind: "alternate", at: (0, 0), next: {"one": 34, "other": 35}),
        34: (kind: "note", at: (0, 0), with: {"text": From(3, "result")}, next: {"then": 36}),
        35: (kind: "note", at: (0, 0), with: {"text": Text("other")}, next: {"then": 36}),
        36: (kind: "once", at: (0, 0), next: {"then": 37}),
        37: (kind: "wait", at: (0, 0), with: {"seconds": Number(0.35)}, next: {"then": 33}),

        40: (kind: "function", of: "add up", at: (0, 0), next: {"then": 41}),
        41: (kind: "branch", at: (0, 0), with: {"condition": From(42, "result")}, next: {"yes": 43, "no": 44}),
        42: (kind: "greater", at: (0, 0), with: {"a": From(45, "result"), "b": Number(100)}),
        43: (kind: "give back", of: "add up", at: (0, 0), with: {"result": Number(100)}),
        44: (kind: "give back", of: "add up", at: (0, 0), with: {"result": From(45, "result")}),
        45: (kind: "add", at: (0, 0), with: {"a": From(40, "a"), "b": From(40, "b")}),

        50: (kind: "function", of: "slowly", at: (0, 0), next: {"then": 51}),
        51: (kind: "wait", at: (0, 0), with: {"seconds": Number(0.15)}, next: {"then": 52}),
        52: (kind: "note", at: (0, 0), with: {"text": From(50, "word")}, next: {"then": 53}),
        53: (kind: "glide", at: (0, 0), with: {"seconds": Number(0.2), "ease": Text("in")}, next: {"each": 54}),
        54: (kind: "set object.position", at: (0, 0), with: {"value": From(55, "result")}),
        55: (kind: "mix places", at: (0, 0), with: {"a": Place(1, 2, 3), "b": Place(-1, 0, 5), "part": From(53, "part")}),

        60: (kind: "on step", at: (0, 0), next: {"then": 61}),
        61: (kind: "once", at: (0, 0), next: {"then": 62}),
        62: (kind: "set component value", at: (0, 0), with: {"component": Text("PointLight"), "setting": Text("intensity"), "value": Number(7)}, next: {"then": 63}),
        63: (kind: "note", at: (0, 0), with: {"text": From(64, "result")}, next: {"then": 65}),
        64: (kind: "component value", at: (0, 0), with: {"component": Text("PointLight"), "setting": Text("intensity")}),
        65: (kind: "note", at: (0, 0), with: {"text": From(66, "y")}, next: {"then": 67}),
        66: (kind: "split place", at: (0, 0), with: {"place": From(68, "result")}),
        67: (kind: "note", at: (0, 0), with: {"text": From(69, "result")}),
        68: (kind: "towards", at: (0, 0), with: {"from": Place(0, 1, 0), "to": Place(0, 9, 0), "step": Number(2)}),
        69: (kind: "pick", at: (0, 0), with: {"condition": From(70, "result"), "yes": Text("near"), "no": Text("far")}),
        70: (kind: "less", at: (0, 0), with: {"a": From(71, "result"), "b": Number(5)}),
        71: (kind: "distance", at: (0, 0), with: {"a": From(68, "result"), "b": From(72, "result")}),
        72: (kind: "this", at: (0, 0)),
    },
    frames: [(text: "Everything", at: (-10, -10), size: (90, 90))],
)"##;

#[test]
fn the_same_as_text_does_the_same() {
    let app_ = app(&[]);
    let (graph, catalogue) = (Graph::read(MUCH).unwrap(), catalogue(&app_));
    let mut all = Vec::new();
    let mut files = vec![("much.nodes.ron", MUCH.to_string())];
    for (language, file) in TextLanguage::ALL.into_iter().zip(["much.lua", "much.js"]) {
        let text = to_text(&graph, &catalogue, "scripts/much.nodes.ron", language);
        if std::env::var_os("SHOW").is_some() {
            println!("{text}");
        }
        files.push((file, text));
    }
    for (file, text) in &files {
        let mut app = app(&[(file, text)]);
        let entity = add(&mut app, "a", file);
        for _ in 0..12 {
            app.tick(0.1);
        }
        let place = app.world.get::<Transform>(entity).unwrap().translation;
        assert!(
            place.distance(Vec3::new(-1.0, 0.0, 5.0)) < 1e-4,
            "{file}: {place}"
        );
        // At the same moment, the order may differ.
        let mut found = notes(&mut app);
        found.sort();
        all.push(found);
    }
    assert!(all[0].contains(&"p\"1\" 2.5so".into()), "{:?}", all[0]);
    assert_eq!(all[0].len(), 14, "{:?}", all[0]);
    assert_eq!(all[0], all[1]);
    assert_eq!(all[0], all[2]);
}

#[test]
fn other_languages_use_variables_of_nodes() {
    let mut app = app(&[
        (
            "door.nodes.ron",
            r#"(variables: [(name: "is open", kind: Number, usual: Some(Number(1)))])"#,
        ),
        (
            "a.lua",
            "local A = {} function A:start() local e = self.entity e:set_variable('is open', e:variable('is open') + 1)
             note(tostring(e:variable('is open'))) note(tostring(e:variable('no'))) end return A",
        ),
    ]);
    let object = add(&mut app, "a", "a.lua");
    let mut scripts = app.world.get_mut::<Scripts>(object).unwrap();
    scripts.0.push(Script::new("door.nodes.ron"));
    app.tick(0.1);
    assert_eq!(notes(&mut app), ["2.0", "nil"]);
}

#[test]
fn a_variable_can_be_that_of_one_script() {
    let lamp = |on: bool| {
        format!(r#"(variables: [(name: "on", kind: Flag, usual: Some(Bool({on})))])"#)
    };
    let (red, green) = (lamp(true), lamp(false));
    let mut app = app(&[
        ("red.nodes.ron", &red),
        ("green.nodes.ron", &green),
        (
            "a.lua",
            "local A = {} function A:start() local e = self.entity e:set_variable('green.on', e:variable('red.on'))
             e:set_variable('red.on', false)
             note(tostring(e:variable('red.on'))) note(tostring(e:variable('green.on'))) end return A",
        ),
    ]);
    let object = add(&mut app, "a", "a.lua");
    let mut scripts = app.world.get_mut::<Scripts>(object).unwrap();
    scripts.0.push(Script::new("red.nodes.ron"));
    scripts.0.push(Script::new("green.nodes.ron"));
    app.tick(0.1);
    assert_eq!(notes(&mut app), ["false", "true"]);
}

#[test]
fn only_what_matters_is_worked_out() {
    // Nothing has no name, and a missing object is not visible.
    let text = r#"(nodes: {
        1: (kind: "on start", at: (0, 0), next: {"then": 2}),
        2: (kind: "note", at: (0, 0), with: {"text": From(3, "result")}, next: {"then": 7}),
        3: (kind: "pick", at: (0, 0), with: {"condition": From(4, "result"), "yes": From(5, "result"), "no": Text("nobody")}),
        4: (kind: "exists", at: (0, 0), with: {"value": From(6, "result")}),
        5: (kind: "object.name", at: (0, 0), with: {"object": From(6, "result")}),
        6: (kind: "find", at: (0, 0), with: {"name": Text("Ghost")}),
        7: (kind: "note", at: (0, 0), with: {"text": From(8, "result")}),
        8: (kind: "and", at: (0, 0), with: {"a": From(4, "result"), "b": From(9, "result")}),
        9: (kind: "equal", at: (0, 0), with: {"a": From(5, "result"), "b": Text("Ghost")}),
    })"#;
    assert_eq!(notes_of(text, 2), ["nobody", "no"]);
}

/// For the tests of parts of this module.
pub(super) fn catalogue_of_core() -> Catalogue {
    catalogue(&app(&[]))
}

#[test]
fn a_script_goes_to_markdown_and_back() {
    let (graph, catalogue) = (Graph::read(MUCH).unwrap(), catalogue_of_core());
    let text = super::to_markdown(&graph, &catalogue, "much", &[]);
    if std::env::var_os("SHOW").is_some() {
        println!("{text}");
    }
    let again = match super::from_markdown(&text, &catalogue) {
        Ok(made) => made.graph,
        Err(problems) => panic!("{problems:?}\n{text}"),
    };
    let twice = super::to_markdown(&again, &catalogue, "much", &[]);
    assert_eq!(twice, text);
    let play = |graph: &Graph| {
        let mut app = app(&[("much.nodes.ron", &graph.write())]);
        add(&mut app, "a", "much.nodes.ron");
        for _ in 0..12 {
            app.tick(0.1);
        }
        let mut found = notes(&mut app);
        found.sort();
        found
    };
    assert_eq!(play(&again), play(&graph), "{text}");
}
