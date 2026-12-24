//! Text, pictures, buttons and bars on the screen.
//!
//! [`Text2d`] is text in the world of a flat game.
//!
//! Elements are objects like all others. Ones inside others are their children.

mod components;
mod controls;
mod icon_names;
mod input;
mod keys;
mod layout;
mod pointer;
mod popup;
mod text;
mod text_2d;
mod theme;
mod typing;

pub use components::{
    Align, Anchor, Created, Direction, UiBar, UiButton, UiElement, UiIcon, UiList, UiPanel, UiText,
};
pub use controls::{
    FieldKind, UiChoice, UiFade, UiField, UiHint, UiOpen, UiScroll, UiToggle, UiWindow,
};
pub use icon_names::ICONS;
pub use input::{set_toggle, UiEvent, UiState};
pub use layout::{arrange, theme_of, Area};
pub use text::Font;
pub use text_2d::{text_area, write, write_for, Text2d};
pub use theme::{contrast, ink_on, GameTheme, Showing, UiLook, UiStyle, UiTheme, THEMES};

/// How many units the shorter side of the screen has.
pub const UNITS: f32 = 720.0;

/// The name of the font that comes with the engine and whose letters are all
/// equally wide.
pub const MONOSPACE: &str = "monospace";

/// The name of the font of ready-made parts. It is heavier than the engine's
/// usual one, and so easier to read on buttons.
pub const MEDIUM: &str = "medium";

/// How many units wide and high the screen is.
pub fn screen_size(window: &WindowState) -> Vec2 {
    let pixels = Vec2::new(window.width as f32, window.height as f32).max(Vec2::ONE);
    pixels / pixels.min_element() * UNITS
}

/// The letter of an icon in the Phosphor fonts. "arrow left" and "Arrow_Left"
/// are the same as "arrow-left".
pub fn icon(name: &str) -> Option<char> {
    let find = |name: &str| {
        let found = ICONS.binary_search_by(|(other, _)| (*other).cmp(name));
        found.ok().map(|index| ICONS[index].1)
    };
    let tidy = || name.trim().to_lowercase().replace([' ', '_'], "-");
    find(name).or_else(|| find(&tidy()))
}

pub mod prelude {
    pub use crate::*;
}

use bevy_ecs::prelude::*;
use real_engine::prelude::*;

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UiSet {
    /// In `PreUpdate`: turns input into [`UiState`].
    Input,
    /// In `PostUpdate`: decides where everything is.
    Layout,
}

pub fn plugin(app: &mut App) {
    let text = text::Text::new(&mut app.world.resource_mut());
    app.world.insert_resource(text);
    let writer = text_2d::Writer::new(&mut app.world.resource_mut());
    app.world.insert_resource(writer);
    app.world.init_resource::<Assets<Font>>();
    let mut fonts = app.world.resource_mut::<Assets<Font>>();
    fonts.add_named(MONOSPACE, Font::monospace());
    let medium = include_bytes!("../fonts/Ubuntu-Medium.ttf").to_vec();
    let medium = Font::from_bytes(medium).expect("the built-in font works");
    let medium = fonts.add_named(MEDIUM, medium);
    app.world.resource_mut::<text::Text>().medium = Some(medium);
    app.world.init_resource::<GameTheme>();
    app.world.init_resource::<UiState>();
    app.add_systems(Stage::PreUpdate, input::interact.in_set(UiSet::Input));
    app.add_systems(
        Stage::PostUpdate,
        ((input::animate, arrange).chain(), text_2d::write)
            .in_set(UiSet::Layout)
            .after(EngineSet::Transforms),
    );
}

