// Plays a small game that lets the player choose WebGPU or WebGL, in a Chrome of its own:
// the choice has to count after a restart, and still when the page is opened again.
//   web/build.ps1 -Player, then
//   node web/choice.mjs [folder for pictures]
import { createServer } from "node:http";
import { readFileSync } from "node:fs";
import { dirname, extname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { crc32 } from "node:zlib";
import { inChrome, wait } from "./chrome.mjs";

const [pictures] = process.argv.slice(2);
const root = dirname(dirname(fileURLToPath(import.meta.url)));
const player = process.env.WEB_PLAYER ?? join(root, "dist/web_player");
const port = 8398;
const size = [1280, 720];
const START_SCREEN = 5000;
const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };

const project = {
  "project.ron": `(name: "Choice", main_scene: "scenes/main.scene.ron", pixel_art: false, two_d: false, platforms: [Web])`,
  "scenes/main.scene.ron": `(version: 1, entities: [(name: Some("Page"), components: {"Transform": (), "Scripts": [(file: "scripts/choice.lua")]}), (name: Some("Interface"), components: {"UiElement": (fill: (1, 1))}), (name: Some("Text"), parent: Some(1), components: {"UiElement": (anchor: Center, size: (900, 200)), "UiPanel": (color: (0.1, 0.3, 0.6, 1)), "UiText": (text: "…", size: 48)})])`,
  // Every value goes to the console, where the check reads it.
  "scripts/choice.lua": `local Choice = {}
function Choice:update()
  local now = quality.graphics() .. " " .. quality.wanted_graphics() .. " " .. table.concat(quality.graphics_choices(), ",")
  if now ~= self.told then
    self.told = now
    find("Text").text = now
    print("choice: " .. now)
  end
  if input.key_pressed("g") then quality.set_graphics("webgl") end
  if input.key_pressed("p") then quality.set_graphics("webgpu") end
  if input.key_pressed("r") then restart() end
end
return Choice
`,
};

// As crates/real_runtime/src/pack.rs writes it, without compressing anything.
function pack(files) {
  const number = (value) => { const bytes = Buffer.alloc(4); bytes.writeUInt32LE(value); return bytes; };
  const long = (value) => { const bytes = Buffer.alloc(8); bytes.writeBigUInt64LE(BigInt(value)); return bytes; };
  const list = Object.entries(files).map(([name, text]) => [Buffer.from(name), Buffer.from(text)]);
  const whole = Buffer.concat([
    Buffer.from("REALPACK"), number(2), number(list.length),
    ...list.flatMap(([, bytes]) => [Buffer.from([0]), long(bytes.length), long(bytes.length), bytes]),
    number(list.length),
    ...list.flatMap(([name], index) => [Buffer.from([0]), number(name.length), name, number(index)]),
  ]);
  return Buffer.concat([whole, number(crc32(whole))]);
}

const files = { "game.js": readFileSync(join(player, "game.js")), "game_bg.wasm": readFileSync(join(player, "game_bg.wasm")), "game.pack": pack(project) };
const sizes = Object.fromEntries(["game_bg.wasm", "game.pack"].map((name) => [name, files[name].length]));
const fill = { title: "Choice", home_screen: "", opens_full: "false", full_screen: "false", version: "1", sizes: JSON.stringify(sizes) };
files["index.html"] = Object.entries(fill).reduce((page, [name, value]) => page.replaceAll(`{${name}}`, value), readFileSync(join(root, "crates/real_editor/src/web_page.html"), "utf8"));
const server = createServer(({ url }, response) => {
  const name = new URL(url, "http://localhost").pathname.slice(1) || "index.html";
  if (files[name]) response.writeHead(200, { "content-type": types[extname(name)] ?? "application/octet-stream" }).end(files[name]);
  else response.writeHead(name === "icon.png" ? 204 : 404).end();
}).listen(port, "127.0.0.1");

const bad = await inChrome({ port: 9463, name: "choice", size, pictures }, async ({ send, run, look, problems }) => {
  // Keeps what the game prints, also across a new start of the page.
  const listen = `globalThis.said = []; for (const kind of ["log", "info"]) { const real = console[kind]; console[kind] = (...all) => { const text = all.join(" "); const at = text.indexOf("choice: "); if (at >= 0) said.push(text.slice(at + 8).split(/[\\n%]/)[0].trim()); real(...all); }; }`;
  await send("Page.addScriptToEvaluateOnNewDocument", { source: listen });
  const open = () => send("Page.navigate", { url: `http://localhost:${port}/?${Math.random()}` });
  const says = async (what, wanted) => {
    let last;
    for (let tries = 0; tries < 80; tries++) {
      last = await run("globalThis.said?.at(-1)");
      if (last === wanted) return console.log(`good  ${what}: ${last}`);
      await wait(250);
    }
    problems.add(`${what}: ${last} instead of ${wanted}`);
  };
  const press = async (letter) => {
    const key = { key: letter.toLowerCase(), code: `Key${letter}`, windowsVirtualKeyCode: letter.charCodeAt(0) };
    await send("Input.dispatchKeyEvent", { type: "keyDown", ...key });
    await wait(150);
    await send("Input.dispatchKeyEvent", { type: "keyUp", ...key });
    await wait(150);
  };
  const both = "webgpu,webgl";
  await open();
  await says("at first", `webgpu webgpu ${both}`);
  // The start screen of the engine lies above the game for a moment.
  await wait(START_SCREEN);
  await look("webgpu");
  await press("G");
  await says("WebGL chosen, it still runs with WebGPU", `webgpu webgl ${both}`);
  await press("R");
  await says("after a restart", `webgl webgl ${both}`);
  await wait(START_SCREEN);
  await look("webgl");
  await open();
  await says("opened again", `webgl webgl ${both}`);
  await press("P");
  await press("R");
  await says("back to WebGPU", `webgpu webgpu ${both}`);
  return "the choice counts";
});
server.close();
process.exit(bad ? 1 : 0);
