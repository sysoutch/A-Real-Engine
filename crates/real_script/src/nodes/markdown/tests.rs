use super::*;
use crate::nodes::tests::catalogue_of_core;
use crate::nodes::{to_text, Graph, TextLanguage};

fn made(text: &str) -> Graph {
    match from_markdown(text, &catalogue_of_core()) {
        Ok(made) => made.graph,
        Err(problems) => panic!("{problems:?}\n{text}"),
    }
}

fn lua(text: &str) -> String {
    let text = to_text(&made(text), &catalogue_of_core(), "a", TextLanguage::Lua);
    let lines = text.lines().skip(1).map(str::trim);
    let lines: Vec<&str> = lines.filter(|line| !line.is_empty()).collect();
    lines.join("\n")
}

fn problems(text: &str) -> Vec<(usize, String)> {
    let found = from_markdown(text, &catalogue_of_core()).err();
    let found = found.unwrap_or_default().into_iter();
    found.map(|one| (one.line, one.text)).collect()
}

#[test]
fn the_example_can_be_read_and_comes_back() {
    let catalogue = catalogue_of_core();
    // Sounds are not part of the core.
    let example = EXAMPLE.replace("audio.play(sound", "print(value");
    let made = from_markdown(&example, &catalogue).expect("the example is right");
    assert_eq!(made.name.as_deref(), Some("Door"));
    assert_eq!(made.sections.len(), 1);
    assert_eq!(made.sections[0].nodes.len(), made.graph.nodes.len());
    let serious = crate::nodes::mistakes(&made.graph, &catalogue);
    assert!(serious.is_empty(), "{serious:?}");
    let again = to_markdown(&made.graph, &catalogue, "Door", &made.sections);
    assert_eq!(again, example);
}

#[test]
fn the_ways_of_writing_that_assistants_have_mean_the_same() {
    let usual = lua("## Variables\n- n: number = 1\n\n## Steps\n- on touch\n  - if n >= 2\n    - n = 5\n  - else\n    - n += 1\n  - print(value: n)\n");
    for other in [
        // Numbers, bold words, colons, tabs and code.
        "```markdown\n## Variables\n* `n` = 1\n\n1. **on touch**:\n\t1. if (n >= 2):\n\t\t1. `n = 5`\n\t2. else:\n\t\t1. n += 1\n\t3. `print(n)`\n```\n",
        // Flat, by its ways, and by titles.
        "- on touch\n- branch(condition: n >= 2)\n  - yes: n = 5\n  - no:\n    - n += 1\n- Write to the console(value: n)\n\n## Variables\n- n: number = 1\n",
    ] {
        assert_eq!(lua(other), usual, "{other}");
    }
    let chain = lua("## Variables\n- n = 1\n## Steps\n- on start\n  - if n == 1\n    - print(value: 1)\n  - else if n == 2\n    - print(value: 2)\n  - else\n    - print(value: 3)\n");
    assert!(
        chain.contains("elseif") || chain.matches("else").count() == 2,
        "{chain}"
    );
}

#[test]
fn formulas_become_the_right_nodes() {
    let graph = made("## Variables\n- way: place\n- n: number\n\n- on frame\n  - way = way * n + [n, 0, 1] / 2 - this.position\n  - print(value: \"a\" + n * 2 + \"b\" + way.x)\n  - print(value: not (n > 1 and not n < -3) or n != 2)\n");
    let count = |kind: &str| graph.nodes.values().filter(|one| one.kind == kind).count();
    let kinds = [
        ("times place", 2),
        ("add places", 1),
        ("subtract places", 1),
        ("place", 1),
        ("object.position", 1),
        ("join", 3),
        ("split place", 1),
        ("multiply", 1),
        ("not", 2),
        ("not equal", 1),
        ("this", 0),
    ];
    for (kind, wanted) in kinds {
        assert_eq!(count(kind), wanted, "{kind}: {graph:#?}");
    }
}

#[test]
fn mistakes_name_their_line() {
    let text = "# A\n\n## Variables\n- n: numbr\n\n## Steps\n- on start\n  - prnt(value: 1)\n  - print(valu: 1)\n  - print(value: ghost)\n  - on frame\n  - m += 1\n  - go to nowhere\n  - print(value: 2)\n- on start\n  - print(value: (1 + 2)\n";
    let found = problems(text);
    let lines: Vec<usize> = found.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, [4, 8, 9, 10, 11, 12, 13, 14, 16], "{found:#?}");
    assert!(found[2].1.contains("it takes: value"), "{found:?}");
    assert_eq!(problems("Just words.").len(), 1);
    assert_eq!(problems("").len(), 1);
    // Whatever comes in, nothing breaks.
    for odd in [
        "- (",
        "- \"",
        "- [1",
        "- a = ",
        "- if",
        "- `",
        "- x.",
        "- é(ü: \"",
        "- not",
        "- 1e",
        "- a:b",
        "- .",
        "- on start:\n  - then:",
    ] {
        let _ = from_markdown(odd, &catalogue_of_core());
    }
    let deep = format!("- print(value: {}1{})", "(".repeat(5000), ")".repeat(5000));
    assert_eq!(problems(&deep).len(), 1);
}
