use super::parse::prepare;
use super::*;
use crate::tests::{add, app, notes, write, x};
use crate::{properties, Property};

fn plain(text: &str) -> String {
    prepare(text, true, false).unwrap()
}

#[test]
fn types_are_taken_out_and_lines_stay() {
    let text = "import type { A } from './a.ts';\n\
        interface Point {\n\tx: number;\n}\n\
        type Pair<T> = [T, T];\n\
        const twice = <T,>(value: T, by?: number): T[] => [value, value];\n\
        let end = (a as unknown as string)!.length satisfies number;\n\
        declare const later: number;\n\
        function f(this: Point, ...rest: string[]): rest is [] { return 1 < 2 ? rest : []; }\n\
        class B<T> extends C<T> implements D { private readonly a?: T; declare b: 5; abstract c(): void; }";
    let code = plain(text);
    assert_eq!(code.lines().count(), text.lines().count());
    let words: Vec<String> = code
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect();
    assert_eq!(words[..5], [";", ";", "", "", ";"]);
    assert_eq!(words[5], "const twice = (value , by ) => [value, value];");
    assert_eq!(words[6], "let end = (a ) .length ;");
    assert_eq!(words[7], ";");
    assert!(words[8].contains("{ return 1 < 2 ? rest : []; }"), "{code}");
    assert!(!words[8].contains("this"), "{code}");
    assert!(words[9].starts_with("class B extends C { a ;"), "{code}");

    // Without the types, these would mean something else.
    let code = plain("class A { set: number\nsetting?: string\n}\nlet a = b as number\n(c)()");
    assert_eq!(code.matches(';').count(), 3, "{code}");

    // In JavaScript these are comparisons, texts and patterns, not types.
    let text = "let a = b < c > (d); let s = `x${ { y: '}' }.y }: number`; let r = /[/`]: x/g; let q = a / b / c;";
    assert_eq!(prepare(text, false, false).unwrap(), text);
}

#[test]
fn what_cannot_be_used_is_said_with_its_line() {
    let line = |text: &str| prepare(text, true, false).unwrap_err();
    for (text, words) in [
        ("\nenum A { B }", "enum"),
        ("\nnamespace A { let b = 1; }", "namespace"),
        ("\nclass A { constructor(private b: number) {} }", "private"),
        ("\nconst a = import('b');", "import"),
        ("\nlet a = 'open", ""),
        ("\nlet = = 5", ""),
    ] {
        let (at, problem) = line(text);
        assert_eq!(at, 2, "{text}: {problem}");
        assert!(problem.contains(words), "{text}: {problem}");
    }
}

#[test]
fn scripts_move_objects_and_talk_to_each_other() {
    let mut app = app(&[
        (
            "scripts/mover.ts",
            r#"import { right } from "./util.js";
            import Other from "other";
            export default class Mover extends Script {
                speed: number = 2;
                path: string[] = [];
                start(): void {
                    this.path[0] = this.entity.name;
                    this.after(0.5, () => note("after " + this.path[0]));
                    this.task(function* () {
                        yield 0.25;
                        note("waited");
                    });
                }
                update(dt: number): void {
                    const { entity } = this;
                    entity.position = entity.position.plus(right.times(this.speed * dt));
                    const other = find("b");
                    if (!other) return;
                    if (other.script("other") !== other.script(Other)) note("two scripts");
                    other.send("hello", entity);
                }
            }"#,
        ),
        ("scripts/util.js", "export const right = vec(1, 0, 0);"),
        (
            "scripts/other.js",
            r#"export default class Other extends Script {
                hello(from) {
                    if (from !== find("a") || from.script("mover").speed !== 4) note("wrong");
                    note("hello");
                    this.entity.destroy();
                }
            }"#,
        ),
    ]);
    let a = add(&mut app, "a", "scripts/mover.ts");
    app.world.get_mut::<Scripts>(a).unwrap().0[0]
        .values
        .insert("speed".into(), Property::Number(4.0));
    let b = add(&mut app, "b", "scripts/other.js");
    app.tick(0.125);
    assert_eq!(notes(&mut app), ["hello"]);
    assert!(app.world.get_entity(b).is_err());
    for _ in 0..7 {
        app.tick(0.125);
    }
    assert_eq!(notes(&mut app), ["waited", "after a"]);
    assert_eq!(x(&app, a), 4.0);
}

#[test]
fn a_broken_script_stops_alone_until_it_is_fixed() {
    let class = |body: &str| format!("export default class A extends Script {{ {body} }}");
    let good = class("update() { this.entity.position = this.entity.position.plus(vec(1)); }");
    let bad = class("count = 0; update() { this.count += 1; note('bad'); this.nothing.x = 1; }");
    let endless = class("update() { while (true) { try { missing(); } catch {} } }");
    let deep = class("update() { this.update(); }");
    let greedy =
        class("update() { const all = []; while (true) all.push('x'.repeat(1e6) + all.length); }");
    let mut app = app(&[
        ("good.js", &good),
        ("bad.js", &bad),
        ("loop.js", &endless),
        ("deep.js", &deep),
        ("greedy.js", &greedy),
        ("syntax.js", "let = 5"),
        ("nothing.js", "export const a = 5;"),
    ]);
    let before = add(&mut app, "before", "good.js");
    for file in [
        "bad.js",
        "loop.js",
        "deep.js",
        "greedy.js",
        "syntax.js",
        "nothing.js",
        "missing.js",
    ] {
        add(&mut app, file, file);
    }
    let after = add(&mut app, "after", "good.js");
    for _ in 0..3 {
        app.tick(0.01);
    }
    assert_eq!((x(&app, before), x(&app, after)), (3.0, 3.0));
    assert_eq!(notes(&mut app), ["bad"]);

    // The object keeps its state, and what is wrong now does not replace it.
    let fixed = class("update() { note('count ' + this.count); }");
    write(&mut app, "bad.js", &fixed);
    app.tick(0.01);
    write(&mut app, "bad.js", "oops(");
    app.tick(0.01);
    assert_eq!(notes(&mut app), ["count 1", "count 1"]);
}

