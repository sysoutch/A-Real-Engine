//! Lets the objects of a game be the same on the computers of several players.
//!
//! The host decides what is there. Its objects with [`Networked`] appear, move
//! and vanish at the others too. An object can belong to a player, whose
//! computer then moves it without waiting for the host.

mod motion;
mod script;
#[cfg(test)]
mod tests;
mod wire;

pub use script::{NetTrouble, TROUBLE};

use std::collections::{BTreeMap, HashMap, HashSet};

use real_animation::{AnimationPlayer, SpriteAnimation};
#[cfg(not(target_arch = "wasm32"))]
use real_net::lobby::{Lobby, LobbySettings};
use real_net::session::HOST;
use real_net::{Joining, PlayerId, Session, SessionEvent, State};
use real_physics::{BodyKind, PhysicsSet, RigidBody, Teleport, Velocity};
use real_scene::{place_in_file, FromPrefab, Hint, Prefab, Prefabs, Registry, SceneEntity, Scenes};
use real_script::{Data, Events, RunScripts, ScriptEvent, ScriptEvents, Scripts};
use serde::{Deserialize, Serialize};
use web_time::Instant;

use self::motion::{Clock, Motion, STEP};
use self::wire::{quick_word, to_data, to_value, Id, Place, Places, Quick, Word};
use real_engine::prelude::*;

/// Things that rest are sent for this long, since messages get lost.
const REPEAT: f64 = 0.5;
/// And again after this long, whatever happens.
const REFRESH: f64 = 2.0;
/// If this many bytes wait, the connection is slow: only new things go first.
const CROWDED: usize = 64 << 10;
/// Objects inside of a prefab get the numbers after its own.
const INSIDE: u32 = 8;
/// From here on are objects that came after the scene began.
const LATER: Id = 1 << 31;
/// Values that one object can share.
const MOST_SHARED: usize = 64;

/// Who moves an object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MovedBy {
    /// The computer of the player it belongs to. Quick, and enough among friends.
    #[default]
    Player,
    /// Always the host, who can check what players want.
    Host,
    /// Every computer by itself. Only messages and shared values are sent.
    Nobody,
}

/// Makes an object the same for all players of a game over the network. Its
/// scripts hear who comes and goes.
#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Networked {
    pub moved_by: MovedBy,
    /// Send which animation is playing too.
    pub animation: bool,
    /// How many seconds behind it is shown at the others. More hides a worse
    /// network, less is quicker.
    pub smooth: f32,
    /// Vanishes when the player it belongs to leaves.
    pub leaves_with_player: bool,
}

impl Default for Networked {
    fn default() -> Self {
        Self {
            moved_by: MovedBy::Player,
            animation: true,
            smooth: 0.1,
            leaves_with_player: true,
        }
    }
}

/// What the project says about playing together.
#[derive(Resource, Debug, Clone, Default)]
pub struct NetSettings {
    /// Only players of the same game find each other.
    pub game: String,
    /// Empty for one on the computer of the host.
    pub lobby: String,
    /// Everything goes over a relay, so that no player learns the address of another one.
    pub relay_only: bool,
    /// A bad network to try.
    pub trouble: Option<NetTrouble>,
}

/// The number that an object has on all computers.
#[derive(Component, Clone, Copy)]
struct NetId(Id);

/// The player it belongs to, if that is not the host.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
struct Owner(PlayerId);

/// What kind of body it is where it is moved by physics. Here somebody else moves it.
#[derive(Component, Clone, Copy)]
struct Held(BodyKind);

/// What everybody knows about an object, for those who join later.
#[derive(Component, Default)]
struct Shared {
    values: BTreeMap<String, Data>,
    /// Those that have to be sent.
    news: HashSet<String>,
}

/// What the others know about an object of this side.
#[derive(Default)]
struct Known {
    entity: Option<Entity>,
    owner: PlayerId,
    active: bool,
    clip: Option<(String, bool, f32)>,
    place: Option<Place>,
    /// When it moved, and when that was sent the last time.
    moved: f64,
    sent: f64,
}

