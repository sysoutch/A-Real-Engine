//! The pictures of 2D worlds. They are photographs of the things that 3D worlds are
//! made of, so both look alike. `cargo run -p real_editor -- --shot
//! crates/real_editor/templates/pictures art` takes them anew.

use std::fmt::Write;
use std::path::Path;

use real_engine::prelude::*;
use real_runtime::{Project, ProjectSettings};
use real_sprites::{Directions, Show, Source, SpriteRecipe, Studio, Take};

use super::build::{Brick, Build};
use super::looks::Look;
use super::options::{Game, Kind, Recipe};
use super::scene::Object;

#[path = "../../templates/pictures/list.rs"]
mod list;

/// One of the pictures, as `list.rs` has them.
pub struct Picture {
    pub name: &'static str,
    /// In meters.
    pub size: [f32; 2],
    /// Where the thing itself stands, from the middle of the picture.
    pub origin: [f32; 2],
    /// A `SpriteAnimation`, or nothing.
    pub moves: &'static str,
    pub files: &'static [(&'static str, &'static [u8])],
}

impl Picture {
    pub fn of(name: &str) -> &'static Self {
        let found = list::ALL.iter().find(|picture| picture.name == name);
        found.unwrap_or_else(|| panic!("there is no picture `{name}`"))
    }

    fn image(&self) -> &'static str {
        self.files[0].0
    }

    /// Those that some files of a project use, with their names in it.
    pub fn used(
        files: &[(String, String)],
    ) -> impl Iterator<Item = (&'static str, &'static [u8])> + '_ {
        let used = |picture: &&Self| files.iter().any(|(_, text)| text.contains(picture.image()));
        list::ALL
            .iter()
            .filter(used)
            .flat_map(|picture| picture.files.iter().copied())
    }
}

impl Object {
    /// Shows a picture `times` as large as the thing is, which stands where the object
    /// is. Call it after `at`.
    pub fn shows(self, name: &str, times: f32) -> Self {
        self.shows_in(name, times, [1.0; 3])
    }

    /// The same in another tone.
    pub fn shows_in(self, name: &str, times: f32, tone: [f32; 3]) -> Self {
        let [x, y] = Picture::of(name).origin.map(|side| side * times);
        let middle = self.place() - Vec3::new(x, y, 0.0);
        self.at(middle).toned(name, times, tone)
    }

    /// The picture alone, with its middle where the object is.
    pub fn pictured(self, name: &str, times: f32) -> Self {
        self.toned(name, times, [1.0; 3])
    }

    fn toned(self, name: &str, times: f32, tone: [f32; 3]) -> Self {
        let picture = Picture::of(name);
        let [width, height] = picture.size.map(|side| side * times);
        let color = match tone {
            [1.0, 1.0, 1.0] => String::new(),
            tone => format!(", color: {}", super::scene::color(tone)),
        };
        let shown = self.part(
            "Sprite",
            format!(
                "(image: Some({:?}), size: ({width:.3}, {height:.3}){color})",
                picture.image()
            ),
        );
        match picture.moves {
            "" => shown,
            moves => shown.part("SpriteAnimation", moves),
        }
    }
}

// ------------------------------------------------------------------ taking them

/// From the side, and from above at an angle.
const SIDE: f32 = 0.0;
const ABOVE: f32 = 38.0;
/// What stands on tiles has the same angle as those.
const TILES: f32 = 60.0;

struct Shot {
    name: &'static str,
    tilt: f32,
    turn: f32,
    /// Pixels per meter.
    fine: u32,
    show: Show,
    directions: Directions,
    /// How dark sides are that look away from the light.
    shade: f32,
    what: What,
}

enum What {
    /// Settings of one component.
    Part(&'static str, &'static str),
    Person,
    Made(fn(&mut Build)),
}

fn shot(name: &'static str, tilt: f32, fine: u32, what: What) -> Shot {
    Shot {
        name,
        tilt,
        turn: 0.0,
        fine,
        show: Show::Still,
        directions: Directions::One,
        shade: SpriteRecipe::default().shade,
        what,
    }
}

fn take(animation: &str, name: &str, pictures: u32) -> Take {
    Take {
        animation: animation.into(),
        name: name.into(),
        pictures,
        ..Take::default()
    }
}

