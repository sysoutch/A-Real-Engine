//! With devices that only exist here.

use real_engine::prelude::*;

use crate::*;

const DELTA: f32 = 0.1;

const CONFIG: &str = r#"(
    schemes: [
        (name: "Keys", needs: ["keyboard"], may: ["mouse"]),
        (name: "Pad", needs: ["gamepad"]),
    ],
    maps: [
        (name: "Player", actions: [
            (name: "Move", kind: Value, value: Vec2, bindings: [
                (id: "wasd", composite: "directions", parts: {"up": "keyboard/w", "down": "keyboard/s", "left": "keyboard/a", "right": "keyboard/d"}, groups: ["Keys"]),
                (control: "gamepad/left stick", processors: ["dead zone"], groups: ["Pad"]),
            ]),
            (name: "Look", kind: Value, value: Vec2, bindings: [(control: "mouse/moved")]),
            (name: "Jump", bindings: [
                (id: "jump", control: "keyboard/space", groups: ["Keys"]),
                (control: "gamepad/a", groups: ["Pad"]),
            ]),
            (name: "Fire", bindings: [(control: "mouse/left"), (control: "gamepad/right trigger")]),
            (name: "Roll", interactions: ["tap"], bindings: [(control: "keyboard/r")]),
            (name: "Charge", interactions: ["hold(time=0.35)"], bindings: [(control: "keyboard/r")]),
            (name: "Dash", interactions: ["multi tap"], bindings: [(control: "keyboard/f")]),
            (name: "Drop", interactions: ["release"], bindings: [(control: "keyboard/g")]),
            (name: "Save", bindings: [(composite: "together", parts: {"modifier": "keyboard/ctrl", "control": "keyboard/s"})]),
            (name: "Lean", kind: Value, value: Number, bindings: [(composite: "axis(opposite=positive)", parts: {"negative": "keyboard/q", "positive": "keyboard/e"})]),
            (name: "Any", kind: PassThrough, value: Number, bindings: [(control: "keyboard/1"), (control: "keyboard/2")]),
        ]),
        (name: "Car", enabled: false, priority: 1, takes: true, actions: [
            (name: "Brake", bindings: [(control: "keyboard/space")]),
        ]),
        (name: "Menu", context: Interface, actions: [
            (name: "Submit", bindings: [(control: "keyboard/space"), (control: "keyboard/enter")]),
        ]),
    ],
)"#;

fn actions() -> Actions {
    let config = InputConfig::read(CONFIG).unwrap();
    let actions = Actions::new(config);
    assert_eq!(actions.problems(), []);
    actions
}

/// One picture. Gives what was told about actions, such as "Jump started".
fn frame(actions: &mut Actions, input: &mut Input) -> Vec<String> {
    actions.read(input, &WindowState::default());
    actions.update(DELTA);
    let told = actions.events().iter().filter_map(|event| match event {
        InputEvent::Action(event) => Some(format!("{} {}", event.action, event.phase.name())),
        _ => None,
    });
    told.collect()
}

fn started() -> (Actions, Input) {
    let (mut actions, mut input) = (actions(), Input::default());
    frame(&mut actions, &mut input);
    (actions, input)
}

fn state<'a>(actions: &'a Actions, action: &str) -> &'a ActionState {
    actions.state(FIRST, action).unwrap()
}

#[test]
fn a_button_lives_from_started_to_canceled() {
    let (mut actions, mut input) = started();
    input.set_key(KeyCode::Space, true);
    assert_eq!(
        frame(&mut actions, &mut input),
        ["Jump started", "Jump performed"]
    );
    assert!(state(&actions, "jump").was_pressed(false) && state(&actions, "Player/Jump").is_held());
    assert!(frame(&mut actions, &mut input).is_empty(), "never twice");
    assert!(!state(&actions, "Jump").was_pressed(false));
    assert!(
        state(&actions, "Jump").was_pressed(true),
        "no fixed step saw it yet"
    );
    actions.end_fixed_step();
    assert!(!state(&actions, "Jump").was_pressed(true));
    input.set_key(KeyCode::Space, false);
    assert_eq!(frame(&mut actions, &mut input), ["Jump canceled"]);
    assert!(state(&actions, "Jump").was_released(false) && !state(&actions, "Jump").is_held());
}

#[test]
fn a_press_between_two_pictures_is_not_lost() {
    let (mut actions, mut input) = started();
    for down in [true, false, true, false] {
        input.set_key(KeyCode::Space, down);
    }
    let told: Vec<_> = (0..5)
        .map(|_| frame(&mut actions, &mut input).len())
        .collect();
    assert_eq!(told, [2, 1, 2, 1, 0]);

    let mut config = actions.config().clone();
    config.update = UpdateMode::Events;
    actions.set_config(config);
    for down in [true, false, true, false] {
        input.set_key(KeyCode::Space, down);
    }
    assert_eq!(
        frame(&mut actions, &mut input).len(),
        6,
        "all at once, in order"
    );
}

