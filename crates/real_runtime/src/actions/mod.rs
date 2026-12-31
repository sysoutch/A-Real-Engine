//! Joins input actions with projects, scripts, saved games and the interface.

mod script;
#[cfg(test)]
mod tests;
mod touch;

use real_engine::input::Change;
use real_engine::names;
use real_engine::prelude::*;
use real_input::{
    Actions, DeviceKind, Focus, InputConfig, InputEvent, Phase, WorkOutActions, FIRST,
};
use real_scene::{Hint, Registry};
use real_script::{map, Data, RunScripts, Saves, ScriptEvent, ScriptEvents};
use real_ui::{UiControls, UiSet, UiState};
use serde::{Deserialize, Serialize};

pub use touch::TouchControl;

/// Lets the scripts of an object, and its `Events`, hear what players do.
#[derive(Component, Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct HearsActions {
    /// Such as "Jump" or "Player/Jump". Empty for all of them.
    pub actions: Vec<String>,
    /// Only those of this player. 0 for everyone.
    pub player: u32,
}

impl HearsActions {
    fn hears(&self, player: u32, path: &str, action: &str) -> bool {
        let same = |wanted: &String| {
            wanted.eq_ignore_ascii_case(action) || wanted.eq_ignore_ascii_case(path)
        };
        (self.player == 0 || self.player == player)
            && (self.actions.is_empty() || self.actions.iter().any(same))
    }
}

/// Players whose own controls were read already.
#[derive(Resource, Default)]
struct Remembered(Vec<u32>);

/// The actions of the project come from a file of its own, not from the engine.
#[derive(Resource, Default)]
struct OwnActions(bool);

pub(crate) fn plugin(app: &mut App) {
    app.world
        .insert_resource(Actions::new(InputConfig::usual()));
    app.world.init_resource::<Remembered>();
    app.world.init_resource::<OwnActions>();
    app.world.init_resource::<touch::Pressed>();
    app.add_plugin(real_input::plugin);
    script::functions(&mut app.world.resource_mut());
    app.world
        .resource_mut::<Registry>()
        .register::<HearsActions>("HearsActions")
        .register::<TouchControl>("TouchControl")
        .hint("HearsActions.player", Hint::Range(0.0, 8.0));
    app.add_systems(
        Stage::First,
        (remember, look_at_interface, touch::report)
            .chain()
            .before(WorkOutActions),
    )
    .add_systems(Stage::First, lead_interface.after(WorkOutActions))
    .add_systems(Stage::PreUpdate, take_back.after(UiSet::Input))
    .add_systems(Stage::Update, tell.before(RunScripts))
    .add_systems(Stage::PostUpdate, free_mouse.after(UiSet::Layout));
}

/// Lets the game use these actions. `own` ones come from a file of the project, and move
/// through its interface too. Players keep the controls that they chose.
pub fn use_actions(world: &mut World, config: &InputConfig, own: bool) {
    world.resource_mut::<Actions>().set_config(config.clone());
    world.resource_mut::<OwnActions>().0 = own;
}

fn save_name(player: u32) -> String {
    format!("controls-of-player-{player}")
}

/// Players find the controls that they chose the last time.
fn remember(world: &mut World) {
    let players: Vec<u32> = world
        .resource::<Actions>()
        .players()
        .iter()
        .map(|player| player.id)
        .collect();
    if world.resource::<Remembered>().0 == players {
        return;
    }
    for player in &players {
        if world.resource::<Remembered>().0.contains(player) {
            continue;
        }
        load(world, *player);
    }
    world.resource_mut::<Remembered>().0 = players;
}

fn load(world: &mut World, player: u32) {
    let saved = world.resource_mut::<Saves>().read(&save_name(player));
    let done = match saved {
        Ok(Data::Text(text)) => world.resource_mut::<Actions>().load_controls(player, &text),
        Ok(_) => Ok(()),
        Err(error) => Err(error),
    };
    if let Err(error) = done {
        log::warn!("the controls of player {player} could not be read: {error}");
    }
}

fn save(world: &mut World, player: u32) -> Result<(), String> {
    let text = world.resource::<Actions>().save_controls(player)?;
    world
        .resource_mut::<Saves>()
        .write(&save_name(player), &Data::Text(text))
}

/// While a menu is open, the game rests.
fn look_at_interface(state: Res<UiState>, mut actions: ResMut<Actions>) {
    actions.set_focus(Focus {
        interface: state.is_menu_open(),
        choices: state.has_choices(),
        typing: state.writing().is_some(),
        covered: state.over,
    });
}

