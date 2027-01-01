//! Two games in one program that play together, as two computers do.

use std::time::Duration;

use real_scene::Scene;
use real_script::{Saves, ScriptFiles};

use super::*;

const PATIENCE: Duration = Duration::from_secs(20);

/// The game itself: it hosts or joins, and gives every player a figure.
const GAME: &str = r#"
local Game = {}
function Game:start()
    self.told = ""
    if save.read("role") == "host" and net.state() == "off" then
        net.host({ lobby = save.read("lobby"), name = "Ada", players = 2 })
        spawn("figure", vec(1, 0, 0))
    elseif save.read("role") == "guest" and net.state() == "off" then
        net.join("", { lobby = save.read("lobby"), name = "Bob" })
    end
end
function Game:on_net(what, player, text)
    save.write("told", (save.read("told") or "") .. what .. " " .. string.format("%d", player) .. ";")
    if what == "player joined" and net.is_host() then
        self.entity:net_send("welcome", "come in", { to = player })
        local figure = spawn("figure", vec(2, 0, 0))
        figure.player = player
        figure:share("health", { left = 70, at = vec(1, 2, 3), who = figure })
        find("Crate"):destroy()
        find("Lamp").active = false
    end
end
function Game:on_net_message(name, value, player)
    if name == "welcome" then return save.write("welcome", value) end
    save.write("heard", name .. string.format(" %d %d", value.amount, player))
    if net.is_host() then self.entity:net_send("answer", { amount = value.amount * 2 }) end
end
return Game
"#;

/// Whoever it belongs to moves it.
const FIGURE: &str = r#"
local Figure = {}
function Figure:fixed_update(dt)
    if self.entity.is_mine then
        self.entity.position = self.entity.position + vec(0, dt, 0)
    end
end
return Figure
"#;

const SCENE: &str = r#"(version: 1, entities: [
    (name: Some("Game"), components: {"Transform": (), "Networked": (moved_by: Nobody), "Scripts": [(file: "game.lua")]}),
    (name: Some("Crate"), components: {"Transform": (), "Networked": ()}),
    (name: Some("Lamp"), components: {"Transform": (), "Networked": ()}),
    (name: Some("Ball"), components: {"Transform": (translation: (5.0, 9.0, 0.0)), "Networked": (), "RigidBody": (kind: Dynamic), "Collider": ()}),
])"#;

const PREFAB: &str = r#"(version: 1, entities: [
    (name: Some("Figure"), components: {"Transform": (), "Networked": (), "Scripts": [(file: "figure.lua")]}),
    (name: Some("Hat"), parent: Some(0), components: {"Transform": (translation: (0.0, 2.0, 0.0)), "Networked": (moved_by: Nobody)}),
])"#;

fn game(role: &str, lobby: &str) -> App {
    let mut app = App::new();
    app.add_plugin(crate::plugin);
    let world = &mut app.world;
    let mut files = world.resource_mut::<ScriptFiles>();
    files.set("game.lua", GAME);
    files.set("figure.lua", FIGURE);
    let mut scenes = world.resource_mut::<Scenes>();
    scenes
        .all
        .insert("main".into(), Scene::from_ron(SCENE).unwrap());
    let prefab = Scene::from_ron(PREFAB).unwrap();
    world
        .resource_mut::<Prefabs>()
        .0
        .insert("figure".into(), prefab);
    let mut saves = world.resource_mut::<Saves>();
    saves.write("role", &role.into()).unwrap();
    saves.write("lobby", &lobby.into()).unwrap();
    real_scene::change(world, "main").unwrap();
    app
}

fn named(app: &mut App, name: &str) -> Vec<Entity> {
    let mut all = app.world.query::<(Entity, &Name)>();
    let all = all
        .iter(&app.world)
        .filter(|(_, other)| other.as_str() == name);
    all.map(|(entity, _)| entity).collect()
}