#[test]
fn fixed_steps_can_work_out_actions() {
    let (mut actions, mut input) = started();
    let mut config = actions.config().clone();
    config.update = UpdateMode::Fixed;
    actions.set_config(config);
    input.set_key(KeyCode::Space, true);
    assert!(frame(&mut actions, &mut input).is_empty());
    frame(&mut actions, &mut input);
    actions.fixed_update(DELTA);
    assert!(state(&actions, "Jump").was_pressed(true));
}

#[test]
fn keys_and_sticks_make_the_same_direction() {
    let (mut actions, mut input) = started();
    input.set_key(KeyCode::KeyW, true);
    input.set_key(KeyCode::KeyD, true);
    frame(&mut actions, &mut input);
    let way = state(&actions, "Move").value().vec2();
    assert!((way.length() - 1.0).abs() < 1e-4 && way.x > 0.7 && way.y > 0.7);
    input.set_key(KeyCode::KeyA, true);
    assert_eq!(frame(&mut actions, &mut input), ["Move performed"]);
    assert_eq!(
        state(&actions, "Move").value().vec2(),
        Vec2::Y,
        "opposite keys cancel out"
    );
    assert_eq!(state(&actions, "Move").previous().vec2(), way);
    for key in [KeyCode::KeyA, KeyCode::KeyW, KeyCode::KeyD] {
        input.set_key(key, false);
    }
    assert_eq!(frame(&mut actions, &mut input), ["Move canceled"]);
    input.set_pad_axis(GamepadAxis::LeftStickY, 0.1);
    assert!(frame(&mut actions, &mut input).is_empty(), "the dead zone");
    input.set_pad_axis(GamepadAxis::LeftStickY, 1.0);
    frame(&mut actions, &mut input);
    assert_eq!(state(&actions, "Move").value().vec2(), Vec2::Y);
    input.set_key(KeyCode::KeyQ, true);
    input.set_key(KeyCode::KeyE, true);
    frame(&mut actions, &mut input);
    assert_eq!(state(&actions, "Lean").value().number(), 1.0);
}

#[test]
fn movements_count_once() {
    let (mut actions, mut input) = started();
    input.mouse_delta = Vec2::new(4.0, -2.0);
    frame(&mut actions, &mut input);
    assert_eq!(state(&actions, "Look").value().vec2(), Vec2::new(4.0, 2.0));
    assert_eq!(
        frame(&mut actions, &mut input),
        ["Look performed"],
        "the same again is a new one"
    );
    input.mouse_delta = Vec2::ZERO;
    assert_eq!(frame(&mut actions, &mut input), ["Look canceled"]);
}

#[test]
fn tap_hold_multi_tap_and_release() {
    let (mut actions, mut input) = started();
    let mut press = |key, down| {
        input.set_key(key, down);
        frame(&mut actions, &mut input)
    };
    assert_eq!(
        press(KeyCode::KeyR, true),
        ["Roll started", "Charge started"]
    );
    assert_eq!(
        press(KeyCode::KeyR, false),
        ["Roll performed", "Roll canceled", "Charge canceled"]
    );
    press(KeyCode::KeyR, true);
    let told: Vec<_> = (0..6).flat_map(|_| press(KeyCode::KeyR, true)).collect();
    assert_eq!(
        told,
        ["Roll canceled", "Charge performed"],
        "too long for a tap, and one hold"
    );
    assert_eq!(press(KeyCode::KeyR, false), ["Charge canceled"]);
    assert_eq!(press(KeyCode::KeyF, true), ["Dash started"]);
    assert!(press(KeyCode::KeyF, false).is_empty());
    press(KeyCode::KeyF, true);
    assert_eq!(
        press(KeyCode::KeyF, false),
        ["Dash performed", "Dash canceled"]
    );
    assert_eq!(press(KeyCode::KeyG, true), ["Drop started"]);
    assert_eq!(
        press(KeyCode::KeyG, false),
        ["Drop performed", "Drop canceled"]
    );
}

#[test]
fn pass_through_tells_every_change() {
    let (mut actions, mut input) = started();
    input.set_key(KeyCode::Digit1, true);
    frame(&mut actions, &mut input);
    input.set_key(KeyCode::Digit2, true);
    assert_eq!(frame(&mut actions, &mut input), ["Any performed"]);
}

