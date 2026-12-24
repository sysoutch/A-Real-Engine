//! Ready-made parts of interfaces. They are plain objects: what comes out can
//! be changed like anything else in a scene.

use std::sync::OnceLock;

use real_engine::prelude::*;
use real_scene::{Prefabs, RawValue, Scene, SceneEntity, VERSION};

/// Something that can be dropped into a scene.
pub struct Part {
    pub group: &'static str,
    pub name: &'static str,
    /// Of the Phosphor icons.
    pub icon: &'static str,
    pub about: &'static str,
    /// The first one is the part itself. The others are inside it.
    pub objects: Vec<SceneEntity>,
}

impl Part {
    /// The name scripts make it with: `spawn("ui switch")`.
    pub fn prefab(&self) -> String {
        format!("ui {}", self.name.to_lowercase())
    }
}

/// The parts in the order they are shown, with those of a group together.
pub fn parts() -> &'static [Part] {
    static PARTS: OnceLock<Vec<Part>> = OnceLock::new();
    PARTS.get_or_init(all)
}

/// Upper and lower case are the same.
pub fn find_part(name: &str) -> Option<&'static Part> {
    let name = name.trim();
    parts().iter().find(|part| {
        part.name.eq_ignore_ascii_case(name) || part.prefab().eq_ignore_ascii_case(name)
    })
}

/// A few parts in a window, to show what a theme looks like.
pub fn theme_sample(title: &str) -> Vec<SceneEntity> {
    let mut tree = one(
        "Sample",
        vec![
            element("size: (460.0, 0.0), padding: (32.0, 24.0)"),
            style("Window"),
            list("Down", 14.0, "Stretch"),
        ],
    );
    let title = vec![
        usual("UiElement"),
        style("Title"),
        text(title, 40.0, "Left"),
    ];
    tree.add(Some(0), "Title", title);
    tree.join(0, switch("Switch", "Music", true, WIDE_ROW), |_| {});
    let slider = slider_parts("size: (0.0, 40.0)");
    tree.add(Some(0), "Slider", slider);
    let all = [("Back", "Secondary", "Left"), ("Play", "Primary", "Right")];
    answers(&mut tree, 0, all);
    tree.0
}

pub(crate) fn plugin(app: &mut App) {
    let mut prefabs = app.world.resource_mut::<Prefabs>();
    for part in parts() {
        let scene = Scene {
            version: VERSION,
            environment: None,
            entities: part.objects.clone(),
        };
        prefabs.0.insert(part.prefab(), scene);
    }
}