/// A game over the network. It is there all the time, also while nobody plays
/// together.
struct Net {
    session: Option<Session>,
    #[cfg(not(target_arch = "wasm32"))]
    lobby: Option<Lobby>,
    began: Instant,
    last_sent: f64,
    /// Which scene of the game it is, counted by the host.
    scene: u8,
    shown: Option<real_scene::SceneId>,
    /// What a guest has to show, and what it showed before.
    wanted: Option<(String, u8, Option<real_scene::SceneId>)>,
    /// The guests who show the scene too.
    ready: HashSet<PlayerId>,
    objects: BTreeMap<Id, Known>,
    next: u32,
    clocks: HashMap<PlayerId, Clock>,
    /// What scripts sent in this frame.
    letters: Vec<Letter>,
    /// Told to scripts once the scene is there.
    joined: bool,
    problem: String,
}

struct Letter {
    entity: Entity,
    to: Option<PlayerId>,
    sure: bool,
    name: String,
    value: Data,
}

impl Default for Net {
    fn default() -> Self {
        Self {
            session: None,
            #[cfg(not(target_arch = "wasm32"))]
            lobby: None,
            began: Instant::now(),
            last_sent: 0.0,
            scene: 0,
            shown: None,
            wanted: None,
            ready: HashSet::new(),
            objects: BTreeMap::new(),
            next: 0,
            clocks: HashMap::new(),
            letters: Vec::new(),
            joined: false,
            problem: String::new(),
        }
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.world.init_resource::<NetSettings>();
    app.world.insert_non_send(Net::default());
    app.world
        .resource_mut::<Registry>()
        .register::<Networked>("Networked")
        .hint("Networked.smooth", Hint::Range(0.0, 0.5));
    script::functions(&mut app.world.resource_mut());
    app.add_systems(Stage::PreUpdate, hear.after(PhysicsSet::Interpolate))
        .add_systems(Stage::Update, tell.after(RunScripts));
}

/// The address of a lobby, however short somebody wrote it.
fn whole_address(text: &str) -> String {
    let text = text.trim().trim_end_matches('/');
    if text.contains("://") {
        return text.into();
    }
    let host = if text.is_empty() { "127.0.0.1" } else { text };
    match host.contains(':') {
        true => format!("ws://{host}"),
        false => format!("ws://{host}:{}", real_net::lobby::USUAL_PORT),
    }
}

impl Net {
    fn now(&self) -> f64 {
        self.began.elapsed().as_secs_f64()
    }

    fn is_host(&self) -> bool {
        self.session.as_ref().is_none_or(Session::is_host)
    }

    fn me(&self) -> PlayerId {
        self.session.as_ref().map_or(HOST, Session::me)
    }

    /// Whether others are told what happens here.
    fn is_together(&self) -> bool {
        let state = self.session.as_ref().map(Session::state);
        matches!(state, Some(State::Hosting | State::Joined))
    }

    fn joining(
        settings: &NetSettings,
        lobby: Option<&str>,
        name: Option<&str>,
        relay_only: bool,
    ) -> Joining {
        Joining {
            relay_only,
            lobby: whole_address(lobby.unwrap_or(&settings.lobby)),
            game: settings.game.clone(),
            name: name.unwrap_or_default().into(),
        }
    }

    fn begin(&mut self, session: Session) {
        #[cfg(not(target_arch = "wasm32"))]
        let lobby = self.lobby.take();
        *self = Self::default();
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.lobby = lobby;
        }
        self.session = Some(session);
    }

    /// A lobby on this computer, for a game without another one. If another
    /// game here has one already, that one is used.
    #[cfg(not(target_arch = "wasm32"))]
    fn open_lobby(&mut self) {
        if self.lobby.is_none() {
            let everywhere = ([0, 0, 0, 0], real_net::lobby::USUAL_PORT);
            self.lobby = Lobby::start(LobbySettings::new(everywhere.into())).ok();
        }
    }

    fn say(&self, to: Option<PlayerId>, word: &Word) {
        let Some(session) = &self.session else { return };
        if let Err(problem) = session.send(to, true, &word.to_bytes()) {
            log::warn!("{problem}");
        }
    }

    /// To all guests who show the scene, or to the host.
    fn say_ready(&self, word: &Word) {
        match self.is_host() {
            true => self
                .ready
                .iter()
                .for_each(|guest| self.say(Some(*guest), word)),
            false => self.say(None, word),
        }
    }

    fn entity(&self, id: Id) -> Option<Entity> {
        self.objects.get(&id).and_then(|known| known.entity)
    }

    /// Who may change an object: the host always, and its player.
    fn is_from_owner(&self, id: Id, from: PlayerId) -> bool {
        match self.is_host() {
            true => self
                .objects
                .get(&id)
                .is_some_and(|known| known.owner == from),
            false => true,
        }
    }
}

