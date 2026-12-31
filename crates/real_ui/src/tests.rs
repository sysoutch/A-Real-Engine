//! Ready-made parts under the hands of a player.

use real_engine::input::{TouchPhase, Typed};
use real_engine::prelude::*;
use real_engine::writing::{Clipboard, Writing};

use crate::*;

fn app() -> App {
    let mut app = App::new();
    plugin(&mut app);
    // One pixel per unit.
    let mut window = app.world.resource_mut::<WindowState>();
    (window.width, window.height) = (1280, 720);
    app
}

fn at(x: f32, y: f32, width: f32, height: f32) -> UiElement {
    UiElement {
        anchor: Anchor::TopLeft,
        position: Vec2::new(x, y),
        size: Vec2::new(width, height),
        ..Default::default()
    }
}

fn state(app: &App) -> &UiState {
    app.world.resource::<UiState>()
}

fn input(app: &mut App) -> Mut<'_, Input> {
    app.world.resource_mut::<Input>()
}

fn mouse(app: &mut App, x: f32, y: f32, down: bool) -> Vec<UiEvent> {
    let mut input = input(app);
    input.cursor = Vec2::new(x, y);
    input.touch = false;
    input.set_mouse(MouseButton::Left, down);
    app.tick(0.02);
    state(app).events.clone()
}

fn click(app: &mut App, x: f32, y: f32) -> Vec<UiEvent> {
    let mut events = mouse(app, x, y, true);
    events.extend(mouse(app, x, y, false));
    events
}

fn finger(app: &mut App, phase: TouchPhase, x: f32, y: f32) -> Vec<UiEvent> {
    input(app).set_touch(1, phase, Vec2::new(x, y));
    app.tick(0.02);
    state(app).events.clone()
}

fn press(app: &mut App, key: KeyCode) -> Vec<UiEvent> {
    input(app).set_key(key, true);
    app.tick(0.02);
    let events = state(app).events.clone();
    input(app).set_key(key, false);
    app.tick(0.02);
    events
}

fn pad(app: &mut App, button: GamepadButton) -> Vec<UiEvent> {
    input(app).set_pad(button, true);
    app.tick(0.02);
    let events = state(app).events.clone();
    input(app).set_pad(button, false);
    app.tick(0.02);
    events
}

fn typed(app: &mut App, what: Typed) -> Vec<UiEvent> {
    input(app).typed.push(what);
    app.tick(0.02);
    state(app).events.clone()
}

fn key(key: KeyCode, shift: bool, command: bool) -> Typed {
    Typed::Key {
        key,
        shift,
        command,
    }
}

fn wait(app: &mut App, frames: u32) {
    for _ in 0..frames {
        app.tick(0.02);
    }
}

fn text(app: &App, entity: Entity) -> String {
    app.world.get::<UiText>(entity).unwrap().text.clone()
}

fn field(app: &mut App, kind: FieldKind, longest: u32, y: f32) -> Entity {
    let field = UiField {
        hint: "Name".into(),
        kind,
        longest,
    };
    let look = UiStyle::new(UiLook::Field);
    let words = UiText {
        align: Anchor::Left,
        ..UiText::new("", 24.0)
    };
    let id = app
        .world
        .spawn((field, look, words, at(100.0, y, 300.0, 60.0)));
    id.id()
}

