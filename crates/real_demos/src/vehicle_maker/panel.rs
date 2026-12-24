//! The settings on the screen. They stand at the right, or on a phone that is
//! held upright, at the bottom.

use bevy_ecs::prelude::*;
use real_engine::prelude::*;
use real_ui::*;
use real_vehicles::{Car, CarKind, Ship, Stripes};

use super::Maker;

pub(super) const PAINTS: [u32; 12] = [
    0xd02a1e, 0xf07a18, 0xf4c21c, 0x86b82c, 0x1f7040, 0x19a3a3, 0x4aa6e6, 0x2453b4, 0x6e42a8,
    0xe8709c, 0xf0e6d0, 0x24282e,
];
pub(super) const TRIMS: [u32; 6] = [0xf0ece2, 0x24282e, 0xf4c21c, 0xd02a1e, 0x4aa6e6, 0xf07a18];
pub(super) const WOODS: [u32; 6] = [0x8e6340, 0x5a3b27, 0xbd9058, 0x77716a, 0x3f6350, 0x34363c];
pub(super) const BANDS: [u32; 6] = [0xbc3528, 0x2b4c8c, 0xd9a52e, 0x2f7f52, 0xf0ece2, 0x24282e];
pub(super) const SAILS: [u32; 6] = [0xebdfc6, 0xfaf8f2, 0xb8382c, 0x6d4c3a, 0x7fb4d6, 0xe6b84e];

fn hex(color: u32) -> Vec4 {
    let part = |shift: u32| ((color >> shift) & 0xff) as f32 / 255.0;
    srgb(part(16), part(8), part(0))
}

pub(super) fn color(all: &[u32], index: usize) -> Vec3 {
    hex(all[index % all.len()]).truncate()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Amount {
    Length,
    Width,
    Height,
    Wheels,
    Cannons,
    Sails,
    Rocking,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Covered {
    Paint,
    Trim,
    Wood,
    Band,
    Sail,
}

impl Covered {
    fn colors(self) -> &'static [u32] {
        match self {
            Self::Paint => &PAINTS,
            Self::Trim => &TRIMS,
            Self::Wood => &WOODS,
            Self::Band => &BANDS,
            Self::Sail => &SAILS,
        }
    }

    fn of(self, maker: &mut Maker) -> &mut Vec3 {
        match self {
            Self::Paint => &mut maker.car.color,
            Self::Trim => &mut maker.car.accent,
            Self::Wood => &mut maker.ship.wood_color,
            Self::Band => &mut maker.ship.accent,
            Self::Sail => &mut maker.ship.sail_color,
        }
    }
}

/// What an element of the panel changes.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(super) enum Control {
    /// The car, or the ship.
    Show(bool),
    Kind(CarKind),
    Slide(Amount),
    Color(Covered, usize),
    Stripes(Stripes),
    Masts(u32),
    Spoiler,
    Rack,
    Pirate,
    Details,
    Surprise,
    Drive,
    Fold,
}

/// What the bot does when there is no interface to press.
pub(super) const NAMED: [(&str, Control); 7] = [
    ("Off-road", Control::Kind(CarKind::OffRoad)),
    ("Van", Control::Kind(CarKind::Van)),
    ("Kart", Control::Kind(CarKind::Kart)),
    ("Surprise me", Control::Surprise),
    ("Drive", Control::Drive),
    ("Ship", Control::Show(true)),
    ("Car", Control::Show(false)),
];

/// The number that a slider shows.
#[derive(Component)]
pub(super) struct Value(Amount);

/// What the vehicle is called, and what it is.
#[derive(Component)]
pub(super) struct Title(bool);

/// Only there until the visitor has looked around.
#[derive(Component)]
pub(super) struct Help;