/// Whether this computer moves an object and decides about it.
fn is_mine(world: &World, net: &Net, entity: Entity) -> bool {
    if !net.is_together() {
        return true;
    }
    let by = world
        .get::<Networked>(entity)
        .map(|networked| networked.moved_by);
    match by {
        None | Some(MovedBy::Nobody) => true,
        Some(MovedBy::Host) => net.is_host(),
        Some(MovedBy::Player) => owner(world, entity) == net.me(),
    }
}

fn owner(world: &World, entity: Entity) -> PlayerId {
    world.get::<Owner>(entity).map_or(HOST, |owner| owner.0)
}

/// Does something with the network, which cannot be a usual resource: browsers
/// keep connections in one thread.
fn with<T>(world: &mut World, run: impl FnOnce(&mut World, &mut Net) -> T) -> T {
    let mut net = world.remove_non_send::<Net>().unwrap_or_default();
    let result = run(world, &mut net);
    world.insert_non_send(net);
    result
}

/// Tells all scripts, also those of a menu, which have no part in the game itself.
fn announce(world: &mut World, what: &str, player: PlayerId, text: &str) {
    let mut listening = world.query_filtered::<Entity, Or<(With<Scripts>, With<Events>)>>();
    let targets: Vec<Entity> = listening.iter(world).collect();
    let mut events = world.resource_mut::<ScriptEvents>();
    for target in targets {
        let arguments = vec![what.into(), f64::from(player).into(), text.into()];
        events.0.push(ScriptEvent {
            target,
            name: "on_net",
            arguments,
        });
    }
}

/// Before scripts run: what the others did.
fn hear(world: &mut World) {
    if world.non_send::<Net>().session.is_none() {
        return;
    }
    with(world, |world, net| {
        // A new scene of the host, and one that a guest was waiting for.
        look_at_scene(world, net);
        while let Some(event) = net.session.as_mut().and_then(Session::poll) {
            match event {
                SessionEvent::Hosting(code) => announce(world, "hosting", HOST, &code),
                SessionEvent::Joined(_) => net.joined = true,
                SessionEvent::Arrived(player) => {
                    let name = net.session.as_ref().and_then(|session| {
                        let mut players = session.players().iter();
                        players
                            .find(|one| one.id == player)
                            .map(|one| one.name.clone())
                    });
                    if net.is_host() {
                        let name = world.resource::<Scenes>().current.clone();
                        net.say(
                            Some(player),
                            &Word::Scene {
                                name,
                                number: net.scene,
                            },
                        );
                    }
                    announce(world, "player joined", player, &name.unwrap_or_default());
                }
                SessionEvent::Left(player, why) => {
                    net.ready.remove(&player);
                    net.clocks.remove(&player);
                    if net.is_host() {
                        leave_behind(world, net, player);
                    }
                    announce(world, "player left", player, &why);
                }
                SessionEvent::Message { from, sure, data } => {
                    let read = match sure {
                        true => Word::read(&data).map(Quick::Word),
                        false => Quick::read(&data),
                    };
                    match read {
                        Some(Quick::Word(word)) => heard(world, net, from, word),
                        Some(Quick::Places(places)) => moved(world, net, from, places),
                        None => log::debug!("player {from} sent something unknown"),
                    }
                }
                SessionEvent::Ended(why) => {
                    end(world, net);
                    net.problem.clone_from(&why);
                    announce(world, "ended", 0, &why);
                }
            }
        }
        show(world, net);
    });
}

/// From now on, everything here is moved here.
fn end(world: &mut World, net: &mut Net) {
    net.session = None;
    net.ready.clear();
    net.clocks.clear();
    net.wanted = None;
    let mut all = world.query_filtered::<Entity, (With<NetId>, Allow<Disabled>)>();
    let all: Vec<Entity> = all.iter(world).collect();
    for entity in all {
        take_back(world, entity);
        world.entity_mut(entity).remove::<(NetId, Motion, Owner)>();
    }
    net.objects.clear();
}

/// Objects of a player who left vanish, or belong to the host.
fn leave_behind(world: &mut World, net: &mut Net, player: PlayerId) {
    let theirs = net.objects.values().filter(|known| known.owner == player);
    for entity in theirs.filter_map(|known| known.entity).collect::<Vec<_>>() {
        let leaves = world
            .get::<Networked>(entity)
            .is_some_and(|one| one.leaves_with_player);
        match leaves {
            true => drop(world.try_despawn(entity)),
            false => {
                if let Ok(mut entity) = world.get_entity_mut(entity) {
                    entity.remove::<Owner>();
                }
            }
        }
    }
}