#[test]
fn a_key_with_ctrl_is_not_the_key_alone() {
    let (mut actions, mut input) = started();
    input.set_key(KeyCode::ControlLeft, true);
    input.set_key(KeyCode::KeyW, true);
    frame(&mut actions, &mut input);
    input.set_key(KeyCode::KeyS, true);
    assert_eq!(
        frame(&mut actions, &mut input),
        ["Save started", "Save performed"]
    );
    assert_eq!(
        state(&actions, "Move").value().vec2(),
        Vec2::Y,
        "W still walks, and S does not"
    );
}

#[test]
fn maps_take_controls_and_cancel_when_they_go_off() {
    let (mut actions, mut input) = started();
    input.set_key(KeyCode::Space, true);
    frame(&mut actions, &mut input);
    actions.switch_map(None, "Car").unwrap();
    assert_eq!(
        frame(&mut actions, &mut input),
        ["Jump canceled"],
        "and what is held brakes only when pressed anew"
    );
    input.set_key(KeyCode::Space, false);
    frame(&mut actions, &mut input);
    actions
        .set_map_enabled(Some(FIRST), "Player", true)
        .unwrap();
    input.set_key(KeyCode::Space, true);
    assert_eq!(
        frame(&mut actions, &mut input),
        ["Brake started", "Brake performed"],
        "the higher map takes it"
    );
    actions.set_action_enabled(FIRST, "Brake", false).unwrap();
    assert_eq!(frame(&mut actions, &mut input), ["Brake canceled"]);
    assert!(actions
        .set_map_enabled(None, "Boat", true)
        .unwrap_err()
        .contains("Player, Car"));
}

#[test]
fn what_is_held_when_the_game_begins_moves_but_presses_nothing() {
    let (mut actions, mut input) = (actions(), Input::default());
    input.set_key(KeyCode::KeyW, true);
    input.set_key(KeyCode::Space, true);
    assert_eq!(
        frame(&mut actions, &mut input),
        ["Move started", "Move performed"]
    );
    input.set_key(KeyCode::Space, false);
    frame(&mut actions, &mut input);
    input.set_key(KeyCode::Space, true);
    assert_eq!(
        frame(&mut actions, &mut input),
        ["Jump started", "Jump performed"]
    );
}

#[test]
fn a_menu_keeps_the_game_quiet() {
    let (mut actions, mut input) = started();
    input.set_key(KeyCode::KeyW, true);
    frame(&mut actions, &mut input);
    let interface = true;
    actions.set_focus(Focus {
        interface,
        ..Default::default()
    });
    assert_eq!(frame(&mut actions, &mut input), ["Move canceled"]);
    input.set_key(KeyCode::Space, true);
    assert_eq!(
        frame(&mut actions, &mut input),
        ["Submit started", "Submit performed"]
    );
    actions.set_focus(Focus::default());
    let told = frame(&mut actions, &mut input);
    assert_eq!(
        told,
        ["Move started", "Move performed", "Submit canceled"],
        "the press that closed it does not jump"
    );
    let covered = true;
    actions.set_focus(Focus {
        covered,
        ..Default::default()
    });
    input.set_mouse(MouseButton::Left, true);
    assert!(
        frame(&mut actions, &mut input).is_empty(),
        "a click on a button does not shoot"
    );
}

#[test]
fn losing_the_window_or_a_gamepad_lets_go() {
    let (mut actions, mut input) = started();
    input.set_key(KeyCode::KeyW, true);
    frame(&mut actions, &mut input);
    input.release_all();
    assert_eq!(frame(&mut actions, &mut input), ["Move canceled"]);
    input.add_pad(1, "Pad");
    input.set_pad_of(1, GamepadButton::South, true);
    assert_eq!(
        frame(&mut actions, &mut input),
        ["Jump started", "Jump performed"]
    );
    assert_eq!(actions.scheme(FIRST), Ok(Some("Pad")));
    assert_eq!(actions.prompt(FIRST, "Jump").unwrap(), "A");
    input.remove_pad(1);
    assert_eq!(frame(&mut actions, &mut input), ["Jump canceled"]);
    assert!(actions
        .events()
        .iter()
        .any(|event| matches!(event, InputEvent::Disconnected(_))));
    input.set_key(KeyCode::KeyA, true);
    frame(&mut actions, &mut input);
    assert_eq!(actions.scheme(FIRST), Ok(Some("Keys")));
    assert_eq!(actions.prompt(FIRST, "Move").unwrap(), "W A S D");
}

