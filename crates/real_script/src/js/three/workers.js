// `new Worker("scripts/paint.js")`: a script of its own that works beside the
// page. In browsers it is one of theirs, which gets the file of the project. On
// computers the engine runs it on a thread, see `worker.rs` and `worker.js`.

import { PageEvent, Target } from "./events.js";
import { hand, tell, wires } from "./wires.js";
import { giveAway, read, write } from "./packets.js";

/** The browser's own, if there is one. */
const Theirs = typeof globalThis.Worker === "function" ? globalThis.Worker : null;
const isAway = (address) => /^(?:https?|data):/i.test(address);

/** Text and bytes of a page that act like a file. */
class Memory {
  constructor(parts = [], { type = "" } = {}) {
    const bytes = [...parts].map((part) => {
      if (part instanceof Memory) return part._bytes;
      if (part instanceof ArrayBuffer) return new Uint8Array(part);
      if (ArrayBuffer.isView(part)) return new Uint8Array(part.buffer, part.byteOffset, part.byteLength);
      return hand.encode(String(part));
    });
    const whole = new Uint8Array(bytes.reduce((sum, part) => sum + part.length, 0));
    let at = 0;
    for (const part of bytes) {
      whole.set(part, at);
      at += part.length;
    }
    Object.defineProperty(this, "_bytes", { value: whole });
    this.type = String(type).toLowerCase();
    this.size = whole.length;
  }
  slice(from, to, type) { return new Memory([this._bytes.slice(from, to)], { type }); }
  text() { return Promise.resolve(hand.decode(this._bytes)); }
  arrayBuffer() { return Promise.resolve(this._bytes.slice().buffer); }
  bytes() { return Promise.resolve(this._bytes.slice()); }
}

const kept = new Map();
let count = 0;
/** For the `URL` of pages where no browser has one. */
export const memoryAddresses = {
  createObjectURL(memory) {
    const address = `blob:page/${++count}`;
    kept.set(address, memory);
    return address;
  },
  revokeObjectURL: (address) => void kept.delete(String(address)),
};