/// Everything that 2D worlds show.
fn shots() -> Vec<Shot> {
    use What::{Made, Part, Person};
    let prop = |settings| Part("Prop", settings);
    let plant = |settings| Part("Plant", settings);
    let turns = |pictures| Show::Turn {
        pictures,
        pictures_per_second: 10.0,
    };
    let leap = Take {
        from: 0.45,
        ..take("Jump", "jump", 1)
    };
    let steps = Take {
        speed: 1.25,
        ..take("Run", "run", 8)
    };
    let mut shots = vec![
        Shot {
            turn: -90.0,
            show: Show::Animations(vec![take("Idle", "idle", 4), steps.clone(), leap]),
            ..shot("hero", SIDE, 96, Person)
        },
        Shot {
            turn: 180.0,
            show: Show::Animations(vec![take("Idle", "idle", 3), steps]),
            directions: Directions::Four,
            ..shot("walker", ABOVE, 96, Person)
        },
        Shot {
            show: turns(10),
            ..shot(
                "coin",
                SIDE,
                96,
                prop("(kind: Coin, size: (0.7, 0.7, 0.12))"),
            )
        },
        Shot {
            show: turns(8),
            ..shot("gem", SIDE, 96, Made(gem))
        },
        shot("target", SIDE, 96, Made(target)),
        Shot {
            turn: 180.0,
            ..shot("slime", ABOVE, 96, Made(|build| build.slime([0.0, 0.0])))
        },
        Shot {
            shade: 0.3,
            ..shot(
                "block_above",
                TILES,
                96,
                Made(|build| {
                    build.block_of(Brick::Wood, [0.0, 0.0], 0.0);
                }),
            )
        },
        Shot {
            turn: -90.0,
            ..shot("hangar", SIDE, 24, Made(|build| build.airport()))
        },
        shot("sign", ABOVE, 96, Made(|build| build.sign([0.0, 0.0], ""))),
        shot(
            "mark",
            TILES,
            96,
            Made(|build| {
                build.mark("Mark", Look::Mark, [0.0, 0.0], 0.8);
            }),
        ),
        shot("cloud", SIDE, 32, Made(cloud)),
        shot("isle", SIDE, 20, Made(isle)),
        shot("ball", SIDE, 96, Made(ball)),
        shot(
            "crate",
            ABOVE,
            96,
            prop("(kind: Crate, size: (0.92, 0.72, 0.62))"),
        ),
        shot(
            "wide_crate",
            ABOVE,
            96,
            prop("(kind: Crate, seed: 2, size: (2.0, 0.9, 1.3))"),
        ),
        shot(
            "brick",
            SIDE,
            96,
            Made(|build| {
                build.block_of(Brick::Wood, [0.0, 0.0], 0.0);
            }),
        ),
    ];
    for (name, settings) in [
        ("tree", "(kind: Leafy, height: 4.4)"),
        ("fir", "(kind: Fir, height: 5)"),
        (
            "blossom",
            "(kind: Leafy, seed: 2, height: 4.2, leaf_color: (0.86, 0.36, 0.46), blossoms: 0.6)",
        ),
        ("bush", "(kind: Bush)"),
    ] {
        shots.push(shot(name, SIDE, 64, plant(settings)));
    }
    for (name, settings) in [
        ("tree_above", "(kind: Leafy, height: 3.6, width: 3.4)"),
        ("fir_above", "(kind: Fir, height: 4.2, width: 2.8)"),
        ("orange_tree", "(kind: Leafy, seed: 4, height: 3.6, width: 3.4, leaf_color: (0.85, 0.27, 0.02))"),
        ("yellow_tree", "(kind: Leafy, height: 3.4, width: 3.3, leaf_color: (0.80, 0.42, 0.03))"),
        ("blossom_above", "(kind: Leafy, seed: 2, height: 3.4, width: 3.3, leaf_color: (0.86, 0.36, 0.46), blossoms: 0.6)"),
        ("snowy_fir", "(kind: Fir, seed: 2, height: 4, width: 2.8, snow: 0.75)"),
        ("bush_above", "(kind: Bush)"),
        ("snowy_bush", "(kind: Bush, snow: 0.7, blossoms: 0)"),
    ] {
        shots.push(shot(name, ABOVE, 64, plant(settings)));
    }
    for (name, settings) in [
        ("rock", "(kind: Rock, size: (1.3, 0.9, 1.0))"),
        (
            "snowy_rock",
            "(kind: Rock, seed: 2, size: (1.3, 0.9, 1.0), top: Snow)",
        ),
        ("barrel", "(kind: Barrel)"),
        ("drum", "(kind: Drum)"),
        ("chest", "(kind: Chest, open: 0.8)"),
        ("ruin", "(kind: Ruin)"),
        ("fire_bowl", "(kind: Brazier)"),
    ] {
        shots.push(shot(name, ABOVE, 80, prop(settings)));
    }
    shots
}

