// What scripts for pages expect of a browser: a window, a document with one
// canvas, events, timers and pictures in memory. The engine only listens while
// it runs a script, so whatever needs it waits for the next `frame`.

import { canvasOf, colors, FontFace, fonts, ImageData, Path2D, sheet } from "./canvas.js";
import { connections } from "./wires.js";
import { sounds } from "./sounds.js";
import { around, PageEvent, Query, Target } from "./events.js";
import { memoryAddresses, workers } from "./workers.js";
export { colors, ImageData, PageEvent };

const now = { time: 0, began: Date.now(), cores: 8, width: 1280, height: 720, scale: 1, touch: false, locked: false };
const run = (owner, self, listener, ...values) => $engine.run(owner, self, listener, ...values);

const hinted = new Set();
/** Says something once. */
export function hint(text) {
  if (hinted.has(text)) return;
  hinted.add(text);
  console.warn(text);
}

// -------------------------------------------------------------------- events

/** Events that a page makes itself only reach further when it says so. */
class OwnEvent extends PageEvent {
  constructor(type, values) {
    super(type, { bubbles: false, cancelable: false, ...values });
    this.isTrusted = false;
  }
}
class CustomEvent extends OwnEvent {
  constructor(type, values) { super(type, { detail: null, ...values }); }
}
class KeyboardEvent extends OwnEvent {
  constructor(type, values) {
    super(type, { code: "", key: "", keyCode: 0, repeat: false, location: 0, shiftKey: false, ctrlKey: false, altKey: false, metaKey: false, ...values });
  }
}
class MouseEvent extends OwnEvent {
  constructor(type, values = {}) {
    const { clientX: x = 0, clientY: y = 0 } = values;
    super(type, {
      clientX: x, clientY: y, pageX: x, pageY: y, offsetX: x, offsetY: y, screenX: x, screenY: y, movementX: 0, movementY: 0,
      button: 0, buttons: 0, detail: 0, shiftKey: false, ctrlKey: false, altKey: false, metaKey: false, ...values,
    });
  }
}
class PointerEvent extends MouseEvent {
  constructor(type, values) {
    super(type, { pointerId: 0, pointerType: "", isPrimary: false, pressure: 0, width: 1, height: 1, ...values });
  }
}
class WheelEvent extends MouseEvent {
  constructor(type, values) { super(type, { deltaX: 0, deltaY: 0, deltaZ: 0, deltaMode: 0, ...values }); }
}

function pathOf(target) {
  const path = [];
  for (let one = target; one; one = one.parentNode) path.push(one);
  if (target instanceof Element && !path.includes(document)) path.push(document);
  if (target !== window) path.push(window);
  return path;
}

around.time = () => now.time;
around.path = pathOf;

// ------------------------------------------------------------------ elements

const styles = () => new Proxy({
  setProperty(name, value) { this[name] = value; },
  getPropertyValue(name) { return this[name] ?? ""; },
  removeProperty(name) { delete this[name]; },
}, { get: (all, name) => all[name] ?? "" });

/** The classes of an element. Pages ask for them all the time, and they rarely change. */
function namesOf(element) {
  const { className } = element;
  if (element._namesFrom !== className) {
    element._namesFrom = className;
    element._names = className.split(/\s+/).filter(Boolean);
  }
  return element._names;
}

// The animations of elements that are going on.
const moving = new Set();

/**
 * What `element.animate()` answers. Elements are not shown, so nothing moves, but pages remove things or go on once an
 * animation is over, and that comes at its time.
 */
class Animation extends Target {
  constructor(target, options) {
    super();
    this._owner = $engine.owner();
    const { duration = 0, delay = 0, endDelay = 0, iterations = 1 } = typeof options === "number" ? { duration: options } : options ?? {};
    const lasts = Number(duration) || 0;
    this.effect = { target };
    this._lasts = this._left = delay + (lasts ? lasts * iterations : 0) + endDelay;
    this._renew();
    this.play();
  }
  _gone() { return now.time - this._from; }
  _renew() {
    this.finished = new Promise((done, failed) => Object.assign(this, { _done: done, _failed: failed }));
    // Pages that do not wait for it need not hear of one that was called off.
    this.finished.catch(() => {});
  }
  _stop(state) {
    if (this._timer) names.clearTimeout(this._timer);
    this._timer = 0;
    this.playState = state;
    moving.delete(this);
  }
  play() {
    if (this.playState === "running") return;
    if (this.playState === "finished" || this.playState === "idle") this._renew();
    this.playState = "running";
    this._from = now.time;
    moving.add(this);
    if (this._left !== Infinity) this._timer = names.setTimeout(() => this.finish(), this._left);
  }
  pause() {
    if (this.playState !== "running") return;
    this._left = Math.max(0, this._left - this._gone());
    this._stop("paused");
  }
  finish() {
    if (this.playState === "finished") return;
    this._stop("finished");
    this._left = this._lasts;
    this._done(this);
    this.dispatchEvent(new PageEvent("finish", { bubbles: false }));
  }
  cancel() {
    if (this.playState === "idle" || this.playState === "finished") return this._stop("idle");
    this._stop("idle");
    this._left = this._lasts;
    this._failed(new Error("the animation was called off"));
    this.dispatchEvent(new PageEvent("cancel", { bubbles: false }));
  }
  reverse() { this.play(); }
  updatePlaybackRate() {}
  commitStyles() {}
}

