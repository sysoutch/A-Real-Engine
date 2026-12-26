// Shows games that were exported for browsers in a Chrome of its own, on a
// computer and on a phone, with WebGPU and with WebGL, and fails when a picture
// is black or the browser complains.
//   node web/check_export.mjs <folder for pictures> <exported folder>...
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { basename, extname, join, normalize } from "node:path";
import { inChrome, wait } from "./chrome.mjs";

const [pictures, ...folders] = process.argv.slice(2);
if (!folders.length) {
  console.error("usage: node web/check_export.mjs <folder for pictures> <exported folder>...");
  process.exit(2);
}
const kinds = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm", ".png": "image/png" };
const server = createServer(async (request, answer) => {
  const [, folder, ...parts] = new URL(request.url, "http://x").pathname.split("/");
  // The address has no ".." left, but Windows also takes "\\" for a folder.
  const file = normalize(parts.join("/").replaceAll("\\", ""));
  const body = await readFile(join(folders[folder] ?? "", file === "." ? "index.html" : file)).catch((error) => console.error(error.message));
  answer.writeHead(body ? 200 : 404, { "Content-Type": kinds[file === "." ? ".html" : extname(file)] ?? "application/octet-stream" });
  answer.end(body);
});
await new Promise((done) => server.listen(0, "127.0.0.1", done));
const address = `http://127.0.0.1:${server.address().port}`;

const show = (folder, phone, webgl, port) => {
  const name = [basename(folders[folder]), phone ? "phone" : "computer", webgl ? "webgl" : "webgpu"].join("-");
  const size = phone ? [812, 375] : [1280, 720];
  return inChrome({ port, name, size, phone, pictures }, async ({ send, run, look, problems }) => {
    const begin = Date.now();
    const { errorText } = await send("Page.navigate", { url: `${address}/${folder}/${webgl ? "?webgl" : ""}` });
    if (errorText) throw new Error(errorText);
    // The page of the game, not the empty one before it or a message of the browser.
    const state = `(() => { const start = document.getElementById("start"); if (!document.querySelector("meta[name=generator]")) return "loading"; return start ? start.querySelector("p")?.textContent ?? "loading" : "ready"; })()`;
    let now = "loading";
    while (now === "loading" && Date.now() - begin < 40000) {
      await wait(250);
      now = (await run(state)) ?? "loading";
    }
    if (now !== "ready") problems.add(`it did not start: ${now}`);
    const seconds = ((Date.now() - begin) / 1000).toFixed(1);
    await wait(2500);
    const light = await look("start");
    for (const type of ["keyDown", "keyUp"]) {
      await send("Input.dispatchKeyEvent", { type, key: "w", code: "KeyW", windowsVirtualKeyCode: 87 });
      await wait(700);
    }
    await look("play");
    if (light < 60) problems.add(`the picture is black (${light})`);
    return `${await run("document.title")}, ready after ${seconds} s, ${await run("navigator.gpu ? 'WebGPU' : 'WebGL'")}`;
  });
};

// Several checks can run at once.
let port = 10000 + (process.pid % 400) * 60;
let bad = 0;
for (const folder of folders.keys()) {
  const tries = [[false, false], [false, true], [true, false], [true, true]];
  const found = await Promise.all(tries.map(([phone, webgl]) => show(folder, phone, webgl, port++)));
  bad += found.filter(Boolean).length;
}
server.close();
process.exit(bad ? 1 : 0);
