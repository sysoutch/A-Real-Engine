//! Everything an assistant can do in the editor. To add a tool, write its
//! function and add it to `TOOLS`. The program `real_mcp` asks for the list,
//! so nothing else has to change.
//!
//! Tools answer in plain text that is easy to read for a model. Components,
//! materials and the environment are written as in the project's files, so
//! what a tool shows can be given back to another one.

use std::fmt::Write;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use real_engine::input::{Input, MouseButton};
use real_engine::prelude::*;
use real_runtime::{AssetKind, MaterialFile, BUILTIN_MATERIALS, MATERIAL_END};
use real_scene::{RawValue, Value as Tree};
use real_ui::{UiState, UiText};
use serde_json::{json, Map, Value};

use super::ron_text::{merge, unknown};
use super::{
    animation, building, cleaning, generate, interface, library, melting, nodes, particles,
    prefabs, sight, speed, sprites, terrain, tiles, walking,
};
use super::{Outcome, State, View};
use crate::console;
use crate::document::{Id, Node};
use crate::editor::Editor;
use crate::export::Target;
use crate::objects::{self, TEMPLATES};
use crate::templates::{platform_label, Angle, Camera, Game, Kind, Language, Recipe, PLATFORMS};
use crate::workspace::{file_label, Action, Dialog, Next, Tab, Workspace};

pub(super) type Answer = Result<Outcome, String>;

pub struct Context<'a> {
    pub editor: &'a mut Editor,
    pub state: &'a mut State,
}

pub(super) struct Tool {
    pub(super) name: &'static str,
    pub(super) about: &'static str,
    /// The arguments as the inside of a JSON schema: `"properties"` and
    /// `"required"`.
    input: &'static str,
    run: fn(&mut Context, &Value) -> Answer,
}

const OBJECT: &str = r#"{"description": "An object of the scene: its number from scene_objects, or its name if only one object has it.", "type": ["integer", "string"]}"#;

