//! The icons of the editor, from Phosphor. They are letters of a font, so they
//! can be part of any text.

use egui::Color32;
pub use egui_phosphor::regular::*;
use real_runtime::AssetKind;

use crate::document::Node;
use crate::gizmo::Tool;
use crate::theme::*;
use crate::workspace::Tab;

pub fn of_asset(kind: AssetKind) -> &'static str {
    match kind {
        AssetKind::Scene => FILM_SLATE,
        AssetKind::Prefab => PACKAGE,
        AssetKind::Model => CUBE,
        AssetKind::Material => PALETTE,
        AssetKind::Image => IMAGE,
        AssetKind::Sound => SPEAKER_HIGH,
        AssetKind::Script => CODE,
        AssetKind::Shader => SPHERE,
        AssetKind::Font => TEXT_AA,
        AssetKind::Geometry => GRAPH,
        AssetKind::Terrain => MOUNTAINS,
        AssetKind::Light => LIGHTBULB_FILAMENT,
        AssetKind::Tilemap => CHECKERBOARD,
        AssetKind::Tileset => GRID_NINE,
        AssetKind::Sprite => CAMERA,
        AssetKind::Texture => WALL,
        AssetKind::Input => KEYBOARD,
    }
}

/// Scripts made of nodes look different from written ones.
pub fn of_script(file: &str) -> &'static str {
    match real_script::is_nodes(file) {
        true => GRAPH,
        false => CODE,
    }
}

pub fn of_tool(tool: Tool) -> &'static str {
    match tool {
        Tool::Select => CURSOR,
        Tool::Move => ARROWS_OUT_CARDINAL,
        Tool::Rotate => ARROWS_CLOCKWISE,
        Tool::Scale => RESIZE,
        Tool::Shape => SHOVEL,
    }
}

pub fn asset_color(kind: AssetKind) -> Color32 {
    match kind {
        AssetKind::Scene => APRICOT,
        AssetKind::Prefab => BLUE,
        AssetKind::Model => CYAN,
        AssetKind::Material => PINK,
        AssetKind::Image => GREEN,
        AssetKind::Sound => PURPLE,
        AssetKind::Script => YELLOW,
        AssetKind::Shader => CYAN,
        AssetKind::Font => GRAY,
        AssetKind::Geometry => CYAN,
        AssetKind::Terrain => GREEN,
        AssetKind::Light => YELLOW,
        AssetKind::Tilemap => LIME,
        AssetKind::Tileset => APRICOT,
        AssetKind::Sprite => LIME,
        AssetKind::Texture => APRICOT,
        AssetKind::Input => PURPLE,
    }
}

pub fn of_tab(tab: Tab) -> (&'static str, Color32) {
    match tab {
        Tab::Scene => (CUBE_FOCUS, CYAN),
        Tab::Game => (GAME_CONTROLLER, GREEN),
        Tab::Nodes => (GRAPH, YELLOW),
        Tab::Input => (KEYBOARD, PURPLE),
        Tab::Hierarchy => (TREE_STRUCTURE, APRICOT),
        Tab::Inspector => (SLIDERS_HORIZONTAL, BLUE),
        Tab::Assets => (FOLDERS, AMBER),
        Tab::Library => (STOREFRONT, GREEN),
        Tab::Interface => (LAYOUT, PINK),
        Tab::Console => (TERMINAL_WINDOW, PURPLE),
    }
}

/// The groups of ready-made interface parts.
pub fn of_part_group(name: &str) -> &'static str {
    match name {
        "Buttons" => CURSOR_CLICK,
        "Settings" => TOGGLE_RIGHT,
        "Show" => HEARTBEAT,
        "Boxes" => APP_WINDOW,
        "Screens" => MONITOR,
        _ => SHAPES,
    }
}