type Component = (&'static str, String);

/// Objects inside each other, while they are put together.
#[derive(Default)]
struct Tree(Vec<SceneEntity>);

impl Tree {
    fn add(&mut self, parent: Option<usize>, name: &str, parts: Vec<Component>) -> usize {
        let components = parts.into_iter().map(|(name, text)| {
            let text = RawValue::from_ron(&text).expect("parts are written correctly");
            (name.to_string(), text.to_owned())
        });
        self.0.push(SceneEntity {
            name: Some(name.into()),
            parent,
            prefab: None,
            components: components.collect(),
        });
        self.0.len() - 1
    }

    /// Adds all of another part.
    fn join(&mut self, parent: usize, other: Tree, change: impl FnOnce(&mut SceneEntity)) -> usize {
        let first = self.0.len();
        let mut change = Some(change);
        for mut object in other.0 {
            object.parent = Some(object.parent.map_or(parent, |inner| inner + first));
            if let Some(change) = change.take() {
                change(&mut object);
            }
            self.0.push(object);
        }
        first
    }
}

fn put(object: &mut SceneEntity, (name, text): Component) {
    let text = RawValue::from_ron(&text).expect("parts are written correctly");
    object.components.insert(name.into(), text.to_owned());
}

fn element(fields: &str) -> Component {
    ("UiElement", format!("({fields})"))
}

fn style(look: &str) -> Component {
    ("UiStyle", format!("(look: {look})"))
}

fn text(words: &str, size: f32, align: &str) -> Component {
    (
        "UiText",
        format!("(text: {words:?}, size: {size:?}, align: {align})"),
    )
}

fn icon(name: &str, size: f32, filled: bool) -> Component {
    (
        "UiIcon",
        format!("(name: {name:?}, size: {size:?}, filled: {filled}, gap: 10.0)"),
    )
}

fn usual(name: &'static str) -> Component {
    (name, "()".into())
}

fn list(direction: &str, gap: f32, align: &str) -> Component {
    (
        "UiList",
        format!("(direction: {direction}, gap: {gap:?}, align: {align})"),
    )
}

/// Sizes of buttons: how high they are, and their letters.
const SMALL: (f32, f32) = (50.0, 22.0);
const USUAL: (f32, f32) = (64.0, 26.0);
const BIG: (f32, f32) = (84.0, 34.0);

fn button(look: &str, words: &str, picture: &str, width: f32, size: (f32, f32)) -> Vec<Component> {
    let (height, letters) = size;
    let mut parts = vec![
        element(&format!(
            "size: ({width:?}, {height:?}), padding: (16.0, 0.0)"
        )),
        style(look),
        text(words, letters, "Center"),
        usual("UiButton"),
    ];
    if !picture.is_empty() {
        // Filled ones of these are a box with a hole.
        let line = ["check", "plus", "x"].contains(&picture);
        parts.push(icon(picture, (letters * 1.2).round(), !line));
    }
    parts
}

fn icon_button(look: &str, picture: &str, size: f32, hint: &str) -> Vec<Component> {
    vec![
        element(&format!("size: ({size:?}, {size:?})")),
        style(look),
        icon(picture, (size * 0.5).round(), false),
        usual("UiButton"),
        ("UiHint", format!("(text: {hint:?})")),
    ]
}

fn one(name: &str, components: Vec<Component>) -> Tree {
    let mut tree = Tree::default();
    tree.add(None, name, components);
    tree
}

/// A label on the left with something on the right. `inside` places it.
fn row(name: &str, label: &str, size: &str, more: Vec<Component>) -> Tree {
    let mut components = vec![element(size)];
    components.extend(more);
    let mut tree = one(name, components);
    let place = "anchor: Left, fill: (0.5, 0.0)";
    let words = text(label, 26.0, "Left");
    tree.add(Some(0), "Label", vec![element(place), style("Text"), words]);
    tree
}

const ROW: &str = "size: (400.0, 56.0)";
const WIDE_ROW: &str = "size: (0.0, 56.0), fill: (1.0, 0.0)";

fn switch(name: &str, label: &str, on: bool, size: &str) -> Tree {
    let toggle = vec![
        style("Text"),
        usual("UiButton"),
        ("UiToggle", format!("(on: {on})")),
    ];
    let mut tree = row(name, label, size, toggle);
    let place = "anchor: Right, size: (68.0, 38.0), padding: (5.0, 5.0)";
    let way = tree.add(Some(0), "Switch", vec![element(place), style("Switch")]);
    let knob = "anchor: Left, size: (28.0, 28.0)";
    tree.add(Some(way), "Knob", vec![element(knob), style("Knob")]);
    tree
}

fn checkbox() -> Tree {
    let mut tree = one(
        "Checkbox",
        vec![
            element("size: (0.0, 52.0)"),
            style("Text"),
            usual("UiButton"),
            ("UiToggle", "(on: true)".into()),
            list("Right", 14.0, "Center"),
        ],
    );
    let square = vec![element("size: (38.0, 38.0)"), style("Box")];
    let square = tree.add(Some(0), "Box", square);
    let mark = vec![
        usual("UiElement"),
        style("Mark"),
        icon("check", 26.0, false),
    ];
    tree.add(Some(square), "Mark", mark);
    let words = text("Show the clock", 26.0, "Left");
    tree.add(
        Some(0),
        "Label",
        vec![usual("UiElement"), style("Text"), words],
    );
    tree
}

fn options() -> Tree {
    let lists = vec![usual("UiElement"), list("Down", 2.0, "Start")];
    let mut tree = one("Options", lists);
    for (index, name) in ["Easy", "Normal", "Hard"].into_iter().enumerate() {
        let place = "size: (0.0, 50.0)";
        let toggle = format!("(on: {}, one_of_many: true)", index == 1);
        let row = vec![
            element(place),
            style("Text"),
            usual("UiButton"),
            ("UiToggle", toggle),
            list("Right", 14.0, "Center"),
        ];
        let row = tree.add(Some(0), name, row);
        let round = vec![
            element("size: (34.0, 34.0)"),
            ("UiStyle", "(look: Box, corners: false)".into()),
            ("UiPanel", "(corner: 99.0, border: 2.5)".into()),
        ];
        let round = tree.add(Some(row), "Ring", round);
        let dot = vec![
            element("size: (14.0, 14.0)"),
            ("UiStyle", "(look: Mark, corners: false)".into()),
            ("UiPanel", "(corner: 99.0)".into()),
        ];
        tree.add(Some(round), "Dot", dot);
        let words = text(name, 26.0, "Left");
        tree.add(
            Some(row),
            "Label",
            vec![usual("UiElement"), style("Text"), words],
        );
    }
    tree
}

fn slider_parts(place: &str) -> Vec<Component> {
    vec![
        element(&format!("{place}, padding: (18.0, 19.0)")),
        style("Slider"),
        ("UiBar", "(value: 0.6, slider: true)".into()),
    ]
}

fn slider_row(name: &str, label: &str) -> Tree {
    let mut tree = row(name, label, WIDE_ROW, Vec::new());
    let place = "anchor: Right, fill: (0.5, 0.0), size: (0.0, 50.0)";
    tree.add(Some(0), "Slider", slider_parts(place));
    tree
}

fn choice_parts(place: &str, options: &str, opens: bool) -> Vec<Component> {
    let (look, align) = if opens {
        ("Field", "Left")
    } else {
        ("Secondary", "Center")
    };
    vec![
        element(&format!("{place}, padding: (18.0, 0.0)")),
        style(look),
        text("", 25.0, align),
        usual("UiButton"),
        (
            "UiChoice",
            format!("(options: {options}, chosen: 2, list: {opens})"),
        ),
    ]
}

const QUALITIES: &str = r#"["Lowest", "Low", "Medium", "High", "Ultra"]"#;

fn field(name: &str, hint: &str, picture: &str) -> Tree {
    let mut parts = vec![
        element("size: (360.0, 60.0), padding: (18.0, 0.0)"),
        style("Field"),
        text("", 25.0, "Left"),
        usual("UiButton"),
        ("UiField", format!("(hint: {hint:?}, longest: 24)")),
    ];
    if !picture.is_empty() {
        parts.push(icon(picture, 28.0, false));
    }
    one(name, parts)
}

fn progress() -> Tree {
    one(
        "Progress bar",
        vec![
            element("size: (360.0, 20.0), padding: (3.0, 3.0)"),
            style("Bar"),
            ("UiBar", "(value: 0.65)".into()),
        ],
    )
}

fn health() -> Tree {
    let lists = vec![usual("UiElement"), list("Right", 12.0, "Center")];
    let mut tree = one("Health bar", lists);
    let heart = r#"(name: "heart", filled: true, size: 38.0, color: (0.86, 0.07, 0.09, 1.0))"#;
    let heart = vec![usual("UiElement"), ("UiIcon", heart.into())];
    tree.add(Some(0), "Heart", heart);
    let bar = vec![
        element("size: (300.0, 28.0), padding: (4.0, 4.0)"),
        style("Health"),
        ("UiBar", "(value: 0.8)".into()),
    ];
    tree.add(Some(0), "Bar", bar);
    tree
}

/// Tabs with their pages below. Returns the pages too.
fn tabs(place: &str, names: &[(&str, &str)]) -> (Tree, Vec<usize>) {
    let mut tree = one("Tabs", vec![element(place)]);
    let row = vec![
        element("anchor: Top, size: (0.0, 60.0), fill: (1.0, 0.0)"),
        list("Right", 0.0, "Center"),
    ];
    let row = tree.add(Some(0), "Tab row", row);
    let part = 1.0 / names.len() as f32;
    for (index, (name, picture)) in names.iter().enumerate() {
        let on = index == 0;
        let toggle = format!("(on: {on}, one_of_many: true, shows: \"{name} page\")");
        let tab = vec![
            element(&format!(
                "size: (0.0, 60.0), fill: ({part:?}, 0.0), padding: (8.0, 0.0)"
            )),
            style("Tab"),
            text(name, 25.0, "Center"),
            icon(picture, 28.0, false),
            usual("UiButton"),
            ("UiToggle", toggle),
        ];
        tree.add(Some(row), name, tab);
    }
    let line = vec![
        element("anchor: Top, position: (0.0, 60.0), size: (0.0, 2.0), fill: (1.0, 0.0)"),
        style("Inset"),
    ];
    tree.add(Some(0), "Line", line);
    let mut pages = Vec::new();
    for (name, _) in names {
        let page = vec![
            element("anchor: Bottom, size: (0.0, -82.0), fill: (1.0, 1.0)"),
            list("Down", 12.0, "Stretch"),
        ];
        pages.push(tree.add(Some(0), &format!("{name} page"), page));
    }
    (tree, pages)
}

fn tabs_part() -> Tree {
    let names = [
        ("Items", "backpack"),
        ("Map", "map-trifold"),
        ("Quests", "scroll"),
    ];
    let (mut tree, pages) = tabs("size: (560.0, 300.0)", &names);
    let words = [
        "What belongs to the first tab goes in here.",
        "This page is there while the second tab is on.",
        "Each tab says in its UiToggle which page it shows.",
    ];
    for (page, words) in pages.into_iter().zip(words) {
        let words = vec![
            usual("UiElement"),
            style("Text"),
            text(words, 25.0, "TopLeft"),
        ];
        tree.add(Some(page), "Text", words);
    }
    tree
}

fn panel() -> Tree {
    let mut tree = one(
        "Panel",
        vec![
            element("size: (420.0, 0.0), padding: (28.0, 26.0)"),
            style("Panel"),
            list("Down", 12.0, "Stretch"),
        ],
    );
    let title = vec![
        usual("UiElement"),
        style("Title"),
        text("Panel", 34.0, "Left"),
    ];
    tree.add(Some(0), "Title", title);
    let words = "Whatever is put in here comes one below the other.";
    let words = text(words, 24.0, "Left");
    tree.add(
        Some(0),
        "Text",
        vec![usual("UiElement"), style("Note"), words],
    );
    tree
}

fn window() -> Tree {
    let mut tree = one(
        "Window",
        vec![
            element("size: (560.0, 380.0), padding: (28.0, 24.0)"),
            style("Window"),
            ("UiWindow", "(blocks: false, moves: true)".into()),
            usual("UiFade"),
        ],
    );
    let title = "anchor: TopLeft, size: (-64.0, 52.0), fill: (1.0, 0.0)";
    let title = vec![element(title), style("Title"), text("Window", 34.0, "Left")];
    tree.add(Some(0), "Title", title);
    let close = one("Close", icon_button("Plain", "x", 52.0, "Close"));
    tree.join(0, close, |object| {
        put(
            object,
            element("anchor: TopRight, position: (8.0, 0.0), size: (52.0, 52.0)"),
        );
        put(object, ("UiOpen", "(closes: true)".into()));
    });
    let content = vec![
        element("anchor: Bottom, size: (0.0, -72.0), fill: (1.0, 1.0)"),
        list("Down", 14.0, "Stretch"),
    ];
    let content = tree.add(Some(0), "Content", content);
    let words = "It can be dragged somewhere else, and closed with the button, Escape or B.";
    let words = text(words, 25.0, "TopLeft");
    tree.add(
        Some(content),
        "Text",
        vec![usual("UiElement"), style("Text"), words],
    );
    tree
}

/// Two buttons that share a row.
fn answers(tree: &mut Tree, parent: usize, all: [(&str, &str, &str); 2]) {
    let row = vec![element("size: (0.0, 64.0)")];
    let row = tree.add(Some(parent), "Buttons", row);
    for (name, look, anchor) in all {
        let mut parts = button(look, name, "", 0.0, USUAL);
        parts[0] = element(&format!(
            "anchor: {anchor}, size: (-8.0, 64.0), fill: (0.5, 0.0), padding: (12.0, 0.0)"
        ));
        parts.push(("UiOpen", "(closes: true)".into()));
        tree.add(Some(row), name, parts);
    }
}

fn dialog() -> Tree {
    let mut tree = one(
        "Dialog",
        vec![
            element("size: (560.0, 0.0), padding: (36.0, 32.0), order: 10"),
            style("Window"),
            list("Down", 16.0, "Stretch"),
            usual("UiWindow"),
            usual("UiFade"),
        ],
    );
    let title = text("Leave the game?", 38.0, "Left");
    tree.add(
        Some(0),
        "Title",
        vec![usual("UiElement"), style("Title"), title],
    );
    let words = "Everything since the last save is lost.";
    let words = text(words, 25.0, "Left");
    tree.add(
        Some(0),
        "Text",
        vec![usual("UiElement"), style("Note"), words],
    );
    // A little more room above the buttons.
    tree.add(Some(0), "Space", vec![element("size: (0.0, 4.0)")]);
    let all = [("Stay", "Secondary", "Left"), ("Leave", "Danger", "Right")];
    answers(&mut tree, 0, all);
    tree
}

fn scroll_list() -> Tree {
    let mut tree = one(
        "Scroll list",
        vec![
            element("size: (420.0, 330.0), padding: (18.0, 10.0)"),
            style("Inset"),
            list("Down", 4.0, "Stretch"),
            usual("UiScroll"),
        ],
    );
    let rows = [
        ("Healing potion", "flask"),
        ("Rope", "lasso"),
        ("Torch", "flame"),
        ("Silver key", "key"),
        ("Old map", "map-trifold"),
        ("Shield", "shield"),
        ("Axe", "axe"),
        ("Bread", "bread"),
        ("Letter", "envelope"),
        ("Lucky coin", "coin"),
    ];
    for (index, (name, picture)) in rows.into_iter().enumerate() {
        let row = vec![
            element("size: (0.0, 58.0), padding: (14.0, 0.0)"),
            style("Item"),
            text(name, 25.0, "Left"),
            icon(picture, 30.0, false),
            usual("UiButton"),
            (
                "UiToggle",
                format!("(on: {}, one_of_many: true)", index == 0),
            ),
        ];
        tree.add(Some(0), name, row);
    }
    tree
}

/// A window with a title and buttons one below the other.
fn menu(name: &str, title: &str, buttons: &[(&str, &str, &str, &str)]) -> Tree {
    let mut tree = one(
        name,
        vec![
            element("size: (440.0, 0.0), padding: (40.0, 36.0), order: 10"),
            style("Window"),
            list("Down", 14.0, "Stretch"),
            usual("UiWindow"),
            usual("UiFade"),
        ],
    );
    let title = vec![
        element("size: (0.0, 68.0)"),
        style("Title"),
        text(title, 44.0, "Top"),
    ];
    tree.add(Some(0), "Title", title);
    for (name, look, picture, does) in buttons {
        let mut parts = button(look, name, picture, 0.0, USUAL);
        parts[0] = element("size: (0.0, 64.0), padding: (16.0, 0.0)");
        if !does.is_empty() {
            parts.push(("UiOpen", format!("({does})")));
        }
        tree.add(Some(0), name, parts);
    }
    tree
}

fn settings() -> Tree {
    let mut tree = one(
        "Settings",
        vec![
            element("size: (640.0, 620.0), padding: (36.0, 30.0), order: 11"),
            style("Window"),
            usual("UiWindow"),
            usual("UiFade"),
        ],
    );
    let title = "anchor: TopLeft, size: (-64.0, 52.0), fill: (1.0, 0.0)";
    let title = vec![
        element(title),
        style("Title"),
        text("Settings", 40.0, "Left"),
    ];
    tree.add(Some(0), "Title", title);
    let close = one("Close", icon_button("Plain", "x", 52.0, "Close"));
    tree.join(0, close, |object| {
        put(
            object,
            element("anchor: TopRight, position: (10.0, 0.0), size: (52.0, 52.0)"),
        );
        put(object, ("UiOpen", "(closes: true)".into()));
    });
    let names = [
        ("Sound", "speaker-high"),
        ("Picture", "monitor"),
        ("Controls", "game-controller"),
    ];
    let place = "anchor: Top, position: (0.0, 68.0), size: (0.0, -156.0), fill: (1.0, 1.0)";
    let (all, pages) = tabs(place, &names);
    let first = tree.join(0, all, |_| {});
    let page = |index: usize| first + pages[index];
    tree.join(page(0), slider_row("Music", "Music"), |_| {});
    tree.join(page(0), slider_row("Effects", "Effects"), |_| {});
    tree.join(
        page(0),
        switch("Mute", "Mute everything", false, WIDE_ROW),
        |_| {},
    );
    let mut quality = row("Quality", "Quality", WIDE_ROW, Vec::new());
    let place = "anchor: Right, fill: (0.5, 0.0), size: (0.0, 56.0)";
    quality.add(Some(0), "Choice", choice_parts(place, QUALITIES, true));
    tree.join(page(1), quality, |_| {});
    tree.join(
        page(1),
        switch("Shadows", "Shadows", true, WIDE_ROW),
        |_| {},
    );
    tree.join(
        page(1),
        switch("Shake", "Shake the camera", true, WIDE_ROW),
        |_| {},
    );
    tree.join(page(2), slider_row("Speed", "Turning speed"), |_| {});
    tree.join(
        page(2),
        switch("Invert", "Invert up and down", false, WIDE_ROW),
        |_| {},
    );
    let mut done = button("Primary", "Done", "check", 0.0, USUAL);
    done[0] = element("anchor: Bottom, size: (0.0, 64.0), fill: (1.0, 0.0)");
    done.push(("UiOpen", "(closes: true)".into()));
    tree.add(Some(0), "Done", done);
    tree
}

fn main_menu() -> Tree {
    let mut tree = one("Main menu", vec![element("fill: (1.0, 1.0)")]);
    let column = vec![element("size: (440.0, 0.0)"), list("Down", 16.0, "Stretch")];
    let column = tree.add(Some(0), "Column", column);
    let title = text("My game", 72.0, "Top");
    let title = vec![element("size: (0.0, 130.0)"), style("Title"), title];
    tree.add(Some(column), "Title", title);
    let all = [
        ("Play", "Primary", "play", BIG),
        ("Settings", "Secondary", "gear", USUAL),
        ("Quit", "Secondary", "sign-out", USUAL),
    ];
    for (name, look, picture, size) in all {
        let mut parts = button(look, name, picture, 0.0, size);
        let height = size.0;
        parts[0] = element(&format!("size: (0.0, {height:?}), padding: (16.0, 0.0)"));
        if name == "Settings" {
            parts.push(("UiOpen", r#"(opens: "Settings window")"#.into()));
        }
        tree.add(Some(column), name, parts);
    }
    tree.join(0, settings(), |object| {
        object.name = Some("Settings window".into());
        hide(object);
    });
    tree
}

/// Something that is only opened later.
fn hide(object: &mut SceneEntity) {
    let shown = object.components["UiElement"].get_ron();
    let hidden = shown.replacen('(', "(visible: false, ", 1);
    put(object, ("UiElement", hidden));
}

fn pause_menu() -> Tree {
    let buttons = [
        ("Continue", "Primary", "play", "closes: true"),
        (
            "Settings",
            "Secondary",
            "gear",
            r#"opens: "Settings window""#,
        ),
        ("Main menu", "Secondary", "house", ""),
    ];
    let inner = menu("Menu", "Paused", &buttons);
    let mut tree = one("Pause menu", vec![element("fill: (1.0, 1.0), order: 10")]);
    tree.join(0, inner, |_| {});
    tree.join(0, settings(), |object| {
        object.name = Some("Settings window".into());
        hide(object);
    });
    tree
}

fn all() -> Vec<Part> {
    let part = |group, name, icon, about, tree: Tree| {
        let mut objects = tree.0;
        objects[0].name = Some(String::from(name));
        Part {
            group,
            name,
            icon,
            about,
            objects,
        }
    };
    let simple = |components: Vec<Component>| one("", components);
    let words = |look: &str, words: &str, size: f32| {
        simple(vec![
            usual("UiElement"),
            style(look),
            text(words, size, "Center"),
        ])
    };
    vec![
        part(
            "Buttons",
            "Main button",
            "play",
            "For what most players want next. One on each screen is enough",
            simple(button("Primary", "Play", "play", 260.0, USUAL)),
        ),
        part(
            "Buttons",
            "Button",
            "cursor-click",
            "For everything else",
            simple(button("Secondary", "Button", "", 260.0, USUAL)),
        ),
        part(
            "Buttons",
            "Outlined button",
            "rectangle",
            "Only a line around it",
            simple(button("Outlined", "Outlined", "", 260.0, USUAL)),
        ),
        part(
            "Buttons",
            "Plain button",
            "text-t",
            "Nothing around it until the mouse is there",
            simple(button("Plain", "Plain", "", 200.0, USUAL)),
        ),
        part(
            "Buttons",
            "Danger button",
            "trash",
            "Deletes or ends something",
            simple(button("Danger", "Delete", "trash", 260.0, USUAL)),
        ),
        part(
            "Buttons",
            "Big button",
            "arrows-out",
            "The start of a game",
            simple(button("Primary", "Start", "play", 340.0, BIG)),
        ),
        part(
            "Buttons",
            "Small button",
            "arrows-in",
            "Next to other things",
            simple(button("Secondary", "Small", "plus", 160.0, SMALL)),
        ),
        part(
            "Buttons",
            "Icon button",
            "gear",
            "An icon that explains itself when the mouse rests on it",
            simple(icon_button("Secondary", "gear", 64.0, "Settings")),
        ),
        part(
            "Settings",
            "Switch",
            "toggle-right",
            "Turns something on and off",
            switch("Switch", "Music", true, ROW),
        ),
        part(
            "Settings",
            "Checkbox",
            "check-square",
            "Turns something on and off, in front of its words",
            checkbox(),
        ),
        part(
            "Settings",
            "Options",
            "radio-button",
            "One of a few, which are all shown",
            options(),
        ),
        part(
            "Settings",
            "Slider",
            "sliders-horizontal",
            "A value between little and much",
            simple(slider_parts("size: (360.0, 50.0)")),
        ),
        part(
            "Settings",
            "Choice list",
            "caret-circle-down",
            "One of many, in a list that opens",
            simple(choice_parts("size: (320.0, 60.0)", QUALITIES, true)),
        ),
        part(
            "Settings",
            "Stepper",
            "caret-circle-right",
            "One of several, with an arrow on each side",
            simple(choice_parts("size: (320.0, 60.0)", QUALITIES, false)),
        ),
        part(
            "Settings",
            "Text field",
            "textbox",
            "Players write in it, with a keyboard, a phone or a gamepad",
            field("Text field", "Your name", ""),
        ),
        part(
            "Settings",
            "Search field",
            "magnifying-glass",
            "A text field with an icon",
            field("Search field", "Search", "magnifying-glass"),
        ),
        part(
            "Settings",
            "Tabs",
            "tabs",
            "Several pages in one place",
            tabs_part(),
        ),
        part(
            "Show",
            "Title",
            "text-h-one",
            "The name of a screen",
            words("Title", "Title", 48.0),
        ),
        part(
            "Show",
            "Label",
            "text-aa",
            "Text in the theme's color and font",
            words("Text", "Label", 26.0),
        ),
        part(
            "Show",
            "Progress bar",
            "spinner",
            "How far something is",
            progress(),
        ),
        part(
            "Show",
            "Health bar",
            "heartbeat",
            "Turns red when it is low, and shows for a moment what was lost",
            health(),
        ),
        part(
            "Show",
            "Hint",
            "question",
            "Explains something in a small bubble",
            simple(icon_button(
                "Outlined",
                "question",
                56.0,
                "A hint explains what something is for, when the mouse or a finger rests on it.",
            )),
        ),
        part(
            "Boxes",
            "Panel",
            "square",
            "Holds what belongs together",
            panel(),
        ),
        part(
            "Boxes",
            "Scroll list",
            "scroll",
            "More rows than there is room for",
            scroll_list(),
        ),
        part(
            "Boxes",
            "Window",
            "app-window",
            "Can be moved and closed",
            window(),
        ),
        part(
            "Boxes",
            "Dialog",
            "chat-centered-text",
            "Asks something before the game goes on",
            dialog(),
        ),
        part(
            "Screens",
            "Main menu",
            "house",
            "A title, buttons and settings",
            main_menu(),
        ),
        part(
            "Screens",
            "Pause menu",
            "pause-circle",
            "Continue, settings and back to the main menu",
            pause_menu(),
        ),
        part(
            "Screens",
            "Settings window",
            "gear-six",
            "Tabs with sliders, switches and choices",
            settings(),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use real_scene::Registry;

    #[test]
    fn every_part_can_be_made_and_has_icons_that_exist() {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.add_plugin(crate::plugin);
        let registry = app.world.resource::<Registry>().clone();
        for part in parts() {
            assert!(real_ui::icon(part.icon).is_some(), "{}", part.icon);
            for object in &part.objects {
                for (name, text) in &object.components {
                    // Fields that do not exist would be left out silently.
                    let all = registry.open(name, text);
                    let (value, _) = all.unwrap_or_else(|e| panic!("{}: {name}: {e}", part.name));
                    let whole = registry.close(name, &value).unwrap();
                    let words = text.get_ron().split(['(', ',', ' ']);
                    for field in words.filter(|word| word.ends_with(':')) {
                        let known = whole.get_ron().contains(field);
                        assert!(known, "{}: {name}.{field}", part.name);
                    }
                }
            }
            let description = SceneEntity {
                prefab: Some(part.prefab()),
                ..Default::default()
            };
            let made = real_scene::spawn_one(&mut app.world, &description);
            let made = made.unwrap_or_else(|error| panic!("{}: {error}", part.name));
            app.tick(0.01);
            let state = app.world.resource::<real_ui::UiState>();
            assert!(state.area(made).is_some(), "{} is not shown", part.name);
            app.world.despawn(made);
            for icon in app.world.query::<&real_ui::UiIcon>().iter(&app.world) {
                assert!(real_ui::icon(&icon.name).is_some(), "{}", icon.name);
            }
        }
    }
}