#[cfg(test)]
#[path = "tests.rs"]
mod parts_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new();
        plugin(&mut app);
        // One pixel per unit.
        let mut window = app.world.resource_mut::<WindowState>();
        (window.width, window.height) = (1280, 720);
        app
    }

    fn press(app: &mut App, key: KeyCode) {
        app.world.resource_mut::<Input>().set_key(key, true);
        app.tick(0.01);
        app.world.resource_mut::<Input>().set_key(key, false);
        app.tick(0.01);
    }

    #[test]
    fn elements_are_placed_and_text_makes_room() {
        let mut app = app();
        let list = app
            .world
            .spawn((
                UiElement {
                    anchor: Anchor::BottomRight,
                    position: Vec2::new(-10.0, -10.0),
                    size: Vec2::new(200.0, 0.0),
                    padding: Vec2::splat(20.0),
                    ..Default::default()
                },
                UiList {
                    gap: 5.0,
                    align: Align::Stretch,
                    ..Default::default()
                },
            ))
            .id();
        let long = "Some words that do not fit into a single line";
        let texts = [long, "شكرا", "One"];
        let ids = texts.map(|text| {
            let entity = app.world.spawn((UiText::new(text, 20.0), ChildOf(list)));
            entity.id()
        });
        app.tick(0.01);
        let state = app.world.resource::<UiState>();
        let [first, second, third] = ids.map(|id| state.area(id).unwrap());
        assert_eq!(third.size, Vec2::new(160.0, 25.0));
        assert!(first.size.y >= 75.0, "wraps: {first:?}");
        assert_eq!(second.min.y, first.min.y + first.size.y + 5.0);
        let list = state.area(list).unwrap();
        assert_eq!(list.min + list.size, Vec2::new(1270.0, 710.0));
        assert!(!app.world.resource::<Overlay>().0.is_empty());
    }

    #[test]
    fn icons_stand_alone_or_in_front_of_text() {
        assert!(ICONS.is_sorted());
        assert_eq!(icon("Arrow_Left"), icon("arrow-left"));
        assert_eq!(
            (icon("arrow-left").is_some(), icon("nonsense")),
            (true, None)
        );

        let mut app = app();
        let heart = |filled: bool| UiIcon {
            name: "heart".into(),
            filled,
            size: 40.0,
            gap: 10.0,
            ..Default::default()
        };
        let alone = app.world.spawn(heart(false)).id();
        let text = app.world.spawn(UiText::new("One", 20.0)).id();
        app.tick(0.01);
        let quads = |app: &App| app.world.resource::<Overlay>().0.clone();
        let picture = &quads(&app)[0];
        // It is in the middle of its square, which is in the middle of the screen.
        let middle = picture.min + picture.size * 0.5;
        assert!(
            (middle - Vec2::new(640.0, 360.0)).length() < 3.0,
            "{picture:?}"
        );
        let outlined = picture.region;

        app.world.entity_mut(alone).insert(heart(true));
        let both = app
            .world
            .spawn((heart(true), UiText::new("One", 20.0)))
            .id();
        app.tick(0.01);
        assert_ne!(quads(&app)[0].region, outlined, "another font");
        let state = app.world.resource::<UiState>();
        let [alone, text, both] = [alone, text, both].map(|id| state.area(id).unwrap().size);
        assert_eq!(alone, Vec2::splat(40.0));
        assert_eq!(both, Vec2::new(text.x + 50.0, 40.0));
    }

    #[test]
    fn labels_follow_objects_and_use_other_fonts() {
        let mut app = app();
        app.world.spawn((
            Camera::orthographic(7.2),
            Transform::from_xyz(0.0, 0.0, 10.0),
        ));
        let bytes = epaint_default_fonts::HACK_REGULAR.to_vec();
        let mut fonts = app.world.resource_mut::<Assets<Font>>();
        let font = fonts.add_named("hack.ttf", Font::from_bytes(bytes).unwrap());
        assert!(Font::from_bytes(vec![1, 2, 3]).is_err());
        let hero = app.world.spawn(Transform::from_xyz(2.0, 1.0, 0.0)).id();
        let element = UiElement {
            follow: true,
            position: Vec2::new(0.0, -50.0),
            ..Default::default()
        };
        let mut text = UiText::new("iiiiiiii", 20.0);
        let narrow = app.world.spawn((element, text.clone(), ChildOf(hero))).id();
        text.font = Some(font);
        let wide = app.world.spawn((element, text, ChildOf(hero))).id();
        app.tick(0.01);
        let state = app.world.resource::<UiState>();
        let [narrow, wide] = [narrow, wide].map(|id| state.area(id).unwrap());
        // 100 pixels per meter, up from the middle of the screen.
        let away = wide.center() - Vec2::new(840.0, 210.0);
        assert!(away.length() < 1.5, "{wide:?}");
        assert!(wide.size.x > narrow.size.x * 1.5, "{narrow:?} {wide:?}");
    }

    #[test]
    fn buttons_and_sliders_react() {
        let mut app = app();
        let button = |app: &mut App, x: f32| {
            let element = UiElement {
                position: Vec2::new(x, 0.0),
                size: Vec2::new(100.0, 50.0),
                ..Default::default()
            };
            app.world.spawn((element, UiButton::default())).id()
        };
        let left = button(&mut app, -200.0);
        let right = button(&mut app, 200.0);
        let slider = UiBar {
            slider: true,
            ..Default::default()
        };
        let element = UiElement {
            position: Vec2::new(200.0, 100.0),
            size: Vec2::new(100.0, 20.0),
            ..Default::default()
        };
        let slider = app.world.spawn((slider, element)).id();
        app.tick(0.01);
        let events = |app: &App| app.world.resource::<UiState>().events.clone();

        let mouse = |app: &mut App, at: Vec2, down: bool| {
            let mut input = app.world.resource_mut::<Input>();
            input.cursor = at;
            input.set_mouse(MouseButton::Left, down);
            app.tick(0.01);
        };
        mouse(&mut app, Vec2::new(440.0, 360.0), true);
        assert_eq!(events(&app), []);
        mouse(&mut app, Vec2::new(441.0, 360.0), false);
        assert_eq!(events(&app), [UiEvent::Clicked(left)]);
        mouse(&mut app, Vec2::new(815.0, 460.0), true);
        assert_eq!(events(&app), [UiEvent::Changed(slider, 0.25)]);
        mouse(&mut app, Vec2::new(0.0, 0.0), false);

        use real_engine::input::TouchPhase;
        let touch = |app: &mut App, finger: u64, phase: TouchPhase, x: f32| {
            let mut input = app.world.resource_mut::<Input>();
            input.set_touch(finger, phase, Vec2::new(x, 360.0));
        };
        touch(&mut app, 5, TouchPhase::Started, 440.0);
        touch(&mut app, 6, TouchPhase::Started, 840.0);
        app.tick(0.01);
        // Both hold their button at the same time, and none is the mouse.
        let held = |app: &App, entity| app.world.resource::<UiState>().is_held(entity);
        assert!(held(&app, left) && held(&app, right));
        assert!(!app.world.resource::<Input>().mouse(MouseButton::Left));
        // A third one, on the game, is.
        touch(&mut app, 7, TouchPhase::Started, 5.0);
        touch(&mut app, 7, TouchPhase::Moved, 25.0);
        touch(&mut app, 5, TouchPhase::Moved, 445.0);
        let input = app.world.resource::<Input>();
        assert!(input.mouse(MouseButton::Left));
        assert_eq!(input.cursor.x, 25.0);
        app.tick(0.01);
        let at = app.world.resource::<UiState>().held_at(left);
        assert_eq!(at, Some(Vec2::new(0.1, 0.0)));
        assert!(app.world.resource::<Input>().mouse(MouseButton::Left));
        touch(&mut app, 7, TouchPhase::Moved, 35.0);
        assert_eq!(app.world.resource::<Input>().dragged().x, 10.0);
        touch(&mut app, 5, TouchPhase::Ended, 440.0);
        app.tick(0.01);
        assert_eq!(events(&app), [UiEvent::Clicked(left)]);
        assert!(held(&app, right) && !held(&app, left));
        // Lifted somewhere else, a button does nothing.
        touch(&mut app, 6, TouchPhase::Ended, 640.0);
        touch(&mut app, 7, TouchPhase::Ended, 35.0);
        app.tick(0.01);
        assert_eq!(events(&app), []);
        assert_eq!(app.world.resource::<UiState>().hovered, None);
        assert!(app.world.resource::<Input>().fingers().is_empty());
        // Down and up within one frame is still a tap.
        touch(&mut app, 8, TouchPhase::Started, 440.0);
        touch(&mut app, 8, TouchPhase::Ended, 440.0);
        app.tick(0.01);
        assert_eq!(events(&app), [UiEvent::Clicked(left)]);

        press(&mut app, KeyCode::ArrowRight);
        assert_eq!(app.world.resource::<UiState>().focused, Some(left));
        press(&mut app, KeyCode::ArrowRight);
        assert_eq!(app.world.resource::<UiState>().focused, Some(right));
        app.world
            .resource_mut::<Input>()
            .set_key(KeyCode::Enter, true);
        app.tick(0.01);
        assert_eq!(events(&app), [UiEvent::Clicked(right)]);
        press(&mut app, KeyCode::ArrowDown);
        press(&mut app, KeyCode::ArrowRight);
        assert_eq!(app.world.get::<UiBar>(slider).unwrap().value, 0.05);
    }

    /// The letters that are shown, as their middle, size and color.
    fn written(app: &mut App) -> Vec<(Vec2, Vec2, Vec4)> {
        let mut sprites = app
            .world
            .query_filtered::<(&Sprite, &GlobalTransform), With<Generated>>();
        let shown = sprites
            .iter(&app.world)
            .filter(|(sprite, _)| sprite.size != Vec2::ZERO);
        shown
            .map(|(sprite, place)| {
                let size = Vec2::new(place.0.x_axis.x, place.0.y_axis.y);
                (place.translation().truncate(), size, sprite.color)
            })
            .collect()
    }

    #[test]
    fn letters_in_the_world_have_their_own_colors_and_places() {
        let mut app = app();
        app.world.spawn((
            Camera::orthographic(7.2),
            Transform::from_xyz(0.013, 0.0, 10.0),
        ));
        let fonts = app.world.resource::<Assets<Font>>();
        let (red, blue) = (Vec4::new(1.0, 0.0, 0.0, 1.0), Vec4::new(0.0, 0.0, 1.0, 1.0));
        let text = Text2d {
            text: "/#\nM M\n\n#".into(),
            colors: "01\n1".into(),
            palette: vec![red, blue],
            font: fonts.find(MONOSPACE),
            column: 0.5,
            size: 0.4,
            rows: 2,
            ..Default::default()
        };
        let entity = app.world.spawn(text).id();
        app.tick(0.01);
        let letters = written(&mut app);
        let colors: Vec<Vec4> = letters.iter().map(|letter| letter.2).collect();
        assert_eq!(colors, [red, blue, blue, Vec4::ONE]);
        // Two lines of 40 pixels, with a letter every 20 pixels.
        let far = letters[3].0 - letters[2].0;
        assert!((far.x - 0.4).abs() < 1e-4 && far.y == 0.0, "{far}");
        assert!((letters[0].0.y - letters[2].0.y - 0.4).abs() < 0.1);
        // Their pictures begin on whole pixels of the screen.
        for (middle, size, _) in &letters {
            let left = (middle.x - size.x * 0.5 - 0.013) * 100.0 + 640.0;
            assert!((left - left.round()).abs() < 0.01, "{left}");
        }
        assert_eq!(
            text_area(&app.world, entity),
            Some((Vec2::new(0.6, 0.8), Vec2::ZERO))
        );

        // The other picture has one letter, and in a mirror it is on the right.
        let mut text = app.world.get_mut::<Text2d>(entity).unwrap();
        text.picture = 1;
        text.mirrored = true;
        text.backing = Vec4::new(0.0, 0.0, 0.0, 1.0);
        app.tick(0.01);
        let letters = written(&mut app);
        assert_eq!(letters.len(), 2, "the letter and what is behind it");
        assert!(letters.iter().all(|letter| (letter.0.x - 0.2).abs() < 0.02));

        // Far away from the camera, nothing is written.
        app.world
            .get_mut::<Transform>(entity)
            .unwrap()
            .translation
            .x = 50.0;
        app.tick(0.01);
        assert!(written(&mut app).is_empty());
        app.world
            .get_mut::<Transform>(entity)
            .unwrap()
            .translation
            .x = 0.0;
        app.tick(0.01);
        app.world.despawn(entity);
        app.tick(0.01);
        assert!(written(&mut app).is_empty());
    }

    #[test]
    fn texts_on_the_screen_have_colors_for_single_letters_too() {
        let mut app = app();
        let gold = Vec4::new(1.0, 0.7, 0.1, 1.0);
        app.world.spawn(UiText {
            colors: "  0\n0".into(),
            palette: vec![gold],
            ..UiText::new("ab c\nd", 20.0)
        });
        app.tick(0.01);
        let quads = &app.world.resource::<Overlay>().0;
        let colors: Vec<Vec4> = quads.iter().map(|quad| quad.color).collect();
        assert_eq!(colors, [Vec4::ONE, Vec4::ONE, Vec4::ONE, gold]);
        app.world
            .query::<&mut UiText>()
            .single_mut(&mut app.world)
            .unwrap()
            .colors = " 0".into();
        app.tick(0.01);
        assert_eq!(app.world.resource::<Overlay>().0[1].color, gold);
    }
}