/// What can be said about an object when it is made or changed.
const SPEC: &str = r#"
    "name": {"type": "string"},
    "parent": {"description": "The object it is inside of: a number or a name. In object_change, \"none\" moves it to the top level.", "type": ["integer", "string"]},
    "position": {"description": "x, y, z in meters, relative to its parent. Y is up.", "type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
    "rotation": {"description": "Degrees around x, y and z.", "type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
    "scale": {"description": "One number for all directions, or x, y, z.", "type": ["number", "array"], "items": {"type": "number"}},
    "components": {"description": "Components by name, each written as in a scene file, for example {\"MeshRenderer\": \"(mesh: \\\"sphere\\\", material: \\\"water\\\")\", \"RigidBody\": \"()\"}. Only the fields that are named change. null removes a component. \"Off\": \"()\" switches the object off, with everything inside, until a script sets its `active`. component_describe shows the fields.", "type": "object"},
    "scripts": {"description": "Script files to add, such as scripts/player.lua.", "type": "array", "items": {"type": "string"}}
"#;

const SCREEN: &str = r#""screen": {"description": "The size of the screen that places are worked out for: [width, height] in pixels. 1280 x 720 if left out. Give the size of a picture of the game to get the places in that picture.", "type": "array", "items": {"type": "integer"}, "minItems": 2, "maxItems": 2}"#;

const UNSAVED: &str = r#""unsaved": {"description": "What to do with unsaved changes of the open scene, and of a prefab that is open for editing. Needed only if there are some.", "enum": ["save", "discard"]}"#;

pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "editor_status",
        about: "Says which project and scene the editor shows, whether a prefab is being edited instead of the scene, whether there are unsaved changes, whether the game is running, what is selected, and whether a newer version of the engine is out. Only the user can install that one. Call it first.",
        input: r#""properties": {}"#,
        run: status,
    },
    Tool {
        name: "editor_close",
        about: "Closes the editor. Only when the user asks for it, or when the editor itself has to be built again.",
        input: r#""properties": {UNSAVED}"#,
        run: editor_close,
    },
    Tool {
        name: "project_open",
        about: "Opens a project in the editor: a folder with a project.ron in it.",
        input: r#""properties": {"folder": {"type": "string"}, UNSAVED}, "required": ["folder"]"#,
        run: project_open,
    },
    Tool {
        name: "project_create",
        about: "Makes a new project from one of the editor's presets and opens it. The folder must be empty or not exist yet. The preset brings a scene, a player, a camera and scripts that can be played at once. It also writes the files an assistant needs: .mcp.json, the real-engine skill and AGENTS.md.",
        input: r#""properties": {
            "folder": {"type": "string", "description": "The full path of the new project's folder."},
            "name": {"type": "string", "description": "The name of the game. The folder's name if left out."},
            "kind": {"enum": ["2D", "3D"]},
            "game": {"enum": ["Empty", "Jump and run", "Shooter", "Kart", "Flying", "Blocks", "Adventure", "Puzzle", "Hybrid"], "description": "Empty has a camera, a light and falling boxes, and no scripts."},
            "camera": {"enum": ["First person", "Third person", "Both"], "description": "3D only. Both if left out: the player changes between them with V."},
            "default_camera": {"enum": ["First person", "Third person"], "description": "Which one a game with both cameras starts with. The usual one of the game if left out."},
            "angle": {"enum": ["Free", "Sidescroller", "Top-down", "Isometric"], "description": "Where a camera that is not in the player's head looks from. The usual one if left out."},
            "scripts": {"enum": ["Lua", "JavaScript", "TypeScript", "C#", "Nodes"], "description": "What the scripts of the preset are made of. Lua if left out. Ask the user which language they know. C# makes a game for browsers about 3.5 MB larger. Nodes are for people who do not write code, so far only for Jump and run."},
            "platforms": {"type": "array", "items": {"enum": ["Desktop", "Web", "Mobile"]}, "description": "Desktop if left out. Mobile adds buttons on the screen."},
            UNSAVED
        }, "required": ["folder", "kind", "game"]"#,
        run: project_create,
    },
    Tool {
        name: "project_settings",
        about: "Shows the project's settings: name, the icon of the exported game (an image of the project, best square with 256 pixels or more), the scene the game starts with, pixel art, whether images on models are compressed on the graphics card (`compress_images`, a quarter of the memory) and which files are left out (`exact_images`, see image_exact), whether it is 2D, how many pictures a second the game draws at most (`most_frames`, and `most_frames_in_background` while another window is in front; 0 is no limit), whether the picture gets cheaper by itself where a computer cannot keep up (`auto_quality`), the fix for mouse jumps in browsers, whether a game in a phone's browser fills the screen from the first touch on (`full_screen_on_phones`), and the platforms. Changes them if `change` is given, and saves them. Pixel art applies when the project is opened again.",
        input: r#""properties": {"change": {"type": "string", "description": "Only the fields to change, for example (name: \"Racer\", platforms: [Desktop, Web])."}}"#,
        run: project_settings,
    },
    Tool {
        name: "image_exact",
        about: "Keeps one image, or all images of a model, exactly as they are on the graphics card instead of compressed, or lets them be compressed again. On models, images are compressed: a quarter of the memory, with a loss that is hard to see. Use it if an image shows blocks or wrong colors, such as a chart or thin writing on a sign. Pixel art, sprites, the interface, images below 128 x 128 pixels and images whose sides cannot be divided by 4 are never compressed. Without a file it only says how much memory the images in the view take and which files are kept exact.",
        input: r#""properties": {"file": {"type": "string", "description": "An image or model of the project, for example images/sign.png."}, "exact": {"type": "boolean", "description": "true if left out."}}"#,
        run: image_exact,
    },
    Tool {
        name: "project_files",
        about: "Lists the project's files that the engine uses: scenes, prefabs, materials, images, models, sounds, scripts, shaders and fonts. Also looks for files that were just written, so call it after adding files to the project folder.",
        input: r#""properties": {"kind": {"enum": ["scene", "prefab", "material", "image", "model", "sound", "script", "shader", "font", "sprite", "ground", "tilemap", "tileset"]}}"#,
        run: project_files,
    },
    Tool {
        name: "project_export",
        about: "Exports the project as a game that runs without the engine. For Windows: a program named after the game, its files in a pack, and the licenses. For the web: a page with everything it loads, to upload to a website. C# scripts bring .NET along, and exporting them needs the .NET SDK. Uses the project as it is saved, so call scene_save first. Answers with the files it wrote and with what to know before giving the game away.",
        input: r#""properties": {"folder": {"description": "The folder to write the game into. It is created if needed.", "type": "string"}, "target": {"type": "string", "enum": ["windows", "web"], "description": "windows if left out."}}, "required": ["folder"]"#,
        run: project_export,
    },
    Tool {
        name: "world_build",
        about: "Builds a world from text with the program Via and puts it into the open scene as one prefab: ground with collisions and a painted picture, water, roads, houses, trees and named places. The text is TOML and lies in worlds/<name>.toml. Give `text` to write it, or leave it out to build the file as it is, which for a new name starts from an example. Building again renews the ground and where things stand, but keeps the materials and the prefabs of the kinds of things in worlds/<name>/, so put a better model into such a prefab once. If Via is not installed, ask the user to install it under File, Worlds: it is a download that only the user can start.",
        input: r#""properties": {
            "name": {"type": "string", "description": "Letters, digits, _ and -."},
            "text": {"type": "string", "description": "The whole world as TOML. See the worlds page of the documentation for its parts."}
        }, "required": ["name"]"#,
        run: world_build,
    },
    Tool {
        name: "project_setup_assistant",
        about: "Writes the files an assistant needs into the open project: .mcp.json, the real-engine skill and AGENTS.md. Renews the skill if the engine brings a newer one. Never changes an AGENTS.md or CLAUDE.md that exists.",
        input: r#""properties": {}"#,
        run: project_setup,
    },
    Tool {
        name: "catalog",
        about: "Lists what the engine brings: the kinds of objects for objects_create, the particle effects, the built-in meshes and materials, and the names of all components.",
        input: r#""properties": {}"#,
        run: catalog,
    },
    Tool {
        name: "component_describe",
        about: "Shows a component with all its fields and their usual values, as it is written in a scene file, and the choices of fields that have a fixed set of them.",
        input: r#""properties": {"name": {"type": "string", "description": "Such as MeshRenderer, Collider, RigidBody, Camera, UiText."}}, "required": ["name"]"#,
        run: component_describe,
    },
    Tool {
        name: "scene_open",
        about: "Opens another scene of the project.",
        input: r#""properties": {"scene": {"type": "string", "description": "Such as scenes/level2.scene.ron, or just level2."}, UNSAVED}, "required": ["scene"]"#,
        run: scene_open,
    },
    Tool {
        name: "scene_new",
        about: "Makes a new scene with a camera and a light, saves it and opens it.",
        input: r#""properties": {"name": {"type": "string"}, UNSAVED}, "required": ["name"]"#,
        run: scene_new,
    },
    Tool {
        name: "scene_save",
        about: "Saves the scene and the materials. Changes are only in the editor until then. While a prefab is open for editing, saves that prefab instead, and it stays open.",
        input: r#""properties": {}"#,
        run: scene_save,
    },
    Tool {
        name: "scene_objects",
        about: "Lists the objects of the open scene as a tree: number, name, components and position. Use the numbers in other tools. While a prefab is open for editing, lists the prefab's own objects.",
        input: r#""properties": {
            "filter": {"type": "string", "description": "Only objects whose name contains this."},
            "under": OBJECT
        }"#,
        run: scene_objects,
    },
    Tool {
        name: "object_get",
        about: "Shows one object in full: every component as it is written in the scene file, its place in the world, and the objects inside it. While the game runs, also where it is in the game.",
        input: r#""properties": {"object": OBJECT}, "required": ["object"]"#,
        run: object_get,
    },
    Tool {
        name: "objects_create",
        about: "Adds objects to the scene, one or many at once. Each is made from a kind (see catalog: Cube, Sphere, Plane, Water, Grass, Fir, Tree, Bush, Sun, Crate, Chest, Person, Point light, Spotlight, 3D camera, Sprite, \"Lamp (2D)\", Text, Button and more), from a prefab or model file, or from a particle effect, and can get other components right away. Without a position it is at the middle of the scene, or of its parent. The user sees it at once, and one call is one step of undo.",
        input: r#""properties": {"objects": {"type": "array", "minItems": 1, "items": {"type": "object", "properties": {
            "kind": {"type": "string", "description": "A kind from catalog. Empty if left out."},
            "prefab": {"type": "string", "description": "A prefab or model of the project, such as models/chest.glb. Trees and bushes need no model: use the kinds Fir, Tree and Bush, and change their component Plant. Cars, airplanes and sailing ships need none either: use the kinds of the group Vehicles, and change their component Car, Airplane or Ship. The same for crates, chests, barrels, rocks, doors, coins, torches and other usual things: use the kinds of the group Things and change their component Prop (size, colors, wear, moss, broken, open, seed). Platforms are the kinds that end in block: change body (Bricks, Stone, Earth, Wood, Ice), top (Bare, Grass, Snow, Sand, Earth, Moss, Slabs, Planks, Ice, Lava, Leaves), top_color, size, thick, hang, uneven (0 to 1), litter (Usual, Grass, Flowers, Pebbles, Leaves, Mushrooms, Icicles, Crystals), tufts (how much of it), and join_left, join_right, join_front, join_back where the next block goes on. The same toppings also lie on Rock, Jetty, Raft, Ruin and IceBlock. For people, a crab and a rolling ball with spikes, use the group Figures and change Figure (height, hair, hat, eyes, freckles, shirt, vest, scarf, trousers, boots, bag None, Backpack or Satchel)."},
            "effect": {"type": "string", "description": "A particle effect from catalog, such as fire."},
            "part": {"type": "string", "description": "A ready-made interface part from catalog, such as Main button, Switch, Text field, Dialog or Settings window. It is made of several objects, takes its looks from the theme (see interface_theme) and works with mouse, fingers, keys and a gamepad. Prefer these to a plain Button or Panel."},
            SPEC
        }}}}, "required": ["objects"]"#,
        run: objects_create,
    },
    Tool {
        name: "object_change",
        about: "Changes one object: its name, its parent, where it is, its components and scripts. Only what is given changes.",
        input: r#""properties": {"object": OBJECT, SPEC}, "required": ["object"]"#,
        run: object_change,
    },
    Tool {
        name: "objects_delete",
        about: "Removes objects, and everything inside them.",
        input: r#""properties": {"objects": {"type": "array", "items": OBJECT, "minItems": 1}}, "required": ["objects"]"#,
        run: objects_delete,
    },
    Tool {
        name: "objects_duplicate",
        about: "Copies objects with everything inside them, and can move the copies.",
        input: r#""properties": {
            "objects": {"type": "array", "items": OBJECT, "minItems": 1},
            "offset": {"description": "How far to move the copies: x, y, z.", "type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3}
        }, "required": ["objects"]"#,
        run: objects_duplicate,
    },
    Tool {
        name: "objects_select",
        about: "Selects objects in the editor and turns the scene view to them, so that the user sees what is being talked about. Says when something stands between the camera and a single object.",
        input: r#""properties": {
            "objects": {"type": "array", "items": OBJECT},
            "look": {"type": "boolean", "description": "Turn the view to them. True if left out."}
        }, "required": ["objects"]"#,
        run: objects_select,
    },
    Tool {
        name: "prefab_get",
        about: "Without a name, lists the prefabs and models of the project, how many objects of the scene are made from each, and which model has a low-poly version. With a name, shows the parts that prefab or model is made of.",
        input: r#""properties": {"prefab": {"type": "string", "description": "Such as prefabs/coin.prefab.ron or models/chest.glb, or just coin."}}"#,
        run: prefabs::get,
    },
    Tool {
        name: "prefab_make",
        about: "Saves an object with everything inside it as a prefab file, and makes the object the first use of it. Use it for things that appear many times, such as a coin or an enemy: more are placed with objects_create and `prefab`. The file is written at once.",
        input: r#""properties": {
            "object": OBJECT,
            "name": {"type": "string", "description": "The name of the file, without folder and ending. The object's name if left out."}
        }, "required": ["object"]"#,
        run: prefabs::make,
    },
    Tool {
        name: "model_save",
        about: "Writes a thing or figure that is made from numbers (an object with a Prop or a Figure) as a .glb file into the project's models, with its simple shapes for the low-poly look beside it as name_low.glb. A lid or door is a part of its own in it, and a figure has its bones and movements. For people who want the file, for other programs or to change it by hand. A game does not need it: the numbers are smaller, and scripts can change them. The object stays as it is.",
        input: r#""properties": {
            "object": OBJECT,
            "name": {"type": "string", "description": "The name of the file, without folder and ending. The object's name if left out."}
        }, "required": ["object"]"#,
        run: prefabs::save_model,
    },
    Tool {
        name: "prefab_open",
        about: "Opens a prefab to change its own file, and with it every object made from it, in all scenes. The editor shows the prefab's objects instead of the scene, and the tools for objects, materials, the interface, particles and undo work on them as in a scene. The scene waits as it is, unsaved changes included, until prefab_close. To change a single copy, use object_change or prefab_unpack in the scene instead. Can be called again for a prefab inside the open one.",
        input: r#""properties": {"prefab": {"type": "string", "description": "Such as prefabs/coin.prefab.ron, or just coin. Models cannot be opened."}}, "required": ["prefab"]"#,
        run: prefabs::open,
    },
    Tool {
        name: "prefab_close",
        about: "Ends editing a prefab: saves it or drops the changes since it was last saved, and goes back to the scene as it was, or to the prefab around it. After saving, says which objects of the scene show the change and which have components of their own that replace the prefab's.",
        input: r#""properties": {"unsaved": {"description": "Whether to save or drop the changes of the prefab. Needed only if there are some.", "enum": ["save", "discard"]}}"#,
        run: prefabs::close,
    },
    Tool {
        name: "prefab_unpack",
        about: "Makes the parts of an object that is made from a prefab or model ordinary objects of the scene, so that single parts can be changed, moved or removed. One level at a time: a prefab inside it stays a prefab.",
        input: r#""properties": {"object": OBJECT}, "required": ["object"]"#,
        run: prefabs::unpack,
    },
    Tool {
        name: "prefab_replace",
        about: "Makes objects use another prefab or model, such as the low-poly version of a chest. Each object keeps its place, its name if it was its own, the objects inside it and the components that were added to it.",
        input: r#""properties": {
            "objects": {"type": "array", "items": OBJECT, "minItems": 1},
            "with": {"type": "string", "description": "The prefab or model to use instead, such as models/chest_low.glb. prefab_get lists them."},
            "all_alike": {"type": "boolean", "description": "Also replace every other object of the scene that is made from the same prefab or model."}
        }, "required": ["objects", "with"]"#,
        run: prefabs::replace,
    },
    Tool {
        name: "interface_get",
        about: "Lists the game's interface as a tree: each part with its number, what it is, its anchor, position and size, and where it is on the screen in pixels. Parts that are hidden or outside the screen are marked. While the game runs, it shows where the parts are right now.",
        input: r#""properties": {
            SCREEN,
            "under": OBJECT
        }"#,
        run: interface::get,
    },
    Tool {
        name: "interface_set",
        about: "Changes one part of the interface: the corner or side it sticks to, how far from there, and how large it is, in pixels, and also its words, its look and whether it is on. Only what is given changes. Answers with where the part is on the screen afterwards.",
        input: r#""properties": {
            "object": OBJECT,
            "anchor": {"enum": ["TopLeft", "Top", "TopRight", "Left", "Center", "Right", "BottomLeft", "Bottom", "BottomRight"], "description": "The place of the screen, or of the part it is inside of, that it sticks to. A score sticks to a corner, a menu to the center."},
            "position": {"description": "How far from the anchor, to the right and down: [x, y]. Negative goes left and up.", "type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2},
            "at": {"description": "Instead of position: where its left top corner is on the screen, [x, y] from the screen's left top corner. The position is worked out from that.", "type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2},
            "size": {"description": "Width and height: [w, h]. 0 is as large as the content.", "type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2},
            "fill": {"description": "Adds a part of the surrounding width and height: [1, 0] is as wide as the screen or the part it is inside of.", "type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2},
            "padding": {"description": "Empty space inside its edges: [left and right, top and bottom].", "type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2},
            "text": {"description": "Its words. For a part whose words are in a label inside it, such as a switch, that label is changed.", "type": "string"},
            "look": {"enum": ["Text", "Title", "Note", "Panel", "Window", "Inset", "Primary", "Secondary", "Outlined", "Plain", "Danger", "Tab", "Item", "Field", "Box", "Switch", "Knob", "Mark", "Bar", "Health", "Slider"], "description": "What it is for, which decides its colors in the theme. Gives it a UiStyle."},
            "on": {"type": "boolean", "description": "Whether a switch, a checkbox, a tab or a row is on."},
            "enabled": {"type": "boolean", "description": "Whether it can be used. If not, it is pale."},
            "visible": {"type": "boolean"},
            "opacity": {"type": "number", "description": "From 0 to 1. Also applies to everything inside."},
            "order": {"type": "integer", "description": "Higher ones are on top, and come later in lists."},
            SCREEN
        }, "required": ["object"]"#,
        run: interface::set,
    },
    Tool {
        name: "interface_theme",
        about: "Shows the theme of the game's interface: the colors, corners and fonts of all ready-made parts and of everything with a UiStyle. Changes the whole game's at once if `theme` or `change` is given, and saves it with the project. For another look of one window and what is inside it, give that object a UiTheme component instead.",
        input: r#""properties": {
            "theme": {"enum": THEMES, "description": "Starts from one of the ready-made themes."},
            "change": {"type": "string", "description": "Only what is different, for example (accent: (1.0, 0.4, 0.05, 1.0), corner: 20.0, font: Some(\"fonts/title.ttf\")). Colors are linear, not sRGB."}
        }"#,
        run: interface::theme,
    },
    Tool {
        name: "particles_get",
        about: "Shows the settings of an object's particle effect, one per line with what it means, and how many particles are alive in the editor right now. The values are written as particles_set takes them.",
        input: r#""properties": {"object": OBJECT}, "required": ["object"]"#,
        run: particles::get,
    },
    Tool {
        name: "particles_set",
        about: "Changes single settings of an object's particle effect, and leaves the others alone. Can also start over from one of the ready-made effects, or give the particles an image of the project.",
        input: r#""properties": {
            "object": OBJECT,
            "set": {"type": "object", "description": "Settings by name, as particles_get shows them, for example {\"rate\": 60, \"lifetime\": [0.5, 1.2], \"gravity\": [0, 2, 0], \"shape\": \"Cone(angle: 0.3, radius: 0.2)\", \"color\": [[0, [1, 0.6, 0.2, 1]], [1, [1, 0, 0, 0]]]}."},
            "effect": {"type": "string", "description": "Replaces all settings with a ready-made effect first, such as fire or smoke. catalog lists them. Also gives an object without particles an effect."},
            "image": {"type": "string", "description": "An image of the project for the particles, such as images/leaf.png, or \"none\" for the picture in the settings."}
        }, "required": ["object"]"#,
        run: particles::set,
    },
    Tool {
        name: "nodes_catalog",
        about: "Lists the nodes that scripts can be made of: events, branches, loops, maths, and one for every function of the engine. Without anything it lists all names by group. With `group` or `search` it shows what each node takes (`with`), gives, and its ways on (`next`).",
        input: r#""properties": {
            "group": {"type": "string", "description": "Such as Events, Flow, Physics or Sound."},
            "search": {"type": "string", "description": "Words of its name or of what it does."}
        }"#,
        run: nodes::catalog,
    },
    Tool {
        name: "nodes_get",
        about: "Shows a script made of nodes: its variables, functions, nodes and wires in short lines, and its mistakes. Or shows the same script as Lua or JavaScript. While the game runs, also what its variables hold for each object, and where it stopped if something went wrong.",
        input: r#""properties": {
            "script": {"type": "string", "description": "Such as scripts/player.nodes.ron, or just player."},
            "as": {"enum": ["nodes", "markdown", "lua", "javascript"], "description": "nodes if left out. markdown can be changed and given to nodes_from_markdown."}
        }, "required": ["script"]"#,
        run: nodes::get,
    },
    Tool {
        name: "nodes_from_markdown",
        about: "Makes a whole script of nodes from Markdown, which is the easiest way to write one. Bullets are steps, what is indented happens inside, headings become frames, values are written like formulas. For example:\n\n```markdown\n# Coin\n\n## Variables\n- worth: number = 1, shown\n\n## Is collected\n- on touch\n  - if other.name == \"Player\"\n    - send(object: other, message: \"found\", first: worth)\n    - this:destroy()\n```\n\nWithout `markdown` it answers with all rules. The nodes and their sockets are in nodes_catalog. All nodes of a script that exists are replaced, in one step of undo. If lines are wrong nothing is made, and the answer names them.",
        input: r#""properties": {
            "script": {"type": "string", "description": "Such as scripts/player.nodes.ron, or just player. The first heading if left out. Made if there is none."},
            "markdown": {"type": "string", "description": "The script. nodes_get with `as` markdown shows one that exists."}
        }"#,
        run: nodes::from_markdown,
    },
    Tool {
        name: "nodes_change",
        about: "Makes or changes a script made of nodes, and shows it to the user. Only what is named changes, and one call is one step of undo. It works while the game runs, which goes on with the new script. Nodes without a place are put in order. Answers with the numbers of new nodes and with all mistakes.",
        input: r#""properties": {
            "script": {"type": "string", "description": "Such as scripts/player.nodes.ron, or just player."},
            "create": {"type": "boolean", "description": "Make the script if there is none with this name."},
            "variables": {"type": "array", "description": "To add or change. They keep a value for each object.", "items": {"type": "object", "properties": {
                "name": {"type": "string"},
                "kind": {"enum": ["number", "text", "yes or no", "place", "object", "list", "table", "anything"]},
                "first": {"description": "What it holds at first."},
                "shown": {"type": "boolean", "description": "Show it in the inspector, where every object can have its own first value."},
                "rename": {"type": "string"},
                "remove": {"type": "boolean"}
            }, "required": ["name"]}},
            "functions": {"type": "array", "description": "To add or change. A node `function` with the name in `of` is where it begins. Other scripts call it with `send`.", "items": {"type": "object", "properties": {
                "name": {"type": "string"},
                "takes": {"type": "array", "items": {"type": "object", "properties": {"name": {"type": "string"}, "kind": {"type": "string"}}, "required": ["name"]}},
                "gives": {"description": "The kind of what it gives back. null for nothing."},
                "rename": {"type": "string"},
                "remove": {"type": "boolean"}
            }, "required": ["name"]}},
            "nodes": {"type": "object", "description": "By the number of the node, or by any name for a new one, which can be used in the same call to connect it. For example {\"begin\": {\"kind\": \"on touch\", \"next\": \"sound\"}, \"sound\": {\"kind\": \"audio.play\", \"with\": {\"sound\": \"coin\"}}}.", "additionalProperties": {"type": "object", "properties": {
                "kind": {"type": "string", "description": "From nodes_catalog. Needed for new nodes."},
                "of": {"type": "string", "description": "The variable or function it is about."},
                "with": {"type": "object", "description": "What goes into its sockets: a number, a text, true or false, a place as [x, y, z], a wire as {\"from\": node, \"output\": name} (the name can be left out if there is only one), or null for the usual value."},
                "next": {"description": "Which node comes next: a node, or an object for several ways such as {\"yes\": node, \"no\": node}. null cuts a way."},
                "at": {"type": "array", "items": {"type": "number"}, "description": "Its place in the graph, X to the right and Y down. Best left out."}
            }}},
            "remove": {"type": "array", "items": {"type": ["integer", "string"]}, "description": "Nodes to take away, with their wires."},
            "frames": {"type": "array", "description": "Boxes with a title around nodes that belong together.", "items": {"type": "object", "properties": {
                "text": {"type": "string"},
                "nodes": {"type": "array", "items": {"type": ["integer", "string"]}},
                "color": {"type": "integer", "minimum": 0, "maximum": 6, "description": "0 gray, 1 blue, 2 green, 3 yellow, 4 orange, 5 pink, 6 purple."},
                "remove": {"type": "boolean"}
            }, "required": ["text"]}},
            "tidy": {"type": "boolean", "description": "Put all nodes in order. Happens by itself for a new script."}
        }, "required": ["script"]"#,
        run: nodes::change,
    },
    Tool {
        name: "nav_agent",
        about: "Lets objects find their way around walls, up ramps and stairs, through doors, and past each other: enemies, helpers, crowds. Gives them the component NavAgent or changes it. With `follow` they walk after an object at once and without a script; otherwise scripts send them with walk_to. Where they can walk comes from everything solid by itself, and is worked out again where something changes. Not for 2D games seen from the side.",
        input: r#""properties": {
            "objects": {"type": "array", "items": {"type": ["integer", "string"]}, "description": "Numbers or names."},
            "follow": {"type": "string", "description": "The name of the object to walk after. Empty for none."},
            "speed": {"type": "number", "description": "In meters per second. 3.5 for a new one."},
            "stop_distance": {"type": "number", "description": "How far before the goal it stops, in meters. 0.2 for a new one."},
            "acceleration": {"type": "number"},
            "turning": {"type": "number", "description": "How quickly it turns to where it walks, in degrees per second. 0 leaves its rotation alone, as in 2D."},
            "avoid": {"type": "boolean", "description": "Whether it steps aside for others."},
            "radius": {"type": "number", "description": "How much room it needs to each side, in meters. 0.4 for a new one."},
            "height": {"type": "number", "description": "How low ceilings may be, in meters."},
            "step": {"type": "number", "description": "The highest step it walks up, in meters."},
            "slope": {"type": "number", "description": "The steepest slope it walks up, in degrees."}
        }, "required": ["objects"]"#,
        run: walking::agent,
    },
    Tool {
        name: "nav_link",
        about: "Leads figures with a NavAgent where there is no ground between: over a gap, down from a ledge, up a ladder. Both ends have to be on ground where they can stand. Agents take it by themselves when it is the shorter way.",
        input: r#""properties": {
            "from": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "Where it begins, on the ground."},
            "to": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "Where it ends, on the ground."},
            "kind": {"type": "string", "enum": ["jump", "climb", "walk"], "description": "In an arc, straight up like on a ladder, or straight ahead. jump if left out."},
            "both_ways": {"type": "boolean", "description": "false: only from the beginning to the end, for jumping down. true if left out."},
            "height": {"type": "number", "description": "How high a jump goes above its higher end, in meters."},
            "cost": {"type": "number", "description": "How many meters longer it counts than it is. More makes agents walk around if they can."},
            "name": {"type": "string"}
        }, "required": ["from", "to"]"#,
        run: walking::link,
    },
    Tool {
        name: "nav_show",
        about: "Shows in the scene view where figures can walk, as a blue layer with lines around it, together with links and the ways of agents, and says how much ground that is. Look at it with view_picture when an agent does not get somewhere. Also while the game runs.",
        input: r#""properties": {
            "on": {"type": "boolean", "description": "false hides it. true if left out."},
            "agent": {"description": "For a figure of its size: a number or a name. That of the first agent if left out.", "type": ["integer", "string"]}
        }"#,
        run: walking::show,
    },
    Tool {
        name: "nav_path",
        about: "Asks for the way between two places: whether there is one, how long it is and around which corners it goes. The scene view shows it. For testing a level: is the key within reach, does the door block the way. Also while the game runs.",
        input: r#""properties": {
            "from": {"description": "An object, by number or name, or a place [x, y, z].", "type": ["integer", "string", "array"], "items": {"type": "number"}},
            "to": {"description": "An object, by number or name, or a place [x, y, z].", "type": ["integer", "string", "array"], "items": {"type": "number"}},
            "agent": {"description": "For a figure of its size: a number or a name. That of the first agent if left out.", "type": ["integer", "string"]}
        }, "required": ["from", "to"]"#,
        run: walking::path,
    },
    Tool {
        name: "library_search",
        about: "Looks into the free asset library of the engine: things that work at once (doors with keys, coins, moving platforms, traps, checkpoints), props, plants, figures, vehicles, effects, materials, sounds and music. Look here before making something common yourself. All of it may be used in games that are sold. Shows what it found in the Library tab.",
        input: r#""properties": {
            "text": {"type": "string", "description": "One or a few words, such as door or winter. All of a kind if left out."},
            "kind": {"type": "string", "description": "Ready to play, Systems, Models, Effects, Materials, Sounds or Music. Models has the parts Things, Nature, Figures and Vehicles, which can be asked for alone."}
        }"#,
        run: library::search,
    },
    Tool {
        name: "library_add",
        about: "Adds something from the asset library to the project, with everything it needs, into the folder library/<entry>, and puts it into the scene. Materials, sounds and music only come into the project: use them by the name in the answer. Files that are there already are never replaced. Undo takes the object away again.",
        input: r#""properties": {
            "entry": {"type": "string", "description": "The name from library_search, such as locked-door."},
            "position": {"type": "array", "items": {"type": "number"}, "description": "Where it stands, [x, y, z]. In front of the camera if left out."},
            "place": {"type": "boolean", "description": "false adds only the files."}
        }, "required": ["entry"]"#,
        run: library::add,
    },
    Tool {
        name: "melt_make",
        about: "Lets objects with a mesh melt: hit by a weapon from melt_weapon, or by the script functions melt.heat and melt.blast, they glow, run down and get holes that one can see and fall through, and cool down to scorched glass. For rocks, walls, pillars, floors and closed models up to about 10 meters. Costs nothing until something is hot. For a new rock, use objects_create with the kind Meltable rock. For a landscape that is dug, use terrain_make.",
        input: r#""properties": {
            "objects": {"type": "array", "items": {"type": ["integer", "string"]}, "description": "Numbers or names."},
            "detail": {"type": "integer", "description": "How many cells the longest side has, 16 to 128. 64 if left out. For long walls more."},
            "hardness": {"type": "number", "description": "1 is rock. Less melts sooner."},
            "cooling": {"type": "number", "description": "How quickly it gets cold again. 1 is usual."},
            "spreading": {"type": "number", "description": "How quickly heat goes through it. 1 is usual."},
            "dripping": {"type": "number", "description": "How much of it runs down. 1 is usual, 0 for none."},
            "inside": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 4, "description": "The color where it broke open."},
            "glow": {"type": "number", "description": "How strong hot places shine. 1 is usual."},
            "solid": {"type": "boolean", "description": "false: what is solid keeps its first shape."}
        }, "required": ["objects"]"#,
        run: melting::melt_make,
    },
    Tool {
        name: "melt_weapon",
        about: "Puts a weapon that melts things into a hand: `heat_beam` heats rock until it runs, `laser` cuts thin and deep, `plasma` shoots bolts that blast craters, `thermite` shoots charges that stick and burn their way in. It brings its model, beam, sparks, smoke, light and sound. For turrets, use another object as `parent`, `aim` forward and on_click false, and let a script call melt.aim and melt.hold.",
        input: r#""properties": {
            "kind": {"type": "string", "enum": ["heat_beam", "laser", "plasma", "thermite"]},
            "parent": {"description": "What holds it: a number or a name. The 3D camera if left out.", "type": ["integer", "string"]},
            "name": {"type": "string"},
            "position": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "Seen from its parent. A place at the lower right of the view if left out."},
            "rotation": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "Degrees around x, y and z. It shoots along its negative z axis."},
            "scale": {"type": "number"},
            "aim": {"type": "string", "enum": ["view", "mouse", "forward"], "description": "At the middle of the screen, at the mouse, or where the weapon points. view if left out."},
            "power": {"type": "number", "description": "How quickly things melt. 1 is usual."},
            "size": {"type": "number", "description": "How large holes get. 1 is usual."},
            "range": {"type": "number", "description": "In meters. 80 if left out."},
            "color": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 4, "description": "Of the beam or the bolts. That of its kind if left out."},
            "volume": {"type": "number", "description": "Of its sounds, 0 to 1."},
            "on_click": {"type": "boolean", "description": "false: only scripts fire it."}
        }, "required": ["kind"]"#,
        run: melting::melt_weapon,
    },
    Tool {
        name: "terrain_make",
        about: "Makes ground of volume: land that can have caves, tunnels, arches and overhangs, and that players can dig in while the game runs. It is solid, and gets rock on walls, sand on ledges near water and grass on flat tops by itself. `arch` is a river with a rock arch over it and two tunnels lit from inside, `cliffs` a river between cliffs, both with water; then `hills` and `flat`. Shape it further with terrain_shape. Take away other flat ground at the same place. For whole landscapes from a description use world_build instead.",
        input: r#""properties": {
            "shape": {"type": "string", "enum": ["flat", "hills", "cliffs", "arch"]},
            "name": {"type": "string"},
            "width": {"type": "number", "description": "Along x in meters. 96 if left out."},
            "length": {"type": "number", "description": "Along z in meters. 96 if left out."},
            "height": {"type": "number", "description": "From the lowest to the highest place it can reach, in meters. 32 if left out."},
            "cell": {"type": "number", "description": "How fine it is, in meters. 0.5 if left out. Half of that needs four times the memory and time."},
            "seed": {"type": "integer", "description": "Another number gives another landscape."},
            "parent": {"description": "The object to put it inside of: a number or a name.", "type": ["integer", "string"]}
        }, "required": ["shape"]"#,
        run: terrain::make,
    },
    Tool {
        name: "terrain_shape",
        about: "Digs, adds, paints, smooths and flattens ground made of volume, in the order given, as one step for undo. A ball with `at` and `radius`; with `to`, a tunnel or a ridge from one place to the other; with `size`, a box. Overhangs and arches are made by digging into a wall from the side. Lamps with a warm PointLight make tunnels look good.",
        input: r#""properties": {
            "object": {"description": "Needed only if there is more than one: its number or name.", "type": ["integer", "string"]},
            "steps": {"type": "array", "items": {"type": "object", "properties": {
                "do": {"type": "string", "enum": ["dig", "add", "paint", "smooth", "flatten"]},
                "at": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 3, "description": "[x, y, z] in the world, or [x, z] for the surface seen from above."},
                "to": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 3, "description": "The other end, for dig, add and paint."},
                "radius": {"type": "number", "description": "In meters. 2 if left out."},
                "size": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "A box instead of a ball: its full size."},
                "kind": {"type": "string", "enum": ["auto", "grass", "sand", "rock", "earth", "bare"], "description": "What it is made of, for add and paint. auto: by itself, from slope and height."},
                "rough": {"type": "number", "description": "0 for clean walls, 1 for broken rock. 0.5 if left out. For dig and add."},
                "level": {"type": "number", "description": "The height that flatten goes to. That of `at` if left out."},
                "strength": {"type": "number", "description": "0 to 1, for smooth and flatten."}
            }, "required": ["do", "at"]}}
        }, "required": ["steps"]"#,
        run: terrain::shape_it,
    },
    Tool {
        name: "terrain_get",
        about: "Says how large ground made of volume is, and shows a map of its heights with marks where caves, tunnels and overhangs are. With `at`, says whether that place is inside of the ground, and all floors above and below it, for putting objects or a player there.",
        input: r#""properties": {
            "object": {"description": "Needed only if there is more than one: its number or name.", "type": ["integer", "string"]},
            "at": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "x, y, z in the world."}
        }"#,
        run: terrain::get,
    },
    Tool {
        name: "tilemap_make",
        about: "Makes a level painted with tiles, for 2D games: an object with a Tilemap, and a file for its tiles in levels/. Solid tiles are one collider without seams. Without a `tileset` it gets the meadow of the engine, with grass, stone, slopes, planks, water and more. Paint it with tilemap_paint. Use it for the ground, walls and platforms of 2D levels instead of many sprites.",
        input: r#""properties": {
            "name": {"type": "string", "description": "Of the object."},
            "tileset": {"type": "string", "description": "Its file or its name. tileset_change makes one of an image."},
            "size": {"type": "number", "description": "How wide a tile is, in meters. 1 if left out."},
            "position": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "Where the left lower corner of column 0, row 0 is."},
            "parent": {"description": "The object to put it inside of: a number or a name.", "type": ["integer", "string"]},
            "layers": {"type": "array", "description": "Behind (depth -0.5), Ground (0, solid) and In front (1) if left out.", "items": {"type": "object", "properties": {
                "name": {"type": "string"},
                "depth": {"type": "number", "description": "Higher ones are in front. The figures of 2D presets are at 0.5."},
                "shown": {"type": "boolean"},
                "solid": {"type": "boolean", "description": "Whether its solid tiles hold figures up. Usually only at depth 0."},
                "shadows": {"type": "boolean", "description": "Whether its tiles hold up 2D light. Usually only at depth 0."},
                "color": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 4, "description": "Multiplied with the pictures. Darker for what is behind."}
            }, "required": ["name"]}}
        }"#,
        run: tiles::make,
    },
    Tool {
        name: "tilemap_paint",
        about: "Paints tiles on a Tilemap, in the order given, as one step for undo. Places are [column, row] in whole tiles; rows go up, and tilemap_get says where column 0, row 0 is. `fill` a rectangle from `at` to `to`, or one tile; `erase` the same; a `line`; `same`: everything that hangs together with `at` and has the same tile, or an empty room with walls around it; `rows`: many tiles as a picture of text, which is best for whole levels. Tiles that join choose their edges by themselves, so paint only their name. Add \", mirrored\", \", upside down\" or \", turned\" to a name to turn a tile: \"slope\" goes up to the right, \"slope, mirrored\" up to the left.",
        input: r#""properties": {
            "object": {"description": "Needed only if there is more than one: its number or name.", "type": ["integer", "string"]},
            "steps": {"type": "array", "items": {"type": "object", "properties": {
                "do": {"type": "string", "enum": ["fill", "erase", "line", "same", "rows"]},
                "layer": {"type": "string", "description": "The first solid one if left out."},
                "tile": {"type": "string", "description": "A name of the tileset, or \"column,row\" of its image for one without a name."},
                "at": {"type": "array", "items": {"type": "integer"}, "minItems": 2, "maxItems": 2, "description": "[column, row]. For rows, the first character of the first row."},
                "to": {"type": "array", "items": {"type": "integer"}, "minItems": 2, "maxItems": 2, "description": "The other corner of fill and erase, or the end of a line."},
                "rows": {"type": "array", "items": {"type": "string"}, "description": "From the top down, one character for each tile. A point is empty, and a space leaves what is there."},
                "signs": {"type": "object", "description": "Which tile a character stands for: {\"g\": \"grass\", \"/\": \"slope\"}."}
            }, "required": ["do", "at"]}}
        }, "required": ["steps"]"#,
        run: tiles::paint,
    },
    Tool {
        name: "tilemap_get",
        about: "Says where the tiles of a Tilemap are in the world, which layers and which tiles it has, and shows a layer as rows of characters.",
        input: r#""properties": {
            "object": {"description": "Needed only if there is more than one: its number or name.", "type": ["integer", "string"]},
            "layer": {"type": "string", "description": "The first solid one if left out."},
            "from": {"type": "array", "items": {"type": "integer"}, "minItems": 2, "maxItems": 2, "description": "[column, row] of the part to show. All of the layer if left out, as far as it fits."},
            "to": {"type": "array", "items": {"type": "integer"}, "minItems": 2, "maxItems": 2, "description": "[column, row]"}
        }"#,
        run: tiles::get,
    },
    Tool {
        name: "tilemap_layer",
        about: "Changes a layer of a Tilemap, or adds one if none has this name. With `tileset`, the whole map uses other tiles.",
        input: r#""properties": {
            "object": {"description": "Needed only if there is more than one: its number or name.", "type": ["integer", "string"]},
            "layer": {"type": "string"},
            "name": {"type": "string", "description": "Another name for it."},
                "depth": {"type": "number", "description": "Higher ones are in front. The figures of 2D presets are at 0.5."},
                "shown": {"type": "boolean"},
                "solid": {"type": "boolean", "description": "Whether its solid tiles hold figures up. Usually only at depth 0."},
                "shadows": {"type": "boolean", "description": "Whether its tiles hold up 2D light. Usually only at depth 0."},
                "color": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 4, "description": "Multiplied with the pictures. Darker for what is behind."},
            "remove": {"type": "boolean", "description": "Takes the layer and its tiles away."},
            "tileset": {"type": "string"}
        }"#,
        run: tiles::change_layer,
    },
    Tool {
        name: "tileset_change",
        about: "Says what the tiles of an image are and do, or makes a new tileset of an image of the project. Cells are [column, row] from the left upper corner of the image, from 0. Only what is named changes. An image x.png can have x_pixel.png for the pixel-art style and x_normal.png for 2D lights, laid out the same way.",
        input: r#""properties": {
            "tileset": {"type": "string", "description": "Its file or its name. A new name makes a new one, which needs `image`."},
            "image": {"type": "string", "description": "A file of the project, such as tiles/cave.png."},
            "tile": {"type": "array", "items": {"type": "integer"}, "minItems": 2, "maxItems": 2, "description": "The size of a tile in pixels."},
            "margin": {"type": "integer", "description": "Pixels around all tiles."},
            "gap": {"type": "integer", "description": "Pixels between tiles."},
            "tiles": {"type": "array", "items": {"type": "object", "properties": {
                "name": {"type": "string"},
                "at": {"type": "array", "items": {"type": "integer"}, "minItems": 2, "maxItems": 2, "description": "The column and row of its first cell."},
                "solid": {"type": "string", "enum": ["no", "full", "one way", "slope"]},
                "heights": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2, "description": "Of a slope: how high its left and right side are, 0 to 1. [0, 1] goes up to the right."},
                "joins": {"type": "string", "enum": ["no", "quarters", "sides", "blob"], "description": "How it chooses its shape by the same tiles next to it. quarters: five cells in a row (alone, with left and right edge, with upper and lower edge, with inner corners, without edges). sides: 4 by 4 cells, where top counts 1, right 2, bottom 4, left 8. blob: all 47 shapes in rows of eight."},
                "joins_with": {"type": "array", "items": {"type": "string"}, "description": "Other tiles that count as the same."},
                "frames": {"type": "integer", "description": "Pictures of its movement, one after the other to the right."},
                "speed": {"type": "number", "description": "Pictures per second."},
                "variants": {"type": "integer", "description": "Looks, one below the other. Every place gets one of them."},
                "shadow": {"type": "boolean", "description": "Holds up 2D light. Solid ones do it anyway."},
                "glows": {"type": "boolean", "description": "Is bright without any light."},
                "rename": {"type": "string", "description": "Another name, also in all maps."},
                "remove": {"type": "boolean"}
            }, "required": ["name"]}}
        }, "required": ["tileset"]"#,
        run: tiles::change_set,
    },
    Tool {
        name: "model_build",
        about: "Builds a 3D model from parts with measurements and colors: boxes with round edges, cylinders and cones, balls, turned shapes such as a vase, tubes along points, outlines with holes, and cut-outs. This is the usual way to a new model: look at the user's picture or think of one, note its proportions, and write its parts from the large ones to the small ones. Look first whether a built-in thing fits (catalog, objects_create). Writes models/<name>.glb, a low-poly version beside it, and the list of parts, and answers with a picture from four sides, next to the original if there is one. Compare, then call it again with `change` until it is right: usually three to six rounds. Meters, Y is up, the front looks to -Z as everywhere in the engine, so its own right side is +X, and it stands on the ground at 0. The model belongs to whoever designed it: never copy points out of somebody's model. With only `model`, shows the list and the picture.",
        input: r##""properties": {
            "model": {"type": "string", "description": "Its name, such as street lamp."},
            "about": {"type": "string", "description": "What it is, for whoever changes it later."},
            "picture": {"type": "string", "description": "An image inside the project that it shall look like, such as .references/street lamp.png. It is shown next to the model."},
            "colors": {"type": "object", "additionalProperties": {"type": "string"}, "description": "Colors with a name for the parts, such as {\"wood\": \"#8a5a2b\"}. Later calls add to them."},
            "groups": {"type": "array", "description": "What a game moves by itself, such as a lid, a door or a wheel. Each becomes an object of its own that scripts find by its name.", "items": {"type": "object", "properties": {
                "name": {"type": "string"},
                "at": {"type": "array", "items": {"type": "number"}, "description": "[x, y, z] of the hinge or axle that it turns around."},
                "turn": {"type": "array", "items": {"type": "number"}, "description": "How it is turned at the start, in degrees. Its parts are given as if it was not."},
                "inside": {"type": "string", "description": "Another group that carries it."}
            }, "required": ["name", "at"]}},
            "parts": {"type": "array", "description": "All parts. Replaces the ones that are there.", "items": {"type": "object", "properties": {
                "name": {"type": "string", "description": "For changing it later."},
                "shape": {"type": "string", "enum": ["box", "round", "ball", "turned", "tube", "outline"], "description": "box: `size`. round: a cylinder or cone, upright, with `height`, `radius`, `top`. ball: `size`. These three lie around their middle. turned: `line` around the upright axis. tube: along `points` with `radius`. outline: a flat shape that stands upright and looks along Z, with `outline`, `holes` and `depth`."},
                "size": {"type": "array", "items": {"type": "number"}, "description": "[width, height, depth]"},
                "height": {"type": "number"},
                "radius": {"type": "number"},
                "top": {"type": "number", "description": "round: the radius of its upper end, 0 for a tip. tube: the radius at its end. box: how many times as wide its upper side is, such as 0.7."},
                "line": {"type": "array", "items": {"type": "array", "items": {"type": "number"}}, "description": "turned: [distance from the axis, height] along its outside, from the bottom to the top, and down again inside for something hollow. The same place at the start and end makes a ring, such as a tire."},
                "points": {"type": "array", "items": {"type": "array", "items": {"type": "number"}}, "description": "tube: [x, y, z] of each bend. The same place at the start and end closes it."},
                "outline": {"type": "array", "items": {"type": "array", "items": {"type": "number"}}, "description": "outline: [x, y] of each corner, around it."},
                "holes": {"type": "array", "items": {"type": "array", "items": {"type": "array", "items": {"type": "number"}}}, "description": "outline: the corners of each hole, such as windows."},
                "depth": {"type": "number", "description": "outline: how thick it is."},
                "smooth": {"type": "boolean", "description": "turned, tube, outline: a soft curve through the places instead of corners."},
                "round": {"type": "number", "description": "How round the edges are, in meters. A little if left out, 0 for sharp ones, more for soft and toy-like things."},
                "sides": {"type": "integer", "description": "How many sides something round has. Up to 6 are flat, such as 6 for a nut. Finds a number itself."},
                "at": {"type": "array", "items": {"type": "number"}, "description": "[x, y, z] in the model. 0, 0, 0 if left out."},
                "turn": {"type": "array", "items": {"type": "number"}, "description": "Degrees around x, y and z."},
                "scale": {"type": "array", "items": {"type": "number"}, "description": "[x, y, z], for example to make something round oval."},
                "color": {"type": "string", "description": "#8a5a2b, or a name in `colors`."},
                "skin": {"type": "string", "enum": ["paint", "wood", "stone", "rock", "iron", "gold", "soft", "ice", "glass", "glow", "lamp"], "description": "What it is made of. paint if left out: smooth, also for plastic. wood, stone, rock, iron and ice have a drawn pattern. gold is any bright metal. soft is cloth, leaves, rope or skin. glow is embers and lamp a warm light."},
                "worn": {"type": "number", "description": "How much lighter its edges are. 0.12 if left out, 0 for new things."},
                "uneven": {"type": "number", "description": "0 to 1, how much it looks made by hand. Each copy is different."},
                "cuts": {"type": "array", "description": "What is taken out of it: box, round or ball, with their measurements, `at` and `turn` as seen from the middle of the part. Let them stick out where they shall go through.", "items": {"type": "object"}},
                "copies": {"type": "array", "description": "The same part again, with {\"count\": 5, \"step\": [0.2, 0, 0]} in a row, or {\"count\": 8, \"around\": \"y\", \"center\": [0, 0, 0], \"angle\": 360} around an axis of the model. Two of them make a grid.", "items": {"type": "object"}},
                "mirror": {"type": "array", "items": {"type": "string", "enum": ["x", "y", "z"]}, "description": "Also on the other side of the model's middle, such as [\"x\"] for a left and a right arm, [\"x\", \"z\"] for four legs."},
                "group": {"type": "string", "description": "The group that it moves with. Its place stays that in the whole model."},
                "fine_only": {"type": "boolean", "description": "Leave it out of the low-poly version, for rivets and other small things."}
            }, "required": ["shape", "color"]}},
            "change": {"type": "array", "items": {"type": "object"}, "description": "Later calls: parts by `name` with only the fields that change, null takes one away. New names are added."},
            "remove": {"type": "array", "items": {"type": "string"}, "description": "Later calls: names of parts that go."},
            "seed": {"type": "integer", "description": "Another number moves uneven parts another way."},
            "turn": {"type": "number", "description": "For one large picture instead of four: from which side, in degrees. 0 is the front, 90 its own right side (+X), -90 its left one, 180 the back."},
            "tilt": {"type": "number", "description": "For one large picture: how far from above, in degrees."},
            "low_poly": {"type": "boolean", "description": "Show the low-poly version."},
            "replace": {"type": "boolean", "description": "Replace a model of this name that was not built from parts."}
        }, "required": ["model"]"##,
        run: building::build,
    },
    Tool {
        name: "model_generate",
        about: "Makes a 3D model of one single thing from words or from a picture with URage Now, a program of its own that has to run on the user's computer: a picture, a model from it, a clean mesh, and a low-poly version. Writes models/<name>.glb and models/<name>_low.glb into the project. This keeps the user's graphics card busy for several minutes, so only do it when the user asked for a model or agreed. Tell them before the first one that the license of the AI model in URage Now decides where a game with the result may be released: Hunyuan3D leaves out the European Union, the United Kingdom and South Korea. Answers at once; follow the work with model_generate_status. Only one is made at a time. Never use it for ground, hills, beaches or water: use world_build, or planes with a material.",
        input: r#""properties": {
            "name": {"type": "string", "description": "The name of the model."},
            "about": {"type": "string", "description": "What it is, how it looks and what it is made of, such as: a wooden treasure chest with iron bands, painted by hand. One thing, seen as a whole. Larger things are put together from several models."},
            "picture": {"type": "string", "description": "An image of the project to make it from, instead of words."},
            "faces": {"type": "integer", "description": "3000 for something simple, 6000 if left out, 12000 for something with many parts."},
            "low_faces": {"type": "integer", "description": "Of the low-poly version. A tenth of `faces` if left out."},
            "replace": {"type": "boolean", "description": "Replace the model of this name that is there."}
        }, "required": ["name"]"#,
        run: generate::start,
    },
    Tool {
        name: "model_generate_status",
        about: "Says how the model that model_generate makes is coming along, and shows the picture it is made from. Look about every 30 seconds. If a step failed, says why; `again` goes on where it stopped.",
        input: r#""properties": {
            "cancel": {"type": "boolean", "description": "Give it up."},
            "again": {"type": "boolean", "description": "Go on after something failed, without repeating what is finished."}
        }"#,
        run: generate::status,
    },
    Tool {
        name: "model_clean_up",
        about: "Cleans up a model or objects that were put together from parts, such as something built from many cubes: takes out faces that nobody can see because they are inside, joins corners, and makes one mesh for each material, so that it needs fewer draw calls. Says how many triangles, vertices and draw calls there were before and after. With `model`, writes a clean prefab next to it and keeps the file. With `objects`, they become one object, which edit_undo takes back, and what they were is saved as a prefab. Parts with physics, scripts, lights or other components, and those that an animation or a script names, stay objects of their own. Do it when something is finished, as single parts cannot be changed afterwards. Trees, cars, ships and grounds are made by the engine and need none of it.",
        input: r#""properties": {
            "model": {"type": "string", "description": "A model or prefab, such as models/chest.glb."},
            "objects": {"type": "array", "items": OBJECT, "minItems": 1, "description": "Instead of `model`: objects of the scene, with everything inside them."},
            "only_look": {"type": "boolean", "description": "Only say what would come out, and change nothing."},
            "closed": {"type": "boolean", "description": "Make one closed shape, for 3D printing, melting or other programs: makes every cut, however small. For games leave it out, which leaves cuts out that nobody can see and needs fewer triangles."},
            "inner": {"type": "boolean", "description": "Take out what nobody can see. True if left out. What shows through glass, holes and open sides stays."},
            "join": {"type": "boolean", "description": "One mesh for each material. True if left out."},
            "plain": {"type": "boolean", "description": "Forget where a picture would lie on parts whose material has none, so that more corners are shared. True if left out. Give false if it gets a texture later."},
            "cut": {"type": "boolean", "description": "Cut triangles where parts cross and join them there, so that only the outside is left. True if left out, but without `closed` faces stay whole where cuts need many more triangles, which the answer then says. False only makes hidden ends shorter, which gives the fewest triangles."},
            "edges": {"type": "boolean", "description": "Close tiny gaps where a corner lies on an edge. True if left out."},
            "turn": {"type": "boolean", "description": "Turn closed parts that are inside out. False if left out."},
            "weld": {"type": "number", "description": "Join corners up to so many meters apart. Finds a distance itself if left out or 0."},
            "also": {"type": "boolean", "description": "With `model`: use the clean version for all objects of this scene that are made from it. With `objects`: save what they were as a prefab. True if left out."}
        }"#,
        run: cleaning::clean_up,
    },
    Tool {
        name: "sprite_get",
        about: "Sprites that are made from 3D models, prefabs and objects of a scene. Each is a recipe, sprites/<name>.sprite.ron, that says how it is photographed; the images and a prefab are made from it, again after every change. Without a name, lists the recipes and whether their images are up to date. With a name, shows the recipe with all its values, its files, and the animations it can show.",
        input: r#""properties": {"sprite": {"type": "string", "description": "Such as hero, or sprites/hero.sprite.ron."}}"#,
        run: sprites::get,
    },
    Tool {
        name: "sprite_set",
        about: "Turns any 3D object into a sprite for a 2D game: an object of the scene with everything inside it, a prefab or a model. Or changes how a sprite is made. It then takes the pictures and answers with them: the smooth ones above, pixel art below. Writes images/<name>.png and <name>_normal.png for 2D lights, <name>_pixel.png and <name>_pixel_normal.png for pixel art, and sprites/<name>.prefab.ron with the animations set up. Put it into the scene with objects_create and that prefab. A new sprite of a model starts with its first animations, seen from the front: look at the pictures, then set `turn` so that it looks to the right. One of an object stands as it does in the scene. With `directions`, turn it until it looks down (to you) and set `tilt` to about 40: the animations are then named \"run down\", \"run down right\", \"run right\" and so on, and scripts choose one with `play_toward(\"run\", x, y)`. Lights, cameras, sounds, scripts and physics are never in the pictures.",
        input: r#""properties": {
            "sprite": {"type": "string", "description": "The name of the sprite. A new one is made if there is none."},
            "model": {"type": "string", "description": "A model or prefab of the project, such as models/hero.glb or prefabs/car.prefab.ron. A new sprite needs this or `object`."},
            "object": {"type": ["string", "integer"], "description": "An object of the scene, by its number or name. If it is more than a prefab or a model, the sprite keeps a copy of it in sprites/<name> 3D.prefab.ron. Call it again with this to follow changes in the scene."},
            "in_its_place": {"type": "boolean", "description": "Also put the sprite where `object` is in the scene, at the same size and with the same name. The 3D object goes; undo brings it back. Only if the user wants that."},
            "palette": {"type": "string", "description": "The colors of the pixel art: Automatic, a ready-made palette (PICO-8, Game Boy and others: a wrong name lists them), a file in palettes/, or the path of a picture or a file with colors (.hex, .gpl, .pal, .txt), which is taken into the project."},
            "change": {"type": "string", "description": "Only the fields to change. All of them: (turn: 90.0 degrees, tilt: 0.0 for how far from above, height: 1.8 meters or 0 for its own, cut: 0.0 to 0.95 missing at the bottom, tint: (1.0, 1.0, 1.0), shade: 0.0 to 1.0 of painted light, show: Still | Turn(pictures: 8, pictures_per_second: 10.0) | Animations([(animation: \"Run\", name: \"run\", pictures: 8, from: 0.0, to: 1.0, speed: 1.0, looping: true)]) where prefabs also know the animations \"Moving ahead\" with rolling wheels and \"Swaying\" in the wind, directions: One | Four | Eight, looks: Both | Smooth | PixelArt, pixels_per_meter: 96, pixel_art: (pixels_per_meter: 16, colors: 28, outline: true, brightness: 0.0, palette: Automatic | Ready(\"PICO-8\") | File(\"palettes/own.hex\"), dither: Off | Checks | Pattern | Scattered, dithering: 0.0 to 1.0 how much, calm: true to take away single pixels), by_itself: true to make the images again whenever the object changes)."},
            "make": {"type": "boolean", "description": "Take the pictures now. True if left out."},
            "replace": {"type": "boolean", "description": "Also replace images of the same name that the recipe did not make, or that somebody painted on. Only if the user agrees."}
        }, "required": ["sprite"]"#,
        run: sprites::set,
    },
    Tool {
        name: "sprite_make",
        about: "Takes the pictures of a sprite again, for example after its model or prefab changed. Without a name, does it for all sprites whose images are not up to date.",
        input: r#""properties": {
            "sprite": {"type": "string"},
            "replace": {"type": "boolean", "description": "Also replace images that somebody painted on. Only if the user agrees."}
        }"#,
        run: sprites::make,
    },
    Tool {
        name: "animation_get",
        about: "Without an object, lists the animations of the project's models and how long they are. With an object, says which animations it has, which one it starts with in the game, and which one the editor shows right now. Also for sprites with pictures in rows.",
        input: r#""properties": {"object": OBJECT}"#,
        run: animation::get,
    },
    Tool {
        name: "animation_play",
        about: "Plays one animation of an object in the scene view, to look at it with view_picture. This only shows it: the scene stays as it is, unless `keep` is true. Without `clip`, the object shows again what the scene says.",
        input: r#""properties": {
            "object": OBJECT,
            "clip": {"type": "string", "description": "The name of the animation, such as Run. animation_get lists them."},
            "speed": {"type": "number", "description": "1 is normal, 0.25 is slow enough to catch a moment in a picture."},
            "looping": {"type": "boolean", "description": "Repeats. True if left out."},
            "at": {"type": "number", "description": "Stops at this moment, in seconds from the start of the animation, so a picture shows exactly this pose. animation_get lists the lengths. Not together with `speed`, `looping` or `keep`."},
            "keep": {"type": "boolean", "description": "Also make it the animation the object starts with in the game. One step of undo."}
        }, "required": ["object"]"#,
        run: animation::play,
    },
    Tool {
        name: "material_get",
        about: "Without a name, lists the materials of the project and the built-in ones. With a name, shows that material as it is written in its file, what its numbered settings mean, and for one with a shader file the values and images that the file offers, and what is wrong with the file.",
        input: r#""properties": {"material": {"type": "string"}}"#,
        run: material_get,
    },
    Tool {
        name: "material_set",
        about: "Changes a material, or makes a new one. Only the fields that are given change. Colors are linear, not sRGB. Built-in materials cannot be changed: make a copy with `from`. For a surface with code of its own, write a file such as shaders/glass.wgsl into the project (see the real-engine skill) and name it: (shader: Some(\"shaders/glass.wgsl\"), values: {\"fill\": 0.5, \"tint\": (0.8, 0.1, 0.1, 1.0)}, images: {\"dirt\": \"images/dirt.png\"}). Values and images that are not named stay as they are, and the answer tells mistakes in the file. Give a material to an object with object_change and the component MeshRenderer, field material.",
        input: r#""properties": {
            "material": {"type": "string", "description": "Such as materials/rock.material.ron, or just rock."},
            "from": {"type": "string", "description": "For a new material: the material to copy, such as water, grass, \"snow and ice\", toon or one of the project's."},
            "change": {"type": "string", "description": "As in a material file, for example (color: (0.8, 0.2, 0.1, 1.0), params: (0.4, 1.0, 0.0, 0.0))."}
        }, "required": ["material"]"#,
        run: material_set,
    },
    Tool {
        name: "environment_get",
        about: "Shows the scene's sky, clouds and stars, light from the sky, fog, shadows, ambient occlusion, reflections and the look of the finished picture.",
        input: r#""properties": {}"#,
        run: environment_get,
    },
    Tool {
        name: "environment_set",
        about: "Changes the scene's sky, fog, shadows and look. Only the fields that are given change, also inside `look` and `skybox`. For a whole sky with its light, use sky_set.",
        input: r#""properties": {"change": {"type": "string", "description": "As shown by environment_get, for example (fog_density: 0.01, look: (bloom: 0.4, saturation: 1.2))."}}, "required": ["change"]"#,
        run: environment_set,
    },
    Tool {
        name: "sky_set",
        about: "Gives the scene a ready-made sky with clouds, stars or northern lights, and the scene's sun the color, strength and height that belong to it. Adjust it with environment_set, field `skybox`, where a panorama image of the project can be set too.",
        input: r#""properties": {"sky": {"enum": ["Clear", "Fair", "Overcast", "Storm", "Golden hour", "Sunset", "Night", "Aurora", "Candy"]}}, "required": ["sky"]"#,
        run: sky_set,
    },
    Tool {
        name: "view_look",
        about: "Moves the camera of the scene view, which is the editor's own and not the game's. Looks at an object or a point, from a direction and a distance. Says when something stands in between, such as a tree in front of the camera, and from where the view is free.",
        input: r#""properties": {
            "object": OBJECT,
            "target": {"description": "A point to look at: x, y, z.", "type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
            "distance": {"type": "number", "description": "How far away from the point, in meters."},
            "yaw": {"type": "number", "description": "Degrees. 0 looks along -Z, 90 along -X, 180 along +Z."},
            "pitch": {"type": "number", "description": "Degrees. -90 looks straight down, 0 level."}
        }"#,
        run: view_look,
    },
    Tool {
        name: "view_picture",
        about: "Takes a picture and returns it. `scene` is the scene view with the editor's camera, `game` is what the game's camera shows with the interface, and `window` is the whole editor as the user sees it. Look at the result after every change that can be seen.",
        input: r#""properties": {
            "view": {"enum": ["scene", "game", "window"]},
            "width": {"type": "integer"},
            "height": {"type": "integer"}
        }, "required": ["view"]"#,
        run: view_picture,
    },
    Tool {
        name: "game_start",
        about: "Starts the game inside the editor, from the open scene. The scene cannot be changed while it runs.",
        input: r#""properties": {}"#,
        run: game_start,
    },
    Tool {
        name: "game_stop",
        about: "Stops the game. The scene is as it was before.",
        input: r#""properties": {}"#,
        run: game_stop,
    },
    Tool {
        name: "game_status",
        about: "Says whether the game runs, for how long, and which texts its interface shows right now, such as a score. Also how fast it is: pictures a second, the longest one, the time for scripts and physics, draw calls, triangles and memory of the graphics card. Look at that after adding much to a game.",
        input: r#""properties": {}"#,
        run: game_status,
    },
    Tool {
        name: "quality_set",
        about: "Shows the scene and the running game as a weaker or stronger computer would, and lists every part of the picture with its choices. Changes nothing without arguments. Use it to see whether a level still looks right on low, and how fast it is there. It is a setting of the editor and not saved with the project: players choose their own, with a script and quality.set.",
        input: r#""properties": {
            "level": {"type": "string", "enum": ["lowest", "low", "medium", "high", "ultra"]},
            "auto": {"type": "boolean", "description": "Whether the picture gets cheaper by itself while a game is slow. Turn it off to measure."},
            "parts": {"type": "object", "additionalProperties": {"type": "string"}, "description": "Parts that do not go with the level, for example {\"shadows\": \"low\", \"soft edges\": \"off\"}. \"auto\" lets a part go with the level again."},
            "textures": {"type": "string", "enum": ["auto", "full", "half", "quarter"], "description": "How large images on models are."}
        }"#,
        run: speed::quality_set,
    },
    Tool {
        name: "game_input",
        about: "Holds keys down in the running game for a while and answers when they are released. Use it to try the game: walk, jump, shoot. Keys have the names scripts use: letters, digits, left, right, up, down, space, enter, escape, shift, ctrl. Menus work with keys too: the first arrow or enter only chooses a button, the next enter presses it.",
        input: r#""properties": {
            "keys": {"type": "array", "items": {"type": "string"}, "minItems": 1},
            "seconds": {"type": "number", "description": "0.25 if left out, 10 at most."}
        }, "required": ["keys"]"#,
        run: game_input,
    },
    Tool {
        name: "game_click",
        about: "Clicks in the running game with the left mouse button: on a part of its interface, such as a button, or at a point. game_status lists the texts that are on screen.",
        input: r#""properties": {
            "button": {"description": "The text on a part of the interface, such as Play, or its name or number in the scene.", "type": ["string", "integer"]},
            "at": {"description": "Instead: a point of the game's picture in pixels, x from the left and y from the top.", "type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2},
            "seconds": {"type": "number", "description": "How long the button stays down. 0.1 if left out. Longer drags a slider."}
        }"#,
        run: game_click,
    },
    Tool {
        name: "console_read",
        about: "Shows the newest messages of the editor's console: problems in scenes and scripts, and what scripts print.",
        input: r#""properties": {
            "count": {"type": "integer", "description": "40 if left out."},
            "level": {"enum": ["all", "warnings", "errors"]},
            "clear": {"type": "boolean", "description": "Empty the console afterwards."},
            "libraries": {"type": "boolean", "description": "Also show warnings of graphics and sound libraries. They are left out otherwise, because drivers write many that say nothing about the game."}
        }"#,
        run: console_read,
    },
    Tool {
        name: "edit_undo",
        about: "Takes back the last changes of the scene. Each tool call that changed it is one step.",
        input: r#""properties": {"steps": {"type": "integer"}}"#,
        run: edit_undo,
    },
    Tool {
        name: "edit_redo",
        about: "Does again what was taken back.",
        input: r#""properties": {"steps": {"type": "integer"}}"#,
        run: edit_redo,
    },
    Tool {
        name: "say",
        about: "Shows a short line in the editor's bar, to tell the user what is being done.",
        input: r#""properties": {"text": {"type": "string"}}, "required": ["text"]"#,
        run: say,
    },
];