impl Amount {
    /// From the least to the most, and the step between two values.
    fn range(self, maker: &Maker) -> (f32, f32, f32) {
        let usual = Car::of(maker.car.kind);
        let around = |usual: f32| (usual * 0.75, usual * 1.35, 0.05);
        match (self, maker.at_sea) {
            (Self::Length, true) => (8.0, 30.0, 0.5),
            // As much as such a hull can be.
            (Self::Width, true) => (maker.ship.length * 0.2, maker.ship.length * 0.45, 0.1),
            (Self::Length, false) => around(usual.length),
            (Self::Width, false) => around(usual.width),
            (Self::Height, _) => around(usual.height),
            (Self::Wheels, _) => (0.6, 1.4, 0.05),
            (Self::Cannons, _) => (0.0, (maker.ship.length * 0.34).floor().min(8.0), 1.0),
            (Self::Sails, _) => (0.0, 1.0, 0.05),
            (Self::Rocking, _) => (0.0, 2.5, 0.1),
        }
    }

    fn read(self, maker: &Maker) -> f32 {
        match (self, maker.at_sea) {
            (Self::Length, true) => maker.ship.length,
            (Self::Width, true) => maker.ship.width,
            (Self::Length, false) => maker.car.length,
            (Self::Width, false) => maker.car.width,
            (Self::Height, _) => maker.car.height,
            (Self::Wheels, _) => maker.car.wheels,
            (Self::Cannons, _) => maker.ship.cannons as f32,
            (Self::Sails, _) => maker.ship.sails,
            (Self::Rocking, _) => maker.ship.rocking,
        }
    }

    fn words(self, maker: &Maker) -> String {
        let value = self.read(maker);
        match self {
            Self::Length | Self::Width | Self::Height => format!("{value:.1} m"),
            Self::Cannons if value == 0.0 => "None".into(),
            Self::Cannons => format!("2 x {value:.0}"),
            Self::Wheels | Self::Sails | Self::Rocking => format!("{:.0}%", value * 100.0),
        }
    }

    /// Where the slider stands, from 0 to 1.
    fn part(self, maker: &Maker) -> f32 {
        let (low, high, _) = self.range(maker);
        ((self.read(maker) - low) / (high - low).max(0.001)).clamp(0.0, 1.0)
    }
}

impl Control {
    pub fn slide(self, maker: &mut Maker, part: f32) {
        let Self::Slide(amount) = self else {
            return;
        };
        let (low, high, step) = amount.range(maker);
        let value = (((low + (high - low) * part) / step).round() * step).clamp(low, high);
        let (car, ship) = (&mut maker.car, &mut maker.ship);
        match (amount, maker.at_sea) {
            (Amount::Length, true) => {
                // A longer ship keeps its shape.
                ship.width *= value / ship.length;
                ship.length = value;
                ship.cannons = ship.cannons.min((value * 0.34) as u32);
            }
            (Amount::Width, true) => ship.width = value,
            (Amount::Length, false) => car.length = value,
            (Amount::Width, false) => car.width = value,
            (Amount::Height, _) => car.height = value,
            (Amount::Wheels, _) => car.wheels = value,
            (Amount::Cannons, _) => ship.cannons = value as u32,
            (Amount::Sails, _) => ship.sails = value,
            (Amount::Rocking, _) => ship.rocking = value,
        }
    }

    pub fn press(self, maker: &mut Maker) {
        let car = maker.car;
        match self {
            Self::Show(at_sea) => maker.show(at_sea),
            Self::Kind(kind) => {
                maker.car = Car {
                    seed: car.seed,
                    color: car.color,
                    accent: car.accent,
                    ..Car::of(kind)
                }
            }
            Self::Color(covered, index) => {
                *covered.of(maker) = color(covered.colors(), index);
            }
            Self::Stripes(stripes) => maker.car.stripes = stripes,
            Self::Masts(masts) => maker.ship.masts = masts,
            Self::Spoiler => maker.car.spoiler = !car.spoiler,
            Self::Rack => maker.car.rack = !car.rack,
            Self::Pirate => maker.ship.pirate = !maker.ship.pirate,
            Self::Details if maker.at_sea => maker.ship.seed = maker.ship.seed % 9999 + 1,
            Self::Details => maker.car.seed = car.seed % 9999 + 1,
            Self::Surprise => maker.surprise(),
            Self::Drive => {
                let index = maker.at_sea as usize;
                maker.moving[index] = !maker.moving[index];
            }
            Self::Slide(_) | Self::Fold => {}
        }
    }