fn place(app: &App, entity: Entity) -> Vec3 {
    app.world.get::<Transform>(entity).unwrap().translation
}

fn saved(app: &mut App, name: &str) -> String {
    match app.world.resource_mut::<Saves>().read(name).unwrap() {
        Data::Text(text) => text,
        _ => String::new(),
    }
}

/// Lets both go on until something is so.
fn wait(what: &str, apps: &mut [&mut App], mut done: impl FnMut(&mut [&mut App]) -> bool) {
    let began = Instant::now();
    while !done(apps) {
        let told: Vec<String> = apps.iter_mut().map(|app| saved(app, "told")).collect();
        assert!(began.elapsed() < PATIENCE, "{what}: {told:?}");
        for app in apps.iter_mut() {
            app.tick(0.016);
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}

fn run(name: &str, app: &mut App, lua: &str) {
    let file = format!("{name}.lua");
    let text = format!("local It = {{}}\nfunction It:start()\n{lua}\nend\nreturn It");
    app.world
        .resource_mut::<ScriptFiles>()
        .set(file.as_str(), text);
    let scripts = real_script::Scripts(vec![real_script::Script::new(file)]);
    app.world.spawn((Transform::default(), scripts));
}

#[test]
fn a_game_is_the_same_for_two_players() {
    let lobby = Lobby::start(LobbySettings::new(([127, 0, 0, 1], 0).into())).unwrap();
    // Another lobby, such as the one for Cloudflare: REAL_LOBBY=ws://127.0.0.1:7780
    let other = std::env::var("REAL_LOBBY");
    let address = other.unwrap_or_else(|_| lobby.address().to_string());
    let mut host = game("host", &address);
    wait("it is open", &mut [&mut host], |apps| {
        saved(apps[0], "told").contains("hosting 1")
    });
    let mut guest = game("guest", &address);
    wait(
        "both see both figures",
        &mut [&mut host, &mut guest],
        |apps| apps.iter_mut().all(|app| named(app, "Figure").len() == 2),
    );
    assert!(saved(&mut guest, "told").contains("joined 2"));
    assert!(saved(&mut host, "told").contains("player joined 2"));
    // What happened before it came.
    assert!(named(&mut guest, "Crate").is_empty());
    // Sent to it before it had the scene.
    wait("it is welcome", &mut [&mut host, &mut guest], |apps| {
        saved(apps[1], "welcome") == "come in"
    });
    wait("the lamp is off", &mut [&mut host, &mut guest], |apps| {
        named(apps[1], "Lamp").is_empty()
    });

    // Each one moves its own, and both see it.
    let of = |app: &mut App, player: PlayerId| {
        let all = named(app, "Figure");
        all.into_iter()
            .find(|figure| owner(&app.world, *figure) == player)
            .unwrap()
    };
    wait("they are owned", &mut [&mut host, &mut guest], |apps| {
        named(apps[1], "Figure")
            .into_iter()
            .any(|figure| owner(&apps[1].world, figure) == 2)
    });
    let begin = [1, 2].map(|player| of(&mut guest, player));
    let before = begin.map(|figure| place(&guest, figure).y);
    let theirs = of(&mut host, 2);
    let then = place(&host, theirs).y;
    let mut steps = 0;
    wait("they move", &mut [&mut host, &mut guest], |_| {
        steps += 1;
        steps > 40
    });
    for (figure, before) in begin.into_iter().zip(before) {
        assert!(
            place(&guest, figure).y > before + 0.3,
            "{before} {}",
            place(&guest, figure).y
        );
    }
    let (there, here) = (place(&guest, begin[1]), place(&host, theirs));
    assert!(
        here.y > then + 0.3 && here.y < there.y && there.y - here.y < 0.6,
        "{there} {here}"
    );
    assert_eq!(here.x, 2.0);

    // Only the host lets things fall. The guest shows where they are.
    let ball = named(&mut guest, "Ball")[0];
    assert_eq!(
        guest.world.get::<RigidBody>(ball).unwrap().kind,
        BodyKind::Kinematic
    );
    assert_eq!(
        guest.world.get::<Velocity>(ball).unwrap().linear,
        Vec3::ZERO
    );
    let other = named(&mut host, "Ball")[0];
    let (here, there) = (place(&host, other).y, place(&guest, ball).y);
    assert!(there < 8.5 && here <= there, "{here} {there}");

    // Values and messages, there and back.
    let shared = guest.world.get::<Shared>(begin[1]).unwrap().values["health"].clone();
    let wanted = real_script::map([
        ("left", 70.0.into()),
        ("at", Vec3::new(1.0, 2.0, 3.0).into()),
        ("who", begin[1].into()),
    ]);
    assert_eq!(shared, wanted);
    run(
        "ask",
        &mut guest,
        r#"find("Game"):net_send("ask", { amount = 21 }, { quick = false })"#,
    );
    wait("messages", &mut [&mut host, &mut guest], |apps| {
        saved(apps[0], "heard") == "ask 21 2" && saved(apps[1], "heard") == "answer 42 1"
    });

    // The host starts the scene again, and the guest follows.
    run("again", &mut host, "scene.restart()");
    wait("a new scene", &mut [&mut host, &mut guest], |apps| {
        apps.iter_mut()
            .all(|app| named(app, "Crate").len() == 1 && named(app, "Figure").is_empty())
    });
    run(
        "two",
        &mut host,
        r#"spawn("figure"); local f = spawn("figure"); f.player = 2"#,
    );
    wait("new figures", &mut [&mut host, &mut guest], |apps| {
        named(apps[1], "Figure").len() == 2
    });

    // Whoever leaves takes its figure along.
    run("leave", &mut guest, "net.leave()");
    wait("it left", &mut [&mut host, &mut guest], |apps| {
        named(apps[0], "Figure").len() == 1
    });
    assert!(saved(&mut host, "told").contains("player left 2"));
    assert!(saved(&mut guest, "told").contains("ended 0"));
    let ball = named(&mut guest, "Ball")[0];
    assert_eq!(
        guest.world.get::<RigidBody>(ball).unwrap().kind,
        BodyKind::Dynamic
    );
}

/// The project decides, and a script can say otherwise for one match.
#[test]
fn a_game_only_goes_over_a_relay_if_it_shall() {
    const HEARS: &str = r#"
function It:on_net(what, player, text) save.write("heard", what .. ": " .. text) end
"#;
    let lobby = Lobby::start(LobbySettings::new(([127, 0, 0, 1], 0).into())).unwrap();
    let why = "ended: this game only connects through a relay, and its lobby has none";
    for (project, option, should) in [
        (true, "", why),
        (true, ", relay_only = false", "hosting: "),
        (false, "", "hosting: "),
        (false, ", relay_only = true", why),
    ] {
        let mut app = game("nobody", "");
        app.insert_resource(NetSettings {
            relay_only: project,
            ..Default::default()
        });
        let host = format!(
            "net.host({{ lobby = \"{}\"{option} }})\nend{HEARS}function It:stop()",
            lobby.address()
        );
        run("relay", &mut app, &host);
        wait("it says how it went", &mut [&mut app], |apps| {
            !saved(apps[0], "heard").is_empty()
        });
        let heard = saved(&mut app, "heard");
        assert!(heard.starts_with(should), "{project} {option}: {heard}");
    }
}

#[test]
fn addresses_can_be_short() {
    assert_eq!(whole_address(""), "ws://127.0.0.1:7780");
    assert_eq!(whole_address(" 192.168.1.5 "), "ws://192.168.1.5:7780");
    assert_eq!(whole_address("localhost:99/"), "ws://localhost:99");
    assert_eq!(whole_address("wss://a.example/x"), "wss://a.example/x");
}
