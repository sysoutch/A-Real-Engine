//! What scripts can do with other players.

use std::time::Duration;

use real_net::Trouble;
use real_script::{map, ScriptApi};

use super::*;

/// How many can play together if the script says nothing.
const USUAL_PLAYERS: f32 = 8.0;
const MOST_PLAYERS: f32 = 64.0;
const MOST_DELAY: f32 = 5.0;
const NEEDS: &str = "this object needs the component Networked";

/// A player that an argument names.
fn player(number: f32) -> Result<PlayerId, String> {
    match number {
        1.0..=255.0 => Ok(number as PlayerId),
        _ => Err("players count from 1".into()),
    }
}

/// The variable that tells a program to try a bad network.
pub const TROUBLE: &str = "REAL_NET_TROUBLE";

/// A bad network to try: seconds on the way, by how much they change, and the
/// share that gets lost. As text it is "0.08 0.02 0.01".
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NetTrouble {
    pub delay: f32,
    pub jitter: f32,
    pub loss: f32,
}

impl NetTrouble {
    pub fn of(delay: f32, jitter: f32, loss: f32) -> Self {
        Self {
            delay: delay.clamp(0.0, MOST_DELAY),
            jitter: jitter.clamp(0.0, MOST_DELAY),
            loss: loss.clamp(0.0, 1.0),
        }
    }

    /// What the program was started with.
    fn wanted() -> Option<Self> {
        let text = std::env::var(TROUBLE).ok()?;
        let mut numbers = text.split_whitespace().map(|number| number.parse::<f32>());
        let mut next = || numbers.next().and_then(Result::ok).unwrap_or(0.0);
        Some(Self::of(next(), next(), next()))
    }
}

impl std::fmt::Display for NetTrouble {
    fn fmt(&self, to: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(to, "{} {} {}", self.delay, self.jitter, self.loss)
    }
}

impl From<NetTrouble> for Trouble {
    fn from(from: NetTrouble) -> Self {
        Self {
            delay: Duration::from_secs_f32(from.delay),
            jitter: Duration::from_secs_f32(from.jitter),
            loss: from.loss,
        }
    }
}

fn begin(world: &mut World, mut session: Session) {
    let trouble = world.resource::<NetSettings>().trouble;
    if let Some(trouble) = trouble.or_else(NetTrouble::wanted) {
        session.set_trouble(trouble.into());
    }
    with(world, |world, net| {
        end(world, net);
        net.begin(session);
    });
}

/// Scripts run while `Net` is in its place.
fn net(world: &World) -> &Net {
    world.non_send::<Net>()
}

pub(super) fn functions(api: &mut ScriptApi) {
    begin_and_end(api);
    ask(api);
    objects(api);
}

fn begin_and_end(api: &mut ScriptApi) {
    api.function(
        "net.host",
        "[options]",
        "Opens this game for others, who join with a code. This computer is the host then and decides what happens. Once it is open, `on_net(\"hosting\", 1, code)` tells the code. Options: `name` of this player, `players` that can take part (8), `lobby`, the address of the server where players find each other, if it is not that of the project's settings, and `relay_only`, whether everything goes over a relay (TURN), so that others never learn the address of this computer. Usually that is as in the project's settings, and the lobby has to hand out a relay. Without any lobby, this computer is the lobby, for players in the same network",
        |world, args| {
            let options = args.options(0)?;
            let settings = world.resource::<NetSettings>().clone();
            let lobby = options.text("lobby")?;
            let most = options.number("players", USUAL_PLAYERS)?.clamp(1.0, MOST_PLAYERS);
            let joining = Net::joining(&settings, lobby, options.text("name")?, options.flag("relay_only", settings.relay_only)?);
            #[cfg(not(target_arch = "wasm32"))]
            if lobby.unwrap_or(&settings.lobby).is_empty() {
                with(world, |_, net| net.open_lobby());
            }
            begin(world, Session::host(joining, most as u8));
            Ok(())
        },
    )
    .function(
        "net.join",
        "[code], [options]",
        "Joins the game of somebody else, whose scene is shown then. `on_net(\"joined\", player)` tells when that is done, and `on_net(\"ended\", 0, reason)` if it does not work. Without a code, it is the newest open game in the same network. Options: `name` of this player, `lobby` and `relay_only`, as in net.host. Without a server, `lobby` is the address of the host, which `net.address()` says there",
        |world, args| {
            let options = args.options(1)?;
            let settings = world.resource::<NetSettings>().clone();
            let joining = Net::joining(&settings, options.text("lobby")?, options.text("name")?, options.flag("relay_only", settings.relay_only)?);
            let code = args.maybe_text(0)?.unwrap_or_default();
            begin(world, Session::join(joining, code));
            Ok(())
        },
    )
    .function(
        "net.leave",
        "",
        "Ends playing together from this side. If this computer is the host, it ends for all",
        |world, _| {
            // The scripts hear about it like about any other end.
            let mut net = world.non_send_mut::<Net>();
            if let Some(session) = &mut net.session {
                session.leave();
            }
            Ok(())
        },
    )
    .function(
        "net.set_open",
        "open",
        "Whether others can still join the game of this host, such as only before a round begins",
        |world, args| {
            let is_open = args.flag(0)?;
            let mut net = world.non_send_mut::<Net>();
            if let Some(session) = &mut net.session {
                session.set_open(is_open);
            }
            Ok(())
        },
    )
    .function(
        "net.kick",
        "player, [reason]",
        "Sends a player away. Only the host can do that",
        |world, args| {
            let player = player(args.number(0)?)?;
            let why = args.maybe_text(1)?.unwrap_or("the host sent you away");
            let mut net = world.non_send_mut::<Net>();
            if let Some(session) = &mut net.session {
                session.kick(player, why);
            }
            Ok(())
        },
    )
    .function(
        "net.simulate",
        "delay, [jitter], [loss]",
        "Makes the network worse, to try how the game feels with a bad one: seconds that everything from this computer comes later, up to how many more by chance, and which part gets lost, from 0 to 1. Does nothing in browsers, which have tools of their own for it",
        |world, args| {
            let jitter = args.maybe_number(1)?.unwrap_or(0.0);
            let trouble = NetTrouble::of(args.number(0)?, jitter, args.maybe_number(2)?.unwrap_or(0.0));
            let mut net = world.non_send_mut::<Net>();
            if let Some(session) = &mut net.session {
                session.set_trouble(trouble.into());
            }
            Ok(())
        },
    );
}