    /// Whether it is the one of several that is in use, or switched on.
    pub fn is_on(self, maker: &mut Maker) -> bool {
        match self {
            Self::Show(at_sea) => maker.at_sea == at_sea,
            Self::Kind(kind) => maker.car.kind == kind,
            Self::Color(covered, index) => *covered.of(maker) == color(covered.colors(), index),
            Self::Stripes(stripes) => maker.car.stripes == stripes,
            Self::Masts(masts) => maker.ship.masts == masts,
            Self::Spoiler => maker.car.spoiler,
            Self::Rack => maker.car.rack && maker.car.kind != CarKind::Kart,
            Self::Pirate => maker.ship.pirate,
            _ => false,
        }
    }
}

/// How the panel was arranged last.
#[derive(Resource, Default)]
pub(super) struct Layout {
    /// The size of the window, what is shown, and whether for fingers.
    now: Option<(u32, u32, bool, bool)>,
    folded: bool,
    pub root: Option<Entity>,
    pages: Option<(bool, Entity)>,
    /// The part of the picture that stays free, from its top left at 0 to 1.
    pub free: (Vec2, Vec2),
}

impl Layout {
    pub fn fold(&mut self) {
        self.folded = !self.folded;
        self.now = None;
    }

    /// Arranged anew instead of the old one, which is then gone.
    pub fn replaces(self, old: &Self) -> Self {
        Self {
            root: old.root,
            ..self
        }
    }
}

pub(super) fn setup(world: &mut World) {
    world.init_resource::<Layout>();
    // The colors of the bar that the website draws below its games.
    world.resource_mut::<GameTheme>().0 = UiTheme {
        text: hex(0xf4f7f9),
        note: hex(0xb4c4ce),
        surface: hex(0x14202a).with_w(0.90),
        raised: hex(0x2a3a46),
        sunken: hex(0x0c151c),
        line: hex(0x3c505e),
        accent: hex(0xffc93c),
        corner: 9.0,
        border: 0.0,
        shadow: 26.0,
        ..UiTheme::default()
    };
}

/// Puts elements together. All lengths are those of a web page, in which a
/// finger needs 44.
pub(super) struct Sheet<'w> {
    pub world: &'w mut World,
    /// Units of the interface for one of them.
    pub unit: f32,
    pub fingers: bool,
    /// How high a row is.
    row: f32,
    letters: f32,
    list: Entity,
    /// How high the list is by now.
    high: f32,
}

const GAP: f32 = 6.0;

