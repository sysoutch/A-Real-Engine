//! The script files that new projects are made of. They live in
//! `templates/scripts`, where they can be read and tried like any other script.

macro_rules! scripts {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_str!(concat!("../../templates/scripts/", $name, ".lua")))),*]
    };
}

const SCRIPTS: &[(&str, &str)] = scripts![
    "aim",
    "blocks",
    "blocks_2d",
    "bullet",
    "camera_2d",
    "chase",
    "cockpit",
    "controls",
    "counter",
    "crosshair",
    "first_person",
    "fly_camera",
    "follow",
    "garage",
    "hangar",
    "kart",
    "orbit",
    "pickup",
    "pilot",
    "plane",
    "puzzle",
    "run",
    "seat",
    "shoot",
    "shoot_2d",
    "sign",
    "slime",
    "step",
    "switch_view",
    "touch",
    "walk",
    "walk_2d",
];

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
pub fn node_script(name: &str) -> &'static str {
    let found = NODE_SCRIPTS.iter().find(|(known, _)| *known == name);
    found
        .unwrap_or_else(|| panic!("there is no `{name}` made of nodes"))
        .1
}

macro_rules! models {
    ($($name:literal),* $(,)?) => {
        &[$((
            concat!("models/", $name, ".glb"),
            include_bytes!(concat!("../../templates/models/", $name, ".glb")),
        )),*]
    };
}

/// Each with its low-poly version, which finds its model by its name. They are
/// made by `games/tools/fit.py`.
const MODELS: &[(&str, &[u8])] = models!["crate", "crate_low", "figure", "figure_low",];

/// The models that these files use, with their low-poly versions, and the tiles.
pub fn models<'a>(
    files: &'a [(String, String)],
) -> impl Iterator<Item = (&'static str, &'static [u8])> + 'a {
    let uses = |name: &str| files.iter().any(|(_, text)| text.contains(name));
    let models = MODELS.iter().copied();
    let models = models.filter(move |(name, _)| uses(&name.replace("_low.glb", ".glb")));
    let tiles = uses(crate::tiles::MEADOW).then(crate::tiles::meadow_files);
    models.chain(tiles.into_iter().flatten())
}

/// The text of a script. Its name is the file's without the ending.
pub fn script(name: &str) -> &'static str {
    let found = SCRIPTS.iter().find(|(known, _)| *known == name);
    found
        .unwrap_or_else(|| panic!("there is no script `{name}`"))
        .1
}

/// The scripts that a script asks for with `require`.
pub fn required(text: &'static str) -> impl Iterator<Item = &'static str> {
    text.split("require(\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
}

#[cfg(test)]
pub fn all_scripts() -> impl Iterator<Item = &'static str> {
    SCRIPTS.iter().map(|(name, _)| *name)
}