#[test]
fn players_write_select_copy_and_undo() {
    let mut app = app();
    let name = field(&mut app, FieldKind::Text, 24, 100.0);
    app.tick(0.02);
    assert_eq!(app.world.resource::<Writing>().fields.len(), 1);
    // Nothing is written before the field is open.
    typed(&mut app, Typed::Text("x".into()));
    assert_eq!(text(&app, name), "");
    assert_eq!(click(&mut app, 200.0, 130.0), [UiEvent::Clicked(name)]);
    assert!(app.world.resource::<Input>().is_typing());
    assert!(app.world.resource::<Writing>().open.is_some());

    let events = typed(&mut app, Typed::Text("Grüße an Ada".into()));
    assert_eq!(events, [UiEvent::Typed(name)]);
    // Back over a whole word, and one letter with two bytes.
    typed(&mut app, key(KeyCode::Backspace, false, true));
    assert_eq!(text(&app, name), "Grüße an ");
    typed(&mut app, key(KeyCode::Home, false, false));
    for _ in 0..3 {
        typed(&mut app, key(KeyCode::ArrowRight, false, false));
    }
    typed(&mut app, key(KeyCode::Backspace, false, false));
    assert_eq!(text(&app, name), "Grße an ");
    typed(&mut app, Typed::Shortcut('z'));
    assert_eq!(text(&app, name), "Grüße an ");
    typed(&mut app, Typed::Shortcut('y'));
    assert_eq!(text(&app, name), "Grße an ");

    typed(&mut app, Typed::Shortcut('a'));
    typed(&mut app, Typed::Shortcut('x'));
    assert_eq!(text(&app, name), "");
    assert_eq!(app.world.resource::<Clipboard>().paste(), "Grße an ");
    typed(&mut app, Typed::Shortcut('v'));
    typed(&mut app, Typed::Shortcut('v'));
    typed(&mut app, Typed::Shortcut('v'));
    typed(&mut app, Typed::Shortcut('v'));
    assert_eq!(text(&app, name), "Grße an ".repeat(3), "24 letters at most");
    typed(&mut app, key(KeyCode::Home, true, false));
    typed(&mut app, Typed::Text("Ada\nLove".into()));
    assert_eq!(text(&app, name), "Ada Love");
    // The first word, with a double click.
    click(&mut app, 115.0, 130.0);
    click(&mut app, 115.0, 130.0);
    typed(&mut app, Typed::Text("Bo".into()));
    assert_eq!(text(&app, name), "Bo Love");
    // And everything, by dragging over it.
    mouse(&mut app, 101.0, 130.0, true);
    app.world.resource_mut::<UiState>().clicks.2 = 1;
    mouse(&mut app, 390.0, 130.0, true);
    mouse(&mut app, 390.0, 130.0, false);
    typed(&mut app, Typed::Text("Eve".into()));
    assert_eq!(text(&app, name), "Eve");

    let events = typed(&mut app, key(KeyCode::Enter, false, false));
    assert_eq!(events, [UiEvent::Submitted(name)]);
    assert!(!app.world.resource::<Input>().is_typing());
}

#[test]
fn fields_take_numbers_secrets_browsers_and_gamepads() {
    let mut app = app();
    let number = field(&mut app, FieldKind::Number, 0, 100.0);
    let secret = field(&mut app, FieldKind::Secret, 0, 200.0);
    let name = field(&mut app, FieldKind::Text, 0, 300.0);
    app.tick(0.02);
    click(&mut app, 200.0, 130.0);
    typed(&mut app, Typed::Text("-1x2,5.7-".into()));
    assert_eq!(text(&app, number), "-12.57");
    // On to the next field, which is open at once.
    typed(&mut app, key(KeyCode::Tab, false, false));
    typed(&mut app, Typed::Text("abc".into()));
    typed(&mut app, Typed::Shortcut('a'));
    typed(&mut app, Typed::Shortcut('c'));
    assert_eq!(text(&app, secret), "abc");
    assert_eq!(
        app.world.resource::<Clipboard>().paste(),
        "",
        "secrets stay"
    );
    typed(&mut app, key(KeyCode::Tab, true, false));
    typed(&mut app, Typed::Whole("12a".into(), 3, 3));
    assert_eq!(
        text(&app, number),
        "12",
        "what the browser wrote is checked"
    );

    // A gamepad: down to the last field, which has no text yet.
    typed(&mut app, key(KeyCode::Escape, false, false));
    pad(&mut app, GamepadButton::DPadDown);
    pad(&mut app, GamepadButton::DPadDown);
    assert_eq!(state(&app).focused, Some(name));
    pad(&mut app, GamepadButton::South);
    pad(&mut app, GamepadButton::DPadDown);
    pad(&mut app, GamepadButton::DPadDown);
    pad(&mut app, GamepadButton::DPadRight);
    pad(&mut app, GamepadButton::DPadUp);
    assert_eq!(text(&app, name), "BA");
    pad(&mut app, GamepadButton::West);
    assert_eq!(text(&app, name), "B");
    let events = pad(&mut app, GamepadButton::South);
    assert_eq!(events, [UiEvent::Submitted(name)]);
    assert_eq!(state(&app).writing(), None);
}