class Element extends Target {
  constructor(name = "div") {
    super();
    this.tagName = this.nodeName = name.toUpperCase();
    this.nodeType = 1;
    this.id = "";
    this.className = "";
    this.style = styles();
    this.dataset = {};
    this.parentNode = null;
    this.attributes = {};
    this.value = "";
    this._inside = [];
    this._text = this._html = "";
    this._owner = $engine.owner();
  }
  get children() {
    // Only built when somebody looks: most pages write HTML and never read it again.
    if (this._waiting) {
      this._waiting = false;
      build(this, this._html);
    }
    return this._inside;
  }
  set children(all) { this._inside = all; }
  get ownerDocument() { return document; }
  get parentElement() { return this.parentNode; }
  get childNodes() { return this.children; }
  get firstChild() { return this.children[0] ?? null; }
  get lastChild() { return this.children.at(-1) ?? null; }
  get firstElementChild() { return this.firstChild; }
  get lastElementChild() { return this.lastChild; }
  get childElementCount() { return this.children.length; }
  get isConnected() { return pathOf(this).includes(document); }
  get clientWidth() { return now.width; }
  get clientHeight() { return now.height; }
  get offsetWidth() { return now.width; }
  get offsetHeight() { return now.height; }
  get offsetLeft() { return 0; }
  get offsetTop() { return 0; }
  get textContent() { return this.children.reduce((text, child) => text + child.textContent, this._text); }
  set textContent(text) { this._write(text); }
  get innerText() { return this.textContent; }
  set innerText(text) { this._write(text); }
  get innerHTML() { return this._html || this._text; }
  set innerHTML(text) {
    this._write(text);
    if (!this._text.includes("<")) this._text = plain(this._text);
    else {
      this._html = this._text;
      this._text = "";
      this._waiting = true;
    }
  }
  _write(text) {
    this._waiting = false;
    this._html = "";
    for (const child of this._inside) child.parentNode = null;
    this._inside = [];
    this._text = String(text);
    if (this._text.trim() && !["STYLE", "SCRIPT", "TITLE"].includes(this.tagName)) {
      hint("text of a page is not shown. Make an interface with the engine for it");
    }
  }
  get classList() {
    const names = () => [...namesOf(this)];
    const set = (all) => void (this.className = [...new Set(all)].join(" "));
    return {
      add: (...more) => set([...names(), ...more]),
      remove: (...less) => set(names().filter((name) => !less.includes(name))),
      contains: (name) => namesOf(this).includes(name),
      toggle: (name, on = !namesOf(this).includes(name)) => {
        set(on ? [...names(), name] : names().filter((other) => other !== name));
        return on;
      },
    };
  }
  appendChild(child) {
    this.append(child);
    return child;
  }
  append(...all) {
    for (const child of all) {
      if (!(child instanceof Element)) continue;
      child.remove();
      child.parentNode = this;
      this.children.push(child);
    }
  }
  prepend(...all) { this._insert(0, all); }
  insertBefore(child, other) {
    if (other) other.before(child);
    else this.append(child);
    return child;
  }
  before(...all) { this.parentNode?._insert(this._place(), all); }
  after(...all) { this.parentNode?._insert(this._place() + 1, all); }
  _place() { return this.parentNode.children.indexOf(this); }
  /** Puts elements before the one that is at `place` now. */
  _insert(place, all) {
    const next = this.children[place], made = all.filter((one) => one instanceof Element && one !== next);
    for (const one of made) one.remove();
    for (const one of made) one.parentNode = this;
    this.children.splice(next ? this.children.indexOf(next) : this.children.length, 0, ...made);
  }
  get previousElementSibling() { return (this.parentNode && this.parentNode.children?.[this._place() - 1]) ?? null; }
  get nextElementSibling() { return (this.parentNode && this.parentNode.children?.[this._place() + 1]) ?? null; }
  replaceChildren(...all) {
    [...this.children].forEach((child) => child.remove());
    this.append(...all);
  }
  removeChild(child) {
    child.remove();
    return child;
  }
  remove() {
    const { parentNode } = this;
    if (!parentNode) return;
    parentNode.children = parentNode.children.filter((child) => child !== this);
    this.parentNode = null;
  }
  contains(other) { return pathOf(other).includes(this); }
  setAttribute(name, value) {
    this.attributes[name] = String(value);
    if (name === "id" || name === "src") this[name] = value;
    if (name === "class") this.className = value;
    if (name.startsWith("data-")) this.dataset[camel(name.slice(5))] = this.attributes[name];
  }
  getAttribute(name) { return this.attributes[name] ?? null; }
  hasAttribute(name) { return name in this.attributes; }
  removeAttribute(name) { delete this.attributes[name]; }
  querySelector(wanted) { return search(this, wanted)[0] ?? null; }
  querySelectorAll(wanted) { return search(this, wanted); }
  matches(wanted) { return fitting(wanted)(this); }
  closest(wanted) { return pathOf(this).find((one) => one.matches?.(wanted)) ?? null; }
  getBoundingClientRect() {
    const { width, height } = now;
    return { x: 0, y: 0, left: 0, top: 0, right: width, bottom: height, width, height };
  }
  getClientRects() { return [this.getBoundingClientRect()]; }
  animate(steps, options) { return new Animation(this, options); }
  getAnimations() { return [...moving].filter(({ effect }) => effect.target === this); }
  getRootNode() { return document; }
  focus() { document.activeElement = this; }
  blur() { document.activeElement = document.body; }
  click() { this.dispatchEvent(new OwnEvent("click", { bubbles: true, cancelable: true, clientX: 0, clientY: 0, button: 0 })); }
  setPointerCapture() {}
  releasePointerCapture() {}
  hasPointerCapture() { return false; }
  requestFullscreen() {
    full.wanted = this;
    full.owner = $engine.owner();
    return Promise.resolve();
  }
  requestPointerLock() {
    lock.wanted = this;
    lock.owner = $engine.owner();
    return Promise.resolve();
  }
}