/// Notices when the host shows another scene, and when a guest is done with it.
fn look_at_scene(world: &mut World, net: &mut Net) {
    let shown = world.resource::<Scenes>().shown;
    if net.is_host() {
        if shown != net.shown {
            net.shown = shown;
            net.scene = net.scene.wrapping_add(1);
            net.objects.clear();
            net.ready.clear();
            let name = world.resource::<Scenes>().current.clone();
            net.say(
                None,
                &Word::Scene {
                    name,
                    number: net.scene,
                },
            );
        }
        return;
    }
    let is_there = net
        .wanted
        .as_ref()
        .is_some_and(|(.., before)| shown != *before);
    if !is_there {
        return;
    }
    let Some((_, number, _)) = net.wanted.take() else {
        return;
    };
    net.scene = number;
    net.shown = shown;
    net.objects.clear();
    number_scene(world, net);
    net.say(None, &Word::Ready(number));
    if std::mem::take(&mut net.joined) {
        let (me, name) = (
            net.me(),
            net.session
                .as_ref()
                .map(|session| session.code().to_string()),
        );
        announce(world, "joined", me, &name.unwrap_or_default());
    }
}

/// Everything below an object that takes part and came with the same prefab.
fn inside(world: &World, root: Entity) -> Vec<Entity> {
    let mut found = Vec::new();
    let mut open: Vec<Entity> = Vec::new();
    let below = |entity: Entity, open: &mut Vec<Entity>| {
        let children = world.get::<Children>(entity).into_iter().flatten().copied();
        let children = children.filter(|child| world.get::<FromPrefab>(*child).is_some());
        let mut children: Vec<Entity> = children.collect();
        children.reverse();
        open.extend(children);
    };
    below(root, &mut open);
    while let Some(entity) = open.pop() {
        if world.get::<Networked>(entity).is_some() {
            found.push(entity);
        }
        below(entity, &mut open);
    }
    found
}

/// Gives an object and what is inside of it their numbers.
fn number(world: &mut World, net: &mut Net, root: Entity, id: Id) {
    let mut all = Vec::new();
    if world.get::<Networked>(root).is_some() {
        all.push((root, id));
    }
    let most = 1 << INSIDE;
    let inner = inside(world, root).into_iter().zip(id + 1..id + most);
    all.extend(inner);
    for (entity, id) in all {
        world.entity_mut(entity).insert(NetId(id));
        let known = Known {
            entity: Some(entity),
            owner: owner(world, entity),
            active: real_scene::is_active(world, entity),
            ..Default::default()
        };
        net.objects.insert(id, known);
    }
}

/// The objects of the scene file have the same place in it everywhere.
fn number_scene(world: &mut World, net: &mut Net) {
    let Some(scene) = net.shown else { return };
    let mut all = world.query_filtered::<(Entity, &real_scene::SceneId), (
        Without<FromPrefab>,
        Without<NetId>,
        Allow<Disabled>,
    )>();
    let of_scene = all.iter(world).filter(|(_, id)| **id == scene);
    for entity in of_scene.map(|(entity, _)| entity).collect::<Vec<_>>() {
        let (_, order) = place_in_file(world, entity);
        let id = Id::try_from(order)
            .ok()
            .and_then(|order| order.checked_mul(1 << INSIDE));
        if let Some(id) = id.filter(|id| *id < LATER) {
            number(world, net, entity, id);
        }
    }
}

