//! What a sprite is made from, as it is saved in a project.

use real_animation::SpriteClip;
use real_engine::prelude::Vec3;
use real_runtime::SPRITE_END;
use serde::{Deserialize, Serialize};

use crate::Palette;

/// Raised when the same recipe gives other pictures than before, so that
/// projects know that theirs are out of date.
const VERSION: u32 = 2;
/// More than this is a film.
pub const MOST_PICTURES: u32 = 512;
const HIGHEST: f32 = 200.0;

/// How an object becomes the pictures of a sprite: `sprites/hero.sprite.ron`
/// makes `images/hero.png` and those that belong to it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpriteRecipe {
    /// What is photographed: the file of a model or of a prefab in the project.
    pub model: String,
    /// How far the object is turned, in degrees, against the clock if seen from
    /// above.
    pub turn: f32,
    /// How far from above it is seen, in degrees. 0 is from the side and 90
    /// straight from above.
    pub tilt: f32,
    /// How tall the model is in the game, in meters. 0 for as tall as it was
    /// made.
    pub height: f32,
    /// How much is cut off at the bottom, from 0 to 1.
    pub cut: f32,
    /// Multiplies all colors.
    pub tint: Vec3,
    /// How much light and shadow is painted into the colors. With 0, only the
    /// lights of the game shape them.
    pub shade: f32,
    pub show: Show,
    /// From how many sides everything is shown. A full turn has them already.
    pub directions: Directions,
    pub looks: Looks,
    /// Of the smooth version.
    pub pixels_per_meter: u32,
    pub pixel_art: PixelArt,
    /// Make the pictures again by itself when the model or a value changed.
    pub by_itself: bool,
    /// What the pictures there were made from. Written by the editor.
    pub made: Option<Made>,
}

impl Default for SpriteRecipe {
    fn default() -> Self {
        Self {
            model: String::new(),
            turn: 0.0,
            tilt: 0.0,
            height: 0.0,
            cut: 0.0,
            tint: Vec3::ONE,
            shade: 1.0,
            show: Show::Still,
            directions: Directions::One,
            looks: Looks::Both,
            pixels_per_meter: 96,
            pixel_art: PixelArt::default(),
            by_itself: false,
            made: None,
        }
    }
}

/// What is in the pictures.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Show {
    /// The model as it stands.
    Still,
    /// The model turns around once, such as a coin.
    Turn {
        pictures: u32,
        pictures_per_second: f32,
    },
    Animations(Vec<Take>),
}

/// Some pictures of one of the model's animations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Take {
    /// Its name in the model.
    pub animation: String,
    /// Its name in the sprite. Empty for the same.
    pub name: String,
    pub pictures: u32,
    /// The part of the animation that is shown, from 0 for its start to 1 for
    /// its end. One picture shows `from`.
    pub from: f32,
    pub to: f32,
    /// 1 is as fast as the model moves.
    pub speed: f32,
    pub looping: bool,
}

impl Default for Take {
    fn default() -> Self {
        Self {
            animation: String::new(),
            name: String::new(),
            pictures: 6,
            from: 0.0,
            to: 1.0,
            speed: 1.0,
            looping: true,
        }
    }
}

impl Take {
    pub fn label(&self) -> &str {
        match self.name.as_str() {
            "" => &self.animation,
            name => name,
        }
    }

    /// The moments that are pictured, as parts of the animation.
    fn moments(&self) -> impl Iterator<Item = f32> + '_ {
        // The end of what repeats is its start, which is there already.
        let steps = match self.looping {
            true => self.pictures,
            false => self.pictures.saturating_sub(1),
        };
        let step = (self.to - self.from) / steps.max(1) as f32;
        (0..self.pictures).map(move |index| self.from + step * index as f32)
    }
}

/// The sides that an object is shown from, for games that are seen from above
/// or at an angle. The first one looks down, to the player, and is how the
/// object stands with the recipe's `turn`. The others are turned from there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Directions {
    #[default]
    One,
    /// down, right, up and left.
    Four,
    /// Also those between.
    Eight,
}

/// The names of all directions, against the clock.
pub const WAYS: [&str; 8] = [
    "down",
    "down right",
    "right",
    "up right",
    "up",
    "up left",
    "left",
    "down left",
];

impl Directions {
    pub fn count(self) -> u32 {
        match self {
            Self::One => 1,
            Self::Four => 4,
            Self::Eight => 8,
        }
    }

    /// The name of each direction and how far the object is turned for it, in
    /// degrees.
    pub fn ways(self) -> impl Iterator<Item = (&'static str, f32)> {
        let step = 8 / self.count() as usize;
        let all = WAYS.iter().enumerate().step_by(step);
        all.map(|(index, name)| (*name, index as f32 * 45.0))
    }
}

