//! Painting a level with tiles, with every tool and in every state, in windows
//! from small to large.

use std::path::Path;

use egui::Event;
use real_engine::glam::IVec2;
use real_engine::input::{Input, KeyCode};
use real_engine::prelude::*;
use real_engine::render::ArtStyle;
use real_runtime::AssetKind;

use super::Robot;
use crate::templates::{platformer, Game, Kind, Recipe};
use crate::workspace::Action;

impl Robot {
    /// Where the middle of a tile is in the window.
    pub fn tile(&mut self, x: i32, y: i32) -> Result<egui::Pos2, String> {
        let place = self.workspace().tile_on_screen(IVec2::new(x, y));
        place.ok_or_else(|| "there is no tilemap".into())
    }

    /// Chooses a tile of the palette by a click, if it is in sight.
    fn choose(&mut self, name: &str) -> Result<(), String> {
        let spot = self.spot(&format!("tile {name}"))?;
        self.click(spot);
        Ok(())
    }

    fn drag_tiles(&mut self, from: (i32, i32), to: (i32, i32)) -> Result<(), String> {
        let (from, to) = (self.tile(from.0, from.1)?, self.tile(to.0, to.1)?);
        self.drag(from, to);
        Ok(())
    }

    /// Holds the button from one tile to another.
    fn hold_tiles(&mut self, from: (i32, i32), to: (i32, i32)) -> Result<(), String> {
        let (from, to) = (self.tile(from.0, from.1)?, self.tile(to.0, to.1)?);
        self.point(from);
        self.button(true);
        self.point(from + (to - from) * 0.5);
        self.point(to);
        Ok(())
    }

    fn close_menu(&mut self) {
        let key = Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame(vec![key], None);
        self.wait(2);
    }
}

pub fn tour(robot: &mut Robot, folder: &Path, sizes: &[(u32, u32)]) -> Result<(), String> {
    for &(width, height) in sizes {
        robot.size = (width, height);
        let project = folder.join(format!("project-{}-tiles-{width}", std::process::id()));
        let recipe = Recipe::new("Tiles", Kind::TwoD, Game::Empty);
        robot.editor.create(&project, &recipe);
        robot.wait(3);
        let name = |what: &str| folder.join(format!("{width}-{what}.png"));

        let tool = robot.spot("tool Shape")?;
        robot.click(tool);
        robot.wait(3);
        robot.save_picture(&name("01-none"))?;
        let create = robot.spot("create tilemap")?;
        robot.click(create);
        robot.wait(10);
        robot.save_picture(&name("02-new"))?;

        if width < 1000 {
            // The panel is in front of the left half of a small view.
            let camera = &mut robot.workspace().camera;
            camera.look_at(Vec3::new(-2.0, 0.0, 0.0), 3.0);
        }
        // The ground with one large rectangle, held for a picture.
        let rectangle = robot.spot("tiles rectangle")?;
        robot.click(rectangle);
        robot.choose("grass")?;
        robot.hold_tiles((0, -4), (8, -2))?;
        robot.save_picture(&name("03-rectangle"))?;
        robot.button(false);
        robot.wait(3);
        robot.hold_tiles((3, -1), (6, 0))?;
        robot.button(false);
        let pencil = robot.spot("tiles pencil")?;
        robot.click(pencil);
        robot.choose("slope")?;
        robot.drag_tiles((2, -1), (2, -1))?;
        robot.drag_tiles((3, 1), (3, 1))?;
        let mirror = robot.spot("mirror tile")?;
        robot.click(mirror);
        robot.drag_tiles((7, -1), (7, -1))?;
        let at = robot.tile(8, 1)?;
        robot.point(at);
        robot.save_picture(&name("04-mirrored"))?;
        robot.workspace().tiles.turn = Default::default();
        robot.workspace().tiles.tile = "planks".into();
        robot.drag_tiles((-2, 1), (0, 1))?;
        robot.workspace().tiles.tile = "stone".into();
        robot.workspace().tiles.wide = 3;
        robot.hold_tiles((-1, -4), (3, -4))?;
        robot.save_picture(&name("05-wide"))?;
        robot.button(false);
        robot.wait(1);

        let fill = robot.spot("tiles fill")?;
        robot.click(fill);
        robot.workspace().tiles.tile = "brick".into();
        let at = robot.tile(5, 0)?;
        robot.click(at);
        robot.wait(2);
        robot.save_picture(&name("06-fill"))?;
        robot.workspace().undo();
        robot.wait(2);

        let eraser = robot.spot("tiles eraser")?;
        robot.click(eraser);
        robot.workspace().tiles.wide = 2;
        robot.hold_tiles((-1, -3), (0, -3))?;
        robot.save_picture(&name("07-eraser"))?;
        robot.button(false);
        robot.wait(1);
        robot.workspace().tiles.wide = 1;

        // Something behind and in front.
        if robot.workspace().spot("layer Behind").is_some() {
            let behind = robot.spot("layer Behind")?;
            robot.click(behind);
        } else {
            robot.workspace().tiles.layer = "Behind".into();
        }
        robot.workspace().tiles.tile = "wall".into();
        robot.workspace().tiles.way = crate::tiles::Way::Rectangle;
        robot.drag_tiles((-1, -3), (0, -2))?;
        robot.workspace().tiles.way = crate::tiles::Way::Pencil;
        for (tile, at) in [
            ("tuft", (0, -1)),
            ("flower", (-1, -1)),
            ("bush", (1, -1)),
            ("fence", (4, 1)),
            ("crystal", (5, 1)),
            ("sign", (8, -1)),
        ] {
            robot.workspace().tiles.tile = tile.into();
            robot.drag_tiles(at, at)?;
        }
        let pick = robot.spot("tiles pick")?;
        robot.click(pick);
        let at = robot.tile(-1, 1)?;
        robot.point(at);
        robot.save_picture(&name("08-pick"))?;
        robot.click(at);
        assert_eq!(robot.workspace().tiles.tile, "planks");
        let solids = robot.spot("show solids")?;
        robot.click(solids);
        let away = robot.tile(3, 3)?;
        robot.point(away);
        robot.wait(2);
        robot.save_picture(&name("09-solids"))?;
        let solids = robot.spot("show solids")?;
        robot.click(solids);

        // Menus and lists.
        if let Ok(settings) = robot.spot("settings Ground") {
            robot.click(settings);
            robot.wait(5);
            robot.save_picture(&name("10-layer"))?;
            robot.close_menu();
            if let Ok(eye) = robot.spot("eye Behind") {
                robot.click(eye);
                robot.wait(2);
                robot.save_picture(&name("10-hidden"))?;
                robot.workspace().undo();
            }
        }
        let add = robot.spot("add layer")?;
        robot.click(add);
        robot.wait(5);
        robot.save_picture(&name("11-add-layer"))?;
        robot.close_menu();
        let sets = robot.spot("tileset")?;
        robot.click(sets);
        robot.wait(5);
        robot.save_picture(&name("12-tilesets"))?;
        robot.close_menu();

        // What the tiles of the image do.
        let change = robot.spot("change tileset")?;
        robot.click(change);
        robot.wait(5);
        robot.save_picture(&name("13-window"))?;
        let slope = robot.spot("cell slope")?;
        robot.click(slope);
        robot.wait(5);
        robot.save_picture(&name("14-slope"))?;
        if let Ok(solid) = robot.spot("tile solid") {
            robot.click(solid);
            robot.wait(5);
            robot.save_picture(&name("15-solid"))?;
            robot.close_menu();
        }
        robot.workspace().dialog = None;
        robot.wait(2);
        let own = robot.workspace().new_tileset("tiles/meadow_normal.png");
        robot.wait(5);
        robot.save_picture(&name("16-own-image"))?;
        robot.workspace().dialog = None;
        let map = robot.workspace().painted_tilemap();
        let (id, _) = map.ok_or("no tilemap")?;
        robot.workspace().edit_map(id, |map| map.tileset = own);
        robot.wait(5);
        robot.save_picture(&name("17-without-names"))?;
        robot.workspace().undo();
        robot.wait(2);

        robot.workspace().tool = crate::gizmo::Tool::Move;
        robot.workspace().save();
        robot.wait(2);
        robot.save_picture(&name("18-object"))?;
        robot.workspace().run(Action::Focus);
        robot.show_folder(AssetKind::Tilemap, folder)?;
        robot.save_picture(&name("19-files"))?;
        robot.show_folder(AssetKind::Tileset, folder)?;
        robot.save_picture(&name("20-sets"))?;
    }
    Ok(())
}