/// Something that another computer says. The host only believes what guests may say.
fn heard(world: &mut World, net: &mut Net, from: PlayerId, word: Word) {
    let is_host = net.is_host();
    match word {
        Word::Ready(number) if is_host => {
            if number == net.scene {
                net.ready.insert(from);
                tell_everything(world, net, from);
            }
        }
        Word::Tell { id, name, value } => {
            let Some(target) = net.entity(id) else { return };
            let value = to_data(&value, &|id| net.entity(id), 0);
            let player = f64::from(from).into();
            let arguments = vec![name.into(), value, player];
            let mut events = world.resource_mut::<ScriptEvents>();
            events.0.push(ScriptEvent {
                target,
                name: "on_net_message",
                arguments,
            });
        }
        Word::Share { id, name, value } if net.is_from_owner(id, from) => {
            let Some(entity) = net.entity(id) else { return };
            let value = to_data(&value, &|id| net.entity(id), 0);
            if let Err(problem) = keep(world, entity, &name, value, is_host) {
                log::debug!("player {from}: {problem}");
            }
        }
        Word::Play {
            id,
            clip,
            looping,
            speed,
        } if net.is_from_owner(id, from) => {
            let Some(entity) = net.entity(id) else { return };
            if owner(world, entity) != net.me() || is_host {
                play(world, entity, &clip, looping, speed);
            }
        }
        _ if is_host => log::debug!("player {from} may not do this"),
        Word::Scene { name, number } => {
            let before = world.resource::<Scenes>().shown;
            net.wanted = Some((name.clone(), number, before));
            net.objects.clear();
            if let Err(problem) = real_scene::change_when_ready(world, &name) {
                log::error!("the host shows a scene that is not here: {problem}");
                if let Some(session) = &mut net.session {
                    session.leave();
                }
            }
        }
        Word::Rest(rest) => {
            let rest: HashSet<Id> = rest.into_iter().collect();
            let gone = net.objects.keys().filter(|id| !rest.contains(id));
            for id in gone.copied().collect::<Vec<_>>() {
                remove(world, net, id);
            }
        }
        Word::Spawn {
            id,
            prefab,
            name,
            place,
        } => {
            if net.objects.contains_key(&id) || !world.resource::<Prefabs>().0.contains_key(&prefab)
            {
                return;
            }
            let description = SceneEntity {
                prefab: Some(prefab),
                name,
                ..Default::default()
            };
            match real_scene::spawn_one(world, &description) {
                Ok(entity) => {
                    if let Some(mut transform) = world.get_mut::<Transform>(entity) {
                        set_place(&mut transform, &place);
                    }
                    number(world, net, entity, id);
                }
                Err(problem) => log::error!("{problem}"),
            }
        }
        Word::Gone(id) => remove(world, net, id),
        Word::Owner { id, player } => {
            let Some(known) = net.objects.get_mut(&id) else {
                return;
            };
            known.owner = player;
            if let Some(entity) = known.entity {
                set_owner(world, entity, player);
            }
        }
        Word::Active { id, on } => {
            if let Some(entity) = net.entity(id) {
                if real_scene::is_active(world, entity) != on {
                    real_scene::set_active(world, entity, on);
                }
            }
        }
        _ => {}
    }
}

fn set_owner(world: &mut World, entity: Entity, player: PlayerId) {
    if let Ok(mut entity) = world.get_entity_mut(entity) {
        match player {
            HOST => entity.remove::<Owner>(),
            player => entity.insert(Owner(player)),
        };
    }
}

fn remove(world: &mut World, net: &mut Net, id: Id) {
    if let Some(entity) = net.objects.remove(&id).and_then(|known| known.entity) {
        world.try_despawn(entity).ok();
    }
}

/// Remembers a value for scripts, and for those who come later.
fn keep(
    world: &mut World,
    entity: Entity,
    name: &str,
    value: Data,
    is_news: bool,
) -> Result<(), String> {
    let mut entity = world.get_entity_mut(entity).map_err(|_| "it is gone")?;
    if !entity.contains::<Shared>() {
        entity.insert(Shared::default());
    }
    let Some(mut shared) = entity.get_mut::<Shared>() else {
        return Ok(());
    };
    if shared.values.get(name) == Some(&value) {
        return Ok(());
    }
    if !shared.values.contains_key(name) && shared.values.len() >= MOST_SHARED {
        return Err(format!("an object can share {MOST_SHARED} values at most"));
    }
    shared.values.insert(name.into(), value);
    if is_news {
        shared.news.insert(name.into());
    }
    Ok(())
}