/// Which versions are made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Looks {
    /// `hero.png`, and `hero_pixel.png` for games in pixel art.
    Both,
    Smooth,
    PixelArt,
}

/// How colors are shown that lie between two of the palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Dither {
    /// As the closest one.
    #[default]
    Off,
    /// Every second pixel, like a chess board.
    Checks,
    /// A regular pattern with many steps.
    Pattern,
    /// Without order. It flickers when things move.
    Scattered,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PixelArt {
    pub pixels_per_meter: u32,
    /// How many colors all pictures of the sprite have together, if the
    /// palette is automatic.
    pub colors: u32,
    /// A dark line around it.
    pub outline: bool,
    /// Makes the pixels brighter, or darker below 0.
    pub brightness: f32,
    pub palette: Palette,
    pub dither: Dither,
    /// How much of it there is, from 0 to 1.
    pub dithering: f32,
    /// Takes away single pixels that hardly differ from those around them, or
    /// that have nothing around them.
    pub calm: bool,
}

impl Default for PixelArt {
    fn default() -> Self {
        Self {
            pixels_per_meter: 16,
            colors: 28,
            outline: true,
            brightness: 0.0,
            palette: Palette::Automatic,
            dither: Dither::Off,
            dithering: 0.7,
            calm: false,
        }
    }
}

/// What was made last.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Made {
    /// The [`SpriteRecipe::fingerprint`] of the recipe and the model.
    pub from: u64,
    /// The files, and what was in them. Another content means that somebody
    /// painted on them.
    pub files: Vec<(String, u64)>,
}

/// A picture to take.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shot {
    /// The index of the [`Take`].
    pub take: Option<usize>,
    /// The part of the animation.
    pub at: f32,
    /// How far the object is turned, in degrees, besides the recipe's `turn`.
    pub turn: f32,
}