impl Sheet<'_> {
    pub fn add(
        &mut self,
        parent: Entity,
        name: &str,
        element: UiElement,
        more: impl Bundle,
    ) -> Entity {
        let unit = self.unit;
        let element = UiElement {
            position: element.position * unit,
            size: element.size * unit,
            padding: element.padding * unit,
            ..element
        };
        let parts = (Name::new(name.to_string()), element, more, ChildOf(parent));
        self.world.spawn(parts).id()
    }

    pub fn words(&self, words: &str, size: f32, align: Anchor) -> UiText {
        UiText {
            text: words.into(),
            size: size * self.unit,
            align,
            ..Default::default()
        }
    }

    pub fn icon(&self, name: &str, size: f32) -> UiIcon {
        UiIcon {
            name: name.into(),
            filled: true,
            size: size * self.unit,
            gap: 6.0 * self.unit,
            ..Default::default()
        }
    }

    /// A new row of the list.
    fn row(&mut self, name: &str, high: f32) -> Entity {
        if self.high > 0.0 {
            self.high += GAP;
        }
        self.high += high;
        let size = Vec2::new(0.0, high);
        let element = UiElement {
            size,
            ..Default::default()
        };
        self.add(self.list, name, element, ())
    }

    fn label(&mut self, row: Entity, words: &str) {
        let element = UiElement {
            anchor: Anchor::Left,
            ..Default::default()
        };
        let text = self.words(words, self.letters, Anchor::Left);
        self.add(row, "Label", element, (UiStyle::new(UiLook::Text), text));
    }

    /// Buttons side by side, over a part of the row's width at its right end.
    fn buttons(&mut self, row: Entity, part: f32, all: &[(Control, &str, &str)]) {
        let element = UiElement {
            anchor: Anchor::Right,
            fill: Vec2::new(part, 1.0),
            ..Default::default()
        };
        let list = UiList {
            direction: Direction::Right,
            gap: GAP * self.unit,
            align: Align::Stretch,
            ..Default::default()
        };
        let list = self.add(row, "Buttons", element, list);
        let count = all.len() as f32;
        for (control, words, icon) in all {
            let element = UiElement {
                size: Vec2::new(-GAP * (count - 1.0) / count, 0.0),
                fill: Vec2::new(1.0 / count, 1.0),
                padding: Vec2::new(4.0, 0.0),
                ..Default::default()
            };
            let text = self.words(words, self.letters, Anchor::Center);
            let look = UiStyle::new(UiLook::Secondary);
            let parts = (*control, look, UiButton::default(), text);
            let button = self.add(list, words, element, parts);
            if !icon.is_empty() {
                let icon = self.icon(icon, self.letters * 1.3);
                self.world.entity_mut(button).insert(icon);
            }
        }
    }

    fn slider(&mut self, words: &str, amount: Amount) {
        let row = self.row(words, self.row);
        self.label(row, words);
        let (left, right) = (66.0, 54.0);
        let element = UiElement {
            anchor: Anchor::Left,
            position: Vec2::new(left, 0.0),
            size: Vec2::new(-left - right, 0.0),
            fill: Vec2::ONE,
            padding: Vec2::new(14.0, (self.row - 8.0) * 0.5),
            ..Default::default()
        };
        let bar = UiBar {
            slider: true,
            ..Default::default()
        };
        let parts = (
            Control::Slide(amount),
            UiStyle::new(UiLook::Slider),
            UiButton::default(),
            bar,
        );
        self.add(row, &format!("{words} slider"), element, parts);
        let element = UiElement {
            anchor: Anchor::Right,
            size: Vec2::new(right, 0.0),
            ..Default::default()
        };
        let text = self.words("", self.letters, Anchor::Right);
        let parts = (Value(amount), UiStyle::new(UiLook::Note), text);
        self.add(row, "Value", element, parts);
    }

    fn switch(&mut self, words: &str, control: Control) {
        let row = self.row(words, self.row);
        self.world.entity_mut(row).insert((
            control,
            UiStyle::new(UiLook::Text),
            UiButton::default(),
            UiToggle::default(),
        ));
        self.label(row, words);
        let place = |size: f32, anchor: Anchor, wide: f32| UiElement {
            anchor,
            size: Vec2::new(wide, size),
            padding: Vec2::splat(if wide > size { 4.0 } else { 0.0 }),
            ..Default::default()
        };
        let element = place(28.0, Anchor::Right, 50.0);
        let way = self.add(row, "Switch", element, UiStyle::new(UiLook::Switch));
        let element = place(20.0, Anchor::Left, 20.0);
        self.add(way, "Knob", element, UiStyle::new(UiLook::Knob));
    }

    fn colors(&mut self, words: &str, covered: Covered) {
        let row = self.row(words, 24.0);
        self.label(row, words);
        let colors = covered.colors();
        for (line, part) in colors.chunks(6).enumerate() {
            let row = self.row("Colors", if self.fingers { 44.0 } else { 30.0 });
            for (index, color) in part.iter().enumerate() {
                let index = line * 6 + index;
                let element = UiElement {
                    anchor: Anchor::Left,
                    fill: Vec2::new(1.0 / 6.0, 1.0),
                    size: Vec2::new(-GAP * 5.0 / 6.0, 0.0),
                    ..Default::default()
                };
                let parts = (
                    Control::Color(covered, index),
                    UiButton::default(),
                    UiPanel {
                        color: hex(*color),
                        corner: 8.0 * self.unit,
                        border: self.unit,
                        border_color: Vec4::new(1.0, 1.0, 1.0, 0.22),
                        ..Default::default()
                    },
                );
                let name = format!("{words} {}", index + 1);
                let swatch = self.add(row, &name, element, parts);
                let light = ink_on(hex(*color));
                let check = UiIcon {
                    color: light,
                    filled: false,
                    ..self.icon("check", 20.0)
                };
                let element = UiElement::default();
                self.add(swatch, "Check", element, check);
            }
            let list = UiList {
                direction: Direction::Right,
                gap: GAP * self.unit,
                align: Align::Stretch,
                ..Default::default()
            };
            self.world.entity_mut(row).insert(list);
        }
    }

    fn car(&mut self) {
        let kinds = [
            (CarKind::Kart, "Kart", "steering-wheel"),
            (CarKind::Small, "Small", "car-simple"),
            (CarKind::Sports, "Sports", "car-profile"),
            (CarKind::OffRoad, "Off-road", "jeep"),
            (CarKind::Pickup, "Pickup", "truck"),
            (CarKind::Van, "Van", "van"),
        ];
        let kinds = kinds.map(|(kind, name, icon)| (Control::Kind(kind), name, icon));
        for three in kinds.chunks(3) {
            let row = self.row("Kinds", self.row);
            self.buttons(row, 1.0, three);
        }
        self.slider("Length", Amount::Length);
        self.slider("Width", Amount::Width);
        self.slider("Height", Amount::Height);
        self.slider("Wheels", Amount::Wheels);
        self.colors("Paint", Covered::Paint);
        self.colors("Trim", Covered::Trim);
        let row = self.row("Stripes", self.row);
        self.label(row, "Stripes");
        let stripes = [Stripes::None, Stripes::One, Stripes::Two];
        let [none, one, two] = stripes.map(Control::Stripes);
        let all = [(none, "None", ""), (one, "One", ""), (two, "Two", "")];
        self.buttons(row, 0.7, &all);
        self.switch("Spoiler", Control::Spoiler);
        self.switch("Roof rack", Control::Rack);
    }

    fn ship(&mut self) {
        self.slider("Length", Amount::Length);
        self.slider("Width", Amount::Width);
        let row = self.row("Masts", self.row);
        self.label(row, "Masts");
        let [one, two, three] = [1, 2, 3].map(Control::Masts);
        let all = [(one, "1", ""), (two, "2", ""), (three, "3", "")];
        self.buttons(row, 0.7, &all);
        self.slider("Cannons", Amount::Cannons);
        self.slider("Sails", Amount::Sails);
        self.slider("Rocking", Amount::Rocking);
        self.switch("Pirates", Control::Pirate);
        self.colors("Hull", Covered::Wood);
        self.colors("Stripe", Covered::Band);
        self.colors("Sail color", Covered::Sail);
    }
}

