//! The engine's logo in its versions: gold, a clear gem in 3D, pixel art, or letters.

use real_engine::prelude::*;
use real_ui::{Anchor, Font, UiElement, UiPanel, UiText, MONOSPACE};
use serde::{Deserialize, Serialize};
use web_time::Instant;

use super::gem::{Finish, Gem};
use super::{ascii, linear, pixels, wordmark, MadeWith};

/// Which version of the logo is shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Logo {
    /// A clear cut gem that turns in the light.
    ThreeD,
    /// Polished gold that stands still, with a gleam that runs over it.
    #[default]
    Image,
    /// Made of letters, and it turns as well.
    Ascii,
    /// A few large pixels in a few colors. It turns too.
    PixelArt,
}

/// The gem and the name, in units.
const GEM: f32 = 180.0;
const GEM_3D: f32 = 200.0;
const NAME: Vec2 = Vec2::new(300.0, 300.0 * 72.0 / 462.0);

/// How fast the gem turns in the end, in radians a second.
const SPEED: f32 = 0.55;
/// It begins with a swing of so many radians, which ends that fast.
const SWING: f32 = 1.5;
const SWING_ENDS: f32 = 2.4;
/// The side of the gem that is seen when it stands still, and the one of the logo.
const START: f32 = 0.42;
const LOGO_TURN: f32 = std::f32::consts::FRAC_PI_4;

/// Seconds between two pictures of the gem. In letters it goes in steps, as on an old screen.
const STEP: f32 = 1.0 / 30.0;
const STEP_ASCII: f32 = 1.0 / 14.0;
const STEP_PIXELS: f32 = 1.0 / 12.0;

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
    pub const ALL: [Self; 4] = [Self::Image, Self::ThreeD, Self::PixelArt, Self::Ascii];

    /// As the editor calls it.
    pub fn label(self) -> &'static str {
        match self {
            Self::ThreeD => "Logo in 3D",
            Self::Image => "Golden logo",
            Self::Ascii => "Logo in ASCII",
            Self::PixelArt => "Logo in pixel art",
        }
    }

    /// The size of the gem and of the name, in units.
    pub fn sizes(self) -> [Vec2; 2] {
        match self {
            Self::ThreeD => [Vec2::splat(GEM_3D), NAME],
            Self::Image => [Vec2::splat(GEM), NAME],
            Self::Ascii => [ascii::gem_size(), ascii::name_size()],
            Self::PixelArt => {
                [pixels::gem_size(), pixels::name_size()].map(|size| size * pixels::PIXEL)
            }
        }
    }

    /// How far the gem has turned after some seconds, in radians.
    pub fn turned(self, seconds: f32) -> f32 {
        match self {
            Self::Image => LOGO_TURN,
            _ => START + SPEED * seconds - SWING * (-SWING_ENDS * seconds).exp(),
        }
    }

    /// The gem after some seconds, with so many pixels to each side. In letters it is a text instead.
    pub fn gem(self, seconds: f32, side: u32) -> Image {
        let turn = self.turned(seconds);
        match self {
            Self::PixelArt => pixels::gem(turn, seconds),
            Self::ThreeD => Gem::new(turn).picture(side, Finish::Glass, seconds),
            _ => Gem::new(turn).picture(side, Finish::Metal, seconds),
        }
    }

    /// Whether the small text above it has the letters of an old screen.
    pub fn is_old_school(self) -> bool {
        matches!(self, Self::Ascii | Self::PixelArt)
    }
}

/// The logo on the screen.
pub(super) struct Shown {
    logo: Logo,
    pub(super) gem: Entity,
    name: Entity,
    /// The small text in pixel art, with its size in pixels.
    small: Option<(Entity, Vec2)>,
    /// The picture of the gem, unless it is made of letters.
    picture: Option<Handle<Image>>,
    /// Seconds since it is there, and when it is drawn again.
    seconds: f32,
    next: f32,
    /// Which part of the pixels it has.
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
            let gem = images.add(Image::empty(logo == Logo::PixelArt));
            picture = Some(gem);
            // The name in letters of the font is white and takes any color.
            let (name, color) = match logo {
                Logo::PixelArt => (pixels::name(name_color), Vec4::ONE),
                _ => (wordmark(), linear(name_color)),
            };
            let name = images.add(name);
            [(0, gem, Vec4::ONE), (1, name, color)].map(|(number, image, color)| {
                let panel = UiPanel {
                    color,
                    image: Some(image),
                    corner: 0.0,
                    ..UiPanel::default()
                };
                world.spawn((element(number), panel, ChildOf(content))).id()
            })
        };
        // The text above it, or it would be the only thing that is not made of pixels.
        let small = look.pixel_text().map(|text| {
            let size = Vec2::new(text.width as f32, text.height as f32);
            let panel = UiPanel {
                color: Vec4::ONE,
                image: Some(world.resource_mut::<Assets<Image>>().add(text)),
                corner: 0.0,
                ..UiPanel::default()
            };
            let element = UiElement {
                order: order - 1,
                ..UiElement::default()
            };
            (world.spawn((element, panel, ChildOf(content))).id(), size)
        });
        let mut shown = Self {
            logo,
            gem,
            name,
            small,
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
        if self.logo == Logo::PixelArt {
            self.fit_pixels(world);
        }
        if self.seconds < self.next {
            return;
        }
        if self.logo == Logo::Ascii {
            let there = ascii::there(self.seconds);
            let gem = ascii::gem(self.logo.turned(self.seconds), there);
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
        if self.logo == Logo::PixelArt {
            let gem = self.logo.gem(self.seconds, 0);
            world.resource_mut::<Assets<Image>>().set(picture, gem);
            self.next = self.seconds + STEP_PIXELS;
            return;
        }
        let started = Instant::now();
        let window = world.resource::<WindowState>();
        let pixels =
            window.width.min(window.height) as f32 / real_ui::UNITS * self.logo.sizes()[0].x;
        let side = (pixels.clamp(32.0, MOST_PIXELS) * self.detail).round() as u32;
        let image = self.logo.gem(self.seconds, side);
        world.resource_mut::<Assets<Image>>().set(picture, image);
        let took = started.elapsed().as_secs_f32();
        if took > SLOW {
            self.detail = (self.detail * FEWER).max(FEWEST);
        }
        self.next = self.seconds + STEP.max(took / SHARE);
    }

    /// Every pixel of the art takes the same whole number of pixels on the screen.
    fn fit_pixels(&self, world: &mut World) {
        let window = world.resource::<WindowState>();
        let scale = window.width.min(window.height).max(1) as f32 / real_ui::UNITS;
        let whole = |pixel: f32| (pixel * scale).round().max(1.0) / scale;
        let large = whole(pixels::PIXEL);
        let small = self.small.map(|(entity, size)| {
            let pixel = whole(pixels::small_pixel(size.x as u32));
            (entity, size, pixel)
        });
        let sizes = [
            (self.gem, pixels::gem_size(), large),
            (self.name, pixels::name_size(), large),
        ];
        for (entity, size, pixel) in sizes.into_iter().chain(small) {
            if let Some(mut element) = world.get_mut::<UiElement>(entity) {
                element.size = size * pixel;
            }
        }
    }
}