/// For a guest who just came: all that differs from the files.
fn tell_everything(world: &mut World, net: &mut Net, guest: PlayerId) {
    look_for_new(world, net);
    let to = Some(guest);
    let ids: Vec<Id> = net.objects.keys().copied().collect();
    net.say(
        to,
        &Word::Rest(ids.iter().copied().filter(|id| *id < LATER).collect()),
    );
    for id in &ids {
        if let Some(word) = spawn_word(world, net, *id) {
            net.say(to, &word);
        }
    }
    for id in &ids {
        let Some(entity) = net.entity(*id) else {
            continue;
        };
        let id = *id;
        let player = owner(world, entity);
        if player != HOST {
            net.say(to, &Word::Owner { id, player });
        }
        // Only what is off has to be said, unless the file says so.
        let on = real_scene::is_active(world, entity);
        net.say(to, &Word::Active { id, on });
        if let Some((clip, looping, speed)) = net.objects.get(&id).and_then(|one| one.clip.clone())
        {
            net.say(
                to,
                &Word::Play {
                    id,
                    clip,
                    looping,
                    speed,
                },
            );
        }
        if let Some(shared) = world.get::<Shared>(entity) {
            for (name, value) in &shared.values {
                net.say_share(world, to, id, name, value);
            }
        }
    }
    // Where everything is goes over the quick channel, again and again.
    net.objects
        .values_mut()
        .for_each(|known| known.moved = f64::MAX);
}

impl Net {
    fn say_share(&self, world: &World, to: Option<PlayerId>, id: Id, name: &str, value: &Data) {
        let number = |entity| world.get::<NetId>(entity).map(|id| id.0);
        // It was checked when it was set. An object in it can be gone since.
        let value = to_value(value, &number, 0).unwrap_or_default();
        let word = Word::Share {
            id,
            name: name.into(),
            value,
        };
        match to {
            Some(_) => self.say(to, &word),
            None => self.say_ready(&word),
        }
    }
}

/// How to make an object that was not in the scene file.
fn spawn_word(world: &World, net: &Net, id: Id) -> Option<Word> {
    if id < LATER || !id.is_multiple_of(1 << INSIDE) {
        return None;
    }
    let entity = net.entity(id)?;
    Some(Word::Spawn {
        id,
        prefab: world.get::<Prefab>(entity)?.0.clone(),
        name: world.get::<Name>(entity).map(|name| name.to_string()),
        place: Place::of(world.get(entity)?),
    })
}

/// Places that another computer sent.
fn moved(world: &mut World, net: &mut Net, from: PlayerId, places: Places) {
    if places.scene != net.scene || net.wanted.is_some() {
        return;
    }
    let now = net.now();
    net.clocks.entry(from).or_default().hear(now, places.time);
    for (id, place) in places.places {
        let Some(entity) = net.entity(id) else {
            continue;
        };
        let is_theirs = match net.is_host() {
            true => {
                let by = world
                    .get::<Networked>(entity)
                    .map(|networked| networked.moved_by);
                by == Some(MovedBy::Player) && owner(world, entity) == from
            }
            false => !is_mine(world, net, entity),
        };
        if !is_theirs {
            continue;
        }
        let Ok(mut entity) = world.get_entity_mut(entity) else {
            continue;
        };
        if !entity.contains::<Motion>() {
            entity.insert(Motion::default());
        }
        if let Some(mut motion) = entity.get_mut::<Motion>() {
            motion.add(places.time, place);
        }
    }
}

fn set_place(transform: &mut Transform, place: &Place) {
    transform.translation = place.at;
    transform.rotation = place.turn;
    transform.scale = place.scale;
}

/// Moves what others move, and lets physics only move what is moved here.
fn show(world: &mut World, net: &mut Net) {
    if !net.is_together() {
        return;
    }
    let now = net.now();
    let all: Vec<Entity> = net
        .objects
        .values()
        .filter_map(|known| known.entity)
        .collect();
    for entity in all {
        if world.get_entity(entity).is_err() {
            continue;
        }
        if is_mine(world, net, entity) {
            take_back(world, entity);
            world.entity_mut(entity).remove::<Motion>();
            continue;
        }
        if world.get::<Held>(entity).is_none() {
            if let Some(mut body) = world.get_mut::<RigidBody>(entity) {
                let kind = body.kind;
                body.kind = BodyKind::Kinematic;
                // Its own speed would go on moving it.
                let rest = Velocity::default();
                world.entity_mut(entity).insert((Held(kind), rest));
            }
        }
        let from = if net.is_host() {
            owner(world, entity)
        } else {
            HOST
        };
        let Some(clock) = net.clocks.get(&from) else {
            continue;
        };
        let behind = world
            .get::<Networked>(entity)
            .map_or(0.0, |one| one.smooth.max(0.0));
        let time = clock.there(now) - f64::from(behind);
        let place = world
            .get_mut::<Motion>(entity)
            .and_then(|mut motion| motion.at(time));
        let Some((place, jumped)) = place else {
            continue;
        };
        if let Some(mut transform) = world.get_mut::<Transform>(entity) {
            if !Place::of(&transform).is_like(&place) {
                set_place(&mut transform, &place);
            }
        }
        if jumped && world.get::<RigidBody>(entity).is_some() {
            world.entity_mut(entity).insert(Teleport);
        }
    }
}

