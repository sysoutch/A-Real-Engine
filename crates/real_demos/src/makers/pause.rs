//! The menu that Escape, P or Start on a gamepad open and close.

use bevy_ecs::prelude::*;
use real_audio::Audio;
use real_engine::prelude::*;
use real_ui::*;

use super::panel::{round, Layout, Sheet};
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

/// How to drive: with what, and what it does.
fn lessons(fingers: bool, at_sea: bool) -> [(&'static str, &'static str); 5] {
    let (drive, hold, back) = match at_sea {
        true => ("Sail and steer", "Anchor, and tight turns", "Off the shore"),
        false => (
            "Drive and steer",
            "Handbrake, to drift",
            "Back on the wheels",
        ),
    };
    match fingers {
        true => [
            ("arrow-fat-up", drive),
            (if at_sea { "anchor" } else { "tire" }, hold),
            ("arrow-counter-clockwise", back),
            ("sliders-horizontal", "Change it on the way"),
            ("hand-swipe-left", "Drag to look around"),
        ],
        false => [
            ("W A S D", drive),
            ("Space", hold),
            ("R", back),
            ("C", "Stop, and change it"),
            ("Mouse", "Drag to look around"),
        ],
    }
}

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
        let round = round(sheet, size);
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
    let at_sea = sheet.world.resource::<Maker>().at_sea;
    let lessons = lessons(sheet.fingers, at_sea);
    let line = 24.0;
    let learn = lessons.len() as f32 * line + 14.0;
    // On a phone that lies on its side, there is only room beside the buttons.
    let is_flat = high_of(sheet) < 460.0;
    let buttons = title + count * (button + gap);
    let high = match is_flat {
        true => edge * 2.0 + buttons.max(title + gap + learn),
        false => edge * 2.0 + buttons + gap + learn,
    };
    let wide = 300.0;
    let element = UiElement {
        anchor: Anchor::Center,
        size: Vec2::new(if is_flat { wide * 2.0 } else { wide }, high),
        padding: Vec2::splat(edge),
        visible: sheet.world.resource::<Time>().paused,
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
    let parts = (Menu, window, UiStyle::new(UiLook::Window), solid);
    let menu = sheet.add(root, "Pause menu", element, parts);
    let column = wide - edge * 2.0;
    let element = UiElement {
        anchor: Anchor::TopLeft,
        size: Vec2::new(column, buttons),
        ..Default::default()
    };
    let list = UiList {
        gap: gap * sheet.unit,
        align: Align::Stretch,
        ..Default::default()
    };
    let window = menu;
    let menu = sheet.add(window, "Choices", element, list);
    let element = UiElement {
        anchor: if is_flat {
            Anchor::TopRight
        } else {
            Anchor::BottomLeft
        },
        position: Vec2::new(0.0, if is_flat { title + gap } else { 0.0 }),
        size: Vec2::new(column, learn),
        ..Default::default()
    };
    let help = sheet.add(window, "How to drive", element, ());
    for (index, (with, what)) in lessons.into_iter().enumerate() {
        let element = UiElement {
            anchor: Anchor::TopLeft,
            position: Vec2::new(0.0, 14.0 + index as f32 * line),
            size: Vec2::new(column, line),
            ..Default::default()
        };
        let row = sheet.add(help, "Row", element, ());
        let place = |anchor: Anchor, x: f32, wide: f32| UiElement {
            anchor,
            position: Vec2::new(x, 0.0),
            size: Vec2::new(wide, line),
            ..Default::default()
        };
        let style = UiStyle::new(UiLook::Text);
        match sheet.fingers {
            true => {
                let icon = sheet.icon(with, 18.0);
                sheet.add(row, "With", place(Anchor::Left, 0.0, 28.0), (style, icon));
            }
            false => {
                let words = sheet.words(with, 14.0, Anchor::Left);
                sheet.add(row, "With", place(Anchor::Left, 2.0, 74.0), (style, words));
            }
        }
        let from = if sheet.fingers { 38.0 } else { 80.0 };
        let words = sheet.words(what, 14.0, Anchor::Left);
        let element = place(Anchor::Left, from, column - from);
        sheet.add(row, "What", element, (UiStyle::new(UiLook::Note), words));
    }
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

/// How high the screen is, in the lengths of a sheet.
fn high_of(sheet: &Sheet) -> f32 {
    let window = sheet.world.resource::<WindowState>();
    let (wide, high) = (window.width.max(1) as f32, window.height.max(1) as f32);
    UNITS / sheet.unit * high / wide.min(high)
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
                let (dice, cursor, at_sea) = (maker.dice, maker.view.cursor, maker.at_sea);
                let mut fresh = Maker::first(at_sea);
                (fresh.dice, fresh.view.cursor) = (dice, cursor);
                world.insert_resource(fresh);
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
