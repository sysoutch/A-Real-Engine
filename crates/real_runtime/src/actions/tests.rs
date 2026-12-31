//! From a key to a script, as a game has it.

use real_engine::prelude::*;
use real_script::{Script, ScriptFiles, Scripts};
use real_ui::{UiButton, UiElement, UiState, UiWindow};

use super::*;

const SCRIPT: &str = r#"
local Test = {}
function Test:start()
    self.told = ""
    self.jumps, self.steps = 0, 0
    self.entity:hear_action("Jump")
    self.entity:hear_action("Jump")
end
function Test:on_perform(action, value, player) self.told = self.told .. action .. string.format("%d", player) end
function Test:on_action(action, phase) self.told = self.told .. phase:sub(1, 1) end
function Test:on_input(what) if what == "rebound" then self.told = self.told .. what end end
function Test:update()
    if actions.pressed("Jump") then self.jumps = self.jumps + 1 end
    if actions.pressed("Pause") then self.told = self.told .. "P" end
    self.entity.position = actions.vector("Move")
    save.write("told", self.told)
    save.write("jumps", self.jumps)
    save.write("prompt", actions.prompt("Jump"))
end
function Test:fixed_update()
    if actions.pressed("Jump") then self.steps = self.steps + 1 end
    save.write("steps", self.steps)
end
return Test
"#;

fn app() -> (App, Entity) {
    let mut app = App::new();
    app.add_plugin(crate::plugin);
    app.world
        .resource_mut::<ScriptFiles>()
        .set("test.lua", SCRIPT);
    let scripts = Scripts(vec![Script::new("test.lua")]);
    let object = app.world.spawn((Transform::default(), scripts)).id();
    app.tick(0.02);
    (app, object)
}

fn press(app: &mut App, key: KeyCode) {
    for down in [true, false] {
        app.world.resource_mut::<Input>().set_key(key, down);
        app.tick(0.02);
    }
}

fn saved(app: &mut App, name: &str) -> Data {
    app.world.resource_mut::<Saves>().read(name).unwrap()
}

#[test]
fn scripts_ask_for_actions_and_hear_them() {
    let (mut app, object) = app();
    app.world
        .resource_mut::<Input>()
        .set_key(KeyCode::KeyD, true);
    press(&mut app, KeyCode::Space);
    app.tick(0.02);
    assert_eq!(saved(&mut app, "told"), Data::from("sJump1pc"));
    assert_eq!(saved(&mut app, "jumps"), Data::Number(1.0));
    assert_eq!(
        saved(&mut app, "steps"),
        Data::Number(1.0),
        "fixed steps see it once too"
    );
    assert_eq!(
        app.world.get::<Transform>(object).unwrap().translation,
        Vec3::X
    );
}

#[test]
fn a_new_key_is_there_again_the_next_time() {
    let (mut app, _) = app();
    let world = &mut app.world;
    world
        .resource_mut::<Actions>()
        .start_rebinding(real_input::Rebind::new("Jump"))
        .unwrap();
    press(&mut app, KeyCode::KeyJ);
    app.tick(0.02);
    assert_eq!(saved(&mut app, "prompt"), Data::from("J"));
    assert_eq!(saved(&mut app, "told"), Data::from("rebound"));
    save(&mut app.world, FIRST).unwrap();
    // As if the game started again.
    app.world
        .resource_mut::<Actions>()
        .reset_controls(FIRST, None)
        .unwrap();
    app.world.resource_mut::<Remembered>().0.clear();
    app.tick(0.02);
    assert_eq!(saved(&mut app, "prompt"), Data::from("J"));
}

#[test]
fn a_window_keeps_the_game_quiet_and_closes_without_a_pause() {
    let (mut app, _) = app();
    use_actions(&mut app.world, &InputConfig::usual(), true);
    let element = UiElement {
        size: Vec2::splat(200.0),
        ..Default::default()
    };
    let window = UiWindow {
        escape: true,
        shade: Vec4::splat(0.5),
        ..Default::default()
    };
    let window = app.world.spawn((element, window)).id();
    let button = app
        .world
        .spawn((element, UiButton::default(), ChildOf(window)))
        .id();
    app.tick(0.02);
    app.tick(0.02);
    assert!(app.world.resource::<UiState>().is_menu_open());
    press(&mut app, KeyCode::Space);
    assert_eq!(saved(&mut app, "jumps"), Data::Number(0.0));
    press(&mut app, KeyCode::ArrowDown);
    assert_eq!(app.world.resource::<UiState>().focused, Some(button));
    press(&mut app, KeyCode::Escape);
    assert!(!app.world.get::<UiElement>(window).unwrap().visible);
    assert_eq!(
        saved(&mut app, "told"),
        Data::from(""),
        "the pause menu does not open"
    );
    press(&mut app, KeyCode::Escape);
    assert_eq!(saved(&mut app, "told"), Data::from("P"));
}

#[test]
fn the_mouse_is_free_while_a_window_is_open() {
    let (mut app, _) = app();
    let locked = |app: &mut App| app.world.resource::<WindowState>().cursor_locked;
    app.world.resource_mut::<WindowState>().cursor_locked = true;
    app.tick(0.02);
    assert!(locked(&mut app), "nothing is open");
    let window = (UiElement::default(), UiWindow::default());
    let window = app.world.spawn(window).id();
    for _ in 0..3 {
        // As cameras do that turn with the mouse.
        app.world.resource_mut::<WindowState>().cursor_locked = true;
        app.tick(0.02);
    }
    assert!(!locked(&mut app));
    app.world.despawn(window);
    app.tick(0.02);
    app.tick(0.02);
    assert!(locked(&mut app));
}

#[test]
fn buttons_on_the_screen_are_controls() {
    let (mut app, _) = app();
    let element = UiElement {
        size: Vec2::splat(100.0),
        ..Default::default()
    };
    let control = TouchControl {
        control: "Jump".into(),
        ..Default::default()
    };
    let button = app
        .world
        .spawn((element, UiButton::default(), control))
        .id();
    app.tick(0.02);
    let at = app
        .world
        .resource::<UiState>()
        .area(button)
        .unwrap()
        .center();
    let mut input = app.world.resource_mut::<Input>();
    input.cursor = at;
    input.set_mouse(MouseButton::Left, true);
    for _ in 0..3 {
        app.tick(0.02);
    }
    assert!(app
        .world
        .resource::<Actions>()
        .state(FIRST, "Jump")
        .unwrap()
        .is_held());
    app.world.despawn(button);
    app.tick(0.02);
    app.tick(0.02);
    assert!(!app
        .world
        .resource::<Actions>()
        .state(FIRST, "Jump")
        .unwrap()
        .is_held());
}