/// Twenty rows of 50 units, of which 200 units are seen.
fn list(app: &mut App) -> (Entity, Vec<Entity>) {
    let list = UiList {
        gap: 0.0,
        align: Align::Stretch,
        ..Default::default()
    };
    let place = at(100.0, 100.0, 300.0, 200.0);
    let list = app.world.spawn((UiScroll::default(), list, place)).id();
    let rows = (0..20).map(|_| {
        let row = (UiButton::default(), at(0.0, 0.0, 0.0, 50.0), ChildOf(list));
        app.world.spawn(row).id()
    });
    let rows = rows.collect();
    app.tick(0.02);
    (list, rows)
}

#[test]
fn lists_scroll_with_wheel_finger_bar_and_keys() {
    let mut app = app();
    let (list, rows) = list(&mut app);
    let place = |app: &App| app.world.get::<UiScroll>(list).unwrap().position;
    mouse(&mut app, 200.0, 120.0, false);
    input(&mut app).scroll.y = -1.0;
    app.tick(0.02);
    input(&mut app).scroll.y = 0.0;
    wait(&mut app, 60);
    assert_eq!(place(&app), 90.0);
    // The first row is gone, and the one that is there now is clicked.
    assert_eq!(click(&mut app, 200.0, 115.0), [UiEvent::Clicked(rows[2])]);
    assert_eq!(click(&mut app, 200.0, 320.0), [], "below what is seen");

    // A finger moves the list instead of pressing the row.
    finger(&mut app, TouchPhase::Started, 200.0, 250.0);
    assert!(state(&app).is_held(rows[4]));
    let mut events = finger(&mut app, TouchPhase::Moved, 200.0, 220.0);
    assert!(!state(&app).is_held(rows[4]));
    finger(&mut app, TouchPhase::Moved, 200.0, 190.0);
    events.extend(finger(&mut app, TouchPhase::Ended, 200.0, 190.0));
    assert_eq!(events, []);
    assert!(place(&app) >= 150.0, "{}", place(&app));
    let there = place(&app);
    wait(&mut app, 100);
    assert!(place(&app) > there, "it goes on for a while");
    let tap = finger(&mut app, TouchPhase::Started, 200.0, 250.0);
    assert_eq!(tap, []);
    let tap = finger(&mut app, TouchPhase::Ended, 200.0, 250.0);
    assert!(matches!(tap[..], [UiEvent::Clicked(_)]));

    // The bar, down to the end.
    let bar = state(&app).scrolled[0].thumb.unwrap().center();
    mouse(&mut app, bar.x, bar.y, true);
    mouse(&mut app, bar.x, 500.0, true);
    assert_eq!(mouse(&mut app, bar.x, 500.0, false), []);
    assert_eq!(place(&app), 800.0);

    // Keys go through all rows, and the list follows.
    app.world.get_mut::<UiScroll>(list).unwrap().position = 0.0;
    app.tick(0.02);
    for row in &rows[..8] {
        press(&mut app, KeyCode::ArrowDown);
        wait(&mut app, 30);
        assert_eq!(state(&app).focused, Some(*row));
        let area = state(&app).area(*row).unwrap();
        assert!(area.min.y >= 100.0 && area.min.y + area.size.y <= 300.0);
    }
    press(&mut app, KeyCode::End);
    wait(&mut app, 60);
    assert_eq!(place(&app), 800.0);
}

