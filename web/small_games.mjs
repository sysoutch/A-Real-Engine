// Small games for checks, written as text and played by the player for browsers:
// web/build.ps1 -Player makes it, and WEB_PLAYER names the folder of another one.
import { createServer } from "node:http";
import { readFileSync } from "node:fs";
import { dirname, extname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { crc32 } from "node:zlib";

const root = dirname(dirname(fileURLToPath(import.meta.url)));
const player = process.env.WEB_PLAYER ?? join(root, "dist/web_player");
const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };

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

// Serves each project ({ name of a file: its text }) in the folder that it is listed under.
export function serve(port, projects) {
  const files = { "game.js": readFileSync(join(player, "game.js")), "game_bg.wasm": readFileSync(join(player, "game_bg.wasm")) };
  const page = readFileSync(join(root, "crates/real_editor/src/web_page.html"), "utf8");
  for (const [folder, project] of Object.entries(projects)) {
    const packed = pack(project);
    const sizes = { "game_bg.wasm": files["game_bg.wasm"].length, "game.pack": packed.length };
    const fill = { title: "Check", home_screen: "", opens_full: "false", full_screen: "false", version: "1", sizes: JSON.stringify(sizes) };
    files[`${folder}game.pack`] = packed;
    files[`${folder}index.html`] = Object.entries(fill).reduce((page, [name, value]) => page.replaceAll(`{${name}}`, value), page);
  }
  return createServer(({ url }, response) => {
    const path = new URL(url, "http://localhost").pathname.slice(1);
    const name = path === "" || path.endsWith("/") ? `${path}index.html` : path;
    // The program is the same for all.
    const file = files[name] ?? files[name.split("/").at(-1)];
    if (file && !name.endsWith("icon.png")) response.writeHead(200, { "content-type": types[extname(name)] ?? "application/octet-stream" }).end(file);
    else if (/icon\.(png|ico)$/.test(name)) response.writeHead(204).end();
    // A page with nothing on it, into which a check puts its games.
    else if (name === "empty.html") response.writeHead(200, { "content-type": "text/html" }).end("<!DOCTYPE html><body>");
    else {
      console.log(`     the server has no ${name}`);
      response.writeHead(404).end();
    }
  }).listen(port, "127.0.0.1");
}
