//! The manager: it reads devices, works out what each player does, and answers scripts.

use std::collections::VecDeque;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;

use real_engine::prelude::*;

use crate::builtin::Window;
use crate::compile::{ActionId, Compiler, Kinds, Lookup, Map};
use crate::config::{InputConfig, Problem, UpdateMode};
use crate::device::{DeviceId, DeviceKind, Devices, Driver, Reading, Report, Reporter};
use crate::event::InputEvent;
use crate::path::Source;
use crate::player::{scheme_for, ActionState, Around, Focus, Player};
use crate::rebind::Waiting;
use crate::saved::Overrides;
use crate::value::{Value, ValueKind, PRESSED};

/// The first player, who is always there.
pub const FIRST: u32 = 1;
/// When more than this waits for its turn, it is all taken at once.
const MOST_WAITING: usize = 64;
/// How many events are kept for tools.
const KEPT: usize = 300;

/// An event with the second it happened in, for the monitor in the editor.
#[derive(Debug, Clone, PartialEq)]
pub struct Logged {
    pub at: f64,
    pub event: InputEvent,
}

#[derive(Resource)]
pub struct Actions {
    config: InputConfig,
    lookup: Lookup,
    kinds: Kinds,
    problems: Vec<Problem>,
    pub(crate) devices: Devices,
    drivers: Vec<Box<dyn Driver>>,
    pub(crate) players: Vec<Player>,
    focus: Focus,
    enabled: bool,
    pub(crate) events: Vec<InputEvent>,
    /// Reports that were not looked at yet, in order.
    queue: VecDeque<Report>,
    /// Behind a lock only because several systems may look at this at once.
    inbox: Mutex<Receiver<Report>>,
    sender: Sender<Report>,
    pub(crate) waiting: Option<Waiting>,
    /// How many players there may be while others can join.
    joining: Option<usize>,
    log: Option<VecDeque<Logged>>,
    /// Whether the devices were asked before.
    started: bool,
    clock: f64,
}

impl Default for Actions {
    fn default() -> Self {
        Self::new(InputConfig::default())
    }
}

impl Actions {
    pub fn new(config: InputConfig) -> Self {
        let mut devices = Devices::default();
        let window = Window::new(&mut devices);
        let (sender, inbox) = channel();
        let mut actions = Self {
            config: InputConfig::default(),
            lookup: Lookup::default(),
            kinds: Kinds::default(),
            problems: Vec::new(),
            devices,
            drivers: vec![Box::new(window)],
            players: Vec::new(),
            focus: Focus::default(),
            enabled: true,
            events: Vec::new(),
            queue: VecDeque::new(),
            inbox: Mutex::new(inbox),
            sender,
            waiting: None,
            joining: None,
            log: None,
            started: false,
            clock: 0.0,
        };
        actions
            .players
            .push(Player::new(FIRST, Vec::new(), Overrides::default()));
        actions.set_config(config);
        actions
    }

    pub fn config(&self) -> &InputConfig {
        &self.config
    }

    /// What is wrong with the configuration. Everything else in it works.
    pub fn problems(&self) -> &[Problem] {
        &self.problems
    }

    /// Other actions. Players and their own controls stay.
    pub fn set_config(&mut self, mut config: InputConfig) {
        config.fill_ids();
        self.waiting = None;
        self.lookup = Lookup::new(&config);
        self.config = config;
        for player in &mut self.players {
            player.scheme = None;
            player.by_hand = false;
        }
        self.rebuild();
        for problem in &self.problems {
            log::warn!("input: {problem}");
        }
    }

    fn compile(&mut self, overrides: &Overrides, problems: &mut Vec<Problem>) -> Vec<Map> {
        let mut compiler = Compiler {
            kinds: &self.kinds,
            devices: &mut self.devices,
            overrides,
            problems,
        };
        compiler.maps(&self.config)
    }

    /// Works out all bindings anew, after something about them changed.
    pub(crate) fn rebuild(&mut self) {
        let mut problems = self.config.problems();
        let mut players = std::mem::take(&mut self.players);
        for player in &mut players {
            player.cancel_all(&mut self.events);
            // The first one finds all that is wrong. The others have the same.
            let mut again = Vec::new();
            let found = if player.id == FIRST {
                &mut problems
            } else {
                &mut again
            };
            let maps = self.compile(&player.overrides, found);
            player.set_maps(maps);
        }
        self.players = players;
        self.problems = problems;
    }