/** The text of a file of the project, and of those that it takes along with `importScripts`. */
function scriptOf(address, user) {
  const files = {};
  const find = (wanted, user) => {
    const found = $engine.command("script", wanted, user);
    if (!found) throw new Error(`there is no script named \`${wanted}\``);
    if (/^\s*(?:import(?:\s+\w|\s*[{*"'])|export\s)|\$(?:import|export|all)\(/m.test(found.text)) {
      throw new Error(`${found.name}: a worker cannot use \`import\` and \`export\`. Take other files along with importScripts("other.js")`);
    }
    for (const [, all] of found.text.matchAll(/\bimportScripts\(([^)]*)\)/g)) {
      for (const [, , name] of all.matchAll(/(["'])(.*?)\1/g)) {
        if (name in files) continue;
        files[name] = "";
        files[name] = find(name, found.name).text;
      }
    }
    return found;
  };
  return { ...find(address, user), files };
}

export function workers({ later, cores }) {
  class Worker extends Target {
    constructor(address, { name = "" } = {}) {
      super();
      const hidden = { _owner: $engine.owner(), _waiting: [], _news: [], _real: null, _id: null, _ended: false };
      for (const [name, value] of Object.entries(hidden)) Object.defineProperty(this, name, { value, writable: true });
      const wanted = String(address);
      const memory = kept.get(wanted);
      if (Theirs && (isAway(wanted) || wanted.startsWith("blob:"))) return void this._begin(() => new Theirs(address, { name }));
      const from = { name, address: wanted.replace(/[?#].*$/, ""), text: memory && hand.decode(memory._bytes) };
      // The engine only hands files over during a frame.
      later(() => this._start(from));
    }
    _start({ name, address, text }) {
      if (this._ended) return;
      let script;
      try {
        if (isAway(address)) throw new Error(`\`${address}\` is not a script of the project`);
        script = text === undefined ? scriptOf(address, this._owner?.file ?? "") : { name: address, text, files: {} };
      } catch (problem) {
        return this._fails(problem.message);
      }
      if (!Theirs) {
        this._id = tell("worker", script.name, script.text, script.files, name, cores());
        wires.set(this._id, { owner: this._owner, hear: (news) => this._hears(news) });
      } else {
        // In the first line, so that all lines keep their numbers.
        const more = Object.keys(script.files).length
          ? `self.importScripts=((files)=>(...names)=>names.forEach((name)=>(0,eval)(files[name])))(${JSON.stringify(script.files)});` : "";
        const file = URL.createObjectURL(new Blob([more, script.text, `\n//# sourceURL=${encodeURI(script.name)}`], { type: "text/javascript" }));
        this._begin(() => new Theirs(file, { name }));
        URL.revokeObjectURL(file);
      }
      for (const [value, options] of this._waiting.splice(0)) this._send(value, options);
    }
    /** One of the browser. The page hears of it in its next frame, when it can use the engine. */
    _begin(make) {
      let real;
      try {
        real = make();
      } catch (problem) {
        return void later(() => this._fails(problem.message));
      }
      this._real = real;
      const key = { toString: () => "worker" };
      const hears = () => {
        for (const news of this._news.splice(0)) $engine.run(this._owner, null, () => this._tells(...news));
      };
      wires.set(key, { owner: this._owner, look: hears, end: () => this.terminate() });
      this._key = key;
      const add = (...news) => {
        this._news.push(news);
        // Nobody draws a hidden page, but its workers go on. Games that host others count on it.
        if (globalThis.document?.hidden) hears();
      };
      real.onmessage = ({ data }) => add("message", { data });
      real.onmessageerror = () => add("messageerror", { data: null });
      real.onerror = (event) => {
        event.preventDefault?.();
        add("error", { message: event.message ?? "this worker could not begin", filename: event.filename ?? "", lineno: event.lineno ?? 0 });
      };
    }
    _tells(type, values) {
      if (this._ended) return;
      const event = new PageEvent(type, { bubbles: false, cancelable: type === "error", ...values });
      const isHeard = this[`on${type}`] || this._all().some((one) => one.type === type);
      if (type === "error" && !isHeard) {
        const { filename, lineno, message } = values;
        console.error(filename ? `${filename}:${lineno}: ${message}` : message);
      }
      this.dispatchEvent(event);
    }
    _fails(message) { this._tells("error", { message, filename: "", lineno: 0 }); }
    _hears(news) {
      if (news.kind === "message") this._tells("message", { data: read(news.text, $engine.pull("wires", "", news.bytes)) });
      else if (news.kind === "error") {
        const [, filename = "", lineno = 0, message = news.why] = /^([^\s:]+):(\d+): ([^]*)$/.exec(news.why) ?? [];
        this._tells("error", { message, filename, lineno: Number(lineno) });
      } else wires.delete(this._id);
    }
    _send(value, options) {
      if (this._real) this._real.postMessage(value, options);
      else if (this._id !== null) tell("send", this._id, value);
    }
    postMessage(value, options) {
      if (this._ended) return;
      if (this._real) return this._real.postMessage(value, options);
      if (Theirs) {
        // As it is now, whatever the page does with it until the worker is there.
        const all = Array.isArray(options) ? options : options?.transfer;
        this._waiting.push([structuredClone(value, all ? { transfer: all } : undefined), undefined]);
        return;
      }
      const packet = write(value);
      giveAway(options);
      if (this._id === null) this._waiting.push([packet]);
      else this._post(packet);
    }
    _post({ text, bytes }) {
      hand.pack(bytes);
      tell("send", this._id, text);
    }
    terminate() {
      if (this._ended) return;
      this._ended = true;
      this._real?.terminate();
      wires.delete(this._key ?? this._id);
      if (this._id !== null) tell("drop", this._id);
    }
  }
  if (!Theirs) Worker.prototype._send = Worker.prototype._post;
  return typeof globalThis.Blob === "undefined" ? { Worker, Blob: Memory } : { Worker };
}