/// What a component is about.
pub fn of_component(name: &str) -> (&'static str, Color32) {
    match name {
        "Transform" => (ARROWS_OUT_CARDINAL, APRICOT),
        "Camera" => (VIDEO_CAMERA, BLUE),
        "DirectionalLight" => (SUN, YELLOW),
        "DayCycle" => (SUN_HORIZON, APRICOT),
        "PointLight" | "SpotCone" | "Light2d" => (LIGHTBULB, YELLOW),
        "BouncedLight" => (LIGHTBULB_FILAMENT, APRICOT),
        "Shadow2d" | "ObjectShadow" => (MOON, GRAY),
        "MeshRenderer" => (CUBE, CYAN),
        "Plant" => (TREE, GREEN),
        "ShaderValues" => (SPHERE, CYAN),
        "GeometryNodes" => (GRAPH, CYAN),
        "Terrain" => (MOUNTAINS, GREEN),
        "Tilemap" => (CHECKERBOARD, LIME),
        "Pathway" => (PATH, APRICOT),
        "Car" => (CAR, PINK),
        "Ship" => (SAILBOAT, BLUE),
        "Airplane" => (AIRPLANE_TILT, PINK),
        "PlanePhysics" => (AIRPLANE_IN_FLIGHT, GREEN),
        "CarPhysics" => (STEERING_WHEEL, GREEN),
        "TireMarks" => (TIRE, APRICOT),
        "Footsteps" => (FOOTPRINTS, APRICOT),
        "Meltable" => (FIRE, APRICOT),
        "Sprite" => (IMAGE, GREEN),
        "SpriteAnimation" => (FILM_STRIP, GREEN),
        "SpriteMoves" => (PERSON_SIMPLE_RUN, GREEN),
        "SpriteFoot" => (FOOTPRINTS, GREEN),
        "Standing" => (PERSON_SIMPLE, GREEN),
        "SpriteViews" | "Fake3d" => (ARROWS_CLOCKWISE, GREEN),
        "Parallax" => (MOUNTAINS, GREEN),
        "CameraPicture" | "Screen" | "Camera for a screen" => (MONITOR, BLUE),
        "Layers" | "DrawOrder" => (STACK, BLUE),
        "OwnLight" => (SUN, BLUE),
        "AnimationPlayer" | "AnimationStates" => (PERSON_SIMPLE_RUN, PINK),
        "ParticleEmitter" => (SPARKLE, APRICOT),
        "Scripts" => (CODE, YELLOW),
        "Events" => (LIGHTNING, APRICOT),
        "RigidBody" | "Velocity" | "ExternalForces" => (ATOM, GREEN),
        "Collider" | "MeshCollider" => (BOUNDING_BOX, GREEN),
        "CharacterController" => (PERSON_SIMPLE_WALK, GREEN),
        "Limbs" => (HAND_GRABBING, PINK),
        "Swimming" => (PERSON_SIMPLE_SWIM, BLUE),
        "Climbing" => (LADDER, PINK),
        "Climbable" => (LADDER_SIMPLE, APRICOT),
        "Mount" => (HORSE, APRICOT),
        "Networked" => (SHARE_NETWORK, BLUE),
        "NavAgent" => (PERSON_SIMPLE_HIKE, CYAN),
        "NavLink" => (ARROW_ARC_RIGHT, PINK),
        "NavObstacle" => (TRAFFIC_CONE, APRICOT),
        "Dimension" => (STACK, GRAY),
        "AudioSource" => (SPEAKER_HIGH, PURPLE),
        "AudioListener" => (EAR, PURPLE),
        "Presence" => (WIND, GREEN),
        "SnowTrail" => (SNOWFLAKE, CYAN),
        "EdgeBlend" => (DROP_HALF, CYAN),
        "Text2d" => (TEXT_AA, GREEN),
        "UiElement" => (FRAME_CORNERS, PINK),
        "UiPanel" => (RECTANGLE, PINK),
        "UiButton" => (CURSOR_CLICK, PINK),
        "UiBar" => (SLIDERS_HORIZONTAL, PINK),
        "UiList" => (LIST, PINK),
        "UiText" => (TEXT_T, PINK),
        "UiIcon" => (SHAPES, PINK),
        "UiStyle" | "UiTheme" => (PALETTE, PINK),
        "UiToggle" => (TOGGLE_RIGHT, PINK),
        "UiChoice" => (CARET_CIRCLE_DOWN, PINK),
        "UiField" => (TEXTBOX, PINK),
        "UiScroll" => (SCROLL, PINK),
        "UiWindow" => (APP_WINDOW, PINK),
        "UiOpen" => (DOOR_OPEN, PINK),
        "UiFade" => (GRADIENT, PINK),
        "UiHint" => (CHAT_CENTERED_TEXT, PINK),
        "Prop" => (TREASURE_CHEST, APRICOT),
        "Figure" => (PERSON, PINK),
        _ => (PUZZLE_PIECE, GRAY),
    }
}

