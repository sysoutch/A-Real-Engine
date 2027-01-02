//! The list of all tools: what each is called, what it is for and what it takes.

use super::changes::{
    object_change, objects_create, objects_delete, objects_duplicate, objects_select,
};
use super::play::{
    console_read, edit_redo, edit_undo, game_click, game_input, game_start, game_status, game_stop,
    say, view_look, view_picture, view_show,
};
use super::project::{
    catalog, component_describe, editor_close, image_exact, project_create, project_export,
    project_files, project_open, project_settings, project_setup, status, world_build,
};
use super::scenes::{object_get, scene_new, scene_objects, scene_open, scene_save};
use super::surfaces::{
    environment_get, environment_set, material_get, material_set, sky_set, time_set,
};
use super::Tool;
use crate::assistant::{
    animation, building, cleaning, fake_scene, generate, geometry, input, interface, library,
    light, melting, nodes, particles, prefabs, scripts, speed, sprites, terrain, textures, tiles,
    walking,
};

pub(super) const OBJECT: &str = r#"{"description": "An object of the scene: its number from scene_objects, or its name if only one object has it.", "type": ["integer", "string"]}"#;

/// What can be said about an object when it is made or changed.
pub(super) const SPEC: &str = r#"
    "name": {"type": "string"},
    "parent": {"description": "The object it is inside of: a number or a name. In object_change, \"none\" moves it to the top level.", "type": ["integer", "string"]},
    "position": {"description": "x, y, z in meters, relative to its parent. Y is up.", "type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
    "rotation": {"description": "Degrees around x, y and z.", "type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
    "scale": {"description": "One number for all directions, or x, y, z.", "type": ["number", "array"], "items": {"type": "number"}},
    "components": {"description": "Components by name, each written as in a scene file, for example {\"MeshRenderer\": \"(mesh: \\\"sphere\\\", material: \\\"water\\\")\", \"RigidBody\": \"()\"}. Only the fields that are named change. null removes a component. \"Off\": \"()\" switches the object off, with everything inside, until a script sets its `active`. component_describe shows the fields.", "type": "object"},
    "scripts": {"description": "Script files to add, such as scripts/player.lua.", "type": "array", "items": {"type": "string"}}
"#;

pub(super) const SCREEN: &str = r#""screen": {"description": "The size of the screen that places are worked out for: [width, height] in pixels. 1280 x 720 if left out. Give the size of a picture of the game to get the places in that picture.", "type": "array", "items": {"type": "integer"}, "minItems": 2, "maxItems": 2}"#;

pub(super) const UNSAVED: &str = r#""unsaved": {"description": "What to do with unsaved changes of the open scene, and of a prefab that is open for editing. Needed only if there are some.", "enum": ["save", "discard"]}"#;

pub(crate) const TOOLS: &[Tool] = &[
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
        about: "Makes a new project from one of the editor's presets (`kind` and `game`), or as a copy of a finished game (`finished_game`), and opens it. The folder must be empty or not exist yet. A preset brings a scene, a player, a camera and scripts that can be played at once. Finished games and Realistic room are downloaded from GitHub the first time (up to about 40 MB, which can take a minute) and work without internet afterwards. It also writes the files an assistant needs: .mcp.json, the real-engine skill and AGENTS.md.",
        input: r#""properties": {
            "folder": {"type": "string", "description": "The full path of the new project's folder."},
            "name": {"type": "string", "description": "The name of the game. The folder's name if left out."},
            "kind": {"enum": ["2D", "3D"]},
            "game": {"enum": ["Empty", "Jump and run", "Shooter", "Kart", "Flying", "Blocks", "Adventure", "Puzzle", "Hybrid", "Realistic room"], "description": "Empty has a camera, a light and falling boxes, and no scripts. Realistic room is a furnished room with baked bounced light to walk through, only 3D and first person: the start for anything that should look real. It brings about 38 MB of models and textures."},
            "finished_game": {"enum": ["Landscape", "Gem digger", "Meltdown", "Coin rush", "Glyph Mine", "Crate crash", "Race", "Coin party", "Sky garden", "Custom shaders", "Interface parts"], "description": "Instead of kind, game and the choices below, except platforms: a complete copy of this game to look into and change. Landscape is an island with grass, water and snow to walk through. Gem digger digs into the ground, and Meltdown melts it with a gun. Coin rush has levels, a menu and enemies. Glyph Mine is 2D and made of ASCII letters. Crate crash has two players at one computer and keys that can be changed. Coin party is played over the network. Sky garden is written with three.js. Custom shaders has materials with shader files of their own. Interface parts shows every ready-made part of an interface."},
            "camera": {"enum": ["First person", "Third person", "Both"], "description": "3D only. Both if left out: the player changes between them with V."},
            "default_camera": {"enum": ["First person", "Third person"], "description": "Which one a game with both cameras starts with. The usual one of the game if left out."},
            "angle": {"enum": ["Free", "Sidescroller", "Top-down", "Isometric"], "description": "Where a camera that is not in the player's head looks from. The usual one if left out."},
            "scripts": {"enum": ["Lua", "JavaScript", "TypeScript", "C#", "Nodes"], "description": "What the scripts of the preset are made of. Lua if left out. Ask the user which language they know. C# makes a game for browsers about 3.5 MB larger. Nodes are for people who do not write code, so far only for Jump and run."},
            "platforms": {"type": "array", "items": {"enum": ["Desktop", "Web", "Mobile"]}, "description": "Desktop if left out. Mobile adds buttons on the screen."},
            UNSAVED
        }, "required": ["folder"]"#,
        run: project_create,
    },
    Tool {
        name: "project_settings",
        about: "Shows the project's settings: name, the icon of the exported game (an image of the project, best square with 256 pixels or more), the version of the game (`version`, such as `1.2.0`) and who makes it (`publisher`), which Windows shows for the exported program, the scene the game starts with, pixel art, whether images on models are compressed on the graphics card (`compress_images`, a quarter of the memory) and which files are left out (`exact_images`, see image_exact), whether it is 2D, how many pictures a second the game draws at most (`most_frames`, `most_frames_in_background` while another window is in front, and `most_frames_in_pause` while its time stands still; 0 is no limit), whether they come without waiting for the display (`free_frames`, V-Sync off: more pictures than the display shows, less delay, and the picture may tear), whether the picture gets cheaper by itself where a computer cannot keep up (`auto_quality`), the fix for mouse jumps in browsers, whether a game in a phone's browser fills the screen from the first touch on (`full_screen_on_phones`), whether the exported game opens on the whole screen (`full_screen`) and whether F11 and Alt+Enter turn that on and off (`full_screen_keys`), whether the exported program compiles JavaScript while it runs (`fast_javascript`: `Auto` only if scripts use three.js, `On` or `Off`; many times faster for much calculation, about 60 MB larger), what the exported game shows before its first scene (`made_with`: `show`, `text`, `logo` for the version of the engine's logo: `Image` of polished gold, `ThreeD` as a clear cut gem that turns, `PixelArt` or `Ascii`, `image` as an image of the project instead of the engine's logo, `background` as sRGB from 0 to 255, `seconds`), the lobby through which players find each other over the internet (`lobby`, the address of a server that runs real_lobby; empty is the computer of the host), whether players only connect over a relay (`relay_only`: nobody learns the network address of another player; the lobby has to hand out a relay, TURN, otherwise nobody can join), and the platforms. Changes them if `change` is given, and saves them. Pixel art applies when the project is opened again.",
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
        input: r#""properties": {"kind": {"enum": ["scene", "prefab", "material", "image", "model", "sound", "script", "shader", "font", "sprite", "ground", "geometry", "tilemap", "tileset"]}}"#,
        run: project_files,
    },
    Tool {
        name: "project_export",
        about: "Exports the project as a game that runs without the engine. For Windows and Linux: a program named after the game, its files in a pack, and the licenses. For Linux from an editor on Windows, all of it in one .tar.gz, which keeps the program startable. For the web: a page with everything it loads, to upload to a website. C# scripts bring .NET along, and exporting them needs the .NET SDK. JavaScript that uses three.js is compiled while the game runs, see `fast_javascript` in project_settings. An installed editor downloads the player for browsers, for fast JavaScript or for another system once, at the first export that needs it. Uses the project as it is saved, so call scene_save first. Answers with the files it wrote and with what to know before giving the game away.",
        input: r#""properties": {"folder": {"description": "The folder to write the game into. It is created if needed.", "type": "string"}, "target": {"type": "string", "enum": ["windows", "linux", "web"], "description": "The system that the editor runs on if left out."}}, "required": ["folder"]"#,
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
        about: "Writes the files an assistant needs into the open project, or renews them: .mcp.json gets the path of the engine on this computer, the real-engine skill and the engine's part of AGENTS.md get the newest text, and CLAUDE.md points to AGENTS.md. What the user wrote in them stays, and so do other servers.",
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
        about: "Makes a new scene with a camera and a light, or a copy of another one, saves it and opens it.",
        input: r#""properties": {
            "name": {"type": "string"},
            "copy_of": {"type": "string", "description": "A scene that the new one begins as, such as `level 1`."},
            UNSAVED
        }, "required": ["name"]"#,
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
        name: "script_describe",
        about: "Shows what scripts offer in the inspector: their fields with kinds, values and explanations (the comments at the fields), and the functions that events can call. Give an object to see its scripts and events with the values it has, or a script file.",
        input: r#""properties": {"object": OBJECT, "script": {"type": "string", "description": "A script file of the project, such as scripts/door.lua, or just door."}}"#,
        run: scripts::describe,
    },
    Tool {
        name: "script_set",
        about: "Changes fields of a script on one object, as in the inspector, and what happens on events. A field for an object takes the number or name of another object. A field for an event takes a list of calls, each with an object (itself if left out), a function of one of its scripts, or one of the engine such as object.play and object.visible, and a value (what the event brings if left out). `events` does the same without any script, for on_click, on_touch, on_leave, on_arrive, on_animation_end, on_change, on_toggle, on_choose, on_type, on_submit and on_close.",
        input: r#""properties": {
            "object": OBJECT,
            "script": {"type": "string", "description": "Which script, if the object has several."},
            "values": {"type": "object", "description": "The fields to change, for example {\"speed\": 5, \"target\": \"Player\", \"home\": [0, 1, 0], \"opened\": [{\"object\": \"Lamp\", \"function\": \"object.visible\", \"value\": true}]}. null brings back what the script says, and for an object it means none."},
            "events": {"type": "object", "description": "For example {\"on_click\": [{\"object\": \"Door\", \"function\": \"open\"}]}. An empty list removes one. To give an object as a value, write {\"object\": \"Player\"}."}
        }, "required": ["object"]"#,
        run: scripts::set,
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
        about: "Writes a built-in thing, a figure or what geometry nodes build (an object with a Prop, a Figure or GeometryNodes) as a .glb file into the project's models, with its simple shapes for the low-poly look beside it as name_low.glb. A lid or door is a part of its own in it, and a figure has its bones and movements. For people who want the file, for other programs or to change it by hand. A game does not need it: the component is smaller, and scripts can change its values. The object stays as it is. Materials with a shader or a surface such as water become plain ones in the file.",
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
        name: "input_get",
        about: "Shows what players can do in the game and with which keys, buttons and fingers: control schemes, maps, their actions and bindings, mistakes, and keys that do two things. Scripts ask for the actions by name, such as actions.pressed(\"Jump\").",
        input: r#""properties": {"map": {"type": "string", "description": "Only this map."}, "kinds": {"type": "boolean", "description": "Also list the interactions, processors and composites there are, with their settings."}, "controls": {"type": "string", "description": "List the names of all controls of a device instead: keyboard, mouse, gamepad, joystick or touch."}}"#,
        run: input::input_get,
    },
    Tool {
        name: "input_change",
        about: "Changes actions, their keys, maps and control schemes, all in one step that the user can undo in the tab Input. A running game uses it at once. Call input_get first.",
        input: r#""properties": {"changes": {"type": "array", "description": "One after the other. Each names one of: action, map, scheme, settings or remove. What does not exist yet is added, and fields that are left out stay as they are.", "items": {"type": "object", "properties": {
    "action": {"type": "string", "description": "With its map, such as Player/Jump."},
    "name": {"type": "string", "description": "A new name for the action or map."},
    "description": {"type": "string"},
    "kind": {"enum": ["Button", "Value", "PassThrough"], "description": "Button is pressed or not, Value follows the control, such as walking, PassThrough tells each change of every control."},
    "value": {"enum": ["Bool", "Number", "Vec2", "Vec3"], "description": "What the action gives."},
    "interactions": {"type": "array", "items": {"type": "string"}, "description": "When a press counts, such as hold(time=0.5), tap, or multi tap(count=2)."},
    "processors": {"type": "array", "items": {"type": "string"}, "description": "What changes the value, such as dead zone(min=0.2), invert(y) or scale(by=2)."},
    "bindings": {"type": "array", "description": "All bindings of the action, in place of those it has. Each is a control such as keyboard/space, gamepad/left stick or touch/jump, or an object: {\"control\": \"gamepad/left stick\", \"processors\": [\"dead zone\"], \"groups\": [\"Gamepad\"]} or {\"composite\": \"directions\", \"parts\": {\"up\": \"keyboard/w\", \"down\": \"keyboard/s\", \"left\": \"keyboard/a\", \"right\": \"keyboard/d\"}}. Without groups it belongs to the schemes that have its device."},
    "add_bindings": {"type": "array", "description": "The same, added to those it has."},
    "map": {"type": "string", "description": "Actions that are used together, such as Vehicle."},
    "context": {"enum": ["Game", "Interface", "Always"], "description": "Game rests while a menu is open, Interface moves through menus."},
    "priority": {"type": "integer"},
    "takes": {"type": "boolean", "description": "Keys in use in this map do nothing in maps with less priority."},
    "enabled": {"type": "boolean", "description": "On when the game starts."},
    "scheme": {"type": "string", "description": "Devices that belong together."},
    "needs": {"type": "array", "items": {"type": "string"}},
    "may": {"type": "array", "items": {"type": "string"}, "description": "Devices that belong to the scheme but can be missing."},
    "settings": {"type": "object", "description": "update: Frame, Fixed or Events. share_devices: whether two players can use one keyboard."},
    "remove": {"type": "string", "description": "An action such as Player/Jump, a map or a scheme."}
}}}}, "required": ["changes"]"#,
        run: input::input_change,
    },
    Tool {
        name: "input_watch",
        about: "Shows what the running game receives: devices, players with their control scheme and maps, actions in use, and the last events. The first call begins the list of events, so call it, use game_input, and call it again.",
        input: r#""properties": {"action": {"type": "string", "description": "Show what each binding of this action says, to find out why it does nothing."}}"#,
        run: input::input_watch,
    },
    Tool {
        name: "geometry_get",
        about: "Shows a model made of geometry nodes as Markdown, with its mistakes, its size and its triangles. Without `file` it lists all of them.",
        input: r#""properties": {
            "file": {"type": "string", "description": "Such as models/fence.geometry.ron, or just fence."}
        }"#,
        run: geometry::get,
    },
    Tool {
        name: "geometry_from_markdown",
        about: "Makes a 3D model of geometry nodes: steps that build it and that can be changed later, such as a fence along a curve, stairs, a tower or a pipe. Objects that use it can each have other values for its variables, and the points of its curves can be dragged in the scene. For example:\n\n```markdown\n# Fence\n\n## Variables\n- path: curve = [[0, 0, 0], [4, 0, 1], [8, 0, 0]], shown\n- height: number = 1.2, shown\n\n## Steps\n- posts = points along(curve: path, apart: 1)\n- post = put on ground(shape: box(size: [0.12, height, 0.12]))\n- result(shape: paint(shape: place copies(points: posts, shape_1: post), color: \"#8a5a2b\"))\n```\n\nCall it without `markdown` first: it answers with all rules and every node. If something is wrong nothing is made, and the answer says what. Afterwards show it with the component GeometryNodes and look at it with view_picture. Undo does not bring back an older version of a file, so read it with geometry_get before replacing it.",
        input: r#""properties": {
            "file": {"type": "string", "description": "Such as models/fence.geometry.ron, or just fence. One that exists is replaced, and all objects that show it change. If left out, a new file is named after the first heading."},
            "markdown": {"type": "string", "description": "The model. geometry_get shows one that exists."},
            "wish": {"type": "string", "description": "Without `markdown`: what the model should be."}
        }"#,
        run: geometry::from_markdown,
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
        name: "library_show",
        about: "Shows one thing from the asset library to the user, in the Library tab with its picture and what it is, without adding it. For letting them choose.",
        input: r#""properties": {
            "entry": {"type": "string", "description": "The name from library_search, such as locked-door."}
        }, "required": ["entry"]"#,
        run: library::show,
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
        about: "Lets objects with a mesh melt: hit by the Melt Gun of the library (library_add with the entry melt-gun), or by the script functions melt.heat and melt.blast, they glow, run down and get holes that one can see and fall through, and cool down to scorched glass. For rocks, walls, pillars, floors and closed models up to about 10 meters. Costs nothing until something is hot. For a new rock, use objects_create with the kind Meltable rock. For a landscape that is dug, use terrain_make.",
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
        about: "Turns any 3D object into a sprite for a 2D game: an object of the scene with everything inside it, a prefab or a model. Or changes how a sprite is made. It then takes the pictures and answers with them: the smooth ones above, pixel art below. Writes images/<name>.png and <name>_normal.png for 2D lights, <name>_pixel.png and <name>_pixel_normal.png for pixel art, and sprites/<name>.prefab.ron with the animations set up. Put it into the scene with objects_create and that prefab. A new sprite of a model starts with its first animations, seen from the front: look at the pictures, then set `turn` so that it looks to the right. One of an object stands as it does in the scene. With `directions`, turn it until it looks down (to you) and set `tilt` to about 40: the animations are then named \"run down\", \"run down right\", \"run right\" and so on, and scripts choose one with `play_toward(\"run\", x, y)`. With `views` it becomes fake 3D for a 3D world: pictures from all around, of which the component SpriteViews shows the one that fits to the camera. In a 3D project always use `views` and not `directions`, for few pictures with (sides: 8, heights: 4, highest: 90.0), or heights: 1 if the camera never looks from above: `directions` is only chosen by scripts. A sprite from one side turns to the camera there too. Lights, cameras, sounds, scripts and physics are never in the pictures.",
        input: r#""properties": {
            "sprite": {"type": "string", "description": "The name of the sprite. A new one is made if there is none."},
            "model": {"type": "string", "description": "A model or prefab of the project, such as models/hero.glb or prefabs/car.prefab.ron. A new sprite needs this or `object`."},
            "object": {"type": ["string", "integer"], "description": "An object of the scene, by its number or name. If it is more than a prefab or a model, the sprite keeps a copy of it in sprites/<name> 3D.prefab.ron. Call it again with this to follow changes in the scene."},
            "in_its_place": {"type": "boolean", "description": "Also put the sprite where `object` is in the scene, at the same size and with the same name. The 3D object goes; undo brings it back. Only if the user wants that."},
            "palette": {"type": "string", "description": "The colors of the pixel art: Automatic, a ready-made palette (PICO-8, Game Boy and others: a wrong name lists them), a file in palettes/, or the path of a picture or a file with colors (.hex, .gpl, .pal, .txt), which is taken into the project."},
            "change": {"type": "string", "description": "Only the fields to change. All of them: (turn: 90.0 degrees, tilt: 0.0 for how far from above, height: 1.8 meters or 0 for its own, cut: 0.0 to 0.95 missing at the bottom, tint: (1.0, 1.0, 1.0), shade: 0.0 to 1.0 of painted light, show: Still | Turn(pictures: 8, pictures_per_second: 10.0) | Animations([(animation: \"Run\", name: \"run\", pictures: 8, from: 0.0, to: 1.0, speed: 1.0, looping: true)]) where prefabs also know the animations \"Moving ahead\" with rolling wheels and \"Swaying\" in the wind, directions: One | Four | Eight, mirrored: true to take only the right sides of them and show them mirrored for the left ones, for things that are the same on both, views: None | Some((sides: 16 even and 4 to 64, heights: 3 from 1 to 8 between `tilt` and `highest`, highest: 60.0 degrees, mirrored: false)) for fake 3D instead of `directions`, looks: Both | Smooth | PixelArt, pixels_per_meter: 96, pixel_art: (pixels_per_meter: 16, colors: 28, outline: true, brightness: 0.0, palette: Automatic | Ready(\"PICO-8\") | File(\"palettes/own.hex\"), dither: Off | Checks | Pattern | Scattered, dithering: 0.0 to 1.0 how much, calm: true to take away single pixels), by_itself: true to make the images again whenever the object changes)."},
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
        name: "scene_fake_3d",
        about: "Turns the whole 3D scene into fake 3D (directional sprites, also called impostors): takes pictures from all around of each kind of object once, and lets the objects show them instead of their models. The objects stay as they are, with scripts, physics, names and animations. Ground, water, walls, see-through and very large things stay 3D, and large things far away become a flat picture. Call it with only_look first to see what would become what, then change that with `choices`. Afterwards look at the scene with view_picture. For a single object use sprite_set. In a game, style.set_fake_3d(false) shows the models again, and true the sprites.",
        input: r#""properties": {
            "only_look": {"type": "boolean", "description": "Only say what each object would become and why."},
            "look": {"type": "string", "enum": ["Smooth", "Pixel art", "Old games"], "description": "Old games is pixel art from 8 sides that changes at once and grows in steps."},
            "size": {"type": "string", "enum": ["Small", "Medium", "Large"], "description": "How large the pictures are. Large ones take more memory."},
            "choices": {"type": "object", "description": "What some things become, by their names from only_look, for example Tower: Stays 3D.", "additionalProperties": {"type": "string", "enum": ["Fake 3D", "Flat picture", "Stays 3D"]}},
            "show": {"type": "boolean", "description": "Only switches what the editor shows, without changing the scene: true for the sprites, false for the models, to compare them."},
            "back": {"type": "boolean", "description": "Takes the sprites off all objects again."}
        }"#,
        run: fake_scene::run,
    },
    Tool {
        name: "texture_get",
        about: "Textures of the texture generator. Without a name, lists those of the project, and all kinds, looks and covers there are. With a name, shows its recipe with all values, its images and its material.",
        input: r#""properties": {"texture": {"type": "string", "description": "Such as Old wall, or textures/Old wall.texture.ron."}}"#,
        run: textures::get,
    },
    Tool {
        name: "texture_set",
        about: "Draws a texture that repeats without a seam (grass, bricks, dirt, snow, ice, lava, planks and more), or changes one. No image model and no internet are needed. Writes images/<name>.png with its normal map, surface map (ambient occlusion, roughness, metallic), height map and, for lava, emission map, and materials/<name>.material.ron that uses them. Answers with a picture of it. With `object`, also puts the material on that object, repeated to fit its size. The same recipe always gives the same images. Look at the picture and adjust: colors, density, wear, a cover such as moss or snow.",
        input: r##""properties": {
            "texture": {"type": "string", "description": "The name of the texture. A new one is made if there is none."},
            "kind": {"type": "string", "description": "What it shows, such as Bricks, Grass, Cracked earth or Roof tiles. texture_get lists them. A new texture needs this. Another kind starts again with its usual values."},
            "look": {"type": "string", "enum": ["Realistic", "Stylized", "Low poly", "Pixel art"], "description": "Stylized if left out. Choose what fits the game."},
            "colors": {"type": "array", "items": {"type": ["string", "null"]}, "description": "Up to three colors such as #a0522d, in the order that texture_get lists for the kind. null leaves one as it is."},
            "cover": {"type": "string", "enum": ["Nothing", "Moss", "Snow", "Dirt", "Sand", "Water", "Plaster"], "description": "What lies on top of it."},
            "change": {"type": "string", "description": "Only the fields to change. All of them: (seed: 1 for another variation, size: 1024 pixels (pixel art: 16 to 128), across: 4 parts side by side, meters: 1.2 for how wide the image is in the world, variety: 0.0 to 1.0 of different colors, gaps: 0.0 to 1.0, relief: 0.0 to 3.0 for how high it is, wear: 0.0 to 1.0, polish: -1.0 dry to 1.0 wet, glow: 1.0 for lava, cover_amount: 0.0 to 1.0, cover_color: Some((0.3, 0.4, 0.2)))."},
            "object": {"type": ["string", "integer"], "description": "Also put its material on this object of the scene, by its number or name."},
            "replace": {"type": "boolean", "description": "Also replace images of the same name that somebody painted on. Only if the user agrees."}
        }, "required": ["texture"]"##,
        run: textures::set,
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
        about: "Changes a material, or makes a new one. Only the fields that are given change. Colors are linear, not sRGB. Built-in materials cannot be changed: make a copy with `from`. For a surface with code of its own, write a file such as shaders/glass.wgsl into the project (see the real-engine skill) and name it: (shader: Some(\"shaders/glass.wgsl\"), values: {\"fill\": 0.5, \"tint\": (0.8, 0.1, 0.1, 1.0)}, images: {\"dirt\": \"images/dirt.png\"}). Values and images that are not named stay as they are, and the answer tells mistakes in the file. For fur on an animal, a hat or a rug: (fur: (length: 0.04)). Give a material to an object with object_change and the component MeshRenderer, field material.",
        input: r#""properties": {
            "material": {"type": "string", "description": "Such as materials/rock.material.ron, or just rock."},
            "from": {"type": "string", "description": "For a new material: the material to copy, such as water, grass, fur, \"snow and ice\", toon or one of the project's."},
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
        input: r#""properties": {"change": {"type": "string", "description": "As shown by environment_get, for example (fog_density: 0.01, look: (bloom: 0.4, saturation: 1.2)). air_light shows beams of the sun and lamps in the air, from 0 to 2. In look, blur is the blur of a camera lens, focus the distance in meters that is sharp (0 looks at the middle of the picture), and adaptation lets the eye get used to dark and bright places."}}, "required": ["change"]"#,
        run: environment_set,
    },
    Tool {
        name: "light_bake",
        about: "Finds out how light bounces off everything that stands still, so that rooms are lit by the sun on their floor and shade takes on the colors around it. Needs an object with the component BouncedLight in the middle of the place, with `size` in meters a little larger than it; its `spacing` is how fine the light is. Writes light/<scene>.light into the project and uses it at once. Do it again after things were moved or lights changed. Works in the background: if it is not finished with the answer, ask with `status`.",
        input: r#""properties": {
            "quick": {"type": "boolean", "description": "A rough first look. False if left out."},
            "status": {"type": "boolean", "description": "Only say how far it is."}
        }"#,
        run: light::bake,
    },
    Tool {
        name: "sky_set",
        about: "Gives the scene a ready-made sky with clouds, stars or northern lights, and the scene's sun the color, strength and height that belong to it. Adjust it with environment_set, field `skybox`, where a panorama image of the project can be set too. A time of the day that the scene has is taken away, see time_set.",
        input: r#""properties": {"sky": {"enum": ["Clear", "Fair", "Overcast", "Storm", "Golden hour", "Sunset", "Night", "Aurora", "Candy"]}}, "required": ["sky"]"#,
        run: sky_set,
    },
    Tool {
        name: "time_set",
        about: "Gives the scene a time of the day, a season and weather: the sun, the sky, the light, fog, rain and snow follow them. It is the component DayCycle on the scene's sun, which scripts can change too. Only what is given changes. New 3D scenes start with the user's local time.",
        input: r#""properties": {
            "time": {"description": "Morning, Day, Evening, Night, or an hour from 0 to 24.", "type": ["string", "number"]},
            "season": {"enum": ["Spring", "Summer", "Autumn", "Winter"]},
            "weather": {"enum": ["Clear", "Fair", "Overcast", "Rain", "Storm", "Snow", "Fog"]},
            "minutes": {"type": "number", "description": "How many minutes a whole day takes in the game. 0 stops the time."},
            "season_days": {"type": "number", "description": "After how many days the next season begins. 0 keeps the season."},
            "weather_hours": {"type": "number", "description": "After how many hours of the game another weather comes. 0 keeps the weather."},
            "real_time": {"type": "boolean", "description": "Takes the hour and the season from the clock of whoever plays."},
            "off": {"type": "boolean", "description": "Takes the time of the day away. The scene has its own sky again."}
        }"#,
        run: time_set,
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
        name: "view_show",
        about: "Brings a tab of the editor to the front for the user, such as the Game tab before you play. `room` says how much space it gets: `panel` is its usual place beside the others, `window` fills the editor with it, and `screen` covers the whole screen. `interface` shows or hides the game's interface in the scene view. It shows by itself in 2D and in scenes that have nothing else.",
        input: r#""properties": {
            "tab": {"enum": ["Scene", "Game", "Nodes", "Input", "Hierarchy", "Inspector", "Assets", "Library", "Interface", "Console"]},
            "room": {"enum": ["panel", "window", "screen"]},
            "interface": {"type": "boolean"}
        }"#,
        run: view_show,
    },
    Tool {
        name: "view_picture",
        about: "Takes a picture and returns it. `scene` is the scene view with the editor's camera (with the interface if it shows there, see view_show), `game` is what the game's camera shows with the interface, and `window` is the whole editor as the user sees it. Look at the result after every change that can be seen.",
        input: r#""properties": {
            "view": {"enum": ["scene", "game", "window"]},
            "width": {"type": "integer"},
            "height": {"type": "integer"}
        }, "required": ["view"]"#,
        run: view_picture,
    },
    Tool {
        name: "game_start",
        about: "Starts the game inside the editor, from the open scene. The scene cannot be changed while it runs. For a game over the network, `players` opens windows of their own for more players on this computer, which play the same scene and close with game_stop; what their scripts print is in console_read as `Player 2: …`. `delay`, `jitter` (seconds) and `loss` (0 to 1) make the network between them as bad as wanted. They stay set until they are given again.",
        input: r#""properties": {
            "players": { "type": "integer", "minimum": 1, "maximum": 4, "description": "All players together. 1 is only the game in the editor." },
            "delay": { "type": "number", "description": "How long a message takes each way, such as 0.08." },
            "jitter": { "type": "number", "description": "By how much that changes, such as 0.02." },
            "loss": { "type": "number", "description": "The share of messages that gets lost, such as 0.02." }
        }"#,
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
        about: "Shows the newest messages of the editor's console: problems in scenes and scripts, and what scripts print, with the object in brackets whose script wrote it.",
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