#[test]
fn tabs_checkboxes_and_choices_change() {
    let mut app = app();
    let row = app
        .world
        .spawn((UiElement::default(), Name::new("Tabs")))
        .id();
    let tab = |app: &mut App, x: f32, on: bool, page: &str| {
        let toggle = UiToggle {
            on,
            one_of_many: true,
            shows: page.into(),
        };
        let look = UiStyle::new(UiLook::Tab);
        let place = at(x, 0.0, 100.0, 50.0);
        app.world.spawn((toggle, look, place, ChildOf(row))).id()
    };
    let one = tab(&mut app, 0.0, true, "One");
    let two = tab(&mut app, 100.0, false, "Two");
    let page = |app: &mut App, name: &str| {
        let parts = (UiText::new(name, 20.0), Name::new(name.to_string()));
        app.world.spawn(parts).id()
    };
    let (first, second) = (page(&mut app, "One"), page(&mut app, "Two"));
    app.tick(0.02);
    let shown = |app: &App| [first, second].map(|page| state(app).area(page).is_some());
    assert_eq!(shown(&app), [true, false]);
    let middle = state(&app).area(two).unwrap().center();
    let events = click(&mut app, middle.x, middle.y);
    let expected = [
        UiEvent::Clicked(two),
        UiEvent::Toggled(one, false),
        UiEvent::Toggled(two, true),
    ];
    assert_eq!(events, expected);
    assert_eq!(shown(&app), [false, true]);
    // The shoulder buttons of a gamepad go through tabs once it is in use.
    pad(&mut app, GamepadButton::DPadRight);
    pad(&mut app, GamepadButton::RightTrigger);
    assert_eq!(shown(&app), [true, false]);

    let choice = app
        .world
        .spawn((UiChoice::default(), at(0.0, 600.0, 200.0, 60.0)));
    let choice = choice.id();
    app.tick(0.02);
    let chosen = |app: &App| app.world.get::<UiChoice>(choice).unwrap().chosen;
    click(&mut app, 100.0, 630.0);
    let (popup, _) = state(&app).popup.unwrap();
    // It opens where there is room, and is on top.
    let list = state(&app).area(popup).unwrap();
    assert!(list.min.y + list.size.y <= 600.0, "{list:?}");
    let row = app.world.get::<Children>(popup).unwrap()[2];
    let place = state(&app).area(row).unwrap().center();
    let events = click(&mut app, place.x, place.y);
    assert!(events.contains(&UiEvent::Chose(choice, 2)), "{events:?}");
    assert_eq!((chosen(&app), state(&app).popup), (2, None));
    // A click elsewhere only closes it.
    click(&mut app, 100.0, 630.0);
    assert_eq!(click(&mut app, middle.x, middle.y), []);
    assert_eq!(state(&app).popup, None);
    // Without a list, the arrows go through the options.
    app.world.get_mut::<UiChoice>(choice).unwrap().list = false;
    click(&mut app, 190.0, 630.0);
    assert_eq!(chosen(&app), 0);
    click(&mut app, 10.0, 630.0);
    assert_eq!(chosen(&app), 2);
}