#[test]
fn a_scheme_chosen_by_hand_leaves_out_the_others() {
    let (mut actions, mut input) = started();
    actions.set_scheme(FIRST, Some("pad")).unwrap();
    assert!(!actions.is_scheme_ready(FIRST).unwrap());
    input.set_key(KeyCode::Space, true);
    assert!(frame(&mut actions, &mut input).is_empty());
    actions.set_scheme(FIRST, None).unwrap();
    input.set_key(KeyCode::Space, false);
    frame(&mut actions, &mut input);
    input.set_key(KeyCode::Space, true);
    assert_eq!(frame(&mut actions, &mut input).len(), 2);
}

#[test]
fn two_players_do_not_hear_each_other() {
    let (mut actions, mut input) = started();
    actions.start_joining(2);
    input.set_pad_of(1, GamepadButton::South, true);
    input.set_pad_of(2, GamepadButton::East, true);
    frame(&mut actions, &mut input);
    assert_eq!(actions.players().len(), 2);
    input.set_pad_of(3, GamepadButton::South, true);
    frame(&mut actions, &mut input);
    assert_eq!(actions.players().len(), 2, "it is full");
    let held = |actions: &Actions, player| actions.state(player, "Jump").unwrap().is_held();
    input.set_pad_of(2, GamepadButton::South, true);
    input.set_pad_of(1, GamepadButton::South, false);
    frame(&mut actions, &mut input);
    assert!(!held(&actions, 1) && held(&actions, 2));

    // Player 2 loses the gamepad and takes another one.
    input.remove_pad(2);
    frame(&mut actions, &mut input);
    assert!(!held(&actions, 2));
    assert!(actions
        .events()
        .iter()
        .any(|event| matches!(event, InputEvent::DeviceLost(2, _))));
    input.set_pad_of(9, GamepadButton::South, true);
    frame(&mut actions, &mut input);
    assert!(held(&actions, 2) && !held(&actions, 1));
    actions.remove_player(2).unwrap();
    assert!(actions.state(2, "Jump").is_err());
}

fn rebound(actions: &Actions) -> Option<&Rebound> {
    actions.events().iter().find_map(|event| match event {
        InputEvent::Rebound(rebound) => Some(rebound),
        _ => None,
    })
}

#[test]
fn a_player_chooses_another_key() {
    let (mut actions, mut input) = started();
    actions.start_rebinding(Rebind::new("Jump")).unwrap();
    input.set_mouse(MouseButton::Right, true);
    input.set_mouse(MouseButton::Right, false);
    frame(&mut actions, &mut input);
    let bound = rebound(&actions).unwrap();
    assert_eq!(
        (bound.outcome, &*bound.control),
        (Outcome::Bound, "mouse/right")
    );

    let part = Some("up".to_string());
    let on_conflict = OnConflict::Swap;
    actions
        .start_rebinding(Rebind {
            part,
            on_conflict,
            ..Rebind::new("Move")
        })
        .unwrap();
    input.set_key(KeyCode::KeyS, true);
    assert!(
        frame(&mut actions, &mut input).is_empty(),
        "choosing a key does nothing else"
    );
    assert!(
        !input.key(KeyCode::KeyS),
        "also not for scripts that ask for keys"
    );
    assert_eq!(rebound(&actions).unwrap().conflicts, ["Player/Move"]);
    input.set_key(KeyCode::KeyS, false);
    frame(&mut actions, &mut input);
    frame(&mut actions, &mut input);
    assert!(!actions.is_rebinding());
    input.set_key(KeyCode::KeyS, true);
    frame(&mut actions, &mut input);
    assert_eq!(state(&actions, "Move").value().vec2(), Vec2::Y);
    assert_eq!(actions.prompt(FIRST, "Move").unwrap(), "S A W D");

    // It is there again in the next game, and can be forgotten.
    let saved = actions.save_controls(FIRST).unwrap();
    let (mut later, _) = started();
    later.load_controls(FIRST, &saved).unwrap();
    assert_eq!(later.prompt(FIRST, "Move").unwrap(), "S A W D");
    later.reset_controls(FIRST, Some("Move")).unwrap();
    assert_eq!(later.prompt(FIRST, "Move").unwrap(), "W A S D");
    assert_eq!(later.prompt(FIRST, "Jump").unwrap(), "Right mouse button");
    later.reset_controls(FIRST, None).unwrap();
    assert!(Overrides::read(&later.save_controls(FIRST).unwrap())
        .unwrap()
        .is_empty());
    assert!(later.load_controls(FIRST, "nonsense").is_err());
}

