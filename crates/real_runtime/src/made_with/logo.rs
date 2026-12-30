//! The engine's logo in its versions: a gem in 3D that turns, an image, or letters.

use real_engine::prelude::*;
use real_ui::{Anchor, Font, UiElement, UiPanel, UiText, MONOSPACE};
use serde::{Deserialize, Serialize};
use web_time::Instant;

use super::gem::Gem;
use super::{ascii, linear, wordmark, MadeWith, LOGO};

/// Which version of the logo is shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Logo {
    /// A cut gem that turns in the light.
    ThreeD,
    #[default]
    Image,
    /// Made of letters, and it turns as well.
    Ascii,
}

/// The gem and the name, in units.
const GEM: f32 = 150.0;
const GEM_3D: f32 = 200.0;
const NAME: Vec2 = Vec2::new(300.0, 300.0 * 72.0 / 462.0);

/// How fast the gem turns in the end, in radians a second.
const SPEED: f32 = 0.55;
/// It begins with a swing of so many radians, which ends that fast.
const SWING: f32 = 1.5;
const SWING_ENDS: f32 = 2.4;
/// The side of the gem that is seen when it stands still.
const START: f32 = 0.42;

/// Seconds between two pictures of the gem. In letters it goes in steps, as on an old screen.
const STEP: f32 = 1.0 / 30.0;
const STEP_ASCII: f32 = 1.0 / 14.0;

/// The most pixels to each side of the gem.
const MOST_PIXELS: f32 = 480.0;
/// Drawing it may take this share of the time, as the first scene is loaded meanwhile.
const SHARE: f32 = 0.35;
/// If a picture takes longer than this many seconds, the next ones have fewer pixels, down to a
/// part of them.
const SLOW: f32 = 0.018;
const FEWER: f32 = 0.8;
const FEWEST: f32 = 0.5;

impl Logo {
    pub const ALL: [Self; 3] = [Self::ThreeD, Self::Image, Self::Ascii];

    /// As the editor calls it.
    pub fn label(self) -> &'static str {
        match self {
            Self::ThreeD => "Logo in 3D",
            Self::Image => "Logo as image",
            Self::Ascii => "Logo in ASCII",
        }
    }

    /// The size of the gem and of the name, in units.
    pub fn sizes(self) -> [Vec2; 2] {
        match self {
            Self::ThreeD => [Vec2::splat(GEM_3D), NAME],
            Self::Image => [Vec2::splat(GEM), NAME],
            Self::Ascii => [ascii::gem_size(), ascii::name_size()],
        }
    }

    /// How far the gem has turned after some seconds, in radians.
    pub fn turned(self, seconds: f32) -> f32 {
        START + SPEED * seconds - SWING * (-SWING_ENDS * seconds).exp()
    }
}

/// The logo on the screen.
pub(super) struct Shown {
    logo: Logo,
    pub(super) gem: Entity,
    name: Entity,
    /// The picture of the gem in 3D.
    picture: Option<Handle<Image>>,
    /// Seconds since it is there, and when it is drawn again.
    seconds: f32,
    next: f32,
    /// Which part of the pixels a gem in 3D has.
    detail: f32,
}

impl Shown {
    /// Puts the logo into a list, below what has a lower `order`.
    pub(super) fn new(world: &mut World, look: &MadeWith, content: Entity, order: i32) -> Self {
        let logo = look.logo;
        let (_, name_color) = look.colors();
        let sizes = logo.sizes();
        let element = |number: usize| UiElement {
            order: order + number as i32,
            size: sizes[number],
            ..UiElement::default()
        };
        let mut picture = None;
        let [gem, name] = if logo == Logo::Ascii {
            let font = world.resource::<Assets<Font>>().find(MONOSPACE);
            let written = |size: f32| UiText {
                align: Anchor::TopLeft,
                font,
                ..UiText::new("", size)
            };
            let tones = ascii::tones(look.is_light()).map(linear);
            let gem = UiText {
                palette: tones.to_vec(),
                ..written(ascii::GEM_LETTERS)
            };
            let name = UiText {
                color: linear(name_color),
                ..written(ascii::NAME_LETTERS)
            };
            [(0, gem), (1, name)].map(|(number, text)| {
                let part = (element(number), text, ChildOf(content));
                world.spawn(part).id()
            })
        } else {
            let mut images = world.resource_mut::<Assets<Image>>();
            let gem = images.add(match logo {
                Logo::ThreeD => Image::empty(false),
                _ => Image::from_bytes(LOGO).expect("it is a picture"),
            });
            picture = (logo == Logo::ThreeD).then_some(gem);
            let name = images.add(wordmark());
            // Only the name is white and takes any color.
            [(0, gem, Vec4::ONE), (1, name, linear(name_color))].map(|(number, image, color)| {
                let panel = UiPanel {
                    color,
                    image: Some(image),
                    corner: 0.0,
                    ..UiPanel::default()
                };
                world.spawn((element(number), panel, ChildOf(content))).id()
            })
        };
        let mut shown = Self {
            logo,
            gem,
            name,
            picture,
            seconds: 0.0,
            next: 0.0,
            detail: 1.0,
        };
        shown.go_on(world, 0.0);
        shown
    }

    /// Turns the gem and types the letters.
    pub(super) fn go_on(&mut self, world: &mut World, step: f32) {
        self.seconds += step;
        if self.logo == Logo::Image || self.seconds < self.next {
            return;
        }
        let turn = self.logo.turned(self.seconds);
        if self.logo == Logo::Ascii {
            let there = ascii::there(self.seconds);
            let gem = ascii::gem(turn, there);
            if let Some(mut text) = world.get_mut::<UiText>(self.gem) {
                (text.text, text.colors) = (gem.text, gem.colors);
            }
            if let Some(mut text) = world.get_mut::<UiText>(self.name) {
                text.text = ascii::name(there);
            }
            self.next = self.seconds + STEP_ASCII;
            return;
        }
        let Some(picture) = self.picture else {
            return;
        };
        let started = Instant::now();
        let window = world.resource::<WindowState>();
        let pixels = window.width.min(window.height) as f32 / real_ui::UNITS * GEM_3D;
        let side = (pixels.clamp(32.0, MOST_PIXELS) * self.detail).round() as u32;
        let image = Gem::new(turn).picture(side);
        world.resource_mut::<Assets<Image>>().set(picture, image);
        let took = started.elapsed().as_secs_f32();
        if took > SLOW {
            self.detail = (self.detail * FEWER).max(FEWEST);
        }
        self.next = self.seconds + STEP.max(took / SHARE);
    }
}