/// The tools as an MCP server lists them.
pub fn list() -> Value {
    let tools = TOOLS.iter().map(|tool| {
        let input = tool
            .input
            .replace("OBJECT", OBJECT)
            .replace("SPEC", SPEC)
            .replace("UNSAVED", UNSAVED)
            .replace("THEMES", &json!(real_ui::THEMES).to_string())
            .replace("SCREEN", SCREEN);
        let schema: Value = serde_json::from_str(&format!(r#"{{"type": "object", {input}}}"#))
            .unwrap_or_else(|error| panic!("the arguments of {}: {error}", tool.name));
        json!({ "name": tool.name, "description": tool.about, "inputSchema": schema })
    });
    tools.collect()
}

/// Runs a tool. Everything it changes in the scene is one step of undo.
pub fn call(editor: &mut Editor, state: &mut State, name: &str, arguments: &Value) -> Answer {
    let tool = TOOLS.iter().find(|tool| tool.name == name);
    let tool = tool.ok_or_else(|| format!("There is no tool named `{name}`."))?;
    let mut context = Context { editor, state };
    let answer = (tool.run)(&mut context, arguments);
    if let Some(workspace) = &mut context.editor.workspace {
        workspace.commit();
    }
    answer
}

// -------------------------------------------------------------------- helpers

pub(super) fn done(text: impl Into<String>) -> Answer {
    Ok(Outcome::Done(text.into()))
}

impl Context<'_> {
    pub(super) fn workspace(&mut self) -> Result<&mut Workspace, String> {
        self.editor.workspace.as_mut().ok_or_else(|| {
            "No project is open, the editor shows its hub. Call project_open or project_create."
                .into()
        })
    }

    /// The workspace, if the scene can be changed right now.
    pub(super) fn editing(&mut self) -> Result<&mut Workspace, String> {
        let workspace = self.workspace()?;
        if workspace.play.is_some() {
            return Err("The game is running. Call game_stop before changing the scene.".into());
        }
        if let Some(dialog) = question(workspace) {
            return Err(format!(
                "The editor asks the user something first: {}. Ask them to answer it.",
                dialog_name(dialog)
            ));
        }
        Ok(workspace)
    }

    /// Like [`Self::editing`], for what only a scene has.
    fn in_scene(&mut self) -> Result<&mut Workspace, String> {
        let workspace = self.editing()?;
        if let Some(open) = workspace.prefab() {
            return Err(format!(
                "Only a scene has this, and the prefab {} is being edited. Call prefab_close first.",
                open.name
            ));
        }
        Ok(workspace)
    }
}

/// Refuses to remove, copy or move the object that a prefab is.
fn spare_root(workspace: &Workspace, ids: &[Id]) -> Result<(), String> {
    match ids.iter().find(|&&id| workspace.is_root(id)) {
        Some(&id) => Err(format!(
            "Nothing was changed. {} is the prefab itself, which has to stay one object at the \
             top. Change its components, or the objects inside it.",
            label(workspace, id)
        )),
        None => Ok(()),
    }
}

/// The window that waits for the user. One that only shows how a model grows
/// that the assistant was asked for is in nobody's way.
fn question(workspace: &Workspace) -> Option<&Dialog> {
    let only_shows = |dialog: &&Dialog| {
        matches!(dialog, Dialog::NewModel) && workspace.new_model.asked.is_some()
    };
    workspace
        .dialog
        .as_ref()
        .filter(|dialog| !only_shows(dialog))
}

fn dialog_name(dialog: &Dialog) -> &'static str {
    match dialog {
        Dialog::Unsaved(_) => "whether to save the changes",
        Dialog::NewScene(_) => "the name of a new scene",
        Dialog::NewScript(..) => "the name of a new script",
        Dialog::NewShader(..) => "the name of a new shader",
        Dialog::Recover(_) => "whether to bring back unsaved work from the last time",
        Dialog::Export => "what to export the game for",
        Dialog::Exported(_) => "what the export wrote",
        Dialog::Worlds => "the window for worlds made from text",
        Dialog::Tileset(_) => "what the tiles of an image do",
        Dialog::NewModel => "the window for a new model",
        Dialog::Sprite => "the window for sprites made from objects",
        Dialog::CleanUp(_) => "how to clean up a model",
    }
}