#[test]
fn windows_block_what_is_behind_and_give_the_focus_back() {
    let mut app = app();
    let opens = UiOpen {
        opens: "Pause".into(),
        ..Default::default()
    };
    let behind = app.world.spawn((opens, at(0.0, 0.0, 200.0, 60.0))).id();
    let window = app.world.spawn((
        Name::new("Pause"),
        UiWindow::default(),
        UiFade::default(),
        UiStyle::new(UiLook::Window),
        UiElement {
            visible: false,
            ..at(400.0, 200.0, 400.0, 300.0)
        },
    ));
    let window = window.id();
    let closes = UiOpen {
        closes: true,
        ..Default::default()
    };
    let inside = (closes, at(50.0, 50.0, 100.0, 60.0), ChildOf(window));
    let close = app.world.spawn(inside).id();
    app.tick(0.02);
    press(&mut app, KeyCode::ArrowDown);
    assert_eq!(state(&app).focused, Some(behind));
    press(&mut app, KeyCode::Enter);
    app.tick(0.02);
    assert_eq!(state(&app).focused, Some(close));
    assert_eq!(click(&mut app, 100.0, 30.0), [], "it is behind the window");
    assert!(state(&app).over);
    // The key is used up, so that a script does not open a menu with it.
    input(&mut app).set_key(KeyCode::Escape, true);
    app.tick(0.0);
    assert_eq!(state(&app).events, [UiEvent::Closed(window)]);
    input(&mut app).set_key(KeyCode::Escape, false);
    assert!(state(&app).area(window).is_some(), "it is still fading");
    assert_eq!(click(&mut app, 100.0, 30.0), [UiEvent::Clicked(behind)]);
    wait(&mut app, 20);
    let events = click(&mut app, 450.0, 280.0);
    assert_eq!(events, [UiEvent::Clicked(close), UiEvent::Closed(window)]);
    wait(&mut app, 20);
    assert!(state(&app).area(window).is_none());
    // With keys, it goes back to the button that opened it.
    press(&mut app, KeyCode::ArrowDown);
    press(&mut app, KeyCode::Enter);
    wait(&mut app, 20);
    press(&mut app, KeyCode::Enter);
    wait(&mut app, 2);
    assert_eq!(state(&app).focused, Some(behind));
}

#[test]
fn fingers_hit_small_parts_and_hints_explain() {
    let mut app = app();
    app.world.resource_mut::<WindowState>().scale_factor = 2.0;
    let small = |app: &mut App, x: f32| {
        let hint = UiHint {
            text: "Turns the music off".into(),
        };
        let look = UiStyle::new(UiLook::Primary);
        let button = (UiButton::default(), look, hint, at(x, 300.0, 30.0, 30.0));
        app.world.spawn(button).id()
    };
    let (left, right) = (small(&mut app, 300.0), small(&mut app, 350.0));
    app.tick(0.02);
    let tap = |app: &mut App, x: f32| {
        finger(app, TouchPhase::Started, x, 345.0);
        finger(app, TouchPhase::Ended, x, 345.0)
    };
    assert_eq!(tap(&mut app, 335.0), [UiEvent::Clicked(left)]);
    assert_eq!(tap(&mut app, 346.0), [UiEvent::Clicked(right)]);
    assert_eq!(tap(&mut app, 500.0), []);
    let quads = |app: &App| app.world.resource::<Overlay>().0.len();
    mouse(&mut app, 0.0, 0.0, false);
    let before = quads(&app);
    mouse(&mut app, 310.0, 310.0, false);
    assert_eq!(quads(&app), before);
    wait(&mut app, 40);
    assert!(quads(&app) > before + 10, "the letters of the hint");
}

#[test]
fn things_fade_and_bars_follow() {
    let mut app = app();
    let fade = UiFade {
        seconds: 0.2,
        from: Vec2::ZERO,
    };
    let panel = app
        .world
        .spawn((UiPanel::default(), fade, at(0.0, 0.0, 9.0, 9.0)));
    let panel = panel.id();
    let look = UiStyle::new(UiLook::Health);
    let full = UiBar {
        value: 1.0,
        ..Default::default()
    };
    let health = app
        .world
        .spawn((full, look, at(0.0, 50.0, 200.0, 20.0)))
        .id();
    let alpha = |app: &App| app.world.resource::<Overlay>().0[0].color.w;
    app.tick(0.02);
    let start = alpha(&app);
    wait(&mut app, 20);
    let full = alpha(&app);
    assert!(start < full * 0.5, "{start} {full}");
    app.world.get_mut::<UiElement>(panel).unwrap().visible = false;
    app.tick(0.1);
    assert!((0.01..full * 0.95).contains(&alpha(&app)));
    app.tick(0.2);
    assert!(state(&app).area(panel).is_none());

    app.world.get_mut::<UiBar>(health).unwrap().value = 0.5;
    app.tick(0.02);
    let level = state(&app).levels[&health];
    assert!(level.shown > 0.5 && level.lost == 1.0, "{level:?}");
    wait(&mut app, 200);
    let level = state(&app).levels[&health];
    assert_eq!((level.shown, level.lost), (0.5, 0.0));

    app.world.resource_scope(|world, mut state: Mut<UiState>| {
        state.fade(world, health, 0.0, 1.0);
    });
    app.tick(0.25);
    let opacity = |app: &App| app.world.get::<UiElement>(health).unwrap().opacity;
    assert!((opacity(&app) - 0.75).abs() < 1e-4);
    wait(&mut app, 60);
    assert_eq!(opacity(&app), 0.0);
}