/// Builds the panel again when the window or what it is for is another one.
pub(super) fn arrange(world: &mut World) {
    let window = world.resource::<WindowState>();
    let (width, height) = (window.width.max(1), window.height.max(1));
    let scale = window.scale_factor.max(0.1);
    let input = world.resource::<Input>();
    let size = Vec2::new(width as f32, height as f32) / scale;
    // A small screen is one for fingers.
    let fingers = input.touch || input.touch_device || size.min_element() < 480.0;
    let at_sea = world.resource::<Maker>().at_sea;
    let now = Some((width, height, fingers, at_sea));
    let mut layout = world.resource_mut::<Layout>();
    if layout.now == now {
        return;
    }
    layout.now = now;
    let folded = layout.folded;
    let old = (layout.root.take(), layout.pages.take());
    let scrolled = match old.1 {
        Some((ship, list)) if ship == at_sea => world.get::<UiScroll>(list).map(|it| it.position),
        _ => None,
    };
    if let Some(root) = old.0 {
        world.despawn(root);
    }

    // Large screens get larger letters, but not as many times larger.
    let larger = (size.min_element() / 800.0).clamp(1.0, 1.6);
    let size = size / larger;
    let unit = UNITS / size.min_element();
    let upright = size.x < size.y * 0.9;
    let root = world.spawn((
        Name::new("Interface"),
        UiElement {
            fill: Vec2::ONE,
            ..Default::default()
        },
    ));
    let root = root.id();
    let mut sheet = Sheet {
        world,
        unit,
        fingers,
        row: if fingers { 44.0 } else { 36.0 },
        letters: 15.0,
        list: root,
        high: 0.0,
    };
    let (edge, inside, button) = (10.0, 12.0, if fingers { 46.0 } else { 42.0 });
    // The website's own bar with the settings of the picture is at the bottom
    // left. Its buttons can take two lines on a narrow screen.
    let below = if upright { 100.0 } else { edge };
    let wide = match upright {
        true => size.x - edge * 2.0,
        false if fingers => 330.0,
        false => 340.0,
    };

    let panel = sheet.add(
        root,
        "Panel",
        UiElement {
            anchor: match (upright, folded) {
                (true, _) => Anchor::Bottom,
                (_, true) => Anchor::BottomRight,
                _ => Anchor::TopRight,
            },
            ..Default::default()
        },
        UiStyle::new(UiLook::Window),
    );
    let heads = button + inside * 2.0;
    let mut high = heads;
    if !folded {
        let element = UiElement {
            anchor: Anchor::Top,
            position: Vec2::new(0.0, inside),
            size: Vec2::new(-inside * 2.0, button),
            fill: Vec2::new(1.0, 0.0),
            ..Default::default()
        };
        let head = sheet.add(panel, "Head", element, ());
        let tabs = UiElement {
            anchor: Anchor::Left,
            size: Vec2::new(-button - GAP, 0.0),
            fill: Vec2::ONE,
            ..Default::default()
        };
        let tabs = sheet.add(head, "Tabs", tabs, ());
        let all = [
            (Control::Show(false), "Car", "car-profile"),
            (Control::Show(true), "Ship", "sailboat"),
        ];
        sheet.buttons(tabs, 1.0, &all);
        fold_button(&mut sheet, head, button, upright, false);

        // The bar to scroll with is beside what is above and below the list.
        let bar = 10.0;
        let element = UiElement {
            anchor: Anchor::Top,
            position: Vec2::new(0.0, inside + button + 8.0),
            size: Vec2::new((bar - inside) * 2.0, -(inside + button + 8.0) * 2.0),
            fill: Vec2::ONE,
            padding: Vec2::new(bar, 2.0),
            ..Default::default()
        };
        let parts = (
            UiScroll {
                position: scrolled.unwrap_or(0.0),
                ..Default::default()
            },
            UiList {
                gap: GAP * unit,
                align: Align::Stretch,
                ..Default::default()
            },
        );
        let list = sheet.add(panel, "Settings list", element, parts);
        sheet.list = list;
        match at_sea {
            true => sheet.ship(),
            false => sheet.car(),
        }
        let row = sheet.row("Details", sheet.row);
        let all = [(Control::Details, "Other small details", "arrows-clockwise")];
        sheet.buttons(row, 1.0, &all);
        sheet.world.resource_mut::<Layout>().pages = Some((at_sea, list));
        let room = match upright {
            true => size.y * 0.43,
            false => size.y - edge * 2.0,
        };
        high = ((inside + button + 8.0) * 2.0 + sheet.high + 4.0).min(room);
    }

    // What matters most is always there.
    let element = UiElement {
        anchor: Anchor::Bottom,
        position: Vec2::new(0.0, -inside),
        size: Vec2::new(-inside * 2.0, button),
        fill: Vec2::new(1.0, 0.0),
        ..Default::default()
    };
    let foot = sheet.add(panel, "Foot", element, ());
    let aside = if folded { button + GAP } else { 0.0 };
    for (control, name, icon, anchor, part) in [
        (
            Control::Surprise,
            "Surprise me",
            "dice-five",
            Anchor::Left,
            0.58,
        ),
        (Control::Drive, "Drive", "play", Anchor::Right, 0.42),
    ] {
        let is_drive = control == Control::Drive;
        let element = UiElement {
            anchor,
            position: Vec2::new(if is_drive { -aside } else { 0.0 }, 0.0),
            size: Vec2::new(-GAP * 0.5 - aside * part, 0.0),
            fill: Vec2::new(part, 1.0),
            padding: Vec2::new(6.0, 0.0),
            ..Default::default()
        };
        let look = if is_drive {
            UiLook::Secondary
        } else {
            UiLook::Primary
        };
        let parts = (
            control,
            UiStyle::new(look),
            UiButton::default(),
            sheet.words(name, 16.0, Anchor::Center),
            sheet.icon(icon, 21.0),
        );
        sheet.add(foot, name, element, parts);
    }
    if folded {
        fold_button(&mut sheet, foot, button, upright, true);
    }
    let wide = if folded && !upright { 330.0 } else { wide };
    if let Some(mut element) = sheet.world.get_mut::<UiElement>(panel) {
        element.size = Vec2::new(wide, high) * unit;
        let y = match (upright, folded) {
            (true, _) => -below,
            (_, true) => -edge,
            _ => edge,
        };
        element.position = Vec2::new(if upright { 0.0 } else { -edge }, y) * unit;
    }

    // The name, and what one can do.
    let left = if upright { 16.0 } else { 20.0 };
    let title = if upright || size.y < 480.0 {
        24.0
    } else {
        30.0
    };
    let dark = hex(0x10202c);
    for (is_note, y, letters) in [(false, 14.0, title), (true, 18.0 + title * 1.2, 15.0)] {
        let element = UiElement {
            anchor: Anchor::TopLeft,
            position: Vec2::new(left, y),
            ..Default::default()
        };
        let mut text = sheet.words("", letters, Anchor::Left);
        text.color = Vec4::ONE;
        text.outline = if is_note { 2.0 } else { 2.6 } * unit;
        text.outline_color = dark.with_w(0.8);
        text.font = sheet.world.resource::<Assets<Font>>().find(MEDIUM);
        sheet.add(root, "Title", element, (Title(is_note), text));
    }
    let help = match fingers {
        true => "Drag to look around, pinch to come closer",
        false => "Drag to look around, scroll to come closer",
    };
    let element = UiElement {
        anchor: Anchor::TopLeft,
        position: Vec2::new(left - 2.0, 44.0 + title * 1.2),
        size: Vec2::new(0.0, 30.0),
        padding: Vec2::new(10.0, 0.0),
        ..Default::default()
    };
    let parts = (
        Help,
        UiPanel {
            color: dark.with_w(0.66),
            corner: 15.0 * unit,
            ..Default::default()
        },
        UiFade::default(),
        sheet.words(help, 14.0, Anchor::Center),
        sheet.icon("hand-swipe-left", 18.0),
    );
    sheet.add(root, "Help", element, parts);
    // Beside the panel if that is at the top right.
    let beside = if upright || folded { 0.0 } else { wide + 8.0 };
    super::pause::add(&mut sheet, root, edge + beside);

    let mut layout = world.resource_mut::<Layout>();
    layout.root = Some(root);
    layout.free = match (upright, folded) {
        (true, _) => {
            let low = 1.0 - (below + high) / size.y;
            (Vec2::new(0.0, 96.0 / size.y), Vec2::new(1.0, low))
        }
        (_, true) => (Vec2::ZERO, Vec2::new(1.0, 1.0 - high / size.y)),
        _ => (Vec2::ZERO, Vec2::new(1.0 - (wide + edge) / size.x, 1.0)),
    };
}