fn ask(api: &mut ScriptApi) {
    api.function(
        "net.state",
        "",
        "How it stands with playing together: \"off\", \"connecting\", \"hosting\" or \"joined\"",
        |world, _| {
            let state = net(world).session.as_ref().map(Session::state);
            Ok(match state {
                None | Some(State::Ended) => "off",
                Some(State::Connecting) => "connecting",
                Some(State::Hosting) => "hosting",
                Some(State::Joined) => "joined",
            })
        },
    )
    .function(
        "net.is_host",
        "",
        "Whether this computer decides what happens: that of the host, and always while nobody plays together. So a game can be written once for both",
        |world, _| Ok(net(world).is_host()),
    )
    .function(
        "net.code",
        "",
        "The code with which others join, or empty text",
        |world, _| {
            let code = net(world).session.as_ref().map(|session| session.code().to_string());
            Ok(code.unwrap_or_default())
        },
    )
    .function(
        "net.player",
        "",
        "The number of the player at this computer. The host is 1, also while nobody plays together",
        |world, _| Ok(f64::from(net(world).me())),
    )
    .function(
        "net.players",
        "",
        "All who play together: a list of tables with `id`, the number of the player, `name`, and `ping`, how many seconds a message takes to the host and back",
        |world, _| {
            let session = net(world).session.as_ref();
            let players = session.map(Session::players).unwrap_or_default().iter();
            let players = players.map(|player| {
                map([
                    ("id", f64::from(player.id).into()),
                    ("name", player.name.clone().into()),
                    ("ping", player.ping.into()),
                ])
            });
            Ok(Data::List(players.collect()))
        },
    )
    .function(
        "net.address",
        "",
        "The address of this computer in its own network, such as \"192.168.1.20\". Others there can join with it as `lobby`. Empty in browsers",
        |_, _| {
            #[cfg(target_arch = "wasm32")]
            let address = String::new();
            #[cfg(not(target_arch = "wasm32"))]
            let address = real_net::link::own_addresses()
                .first()
                .map_or_else(String::new, |address| address.to_string());
            Ok(address)
        },
    );
}

fn objects(api: &mut ScriptApi) {
    api.get(
        "player",
        "The number of the player that an object with Networked belongs to, normally 1, the host. Only the host can change it. That player's computer moves the object then",
        |world, entity| Ok(f64::from(owner(world, entity))),
    )
    .set("player", |world, entity, args| {
        let player = player(args.number(0)?)?;
        if world.get::<Networked>(entity).is_none() {
            return Err(NEEDS.into());
        }
        if !net(world).is_host() {
            return Err("only the host can say who an object belongs to".into());
        }
        set_owner(world, entity, player);
        Ok(())
    })
    .get(
        "is_mine",
        "Whether this computer moves the object and decides about it. Always true while nobody plays together. Scripts that move something ask this first",
        |world, entity| Ok(is_mine(world, net(world), entity)),
    )
    .method(
        "net_send",
        "name, [value], [options]",
        "Sends a message to the same object on the other computers, whose scripts hear it as `on_net_message(name, value, player)`. The host reaches all others, and they reach only the host, which can check it and pass it on. Options: `to`, the number of a single player, and `quick`: it may get lost, but never holds up newer ones, for what is sent all the time",
        |world, entity, args| {
            if world.get::<Networked>(entity).is_none() {
                return Err(NEEDS.into());
            }
            let options = args.options(2)?;
            let to = match options.number("to", 0.0)? {
                0.0 => None,
                number => Some(player(number)?),
            };
            let letter = Letter {
                entity,
                to,
                sure: !options.flag("quick", false)?,
                name: args.text(0)?.into(),
                value: args.get(1).clone(),
            };
            let mut net = world.non_send_mut::<Net>();
            if net.is_together() {
                net.letters.push(letter);
            }
            Ok(())
        },
    )
    .method(
        "share",
        "name, value",
        "Keeps a value of an object the same for all players, such as its health, also for those who join later. The host and the player that the object belongs to can change it. `object:shared(name)` reads it",
        |world, entity, args| {
            if world.get::<Networked>(entity).is_none() {
                return Err(NEEDS.into());
            }
            let net = net(world);
            if !net.is_host() && owner(world, entity) != net.me() {
                return Err("only the host and the player of an object can change what it shares".into());
            }
            keep(world, entity, args.text(0)?, args.get(1).clone(), true)
        },
    )
    .method(
        "shared",
        "name",
        "The value that `object:share` keeps for all players, or nil",
        |world, entity, args| {
            let shared = world.get::<Shared>(entity);
            let value = shared.and_then(|shared| shared.values.get(args.text(0).ok()?));
            Ok(value.cloned().unwrap_or_default())
        },
    );
}