pub(super) fn text<'a>(arguments: &'a Value, name: &str) -> Option<&'a str> {
    arguments.get(name).and_then(Value::as_str)
}

pub(super) fn need<'a>(arguments: &'a Value, name: &str) -> Result<&'a str, String> {
    text(arguments, name).ok_or_else(|| format!("`{name}` is missing."))
}

pub(super) fn number(arguments: &Value, name: &str) -> Option<f32> {
    arguments
        .get(name)
        .and_then(Value::as_f64)
        .map(|n| n as f32)
}

pub(super) fn whole(arguments: &Value, name: &str) -> Option<u32> {
    arguments
        .get(name)
        .and_then(Value::as_u64)
        .map(|n| n as u32)
}

pub(super) fn vector(arguments: &Value, name: &str) -> Result<Option<Vec3>, String> {
    let Some(value) = arguments.get(name).filter(|value| !value.is_null()) else {
        return Ok(None);
    };
    let numbers: Option<Vec<f32>> = value.as_array().and_then(|list| {
        let numbers = list.iter().map(|n| n.as_f64().map(|n| n as f32));
        numbers.collect()
    });
    match numbers.as_deref() {
        Some([x, y, z]) => Ok(Some(Vec3::new(*x, *y, *z))),
        _ => Err(format!("`{name}` must be three numbers: [x, y, z].")),
    }
}