#[test]
fn choosing_can_be_refused_canceled_or_take_too_long() {
    let (mut actions, mut input) = started();
    let on_conflict = OnConflict::Refuse;
    actions
        .start_rebinding(Rebind {
            on_conflict,
            ..Rebind::new("Jump")
        })
        .unwrap();
    input.set_key(KeyCode::KeyR, true);
    frame(&mut actions, &mut input);
    assert_eq!(rebound(&actions).unwrap().outcome, Outcome::Refused);
    assert_eq!(actions.prompt(FIRST, "Jump").unwrap(), "Space");
    input.set_key(KeyCode::KeyR, false);
    actions.start_rebinding(Rebind::new("Jump")).unwrap();
    input.set_key(KeyCode::Escape, true);
    frame(&mut actions, &mut input);
    assert_eq!(rebound(&actions).unwrap().outcome, Outcome::Canceled);
    actions
        .start_rebinding(Rebind {
            patience: 0.05,
            ..Rebind::new("Jump")
        })
        .unwrap();
    frame(&mut actions, &mut input);
    assert_eq!(rebound(&actions).unwrap().outcome, Outcome::TimedOut);
}

#[test]
fn sensitivity_and_turning_around() {
    let (mut actions, mut input) = started();
    let tuning = Tuning {
        sensitivity: 2.0,
        invert_y: true,
        ..Default::default()
    };
    actions.set_tuning(FIRST, "Look", tuning.clone()).unwrap();
    input.mouse_delta = Vec2::new(1.0, -3.0);
    frame(&mut actions, &mut input);
    assert_eq!(state(&actions, "Look").value().vec2(), Vec2::new(2.0, -6.0));
    let saved = actions.save_controls(FIRST).unwrap();
    actions.reset_controls(FIRST, None).unwrap();
    actions.load_controls(FIRST, &saved).unwrap();
    assert_eq!(actions.tuning(FIRST, "Look").unwrap(), tuning);
}

#[test]
fn other_threads_and_own_devices_report_too() {
    let mut config = InputConfig::read(CONFIG).unwrap();
    let binding = BindingConfig {
        control: "wheel/angle".into(),
        ..Default::default()
    };
    config.maps[0].actions[9].bindings.push(binding);
    let (mut actions, mut input) = (Actions::new(config), Input::default());
    let reporter = actions.reporter();
    std::thread::spawn(move || reporter.set("wheel/angle", -0.75))
        .join()
        .unwrap();
    frame(&mut actions, &mut input);
    assert_eq!(state(&actions, "Lean").value().number(), -0.75);
    let kind = DeviceKind::named("wheel");
    assert!(actions
        .devices()
        .iter()
        .any(|device| device.kind == kind && device.connected));
}

#[test]
fn what_is_wrong_is_said_and_the_rest_works() {
    let wrong = r#"(maps: [(name: "Player", actions: [
        (name: "Jump", interactions: ["wait"], bindings: [
            (control: "keyboard/spacebar"), (control: "keyboard/j", groups: ["Pad"]),
            (control: "keyboard/k/up"), (composite: "axis", parts: {"positive": "keyboard/p"}),
            (control: "gamepad/left stick", processors: ["dead zone(min=2)"]),
        ]),
        (name: "Jump"),
    ])])"#;
    let mut actions = Actions::new(InputConfig::read(wrong).unwrap());
    let said: Vec<_> = actions.problems().iter().map(ToString::to_string).collect();
    for part in [
        "wait",
        "spacebar",
        "no scheme `Pad`",
        "no directions",
        "`negative`",
        "dead zone",
        "two actions",
    ] {
        assert!(
            said.iter().any(|said| said.contains(part)),
            "{part} in {said:?}"
        );
    }
    let mut input = Input::default();
    frame(&mut actions, &mut input);
    input.set_key(KeyCode::KeyJ, true);
    assert_eq!(frame(&mut actions, &mut input).len(), 2);
    assert!(InputConfig::read("(version: 99)").is_err());
    assert!(InputConfig::read("(maps: 3)").is_err());
    assert!(actions.state(FIRST, "Fly").unwrap_err().contains("Jump"));
}

#[test]
fn a_file_stays_the_same_when_written() {
    let config = InputConfig::usual();
    let again = InputConfig::read(&config.write().unwrap()).unwrap();
    assert_eq!(config, again);
    assert_eq!(Actions::new(again).problems(), []);
    assert_eq!(config.conflicts(), []);
}

#[test]
fn switched_off_nothing_is_held() {
    let (mut actions, mut input) = started();
    input.set_key(KeyCode::Space, true);
    frame(&mut actions, &mut input);
    actions.set_enabled(false);
    assert_eq!(frame(&mut actions, &mut input), ["Jump canceled"]);
    assert!(frame(&mut actions, &mut input).is_empty());
}