    /// Processors, interactions and composites. Add your own here, and then set the
    /// configuration that uses them.
    pub fn kinds(&mut self) -> &mut Kinds {
        &mut self.kinds
    }

    pub fn known_kinds(&self) -> &Kinds {
        &self.kinds
    }

    /// Reads devices of a kind that the engine does not know.
    pub fn add_driver(&mut self, driver: impl Driver + 'static) {
        self.drivers.push(Box::new(driver));
    }

    /// For other threads, and for buttons on the screen.
    pub fn reporter(&self) -> Reporter {
        Reporter(self.sender.clone())
    }

    pub fn devices(&self) -> &Devices {
        &self.devices
    }

    /// Off, nothing is told and nothing is held.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_focus(&mut self, focus: Focus) {
        self.focus = focus;
    }

    pub fn focus(&self) -> Focus {
        self.focus
    }

    /// Everything that happened since the last picture, in order.
    pub fn events(&self) -> &[InputEvent] {
        &self.events
    }

    /// Keeps the last events with their time, for tools.
    pub fn set_logging(&mut self, on: bool) {
        match on {
            true => _ = self.log.get_or_insert_default(),
            false => self.log = None,
        }
    }

    pub fn log(&self) -> impl Iterator<Item = &Logged> {
        self.log.iter().flatten()
    }

    // Actions and maps

    pub fn find(&self, action: &str) -> Result<ActionId, String> {
        self.lookup.action(action).ok_or_else(|| {
            let maps = self.config.maps.iter();
            let names = maps.flat_map(|map| map.actions.iter().map(|action| &*action.name));
            let names: Vec<_> = names.collect();
            match names.is_empty() {
                true => format!(
                    "there is no action `{action}`, because the project has no input actions yet"
                ),
                false => format!(
                    "there is no action `{action}`. There are {}",
                    names.join(", ")
                ),
            }
        })
    }

    fn find_map(&self, map: &str) -> Result<usize, String> {
        self.lookup.map(map).ok_or_else(|| {
            let names: Vec<_> = self.config.maps.iter().map(|map| &*map.name).collect();
            format!(
                "there is no map `{map}` of actions. There are {}",
                names.join(", ")
            )
        })
    }

    pub fn state(&self, player: u32, action: &str) -> Result<&ActionState, String> {
        let id = self.find(action)?;
        Ok(self.player(player)?.action(id))
    }

    /// An action that is off tells nothing, and says that nobody uses it.
    pub fn set_action_enabled(
        &mut self,
        player: u32,
        action: &str,
        enabled: bool,
    ) -> Result<(), String> {
        let id = self.find(action)?;
        self.player_mut(player)?.maps[id.0].actions[id.1].enabled = enabled;
        Ok(())
    }

    /// Turns a map on or off, for one player or for all.
    pub fn set_map_enabled(
        &mut self,
        player: Option<u32>,
        map: &str,
        enabled: bool,
    ) -> Result<(), String> {
        let index = self.find_map(map)?;
        if let Some(player) = player {
            self.player(player)?;
        }
        for one in self
            .players
            .iter_mut()
            .filter(|one| player.is_none_or(|id| id == one.id))
        {
            let state = &mut one.maps[index];
            if std::mem::replace(&mut state.enabled, enabled) != enabled {
                let name = std::sync::Arc::clone(&state.map.name);
                self.events
                    .push(InputEvent::MapChanged(one.id, name, enabled));
            }
        }
        Ok(())
    }

    /// Turns this map on, and all others of the same context off: from walking to driving.
    pub fn switch_map(&mut self, player: Option<u32>, map: &str) -> Result<(), String> {
        let index = self.find_map(map)?;
        let context = self.config.maps[index].context;
        let maps = self.config.maps.iter().filter(|map| map.context == context);
        let names: Vec<_> = maps.map(|map| map.name.clone()).collect();
        let on = self.config.maps[index].name.clone();
        for name in names {
            self.set_map_enabled(player, &name, name == on)?;
        }
        Ok(())
    }

    pub fn is_map_enabled(&self, player: u32, map: &str) -> Result<bool, String> {
        let index = self.find_map(map)?;
        Ok(self.player(player)?.maps[index].enabled)
    }

    // Players

    pub fn players(&self) -> &[Player] {
        &self.players
    }

    pub fn player(&self, id: u32) -> Result<&Player, String> {
        let found = self.players.iter().find(|player| player.id == id);
        found.ok_or_else(|| format!("there is no player {id}"))
    }

    pub(crate) fn player_mut(&mut self, id: u32) -> Result<&mut Player, String> {
        let found = self.players.iter_mut().find(|player| player.id == id);
        found.ok_or_else(|| format!("there is no player {id}"))
    }

    /// Another player, without devices yet.
    pub fn add_player(&mut self) -> u32 {
        let id = (FIRST..)
            .find(|id| self.player(*id).is_err())
            .expect("numbers do not end");
        let overrides = Overrides::default();
        let maps = self.compile(&overrides, &mut Vec::new());
        self.players.push(Player::new(id, maps, overrides));
        self.events.push(InputEvent::PlayerJoined(id));
        id
    }

    /// Their devices are free again. The first player stays.
    pub fn remove_player(&mut self, id: u32) -> Result<(), String> {
        if id == FIRST {
            return Err("the first player cannot leave".into());
        }
        let index = self.players.iter().position(|player| player.id == id);
        let index = index.ok_or_else(|| format!("there is no player {id}"))?;
        self.players.remove(index).cancel_all(&mut self.events);
        self.events.push(InputEvent::PlayerLeft(id));
        if self.players.len() == 1 && self.joining.is_none() {
            // Alone again: everything is theirs.
            self.players[0].devices.clear();
        }
        Ok(())
    }

    /// Whether a player hears anything at all.
    pub fn set_player_enabled(&mut self, player: u32, enabled: bool) -> Result<(), String> {
        self.player_mut(player)?.enabled = enabled;
        Ok(())
    }

    /// Gives a device to a player. Another one loses it, unless devices may be shared.
    pub fn pair(&mut self, player: u32, device: DeviceId) -> Result<(), String> {
        self.player(player)?;
        if self.devices.get(device).is_none() {
            return Err(format!("there is no device {}", device.0));
        }
        for one in &mut self.players {
            if one.id == player {
                if !one.devices.contains(&device) {
                    one.devices.push(device);
                }
            } else if !self.config.share_devices {
                one.devices.retain(|known| *known != device);
            }
        }
        Ok(())
    }

    pub fn unpair(&mut self, player: u32, device: DeviceId) -> Result<(), String> {
        self.player_mut(player)?
            .devices
            .retain(|known| *known != device);
        Ok(())
    }

    /// From now on, whoever presses a button on a device that nobody has joins the game
    /// with it. The first one becomes player 1.
    pub fn start_joining(&mut self, most: usize) {
        self.joining = Some(most.max(1));
    }

    pub fn stop_joining(&mut self) {
        self.joining = None;
        if self.players.len() == 1 {
            self.players[0].devices.clear();
        }
    }

    pub fn is_joining(&self) -> bool {
        self.joining.is_some()
    }

    fn is_paired(&self, device: DeviceId) -> bool {
        self.players
            .iter()
            .any(|player| player.devices.contains(&device))
    }

    /// Devices that this player's actions listen to.
    pub(crate) fn usable(&self, player: u32) -> Vec<DeviceId> {
        let Ok(known) = self.player(player) else {
            return Vec::new();
        };
        if !known.devices.is_empty() || player != FIRST {
            return known.devices.clone();
        }
        let free = self
            .devices
            .iter()
            .filter(|device| !self.is_paired(device.id));
        free.map(|device| device.id).collect()
    }

    /// The devices that a player's actions listen to.
    pub fn devices_of(&self, player: u32) -> Result<Vec<DeviceId>, String> {
        self.player(player)?;
        Ok(self.usable(player))
    }

    fn join(&mut self, report: &Report) {
        let (Some(most), Report::Set(device, control, value)) = (self.joining, report) else {
            return;
        };
        let known = self.devices.control(*control);
        let is_button = matches!(known.kind, ValueKind::Bool | ValueKind::Number)
            && !known.place
            && !known.moves;
        if !is_button || value.amount() < PRESSED || self.is_paired(*device) || self.focus.covered {
            return;
        }
        let first_is_free = self.players[0].devices.is_empty();
        if !first_is_free && self.players.len() >= most {
            return;
        }
        let player = match first_is_free {
            true => {
                self.events.push(InputEvent::PlayerJoined(FIRST));
                FIRST
            }
            false => self.add_player(),
        };
        // The mouse comes with the keyboard.
        let kind = self.devices.kind(*control).clone();
        let scheme = scheme_for(&kind, &self.config.schemes, None)
            .map(|index| self.config.schemes[index].clone());
        let mut mates = vec![*device];
        let kinds = scheme
            .iter()
            .flat_map(|scheme| scheme.needs.iter().chain(&scheme.may));
        for other in kinds.filter(|other| **other != kind) {
            let free = self
                .devices
                .iter()
                .find(|device| device.kind == *other && !self.is_paired(device.id));
            mates.extend(free.map(|device| device.id));
        }
        for device in mates {
            let _ = self.pair(player, device);
        }
    }

    // Schemes

    /// The name of the scheme that the player uses.
    pub fn scheme(&self, player: u32) -> Result<Option<&str>, String> {
        let scheme = self.player(player)?.scheme;
        let scheme = scheme.and_then(|index| self.config.schemes.get(index));
        Ok(scheme.map(|scheme| &*scheme.name))
    }

    /// Chooses a scheme by hand, or lets the device used last decide again.
    pub fn set_scheme(&mut self, player: u32, scheme: Option<&str>) -> Result<(), String> {
        let schemes = &self.config.schemes;
        let index = match scheme {
            None => None,
            Some(name) => {
                let found = schemes
                    .iter()
                    .position(|scheme| scheme.name.eq_ignore_ascii_case(name));
                Some(found.ok_or_else(|| {
                    let names: Vec<_> = schemes.iter().map(|scheme| &*scheme.name).collect();
                    format!(
                        "there is no scheme `{name}`. There are {}",
                        names.join(", ")
                    )
                })?)
            }
        };
        self.player_mut(player)?.by_hand = index.is_some();
        let place = self.players.iter().position(|one| one.id == player);
        if let (Some(place), Some(index)) = (place, index) {
            self.use_scheme(place, index);
        }
        Ok(())
    }

    /// Whether every device that the player's scheme needs is connected.
    pub fn is_scheme_ready(&self, player: u32) -> Result<bool, String> {
        let scheme = self
            .player(player)?
            .scheme
            .and_then(|index| self.config.schemes.get(index));
        let usable = self.usable(player);
        let there = |kind: &DeviceKind| {
            let mut devices = usable.iter().filter_map(|id| self.devices.get(*id));
            devices.any(|device| device.connected && device.kind == *kind)
        };
        Ok(scheme.is_none_or(|scheme| scheme.needs.iter().all(there)))
    }

    /// The device that the player used last.
    pub fn last_device(&self, player: u32) -> Option<DeviceId> {
        let usable = self.usable(player);
        let used = usable.iter().filter_map(|id| self.devices.get(*id));
        let used = used.filter(|device| device.connected && device.used > 0);
        used.max_by_key(|device| device.used)
            .map(|device| device.id)
    }

    fn use_scheme(&mut self, player: usize, index: usize) {
        let player = &mut self.players[player];
        if player.scheme.replace(index) != Some(index) {
            let name = self.config.schemes[index].name.clone();
            self.events.push(InputEvent::SchemeChanged(player.id, name));
        }
    }

    fn choose_schemes(&mut self) {
        for index in 0..self.players.len() {
            let player = &self.players[index];
            if player.by_hand {
                continue;
            }
            let (id, now) = (player.id, player.scheme);
            let connected = || {
                let usable = self.usable(id);
                let mut there = usable
                    .iter()
                    .filter_map(|id| self.devices.get(*id))
                    .filter(|device| device.connected);
                there.next().map(|device| device.id)
            };
            // Before anything was used, it is what is there.
            let last = self
                .last_device(id)
                .or_else(|| if now.is_none() { connected() } else { None });
            let kind = last
                .and_then(|id| self.devices.get(id))
                .map(|device| device.kind.clone());
            if let Some(scheme) = kind.and_then(|kind| scheme_for(&kind, &self.config.schemes, now))
            {
                self.use_scheme(index, scheme);
            }
        }
    }

    // What happens each time

    /// Asks all devices. Once for each picture.
    pub fn read(&mut self, input: &mut Input, window: &WindowState) {
        self.events.clear();
        self.players
            .iter_mut()
            .for_each(|player| player.forget_edges(false));
        input.capture(self.waiting.is_some());
        let mut reports = Vec::new();
        let mut drivers = std::mem::take(&mut self.drivers);
        for driver in &mut drivers {
            driver.read(&mut Reading {
                input,
                window,
                devices: &mut self.devices,
                reports: &mut reports,
            });
        }
        self.drivers = drivers;
        // What is held when the game begins moves, but presses nothing.
        if !std::mem::replace(&mut self.started, true) {
            for report in reports.drain(..) {
                if let Some(report) = self.resolve(report) {
                    self.apply(report);
                }
            }
        }
        self.queue.extend(reports);
        let inbox = self
            .inbox
            .get_mut()
            .unwrap_or_else(|broken| broken.into_inner());
        self.queue.extend(inbox.try_iter());
    }

    /// Works out all actions if they are not left to the fixed steps.
    pub fn update(&mut self, delta: f32) {
        self.clock += f64::from(delta);
        match self.config.update {
            UpdateMode::Fixed => {}
            UpdateMode::Frame => self.step(delta),
            UpdateMode::Events => self.follow_events(delta),
        }
        self.keep_log();
    }

    pub fn fixed_update(&mut self, delta: f32) {
        if self.config.update == UpdateMode::Fixed {
            self.step(delta);
            self.keep_log();
        }
    }

    /// After a fixed step, which has seen everything until now.
    pub fn end_fixed_step(&mut self) {
        self.players
            .iter_mut()
            .for_each(|player| player.forget_edges(true));
    }

    fn keep_log(&mut self) {
        let Some(log) = &mut self.log else {
            return;
        };
        // Events of this picture that are in it already stand at its end.
        let known = log
            .iter()
            .rev()
            .take_while(|logged| logged.at == self.clock)
            .count();
        let new = self.events.iter().skip(known).cloned();
        log.extend(new.map(|event| Logged {
            at: self.clock,
            event,
        }));
        log.drain(..log.len().saturating_sub(KEPT));
    }

    /// Takes what waits. A button that was pressed and let go since the last time is
    /// seen as pressed now, and as let go the next time, so that nothing is missed.
    fn step(&mut self, delta: f32) {
        self.wake();
        let all = self.queue.len() > MOST_WAITING;
        let mut turned: Vec<(DeviceId, u16, u16)> = Vec::new();
        let mut waits = VecDeque::new();
        for report in std::mem::take(&mut self.queue) {
            let Some(report) = self.resolve(report) else {
                continue;
            };
            if let Report::Set(device, control, value) = &report {
                let known = self.devices.control(*control);
                let now = self
                    .devices
                    .get(*device)
                    .map_or(0.0, |device| device.value(control.index).amount());
                let turns =
                    !known.moves && !known.place && (now >= PRESSED) != (value.amount() >= PRESSED);
                let place = (*device, control.kind, control.index);
                if turns && turned.contains(&place) && !all {
                    waits.push_back(report);
                    continue;
                }
                // What follows for a control that waits comes after it.
                let behind = |other: &Report| matches!(other, Report::Set(id, one, _) if (*id, one.kind, one.index) == place);
                if waits.iter().any(behind) {
                    waits.push_back(report);
                    continue;
                }
                if turns {
                    turned.push(place);
                }
            }
            self.apply(report);
        }
        self.queue = waits;
        self.evaluate(delta);
    }

    /// One evaluation after each change.
    fn follow_events(&mut self, delta: f32) {
        self.wake();
        let mut left = delta;
        let mut moves = Vec::new();
        for report in std::mem::take(&mut self.queue) {
            let Some(report) = self.resolve(report) else {
                continue;
            };
            if matches!(&report, Report::Set(_, control, _) if self.devices.control(*control).moves)
            {
                moves.push(report);
                continue;
            }
            self.apply(report);
            self.evaluate(std::mem::take(&mut left));
        }
        moves.into_iter().for_each(|report| self.apply(report));
        self.evaluate(left);
    }

    /// Finds the control of a report that only has its path.
    fn resolve(&mut self, report: Report) -> Option<Report> {
        let Report::Named(path, value) = report else {
            return Some(report);
        };
        let source = match Source::parse(&path, &mut self.devices) {
            Ok(source) => source,
            Err(message) => {
                log::warn!("input: {message}");
                return None;
            }
        };
        let kind = self.devices.kind(source.control).clone();
        let device = self.devices.only(&kind);
        if self
            .devices
            .get(device)
            .is_some_and(|device| !device.connected)
        {
            self.apply(Report::Connected(device));
        }
        Some(Report::Set(device, source.control, value))
    }

    fn apply(&mut self, report: Report) {
        match report {
            Report::Set(device, control, value) => {
                self.join(&report);
                self.listen(&report);
                let is_mouse = *self.devices.kind(control) == DeviceKind::Mouse;
                self.devices
                    .set(device, control, value, is_mouse && self.focus.covered);
            }
            Report::Named(..) => {}
            Report::Connected(device) => {
                if self.devices.connect(device, true) {
                    self.events.push(InputEvent::Connected(device));
                    self.give_back(device);
                }
            }
            Report::Disconnected(device) => {
                if self.devices.connect(device, false) {
                    self.events.push(InputEvent::Disconnected(device));
                    let losers = self
                        .players
                        .iter()
                        .filter(|player| player.devices.contains(&device));
                    self.events
                        .extend(losers.map(|player| InputEvent::DeviceLost(player.id, device)));
                }
            }
            Report::Released => self.devices.release(),
        }
    }

    /// A player who lost a device gets it back, or a new one of the same kind.
    fn give_back(&mut self, device: DeviceId) {
        if let Some(owner) = self
            .players
            .iter()
            .find(|player| player.devices.contains(&device))
        {
            self.events.push(InputEvent::DeviceFound(owner.id, device));
            return;
        }
        let devices = &self.devices;
        let Some(kind) = devices.get(device).map(|device| &device.kind) else {
            return;
        };
        let is_lost = |id: &DeviceId| {
            devices
                .get(*id)
                .is_some_and(|known| !known.connected && known.kind == *kind)
        };
        for player in &mut self.players {
            if let Some(lost) = player.devices.iter_mut().find(|id| is_lost(id)) {
                *lost = device;
                self.events.push(InputEvent::DeviceFound(player.id, device));
                return;
            }
        }
    }

    fn evaluate(&mut self, delta: f32) {
        self.choose_schemes();
        self.wait(delta);
        self.evaluate_players(delta, false);
    }

    /// Actions that can be used from now on look at what is held already, before
    /// anything new comes: that did not press them, but the next one does.
    fn wake(&mut self) {
        self.devices.forget_moves();
        self.evaluate_players(0.0, true);
    }

    fn evaluate_players(&mut self, delta: f32, only_waking: bool) {
        let deaf = !self.enabled || self.waiting.is_some();
        for index in 0..self.players.len() {
            let usable = self.usable(self.players[index].id);
            let player = &mut self.players[index];
            let scheme = player.scheme.filter(|_| player.by_hand);
            let scheme = scheme.and_then(|index| self.config.schemes.get(index));
            let scheme = scheme.map(|scheme| scheme.name.to_lowercase());
            let around = Around {
                devices: &self.devices,
                usable: &usable,
                focus: self.focus,
                deaf,
                delta,
                scheme: scheme.as_deref(),
            };
            if !only_waking || player.wakes(&around) {
                player.evaluate(&around, &mut self.events);
            }
        }
    }

    /// Something was done with a control already, such as "keyboard/escape", which closed
    /// a window. What it began in this picture is taken back.
    pub fn use_up(&mut self, path: &str) {
        let Ok(source) = Source::parse(path, &mut self.devices) else {
            return;
        };
        for player in &mut self.players {
            player.take_back(source.control, &mut self.events);
        }
    }

    /// Reports a control as if a device had done it, for tests, tools and touch buttons.
    pub fn report(&mut self, path: &str, value: impl Into<Value>) {
        self.queue
            .push_back(Report::Named(path.into(), value.into()));
    }

    /// The same with a report of a certain device.
    pub fn send(&mut self, report: Report) {
        self.queue.push_back(report);
    }

    /// A device that something else than a driver reports.
    pub fn add_device(&mut self, kind: DeviceKind, name: &str) -> DeviceId {
        let id = self.devices.add(kind, name);
        self.queue.push_back(Report::Connected(id));
        id
    }
}