/// A number without needless digits.
pub(super) fn short(number: f32) -> String {
    let rounded = (number * 100.0).round() / 100.0;
    // Not "-0".
    format!("{}", if rounded == 0.0 { 0.0 } else { rounded })
}

pub(super) fn place_text(place: Vec3) -> String {
    format!(
        "({}, {}, {})",
        short(place.x),
        short(place.y),
        short(place.z)
    )
}

pub(super) fn label(workspace: &Workspace, id: Id) -> String {
    let name = workspace.document.get(id).map(|node| node.name.clone());
    match name.filter(|name| !name.is_empty()) {
        Some(name) => format!("{id} {name}"),
        None => format!("{id} (no name)"),
    }
}

/// The object a tool was given, as a number or a name.
pub(super) fn find(workspace: &Workspace, value: &Value) -> Result<Id, String> {
    let document = &workspace.document;
    let as_number = value
        .as_u64()
        .or_else(|| value.as_str().and_then(|text| text.trim().parse().ok()));
    if let Some(id) = as_number {
        if document.get(id).is_some() {
            return Ok(id);
        }
    }
    let Some(name) = value.as_str() else {
        return Err(format!(
            "There is no object {value}. scene_objects lists the objects with their numbers."
        ));
    };
    let named = |id: &&Id| document.get(**id).is_some_and(|node| node.name == name);
    let found: Vec<Id> = document.ids().iter().filter(named).copied().collect();
    match found[..] {
        [id] => Ok(id),
        [] => Err(format!(
            "There is no object named `{name}`. scene_objects lists the objects."
        )),
        _ => Err(format!(
            "{} objects are named `{name}`: {}. Use the number.",
            found.len(),
            found
                .iter()
                .map(Id::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

pub(super) fn find_all(workspace: &Workspace, arguments: &Value) -> Result<Vec<Id>, String> {
    let list = arguments.get("objects").and_then(Value::as_array);
    let list = list.ok_or("`objects` must be a list of numbers or names.")?;
    list.iter().map(|value| find(workspace, value)).collect()
}

fn degrees(rotation: Quat) -> Vec3 {
    let (y, x, z) = rotation.to_euler(EulerRot::YXZ);
    Vec3::new(x.to_degrees(), y.to_degrees(), z.to_degrees())
}

fn from_degrees(angles: Vec3) -> Quat {
    Quat::from_euler(
        EulerRot::YXZ,
        angles.y.to_radians(),
        angles.x.to_radians(),
        angles.z.to_radians(),
    )
}

/// What to do before leaving a scene that has unsaved changes, and the
/// prefabs that are open on top of it.
fn leave(workspace: &mut Workspace, arguments: &Value) -> Result<(), String> {
    if !workspace.is_any_changed() {
        return Ok(());
    }
    if workspace.prefab().is_some() && text(arguments, "unsaved").is_some() {
        let save = text(arguments, "unsaved") == Some("save");
        while workspace.prefab().is_some() {
            if save && workspace.is_changed() && !workspace.save() {
                return Err("The prefab could not be saved, see console_read.".into());
            }
            workspace.close_prefab();
        }
        return leave(workspace, arguments);
    }
    match text(arguments, "unsaved") {
        Some("save") if workspace.save() => Ok(()),
        Some("save") => Err("The scene could not be saved, see console_read.".into()),
        Some("discard") => {
            // Or the next start offers to bring back what was just thrown away.
            workspace.forget_recovery();
            Ok(())
        }
        _ => Err(format!(
            "{} has unsaved changes. Say what to do with them: unsaved \"save\" or \"discard\".",
            workspace.open_names().join(" or ")
        )),
    }
}

/// A number with its word, in the singular where there is one.
pub(super) fn counted(number: usize, word: &str) -> String {
    let many = if number == 1 { "" } else { "s" };
    format!("{number} {word}{many}")
}

// --------------------------------------------------------- editor and project

fn status(context: &mut Context, _: &Value) -> Answer {
    let version = env!("CARGO_PKG_VERSION");
    let Some(workspace) = &mut context.editor.workspace else {
        let mut text =
            format!("A Real Engine {version}. No project is open, the editor shows its hub.");
        if let Some(problem) = &context.editor.hub.problem {
            let _ = write!(text, "\nThe hub says: {problem}");
        }
        if let Some(news) = context.editor.hub.updates.borrow().for_assistant() {
            let _ = write!(text, "\n{news}");
        }
        text += "\nCall project_open with a folder, or project_create to make a new project.";
        return done(text);
    };
    let settings = &workspace.project.settings;
    let mut text = format!("A Real Engine {version}\n");
    let _ = writeln!(
        text,
        "Project: {} in {}",
        settings.name,
        workspace.project.folder.display()
    );
    let _ = writeln!(
        text,
        "Made for: {}",
        if settings.two_d { "2D" } else { "3D" }
    );
    let changed = if workspace.is_changed() {
        ", with unsaved changes"
    } else {
        ""
    };
    let count = workspace.document.ids().len();
    match workspace.prefab() {
        Some(open) => {
            let mut waiting = workspace.open_names();
            waiting.pop();
            let _ = writeln!(
                text,
                "Editing the prefab {} with {count} objects{changed}. prefab_close goes back. \
                 Waiting below it: {}",
                open.name,
                waiting.join(", ")
            );
        }
        None => {
            let name = &workspace.scene_name;
            let _ = writeln!(text, "Scene: {name} with {count} objects{changed}");
        }
    }
    let game = match &workspace.play {
        Some(play) if play.paused => "paused",
        Some(_) => "running",
        None => "not running",
    };
    let _ = writeln!(text, "Game: {game}");
    if let Some(news) = workspace.updates.borrow().for_assistant() {
        let _ = writeln!(text, "{news}");
    }
    let selection: Vec<String> = workspace
        .selection
        .iter()
        .map(|&id| label(workspace, id))
        .collect();
    if !selection.is_empty() {
        let _ = writeln!(text, "Selected: {}", selection.join(", "));
    }
    if let Some(material) = &workspace.material {
        let _ = writeln!(text, "The inspector shows the material {material}");
    }
    if let Some(dialog) = question(workspace) {
        let _ = writeln!(text, "The editor asks the user: {}", dialog_name(dialog));
    }
    if let Some(speed) = super::frames_per_second() {
        let _ = writeln!(text, "Drawing: {} pictures a second", speed.round());
    }
    done(text)
}

fn editor_close(context: &mut Context, arguments: &Value) -> Answer {
    if let Some(workspace) = &mut context.editor.workspace {
        leave(workspace, arguments)?;
        workspace.stop();
    }
    context.editor.quit = true;
    done("The editor closes.")
}

fn project_open(context: &mut Context, arguments: &Value) -> Answer {
    let folder = Path::new(need(arguments, "folder")?).to_path_buf();
    if let Some(workspace) = &mut context.editor.workspace {
        leave(workspace, arguments)?;
    }
    context.editor.open(&folder);
    opened(context, &folder)
}

/// Says what was opened, or why not.
fn opened(context: &mut Context, folder: &Path) -> Answer {
    let shows = context
        .editor
        .workspace
        .as_ref()
        .is_some_and(|workspace| real_mcp::same_folder(&workspace.project.folder, folder));
    if !shows {
        let problem = context.editor.hub.problem.clone();
        return Err(problem.unwrap_or_else(|| "The project could not be opened.".into()));
    }
    let workspace = context.workspace()?;
    let count = workspace.document.ids().len();
    done(format!(
        "Opened {} with the scene {} and {count} objects.",
        workspace.project.settings.name, workspace.scene_name
    ))
}

fn choice<T: Copy>(wanted: &str, all: &[T], name: fn(T) -> &'static str) -> Result<T, String> {
    let same = |one: &&T| name(**one).eq_ignore_ascii_case(wanted);
    all.iter().find(same).copied().ok_or_else(|| {
        let names: Vec<&str> = all.iter().map(|one| name(*one)).collect();
        format!("`{wanted}` is not one of: {}.", names.join(", "))
    })
}

fn project_create(context: &mut Context, arguments: &Value) -> Answer {
    let folder = Path::new(need(arguments, "folder")?).to_path_buf();
    let kind = choice(need(arguments, "kind")?, &Kind::ALL, Kind::label)?;
    let game = choice(need(arguments, "game")?, &Game::ALL, Game::label)?;
    let folder_name = folder
        .file_name()
        .map(|name| name.to_string_lossy().into_owned());
    let name = text(arguments, "name").map(String::from).or(folder_name);
    let mut recipe = Recipe::new(&name.unwrap_or_else(|| "My game".into()), kind, game);
    if let Some(camera) = text(arguments, "camera") {
        recipe.camera = Some(choice(camera, &Camera::ALL, Camera::label)?);
    }
    // First person has no angle, and what the game starts with follows the rest.
    recipe.default_camera = None;
    if recipe.camera == Some(Camera::FirstPerson) {
        recipe.angle = None;
    }
    if let Some(camera) = text(arguments, "default_camera") {
        if recipe.camera != Some(Camera::Both) {
            return Err("Only a game with both cameras has a default_camera.".into());
        }
        recipe.default_camera = Some(choice(camera, &Camera::ONES, Camera::label)?);
    }
    if let Some(angle) = text(arguments, "angle") {
        recipe.angle = Some(choice(angle, &Angle::ALL, Angle::label)?);
    }
    if let Some(language) = text(arguments, "scripts") {
        recipe.language = choice(language, &Language::ALL, Language::label)?;
    }
    if let Some(platforms) = arguments.get("platforms").and_then(Value::as_array) {
        recipe.platforms.clear();
        for platform in platforms {
            let wanted = platform.as_str().unwrap_or_default();
            recipe
                .platforms
                .push(choice(wanted, &PLATFORMS, platform_label)?);
        }
    }
    if let Some(problem) = recipe.language_problem(recipe.language) {
        // Lua is what nobody asked for, and an empty project just has none.
        if text(arguments, "scripts").is_some() {
            return Err(problem.into());
        }
    }
    recipe.settle_default();
    if recipe.problem().is_some() {
        let cameras: Vec<&str> = recipe.cameras().into_iter().map(Camera::label).collect();
        let mut fitting = recipe.clone();
        fitting.camera = fitting
            .camera
            .filter(|camera| recipe.cameras().contains(camera));
        fitting.settle();
        let angles: Vec<&str> = fitting.angles().into_iter().map(Angle::label).collect();
        let list = |names: Vec<&str>| match names.is_empty() {
            true => "none to choose".to_string(),
            false => names.join(", "),
        };
        return Err(format!(
            "This camera and angle do not fit a {} {} game. Cameras: {}. Angles: {}.",
            kind.label(),
            game.label(),
            list(cameras),
            list(angles)
        ));
    }
    if let Some(workspace) = &mut context.editor.workspace {
        leave(workspace, arguments)?;
    }
    context.editor.create(&folder, &recipe);
    opened(context, &folder).map(|outcome| match outcome {
        Outcome::Done(text) => Outcome::Done(format!(
            "Made the project in {}. {text} Call game_start to play it.",
            folder.display()
        )),
        other => other,
    })
}

fn kind_name(kind: AssetKind) -> &'static str {
    match kind {
        AssetKind::Scene => "scene",
        AssetKind::Prefab => "prefab",
        AssetKind::Material => "material",
        AssetKind::Image => "image",
        AssetKind::Model => "model",
        AssetKind::Sound => "sound",
        AssetKind::Script => "script",
        AssetKind::Shader => "shader",
        AssetKind::Font => "font",
        AssetKind::Terrain => "ground",
        AssetKind::Tilemap => "tilemap",
        AssetKind::Tileset => "tileset",
        AssetKind::Sprite => "sprite",
    }
}

fn project_files(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    workspace.refresh();
    workspace.collect_names();
    let wanted = text(arguments, "kind");
    let mut text = String::new();
    let mut last = None;
    for (kind, name) in &workspace.assets {
        if wanted.is_some_and(|wanted| wanted != kind_name(*kind)) {
            continue;
        }
        if last != Some(*kind) {
            let _ = writeln!(text, "{}s:", kind_name(*kind));
            last = Some(*kind);
        }
        let _ = writeln!(text, "  {name}");
    }
    if text.is_empty() {
        text = "The project has no such files yet.".into();
    }
    done(text)
}

fn project_export(context: &mut Context, arguments: &Value) -> Answer {
    let folder = Path::new(need(arguments, "folder")?);
    let target = match text(arguments, "target") {
        Some(name) => Target::from_name(name)
            .ok_or_else(|| format!("There is no target {name}. Use windows or web."))?,
        None => Target::Windows,
    };
    let export = context.workspace()?.export_to(target, folder)?;
    done(export.summary())
}

/// How long the editor waits for a world before it answers anyway.
const WORLD_WAIT: Duration = Duration::from_secs(30);

fn world_build(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.in_scene()?;
    let name = need(arguments, "name")?;
    if !crate::via::is_installed() {
        return Err(
            "Via is not installed. Ask the user to install it: File, Worlds, Download and install."
                .into(),
        );
    }
    let busy = workspace.worlds.work().is_some();
    if !busy {
        let text = text(arguments, "text");
        if text.is_some() || !workspace.world_file(name).exists() {
            workspace.write_world(name, text)?;
        }
        workspace.build_world(name)?;
    }
    workspace.wait_for_worlds(WORLD_WAIT);
    match workspace.worlds.news.clone() {
        _ if workspace.worlds.work().is_some() => {
            done("The world is still being built. Call world_build again in a while to see how it ended.")
        }
        Some(Ok(text)) => done(text),
        Some(Err(problem)) => Err(problem),
        None => done("Nothing was built."),
    }
}

fn project_setup(context: &mut Context, _: &Value) -> Answer {
    let workspace = context.workspace()?;
    let written = super::set_up(&workspace.project.folder)?;
    done(written.summary())
}

fn catalog(context: &mut Context, _: &Value) -> Answer {
    let workspace = context.workspace()?;
    workspace.collect_names();
    let mut text = String::from("Kinds of objects, for objects_create:\n");
    let mut groups: Vec<(&str, Vec<&str>)> = Vec::new();
    for template in TEMPLATES {
        match groups
            .iter_mut()
            .find(|(group, _)| *group == template.group)
        {
            Some((_, names)) => names.push(template.name),
            None => groups.push((template.group, vec![template.name])),
        }
    }
    for (group, names) in groups {
        let group = match group {
            "" => "Other",
            objects::GROUND => "Ground, made with terrain_make",
            "2D" => "2D (the Tilemap with tilemap_make)",
            objects::WALKING => "Figures that find their way (also nav_agent and nav_link)",
            objects::MELTING => "Melting (the weapons with melt_weapon)",
            group => group,
        };
        let _ = writeln!(text, "  {group}: {}", names.join(", "));
    }
    text += "Interface parts, for objects_create as `part`:\n";
    for group in crate::parts::groups() {
        let own = real_runtime::parts().iter();
        let names = own.filter(|part| part.group == group);
        let names: Vec<String> = names
            .map(|part| format!("{} ({})", part.name, part.about))
            .collect();
        let _ = writeln!(text, "  {group}: {}", names.join("; "));
    }
    let effects: Vec<&str> = real_particles::presets::ALL
        .iter()
        .map(|(name, _)| *name)
        .collect();
    let _ = writeln!(text, "Particle effects: {}", effects.join(", "));
    let names = &workspace.names;
    let _ = writeln!(text, "Meshes: {}", names.meshes.join(", "));
    let _ = writeln!(text, "Materials: {}", names.materials.join(", "));
    let registry = workspace.registry();
    let components: Vec<&str> = registry.names().collect();
    let _ = writeln!(text, "Components: {}", components.join(", "));
    text += "component_describe shows the fields of a component.";
    done(text)
}

fn component_describe(context: &mut Context, arguments: &Value) -> Answer {
    let name = need(arguments, "name")?;
    let registry = context.workspace()?.registry();
    let usual = registry.close(name, &Tree::Default)?;
    let mut text = format!("{name}: {}\n", usual.get_ron());
    if let Ok((_, choices)) = registry.open(name, &usual) {
        for (kind, all) in choices {
            let _ = writeln!(text, "Choices of {kind}: {}", all.join(", "));
        }
    }
    done(text)
}

// --------------------------------------------------------------------- scenes

fn scene_file(workspace: &Workspace, wanted: &str) -> Result<String, String> {
    let scenes = workspace
        .assets
        .iter()
        .filter(|asset| asset.0 == AssetKind::Scene);
    let names: Vec<&String> = scenes.map(|(_, name)| name).collect();
    let fits =
        |name: &&&String| name.as_str() == wanted || file_label(name).eq_ignore_ascii_case(wanted);
    names
        .iter()
        .find(fits)
        .map(|name| name.to_string())
        .ok_or_else(|| {
            let known: Vec<&str> = names.iter().map(|name| name.as_str()).collect();
            format!(
                "There is no scene `{wanted}`. The project has: {}.",
                known.join(", ")
            )
        })
}

fn scene_open(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    workspace.refresh();
    let name = scene_file(workspace, need(arguments, "scene")?)?;
    leave(workspace, arguments)?;
    workspace.go_now(Next::Scene(name.clone()));
    if workspace.scene_name != name {
        return Err(format!("{name} could not be read, see console_read."));
    }
    done(format!(
        "Opened {name} with {} objects.",
        workspace.document.ids().len()
    ))
}

fn scene_new(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let name = need(arguments, "name")?;
    let simple = |letter: char| letter.is_alphanumeric() || " -_".contains(letter);
    if name.is_empty() || !name.chars().all(simple) {
        return Err("A scene's name can have letters, digits, spaces, - and _.".into());
    }
    leave(workspace, arguments)?;
    workspace.go_now(Next::NewScene(name.into()));
    done(format!("Made and opened {}.", workspace.scene_name))
}

fn scene_save(context: &mut Context, _: &Value) -> Answer {
    let workspace = context.workspace()?;
    if workspace.play.is_some() {
        return Err("The game is running. Call game_stop first.".into());
    }
    match workspace.save() {
        true if workspace.prefab().is_some() => done(format!(
            "Saved the prefab {}. It is still open. prefab_close goes back to the scene.",
            workspace.open_name()
        )),
        true => done(format!("Saved {}.", workspace.scene_name)),
        false => Err("Could not save, see console_read.".into()),
    }
}

pub(super) fn line_of(workspace: &Workspace, id: Id, node: &Node) -> String {
    let mut line = label(workspace, id);
    if let Some(prefab) = &node.prefab {
        let _ = write!(line, "  from {prefab}");
    }
    let parts: Vec<&str> = node
        .components
        .keys()
        .map(String::as_str)
        .filter(|name| *name != "Transform")
        .collect();
    if !parts.is_empty() {
        let _ = write!(line, "  [{}]", parts.join(", "));
    }
    if !crate::interface::is_interface(node) {
        if let Some(transform) = node.transform() {
            let _ = write!(line, "  at {}", place_text(transform.translation));
        }
    }
    line
}

fn scene_objects(context: &mut Context, arguments: &Value) -> Answer {
    const MOST: usize = 400;
    let workspace = context.workspace()?;
    let top = match arguments.get("under").filter(|value| !value.is_null()) {
        Some(value) => Some(find(workspace, value)?),
        None => None,
    };
    let filter = text(arguments, "filter").map(str::to_lowercase);
    let document = &workspace.document;
    let tree = document.tree();
    let mut lines = Vec::new();
    let mut open: Vec<(Id, usize)> = match top {
        Some(id) => vec![(id, 0)],
        None => tree
            .get(&None)
            .into_iter()
            .flatten()
            .rev()
            .map(|&id| (id, 0))
            .collect(),
    };
    let mut total = 0;
    while let Some((id, depth)) = open.pop() {
        let Some(node) = document.get(id) else {
            continue;
        };
        let children = tree.get(&Some(id)).into_iter().flatten();
        open.extend(children.rev().map(|&child| (child, depth + 1)));
        if filter
            .as_ref()
            .is_some_and(|filter| !node.name.to_lowercase().contains(filter))
        {
            continue;
        }
        total += 1;
        if lines.len() < MOST {
            let indent = if filter.is_some() { 0 } else { depth };
            lines.push(format!(
                "{}{}",
                "  ".repeat(indent),
                line_of(workspace, id, node)
            ));
        }
    }
    let mut text = format!("{}: {total} objects", workspace.open_name());
    text += match (&filter, top) {
        (Some(_), _) => " with that name\n",
        (None, Some(_)) => " there\n",
        _ => "\n",
    };
    text += &lines.join("\n");
    if total > lines.len() {
        let _ = write!(
            text,
            "\n… and {} more. Use filter or under.",
            total - lines.len()
        );
    }
    done(text)
}

fn object_get(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let id = find(workspace, arguments.get("object").unwrap_or(&Value::Null))?;
    let node = workspace.document.get(id).cloned().ok_or("it is gone")?;
    let mut text = label(workspace, id) + "\n";
    match node.parent {
        Some(parent) => {
            let _ = writeln!(text, "Inside: {}", label(workspace, parent));
        }
        None => text += "Inside: nothing, it is at the top level\n",
    }
    if let Some(prefab) = &node.prefab {
        let _ = writeln!(text, "Made from: {prefab}");
    }
    if !crate::interface::is_interface(&node) {
        if let Some(transform) = node.transform() {
            let world = workspace.document.world_matrix(id);
            let _ = writeln!(
                text,
                "Position {}, rotation in degrees {}, scale {}, place in the world {}",
                place_text(transform.translation),
                place_text(degrees(transform.rotation)),
                place_text(transform.scale),
                place_text(world.w_axis.truncate()),
            );
        }
    }
    if let Some(play) = &workspace.play {
        let entity = play.live.entity(id);
        let place = entity.and_then(|entity| play.live.app.world.get::<GlobalTransform>(entity));
        match place {
            Some(place) => {
                let _ = writeln!(
                    text,
                    "In the running game: at {}",
                    place_text(place.translation())
                );
            }
            None => text += "In the running game: it is gone\n",
        }
    }
    text += "Components:\n";
    for (name, value) in &node.components {
        let _ = writeln!(text, "  {name}: {}", value.get_ron());
    }
    if node.components.is_empty() {
        text += "  none\n";
    }
    let inside = workspace
        .document
        .tree()
        .remove(&Some(id))
        .unwrap_or_default();
    if !inside.is_empty() {
        let names: Vec<String> = inside.iter().map(|&id| label(workspace, id)).collect();
        let _ = writeln!(text, "Inside it: {}", names.join(", "));
    }
    done(text)
}

// -------------------------------------------------------------------- objects

pub(super) fn set_component(
    workspace: &mut Workspace,
    id: Id,
    name: &str,
    change: &str,
) -> Result<(), String> {
    let registry = workspace.registry();
    let node = workspace.document.get(id).ok_or("the object is gone")?;
    let old = node
        .components
        .get(name)
        .map(|text| text.get_ron().to_string());
    let text = match &old {
        Some(old) => merge(old, change),
        None => change.trim().to_string(),
    };
    let problem = |error: String| format!("{name}: {error}. component_describe shows its fields.");
    let raw = RawValue::from_ron(&text).map_err(|error| problem(error.to_string()))?;
    let (value, _) = registry.open(name, raw).map_err(problem)?;
    let written = registry.close(name, &value).map_err(problem)?;
    let missing = unknown(change, written.get_ron());
    if !missing.is_empty() {
        return Err(format!(
            "{name} has no field `{}`. It is written like this: {}",
            missing.join("`, `"),
            written.get_ron()
        ));
    }
    workspace.document.edit(id, |node| {
        node.components.insert(name.into(), written);
    });
    Ok(())
}

/// Applies everything of `spec` except what makes the object.
pub(super) fn apply(workspace: &mut Workspace, id: Id, spec: &Value) -> Result<(), String> {
    if let Some(name) = text(spec, "name") {
        workspace.document.edit(id, |node| node.name = name.into());
    }
    let position = vector(spec, "position")?;
    let rotation = vector(spec, "rotation")?;
    let scale = match spec.get("scale").and_then(Value::as_f64) {
        Some(all) => Some(Vec3::splat(all as f32)),
        None => vector(spec, "scale")?,
    };
    if position.is_some() || rotation.is_some() || scale.is_some() {
        if workspace.is_interface(id) {
            return Err(format!(
                "{} is part of the interface, which has no place in the world. Place it \
                 on the screen with interface_set.",
                label(workspace, id)
            ));
        }
        let node = workspace.document.get(id).ok_or("the object is gone")?;
        let mut transform = node.transform().ok_or("its Transform is damaged")?;
        transform.translation = position.unwrap_or(transform.translation);
        transform.rotation = rotation.map_or(transform.rotation, from_degrees);
        transform.scale = scale.unwrap_or(transform.scale);
        workspace
            .document
            .edit(id, |node| node.set_transform(&transform));
    }
    if let Some(components) = spec.get("components").filter(|value| !value.is_null()) {
        let components: &Map<String, Value> = components
            .as_object()
            .ok_or("`components` must map names to text, such as {\"RigidBody\": \"()\"}.")?;
        for (name, change) in components {
            match change {
                Value::Null => workspace.document.edit(id, |node| {
                    node.components.remove(name);
                }),
                Value::String(change) => set_component(workspace, id, name, change)?,
                _ => {
                    return Err(format!(
                        "{name} must be text as in a scene file, such as \"(mass: 2.0)\", or null."
                    ))
                }
            }
        }
    }
    if let Some(scripts) = spec.get("scripts").and_then(Value::as_array) {
        workspace.refresh();
        for script in scripts {
            let file = script.as_str().unwrap_or_default();
            let known =
                |asset: &(AssetKind, String)| asset.0 == AssetKind::Script && asset.1 == file;
            if !workspace.assets.iter().any(known) {
                return Err(format!(
                    "There is no script `{file}`. Write the file into the project's scripts \
                     folder first. project_files lists the scripts."
                ));
            }
            workspace.add_script(id, file);
        }
    }
    Ok(())
}

fn make(workspace: &mut Workspace, spec: &Value) -> Result<Id, String> {
    let registry = workspace.registry();
    let parent = match spec.get("parent").filter(|value| !value.is_null()) {
        Some(value) => Some(find(workspace, value)?),
        None => None,
    };
    if let Some(part) = text(spec, "part") {
        let id = workspace
            .place_part(part, parent, None)
            .ok_or_else(|| format!("There is no interface part `{part}`. catalog lists them."))?;
        apply(workspace, id, spec)?;
        return Ok(id);
    }
    let node = if let Some(prefab) = text(spec, "prefab") {
        let fits = |asset: &(AssetKind, String)| {
            matches!(asset.0, AssetKind::Prefab | AssetKind::Model) && asset.1 == prefab
        };
        if !workspace.assets.iter().any(fits) {
            workspace.refresh();
        }
        if !workspace.assets.iter().any(fits) {
            return Err(format!(
                "There is no prefab or model `{prefab}`. project_files lists them."
            ));
        }
        if let Some(problem) = workspace.refusal(prefab) {
            return Err(format!("{problem}."));
        }
        Node {
            name: file_label(prefab),
            prefab: Some(prefab.into()),
            ..Default::default()
        }
    } else if let Some(effect) = text(spec, "effect") {
        let two_d = workspace.camera.two_d;
        objects::effect(&registry, effect, two_d)
            .ok_or_else(|| format!("There is no particle effect `{effect}`. See catalog."))?
    } else {
        let kind = text(spec, "kind").unwrap_or("Empty");
        if crate::ground::shape_of(kind).is_some() {
            return Err(format!("{kind} is made with terrain_make."));
        }
        if kind.eq_ignore_ascii_case("Tilemap") {
            return Err("A Tilemap is made with tilemap_make.".into());
        }
        let same = |template: &&objects::Template| template.name.eq_ignore_ascii_case(kind);
        let template = TEMPLATES.iter().find(same).ok_or_else(|| {
            format!("There is no kind of object named `{kind}`. catalog lists the kinds.")
        })?;
        template.node(&registry)
    };
    let id = workspace.place(node, parent);
    // The editor puts new things where its camera looks. An assistant does
    // not see that place, so its objects start at the middle of the scene,
    // or of their parent.
    if !workspace.is_interface(id) {
        workspace.document.edit(id, |node| {
            let mut transform = node.transform().unwrap_or_default();
            transform.translation = Vec3::ZERO;
            node.set_transform(&transform);
        });
    }
    apply(workspace, id, spec)?;
    Ok(id)
}

fn objects_create(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let specs = arguments.get("objects").and_then(Value::as_array);
    let specs = specs.ok_or("`objects` must be a list with one entry per object.")?;
    let before = workspace.document.clone();
    let mut made = Vec::new();
    for spec in specs {
        match make(workspace, spec) {
            Ok(id) => made.push(id),
            Err(problem) => {
                // All or nothing, so that half a level never stays behind.
                workspace.document = before;
                workspace.selection.clear();
                return Err(format!(
                    "Nothing was added. Object {}: {problem}",
                    made.len() + 1
                ));
            }
        }
    }
    workspace.selection = made.clone();
    workspace.material = None;
    let mut text = format!("Added {}:\n", counted(made.len(), "object"));
    for id in made.iter().take(40) {
        if let Some(node) = workspace.document.get(*id) {
            let _ = writeln!(text, "  {}", line_of(workspace, *id, node));
        }
    }
    if made.len() > 40 {
        let _ = writeln!(text, "  … and {} more", made.len() - 40);
    }
    done(text)
}

fn object_change(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let id = find(workspace, arguments.get("object").unwrap_or(&Value::Null))?;
    let before = workspace.document.clone();
    let mut change = || -> Result<(), String> {
        if let Some(parent) = arguments.get("parent").filter(|value| !value.is_null()) {
            let top = parent
                .as_str()
                .is_some_and(|name| name.eq_ignore_ascii_case("none"));
            let parent = if top {
                if workspace.prefab().is_some() {
                    return Err(
                        "Everything in a prefab is inside of its first object, so nothing else \
                         can be at the top level."
                            .into(),
                    );
                }
                None
            } else {
                Some(find(workspace, parent)?)
            };
            if parent.is_some_and(|parent| workspace.document.is_within(parent, &[id])) {
                return Err("An object cannot be inside itself.".into());
            }
            workspace.document.reparent(&[id], parent, None);
        }
        apply(workspace, id, arguments)
    };
    if let Err(problem) = change() {
        workspace.document = before;
        return Err(format!("Nothing was changed. {problem}"));
    }
    workspace.select(id, false);
    let node = workspace.document.get(id).ok_or("it is gone")?;
    done(format!("Changed {}", line_of(workspace, id, node)))
}

fn objects_delete(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let ids = find_all(workspace, arguments)?;
    spare_root(workspace, &ids)?;
    let names: Vec<String> = ids.iter().map(|&id| label(workspace, id)).collect();
    let before = workspace.document.ids().len();
    workspace.document.remove(&ids);
    let gone = before - workspace.document.ids().len();
    let document = &workspace.document;
    workspace.selection.retain(|&id| document.get(id).is_some());
    done(format!(
        "Removed {} with everything inside, {gone} objects in all. edit_undo brings them back.",
        names.join(", ")
    ))
}

fn objects_duplicate(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let ids = find_all(workspace, arguments)?;
    spare_root(workspace, &ids)?;
    let offset = vector(arguments, "offset")?;
    let copies = workspace.document.duplicate(&ids);
    if let Some(offset) = offset {
        for &id in &copies {
            workspace.document.edit(id, |node| {
                if let Some(mut transform) = node.transform() {
                    transform.translation += offset;
                    node.set_transform(&transform);
                }
            });
        }
    }
    workspace.selection = copies.clone();
    let mut text = format!("Made {} copies:\n", copies.len());
    for id in copies {
        if let Some(node) = workspace.document.get(id) {
            let _ = writeln!(text, "  {}", line_of(workspace, id, node));
        }
    }
    done(text)
}

fn objects_select(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let ids = find_all(workspace, arguments)?;
    workspace.selection = ids.clone();
    workspace.material = None;
    let look = arguments
        .get("look")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    if look && !ids.is_empty() {
        workspace.run(Action::Focus);
        if workspace.play.is_none() {
            workspace.show = Some(Tab::Scene);
        }
    }
    let names: Vec<String> = ids.iter().map(|&id| label(workspace, id)).collect();
    let mut text = match names.is_empty() {
        true => "Nothing is selected now.".to_string(),
        false => format!("Selected {}", names.join(", ")),
    };
    if let (true, [id]) = (look, &ids[..]) {
        if let Some(blocked) = sight::check(workspace, Some(*id)) {
            let _ = write!(text, "\n{blocked}");
        }
    }
    done(text)
}

// ------------------------------------------------- materials and environment

fn material_file(workspace: &Workspace, wanted: &str) -> Option<String> {
    let materials = &workspace.document.materials;
    if materials.contains_key(wanted) {
        return Some(wanted.into());
    }
    let named = |name: &&String| file_label(name).eq_ignore_ascii_case(wanted);
    materials.keys().find(named).cloned()
}

/// A material of the project, or one the engine brings.
fn material_like(workspace: &Workspace, name: &str) -> Option<MaterialFile> {
    if let Some(file) = material_file(workspace, name) {
        return workspace
            .document
            .materials
            .get(&file)
            .map(|file| (**file).clone());
    }
    let world = &workspace.live.app.world;
    let materials = world.resource::<Assets<Material>>();
    let material = materials.get(materials.find(name)?)?;
    Some(MaterialFile::describe(
        material,
        world.resource(),
        world.resource(),
    ))
}

/// The numbers that stand for the paths, roads and edges of ground.
fn ground_kinds() -> String {
    let listed = |kinds: Vec<(f32, String)>| {
        let kinds: Vec<String> = kinds
            .into_iter()
            .map(|(number, name)| format!("{} {name}", short(number)))
            .collect();
        kinds.join(", ")
    };
    let shapes = PathShape::ALL.map(|kind| (kind.number(), format!("{kind:?}")));
    let roads = Road::ALL.map(|kind| (kind.number(), format!("{kind:?}")));
    let edges = PathEdge::ALL.map(|kind| (kind.number(), format!("{kind:?}")));
    format!(
        "A path through the square: the 1st number of emissive is its shape (0 none, {}), the 2nd \
         its width as a part of the square.\nThe 4th number of extra is the road ({}), the 2nd \
         its edge (0 soft, {}). Every road goes with every edge.\n",
        listed(shapes.to_vec()),
        listed(roads.to_vec()),
        listed(edges.to_vec()),
    )
}

fn settings_of(file: &MaterialFile) -> String {
    let mut text = String::new();
    let params = MaterialFile::param_names(file.surface);
    let named: Vec<String> = params
        .iter()
        .enumerate()
        .filter(|(_, name)| !name.is_empty())
        .map(|(index, name)| format!("{} = {name}", index + 1))
        .collect();
    if !named.is_empty() {
        let _ = writeln!(text, "The numbers of params mean: {}", named.join(", "));
    }
    let extra = MaterialFile::extra_names(file.surface);
    let named: Vec<String> = extra
        .iter()
        .enumerate()
        .filter(|(_, (name, _))| !name.is_empty())
        .map(|(index, (name, most))| format!("{} = {name} (up to {})", index + 1, short(*most)))
        .collect();
    if !named.is_empty() {
        let _ = writeln!(text, "The numbers of extra mean: {}", named.join(", "));
    }
    if file.surface == Surface::Ground {
        text += &ground_kinds();
    }
    if file.surface == Surface::Toon {
        let kinds = ShadePattern::ALL.map(|kind| format!("{} {kind:?}", short(kind.number())));
        let _ = writeln!(
            text,
            "color2 is what the color is multiplied with in the shade. The 2nd number of extra is \
             what draws the shade: {}. Dots and lines take the place of the steps.",
            kinds.join(", ")
        );
    }
    if matches!(
        file.surface,
        Surface::Lit | Surface::Toon | Surface::SnowIce
    ) {
        text +=
            "outline draws a line around the object: red, green, blue, and its width in pixels \
                 of a picture that is 1080 high (0 for none, 3 is usual).\n";
    }
    if let Some(what) = MaterialFile::texture_use(file.surface) {
        let _ = writeln!(text, "Its texture is used as: {what}");
    }
    text
}

/// What the shader file of a material offers, and what is wrong with it.
fn shader_of(workspace: &mut Workspace, file: &MaterialFile) -> String {
    let Some(name) = &file.shader else {
        return String::new();
    };
    // It may have been written just now.
    workspace.refresh();
    let mut text = String::new();
    if !file.surface.takes_shader() {
        let _ = writeln!(text, "Only the surfaces Lit and Toon use a shader file.");
    }
    let Some(shader) = workspace.shader(name) else {
        let _ = writeln!(text, "There is no file {name} in the project.");
        return text;
    };
    if let Some(problem) = &shader.problem {
        let _ = writeln!(text, "MISTAKE in {name}: {problem}");
    }
    for field in &shader.fields {
        let _ = write!(text, "Value {}: ", field.name);
        let numbers = field.usual.numbers().iter().map(|number| short(*number));
        let numbers = numbers.collect::<Vec<_>>().join(", ");
        let _ = match field.kind {
            ShaderKind::Number => write!(text, "a number, usually {numbers}"),
            ShaderKind::Vector(count) => write!(text, "{count} numbers, usually ({numbers})"),
            ShaderKind::Color => write!(text, "a linear color with alpha, usually ({numbers})"),
        };
        if let Some((low, high)) = field.range {
            let _ = write!(text, ", from {} to {}", short(low), short(high));
        }
        let _ = match field.help.is_empty() {
            true => writeln!(text),
            false => writeln!(text, ". {}", field.help),
        };
    }
    for image in &shader.images {
        let kind = if image.data { "numbers" } else { "colors" };
        let _ = writeln!(text, "Image {}: {kind}. {}", image.name, image.help);
    }
    let offered = |name: &String| {
        shader.field(name).is_some() || shader.images.iter().any(|image| image.name == *name)
    };
    let names = file.values.keys().chain(file.images.keys());
    let unknown: Vec<&str> = names.filter(|name| !offered(name)).map(|s| &**s).collect();
    if !unknown.is_empty() && shader.problem.is_none() {
        let _ = writeln!(
            text,
            "The file has no value or image {}.",
            unknown.join(", ")
        );
    }
    text
}

pub(super) fn written<T: serde::Serialize>(value: &T) -> Result<String, String> {
    ron::ser::to_string_pretty(value, Default::default()).map_err(|error| error.to_string())
}

fn material_get(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let Some(name) = text(arguments, "material") else {
        let mut text = String::from("Materials of the project:\n");
        for (name, file) in &workspace.document.materials {
            let _ = writeln!(text, "  {name}  ({:?})", file.surface);
        }
        if workspace.document.materials.is_empty() {
            text += "  none yet\n";
        }
        let _ = writeln!(text, "Built in: {}", BUILTIN_MATERIALS.join(", "));
        return done(text);
    };
    let file = material_like(workspace, name).ok_or_else(|| {
        format!("There is no material `{name}`. material_get without a name lists them.")
    })?;
    let shown = material_file(workspace, name);
    let mut text = match &shown {
        Some(file) => format!("{file}\n"),
        None => format!("{name}, which is built in and cannot be changed. Copy it with material_set and `from`.\n"),
    };
    text += &written(&file)?;
    text += "\n";
    text += &settings_of(&file);
    text += &shader_of(workspace, &file);
    if let Some(shown) = shown {
        workspace.material = Some(shown);
    }
    done(text)
}

fn material_set(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let wanted = need(arguments, "material")?;
    let existing = material_file(workspace, wanted);
    let name = match &existing {
        Some(name) => name.clone(),
        None if BUILTIN_MATERIALS.contains(&wanted) => {
            return Err(format!(
                "`{wanted}` is built in and cannot be changed. Make a copy: material_set with \
                 material \"my {wanted}\" and from \"{wanted}\"."
            ));
        }
        None if wanted.ends_with(MATERIAL_END) => wanted.to_string(),
        None => {
            let simple = |letter: char| letter.is_alphanumeric() || " -_".contains(letter);
            if wanted.is_empty() || !wanted.chars().all(simple) {
                return Err("A material's name can have letters, digits, spaces, - and _.".into());
            }
            format!("materials/{wanted}{MATERIAL_END}")
        }
    };
    let mut file = match (&existing, text(arguments, "from")) {
        (Some(name), _) => (*workspace.document.materials[name]).clone(),
        (None, Some(from)) => material_like(workspace, from)
            .ok_or_else(|| format!("There is no material `{from}` to copy."))?,
        (None, None) => MaterialFile::default(),
    };
    if let Some(change) = text(arguments, "change") {
        let old = ron::to_string(&file).map_err(|error| error.to_string())?;
        let mut new: MaterialFile = ron::from_str(&merge(&old, change))
            .map_err(|error| format!("The change could not be read: {error}"))?;
        let missing = unknown(change, &written(&new)?);
        // What is not set is left out of the file.
        let optional = |name: &String| {
            name.ends_with("texture") || matches!(&**name, "shader" | "values" | "images")
        };
        let missing: Vec<String> = missing.into_iter().filter(|name| !optional(name)).collect();
        if !missing.is_empty() {
            return Err(format!(
                "A material has no field `{}`. It is written like this:\n{}",
                missing.join("`, `"),
                written(&new)?
            ));
        }
        for (name, value) in std::mem::take(&mut file.values) {
            new.values.entry(name).or_insert(value);
        }
        for (name, image) in std::mem::take(&mut file.images) {
            new.images.entry(name).or_insert(image);
        }
        file = new;
    }
    let of_shader = shader_of(workspace, &file);
    let text = format!(
        "{} {name}\n{}\n{}{of_shader}",
        if existing.is_some() {
            "Changed"
        } else {
            "Made"
        },
        written(&file)?,
        settings_of(&file)
    );
    workspace
        .document
        .materials
        .insert(name.clone(), Arc::new(file));
    workspace.material = Some(name);
    done(text)
}

fn environment_get(context: &mut Context, _: &Value) -> Answer {
    let workspace = context.workspace()?;
    done(written(&*workspace.document.environment)?)
}

fn sky_set(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.in_scene()?;
    let name = need(arguments, "sky")?;
    let sky = SkyPreset::from_name(name).ok_or_else(|| {
        let names = SkyPreset::ALL.map(SkyPreset::name).join(", ");
        format!("There is no sky {name}. There are: {names}.")
    })?;
    let sun = workspace.document.set_sky(sky);
    done(format!(
        "The sky is now {}. {}",
        sky.name(),
        if sun {
            "The sun of the scene was turned and colored to suit."
        } else {
            "The scene has no object with a DirectionalLight, so there is no sunlight."
        }
    ))
}

fn project_settings(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let old = written(&workspace.project.settings)?;
    let Some(change) = arguments.get("change").and_then(Value::as_str) else {
        return done(old);
    };
    let new: real_runtime::ProjectSettings = ron::from_str(&merge(&old, change))
        .map_err(|error| format!("The change could not be read: {error}"))?;
    let text = written(&new)?;
    let missing = unknown(change, &text);
    if !missing.is_empty() {
        return Err(format!(
            "The settings have no field `{}`. They are written like this:\n{text}",
            missing.join("`, `")
        ));
    }
    if new.platforms.is_empty() {
        return Err("A game needs at least one platform.".into());
    }
    if !workspace.project.path(&new.main_scene).is_file() {
        return Err(format!("There is no scene {}.", new.main_scene));
    }
    let before = std::mem::replace(&mut workspace.project.settings, new);
    if let Err(error) = workspace.project.save() {
        workspace.project.settings = before;
        return Err(error);
    }
    workspace.show_theme();
    workspace.show_image_settings();
    done(format!("The settings are now:\n{text}"))
}

fn image_exact(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let mut answer = String::new();
    if let Some(file) = arguments.get("file").and_then(Value::as_str) {
        let kind = AssetKind::of(file);
        let is_known = workspace.assets.iter().any(|(_, name)| name == file);
        if !is_known || !matches!(kind, Some(AssetKind::Image | AssetKind::Model)) {
            return Err(format!(
                "There is no image or model {file}. project_files lists them."
            ));
        }
        let exact = arguments.get("exact").and_then(Value::as_bool);
        let exact = exact.unwrap_or(true);
        workspace.keep_image_exact(file, exact)?;
        answer = match exact {
            true => format!("{file} stays exactly as it is.\n"),
            false => format!("{file} may be compressed.\n"),
        };
    }
    let settings = &workspace.project.settings;
    if !settings.compress_images {
        answer += "The project's settings compress no image at all (`compress_images`).\n";
    }
    answer += &match &settings.exact_images[..] {
        [] => "No file is kept exact.".to_string(),
        files => format!("Kept exact: {}.", files.join(", ")),
    };
    if let Some(stats) = workspace.live.app.world.get_resource::<FrameStats>() {
        answer += &format!(
            "\nThe images in the view took {:.1} MB in the last picture, {:.1} MB less than uncompressed.",
            stats.image_memory as f64 / 1e6,
            stats.image_memory_saved as f64 / 1e6
        );
    }
    done(answer)
}

fn environment_set(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.in_scene()?;
    let change = need(arguments, "change")?;
    let old =
        ron::to_string(&*workspace.document.environment).map_err(|error| error.to_string())?;
    let new: Environment = ron::from_str(&merge(&old, change))
        .map_err(|error| format!("The change could not be read: {error}"))?;
    let text = written(&new)?;
    let missing = unknown(change, &text);
    if !missing.is_empty() {
        return Err(format!(
            "The environment has no field `{}`. It is written like this:\n{text}",
            missing.join("`, `")
        ));
    }
    workspace.document.environment = Arc::new(new);
    done(format!("The environment is now:\n{text}"))
}

// ----------------------------------------------------------------------- view

fn view_look(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let (_, yaw, pitch, distance) = workspace.camera.view();
    let target = vector(arguments, "target")?.unwrap_or_else(|| workspace.camera.focus());
    let yaw = number(arguments, "yaw").map_or(yaw, f32::to_radians);
    let pitch =
        number(arguments, "pitch").map_or(pitch, |pitch| pitch.clamp(-89.0, 89.0).to_radians());
    workspace.camera.turn_to(yaw, pitch);
    let wanted = number(arguments, "distance");
    let mut looked_at = None;
    match arguments.get("object").filter(|value| !value.is_null()) {
        Some(value) => {
            let id = find(workspace, value)?;
            looked_at = Some(id);
            workspace.selection = vec![id];
            workspace.material = None;
            workspace.run(Action::Focus);
            if let Some(distance) = wanted {
                let focus = workspace.camera.focus();
                workspace.camera.look_at(focus, distance / 3.0);
            }
        }
        None => workspace
            .camera
            .look_at(target, wanted.unwrap_or(distance) / 3.0),
    }
    if workspace.play.is_none() {
        workspace.show = Some(Tab::Scene);
    }
    let (position, yaw, pitch, distance) = workspace.camera.view();
    let mut text = format!(
        "The scene view looks at {} from {}, {} m away, yaw {} and pitch {} degrees.",
        place_text(workspace.camera.focus()),
        place_text(position),
        short(distance),
        short(yaw.to_degrees()),
        short(pitch.to_degrees()),
    );
    if let Some(blocked) = sight::check(workspace, looked_at) {
        let _ = write!(text, "\n{blocked}");
    }
    done(text)
}

fn view_picture(context: &mut Context, arguments: &Value) -> Answer {
    let view = match need(arguments, "view")? {
        "scene" => View::Scene,
        "game" => View::Game,
        "window" => View::Window,
        other => return Err(format!("`{other}` is not one of: scene, game, window.")),
    };
    if view != View::Window {
        context.workspace()?;
    }
    let size = whole(arguments, "width").zip(whole(arguments, "height"));
    Ok(Outcome::Picture(view, size))
}

// ----------------------------------------------------------------------- game

fn game_start(context: &mut Context, _: &Value) -> Answer {
    let workspace = context.workspace()?;
    if workspace.play.is_some() {
        return done("The game is running already.");
    }
    if let Some(open) = workspace.prefab() {
        return Err(format!(
            "The prefab {} is being edited. Call prefab_close first, then the scene can be played.",
            open.name
        ));
    }
    if let Some(dialog) = &workspace.dialog {
        return Err(format!(
            "The editor asks the user first: {}.",
            dialog_name(dialog)
        ));
    }
    workspace.start();
    // The user's mouse stays theirs while the assistant plays.
    workspace.game_focus = false;
    done("The game is running. console_read shows problems of scripts, view_picture with view \"game\" shows it, game_input presses keys, game_stop ends it.")
}

fn game_stop(context: &mut Context, _: &Value) -> Answer {
    let workspace = context.workspace()?;
    if workspace.play.is_none() {
        return done("The game was not running.");
    }
    workspace.stop();
    context.state.held.clear();
    context.state.mouse = None;
    done("The game is stopped. The scene is as it was before.")
}

fn game_status(context: &mut Context, _: &Value) -> Answer {
    let workspace = context.workspace()?;
    let Some(play) = &mut workspace.play else {
        return done("The game is not running. If it just ran, it ended by itself or crashed: see console_read.");
    };
    let world = &mut play.live.app.world;
    let seconds = world.resource::<Time>().elapsed;
    let mut text = format!(
        "The game is {} since {} seconds of its own time.\n",
        if play.paused { "paused" } else { "running" },
        short(seconds as f32)
    );
    // Only what is laid out: hidden parts, and parts inside hidden ones, have
    // no place on the screen.
    let mut texts = world.query::<(Entity, &UiText)>();
    let interface = world.resource::<UiState>();
    let shown: Vec<&str> = texts
        .iter(world)
        .filter(|(entity, _)| interface.area(*entity).is_some())
        .map(|(_, text)| text.text.as_str())
        .filter(|text| !text.trim().is_empty())
        .collect();
    if !shown.is_empty() {
        text += "Texts of its interface:\n";
        for line in shown.iter().take(60) {
            let _ = writeln!(text, "  {}", line.replace('\n', " / "));
        }
    }
    text += &speed::report(workspace);
    done(text)
}

fn game_input(context: &mut Context, arguments: &Value) -> Answer {
    let seconds = number(arguments, "seconds")
        .unwrap_or(0.25)
        .clamp(0.02, 10.0);
    let names = arguments.get("keys").and_then(Value::as_array);
    let names = names.ok_or("`keys` must be a list of key names, such as [\"w\", \"space\"].")?;
    let mut keys = Vec::new();
    for name in names {
        keys.push(real_script::key_named(name.as_str().unwrap_or_default())?);
    }
    // Not through `workspace()`, which would borrow the keys held so far too.
    let play = context
        .editor
        .workspace
        .as_mut()
        .and_then(|w| w.play.as_mut());
    let Some(play) = play else {
        return Err("The game is not running. Call game_start first.".into());
    };
    let mut input = play.live.app.world.resource_mut::<Input>();
    let until = Instant::now() + Duration::from_secs_f32(seconds);
    for key in keys {
        input.set_key(key, true);
        context.state.held.push((key, until));
    }
    let names: Vec<&str> = names.iter().filter_map(Value::as_str).collect();
    Ok(Outcome::After(
        Duration::from_secs_f32(seconds + 0.05),
        format!("Held {} for {} seconds.", names.join(" + "), short(seconds)),
    ))
}

fn game_click(context: &mut Context, arguments: &Value) -> Answer {
    let seconds = number(arguments, "seconds")
        .unwrap_or(0.1)
        .clamp(0.02, 10.0);
    // Not through `workspace()`, which would borrow what is held so far too.
    let workspace = context.editor.workspace.as_mut();
    let workspace = workspace.ok_or("No project is open.")?;
    let wanted = arguments.get("button").filter(|value| !value.is_null());
    let named = wanted.and_then(|value| find(workspace, value).ok());
    let Some(play) = &mut workspace.play else {
        return Err("The game is not running. Call game_start first.".into());
    };
    let by_name = named.and_then(|id| play.live.entity(id));
    let world = &mut play.live.app.world;
    let mut texts = world.query::<(Entity, &UiText)>();
    let interface = world.resource::<UiState>();
    let (place, what) = match (arguments.get("at"), wanted) {
        (Some(Value::Array(point)), _) => {
            let numbers: Vec<f32> = point
                .iter()
                .filter_map(Value::as_f64)
                .map(|n| n as f32)
                .collect();
            let [x, y] = numbers[..] else {
                return Err("`at` must be two numbers: [x, y].".into());
            };
            (Vec2::new(x, y), "there".to_string())
        }
        (_, Some(value)) => {
            let text = value.as_str().unwrap_or_default();
            let shown: Vec<(Entity, &str)> = texts
                .iter(world)
                .filter(|(entity, _)| interface.area(*entity).is_some())
                .map(|(entity, text)| (entity, text.text.as_str()))
                .collect();
            let by_text = shown
                .iter()
                .find(|(_, shown)| shown.trim().eq_ignore_ascii_case(text.trim()));
            let entity = by_text.map(|(entity, _)| *entity).or(by_name);
            let Some(area) = entity.and_then(|entity| interface.area(entity)) else {
                let texts: Vec<&str> = shown
                    .iter()
                    .map(|(_, text)| *text)
                    .filter(|text| !text.trim().is_empty())
                    .collect();
                return Err(format!(
                    "Nothing on screen is called {value}. The interface shows these texts: {}.",
                    texts.join(", ")
                ));
            };
            (area.center(), value.to_string())
        }
        _ => return Err("Say what to click: `button`, or a point with `at`.".into()),
    };
    let mut input = world.resource_mut::<Input>();
    input.cursor = place;
    input.set_mouse(MouseButton::Left, true);
    context.state.mouse = Some(Instant::now() + Duration::from_secs_f32(seconds));
    Ok(Outcome::After(
        Duration::from_secs_f32(seconds + 0.15),
        format!(
            "Clicked {what} at ({}, {}).",
            short(place.x),
            short(place.y)
        ),
    ))
}

// ----------------------------------------------------------------------- rest

fn console_read(_: &mut Context, arguments: &Value) -> Answer {
    let count = whole(arguments, "count").unwrap_or(40).clamp(1, 500) as usize;
    let least = match text(arguments, "level") {
        Some("errors") => log::Level::Error,
        Some("warnings") => log::Level::Warn,
        _ => log::Level::Trace,
    };
    // Everything is read, so that the wanted kind is not pushed out by others.
    let libraries = arguments.get("libraries").and_then(Value::as_bool) == Some(true);
    let all = console::recent(usize::MAX, libraries);
    let fitting: Vec<_> = all.iter().filter(|(level, ..)| *level <= least).collect();
    let from = fitting.len().saturating_sub(count);
    let mut text = String::new();
    for (level, message, times) in &fitting[from..] {
        let kind = match level {
            log::Level::Error => "error",
            log::Level::Warn => "warning",
            _ => "info",
        };
        let _ = write!(text, "{kind}: {message}");
        if *times > 1 {
            let _ = write!(text, "  ({times} times)");
        }
        text += "\n";
    }
    if text.is_empty() {
        text = "The console has no such messages.".into();
    }
    if arguments.get("clear").and_then(Value::as_bool) == Some(true) {
        console::clear();
    }
    done(text)
}

fn edit_undo(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let steps = whole(arguments, "steps").unwrap_or(1).clamp(1, 100);
    let mut taken = 0;
    while taken < steps && workspace.can_undo() {
        workspace.undo();
        taken += 1;
    }
    done(format!(
        "Took back {}. {} has {} now.",
        counted(taken as usize, "step"),
        workspace.open_name(),
        counted(workspace.document.ids().len(), "object"),
    ))
}

fn edit_redo(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let steps = whole(arguments, "steps").unwrap_or(1).clamp(1, 100);
    let mut done_again = 0;
    while done_again < steps && workspace.can_redo() {
        workspace.redo();
        done_again += 1;
    }
    done(format!(
        "Did {} again. {} has {} now.",
        counted(done_again as usize, "step"),
        workspace.open_name(),
        counted(workspace.document.ids().len(), "object"),
    ))
}

fn say(context: &mut Context, arguments: &Value) -> Answer {
    let line = need(arguments, "text")?;
    context.workspace()?.say(line);
    done(line)
}

/// The tools as a page of the documentation.
pub fn document() -> String {
    let mut text = String::from(
        "# The assistant's tools\n\n\
         What an assistant can do in the open editor, through the `real-engine` MCP \
         server. [Working with an assistant](assistant.md) says how to set it up.\n\n\
         This page is written by `cargo run -p real_editor -- --tools \
         docs/assistant-tools.md`.\n",
    );
    for tool in list().as_array().into_iter().flatten() {
        let name = tool["name"].as_str().unwrap_or_default();
        let about = tool["description"].as_str().unwrap_or_default();
        let _ = write!(text, "\n## {name}\n\n{about}\n");
        let input = &tool["inputSchema"];
        let required: Vec<&str> = input["required"]
            .as_array()
            .map(|names| names.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let Some(properties) = input["properties"]
            .as_object()
            .filter(|all| !all.is_empty())
        else {
            continue;
        };
        text += "\n";
        for (argument, schema) in properties {
            let must = if required.contains(&argument.as_str()) {
                ", needed"
            } else {
                ""
            };
            let choices: Vec<&str> = schema["enum"]
                .as_array()
                .map(|all| all.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            let mut about = schema["description"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            if !choices.is_empty() {
                let space = if about.is_empty() { "" } else { " " };
                let _ = write!(about, "{space}One of: {}.", choices.join(", "));
            }
            let colon = if about.is_empty() { "" } else { ": " };
            let _ = writeln!(text, "- `{argument}`{must}{colon}{about}");
        }
    }
    text
}
