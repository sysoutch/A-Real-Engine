//! Text, pictures, buttons and bars on the screen.
//!
//! Elements are objects like all others. Ones inside others are their children.

mod components;
mod icon_names;
mod input;
mod layout;
mod text;

pub use components::{
    Align, Anchor, Created, Direction, UiBar, UiButton, UiElement, UiIcon, UiList, UiPanel, UiText,
};
pub use icon_names::ICONS;
pub use input::{UiEvent, UiState};
pub use layout::{arrange, Area};
pub use text::Font;

/// How many units the shorter side of the screen has.
pub const UNITS: f32 = 720.0;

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
    app.world.init_resource::<Assets<Font>>();
    app.world.init_resource::<UiState>();
    app.add_systems(Stage::PreUpdate, input::interact.in_set(UiSet::Input));
    app.add_systems(
        Stage::PostUpdate,
        arrange.in_set(UiSet::Layout).after(EngineSet::Transforms),
    );
}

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
}