/// Physics moves it again.
fn take_back(world: &mut World, entity: Entity) {
    let Some(Held(kind)) = world.get::<Held>(entity).copied() else {
        return;
    };
    if let Some(mut body) = world.get_mut::<RigidBody>(entity) {
        body.kind = kind;
    }
    world.entity_mut(entity).remove::<Held>();
}

/// The animation that an object shows, or something that belongs to it.
fn animation(world: &World, entity: Entity) -> Option<(Entity, String, bool, f32)> {
    let mut open = std::collections::VecDeque::from([entity]);
    while let Some(entity) = open.pop_front() {
        if let Some(player) = world.get::<AnimationPlayer>(entity) {
            return Some((entity, player.clip.clone(), player.looping, player.speed));
        }
        if let Some(sprite) = world.get::<SpriteAnimation>(entity) {
            return Some((entity, sprite.clip.clone(), true, sprite.speed));
        }
        open.extend(world.get::<Children>(entity).into_iter().flatten());
    }
    None
}

fn play(world: &mut World, entity: Entity, clip: &str, looping: bool, speed: f32) {
    let Some((entity, ..)) = animation(world, entity) else {
        return;
    };
    if let Some(mut player) = world.get_mut::<AnimationPlayer>(entity) {
        // Only the animations of its own model.
        let known = player.clip != clip || player.speed != speed || player.looping != looping;
        if known {
            player.clip = clip.into();
            player.looping = looping;
            player.speed = speed;
        }
    } else if let Some(mut sprite) = world.get_mut::<SpriteAnimation>(entity) {
        if sprite.clip != clip
            && (clip.is_empty() || sprite.clips.iter().any(|one| one.name == clip))
        {
            sprite.clip = clip.into();
        }
        if sprite.speed != speed {
            sprite.speed = speed;
        }
    }
}

/// Finds objects of the host that have no number yet.
fn look_for_new(world: &mut World, net: &mut Net) {
    if net.objects.is_empty() {
        number_scene(world, net);
    }
    let mut new = world.query_filtered::<(Entity, Option<&FromPrefab>), (
        With<Networked>,
        Without<NetId>,
        Allow<Disabled>,
    )>();
    let new: Vec<(Entity, bool)> = new
        .iter(world)
        .map(|(entity, inner)| (entity, inner.is_some()))
        .collect();
    for (entity, is_inner) in new {
        // Those inside get theirs with the whole.
        if is_inner || world.get::<Prefab>(entity).is_none() {
            continue;
        }
        net.next += 1;
        let id = LATER | (net.next << INSIDE);
        number(world, net, entity, id);
        if let Some(word) = spawn_word(world, net, id) {
            net.say_ready(&word);
        }
        // Everything else about it is news.
        for known in net
            .objects
            .range_mut(id..id + (1 << INSIDE))
            .map(|(_, known)| known)
        {
            known.owner = HOST;
            known.active = true;
        }
    }
}

/// After scripts ran: what the others have to know.
fn tell(world: &mut World) {
    if !world.non_send::<Net>().is_together() {
        return;
    }
    with(world, |world, net| {
        let is_host = net.is_host();
        if is_host {
            look_at_scene(world, net);
            look_for_new(world, net);
        } else if net.wanted.is_some() {
            net.letters.clear();
            return;
        }
        tell_changes(world, net);
        for letter in std::mem::take(&mut net.letters) {
            // Somebody who just came still loads the scene, and would know nothing of its objects.
            let waits = |to: PlayerId| {
                let players = net.session.as_ref().map(Session::players);
                let is_there = players.is_some_and(|all| all.iter().any(|one| one.id == to));
                net.is_host() && is_there && to != HOST && !net.ready.contains(&to)
            };
            if letter.sure && letter.to.is_some_and(waits) {
                net.letters.push(letter);
                continue;
            }
            let Some(id) = world.get::<NetId>(letter.entity).map(|id| id.0) else {
                continue;
            };
            let number = |entity| world.get::<NetId>(entity).map(|id| id.0);
            let value = match to_value(&letter.value, &number, 0) {
                Ok(value) => value,
                Err(problem) => {
                    log::error!("{}: {problem}", letter.name);
                    continue;
                }
            };
            let word = Word::Tell {
                id,
                name: letter.name,
                value,
            };
            match (letter.sure, letter.to) {
                (true, None) => net.say_ready(&word),
                (true, to) => net.say(to, &word),
                (false, to) => {
                    let sent = net
                        .session
                        .as_ref()
                        .map(|one| one.send(to, false, &quick_word(&word)));
                    if let Some(Err(problem)) = sent {
                        log::warn!("{problem}");
                    }
                }
            }
        }
        let now = net.now();
        if now - net.last_sent >= STEP {
            net.last_sent = now.max(net.last_sent + STEP).min(now);
            send_places(world, net, now);
        }
    });
}

