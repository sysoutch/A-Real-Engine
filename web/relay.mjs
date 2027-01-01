// Lets games in Chrome meet with "Relay only" and reads along: everything has to go over the
// relay, and no player may tell another one an address of this computer.
//   web/build.ps1 -Player, cargo build --bin real_lobby --example relay, then
//   node web/relay.mjs [folder for pictures] [folder of the programs, usually target/debug]
// With the variable NO_UDP the relay only takes TCP, as in a network that lets nothing else out.
import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { inChrome, wait } from "./chrome.mjs";
import { serve } from "./small_games.mjs";

const root = dirname(dirname(fileURLToPath(import.meta.url)));
const [pictures, programs = join(root, "target/debug")] = process.argv.slice(2);
const [port, relayPort, lobbyPort, bareLobbyPort] = [8399, 8394, 8395, 8396];
const SECRET = "only for this check";
const PATIENCE_MS = 20_000;

const script = (begin) => `local Meet = {}
function Meet:start() ${begin} end
function Meet:on_net(what, player, text)
  print("meet: " .. what .. " " .. text)
  find("Text").text = what .. " " .. text
  if what == "player joined" then self.entity:net_send("hello", "from the host", { to = player }) end
end
function Meet:on_net_message(name, value) print("meet: " .. name .. " " .. value) end
return Meet
`;
const project = (begin, lobby = lobbyPort, name = "Meet") => ({
  "project.ron": `(name: "${name}", main_scene: "scenes/main.scene.ron", pixel_art: false, two_d: false, platforms: [Web], lobby: "ws://127.0.0.1:${lobby}", relay_only: true, made_with: (show: false))`,
  "scenes/main.scene.ron": `(version: 1, entities: [(name: Some("Game"), components: {"Transform": (), "Networked": (moved_by: Nobody), "Scripts": [(file: "scripts/meet.lua")]}), (name: Some("Interface"), components: {"UiElement": (fill: (1, 1))}), (name: Some("Text"), parent: Some(1), components: {"UiElement": (anchor: Center, size: (560, 200)), "UiPanel": (color: (0.1, 0.3, 0.6, 1)), "UiText": (text: "…", size: 28)})])`,
  "scripts/meet.lua": script(begin),
});
const HOST = `if net.state() == "off" then net.host({ players = 2 }) end`;
const JOIN = `if net.state() == "off" then net.join("") end`;
const server = serve(port, {
  "host/": project(HOST), "guest/": project(JOIN),
  "alone/": project(HOST, bareLobbyPort), "computer/": project(JOIN, lobbyPort, "Computer"),
});

const started = [];
function start(name, words) {
  const program = spawn(join(programs, name), words, { env: { ...process.env, TURN_SECRET: SECRET } });
  program.said = "";
  for (const stream of [program.stdout, program.stderr]) stream.on("data", (text) => { program.said += text; });
  started.push(program);
  return program;
}
const relay = start("examples/relay", [`127.0.0.1:${relayPort}`, SECRET]);
start("real_lobby", ["--address", `127.0.0.1:${lobbyPort}`, ...["udp", "tcp"].flatMap((way) => ["--turn", `turn:127.0.0.1:${relayPort}?transport=${way}`])]);
start("real_lobby", ["--address", `127.0.0.1:${bareLobbyPort}`]);

// Keeps what a game prints, and everything that it tells the lobby for other players.
const listen = `globalThis.said = []; globalThis.told = []; globalThis.links = [];
for (const kind of ["log", "info"]) { const real = console[kind]; console[kind] = (...all) => { const text = all.join(" "); const at = text.indexOf("meet: "); if (at >= 0) said.push(text.slice(at + 6).split(/[\\n%]/)[0].trim()); real(...all); }; }
const { send } = WebSocket.prototype; WebSocket.prototype.send = function (text) { told.push(String(text)); return send.call(this, text); };
globalThis.RTCPeerConnection = class extends RTCPeerConnection { constructor(...all) { super(...all); links.push(this); } };`;

const bad = await inChrome({ port: 9464, name: "relay", size: [1280, 720], pictures }, async ({ send, run, look, problems }) => {
  await send("Page.addScriptToEvaluateOnNewDocument", { source: listen });
  const check = (what, is) => (is ? console.log(`good  ${what}`) : problems.add(what));
  const hears = async (what, game, wanted) => {
    const end = Date.now() + PATIENCE_MS;
    while (Date.now() < end) {
      if (await run(`[...document.querySelectorAll("iframe")][${game}]?.contentWindow.said?.some((text) => text.startsWith(${JSON.stringify(wanted)}))`)) return console.log(`good  ${what}`);
      await wait(200);
    }
    problems.add(`${what}: ${await run(`JSON.stringify([...document.querySelectorAll("iframe")].map((one) => one.contentWindow.said))`)}`);
  };
  // Games beside each other in one page, so that Chrome draws both.
  const show = (games) => run(`document.body.innerHTML = ${JSON.stringify(games.map((game) => `<iframe src="/${game}/" style="width:${100 / games.length}%;height:100vh;border:0"></iframe>`).join(""))}; document.body.style.margin = 0; true`);
  const isHidden = async (what) => {
    const told = (await run(`JSON.stringify([...document.querySelectorAll("iframe")].map((one) => one.contentWindow.told))`));
    const candidates = JSON.parse(told).flat().flatMap((text) => text.match(/candidate:[^"\\]+/g) ?? []);
    check(`${what}: only places at the relay are told`, candidates.length > 0 && candidates.every((text) => /typ relay raddr 0\.0\.0\.0 rport 0/.test(text)));
    const used = await run(`(async () => { const all = []; for (const frame of document.querySelectorAll("iframe")) for (const link of frame.contentWindow.links) { const stats = [...(await link.getStats()).values()]; for (const pair of stats.filter((one) => one.type === "candidate-pair" && one.nominated)) all.push(stats.find((one) => one.id === pair.localCandidateId).candidateType); } return all.join(); })()`);
    check(`${what}: the way in use is ${used}`, used && used.split(",").every((kind) => kind === "relay"));
  };
  await send("Page.navigate", { url: `http://localhost:${port}/empty.html` });
  await wait(500);
  await show(["host"]);
  await hears("the host is at the lobby", 0, "hosting");
  await run(`document.body.append(Object.assign(document.createElement("iframe"), { src: "/guest/", style: "width:50%;height:100vh;border:0" })); document.querySelector("iframe").style.width = "50%"; true`);
  await hears("two browsers meet", 1, "joined");
  await hears("and the guest hears the host", 1, "hello from the host");
  await isHidden("two browsers");
  await look("two");

  const computer = start("examples/relay", ["--host", `ws://127.0.0.1:${lobbyPort}`, "Computer"]);
  const end = Date.now() + PATIENCE_MS;
  while (!computer.said.includes("Hosting") && Date.now() < end) await wait(100);
  await show(["computer"]);
  while (!computer.said.includes("Arrived") && Date.now() < end) await wait(100);
  check("a browser meets a game on the computer", computer.said.includes("Arrived"));
  await isHidden("a browser and a computer");

  await show(["alone"]);
  await hears("a lobby without a relay: the game says why", 0, "ended this game only connects through a relay");
  check(`the relay passed it on: ${relay.said.trim().split("\n").at(-1)}`, /packets went through/.test(relay.said));
  return "nobody sees an address";
});
started.forEach((program) => program.kill());
server.close();
process.exit(bad ? 1 : 0);