fn gem(build: &mut Build) {
    let corner_up = Quat::from_rotation_x((1.0 / 2.0_f32.sqrt()).atan())
        * Quat::from_rotation_z(std::f32::consts::FRAC_PI_4);
    let gem = Object::new("Gem")
        .at(Vec3::Y * 0.4)
        .rotation(corner_up)
        .scale(0.42, 0.42, 0.42);
    let gem = build.mesh(gem, "cube", Look::Gem);
    build.scene.add(gem);
}

fn target(build: &mut Build) {
    // Looks at the camera.
    build.target([0.0, 1.0], [0.9, 0.9], 1.1);
}

fn ball(build: &mut Build) {
    let ball = Object::new("Ball").scale(0.3, 0.3, 0.3);
    let ball = build.mesh(ball, "sphere", Look::Accent);
    build.scene.add(ball);
}

fn cloud(build: &mut Build) {
    for ([x, y], size) in [
        ([-2.4, 0.1], 1.5),
        ([-1.3, 0.55], 2.3),
        ([0.2, 0.9], 3.0),
        ([1.6, 0.5], 2.2),
        ([2.7, 0.1], 1.4),
        ([-0.4, 0.0], 2.0),
        ([0.9, 0.0], 2.0),
    ] {
        let puff = Object::new("Puff")
            .at(Vec3::new(x, y, 0.0))
            .scale(size, size * 0.8, size * 0.7);
        let puff = build.mesh(puff, "sphere", Look::Cloud);
        build.scene.add(puff);
    }
}

/// One at the horizon.
fn isle(build: &mut Build) {
    build.rock_island(Vec3::ZERO, 11.0, 20.0, false);
}

/// Takes all pictures and writes `list.rs`. Those whose names do not begin with `only`
/// are left as they are, and so is the list.
pub fn make(folder: &Path, only: &str) -> Result<(), String> {
    let place = std::env::temp_dir().join(format!("real_editor_art_{}", std::process::id()));
    let recipe = Recipe::new("Art", Kind::ThreeD, Game::Empty);
    let project = Project::create(&place, ProjectSettings::default())?;
    let mut studio = Studio::open()?;
    let mut list = String::from(
        "// Written by `cargo run -p real_editor -- --shot crates/real_editor/templates/pictures art`.\n\n\
         use super::Picture;\n\npub const ALL: &[Picture] = &[\n",
    );
    for shot in shots() {
        if !shot.name.starts_with(only) {
            continue;
        }
        let mut build = Build::new(&recipe);
        match shot.what {
            What::Part(name, settings) => {
                build.scene.add(Object::new(shot.name).part(name, settings));
            }
            What::Person => {
                let person = Object::new("Person")
                    .part("Figure", "(height: 1.25, head: 1.1)")
                    .part("AnimationPlayer", "(model: \"Person\")");
                build.scene.add(person);
            }
            What::Made(make) => make(&mut build),
        }
        let model = format!("art/{}.prefab.ron", shot.name);
        for (name, text) in build.into_prefab(&model) {
            project.write(&name, text)?;
        }
        let recipe = SpriteRecipe {
            model,
            turn: shot.turn,
            tilt: shot.tilt,
            pixels_per_meter: shot.fine,
            show: shot.show,
            directions: shot.directions,
            shade: shot.shade,
            ..SpriteRecipe::default()
        };
        let source = Source::read(&project, &recipe, None)?;
        let made = studio.make(&recipe, &source, &mut |_, _| true)?;
        let made = made.ok_or("the pictures were not taken")?;
        let name = shot.name;
        let moves = match made.clips.is_empty() {
            true => String::new(),
            false => format!(
                "(columns: {}, rows: {}, clips: {})",
                made.columns,
                made.rows,
                ron::to_string(&made.clips).map_err(|error| error.to_string())?
            ),
        };
        writeln!(
            list,
            "    Picture {{\n        name: {name:?},\n        size: {:?},\n        origin: {:?},\n        \
             moves: {moves:?},\n        files: &[",
            made.size.to_array(),
            made.origin.to_array()
        )
        .ok();
        for (file, bytes) in made.files(name)? {
            std::fs::write(folder.join(&file), bytes).map_err(|error| error.to_string())?;
            let shown = format!("images/{file}");
            writeln!(list, "            ({shown:?}, include_bytes!({file:?})),").ok();
        }
        list += "        ],\n    },\n";
        log::info!("{name}: {} by {} meters", made.size.x, made.size.y);
    }
    list += "];\n";
    if only.is_empty() {
        std::fs::write(folder.join("list.rs"), list).map_err(|error| error.to_string())?;
    }
    std::fs::remove_dir_all(&place).ok();
    Ok(())
}