fn fold_button(sheet: &mut Sheet, parent: Entity, size: f32, upright: bool, folded: bool) {
    let element = UiElement {
        anchor: Anchor::Right,
        size: Vec2::splat(size),
        ..Default::default()
    };
    let (icon, hint) = match (folded, upright) {
        (true, _) => ("sliders-horizontal", "Show the settings"),
        (_, true) => ("caret-down", "Hide the settings"),
        _ => ("caret-right", "Hide the settings"),
    };
    let parts = (
        Control::Fold,
        UiStyle::new(UiLook::Secondary),
        UiButton::default(),
        UiIcon {
            filled: false,
            ..sheet.icon(icon, 22.0)
        },
        UiHint { text: hint.into() },
    );
    sheet.add(parent, "Fold", element, parts);
}

/// Shows the settings as they are now.
pub(super) fn show(world: &mut World) {
    world.resource_scope(|world, mut maker: Mut<Maker>| {
        let maker = &mut *maker;
        let chosen = UiTheme {
            text: hex(0xffdf85),
            raised: hex(0x5f5021),
            line: hex(0xffc93c),
            border: 1.5,
            ..world.resource::<GameTheme>().0.clone()
        };
        let mut controls = world.query::<(Entity, &Control)>();
        let controls: Vec<_> = (controls.iter(world))
            .map(|(entity, control)| (entity, *control))
            .collect();
        for (entity, control) in controls {
            let on = control.is_on(maker);
            let check = world.get::<Children>(entity).map(|children| children[0]);
            let mut entity = world.entity_mut(entity);
            match control {
                Control::Slide(amount) => {
                    if let Some(mut bar) = entity.get_mut::<UiBar>() {
                        bar.value = amount.part(maker);
                    }
                }
                Control::Color(..) => {
                    if let Some(mut panel) = entity.get_mut::<UiPanel>() {
                        let line = if on { 1.0 } else { 0.22 };
                        panel.border_color = Vec4::new(1.0, 1.0, 1.0, line);
                    }
                    let check = check.and_then(|check| world.get_mut::<UiElement>(check));
                    if let Some(mut check) = check {
                        check.visible = on;
                    }
                }
                Control::Spoiler | Control::Rack | Control::Pirate => {
                    if let Some(mut toggle) = entity.get_mut::<UiToggle>() {
                        toggle.on = on;
                    }
                    if let Some(mut button) = entity.get_mut::<UiButton>() {
                        // A kart has no roof.
                        button.enabled =
                            control != Control::Rack || maker.car.kind != CarKind::Kart;
                    }
                }
                Control::Drive => {
                    let moving = maker.moving[maker.at_sea as usize];
                    let words = match (moving, maker.at_sea) {
                        (true, _) => "Stop",
                        (_, true) => "Sail",
                        _ => "Drive",
                    };
                    if let Some(mut text) = entity.get_mut::<UiText>() {
                        if text.text != words {
                            text.text = words.into();
                        }
                    }
                    if let Some(mut icon) = entity.get_mut::<UiIcon>() {
                        icon.name = if moving { "stop" } else { "play" }.into();
                    }
                }
                Control::Details | Control::Surprise | Control::Fold => {}
                _ => {
                    // Quieter than the one button that most visitors want.
                    if on && !entity.contains::<UiTheme>() {
                        entity.insert(chosen.clone());
                    } else if !on {
                        entity.remove::<UiTheme>();
                    }
                }
            }
        }
        for (value, mut text) in world.query::<(&Value, &mut UiText)>().iter_mut(world) {
            text.text = value.0.words(maker);
        }
        let titles = titles(maker);
        for (title, mut text) in world.query::<(&Title, &mut UiText)>().iter_mut(world) {
            text.text.clone_from(&titles[title.0 as usize]);
        }
        let mut help = world.query_filtered::<&mut UiElement, With<Help>>();
        for mut help in help.iter_mut(world) {
            help.visible = !maker.touched;
        }
    });
}