#[test]
fn the_theme_changes_all_styled_parts_at_once() {
    let mut app = app();
    let look = UiStyle::new(UiLook::Primary);
    let inner = app
        .world
        .spawn((UiTheme::default(), at(0.0, 0.0, 500.0, 500.0)));
    let inner = inner.id();
    let button = (UiButton::default(), look, at(9.0, 9.0, 90.0, 50.0));
    app.world.spawn(button);
    app.world.spawn((button, ChildOf(inner)));
    app.world
        .spawn((UiPanel::default(), at(0.0, 60.0, 90.0, 50.0)));
    app.tick(0.02);
    let colors = |app: &App| {
        let quads = &app.world.resource::<Overlay>().0;
        quads.iter().map(|quad| quad.color).collect::<Vec<Vec4>>()
    };
    let before = colors(&app);
    let red = Vec4::new(1.0, 0.0, 0.0, 1.0);
    app.world.resource_mut::<GameTheme>().0.accent = red;
    app.tick(0.02);
    let after = colors(&app);
    let changed: Vec<bool> = after.iter().zip(&before).map(|(a, b)| a != b).collect();
    // One button follows the game, the other the object around it, and a panel
    // without a style nothing.
    assert_eq!(changed.iter().filter(|changed| **changed).count(), 1);
    let is_red = |color: &Vec4| (*color - red).length() < 0.01;
    assert!(after.iter().any(is_red), "{after:?}");
}

#[test]
fn a_place_too_far_down_is_the_end_of_the_list() {
    let mut app = app();
    let (list, _) = list(&mut app);
    app.world.get_mut::<UiScroll>(list).unwrap().position = 9999.0;
    wait(&mut app, 2);
    let place = app.world.get::<UiScroll>(list).unwrap().position;
    assert_eq!(place, 800.0);
}

#[test]
fn less_than_a_pixel_is_nothing_to_scroll() {
    let mut app = app();
    let (list, rows) = list(&mut app);
    for row in &rows[4..] {
        app.world.despawn(*row);
    }
    app.world.get_mut::<UiElement>(rows[0]).unwrap().size.y = 50.4;
    app.tick(0.02);
    assert_eq!(state(&app).scrolled(list).unwrap().most, 0.0);
    app.world.get_mut::<UiElement>(rows[0]).unwrap().size.y = 55.0;
    app.tick(0.02);
    assert!(state(&app).scrolled(list).unwrap().most > 1.0);
}

#[test]
fn a_list_starts_a_new_row_where_the_room_ends() {
    let mut app = app();
    let list = UiList {
        direction: Direction::Right,
        gap: 10.0,
        align: Align::Start,
        wrap: true,
    };
    let list = app.world.spawn((list, at(0.0, 0.0, 250.0, 0.0))).id();
    let boxes = [100.0, 100.0, 60.0, 300.0].map(|wide| {
        let row = (at(0.0, 0.0, wide, 40.0), ChildOf(list));
        app.world.spawn(row).id()
    });
    app.tick(0.02);
    let places = boxes.map(|one| state(&app).area(one).unwrap().min);
    let places = places.map(|place| (place.x, place.y));
    let wanted = [(0.0, 0.0), (110.0, 0.0), (0.0, 50.0), (0.0, 100.0)];
    assert_eq!(places, wanted);
    assert_eq!(state(&app).area(list).unwrap().size.y, 140.0);
}