/// What an object mainly is.
pub fn of_node(node: &Node) -> (&'static str, Color32) {
    if node.prefab.is_some() {
        return (PACKAGE, BLUE);
    }
    // The most telling one first.
    let telling = [
        "Camera",
        "CameraPicture",
        "DirectionalLight",
        "PointLight",
        "Light2d",
        "BouncedLight",
        "ParticleEmitter",
        "GeometryNodes",
        "Terrain",
        "Tilemap",
        "Meltable",
        "AudioSource",
        "NavAgent",
        "NavLink",
        "UiWindow",
        "UiField",
        "UiChoice",
        "UiToggle",
        "UiButton",
        "UiBar",
        "UiScroll",
        "UiList",
        "UiText",
        "UiIcon",
        "UiPanel",
        "UiElement",
        "Text2d",
        "Sprite",
        "Plant",
        "Pathway",
        "Car",
        "Airplane",
        "Ship",
        "Prop",
        "Figure",
        "MeshRenderer",
        "NavObstacle",
    ];
    if let Some(prop) = node.components.get("Prop") {
        if let Ok(prop) = prop.into_rust::<real_props::Prop>() {
            return of_template(prop.kind.name());
        }
    }
    let link = node.components.get("NavLink");
    if link.is_some_and(|link| link.get_ron().contains("Climb")) {
        return (LADDER_SIMPLE, PINK);
    }
    let has = |name: &&&str| node.components.contains_key(**name);
    let found = telling.iter().find(has);
    found.map_or((CUBE_TRANSPARENT, GRAY), |name| of_component(name))
}

