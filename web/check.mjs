// Plays the website's games in a Chrome of its own, as a phone with two
// fingers, and fails when a picture is black or the browser complains. The
// compiler for shaders in browsers is stricter than the one on Windows, so run
// this after every change to a shader.
//   node website/tools/serve.mjs, then
//   node web/check.mjs [address] [folder for pictures]
import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const [address = "http://localhost:8090", pictures] = process.argv.slice(2);
const program = process.env.CHROME ?? "C:/Program Files/Google/Chrome/Application/chrome.exe";
const wait = (ms) => new Promise((done) => setTimeout(done, ms));
if (pictures) mkdirSync(pictures, { recursive: true });

async function play(query, port) {
  const profile = mkdtempSync(join(tmpdir(), "real-check-"));
  const chrome = spawn(program, ["--headless=new", `--remote-debugging-port=${port}`, `--user-data-dir=${profile}`, "--no-first-run", "--enable-gpu", "--force-device-scale-factor=2", "about:blank"], { stdio: "ignore" });
  const problems = new Set();
  try {
    let pages = null;
    for (let tries = 0; tries < 60 && !pages; tries++) {
      await wait(200);
      pages = await fetch(`http://127.0.0.1:${port}/json`).then((answer) => answer.json()).catch(() => null);
    }
    const socket = new WebSocket(pages.find((page) => page.type === "page").webSocketDebuggerUrl);
    await new Promise((done) => (socket.onopen = done));
    const waiting = new Map();
    let count = 0;
    socket.onmessage = ({ data }) => {
      const { id, result, method, params } = JSON.parse(data);
      if (id) waiting.get(id)(result ?? {});
      else if (method === "Log.entryAdded" && ["error", "warning"].includes(params.entry.level) && !params.entry.text.includes("powerPreference")) problems.add(params.entry.text);
      else if (method === "Runtime.exceptionThrown") problems.add(params.exceptionDetails.exception?.description ?? "an exception");
      else if (method === "Runtime.consoleAPICalled" && params.type === "error") problems.add(params.args.map((part) => part.value ?? part.description).join(" "));
    };
    const send = (method, params = {}) => new Promise((done) => {
      waiting.set(++count, done);
      socket.send(JSON.stringify({ id: count, method, params }));
    });
    const run = async (expression) => (await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true })).result?.value;
    const touch = (type, ...fingers) => send("Input.dispatchTouchEvent", { type, touchPoints: fingers.map(([x, y, id]) => ({ x, y, id })) });
    // How bright the brightest part of the game is, without the page's buttons.
    const look = async (name) => {
      const clip = { x: 200, y: 20, width: 400, height: 220, scale: 1 };
      const { data } = await send("Page.captureScreenshot", { clip });
      if (pictures) writeFileSync(join(pictures, `${query.replace(/\W+/g, "-")}-${name}.png`), Buffer.from((await send("Page.captureScreenshot")).data, "base64"));
      return run(`(async () => { const i = new Image(); i.src = "data:image/png;base64,${data}"; await i.decode(); const c = new OffscreenCanvas(40, 22).getContext("2d"); c.drawImage(i, 0, 0, 40, 22); return Math.max(...c.getImageData(0, 0, 40, 22).data.filter((_, n) => n % 4 !== 3)); })()`);
    };

    await Promise.all([send("Runtime.enable"), send("Log.enable"), send("Page.enable")]);
    // The sharp screen is set when Chrome starts. Set here, the canvas would
    // not hear of it, and fingers would miss the buttons of a game.
    await send("Emulation.setDeviceMetricsOverride", { width: 812, height: 375, deviceScaleFactor: 0, mobile: true });
    await send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 5 });
    await send("Page.navigate", { url: `${address}/play/?game=${query}` });
    for (let tries = 0; tries < 60 && !(await run(`!!document.querySelector("#touch button")`)); tries++) await wait(500);
    await wait(3000);
    const first = await look("start");
    if (query.startsWith("coin_rush")) {
      // The Play button in the middle.
      await touch("touchStart", [406, 203, 0]);
      await wait(150);
      await touch("touchEnd");
      await wait(1200);
    }
    const [left, right] = await run(`[document.querySelector("#stick") ?? document.querySelector("#touch .right"), document.querySelector("#touch .jump, #touch .place")].map((part) => { const box = part.getBoundingClientRect(); return [box.x + box.width / 2, box.y + box.height / 2]; })`);
    await touch("touchStart", [...left, 0]);
    await touch("touchMove", [left[0], left[1] - 45, 0]);
    await wait(500);
    await touch("touchStart", [left[0], left[1] - 45, 0], [...right, 1]);
    await wait(300);
    const second = await look("play");
    await touch("touchEnd");
    if (first < 60 || second < 60) problems.add(`the picture is black (${first}, ${second})`);
    const speed = await run(`document.querySelector("#speed")?.innerText`);
    console.log(`${problems.size ? "BAD " : "good"} ${query}: ${speed?.replaceAll("\n", ", ")}`);
    for (const problem of [...problems].slice(0, 3)) console.log(`     ${problem.slice(0, 500)}`);
  } catch (error) {
    problems.add(error.message);
    console.log(`BAD  ${query}: ${error.message}`);
  } finally {
    chrome.kill();
    await wait(500);
    try { rmSync(profile, { recursive: true, force: true, maxRetries: 5 }); } catch { /* Chrome may still hold it */ }
  }
  return problems.size;
}

const games = ["landscape", "coin_rush", "platformer"];
const found = await Promise.all(games.flatMap((game) => [game, `${game}&webgl`]).map((query, index) => play(query, 9451 + index)));
process.exit(found.some(Boolean) ? 1 : 0);