/// A menu can be clicked, also in games whose camera holds the mouse in every frame. Closing it
/// gives the mouse back.
fn free_mouse(state: Res<UiState>, mut window: ResMut<WindowState>, mut took: Local<bool>) {
    if state.is_menu_open() {
        if window.cursor_locked {
            (window.cursor_locked, *took) = (false, true);
        }
    } else if std::mem::take(&mut *took) {
        window.cursor_locked = true;
    }
}

/// The interface goes where the actions of a map for it say. Without a file, it asks the
/// same keys itself.
fn lead_interface(own: Res<OwnActions>, actions: Res<Actions>, mut controls: ResMut<UiControls>) {
    let mut wanted = UiControls::default();
    if own.0 {
        let state = |name: &str| actions.state(FIRST, name).ok();
        let pressed = |name: &str| state(name).map(|state| state.was_performed(false));
        wanted.direction = state("Navigate").map(|state| {
            let way = state.value().vec2();
            let step = |amount: f32| (amount > 0.4) as i32 - (amount < -0.4) as i32;
            (step(way.x), -step(way.y))
        });
        wanted.submit = pressed("Submit");
        wanted.cancel = pressed("Cancel");
        if let (Some(next), Some(back)) = (pressed("Next tab"), pressed("Previous tab")) {
            wanted.turn = Some(next as i32 - back as i32);
        }
        wanted.scroll = state("Scroll").map(|state| state.value().vec2());
        let last = actions
            .last_device(FIRST)
            .and_then(|id| actions.devices().get(id));
        wanted.by_pad = last.is_some_and(|device| device.kind == DeviceKind::Gamepad);
    }
    controls.set_if_neq(wanted);
}

/// Escape that closed a window does not open the pause menu again.
fn take_back(input: Res<Input>, mut actions: ResMut<Actions>) {
    for used in input.used() {
        let path = match used {
            Change::Key(key, _) => names::key_name(*key).map(|name| format!("keyboard/{name}")),
            Change::Pad(_, button, _) => {
                names::pad_name(*button).map(|name| format!("gamepad/{name}"))
            }
            _ => None,
        };
        if let Some(path) = path {
            actions.use_up(&path);
        }
    }
}

/// Tells the scripts of objects that want to hear it.
fn tell(
    actions: Res<Actions>,
    hearing: Query<(Entity, &HearsActions)>,
    mut events: ResMut<ScriptEvents>,
) {
    if hearing.is_empty() {
        return;
    }
    for event in actions.events() {
        if let InputEvent::Action(event) = event {
            let name = || Data::from(&*event.action);
            let value = script::data(event.value);
            for (target, hears) in &hearing {
                if !hears.hears(event.player, &event.path, &event.action) {
                    continue;
                }
                let player = Data::from(f64::from(event.player));
                if event.phase == Phase::Performed {
                    let arguments = vec![name(), value.clone(), player.clone()];
                    events.0.push(ScriptEvent {
                        target,
                        name: "on_perform",
                        arguments,
                    });
                }
                let arguments = vec![name(), event.phase.name().into(), value.clone(), player];
                events.0.push(ScriptEvent {
                    target,
                    name: "on_action",
                    arguments,
                });
            }
            continue;
        }
        let (player, arguments) = describe(&actions, event);
        for (target, hears) in &hearing {
            if hears.player == 0 || player == 0 || hears.player == player {
                let arguments = arguments.clone();
                events.0.push(ScriptEvent {
                    target,
                    name: "on_input",
                    arguments,
                });
            }
        }
    }
}

/// What happened to devices and players: its name, the player, or 0 for all, and more.
fn describe(actions: &Actions, event: &InputEvent) -> (u32, Vec<Data>) {
    let device = |id| match actions.devices().get(id) {
        Some(device) => map([
            ("id", f64::from(device.id.0).into()),
            ("kind", device.kind.name().into()),
            ("name", (&*device.name).into()),
        ]),
        None => Data::Nil,
    };
    let (name, player, more) = match event {
        InputEvent::Action(_) => ("action", 0, Data::Nil),
        InputEvent::Connected(id) => ("connected", 0, device(*id)),
        InputEvent::Disconnected(id) => ("disconnected", 0, device(*id)),
        InputEvent::PlayerJoined(player) => ("joined", *player, Data::Nil),
        InputEvent::PlayerLeft(player) => ("left", *player, Data::Nil),
        InputEvent::DeviceLost(player, id) => ("lost", *player, device(*id)),
        InputEvent::DeviceFound(player, id) => ("found", *player, device(*id)),
        InputEvent::SchemeChanged(player, scheme) => ("scheme", *player, (&**scheme).into()),
        InputEvent::MapChanged(player, map, on) => {
            let name = if *on { "map on" } else { "map off" };
            (name, *player, (&**map).into())
        }
        InputEvent::Rebound(rebound) => ("rebound", rebound.player, script::rebound(rebound)),
    };
    (player, vec![name.into(), f64::from(player).into(), more])
}