/// The groups of the Create menu, and what is in them.
pub fn of_template(name: &str) -> (&'static str, Color32) {
    match name {
        "Empty" => (CUBE_TRANSPARENT, GRAY),
        "3D" | "Cube" => (CUBE, CYAN),
        "Sphere" | "Falling ball" => (CIRCLE, CYAN),
        "Cylinder" => (CYLINDER, CYAN),
        "Capsule" => (PILL, CYAN),
        "Ring" => (CIRCLE_NOTCH, CYAN),
        "Plane" => (SQUARE, CYAN),
        "Water" => (WAVES, BLUE),
        "Grass" | "Grass tufts" | "Long grass" => (GRAINS, GREEN),
        "Things" | "Chest" => (TREASURE_CHEST, APRICOT),
        "Figures" | "Person" => (PERSON, PINK),
        "Explorer" => (COMPASS, PINK),
        "Hiker" => (BACKPACK, PINK),
        "Farmer" => (COWBOY_HAT, PINK),
        "Wizard" => (MAGIC_WAND, PINK),
        "Barber" => (SCISSORS, PINK),
        "Strong person" => (PERSON_ARMS_SPREAD, PINK),
        "Child" => (PERSON_SIMPLE, PINK),
        "Crab" => (SHRIMP, PINK),
        "Horse" | "Horse to ride" => (HORSE, APRICOT),
        "Spiky ball" => (VIRUS, PINK),
        "Crate" => (PACKAGE, APRICOT),
        "Barrel" | "Metal drum" => (CYLINDER, APRICOT),
        "Rock" => (POLYGON, GRAY),
        "Grass block" | "Platform" => (WALL, GREEN),
        "Leafy block" => (LEAF, APRICOT),
        "Earth platform" => (FLOWER_TULIP, GREEN),
        "Stone platform" => (WALL, GRAY),
        "Wooden platform" => (ROWS, APRICOT),
        "Ice block" => (SNOWFLAKE, CYAN),
        "Coin" => (COIN, YELLOW),
        "Torch" => (FLAME, APRICOT),
        "Fire bowl" => (CAMPFIRE, APRICOT),
        "Door" => (DOOR, APRICOT),
        "Window" => (FRAME_CORNERS, APRICOT),
        "Spikes" => (TRIANGLE, YELLOW),
        "Ruin" => (COLUMNS, GRAY),
        "Bare tree" => (TREE, APRICOT),
        "Raft" => (ROWS, APRICOT),
        "Jetty" => (BRIDGE, APRICOT),
        "Domino" => (DICE_FIVE, GRAY),
        "Tilemap" => (CHECKERBOARD, LIME),
        "Plants" | "Tree" => (TREE, GREEN),
        "Fir" => (TREE_EVERGREEN, GREEN),
        "Snowy fir" => (TREE_EVERGREEN, CYAN),
        "Autumn tree" => (TREE, APRICOT),
        "Blossoming tree" => (FLOWER_TULIP, PINK),
        "Bush" => (PLANT, GREEN),
        "Ground" | "Hills" => (MOUNTAINS, GREEN),
        "Flat ground" => (SQUARE, GREEN),
        "Cliffs and river" => (WAVES, BLUE),
        "Rock arch and tunnels" => (BRIDGE, APRICOT),
        "Melting" | "Meltable rock" => (FIRE, APRICOT),
        "Walking" | "Walking figure" | "Walking figure (2D)" => (PERSON_SIMPLE_HIKE, CYAN),
        "Jump" => (ARROW_ARC_RIGHT, PINK),
        "Ladder" => (LADDER_SIMPLE, PINK),
        "No-go area" => (TRAFFIC_CONE, APRICOT),
        "Paths" | "Footpath" | "Sandy path" | "Snowy path" => (PATH, APRICOT),
        "Cobbled path" | "Gravel path" => (WALL, GRAY),
        "Road" | "Race track" | "Pavement" => (ROAD_HORIZON, GRAY),
        "Vehicles" | "Small car" => (CAR, PINK),
        "Go-kart" | "Sports car" => (CAR_PROFILE, PINK),
        "Off-roader" => (JEEP, GREEN),
        "Pickup" => (TRUCK, BLUE),
        "Van" => (VAN, YELLOW),
        "Airplane" | "Biplane" => (AIRPLANE_TILT, PINK),
        "Stunt plane" => (AIRPLANE_TILT, YELLOW),
        "Jet" => (AIRPLANE_IN_FLIGHT, BLUE),
        "Pirate ship" | "Sailing ship" => (SAILBOAT, BLUE),
        "Sloop" => (BOAT, BLUE),
        "Path tiles" | "Straight path" | "Path bend" | "Path crossing" => (PATH, APRICOT),
        "Railway track" | "Railway bend" => (TRAIN_SIMPLE, APRICOT),
        "Path edges" | "Stones" | "Cobblestones" | "Dirt bank" => (WALL, APRICOT),
        "Snow bank" | "Ice" => (SNOWFLAKE, CYAN),
        "2D" | "Sprite" | "Solid block" => (IMAGE, GREEN),
        "Physics" => (ATOM, GREEN),
        "Falling box" | "Falling block (2D)" => (CUBE, GREEN),
        "Light" | "Point light" | "Spotlight" | "Lamp (2D)" => (LIGHTBULB, YELLOW),
        "Bounced light" => (LIGHTBULB_FILAMENT, APRICOT),
        "Sun (2D)" | "Surroundings (2D)" => (SUN, YELLOW),
        "Sun" => (SUN, YELLOW),
        "Camera" | "3D camera" | "2D camera" => (VIDEO_CAMERA, BLUE),
        "Sound" => (SPEAKER_HIGH, PURPLE),
        "Interface" => (FRAME_CORNERS, PINK),
        "Text" => (TEXT_T, PINK),
        "Text (2D)" | "Letter picture" => (TEXT_AA, GREEN),
        "Icon" => (SHAPES, PINK),
        "Panel" => (RECTANGLE, PINK),
        "Image" => (IMAGE, PINK),
        "Button" => (CURSOR_CLICK, PINK),
        "Bar" | "Slider" => (SLIDERS_HORIZONTAL, PINK),
        "List" => (LIST, PINK),
        _ => (SPARKLE, APRICOT),
    }
}