const camel = (name) => name.replace(/-(\w)/g, (_, letter) => letter.toUpperCase());

// ------------------------------------------------------------------ HTML

const SIGNS = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'", nbsp: "\u00a0" };
/** Text of HTML with its signs, such as &amp;, as they are read. */
const plain = (text) => text.replace(/&(?:#(\d+)|#x([\da-f]+)|(\w+));/gi, (whole, number, hex, name) => {
  const code = number ? Number(number) : hex ? parseInt(hex, 16) : null;
  if (code !== null) return code <= 0x10ffff ? String.fromCodePoint(code) : whole;
  return SIGNS[name] ?? whole;
});
// These have nothing inside, so nothing closes them.
const CLOSED = new Set(["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"]);
const TAGS = /<!--[^]*?-->|<\/([a-z][\w:-]*)\s*>|<([a-z][\w:-]*)((?:"[^"]*"|'[^']*'|[^>"'])*)>/gi;
const ATTRIBUTES = /([^\s=/"']+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"']+)))?/g;

/** Makes the elements of a text of HTML inside of `root`. Text belongs to the element around it and is no node of its own. */
function build(root, html) {
  let inside = root, from = 0;
  const say = (text) => { inside._text += plain(text); };
  for (const tag of html.matchAll(TAGS)) {
    say(html.slice(from, tag.index));
    from = tag.index + tag[0].length;
    const [, closes, opens, about] = tag;
    if (closes) {
      let one = inside;
      while (one !== root && one.tagName !== closes.toUpperCase()) one = one.parentNode;
      // One that was never opened closes nothing.
      if (one !== root) inside = one.parentNode;
    } else if (opens) {
      const made = document.createElement(opens);
      for (const [, name, ...values] of about.matchAll(ATTRIBUTES)) {
        const value = plain(values.find((one) => one !== undefined) ?? "");
        made.setAttribute(name, value);
        if (name === "style") {
          for (const rule of value.split(";").filter((rule) => rule.includes(":"))) {
            const at = rule.indexOf(":"), key = rule.slice(0, at).trim();
            made.style[key.startsWith("--") ? key : camel(key)] = rule.slice(at + 1).trim();
          }
        } else if (name === "hidden" || name === "disabled" || name === "checked") made[name] = true;
        else if (name === "value" || name === "type") made[name] = value;
        else if ((name === "width" || name === "height") && opens.toLowerCase() === "canvas") made[name] = Number(value);
      }
      made.parentNode = inside;
      inside._inside.push(made);
      if (!CLOSED.has(opens.toLowerCase()) && !about.endsWith("/")) inside = made;
    }
  }
  say(html.slice(from));
}

/** Tells whether something is what a page looks for. */
function fitting(wanted) {
  const parts = String(wanted).split(",").map((part) => part.trim().split(/\s+/).at(-1));
  return (one) => parts.some((part) => {
    if (part[0] === "#") return one.id === part.slice(1);
    if (part[0] === ".") return namesOf(one).includes(part.slice(1));
    return one.tagName === part.toUpperCase();
  });
}

function search(root, wanted) {
  const found = [];
  const fits = fitting(wanted);
  const look = (one) => one.children.forEach((child) => {
    if (fits(child)) found.push(child);
    look(child);
  });
  look(root);
  return found;
}

// ------------------------------------------------------------------ pictures

const { Canvas, bitmap, COPY } = canvasOf(Element, (run) => later(run));
export { Canvas };

/** Pictures from files of the project that are on their way. */
const loads = [];
/** Asks for a file until it is there, or is missing for good. */
export function wait(command, done, failed) {
  loads.push({ command, done, failed, owner: $engine.owner() });
}

export class Img extends Element {
  constructor(width = 0, height = 0) {
    super("img");
    Object.assign(this, { width, height, naturalWidth: 0, naturalHeight: 0, complete: false, file: null });
  }
  get src() { return this._src ?? ""; }
  set src(address) {
    this._src = String(address);
    if (this._src.startsWith(COPY)) {
      this._number = sheet(Number(this._src.slice(COPY.length)), this);
      later(() => {
        this.complete = true;
        this.dispatchEvent(new PageEvent("load", { bubbles: false }));
      });
      return;
    }
    wait(["image", { file: this._src }], (about) => {
      Object.assign(this, { width: about.width, height: about.height, naturalWidth: about.width, naturalHeight: about.height });
      this.complete = true;
      this.file = about.name;
      this._sheet();
      this.dispatchEvent(new PageEvent("load", { bubbles: false }));
    }, () => {
      const heard = this._all().some((one) => one.type === "error") || this.onerror;
      if (!heard) console.error(`there is no image named \`${this._src}\` in the project`);
      this.dispatchEvent(new PageEvent("error", { bubbles: false, message: `there is no image named ${this._src}` }));
    });
  }
  /** Its pixels, for canvases. The engine only hands them over during a frame. */
  _sheet() {
    if (this._number || !this.file) return this._number ?? 0;
    const { picture } = $engine.command("image", { file: this.file, keep: true });
    return (this._number = picture ? sheet(picture, this) : 0);
  }
  decode() {
    return new Promise((done, failed) => {
      if (this.complete) return done();
      this.addEventListener("load", () => done());
      this.addEventListener("error", (event) => failed(new Error(event.message)));
    });
  }
}

class Sound extends Element {
  constructor(src = "") {
    super("audio");
    Object.assign(this, { src, volume: 1, playbackRate: 1, loop: false, currentTime: 0, paused: true });
  }
  play() {
    this.paused = false;
    later(() => playSound(this.src, { volume: this.volume, pitch: this.playbackRate, loop: this.loop }));
    return Promise.resolve();
  }
  pause() {
    this.paused = true;
    if (this.loop) later(() => $engine.api.audio.music(null, { fade: 0.2 }));
  }
  load() {}
  canPlayType(type) { return /ogg|mpeg|mp3|wav|flac/.test(type) ? "probably" : ""; }
}

/** Plays a sound of the project. One that repeats is played as music. */
export function playSound(address, { volume = 1, pitch = 1, loop = false, position } = {}) {
  const name = String(address).replace(/^(?:\.{0,2}\/)+/, "").replace(/[?#].*$/, "");
  const { audio } = $engine.api;
  if (loop) audio.music(name, { volume, loop: true });
  else audio.play(name, position ? { volume, pitch, position } : { volume, pitch });
}

// ---------------------------------------------------------------- the window

let jobs = []; // what needs the engine, for the next frame
export function later(run) { jobs.push({ run, owner: $engine.owner() }); }

let numbers = 0;
const frames = new Map();
const timers = new Map();
const lock = { wanted: null, owner: null, held: false, sent: false };
/** The same for the whole screen. */
const full = { wanted: null, owner: null, held: false };
const observers = new Set();
const buttons = new Set();

// Time stands still within a frame, so that a game does the same each time. Only
// what takes long sees it pass: some pages work until a few milliseconds are over.
const SHORT = 4;
// After a picture that took as long as this, such as one that built a level, the page's time goes on from there as in
// browsers. The engine's own does not jump, and the page's would stand still until that has caught up.
const HANG = 250;
let latest = 0, ahead = 0;
const clock = () => (latest = Math.max(latest, now.time + Math.max(0, Date.now() - now.began - SHORT)));

const performance = { now: clock, timeOrigin: 0, mark() {}, measure() {} };

/** Texts that stay until the next time, in the saves of the game. */
const kept = { all: null, changed: false };
const texts = () => {
  if (kept.all) return kept.all;
  let saved = null;
  try {
    saved = $engine.api.save.read("local_storage");
  } catch {
    // Asked for by a promise. Then it is read with the next frame.
    return {};
  }
  return (kept.all = { ...saved });
};
/** What pages keep texts in. `all` gives the texts, and `changed` hears that one was changed. */
const storage = (all, changed) => new Proxy({
  getItem: (name) => all()[name] ?? null,
  setItem(name, value) {
    all()[name] = String(value);
    changed();
  },
  removeItem(name) {
    delete all()[name];
    changed();
  },
  clear() {
    Object.keys(all()).forEach((name) => delete all()[name]);
    changed();
  },
  key: (at) => Object.keys(all())[at] ?? null,
}, {
  get: (own, name) => (name === "length" ? Object.keys(all()).length : own[name] ?? all()[name]),
  set(own, name, value) {
    own.setItem(name, value);
    return true;
  },
  deleteProperty(own, name) {
    own.removeItem(name);
    return true;
  },
});
// Two windows of one game are two players, so what belongs to a session is never saved.
const session = {};

class Document extends Target {
  // There is no page with elements, so what a script expects is made for it.
  getElementById(id) {
    // Some pages ask for the same ones in each picture.
    const known = this._byId.get(id);
    if (known?.id === id && isOnPage(known)) return known;
    const found = this.querySelector(`#${id}`);
    this._byId.set(id, found);
    return found;
  }
}
Object.defineProperty(Document.prototype, "_byId", { value: new Map() });
function isOnPage(element) {
  let one = element;
  while (one.parentNode) one = one.parentNode;
  return one === document;
}
const document = Object.assign(new Document(), {
  nodeType: 9,
  hidden: false,
  visibilityState: "visible",
  readyState: "complete",
  getAnimations: () => [...moving],
  title: "",
  cookie: "",
  fullscreenElement: null,
  fonts,
  pointerLockElement: null,
  adoptedStyleSheets: [],
  styleSheets: [],
  parentNode: null,
  createElement(name) {
    name = String(name).toLowerCase();
    if (name === "canvas") return new Canvas();
    if (name === "img") return new Img();
    return name === "audio" ? new Sound() : new Element(name);
  },
  createElementNS: (_, name) => document.createElement(name),
  createTextNode: () => new Element("text"),
  createDocumentFragment: () => new Element("fragment"),
  querySelector(wanted) {
    const found = search(document.documentElement, wanted)[0];
    if (found) return found;
    if (wanted === "html") return document.documentElement;
    const made = new Canvas(now.width, now.height);
    if (wanted[0] === "#") made.id = wanted.slice(1);
    if (wanted[0] === ".") made.className = wanted.slice(1);
    document.body.append(made);
    return made;
  },
  querySelectorAll: (wanted) => search(document.documentElement, wanted),
  getElementsByTagName: (name) => search(document.documentElement, name),
  getElementsByClassName: (name) => search(document.documentElement, `.${name}`),
  exitPointerLock() { lock.wanted = null; },
  exitFullscreen() {
    full.wanted = null;
    return Promise.resolve();
  },
  hasFocus: () => true,
});
const window = new Target();
document.documentElement = new Element("html");
document.documentElement.parentNode = document;
document.head = new Element("head");
document.body = new Element("body");
document.documentElement.append(document.head, document.body);
document.activeElement = document.body;
document.defaultView = window;

const timer = (repeats) => (listener, wait = 0, ...values) => {
  if (typeof listener !== "function") return 0;
  timers.set(++numbers, { listener, values, at: now.time + Math.max(0, wait), every: repeats ? Math.max(4, wait) : 0, owner: $engine.owner() });
  return numbers;
};

const wires = connections({ Target, PageEvent, Query });
const sound = sounds({ Target, PageEvent });
const helpers = workers({ later, cores: () => now.cores });

// Browsers have their own.
if (wires.names.URL) Object.assign(wires.names.URL, memoryAddresses);

const names = {
  window,
  self: window,
  document,
  performance,
  localStorage: storage(texts, () => (kept.changed = true)),
  sessionStorage: storage(() => session, () => {}),
  navigator: {
    userAgent: "A Real Engine", platform: "A Real Engine", language: "en", languages: ["en"], onLine: true,
    get hardwareConcurrency() { return now.cores; }, getGamepads: () => [], vibrate: () => false,
    get maxTouchPoints() { return now.touch ? 5 : 0; },
  },
  // There is only one page, so nothing leads back.
  history: {
    state: null, length: 1,
    replaceState(state) { this.state = state; },
    pushState(state) { this.state = state; },
    back() {}, forward() {}, go() {},
  },
  location: { href: "", search: "", hash: "", pathname: "/", host: "", hostname: "", origin: "", protocol: "", reload() {} },
  requestAnimationFrame(listener) {
    frames.set(++numbers, { listener, owner: $engine.owner() });
    return numbers;
  },
  cancelAnimationFrame: (id) => void frames.delete(id),
  setTimeout: timer(false),
  setInterval: timer(true),
  clearTimeout: (id) => void timers.delete(id),
  clearInterval: (id) => void timers.delete(id),
  Image: Img,
  Audio: Sound,
  ImageData, Path2D, FontFace,
  createImageBitmap: (from, ...part) => Promise.resolve(bitmap(from, ...part.filter((one) => typeof one === "number"))),
  Event: OwnEvent, Animation,
  CustomEvent, KeyboardEvent, MouseEvent, PointerEvent, WheelEvent,
  EventTarget: Target, Node: Element, Element, Document,
  HTMLElement: Element,
  HTMLCanvasElement: Canvas,
  OffscreenCanvas: Canvas,
  ResizeObserver: class {
    constructor(listener) { Object.assign(this, { listener, all: new Set(), owner: $engine.owner() }); }
    observe(element) {
      this.all.add(element);
      this.fresh = true;
      observers.add(this);
    }
    unobserve(element) { this.all.delete(element); }
    disconnect() { observers.delete(this); }
  },
  CSS: { escape: (text) => String(text).replace(/[^\w-]/g, "\\$&"), supports: () => false },
  CSSStyleSheet: class {
    cssRules = [];
    insertRule() { return 0; }
    deleteRule() {}
    replaceSync() {}
    replace() { return Promise.resolve(this); }
  },
  // The page changes its elements itself, so nobody else has to tell it.
  MutationObserver: class {
    observe() {}
    disconnect() {}
    takeRecords() { return []; }
  },
  URLSearchParams: Query,
  Option: function (text = "", value = text) {
    return Object.assign(document.createElement("option"), { text, textContent: text, value });
  },
  getComputedStyle: (element) => element.style,
  matchMedia: (query) => ({
    matches: /pointer: *coarse/.test(query) && now.touch, media: query, addEventListener() {}, removeEventListener() {},
    addListener() {},
  }),
  alert: (text) => console.log(text),
  ...wires.names,
  ...sound.names,
  ...helpers,
  addEventListener: (...values) => window.addEventListener(...values),
  removeEventListener: (...values) => window.removeEventListener(...values),
};
Object.assign(window, names, {
  console, Math, scrollX: 0, scrollY: 0, scrollTo() {}, focus() {}, open: () => null,
  screen: { get width() { return now.width; }, get height() { return now.height; }, orientation: { type: "landscape-primary", addEventListener() {} } },
});
// The window's own, not the short names of it.
delete window.addEventListener;
delete window.removeEventListener;
for (const [name, value] of Object.entries({ innerWidth: "width", innerHeight: "height", outerWidth: "width", outerHeight: "height", devicePixelRatio: "scale" })) {
  Object.defineProperty(window, name, { get: () => now[value], enumerable: true, configurable: true });
}

// --------------------------------------------------------------------- input

const signs = {
  Space: " ", Minus: "-_", Equal: "=+", BracketLeft: "[{", BracketRight: "]}", Backslash: "\\|", Semicolon: ";:",
  Quote: "'\"", Comma: ",<", Period: ".>", Slash: "/?", Backquote: "`~",
};
const codes = {
  Backspace: 8, Tab: 9, Enter: 13, Shift: 16, Control: 17, Alt: 18, Escape: 27, " ": 32, PageUp: 33, PageDown: 34, End: 35,
  Home: 36, ArrowLeft: 37, ArrowUp: 38, ArrowRight: 39, ArrowDown: 40, Insert: 45, Delete: 46,
};
const held = new Set();
const modifiers = () => ({
  shiftKey: held.has("ShiftLeft") || held.has("ShiftRight"),
  ctrlKey: held.has("ControlLeft") || held.has("ControlRight"),
  altKey: held.has("AltLeft") || held.has("AltRight"),
  metaKey: held.has("SuperLeft") || held.has("SuperRight"),
});

function press(type, code) {
  const more = modifiers();
  const letter = /^Key(.)$/.exec(code)?.[1];
  const digit = /^(?:Digit|Numpad)(\d)$/.exec(code)?.[1];
  const sign = signs[code];
  const key = letter ? (more.shiftKey ? letter : letter.toLowerCase())
    : digit ?? (sign ? sign[more.shiftKey && sign.length > 1 ? 1 : 0] : code.replace(/(Left|Right)$/, (side) => (code.startsWith("Arrow") ? side : "")));
  const keyCode = letter ? letter.charCodeAt(0) : digit ? 48 + Number(digit) : codes[key] ?? 0;
  const event = new KeyboardEvent(type, { bubbles: true, cancelable: true, code, key, keyCode, which: keyCode, repeat: false, location: 0, ...more });
  event.isTrusted = true;
  (document.activeElement ?? document.body).dispatchEvent(event);
}

/** The canvas that shows the world gets what the player clicks. */
export const shown = { canvas: null };
const place = { x: 0, y: 0 };
let last = { time: -1000, x: 0, y: 0, down: null };

function point(type, values) {
  const target = document.pointerLockElement ?? shown.canvas ?? document.body;
  const { x, y } = values;
  const Kind = type === "wheel" ? WheelEvent : type.startsWith("pointer") || type.includes("click") ? PointerEvent : MouseEvent;
  const event = new Kind(type, {
    bubbles: true, cancelable: true, clientX: x, clientY: y, pointerId: 1, pointerType: "mouse", isPrimary: true,
    detail: 1, ...modifiers(), ...values,
  });
  event.isTrusted = true;
  target.dispatchEvent(event);
  return event;
}

const webButtons = [0, 1, 2]; // left, middle, right, as the engine sends them
const maskOf = (list) => list.reduce((sum, button) => sum | [1, 4, 2][button], 0);

function click(x, y) {
  point("click", { x, y });
  const again = now.time - last.time < 400 && Math.hypot(x - last.x, y - last.y) < 8;
  if (again) point("dblclick", { x, y, detail: 2 });
  last = { ...last, time: again ? -1000 : now.time, x, y };
}

function mouse(input) {
  const { x, y } = input.cursor;
  const mask = maskOf(input.held);
  const moved = input.moved.x !== 0 || input.moved.y !== 0;
  if (moved || x !== place.x || y !== place.y) {
    const values = { x, y, movementX: moved ? input.moved.x : x - place.x, movementY: moved ? input.moved.y : y - place.y, button: -1, buttons: mask };
    Object.assign(place, { x, y });
    point("pointermove", values);
    point("mousemove", { ...values, button: 0 });
  }
  for (const button of webButtons) {
    if (input.pressed.includes(button)) {
      buttons.add(button);
      last.down = [x, y];
      const all = { x, y, button, buttons: mask, pressure: 0.5 };
      point("pointerdown", all);
      point("mousedown", all);
      if (button === 2) point("contextmenu", all);
    }
    if (input.released.includes(button) && buttons.delete(button)) {
      const all = { x, y, button, buttons: mask };
      point("pointerup", all);
      point("mouseup", all);
      if (button === 0) click(x, y);
    }
  }
  if (input.scroll.x !== 0 || input.scroll.y !== 0) {
    point("wheel", { x, y, deltaX: input.scroll.x * -100, deltaY: input.scroll.y * -100, deltaZ: 0, deltaMode: 0 });
  }
}

function fingers(all) {
  const touch = ({ id, at }) => ({ identifier: id, clientX: at.x, clientY: at.y, pageX: at.x, pageY: at.y, screenX: at.x, screenY: at.y, target: shown.canvas });
  const still = all.filter((finger) => !finger.lifted);
  const tell = (type, some) => {
    if (!some.length) return;
    const { x, y } = some[0].at;
    point(type, { x, y, touches: still.map(touch), targetTouches: still.map(touch), changedTouches: some.map(touch), pointerType: "touch" });
  };
  all.forEach((finger, index) => {
    const { at, moved, id } = finger;
    const values = { x: at.x, y: at.y, pointerId: id + 2, pointerType: "touch", isPrimary: index === 0, movementX: moved.x, movementY: moved.y };
    if (finger.began) point("pointerdown", { ...values, buttons: 1, pressure: 0.5 });
    else if (moved.x !== 0 || moved.y !== 0) point("pointermove", { ...values, button: -1, buttons: 1, pressure: 0.5 });
    if (finger.began && index === 0) last.down = [at.x, at.y];
    if (finger.lifted) point("pointerup", values);
  });
  tell("touchstart", all.filter((finger) => finger.began));
  tell("touchmove", still.filter((finger) => !finger.began && (finger.moved.x !== 0 || finger.moved.y !== 0)));
  const lifted = all.filter((finger) => finger.lifted);
  tell("touchend", lifted);
  // As in browsers, a short touch is a click too, for pages that only know that.
  if (lifted.length === 1 && all.length === 1 && last.down) {
    const { x, y } = lifted[0].at;
    if (Math.hypot(x - last.down[0], y - last.down[1]) < 10) {
      for (const type of ["mousemove", "mousedown", "mouseup"]) point(type, { x, y });
      click(x, y);
    }
  }
}

// --------------------------------------------------------------------- frame

function look() {
  const info = $engine.command("window");
  const changed = info.width !== now.width || info.height !== now.height;
  const late = latest - (info.time * 1000 + ahead);
  if (late > HANG) ahead += late;
  Object.assign(now, {
    began: Date.now(), cores: info.cores,
    time: info.time * 1000 + ahead, scale: info.scale, touch: info.touch, locked: info.locked, full: info.full,
    // A window that is not open yet has no size.
    width: info.width || now.width, height: info.height || now.height,
  });
  return changed && info.width > 0;
}

function followLock() {
  const element = document.pointerLockElement;
  // The player took the mouse back, with Escape.
  if (element && lock.held && !now.locked) lock.wanted = null;
  if (element && now.locked) lock.held = true;
  if (lock.wanted === element) return;
  document.pointerLockElement = lock.wanted;
  lock.held = false;
  $engine.command("lock", lock.wanted !== null);
  document.dispatchEvent(new PageEvent("pointerlockchange"));
}

function followFullscreen() {
  const element = document.fullscreenElement;
  // The player left it, with Escape in a browser.
  if (element && full.held && !now.full) full.wanted = null;
  if (element && now.full) full.held = true;
  // F11 or Alt+Enter brought it here. A menu of the page that shows it should know.
  if (!element && now.full && !full.wanted) {
    full.wanted = document.documentElement;
    full.owner = null;
    full.held = true;
  }
  if (full.wanted === element) return;
  document.fullscreenElement = full.wanted;
  if (now.full !== (full.wanted !== null)) {
    full.held = false;
    now.full = full.wanted !== null;
    $engine.command("fullscreen", now.full);
  }
  (full.wanted ?? element).dispatchEvent(new PageEvent("fullscreenchange", { bubbles: true }));
}

function followLoads() {
  for (const load of [...loads]) {
    let about;
    try {
      about = $engine.command(...load.command);
    } catch (problem) {
      about = { state: "missing", problem };
    }
    // Models answer with nothing while they load.
    const { state } = about ?? { state: "loading" };
    if (state === "loading") continue;
    loads.splice(loads.indexOf(load), 1);
    if (state === "missing") run(load.owner, null, load.failed, about.problem);
    else run(load.owner, null, load.done, about);
  }
}

export const page = {
  names,
  /** Called at the start of each frame's pictures, by whoever draws them. */
  draw: null,
  /** Called when the page of a script is gone. */
  leave: null,
  begin() {
    look();
    texts();
  },
  frame() {
    const resized = look();
    if (resized) {
      window.dispatchEvent(new PageEvent("resize"));
    }
    for (const observer of observers) {
      if (!resized && !observer.fresh) continue;
      observer.fresh = false;
      const { width, height } = now;
      const size = [{ inlineSize: width, blockSize: height }];
      const entries = [...observer.all].map((target) => ({ target, contentRect: { x: 0, y: 0, width, height }, contentBoxSize: size, borderBoxSize: size }));
      run(observer.owner, observer, observer.listener, entries, observer);
    }
    followLock();
    followFullscreen();
    const input = $engine.command("input");
    for (const code of input.down) {
      held.add(code);
      // Browsers give the mouse back with Escape and tell the page only that. In a window on a computer nobody else does it.
      if (code === "Escape" && document.pointerLockElement) document.exitPointerLock();
      else press("keydown", code);
    }
    for (const code of input.up) {
      held.delete(code);
      press("keyup", code);
    }
    if (input.fingers.length) fingers(input.fingers);
    else if (!input.touch) mouse(input);
    followLock();
    followFullscreen();
    followLoads();
    wires.frame();
    sound.frame();

    for (const [id, one] of [...timers]) {
      if (one.at > now.time || !timers.has(id)) continue;
      if (one.every) one.at = Math.max(one.at + one.every, now.time);
      else timers.delete(id);
      run(one.owner, window, one.listener, ...one.values);
    }
    const due = [...frames];
    frames.clear();
    for (const [, one] of due) run(one.owner, window, one.listener, now.time);
    const work = jobs;
    jobs = [];
    for (const job of work) run(job.owner, null, job.run);
    sound.flush();
    page.draw?.();
    if (kept.changed) {
      kept.changed = false;
      $engine.api.save.write("local_storage", kept.all);
    }
    clock();
    return loads.length > 0;
  },
  /** Forgets everything of a script. Any object with a script can go while a page runs, which is not `alone` then. */
  drop(owner, alone) {
    for (const list of [frames, timers]) {
      for (const [id, one] of list) if (one.owner === owner) list.delete(id);
    }
    for (const observer of observers) if (observer.owner === owner) observers.delete(observer);
    for (const one of moving) if (one._owner === owner) moving.delete(one);
    jobs = jobs.filter((job) => job.owner !== owner);
    loads.splice(0, loads.length, ...loads.filter((load) => load.owner !== owner));
    const clean = (target) => {
      if (target._listeners) target._listeners = target._listeners.filter((one) => one.owner !== owner);
      target.children?.forEach(clean);
    };
    [window, document, document.documentElement].forEach(clean);
    for (const child of [...document.body.children]) if (child._owner === owner) child.remove();
    if (alone) for (const name of Object.keys(window)) if (/^on[a-z]+$/.test(name)) delete window[name];
    if (lock.owner === owner) lock.wanted = null;
    if (full.owner === owner) full.wanted = null;
    wires.drop(owner);
    sound.drop(owner);
    page.leave?.(owner, alone);
  },
};