/// What is gone, new, off, has another player, plays something else or shares
/// something new.
fn tell_changes(world: &mut World, net: &mut Net) {
    let is_host = net.is_host();
    for id in net.objects.keys().copied().collect::<Vec<_>>() {
        let Some(entity) = net.entity(id) else {
            continue;
        };
        if world.get_entity(entity).is_err() || world.get::<Networked>(entity).is_none() {
            net.objects.remove(&id);
            if is_host {
                net.say_ready(&Word::Gone(id));
            }
            continue;
        }
        let mine = is_mine(world, net, entity);
        let player = owner(world, entity);
        let on = real_scene::is_active(world, entity);
        let shows = world
            .get::<Networked>(entity)
            .is_some_and(|one| one.animation);
        let clip = shows.then(|| animation(world, entity)).flatten();
        let clip = clip.map(|(_, clip, looping, speed)| (clip, looping, speed));
        let mut words = Vec::new();
        if let Some(known) = net.objects.get_mut(&id) {
            if is_host && known.owner != player {
                known.owner = player;
                words.push(Word::Owner { id, player });
            }
            if is_host && known.active != on {
                known.active = on;
                words.push(Word::Active { id, on });
            }
            if (is_host || mine) && known.clip != clip {
                known.clip.clone_from(&clip);
                if let Some((clip, looping, speed)) = clip {
                    words.push(Word::Play {
                        id,
                        clip,
                        looping,
                        speed,
                    });
                }
            }
        }
        words.iter().for_each(|word| net.say_ready(word));
        let news = match world.get_mut::<Shared>(entity) {
            Some(mut shared) if !shared.news.is_empty() => std::mem::take(&mut shared.news),
            _ => continue,
        };
        if let Some(shared) = world.get::<Shared>(entity) {
            for name in news {
                if let Some(value) = shared.values.get(&name) {
                    net.say_share(world, None, id, &name, value);
                }
            }
        }
    }
}

fn send_places(world: &World, net: &mut Net, now: f64) {
    let is_host = net.is_host();
    let mut places = Vec::new();
    for (id, known) in &mut net.objects {
        let Some(entity) = known.entity else { continue };
        let by = world
            .get::<Networked>(entity)
            .map(|networked| networked.moved_by);
        let theirs = known.owner != HOST && by == Some(MovedBy::Player);
        let place = match by {
            None | Some(MovedBy::Nobody) => continue,
            // As it came, not as late as it is shown here.
            _ if is_host && theirs => {
                let motion = world.get::<Motion>(entity);
                motion
                    .and_then(Motion::last)
                    .or_else(|| world.get(entity).map(Place::of))
            }
            _ if is_host => world.get(entity).map(Place::of),
            _ if by == Some(MovedBy::Player)
                && Some(owner(world, entity)) == net.session.as_ref().map(Session::me) =>
            {
                world.get(entity).map(Place::of)
            }
            _ => continue,
        };
        let Some(place) = place else { continue };
        if known.moved == f64::MAX || known.place.is_none_or(|before| !before.is_like(&place)) {
            known.moved = now;
            known.place = Some(place);
        }
        if now - known.moved < REPEAT || now - known.sent > REFRESH {
            known.sent = now;
            places.push((*id, place));
        }
    }
    if places.is_empty() {
        return;
    }
    let messages = Places {
        scene: net.scene,
        time: now,
        places,
    }
    .to_messages();
    let Some(session) = &net.session else { return };
    let targets: Vec<PlayerId> = match is_host {
        true => net.ready.iter().copied().collect(),
        false => vec![HOST],
    };
    for target in targets {
        if session.waiting(target) > CROWDED {
            continue;
        }
        for message in &messages {
            session.send(Some(target), false, message).ok();
        }
    }
}