use crate::templates::{Angle, Camera, Finished, Game, Kind, Language, Platform};

pub fn of_kind(kind: Kind) -> (&'static str, Color32) {
    match kind {
        Kind::TwoD => (STACK, GREEN),
        Kind::ThreeD => (CUBE, CYAN),
    }
}

pub fn of_platform(platform: Platform) -> &'static str {
    match platform {
        Platform::Desktop => DESKTOP,
        Platform::Web => GLOBE,
        Platform::Mobile => DEVICE_MOBILE,
    }
}

pub fn of_game(game: Game) -> &'static str {
    match game {
        Game::Empty => SELECTION,
        Game::Platformer => PERSON_SIMPLE_RUN,
        Game::Shooter => CROSSHAIR,
        Game::Kart => STEERING_WHEEL,
        Game::Flying => AIRPLANE_TILT,
        Game::Blocks => WALL,
        Game::Adventure => COMPASS,
        Game::Puzzle => PUZZLE_PIECE,
        Game::Hybrid => STACK,
        Game::Room => ARMCHAIR,
    }
}

pub fn color_of_game(game: Game) -> Color32 {
    match game {
        Game::Empty => GRAY,
        Game::Platformer => GREEN,
        Game::Shooter => ERROR,
        Game::Kart => BLUE,
        Game::Flying => CYAN,
        Game::Blocks => APRICOT,
        Game::Adventure => YELLOW,
        Game::Puzzle => PURPLE,
        Game::Hybrid => APRICOT,
        Game::Room => GREEN,
    }
}

/// The icon of a finished game, and its color.
pub fn of_finished(finished: Finished) -> (&'static str, Color32) {
    match finished {
        Finished::Landscape => (ISLAND, GREEN),
        Finished::GemDigger => (SHOVEL, CYAN),
        Finished::Meltdown => (FIRE, ERROR),
        Finished::CoinRush => (COINS, YELLOW),
        Finished::GlyphMine => (TEXT_AA, APRICOT),
        Finished::CrateCrash => (USERS, BLUE),
        Finished::Race => (FLAG_CHECKERED, YELLOW),
        Finished::CoinParty => (WIFI_HIGH, PURPLE),
        Finished::SkyGarden => (CLOUD, CYAN),
        Finished::CustomShaders => (SPHERE, PINK),
        Finished::InterfaceParts => (LAYOUT, PINK),
    }
}

pub fn of_camera(camera: Camera) -> &'static str {
    match camera {
        Camera::FirstPerson => EYE,
        Camera::ThirdPerson => USER_FOCUS,
        Camera::Both => SWAP,
    }
}

pub fn of_language(language: Language) -> &'static str {
    match language {
        Language::Lua => CODE,
        Language::JavaScript => FILE_JS,
        Language::TypeScript => FILE_TS,
        Language::CSharp => FILE_C_SHARP,
        Language::Nodes => GRAPH,
    }
}

pub fn of_angle(angle: Angle) -> &'static str {
    match angle {
        Angle::Free => ARROWS_CLOCKWISE,
        Angle::Side => ARROWS_HORIZONTAL,
        Angle::TopDown => ARROW_LINE_DOWN,
        Angle::Isometric => PERSPECTIVE,
    }
}
