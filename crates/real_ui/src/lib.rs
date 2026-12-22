//! Text, pictures, buttons and bars on the screen.
//!
//! Elements are objects like all others. Ones inside others are their children.

mod components;
mod input;
mod layout;
mod text;

pub use components::{
    Align, Anchor, Created, Direction, UiBar, UiButton, UiElement, UiList, UiPanel, UiText,
};
pub use input::{UiEvent, UiState};
pub use layout::{arrange, Area};
pub use text::Font;

/// How many units the shorter side of the screen has.
pub const UNITS: f32 = 720.0;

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
        app.tick(0.01);
        touch(&mut app, 5, TouchPhase::Ended, 440.0);
        app.tick(0.01);
        assert_eq!(events(&app), [UiEvent::Clicked(left)]);
        app.tick(0.01);
        assert_eq!(app.world.resource::<UiState>().hovered, None);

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