#[test]
fn changed_scripts_keep_their_state() {
    let base = |secret: u32| {
        format!(
            "export default class Base extends Script {{ #secret = {secret}; \
             get secret() {{ return this.#secret; }} }}"
        )
    };
    let script = |speed: u32, more: &str| {
        format!(
            "import Base from './base.js'; export default class A extends Base {{ \
             speed = {speed}; count = 0; {more} \
             start() {{ this.every(0.005, () => note('tick')); }} \
             update() {{ this.count += 1; note([this.speed, this.count, this.secret, \
             this.more].join(' ')); }} }}"
        )
    };
    let mut app = app(&[("a.js", &script(1, "")), ("base.js", &base(1))]);
    add(&mut app, "a", "a.js");
    app.tick(0.01);
    assert_eq!(notes(&mut app), ["tick", "1 1 1 "]);
    // Timers go on, new fields appear, and unchanged ones get the new value.
    write(&mut app, "a.js", &script(2, "more = 5;"));
    app.tick(0.01);
    assert_eq!(notes(&mut app), ["tick", "2 2 1 5"]);
    write(&mut app, "base.js", &base(7));
    app.tick(0.01);
    assert_eq!(notes(&mut app), ["tick", "2 3 7 5"]);
}

#[test]
fn mistakes_name_the_line_and_the_computer_is_out_of_reach() {
    let mut app = app(&[(
        "a.js",
        r#"export default class A extends Script {
            start() {
                const problem = (run) => { try { run(); } catch (error) { note(error.message); } };
                problem(() => input.key("nothing"));
                problem(() => { this.entity.position = 5; });
                problem(() => { this.entity.spped = 5; });
                problem(() => this.entity.look_at(vec()));
                problem(() => this.entity.turn());
                problem(() => vec(1) - 1);
                problem(() => this.after("1", () => {}));
                note([typeof require, typeof process, typeof Deno, typeof fetch].join());
            }
        }"#,
    )]);
    add(&mut app, "a", "a.js");
    app.tick(0.01);
    assert_eq!(
        notes(&mut app),
        [
            "there is no key named `nothing`",
            "argument 1 should be a vector, not a number",
            "objects have no `spped`. Keep your own values in this",
            "objects have no `look_at`. It is called `lookAt` in JavaScript",
            "argument 1 should be a vector, not null",
            "vectors cannot be used with - * / < >. Use a.minus(b), a.times(2) and so on",
            "after needs seconds, not text",
            "undefined,undefined,undefined,undefined",
        ]
    );
}

#[test]
fn the_editor_sees_the_settings_of_a_script() {
    let text = "export default class A extends Script { speed = 5; name = 'x'; at = vec(1, 2); \
        _private = 1; #hidden = 2; list = []; update() {} }";
    let mut app = app(&[("a.js", text), ("b.js", "export default 5;")]);
    assert_eq!(
        properties(&mut app.world, "a.js").unwrap(),
        [
            ("speed".into(), Property::Number(5.0)),
            ("name".into(), Property::Text("x".into())),
            ("at".into(), Property::Vector(Vec3::new(1.0, 2.0, 0.0))),
        ]
    );
    assert!(properties(&mut app.world, "b.js").is_err());
    let text = "export default class B extends Script { fast = true }";
    write(&mut app, "b.js", text);
    assert_eq!(
        properties(&mut app.world, "b.js").unwrap(),
        [("fast".into(), Property::Bool(true))]
    );
}

#[test]
fn spawned_objects_can_be_used_at_once() {
    let mut app = app(&[
        (
            "maker.js",
            r#"export default class Maker extends Script {
                start() {
                    const made = spawn({ name: "new", Scripts: [{ file: "made.js" }] }, vec(3));
                    made.script("made").size = 7;
                    if (!made.get("Transform").translation.equals(vec(3))) note("wrong place");
                    this.tween(0.5, (part) => note("part " + part), { ease: "linear" });
                }
            }"#,
        ),
        (
            "made.js",
            "export default class M extends Script { size = 1; start() { note('size ' + this.size); } }",
        ),
    ]);
    add(&mut app, "maker", "maker.js");
    for _ in 0..3 {
        app.tick(0.25);
    }
    assert_eq!(notes(&mut app), ["size 7", "part 0.5", "part 1"]);
}

#[test]
fn letters_reach_lua_and_come_back() {
    let mut app = app(&[
        (
            "a.js",
            "export default class A extends Script { start() { find('b').send('onHit', 5); } \
             onBack(points) { note('back ' + points); } }",
        ),
        (
            "b.lua",
            "local B = {} function B:on_hit(points) find('a'):send('on_back', points + 1) end return B",
        ),
    ]);
    add(&mut app, "a", "a.js");
    add(&mut app, "b", "b.lua");
    for _ in 0..3 {
        app.tick(0.01);
    }
    assert_eq!(notes(&mut app), ["back 6"]);
}