/// A name for this vehicle, and what it is.
fn titles(maker: &Maker) -> [String; 2] {
    const FIRST: [&str; 12] = [
        "Rusty", "Happy", "Golden", "Lazy", "Salty", "Brave", "Bouncy", "Lucky", "Sleepy",
        "Mighty", "Grumpy", "Swift",
    ];
    const ROAD: [&str; 11] = [
        "Badger", "Comet", "Pickle", "Beetle", "Rocket", "Muffin", "Hornet", "Turnip", "Fox",
        "Pebble", "Thunder",
    ];
    const SEA: [&str; 11] = [
        "Parrot", "Mermaid", "Herring", "Kraken", "Gull", "Lobster", "Dolphin", "Pearl", "Whale",
        "Barnacle", "Storm",
    ];
    let name = |seed: u32, last: &[&str; 11]| {
        let seed = seed as usize;
        format!("{} {}", FIRST[seed * 7 % 12], last[seed * 5 % 11])
    };
    if maker.at_sea {
        let Ship {
            length,
            masts,
            pirate,
            ..
        } = maker.ship;
        let kind = if pirate {
            "Pirate ship"
        } else {
            "Sailing ship"
        };
        let masts = match masts {
            1 => "one mast".into(),
            masts => format!("{masts} masts"),
        };
        return [
            format!("The {}", name(maker.ship.seed, &SEA)),
            format!("{kind}, {length:.1} m, {masts}"),
        ];
    }
    let kind = match maker.car.kind {
        CarKind::Kart => "Kart",
        CarKind::Small => "Small car",
        CarKind::Sports => "Sports car",
        CarKind::OffRoad => "Off-road car",
        CarKind::Pickup => "Pickup",
        CarKind::Van => "Van",
    };
    [
        name(maker.car.seed, &ROAD),
        format!("{kind}, {:.1} m long", maker.car.length),
    ]
}