/// Runs through the preset that stands on tiles, in both styles.
pub fn preset(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    robot.size = (1600, 900);
    let project = folder.join(format!("project-{}-run", std::process::id()));
    let recipe = Recipe::new("Run", Kind::TwoD, Game::Platformer);
    robot.editor.create(&project, &recipe);
    robot.wait(5);
    robot.save_picture(&folder.join("run-editor.png"))?;
    for (style, name) in [
        (ArtStyle::Stylized, "stylized"),
        (ArtStyle::PixelArt, "pixel"),
    ] {
        robot.workspace().start();
        robot.wait(5);
        let world = &mut robot.workspace().shown().app.world;
        world.insert_resource(style);
        robot.wait(20);
        let mut places = [-4.0, 6.0, 9.0, 12.0, 18.0, 23.0, 28.0].iter().peekable();
        for _ in 0..600 {
            let Some(place) = places.peek() else {
                break;
            };
            let world = &mut robot.workspace().shown().app.world;
            let mut objects = world.query::<(&Name, &Transform)>();
            let (mut x, mut coins) = (0.0, Vec::new());
            for (name, transform) in objects.iter(world) {
                match name.as_str() {
                    "Player" => x = transform.translation.x,
                    "Coin" => coins.push(transform.translation),
                    _ => {}
                }
            }
            let arrived = x >= **place;
            let (right, jumps) = platformer::keys_at(x, &coins);
            let mut input = world.resource_mut::<Input>();
            input.set_key(KeyCode::KeyD, right);
            input.set_key(KeyCode::Space, jumps);
            if arrived {
                let file = format!("run-{name}-{place}.png");
                robot.save_game(&folder.join(file), (1600, 900), true)?;
                places.next();
            }
            robot.wait(1);
        }
        robot.workspace().stop();
        robot.wait(2);
    }
    Ok(())
}
