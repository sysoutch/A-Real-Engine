// A Chrome of its own for the checks in this folder: without a window, as sharp
// as a phone, and gone afterwards.
import { spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

// Complaints that say nothing about the game: a page may only catch the mouse
// after a click, and never without a window.
const harmless = ["powerPreference", "pointer lock"];
const program = process.env.CHROME ?? "C:/Program Files/Google/Chrome/Application/chrome.exe";
export const wait = (ms) => new Promise((done) => setTimeout(done, ms));

// Only one game runs at a time on a computer, also when several people or
// assistants check at once: who has a game open holds this file.
const turn = join(tmpdir(), "real-check.turn");
const isOver = () => {
  try {
    const owner = Number(readFileSync(turn, "utf8"));
    // The number is written right after the file is made.
    if (!owner) return Date.now() - statSync(turn).mtimeMs > 5000;
    process.kill(owner, 0);
    return false;
  } catch (error) {
    return error.code === "ESRCH";
  }
};
async function myTurn() {
  for (let tries = 0; ; tries++) {
    try {
      return writeFileSync(turn, String(process.pid), { flag: "wx" });
    } catch { /* Somebody else has it. */ }
    if (isOver()) rmSync(turn, { force: true });
    else if (tries === 0) console.log("waiting for another game to close");
    await wait(300);
  }
}

/// Runs `visit` with a page of `size`, and returns what went wrong.
/// `phone` is for fingers instead of a mouse.
export async function inChrome({ port, name, size: [width, height], phone = false, pictures }, visit) {
  if (pictures) mkdirSync(pictures, { recursive: true });
  await myTurn();
  const profile = mkdtempSync(join(tmpdir(), "real-check-"));
  const scale = phone ? 2 : 1;
  const chrome = spawn(program, ["--headless=new", `--remote-debugging-port=${port}`, `--user-data-dir=${profile}`, "--no-first-run", "--enable-gpu", `--force-device-scale-factor=${scale}`, "about:blank"], { stdio: "ignore" });
  const problems = new Set();
  const complain = (text) => harmless.some((known) => text.includes(known)) || problems.add(text);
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
      else if (method === "Log.entryAdded" && ["error", "warning"].includes(params.entry.level)) complain(params.entry.text);
      else if (method === "Runtime.exceptionThrown") complain(params.exceptionDetails.exception?.description ?? "an exception");
      else if (method === "Runtime.consoleAPICalled" && params.type === "error") complain(params.args.map((part) => part.value ?? part.description).join(" "));
    };
    const send = (method, params = {}) => new Promise((done) => {
      waiting.set(++count, done);
      socket.send(JSON.stringify({ id: count, method, params }));
    });
    const run = async (expression) => (await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true })).result?.value;
    // How bright the brightest spot in the middle of the picture is.
    const look = async (part) => {
      const clip = { x: width / 4, y: height / 20, width: width / 2, height: height * 0.6, scale: 1 };
      const { data } = await send("Page.captureScreenshot", { clip });
      if (pictures) writeFileSync(join(pictures, `${name}-${part}.png`), Buffer.from((await send("Page.captureScreenshot")).data, "base64"));
      return run(`(async () => { const i = new Image(); i.src = "data:image/png;base64,${data}"; await i.decode(); const c = new OffscreenCanvas(40, 22).getContext("2d"); c.drawImage(i, 0, 0, 40, 22); return Math.max(...c.getImageData(0, 0, 40, 22).data.filter((_, n) => n % 4 !== 3)); })()`);
    };
    await Promise.all([send("Runtime.enable"), send("Log.enable"), send("Page.enable")]);
    // The sharp screen is set when Chrome starts. Set here, the canvas would
    // not hear of it, and fingers would miss the buttons of a game.
    await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 0, mobile: phone });
    if (phone) await send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 5 });
    const said = await visit({ send, run, look, problems });
    console.log(`${problems.size ? "BAD " : "good"} ${name}: ${said}`);
  } catch (error) {
    problems.add(error.message);
    console.log(`BAD  ${name}`);
  } finally {
    chrome.kill();
    // Its helpers end a little later and hold files until then.
    for (let tries = 0; tries < 20 && existsSync(profile); tries++) {
      await wait(500);
      try { rmSync(profile, { recursive: true, force: true }); } catch { /* Chrome still holds it */ }
    }
    rmSync(turn, { force: true });
  }
  for (const problem of [...problems].slice(0, 3)) console.log(`     ${problem.slice(0, 500)}`);
  return problems.size;
}
