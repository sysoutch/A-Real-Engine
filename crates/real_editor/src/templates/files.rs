//! The script files that new projects are made of. They live in
//! `templates/scripts`, where they can be read and tried like any other script.

use super::options::Language;

/// A script in every language that is written as text.
struct Texts {
    name: &'static str,
    /// The name of the class, and so of the file, in C#.
    class: &'static str,
    lua: &'static str,
    javascript: &'static str,
    typescript: &'static str,
    csharp: &'static str,
}

macro_rules! text {
    ($folder:literal, $name:literal, $end:literal) => {
        include_str!(concat!("../../templates/scripts/", $folder, $name, $end))
    };
}

macro_rules! scripts {
    ($($name:literal $class:literal),* $(,)?) => {
        &[$(Texts {
            name: $name,
            class: $class,
            lua: text!("", $name, ".lua"),
            // Made from the one in TypeScript, see `tools/javascript.mjs`.
            javascript: text!("javascript/", $name, ".js"),
            typescript: text!("typescript/", $name, ".ts"),
            csharp: text!("csharp/", $class, ".cs"),
        }),*]
    };
}

const SCRIPTS: &[Texts] = scripts![
    "aim" "Aim",
    "blocks" "Blocks",
    "blocks_2d" "Blocks2D",
    "bullet" "Bullet",
    "camera_2d" "Camera2D",
    "chase" "Chase",
    "cockpit" "Cockpit",
    "controls" "Controls",
    "counter" "Counter",
    "crosshair" "Crosshair",
    "first_person" "FirstPerson",
    "fly_camera" "FlyCamera",
    "follow" "Follow",
    "garage" "Garage",
    "hangar" "Hangar",
    "kart" "Kart",
    "orbit" "Orbit",
    "pickup" "Pickup",
    "pilot" "Pilot",
    "plane" "Plane",
    "puzzle" "Puzzle",
    "run" "Run",
    "seat" "Seat",
    "shoot" "Shoot",
    "shoot_2d" "Shoot2D",
    "sign" "Sign",
    "slime" "Slime",
    "step" "Step",
    "switch_view" "SwitchView",
    "walk" "Walk",
    "walk_2d" "Walk2D",
];

/// The buttons for fingers. C# does not run on phones, so it has none.
const TOUCH: Texts = Texts {
    name: "touch",
    class: "Touch",
    lua: text!("", "touch", ".lua"),
    javascript: text!("javascript/", "touch", ".js"),
    typescript: text!("typescript/", "touch", ".ts"),
    csharp: "",
};

/// What the camera scripts have in common in C#, where a script is found by its
/// class and not by the name of its file.
const VIEW: &str = "view";
const VIEW_CLASS: &str = "View";
const VIEW_CSHARP: &str = text!("csharp/", "View", ".cs");

/// C# has no `require`. These are the files that others use, and how one sees it.
const CSHARP_SHARED: [(&str, &[&str]); 3] = [
    ("aim", &["Aim."]),
    ("controls", &["Controls."]),
    (VIEW, &[": View", "<View>"]),
];

/// The tiles, for a project whose files use them.
pub fn tiles(files: &[(String, String)]) -> impl Iterator<Item = (&'static str, &'static [u8])> {
    let used = |(_, text): &(String, String)| text.contains(crate::tiles::MEADOW);
    let tiles = files.iter().any(used).then(crate::tiles::meadow_files);
    tiles.into_iter().flatten()
}

macro_rules! node_scripts {
    ($($name:literal),* $(,)?) => {
        &[$((
            $name,
            include_str!(concat!("../../templates/scripts/nodes/", $name, ".nodes.ron")),
        )),*]
    };
}

/// The same as some of the scripts above, with the same settings.
const NODE_SCRIPTS: &[(&str, &str)] = node_scripts![
    "camera_2d",
    "counter",
    "first_person",
    "follow",
    "orbit",
    "pickup",
    "run",
    "touch",
    "walk",
];

/// A script made of nodes. Its name is the file's without the ending.
fn node_script(name: &str) -> &'static str {
    let found = NODE_SCRIPTS.iter().find(|(known, _)| *known == name);
    found
        .unwrap_or_else(|| panic!("there is no `{name}` made of nodes"))
        .1
}

fn texts(name: &str) -> &'static Texts {
    let mut all = SCRIPTS.iter().chain([&TOUCH]);
    let found = all.find(|known| known.name == name);
    found.unwrap_or_else(|| panic!("there is no script `{name}`"))
}

/// The file of a script inside the project. Its name is the one in Lua, without
/// the ending.
pub fn script_file(name: &str, language: Language) -> String {
    let end = match language {
        Language::Lua => real_runtime::SCRIPT_END,
        Language::JavaScript => real_runtime::JAVASCRIPT_END,
        Language::TypeScript => real_runtime::TYPESCRIPT_END,
        Language::CSharp => real_runtime::CSHARP_END,
        Language::Nodes => real_runtime::NODES_END,
    };
    let name = match language {
        Language::CSharp if name == VIEW => VIEW_CLASS,
        Language::CSharp => texts(name).class,
        _ => name,
    };
    format!("scripts/{name}{end}")
}

/// A setting as the scripts of a language call it: `two_d` in Lua and `twoD` in
/// the others.
pub fn setting(name: &str, language: Language) -> String {
    if matches!(language, Language::Lua | Language::Nodes) {
        return name.into();
    }
    let mut words = name.split('_');
    let mut all = words.next().unwrap_or_default().to_string();
    for word in words {
        let (first, rest) = word.split_at(word.len().min(1));
        all += &first.to_uppercase();
        all += rest;
    }
    all
}

/// The text of a script. Its name is the one in Lua, without the ending.
pub fn script(name: &str, language: Language) -> &'static str {
    if language == Language::CSharp && name == VIEW {
        return VIEW_CSHARP;
    }
    let texts = texts(name);
    match language {
        Language::Lua => texts.lua,
        Language::JavaScript => texts.javascript,
        Language::TypeScript => texts.typescript,
        Language::CSharp => texts.csharp,
        Language::Nodes => node_script(name),
    }
}

/// The other scripts that a script needs.
pub fn required(text: &'static str, language: Language) -> Vec<&'static str> {
    let between = |start: &str, end: char| {
        text.split(start)
            .skip(1)
            .filter_map(|rest| rest.split(end).next())
            .collect()
    };
    match language {
        Language::Lua => between("require(\"", '"'),
        Language::JavaScript | Language::TypeScript => between("from \"./", '.'),
        Language::CSharp => {
            let used = |signs: &[&str]| signs.iter().any(|sign| text.contains(sign));
            let shared = CSHARP_SHARED.iter().filter(|(_, signs)| used(signs));
            shared.map(|(name, _)| *name).collect()
        }
        // Everything is in one file there.
        Language::Nodes => Vec::new(),
    }
}

#[cfg(test)]
pub fn all_scripts() -> impl Iterator<Item = &'static str> {
    SCRIPTS.iter().chain([&TOUCH]).map(|script| script.name)
}
