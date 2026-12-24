//! The menu that Escape, P or Start on a gamepad open and close.

use bevy_ecs::prelude::*;
use real_audio::Audio;
use real_engine::prelude::*;
use real_ui::*;

use super::panel::{Layout, Sheet};
use super::{Maker, Sounds};

#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(super) enum Choice {
    /// The round button for fingers, which have no keys.
    Pause,
    Continue,
    Again,
    Quit,
}

#[derive(Component)]
pub(super) struct Menu;

/// The menu, and for fingers the button that opens it, `right` from the edge.
pub(super) fn add(sheet: &mut Sheet, root: Entity, right: f32) {
    if sheet.fingers {
        let size = 44.0;
        let element = UiElement {
            anchor: Anchor::TopRight,
            position: Vec2::new(-right, 10.0),
            size: Vec2::splat(size),
            ..Default::default()
        };
        let round = UiTheme {
            corner: size * 0.5 * sheet.unit,
            ..sheet.world.resource::<GameTheme>().0.clone()
        };
        let parts = (
            Choice::Pause,
            UiStyle::new(UiLook::Secondary),
            round,
            UiButton::default(),
            sheet.icon("pause", 22.0),
        );
        sheet.add(root, "Pause", element, parts);
    }

    let mut all = vec![
        (Choice::Continue, "Continue", "play"),
        (Choice::Again, "Start again", "arrow-counter-clockwise"),
    ];
    // A page in a browser cannot be closed from inside.
    if cfg!(not(target_arch = "wasm32")) {
        all.push((Choice::Quit, "Quit", "sign-out"));
    }
    let (edge, title, button, gap) = (18.0, 34.0, 46.0, 8.0);
    let count = all.len() as f32;
    let high = edge * 2.0 + title + count * (button + gap);
    let element = UiElement {
        anchor: Anchor::Center,
        size: Vec2::new(280.0, high),
        padding: Vec2::splat(edge),
        visible: sheet.world.resource::<Time>().paused,
        ..Default::default()
    };
    let list = UiList {
        gap: gap * sheet.unit,
        align: Align::Stretch,
        ..Default::default()
    };
    let window = UiWindow {
        shade: Vec4::new(0.01, 0.025, 0.04, 0.62),
        ..Default::default()
    };
    // What is behind it does not shine through.
    let usual = sheet.world.resource::<GameTheme>().0.clone();
    let solid = UiTheme {
        surface: usual.surface.with_w(1.0),
        ..usual
    };
    let parts = (Menu, window, list, UiStyle::new(UiLook::Window), solid);
    let menu = sheet.add(root, "Pause menu", element, parts);
    let row = |high: f32| UiElement {
        size: Vec2::new(0.0, high),
        ..Default::default()
    };
    let words = sheet.words("Paused", 26.0, Anchor::Center);
    let parts = (UiStyle::new(UiLook::Title), words);
    sheet.add(menu, "Paused", row(title), parts);
    for (choice, words, icon) in all {
        let look = match choice {
            Choice::Continue => UiLook::Primary,
            _ => UiLook::Secondary,
        };
        let parts = (
            choice,
            UiStyle::new(look),
            UiButton::default(),
            sheet.words(words, 16.0, Anchor::Center),
            sheet.icon(icon, 21.0),
        );
        sheet.add(menu, words, row(button), parts);
    }
}

/// Opens and closes the menu, and does what was chosen in it.
pub(super) fn pause(world: &mut World) {
    let was = world.resource::<Time>().paused;
    let mut menus = world.query_filtered::<&UiElement, With<Menu>>();
    let open = menus.iter(world).any(|menu| menu.visible);
    // The window closes itself with Escape and with B.
    let mut paused = was && open;

    let input = world.resource::<Input>();
    let keys = [KeyCode::Escape, KeyCode::KeyP];
    if keys.into_iter().any(|key| input.key_pressed(key)) || input.pad_pressed(GamepadButton::Start)
    {
        paused = !paused;
    }
    for event in world.resource::<UiState>().events.clone() {
        let UiEvent::Clicked(entity) = event else {
            continue;
        };
        let Some(choice) = world.get::<Choice>(entity).copied() else {
            continue;
        };
        paused = choice == Choice::Pause;
        match choice {
            Choice::Again => {
                let maker = world.resource::<Maker>();
                let (dice, cursor, at_sea) = (maker.dice, maker.cursor, maker.at_sea);
                world.insert_resource(Maker {
                    dice,
                    cursor,
                    ..Maker::first(at_sea)
                });
                world.insert_resource(Layout::default().replaces(world.resource::<Layout>()));
            }
            Choice::Quit => world.resource_mut::<AppExit>().0 = true,
            Choice::Pause | Choice::Continue => {}
        }
    }
    if paused != was {
        world.resource_mut::<Time>().paused = paused;
        let click = world.resource::<Sounds>().click;
        world.resource_mut::<Audio>().play(click);
    }
    let mut menus = world.query_filtered::<&mut UiElement, With<Menu>>();
    for mut menu in menus.iter_mut(world) {
        menu.visible = paused;
    }
}