/// A number that stands for some content (FNV-1a).
pub fn fingerprint(parts: &[&[u8]]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in parts.iter().flat_map(|part| part.iter()) {
        hash = (hash ^ *byte as u64).wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

impl SpriteRecipe {
    pub fn from_ron(text: &str) -> Result<Self, String> {
        ron::from_str(text).map_err(|error| error.to_string())
    }

    pub fn to_ron(&self) -> Result<String, String> {
        ron::ser::to_string_pretty(self, Default::default()).map_err(|error| error.to_string())
    }

    /// Changes with everything that changes the pictures. `model` is what
    /// [`Source::number`](crate::Source::number) says.
    pub fn fingerprint(&self, model: u64) -> u64 {
        let plain = Self {
            made: None,
            by_itself: false,
            ..self.clone()
        };
        let text = ron::to_string(&plain).unwrap_or_default();
        fingerprint(&[
            &VERSION.to_le_bytes(),
            &model.to_le_bytes(),
            text.as_bytes(),
        ])
    }

    /// What its images are called: "sprites/town/hero.sprite.ron" makes
    /// "images/town/hero.png" and "images/town/hero_pixel.png".
    pub fn images_of(file: &str) -> String {
        let name = file.strip_suffix(SPRITE_END).unwrap_or(file);
        let name = name.strip_prefix("sprites/").unwrap_or(name);
        format!("images/{name}")
    }

    /// The image that a sprite in a scene uses.
    pub fn main_image(&self, file: &str) -> String {
        let more = match self.looks {
            Looks::PixelArt => "_pixel",
            _ => "",
        };
        format!("{}{more}.png", Self::images_of(file))
    }

    /// Says what is wrong with the values, if something is.
    pub fn check(&self) -> Result<(), String> {
        let good = |good: bool, problem: &str| good.then_some(()).ok_or(problem.to_string());
        good(!self.model.is_empty(), "Choose a model or a prefab first.")?;
        good(
            (0.0..=HIGHEST).contains(&self.height),
            "The height has to be between 0 and 200 meters.",
        )?;
        good(
            (0.0..=0.95).contains(&self.cut),
            "At most 95% can be cut off, so cut has to be between 0 and 0.95.",
        )?;
        good(
            (0.0..=1.0).contains(&self.shade) && self.tint.is_finite(),
            "The shade has to be between 0 and 1.",
        )?;
        good(
            self.turn.is_finite() && (-90.0..=90.0).contains(&self.tilt),
            "The tilt has to be between -90 and 90 degrees.",
        )?;
        let sharp = 1..=1024;
        good(
            sharp.contains(&self.pixels_per_meter)
                && sharp.contains(&self.pixel_art.pixels_per_meter),
            "A meter can have 1 to 1024 pixels.",
        )?;
        good(
            (2..=256).contains(&self.pixel_art.colors),
            "Pixel art can have 2 to 256 colors.",
        )?;
        good(
            (0.0..=1.0).contains(&self.pixel_art.dithering),
            "The strength of the dithering has to be between 0 and 1.",
        )?;
        if let Show::Animations(takes) = &self.show {
            good(!takes.is_empty(), "Add at least one animation.")?;
            for (index, take) in takes.iter().enumerate() {
                let name = take.label();
                good(!take.animation.is_empty(), "Choose an animation.")?;
                if takes[..index].iter().any(|other| other.label() == name) {
                    return Err(format!(
                        "Two animations are called {name}. Give one of them another name."
                    ));
                }
                let part = 0.0..=1.0;
                if !(part.contains(&take.from) && part.contains(&take.to) && take.from <= take.to) {
                    return Err(format!(
                        "{name} has to start and end between 0 and 1, and not end before it starts."
                    ));
                }
                if take.pictures == 0 || take.speed <= 0.0 || !take.speed.is_finite() {
                    return Err(format!(
                        "{name} needs at least one picture and a speed above 0."
                    ));
                }
            }
        }
        if let Show::Turn {
            pictures,
            pictures_per_second,
        } = self.show
        {
            good(
                pictures > 0 && pictures_per_second > 0.0 && pictures_per_second.is_finite(),
                "A turn needs at least one picture and a speed above 0.",
            )?;
        }
        match self.count() {
            count if count > MOST_PICTURES => Err(format!(
                "These are {count} pictures. A sprite can have up to {MOST_PICTURES}."
            )),
            _ => Ok(()),
        }
    }

    /// How many pictures there will be.
    pub fn count(&self) -> u32 {
        let each = match &self.show {
            Show::Still => 1,
            Show::Turn { pictures, .. } => *pictures,
            Show::Animations(takes) => takes
                .iter()
                .fold(0u32, |sum, take| sum.saturating_add(take.pictures)),
        };
        each.saturating_mul(self.sides().count())
    }

    /// The directions that there are pictures of.
    pub fn sides(&self) -> Directions {
        match self.show {
            Show::Turn { .. } => Directions::One,
            _ => self.directions,
        }
    }

    /// Whether the pictures follow each other, and so have to stay in place.
    pub(crate) fn moves(&self) -> bool {
        self.show != Show::Still || self.directions != Directions::One
    }

    pub(crate) fn shots(&self) -> Vec<Shot> {
        let still = Shot {
            take: None,
            at: 0.0,
            turn: 0.0,
        };
        let ways: Vec<f32> = self.sides().ways().map(|(_, turn)| turn).collect();
        match &self.show {
            Show::Still => ways.iter().map(|&turn| Shot { turn, ..still }).collect(),
            Show::Turn { pictures, .. } => (0..*pictures)
                .map(|index| Shot {
                    turn: index as f32 / *pictures as f32 * 360.0,
                    ..still
                })
                .collect(),
            Show::Animations(takes) => {
                let mut shots = Vec::new();
                for (index, take) in takes.iter().enumerate() {
                    for &turn in &ways {
                        shots.extend(take.moments().map(|at| Shot {
                            take: Some(index),
                            at,
                            turn,
                        }));
                    }
                }
                shots
            }
        }
    }

    /// The clips of a `SpriteAnimation`. `length` tells how many seconds an
    /// animation of the object takes.
    pub(crate) fn clips(&self, length: impl Fn(&str) -> f32) -> Vec<SpriteClip> {
        let sides = self.sides();
        match &self.show {
            Show::Still if sides == Directions::One => Vec::new(),
            Show::Still => (0..)
                .zip(sides.ways())
                .map(|(first, (name, _))| SpriteClip {
                    name: name.into(),
                    first,
                    count: 1,
                    pictures_per_second: 1.0,
                    looping: true,
                })
                .collect(),
            Show::Turn {
                pictures,
                pictures_per_second,
            } => vec![SpriteClip {
                name: "turn".into(),
                first: 0,
                count: *pictures,
                pictures_per_second: *pictures_per_second,
                looping: true,
            }],
            Show::Animations(takes) => {
                let mut first = 0;
                let mut clips = Vec::new();
                for take in takes {
                    let seconds = length(&take.animation) * (take.to - take.from) / take.speed;
                    let exact = take.pictures as f32 / seconds.max(0.001);
                    for (way, _) in sides.ways() {
                        clips.push(SpriteClip {
                            name: match sides {
                                Directions::One => take.label().into(),
                                _ => format!("{} {way}", take.label()),
                            },
                            first,
                            count: take.pictures,
                            pictures_per_second: match take.pictures {
                                1 => 1.0,
                                _ => ((exact * 10.0).round() / 10.0).clamp(0.1, 120.0),
                            },
                            looping: take.looping,
                        });
                        first += take.pictures;
                    }
                }
                clips
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walker() -> SpriteRecipe {
        let take = |animation: &str, pictures, looping| Take {
            animation: animation.into(),
            pictures,
            looping,
            ..Default::default()
        };
        SpriteRecipe {
            model: "models/hero.glb".into(),
            show: Show::Animations(vec![
                take("Idle", 4, true),
                take("Run", 8, true),
                Take {
                    name: "Up".into(),
                    from: 0.35,
                    ..take("Jump", 1, false)
                },
                take("Cheer", 3, false),
            ]),
            ..Default::default()
        }
    }

    #[test]
    fn a_recipe_is_read_as_it_was_written() {
        let mut recipe = walker();
        recipe.made = Some(Made {
            from: u64::MAX,
            files: vec![("images/hero.png".into(), 7)],
        });
        let text = recipe.to_ron().unwrap();
        assert_eq!(SpriteRecipe::from_ron(&text).unwrap(), recipe);
        // What is left out has its usual value.
        let short = SpriteRecipe::from_ron("(model: \"a.glb\", show: Still)").unwrap();
        assert_eq!(short.pixels_per_meter, 96);
        assert_eq!(
            short.main_image("sprites/town/hero.sprite.ron"),
            "images/town/hero.png"
        );
    }

    #[test]
    fn only_what_changes_the_pictures_changes_the_fingerprint() {
        let recipe = walker();
        let first = recipe.fingerprint(1);
        let mut other = recipe.clone();
        other.by_itself = true;
        other.made = Some(Made {
            from: first,
            files: Vec::new(),
        });
        assert_eq!(other.fingerprint(1), first);
        assert_ne!(other.fingerprint(2), first);
        other.turn = 1.0;
        assert_ne!(other.fingerprint(1), first);
        let changes: [fn(&mut SpriteRecipe); 4] = [
            |recipe| recipe.directions = Directions::Four,
            |recipe| recipe.pixel_art.palette = Palette::Ready("PICO-8".into()),
            |recipe| recipe.pixel_art.dither = Dither::Checks,
            |recipe| recipe.pixel_art.calm = true,
        ];
        for change in changes {
            let mut other = recipe.clone();
            change(&mut other);
            assert_ne!(other.fingerprint(1), first);
        }
    }

    #[test]
    fn animations_become_clips_one_after_the_other() {
        let recipe = walker();
        recipe.check().unwrap();
        let shots = recipe.shots();
        assert_eq!(shots.len(), 16);
        assert_eq!(shots[3].at, 0.75, "a loop leaves out its end");
        assert_eq!(shots[12].at, 0.35);
        assert_eq!(shots[15].at, 1.0, "what ends shows its end");
        let clips = recipe.clips(|_| 0.8);
        let firsts: Vec<u32> = clips.iter().map(|clip| clip.first).collect();
        assert_eq!(firsts, [0, 4, 12, 13]);
        assert_eq!(clips[1].pictures_per_second, 10.0);
        assert_eq!(clips[2].name, "Up");
    }

    #[test]
    fn directions_have_names_and_clips_of_their_own() {
        let mut recipe = walker();
        recipe.directions = Directions::Eight;
        assert_eq!(recipe.count(), 16 * 8);
        let shots = recipe.shots();
        let clips = recipe.clips(|_| 0.8);
        assert_eq!((shots.len(), clips.len()), (128, 32));
        let clip = clips.iter().find(|clip| clip.name == "Run up right");
        let clip = clip.unwrap();
        assert_eq!((clip.first, clip.count), (4 * 8 + 3 * 8, 8));
        assert_eq!(shots[clip.first as usize].turn, 135.0);

        recipe.show = Show::Still;
        recipe.directions = Directions::Four;
        let names: Vec<String> = recipe.clips(|_| 0.0).into_iter().map(|c| c.name).collect();
        assert_eq!(names, ["down", "right", "up", "left"]);
        recipe.show = Show::Turn {
            pictures: 6,
            pictures_per_second: 8.0,
        };
        assert_eq!((recipe.count(), recipe.clips(|_| 0.0).len()), (6, 1));
    }

    #[test]
    fn mistakes_are_explained() {
        let problem = |change: fn(&mut SpriteRecipe)| {
            let mut recipe = walker();
            change(&mut recipe);
            recipe.check().unwrap_err()
        };
        assert!(problem(|recipe| recipe.model.clear()).contains("model"));
        assert!(problem(|recipe| recipe.cut = 1.0).contains("95%"));
        assert!(problem(|recipe| recipe.show = Show::Animations(Vec::new())).contains("Add"));
        let twice = problem(|recipe| {
            if let Show::Animations(takes) = &mut recipe.show {
                takes[1].name = "Idle".into();
            }
        });
        assert!(twice.contains("Two animations are called Idle"), "{twice}");
        let many = problem(|recipe| {
            recipe.show = Show::Turn {
                pictures: 900,
                pictures_per_second: 10.0,
            };
        });
        assert!(many.contains("900"), "{many}");
    }
}
