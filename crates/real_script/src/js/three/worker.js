// What a worker finds on computers: messages, timers, canvases and the network,
// but no page. It runs on a thread of its own, see `worker.rs`. Browsers have
// workers themselves, and nothing here is asked.

import { canvasOf, colors, ImageData, Path2D } from "./canvas.js";
import { PageEvent, Query, Target } from "./events.js";
import { Color } from "./math.js";
import { giveAway, read, write } from "./packets.js";
import { connections, hand, tell, wires } from "./wires.js";

/** How often to look for news of connections, in milliseconds. */
const LOOKS = 5;

const begun = Date.now();
const time = () => Date.now() - begun;
const timers = new Map();
let last = 0;
const timer = (repeats) => (listener, wait = 0, ...values) => {
  const pause = Math.max(0, Number(wait) || 0);
  timers.set(++last, { listener, values, at: time() + pause, every: repeats ? Math.max(1, pause) : null });
  return last;
};
const forget = (id) => void timers.delete(id);

colors.read = (name) => {
  const hex = Color.NAMES[name.toLowerCase()];
  return hex === undefined ? null : [(hex >> 16) & 255, (hex >> 8) & 255, hex & 255];
};

/** Its listeners. `onmessage` is a name of the whole worker. */
class Scope extends Target {
  get onmessage() { return globalThis.onmessage; }
}
const scope = new Scope();
const net = connections({ Target, PageEvent, Query });
const { Canvas, bitmap } = canvasOf(Target, (run) => timer(false)(run));

/** Milliseconds until there is something to do again, or null if only a message can bring it. */
export function next() {
  const due = Math.min(...[...timers.values()].map((one) => one.at - time()), wires.size ? LOOKS : Infinity);
  return due === Infinity ? null : Math.max(0, due);
}

export function turn() {
  net.frame();
  const now = time();
  for (const [id, one] of [...timers]) {
    if (one.at > now || !timers.has(id)) continue;
    if (one.every === null) timers.delete(id);
    else one.at = Math.max(one.at + one.every, now);
    $engine.run($engine.owner(), globalThis, one.listener, ...one.values);
  }
}

export function hear(text) {
  const data = read(text, $engine.pull("wires", "inbox", 0));
  scope.dispatchEvent(new PageEvent("message", { bubbles: false, cancelable: false, data }));
  turn();
}

export function begin(file, text, files, name, cores) {
  Object.assign(globalThis, {
    self: globalThis, name, onmessage: null, console: $engine.api.console,
    postMessage(value, options) {
      const packet = write(value);
      giveAway(options);
      hand.pack(packet.bytes);
      tell("post", packet.text);
    },
    close: () => tell("leave"),
    addEventListener: (...all) => scope.addEventListener(...all),
    removeEventListener: (...all) => scope.removeEventListener(...all),
    importScripts: (...names) => names.forEach((name) => {
      if (!(name in files)) throw new Error(`there is no script named \`${name}\`. importScripts needs its name as text, not from a variable`);
      $engine.evaluate(name, files[name]);
    }),
    setTimeout: timer(false), setInterval: timer(true), clearTimeout: forget, clearInterval: forget,
    ImageData, Path2D, OffscreenCanvas: Canvas,
    createImageBitmap: (from, ...part) => Promise.resolve(bitmap(from, ...part.filter((one) => typeof one === "number"))),
    navigator: { userAgent: "A Real Engine", hardwareConcurrency: cores, onLine: true },
    location: { href: file },
    Event: PageEvent, EventTarget: Target, URLSearchParams: Query,
    ...net.names,
  });
  globalThis.performance ??= { now: time };
  $engine.run($engine.owner(), globalThis, () => void $engine.evaluate(file, text));
}
