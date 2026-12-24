// What scripts for pages expect of a browser: a window, a document with one
// canvas, events, timers and pictures in memory. The engine only listens while
// it runs a script, so whatever needs it waits for the next `frame`.

const now = { time: 0, width: 1280, height: 720, scale: 1, touch: false, locked: false };
const run = (owner, self, listener, ...values) => $engine.run(owner, self, listener, ...values);

const hinted = new Set();
/** Says something once. */
export function hint(text) {
  if (hinted.has(text)) return;
  hinted.add(text);
  console.warn(text);
}

// -------------------------------------------------------------------- events

export class PageEvent {
  constructor(type, values = {}) {
    this.type = type;
    this.bubbles = true;
    this.cancelable = true;
    this.defaultPrevented = false;
    this.target = this.currentTarget = null;
    this.timeStamp = now.time;
    Object.assign(this, values);
  }
  preventDefault() { this.defaultPrevented = true; }
  stopPropagation() { this._stopped = true; }
  stopImmediatePropagation() { this._stopped = this._ended = true; }
  composedPath() { return pathOf(this.target); }
  getModifierState(name) { return this[`${name.toLowerCase()}Key`] === true; }
}
/** Events that a page makes itself only reach further when it says so. */
class OwnEvent extends PageEvent {
  constructor(type, values) { super(type, { bubbles: false, cancelable: false, ...values }); }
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

class Target {
  _all() {
    // Not a field, so it does not show up when objects are listed.
    if (!Object.hasOwn(this, "_listeners")) Object.defineProperty(this, "_listeners", { value: [], writable: true });
    return this._listeners;
  }
  addEventListener(type, listener, options) {
    if (!listener) return;
    const all = this._all();
    if (all.some((one) => one.type === type && one.listener === listener)) return;
    all.push({ type, listener, once: options?.once === true, owner: $engine.owner() });
    options?.signal?.addEventListener("abort", () => this.removeEventListener(type, listener));
  }
  removeEventListener(type, listener) {
    this._listeners = this._all().filter((one) => one.type !== type || one.listener !== listener);
  }
  dispatchEvent(event) {
    event.target = this;
    for (const target of event.bubbles ? pathOf(this) : [this]) {
      event.currentTarget = target;
      target._hear(event);
      if (event._stopped) break;
    }
    return !event.defaultPrevented;
  }
  _hear(event) {
    for (const one of [...this._all()]) {
      if (one.type !== event.type || !this._listeners.includes(one)) continue;
      if (one.once) this.removeEventListener(one.type, one.listener);
      if (typeof one.listener === "function") run(one.owner, this, one.listener, event);
      else run(one.owner, one.listener, one.listener.handleEvent, event);
      if (event._ended) return;
    }
    const own = this[`on${event.type}`];
    if (typeof own === "function") run($engine.owner(), this, own, event);
  }
}

function pathOf(target) {
  const path = [];
  for (let one = target; one; one = one.parentNode) path.push(one);
  if (target instanceof Element && !path.includes(document)) path.push(document);
  if (target !== window) path.push(window);
  return path;
}

// ------------------------------------------------------------------ elements

const styles = () => new Proxy({
  setProperty(name, value) { this[name] = value; },
  getPropertyValue(name) { return this[name] ?? ""; },
  removeProperty(name) { delete this[name]; },
}, { get: (all, name) => all[name] ?? "" });

class Element extends Target {
  constructor(name = "div") {
    super();
    this.tagName = this.nodeName = name.toUpperCase();
    this.nodeType = 1;
    this.id = "";
    this.className = "";
    this.style = styles();
    this.dataset = {};
    this.children = [];
    this.parentNode = null;
    this.attributes = {};
    this.value = "";
    this._text = "";
  }
  get ownerDocument() { return document; }
  get parentElement() { return this.parentNode; }
  get childNodes() { return this.children; }
  get firstChild() { return this.children[0] ?? null; }
  get lastChild() { return this.children.at(-1) ?? null; }
  get isConnected() { return pathOf(this).includes(document); }
  get clientWidth() { return now.width; }
  get clientHeight() { return now.height; }
  get offsetWidth() { return now.width; }
  get offsetHeight() { return now.height; }
  get offsetLeft() { return 0; }
  get offsetTop() { return 0; }
  get textContent() { return this._text; }
  set textContent(text) { this._write(text); }
  get innerText() { return this._text; }
  set innerText(text) { this._write(text); }
  get innerHTML() { return this._text; }
  set innerHTML(text) { this._write(text); }
  _write(text) {
    this._text = String(text);
    if (this._text.trim() && !["STYLE", "SCRIPT", "TITLE"].includes(this.tagName)) {
      hint("text of a page is not shown. Make an interface with the engine for it");
    }
  }
  get classList() {
    const names = () => this.className.split(/\s+/).filter(Boolean);
    const set = (all) => void (this.className = [...new Set(all)].join(" "));
    return {
      add: (...more) => set([...names(), ...more]),
      remove: (...less) => set(names().filter((name) => !less.includes(name))),
      contains: (name) => names().includes(name),
      toggle: (name, on = !names().includes(name)) => {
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
  prepend(...all) { this.append(...all); }
  insertBefore(child) { return this.appendChild(child); }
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
  }
  getAttribute(name) { return this.attributes[name] ?? null; }
  hasAttribute(name) { return name in this.attributes; }
  removeAttribute(name) { delete this.attributes[name]; }
  querySelector(wanted) { return search(this, wanted)[0] ?? null; }
  querySelectorAll(wanted) { return search(this, wanted); }
  getBoundingClientRect() {
    const { width, height } = now;
    return { x: 0, y: 0, left: 0, top: 0, right: width, bottom: height, width, height };
  }
  getClientRects() { return [this.getBoundingClientRect()]; }
  getRootNode() { return document; }
  focus() { document.activeElement = this; }
  blur() { document.activeElement = document.body; }
  click() { this.dispatchEvent(new PageEvent("click", { clientX: 0, clientY: 0, button: 0 })); }
  setPointerCapture() {}
  releasePointerCapture() {}
  hasPointerCapture() { return false; }
  requestFullscreen() { return Promise.resolve(); }
  requestPointerLock() {
    lock.wanted = this;
    return Promise.resolve();
  }
}

function search(root, wanted) {
  const found = [];
  const parts = String(wanted).split(",").map((part) => part.trim().split(/\s+/).at(-1));
  const fits = (one) => parts.some((part) => {
    if (part[0] === "#") return one.id === part.slice(1);
    if (part[0] === ".") return one.classList.contains(part.slice(1));
    return one.tagName === part.toUpperCase();
  });
  const look = (one) => one.children.forEach((child) => {
    if (fits(child)) found.push(child);
    look(child);
  });
  look(root);
  return found;
}

// ------------------------------------------------------------------ pictures

export class ImageData {
  constructor(data, width, height) {
    if (typeof data === "number") [data, width, height] = [new Uint8ClampedArray(data * width * 4), data, width];
    this.data = data;
    this.width = width;
    this.height = height ?? data.length / 4 / width;
  }
}

/** "#fc0", "rgb(255, 0, 0)" or "red" as four numbers up to 255. */
function colorOf(style) {
  if (typeof style !== "string") return [0, 0, 0, 255];
  const parts = /^rgba?\(([^)]+)\)/.exec(style.trim());
  if (parts) {
    const all = parts[1].split(/[\s,/]+/).filter(Boolean);
    const part = (text, whole) => (text.endsWith("%") ? (parseFloat(text) / 100) * whole : parseFloat(text));
    return [...all.slice(0, 3).map((text) => part(text, 255)), all[3] === undefined ? 255 : part(all[3], 1) * 255];
  }
  const hex = /^#([0-9a-f]{3,8})$/i.exec(style.trim())?.[1];
  if (hex) {
    const wide = hex.length < 6 ? [...hex].map((digit) => digit + digit).join("") : hex;
    const all = [0, 2, 4, 6].map((at) => parseInt(wide.slice(at, at + 2), 16));
    return [all[0], all[1], all[2], Number.isNaN(all[3]) ? 255 : all[3]];
  }
  if (style === "transparent") return [0, 0, 0, 0];
  const color = colors.read?.(style);
  return color ? [...color, 255] : [0, 0, 0, 255];
}
/** Filled in by the part that knows the names of colors. */
export const colors = { read: null };

class Gradient {
  constructor(share) {
    this.share = share;
    this.stops = [];
  }
  addColorStop(at, color) {
    this.stops.push([at, colorOf(color)]);
    this.stops.sort((a, b) => a[0] - b[0]);
  }
  at(x, y) {
    const t = this.share(x, y);
    const { stops } = this;
    if (!stops.length) return [0, 0, 0, 0];
    const next = stops.findIndex(([at]) => at >= t);
    if (next === 0) return stops[0][1];
    if (next === -1) return stops.at(-1)[1];
    const [[from, a], [to, b]] = [stops[next - 1], stops[next]];
    const part = to > from ? (t - from) / (to - from) : 1;
    return a.map((value, i) => value + (b[i] - value) * part);
  }
}

/** Draws into memory: areas, circles, lines and gradients. No text. */
class Context2D {
  constructor(canvas) {
    this.canvas = canvas;
    Object.assign(this, {
      fillStyle: "#000000", strokeStyle: "#000000", lineWidth: 1, globalAlpha: 1, globalCompositeOperation: "source-over",
      font: "10px sans-serif", textAlign: "start", textBaseline: "alphabetic", lineCap: "butt", lineJoin: "miter",
      imageSmoothingEnabled: true, shadowBlur: 0, shadowColor: "transparent", filter: "none",
    });
    this._matrix = [1, 0, 0, 1, 0, 0];
    this._kept = [];
    this._paths = [];
  }
  save() { this._kept.push([[...this._matrix], { fillStyle: this.fillStyle, strokeStyle: this.strokeStyle, lineWidth: this.lineWidth, globalAlpha: this.globalAlpha }]); }
  restore() {
    const kept = this._kept.pop();
    if (kept) [this._matrix] = kept, Object.assign(this, kept[1]);
  }
  transform(a, b, c, d, e, f) {
    const [p, q, r, s, t, u] = this._matrix;
    this._matrix = [p * a + r * b, q * a + s * b, p * c + r * d, q * c + s * d, p * e + r * f + t, q * e + s * f + u];
  }
  setTransform(...m) { this._matrix = typeof m[0] === "number" ? m : [1, 0, 0, 1, 0, 0]; }
  resetTransform() { this.setTransform(); }
  translate(x, y) { this.transform(1, 0, 0, 1, x, y); }
  scale(x, y) { this.transform(x, 0, 0, y, 0, 0); }
  rotate(angle) { this.transform(Math.cos(angle), Math.sin(angle), -Math.sin(angle), Math.cos(angle), 0, 0); }
  _put(x, y) {
    const [a, b, c, d, e, f] = this._matrix;
    return [a * x + c * y + e, b * x + d * y + f];
  }
  createLinearGradient(x0, y0, x1, y1) {
    const [[a, b], [c, d]] = [this._put(x0, y0), this._put(x1, y1)];
    const long = (c - a) ** 2 + (d - b) ** 2 || 1;
    return new Gradient((x, y) => ((x - a) * (c - a) + (y - b) * (d - b)) / long);
  }
  createRadialGradient(x0, y0, r0, x1, y1, r1) {
    const [[a, b], [c]] = [this._put(x1, y1), this._put(x1 + 1, y1)];
    const wide = Math.abs(c - a) || 1;
    return new Gradient((x, y) => (Math.hypot(x - a, y - b) / wide - r0) / (r1 - r0 || 1));
  }
  createPattern() { return "#808080"; }
  createImageData(width, height) { return new ImageData(width.width ?? width, width.height ?? height); }
  getImageData(x, y, width, height) {
    const part = new ImageData(width, height);
    const { canvas } = this;
    for (let row = 0; row < height; row++) {
      for (let at = 0; at < width; at++) {
        if (x + at < 0 || y + row < 0 || x + at >= canvas.width || y + row >= canvas.height) continue;
        const from = ((y + row) * canvas.width + x + at) * 4;
        part.data.set(canvas.pixels.subarray(from, from + 4), (row * width + at) * 4);
      }
    }
    return part;
  }
  putImageData(image, x, y) {
    const { canvas } = this;
    for (let row = 0; row < image.height; row++) {
      for (let at = 0; at < image.width; at++) {
        if (x + at < 0 || y + row < 0 || x + at >= canvas.width || y + row >= canvas.height) continue;
        const from = (row * image.width + at) * 4;
        canvas.pixels.set(image.data.subarray(from, from + 4), ((y + row) * canvas.width + x + at) * 4);
      }
    }
  }
  /** Mixes one color into one pixel. */
  _dot(at, [r, g, b, a], share) {
    const { pixels } = this.canvas;
    const cover = (a / 255) * share;
    if (cover <= 0) return;
    const under = pixels[at + 3] / 255;
    if (this.globalCompositeOperation === "lighter") {
      pixels[at] += r * cover;
      pixels[at + 1] += g * cover;
      pixels[at + 2] += b * cover;
      pixels[at + 3] += a * share;
      return;
    }
    const all = cover + under * (1 - cover);
    pixels[at] = (r * cover + pixels[at] * under * (1 - cover)) / all;
    pixels[at + 1] = (g * cover + pixels[at + 1] * under * (1 - cover)) / all;
    pixels[at + 2] = (b * cover + pixels[at + 2] * under * (1 - cover)) / all;
    pixels[at + 3] = all * 255;
  }
  /** Fills polygons. Every row is looked at four times, for smooth edges. */
  _area(polygons, style, share = this.globalAlpha) {
    const { width, height } = this.canvas;
    const color = style instanceof Gradient ? null : colorOf(style);
    const edges = [];
    let [top, bottom] = [Infinity, -Infinity];
    for (const points of polygons) {
      for (let i = 0; i < points.length; i++) {
        const [a, b] = [points[i], points[(i + 1) % points.length]];
        [top, bottom] = [Math.min(top, a[1]), Math.max(bottom, a[1])];
        if (a[1] !== b[1]) edges.push(a[1] < b[1] ? [...a, ...b, 1] : [...b, ...a, -1]);
      }
    }
    const cover = new Float32Array(width);
    for (let y = Math.max(0, Math.floor(top)); y < Math.min(height, Math.ceil(bottom)); y++) {
      cover.fill(0);
      let [first, last] = [width, -1];
      for (let part = 0; part < 4; part++) {
        const line = y + (part + 0.5) / 4;
        const hits = [];
        for (const [x0, y0, x1, y1, way] of edges) {
          if (y0 <= line && y1 > line) hits.push([x0 + ((x1 - x0) * (line - y0)) / (y1 - y0), way]);
        }
        hits.sort((a, b) => a[0] - b[0]);
        let inside = 0;
        for (let i = 0; i + 1 < hits.length; i++) {
          inside += hits[i][1];
          if (inside === 0) continue;
          const [from, to] = [Math.max(0, hits[i][0]), Math.min(width, hits[i + 1][0])];
          if (to <= from) continue;
          [first, last] = [Math.min(first, Math.floor(from)), Math.max(last, Math.ceil(to) - 1)];
          for (let x = Math.floor(from); x < to; x++) cover[x] += (Math.min(to, x + 1) - Math.max(from, x)) / 4;
        }
      }
      for (let x = first; x <= last; x++) {
        if (cover[x] > 0) this._dot((y * width + x) * 4, color ?? style.at(x + 0.5, y + 0.5), Math.min(1, cover[x]) * share);
      }
    }
  }
  fillRect(x, y, w, h) {
    const [a, b, c, d] = this._matrix;
    const { canvas } = this;
    const solid = !(this.fillStyle instanceof Gradient) && this.globalAlpha === 1 && b === 0 && c === 0;
    const color = solid ? colorOf(this.fillStyle) : null;
    const [x0, y0] = this._put(x, y);
    const [x1, y1] = [x0 + w * a, y0 + h * d];
    // The usual case is much faster.
    if (color?.[3] === 255 && [x0, y0, x1, y1].every(Number.isInteger) && this.globalCompositeOperation === "source-over") {
      const [left, right] = [Math.max(0, Math.min(x0, x1)), Math.min(canvas.width, Math.max(x0, x1))];
      const one = new Uint8ClampedArray(color);
      const four = new Uint32Array(one.buffer)[0];
      const all = new Uint32Array(canvas.pixels.buffer);
      for (let row = Math.max(0, Math.min(y0, y1)); row < Math.min(canvas.height, Math.max(y0, y1)); row++) {
        if (right > left) all.fill(four, row * canvas.width + left, row * canvas.width + right);
      }
      return;
    }
    this._area([[[x, y], [x + w, y], [x + w, y + h], [x, y + h]].map((p) => this._put(...p))], this.fillStyle);
  }
  clearRect(x, y, w, h) {
    const { canvas } = this;
    for (let row = Math.max(0, Math.floor(y)); row < Math.min(canvas.height, y + h); row++) {
      canvas.pixels.fill(0, (row * canvas.width + Math.max(0, Math.floor(x))) * 4, (row * canvas.width + Math.min(canvas.width, x + w)) * 4);
    }
  }
  strokeRect(x, y, w, h) {
    this.beginPath();
    this.rect(x, y, w, h);
    this.stroke();
  }
  beginPath() { this._paths = []; }
  moveTo(x, y) { this._paths.push([this._put(x, y)]); }
  lineTo(x, y) {
    if (this._paths.length) this._paths.at(-1).push(this._put(x, y));
    else this.moveTo(x, y);
  }
  closePath() {
    const path = this._paths.at(-1);
    if (path) path.closed = true;
  }
  rect(x, y, w, h) {
    this.moveTo(x, y);
    this.lineTo(x + w, y);
    this.lineTo(x + w, y + h);
    this.lineTo(x, y + h);
    this.closePath();
  }
  roundRect(x, y, w, h, r = 0) {
    r = Math.min(Array.isArray(r) ? r[0] : r, w / 2, h / 2);
    this.moveTo(x + r, y);
    for (const [cx, cy, from] of [[x + w - r, y + r, -0.5], [x + w - r, y + h - r, 0], [x + r, y + h - r, 0.5], [x + r, y + r, 1]]) {
      this.arc(cx, cy, r, from * Math.PI, (from + 0.5) * Math.PI);
    }
    this.closePath();
  }
  arc(x, y, r, from, to, back = false) { this.ellipse(x, y, r, r, 0, from, to, back); }
  ellipse(x, y, rx, ry, turn, from, to, back = false) {
    const whole = Math.PI * 2;
    let angle = to - from;
    if (Math.abs(angle) >= whole) angle = back ? -whole : whole;
    else if (back && angle > 0) angle -= whole;
    else if (!back && angle < 0) angle += whole;
    const steps = Math.max(3, Math.ceil((Math.abs(angle) / whole) * Math.max(16, Math.min(96, Math.max(rx, ry) * 2))));
    for (let i = 0; i <= steps; i++) {
      const at = from + (angle * i) / steps;
      const [u, v] = [Math.cos(at) * rx, Math.sin(at) * ry];
      const point = [x + u * Math.cos(turn) - v * Math.sin(turn), y + u * Math.sin(turn) + v * Math.cos(turn)];
      if (i === 0 && !this._paths.length) this.moveTo(...point);
      else this.lineTo(...point);
    }
  }
  quadraticCurveTo(x1, y1, x2, y2) {
    const [x0, y0] = this._here(x1, y1);
    for (let i = 1; i <= 12; i++) {
      const [t, s] = [i / 12, 1 - i / 12];
      this.lineTo(s * s * x0 + 2 * s * t * x1 + t * t * x2, s * s * y0 + 2 * s * t * y1 + t * t * y2);
    }
  }
  bezierCurveTo(x1, y1, x2, y2, x3, y3) {
    const [x0, y0] = this._here(x1, y1);
    for (let i = 1; i <= 16; i++) {
      const [t, s] = [i / 16, 1 - i / 16];
      const mix = (a, b, c, d) => s ** 3 * a + 3 * s * s * t * b + 3 * s * t * t * c + t ** 3 * d;
      this.lineTo(mix(x0, x1, x2, x3), mix(y0, y1, y2, y3));
    }
  }
  /** Where the pen is, before the matrix. */
  _here(x, y) {
    const end = this._paths.at(-1)?.at(-1);
    if (!end) {
      this.moveTo(x, y);
      return [x, y];
    }
    const [a, b, c, d, e, f] = this._matrix;
    const all = a * d - b * c || 1;
    const [u, v] = [end[0] - e, end[1] - f];
    return [(u * d - v * c) / all, (v * a - u * b) / all];
  }
  fill() { this._area(this._paths, this.fillStyle); }
  stroke() {
    const [a, b] = this._matrix;
    const half = Math.max(0.5, (this.lineWidth * Math.hypot(a, b)) / 2);
    const pieces = [];
    for (const path of this._paths) {
      const points = path.closed ? [...path, path[0]] : path;
      for (let i = 0; i + 1 < points.length; i++) {
        const [[x0, y0], [x1, y1]] = [points[i], points[i + 1]];
        const long = Math.hypot(x1 - x0, y1 - y0);
        if (long === 0) continue;
        const [u, v] = [((x1 - x0) / long) * half, ((y1 - y0) / long) * half];
        pieces.push([[x0 + v, y0 - u], [x1 + v, y1 - u], [x1 - v, y1 + u], [x0 - v, y0 + u]]);
        // Round corners, so that pieces meet without a gap.
        if (half > 1) pieces.push([...Array(8).keys()].map((k) => [x1 + Math.cos(k * 0.785) * half, y1 + Math.sin(k * 0.785) * half]));
      }
    }
    // All of them turn the same way, so where two overlap counts once.
    const area = (p) => p.reduce((sum, [x, y], i) => sum + x * p[(i + 1) % p.length][1] - p[(i + 1) % p.length][0] * y, 0);
    this._area(pieces.map((piece) => (area(piece) < 0 ? piece.reverse() : piece)), this.strokeStyle);
  }
  clip() {}
  setLineDash() {}
  drawImage(image, ...at) {
    const from = image instanceof Canvas ? image : null;
    if (!from) return hint("only other canvases can be drawn into a canvas so far, not images from files");
    const [sx, sy, sw, sh, x, y, w, h] = at.length > 4 ? at : [0, 0, from.width, from.height, at[0], at[1], at[2] ?? from.width, at[3] ?? from.height];
    const [left, top] = this._put(x, y);
    const [wide, high] = [w * this._matrix[0], h * this._matrix[3]];
    for (let row = Math.max(0, Math.ceil(top)); row < Math.min(this.canvas.height, top + high); row++) {
      for (let column = Math.max(0, Math.ceil(left)); column < Math.min(this.canvas.width, left + wide); column++) {
        const u = Math.floor(sx + ((column - left) / wide) * sw);
        const v = Math.floor(sy + ((row - top) / high) * sh);
        const pixel = (v * from.width + u) * 4;
        this._dot((row * this.canvas.width + column) * 4, from.pixels.subarray(pixel, pixel + 4), this.globalAlpha);
      }
    }
  }
  measureText(text) { return { width: String(text).length * (parseFloat(/([\d.]+)px/.exec(this.font)?.[1]) || 10) * 0.55 }; }
  fillText() { hint("text is not drawn into canvases yet"); }
  strokeText() { this.fillText(); }
}

export class Canvas extends Element {
  constructor(width = 300, height = 150) {
    super("canvas");
    this._size = [width, height];
    this._pixels = null;
  }
  get width() { return this._size[0]; }
  set width(value) { this._resize(value, this.height); }
  get height() { return this._size[1]; }
  set height(value) { this._resize(this.width, value); }
  _resize(width, height) {
    this._size = [Math.max(0, Math.floor(width)), Math.max(0, Math.floor(height))];
    this._pixels = null;
  }
  /** Only made when somebody draws: the canvas of the page never needs it. */
  get pixels() { return (this._pixels ??= new Uint8ClampedArray(this.width * this.height * 4)); }
  getContext(kind) {
    if (kind !== "2d") return null;
    return (this._context ??= new Context2D(this));
  }
  toDataURL() { return "data:,"; }
}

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
    wait(["image", { file: this._src }], (about) => {
      Object.assign(this, { width: about.width, height: about.height, naturalWidth: about.width, naturalHeight: about.height });
      this.complete = true;
      this.file = about.name;
      this.dispatchEvent(new PageEvent("load", { bubbles: false }));
    }, () => {
      const heard = this._all().some((one) => one.type === "error") || this.onerror;
      if (!heard) console.error(`there is no image named \`${this._src}\` in the project`);
      this.dispatchEvent(new PageEvent("error", { bubbles: false, message: `there is no image named ${this._src}` }));
    });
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
const lock = { wanted: null, held: false, sent: false };
const observers = new Set();
const buttons = new Set();

const performance = { now: () => now.time, timeOrigin: 0, mark() {}, measure() {} };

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
const storage = new Proxy({
  getItem: (name) => texts()[name] ?? null,
  setItem(name, value) {
    texts()[name] = String(value);
    kept.changed = true;
  },
  removeItem(name) {
    delete texts()[name];
    kept.changed = true;
  },
  clear() {
    Object.keys(texts()).forEach((name) => delete texts()[name]);
    kept.changed = true;
  },
  key: (at) => Object.keys(texts())[at] ?? null,
}, {
  get: (own, name) => (name === "length" ? Object.keys(texts()).length : own[name] ?? texts()[name]),
  set(own, name, value) {
    own.setItem(name, value);
    return true;
  },
  deleteProperty(own, name) {
    own.removeItem(name);
    return true;
  },
});

const document = Object.assign(new Target(), {
  nodeType: 9,
  hidden: false,
  visibilityState: "visible",
  readyState: "complete",
  title: "",
  cookie: "",
  fullscreenElement: null,
  pointerLockElement: null,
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
  // There is no page with elements, so what a script expects is made for it.
  getElementById: (id) => document.querySelector(`#${id}`),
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
  exitFullscreen: () => Promise.resolve(),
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

const names = {
  window,
  self: window,
  document,
  performance,
  localStorage: storage,
  sessionStorage: storage,
  navigator: {
    userAgent: "A Real Engine", platform: "A Real Engine", language: "en", languages: ["en"], onLine: true,
    hardwareConcurrency: 4, getGamepads: () => [], vibrate: () => false,
    get maxTouchPoints() { return now.touch ? 5 : 0; },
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
  ImageData,
  Event: OwnEvent,
  CustomEvent, KeyboardEvent, MouseEvent, PointerEvent, WheelEvent,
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
  getComputedStyle: (element) => element.style,
  matchMedia: (query) => ({
    matches: /pointer: *coarse/.test(query) && now.touch, media: query, addEventListener() {}, removeEventListener() {},
    addListener() {},
  }),
  alert: (text) => console.log(text),
  fetch(address) {
    return Promise.reject(new Error(`\`${address}\` cannot be fetched. Use the loaders of three.js, or import a .js file with the data`));
  },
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
  Object.assign(now, {
    time: info.time * 1000, scale: info.scale, touch: info.touch, locked: info.locked,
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
    const input = $engine.command("input");
    for (const code of input.down) {
      held.add(code);
      press("keydown", code);
    }
    for (const code of input.up) {
      held.delete(code);
      press("keyup", code);
    }
    if (input.fingers.length) fingers(input.fingers);
    else if (!input.touch) mouse(input);
    followLock();
    followLoads();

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
    page.draw?.();
    if (kept.changed) {
      kept.changed = false;
      $engine.api.save.write("local_storage", kept.all);
    }
    return loads.length > 0;
  },
  /** Forgets everything of a script. */
  drop(owner) {
    for (const list of [frames, timers]) {
      for (const [id, one] of list) if (one.owner === owner) list.delete(id);
    }
    for (const observer of observers) if (observer.owner === owner) observers.delete(observer);
    jobs = jobs.filter((job) => job.owner !== owner);
    loads.splice(0, loads.length, ...loads.filter((load) => load.owner !== owner));
    const clean = (target) => {
      if (target._listeners) target._listeners = target._listeners.filter((one) => one.owner !== owner);
      target.children?.forEach(clean);
    };
    [window, document, document.documentElement].forEach(clean);
    document.body.replaceChildren();
    for (const name of Object.keys(window)) if (/^on[a-z]+$/.test(name)) delete window[name];
    lock.wanted = null;
    page.leave?.(owner);
  },
};
