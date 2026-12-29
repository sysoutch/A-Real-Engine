// What pages draw into a canvas: areas, lines, text, other pictures, gradients,
// shadows and clips. This part keeps the state that a page sets, and turns every
// drawing into lists of numbers. `canvas.rs` then draws them into its memory.

const [PAINT, PUT] = [20, 21];
/** Pieces of a path, each with its points. */
const [MOVE, LINE, QUAD, CURVE, CLOSE] = [0, 1, 2, 3, 4];
const POINTS = [1, 1, 2, 3, 0];
const [FILL, EVEN_ODD, STROKE, CLIP, CLIP_EVEN_ODD] = [0, 1, 2, 3, 4];
/** In the order of `MODES` in `canvas.rs`. */
const MODES = [
  "source-over", "source-in", "source-out", "source-atop", "destination-over", "destination-in", "destination-out",
  "destination-atop", "lighter", "copy", "xor", "multiply", "screen", "overlay", "darken", "lighten", "color-dodge",
  "color-burn", "hard-light", "soft-light", "difference", "exclusion",
];
const [CAPS, JOINS] = [["butt", "round", "square"], ["miter", "round", "bevel"]];
/** Changes of colors, in the order of `Layer::change`. */
const FILTERS = ["blur", "brightness", "contrast", "saturate", "grayscale", "invert", "hue-rotate", "sepia", "opacity"];
const UPRIGHT = [1, 0, 0, 1, 0, 0];
const none = new Float32Array(0);

const hinted = new Set();
function hint(text) {
  if (hinted.has(text)) return;
  hinted.add(text);
  console.warn(text);
}

const forgotten = new FinalizationRegistry((number) => $engine.canvas("drop", number));
/** Takes care that pixels are gone as soon as nobody has their picture. */
export function sheet(number, holder) {
  forgotten.register(holder, number);
  return number;
}

export class ImageData {
  constructor(data, width, height) {
    if (typeof data === "number") [data, width, height] = [new Uint8ClampedArray(data * width * 4), data, width];
    this.data = data;
    this.width = width;
    this.height = height ?? data.length / 4 / width;
    this.colorSpace = "srgb";
  }
}

// -------------------------------------------------------------------- colors

/** Filled in by the part that knows the names of colors. */
export const colors = { read: null };

/** Numbers of a color with parts such as `hsl(…)`. */
function hue(h, s, l) {
  const part = (n) => {
    const k = (n + h / 30) % 12;
    return l - s * Math.min(l, 1 - l) * Math.max(-1, Math.min(k - 3, 9 - k, 1));
  };
  return [part(0), part(8), part(4)];
}

function readColor(style) {
  const text = style.trim().toLowerCase();
  const parts = /^(rgb|hsl)a?\(([^)]+)\)/.exec(text);
  if (parts) {
    const all = parts[2].split(/[\s,/]+/).filter(Boolean);
    const part = (value, whole) => (value.endsWith("%") ? parseFloat(value) / 100 : parseFloat(value) / whole);
    const share = all[3] === undefined ? 1 : part(all[3], 1);
    if (parts[1] === "rgb") return [...all.slice(0, 3).map((value) => part(value, 255)), share];
    const turn = all[0].endsWith("turn") ? 360 : all[0].endsWith("rad") ? 180 / Math.PI : 1;
    return [...hue((((parseFloat(all[0]) * turn) % 360) + 360) % 360, part(all[1], 100), part(all[2], 100)), share];
  }
  const hex = /^#([0-9a-f]{3,8})$/.exec(text)?.[1];
  if (hex) {
    const wide = hex.length < 6 ? [...hex].map((digit) => digit + digit).join("") : hex;
    const all = [0, 2, 4, 6].map((at) => parseInt(wide.slice(at, at + 2), 16) / 255);
    return [all[0], all[1], all[2], Number.isNaN(all[3]) ? 1 : all[3]];
  }
  if (text === "transparent") return [0, 0, 0, 0];
  const color = colors.read?.(text);
  return color ? [...color.map((value) => value / 255), 1] : null;
}

const readColors = new Map();
/** "#fc0", "rgb(255, 0, 0)" or "red" as four numbers up to 1. */
function colorOf(style) {
  if (typeof style !== "string") return [0, 0, 0, 1];
  let color = readColors.get(style);
  if (!color) {
    if (readColors.size > 4096) readColors.clear();
    color = readColor(style);
    if (!color || color.some(Number.isNaN)) color = [0, 0, 0, 1];
    readColors.set(style, color);
  }
  return color;
}

class Gradient {
  constructor(kind, numbers) { Object.assign(this, { _kind: kind, _numbers: numbers, _stops: [] }); }
  addColorStop(at, color) {
    this._stops.push([at, ...colorOf(color)]);
    this._stops.sort((a, b) => a[0] - b[0]);
    this._all = null;
  }
  _brush() { return [this._kind, (this._all ??= Float32Array.from([...this._numbers, ...this._stops.flat()]))]; }
}

class Pattern {
  constructor(image, ways) { Object.assign(this, { _image: image, _ways: ways, _matrix: UPRIGHT }); }
  setTransform(matrix) { this._matrix = numbersOf(matrix); }
  _brush() {
    const { width, height } = this._image;
    return [4, Float32Array.from([this._image._sheet(), ...this._ways, ...this._matrix, 0, 0, width, height])];
  }
}

function brushOf(style) {
  if (style?._brush) return style._brush();
  return [0, Float32Array.from(colorOf(style))];
}

// --------------------------------------------------------------------- paths

const numbersOf = (matrix) => (matrix ? [matrix.a ?? 1, matrix.b ?? 0, matrix.c ?? 0, matrix.d ?? 1, matrix.e ?? 0, matrix.f ?? 0] : UPRIGHT);

/** Something with a pen. Its points are already moved by its matrix. */
class Pen {
  constructor() {
    this._matrix = UPRIGHT;
    this._path = [];
    this._pen = this._start = null;
    this._closed = false;
  }
  _add(kind, ...points) {
    // After closing, the next piece begins where the last one began.
    if (this._closed && kind !== MOVE) this._path.push(MOVE, ...this._start);
    this._closed = false;
    const [a, b, c, d, e, f] = this._matrix;
    this._path.push(kind);
    for (let i = 0; i < points.length; i += 2) {
      const [x, y] = [points[i], points[i + 1]];
      this._pen = [a * x + c * y + e, b * x + d * y + f];
      this._path.push(...this._pen);
    }
    if (kind === MOVE) this._start = this._pen;
  }
  /** Where the pen is, before the matrix. */
  _here() {
    const [a, b, c, d, e, f] = this._matrix;
    const all = a * d - b * c || 1;
    const [u, v] = [this._pen[0] - e, this._pen[1] - f];
    return [(u * d - v * c) / all, (v * a - u * b) / all];
  }
  moveTo(x, y) { this._add(MOVE, x, y); }
  lineTo(x, y) { this._add(this._pen ? LINE : MOVE, x, y); }
  closePath() {
    if (!this._pen || this._closed) return;
    this._path.push(CLOSE);
    this._pen = this._start;
    this._closed = true;
  }
  quadraticCurveTo(x1, y1, x2, y2) {
    if (!this._pen) this.moveTo(x1, y1);
    this._add(QUAD, x1, y1, x2, y2);
  }
  bezierCurveTo(x1, y1, x2, y2, x3, y3) {
    if (!this._pen) this.moveTo(x1, y1);
    this._add(CURVE, x1, y1, x2, y2, x3, y3);
  }
  rect(x, y, w, h) {
    this.moveTo(x, y);
    this.lineTo(x + w, y);
    this.lineTo(x + w, y + h);
    this.lineTo(x, y + h);
    this.closePath();
  }
  roundRect(x, y, w, h, radii = 0) {
    if (w < 0) [x, w] = [x + w, -w];
    if (h < 0) [y, h] = [y + h, -h];
    const all = (Array.isArray(radii) ? radii : [radii]).map((one) => (typeof one === "object" ? [one.x, one.y] : [one, one]));
    const [a, b = a, c = a, d = b] = all;
    const corners = [a, b, c, d].map(([u, v]) => [Math.max(0, u), Math.max(0, v)]);
    const sides = [corners[0][0] + corners[1][0], corners[3][0] + corners[2][0], corners[0][1] + corners[3][1], corners[1][1] + corners[2][1]];
    const fit = Math.min(1, ...sides.map((side, i) => (side > 0 ? (i < 2 ? w : h) / side : 1)));
    const [tl, tr, br, bl] = corners.map(([u, v]) => [u * fit, v * fit]);
    const quarter = Math.PI / 2;
    this.moveTo(x + tl[0], y);
    this.lineTo(x + w - tr[0], y);
    this.ellipse(x + w - tr[0], y + tr[1], ...tr, 0, -quarter, 0);
    this.lineTo(x + w, y + h - br[1]);
    this.ellipse(x + w - br[0], y + h - br[1], ...br, 0, 0, quarter);
    this.lineTo(x + bl[0], y + h);
    this.ellipse(x + bl[0], y + h - bl[1], ...bl, 0, quarter, 2 * quarter);
    this.lineTo(x, y + tl[1]);
    this.ellipse(x + tl[0], y + tl[1], ...tl, 0, 2 * quarter, 3 * quarter);
    this.closePath();
  }
  arc(x, y, r, from, to, back = false) { this.ellipse(x, y, r, r, 0, from, to, back); }
  ellipse(x, y, rx, ry, turn, from, to, back = false) {
    const whole = Math.PI * 2;
    let angle = to - from;
    if (back ? angle <= -whole : angle >= whole) angle = back ? -whole : whole;
    else {
      angle %= whole;
      if (back && angle > 0) angle -= whole;
      else if (!back && angle < 0) angle += whole;
    }
    const [cos, sin] = [Math.cos(turn), Math.sin(turn)];
    const at = (u, v) => [x + u * rx * cos - v * ry * sin, y + u * rx * sin + v * ry * cos];
    this.lineTo(...at(Math.cos(from), Math.sin(from)));
    if (rx === 0 && ry === 0) return;
    // A curve for every quarter comes close enough to a circle.
    const pieces = Math.ceil(Math.abs(angle) / (Math.PI / 2) - 1e-9);
    const step = angle / pieces;
    const far = (4 / 3) * Math.tan(step / 4);
    for (let i = 0; i < pieces; i++) {
      const [a, b] = [from + step * i, from + step * (i + 1)];
      const [ca, sa, cb, sb] = [Math.cos(a), Math.sin(a), Math.cos(b), Math.sin(b)];
      this._add(CURVE, ...at(ca - far * sa, sa + far * ca), ...at(cb + far * sb, sb - far * cb), ...at(cb, sb));
    }
  }
  arcTo(x1, y1, x2, y2, r) {
    if (!this._pen) this.moveTo(x1, y1);
    const [x0, y0] = this._here();
    const [ax, ay, bx, by] = [x0 - x1, y0 - y1, x2 - x1, y2 - y1];
    const [a, b] = [Math.hypot(ax, ay), Math.hypot(bx, by)];
    const side = ax * by - ay * bx;
    if (!a || !b || !r || Math.abs(side) < 1e-9 * a * b) return this.lineTo(x1, y1);
    const half = Math.acos(Math.max(-1, Math.min(1, (ax * bx + ay * by) / (a * b)))) / 2;
    const [near, far] = [r / Math.tan(half), r / Math.sin(half)];
    const [mx, my] = [ax / a + bx / b, ay / a + by / b];
    const long = Math.hypot(mx, my);
    const [cx, cy] = [x1 + (mx / long) * far, y1 + (my / long) * far];
    const [from, to] = [[ax, ay, a], [bx, by, b]].map(([u, v, l]) => Math.atan2(y1 + (v / l) * near - cy, x1 + (u / l) * near - cx));
    this.arc(cx, cy, r, from, to, side > 0);
  }
}

/** Moves the points of a path. */
function movedBy(path, [a, b, c, d, e, f]) {
  const all = Float32Array.from(path);
  for (let i = 0; i < all.length;) {
    for (let left = POINTS[all[i++]]; left > 0; left--, i += 2) {
      const [x, y] = [all[i], all[i + 1]];
      all[i] = a * x + c * y + e;
      all[i + 1] = b * x + d * y + f;
    }
  }
  return all;
}

/** A path as shapes of only straight lines, to ask what is inside. */
function corners(path) {
  const all = [];
  let pen = [0, 0];
  for (let i = 0; i < path.length;) {
    const kind = path[i++];
    const p = [];
    for (let left = POINTS[kind]; left > 0; left--, i += 2) p.push([path[i], path[i + 1]]);
    if (kind === MOVE) all.push([p[0]]);
    else if (kind === LINE) all.at(-1).push(p[0]);
    else if (kind !== CLOSE) {
      const points = [pen, ...p];
      for (let k = 1; k <= 16; k++) {
        let mix = points;
        while (mix.length > 1) mix = mix.slice(1).map((to, j) => to.map((value, axis) => mix[j][axis] + ((value - mix[j][axis]) * k) / 16));
        all.at(-1).push(mix[0]);
      }
    }
    pen = p.at(-1) ?? all.at(-1)?.[0] ?? pen;
  }
  return all;
}

function isInside(path, x, y, rule) {
  let around = 0;
  for (const shape of corners(path)) {
    shape.forEach(([ax, ay], i) => {
      const [bx, by] = shape[(i + 1) % shape.length];
      if (ay <= y === by <= y || ax + ((y - ay) / (by - ay)) * (bx - ax) <= x) return;
      around += by > ay ? 1 : -1;
    });
  }
  return rule === "evenodd" ? around % 2 !== 0 : around !== 0;
}

export class Path2D extends Pen {
  constructor(from) {
    super();
    if (from instanceof Path2D) this.addPath(from);
    else if (typeof from === "string") this._read(from);
  }
  addPath(path, matrix) {
    for (const number of movedBy(path._path, numbersOf(matrix))) this._path.push(number);
    [this._pen, this._start, this._closed] = [path._pen, path._start, path._closed];
  }
  /** The `d` of an SVG path. */
  _read(text) {
    let [x, y, kind, last] = [0, 0, "", null];
    const parts = text.match(/[a-df-z]|[-+]?(?:\d+\.?\d*|\.\d+)(?:e[-+]?\d+)?/gi) ?? [];
    let at = 0;
    const next = () => parseFloat(parts[at++]);
    // Numbers that say yes or no may stand right before the next one.
    const flag = () => {
      const [first, ...rest] = parts[at];
      if (rest.length) parts[at] = rest.join("");
      else at++;
      return first === "1";
    };
    while (at < parts.length) {
      if (/[a-z]/i.test(parts[at])) kind = parts[at++];
      else if (kind === "M") kind = "L";
      else if (kind === "m") kind = "l";
      else if (!kind || /z/i.test(kind)) return;
      const [ox, oy] = kind === kind.toLowerCase() ? [x, y] : [0, 0];
      const point = () => [next() + ox, next() + oy];
      const mirror = (names) => (last && names.includes(last[0]) ? [2 * x - last[1], 2 * y - last[2]] : [x, y]);
      const name = kind.toUpperCase();
      let bend = null;
      if (name === "Z") {
        this.closePath();
        if (this._pen) [x, y] = this._pen;
      } else if (name === "M" || name === "L") {
        [x, y] = point();
        if (name === "M") this.moveTo(x, y);
        else this.lineTo(x, y);
      } else if (name === "H" || name === "V") {
        if (name === "H") x = next() + ox;
        else y = next() + oy;
        this.lineTo(x, y);
      } else if (name === "C" || name === "S") {
        const first = name === "C" ? point() : mirror("CS");
        bend = point();
        [x, y] = point();
        this.bezierCurveTo(...first, ...bend, x, y);
      } else if (name === "Q" || name === "T") {
        bend = name === "Q" ? point() : mirror("QT");
        [x, y] = point();
        this.quadraticCurveTo(...bend, x, y);
      } else if (name === "A") {
        const [rx, ry, turn] = [Math.abs(next()), Math.abs(next()), (next() * Math.PI) / 180];
        const [large, sweep] = [flag(), flag()];
        const from = [x, y];
        [x, y] = point();
        this._bow(from, [x, y], rx, ry, turn, large, sweep);
      } else return;
      last = bend && [name, ...bend];
    }
  }
  /** A part of an ellipse between two points, as SVG describes it. */
  _bow([x0, y0], [x1, y1], rx, ry, turn, large, sweep) {
    if (!rx || !ry) return this.lineTo(x1, y1);
    const [cos, sin] = [Math.cos(turn), Math.sin(turn)];
    const [dx, dy] = [(x0 - x1) / 2, (y0 - y1) / 2];
    const [u, v] = [cos * dx + sin * dy, cos * dy - sin * dx];
    const grow = Math.sqrt(Math.max(1, (u / rx) ** 2 + (v / ry) ** 2));
    [rx, ry] = [rx * grow, ry * grow];
    const away = (rx * v) ** 2 + (ry * u) ** 2;
    const far = (large === sweep ? -1 : 1) * Math.sqrt(Math.max(0, ((rx * ry) ** 2 - away) / (away || 1)));
    const [cu, cv] = [(far * rx * v) / ry, (-far * ry * u) / rx];
    const [from, to] = [Math.atan2((v - cv) / ry, (u - cu) / rx), Math.atan2((-v - cv) / ry, (-u - cu) / rx)];
    this.ellipse(cos * cu - sin * cv + (x0 + x1) / 2, sin * cu + cos * cv + (y0 + y1) / 2, rx, ry, turn, from, to, !sweep);
  }
}

// ---------------------------------------------------------------------- text

const WEIGHTS = { normal: 400, bold: 700, bolder: 700, lighter: 300 };
const UNITS = { px: 1, pt: 4 / 3, em: 16, rem: 16, "%": 0.16 };
const readFonts = new Map();

/** What `font` of a page says, such as `italic 700 24px "My font", serif`. */
function fontOf(text) {
  let font = readFonts.get(text);
  if (font) return font;
  const parts = /^(.*?)([\d.]+)(px|pt|r?em|%)(?:\s*\/\s*\S+)?\s+(.+)$/i.exec(String(text).trim());
  font = { size: 10, weight: 400, leans: false, family: "sans-serif" };
  if (parts) {
    const before = parts[1].toLowerCase().split(/\s+/);
    const weight = before.map((word) => WEIGHTS[word] ?? Number(word)).filter((number) => number > 0);
    Object.assign(font, {
      size: Number(parts[2]) * UNITS[parts[3].toLowerCase()], family: parts[4],
      weight: weight.find((number) => number !== 400) ?? 400, leans: before.includes("italic") || before.includes("oblique"),
    });
  }
  if (readFonts.size > 1024) readFonts.clear();
  readFonts.set(text, font);
  return font;
}

const MOST_WORDS = 2048;
const arranged = new Map();
let known = 0;
/** Arranges text, once for each font. */
function wordsOf(text, context) {
  const now = $engine.canvas("fonts");
  if (now !== known || arranged.size >= MOST_WORDS) {
    known = now;
    arranged.clear();
    $engine.canvas("forget words");
  }
  const spacing = parseFloat(context.letterSpacing) || 0;
  const key = `${context.font}|${spacing}|${text}`;
  let words = arranged.get(key);
  if (!words) arranged.set(key, (words = $engine.canvas("words", { text, spacing, ...fontOf(context.font) })));
  return words;
}

/** Fonts are files of the project. This gives one of them another name. */
export class FontFace {
  constructor(family, source, about = {}) {
    const file = typeof source === "string" ? /url\(\s*["']?([^"')]+)/.exec(source)?.[1] ?? source : null;
    Object.assign(this, { family, status: "unloaded", style: "normal", weight: "normal", ...about, _file: file });
  }
  get loaded() { return this.load(); }
  load() {
    return (this._load ??= new Promise((done, failed) => {
      const found = this._file && $engine.canvas("font", this.family.replace(/["']/g, ""), this._file);
      this.status = found ? "loaded" : "error";
      if (found) done(this);
      else failed(new Error(`there is no font \`${this._file ?? this.family}\` in the project. It can be a .ttf or .otf file`));
    }));
  }
}

const faces = new Set();
/** `document.fonts`. Fonts of the project are there before scripts start. */
export const fonts = {
  add(face) {
    faces.add(face);
    return this;
  },
  delete: (face) => faces.delete(face),
  clear: () => faces.clear(),
  has: (face) => faces.has(face),
  forEach: (run) => faces.forEach(run),
  check: () => true,
  load: () => Promise.all([...faces].map((face) => face.load())),
  status: "loaded",
  get ready() { return Promise.resolve(this); },
  get size() { return faces.size; },
  addEventListener() {},
  removeEventListener() {},
  [Symbol.iterator]: () => faces[Symbol.iterator](),
};

// -------------------------------------------------------------------- canvas

const STATE = {
  fillStyle: "#000000", strokeStyle: "#000000", lineWidth: 1, lineCap: "butt", lineJoin: "miter", miterLimit: 10, lineDashOffset: 0,
  globalAlpha: 1, globalCompositeOperation: "source-over", font: "10px sans-serif", textAlign: "start", textBaseline: "alphabetic",
  direction: "inherit", letterSpacing: "0px", wordSpacing: "0px", fontKerning: "auto", textRendering: "auto", fontStretch: "normal",
  fontVariantCaps: "normal", imageSmoothingEnabled: true, imageSmoothingQuality: "low", shadowBlur: 0, shadowColor: "rgba(0, 0, 0, 0)",
  shadowOffsetX: 0, shadowOffsetY: 0, filter: "none",
};
const NAMES = Object.keys(STATE);

const readFilters = new Map([["none", none], ["", none]]);
function filterOf(text) {
  let filter = readFilters.get(text);
  if (filter) return filter;
  filter = [];
  for (const [, name, value] of String(text).matchAll(/([a-z-]+)\(([^)]*)\)/g)) {
    const kind = FILTERS.indexOf(name);
    if (kind < 0) hint(`the filter \`${name}\` of canvases is not shown`);
    else {
      const turn = value.endsWith("rad") ? 1 : Math.PI / 180;
      const number = value === "" ? 1 : parseFloat(value) / (value.endsWith("%") ? 100 : 1);
      filter.push(kind, name === "hue-rotate" ? number * turn : number);
    }
  }
  filter = Float32Array.from(filter);
  if (readFilters.size > 1024) readFilters.clear();
  readFilters.set(text, filter);
  return filter;
}

export class Context2D extends Pen {
  constructor(canvas) {
    super();
    this.canvas = canvas;
    this.reset(false);
  }
  /** Everything as in the beginning. The size of a canvas does it as well. */
  reset(pixels = true) {
    Object.assign(this, STATE);
    this._matrix = UPRIGHT;
    this._dashes = none;
    this._kept = [];
    this.beginPath();
    if (pixels) $engine.canvas("size", this.canvas._sheet(), this.canvas.width, this.canvas.height);
  }
  getContextAttributes() { return { alpha: true, colorSpace: "srgb", desynchronized: false, willReadFrequently: false }; }
  isContextLost() { return false; }
  save() {
    const state = { clips: false, matrix: this._matrix, dashes: this._dashes };
    for (const name of NAMES) state[name] = this[name];
    this._kept.push(state);
  }
  restore() {
    const state = this._kept.pop();
    if (!state) return;
    for (const name of NAMES) this[name] = state[name];
    this._matrix = state.matrix;
    this._dashes = state.dashes;
    if (state.clips) $engine.canvas("restore", this.canvas._sheet());
  }

  transform(a, b, c, d, e, f) {
    const [p, q, r, s, t, u] = this._matrix;
    this._matrix = [p * a + r * b, q * a + s * b, p * c + r * d, q * c + s * d, p * e + r * f + t, q * e + s * f + u];
  }
  setTransform(...m) { this._matrix = typeof m[0] === "number" ? m : numbersOf(m[0]); }
  getTransform() {
    const [a, b, c, d, e, f] = this._matrix;
    return { a, b, c, d, e, f, is2D: true, isIdentity: this._matrix.every((value, i) => value === UPRIGHT[i]) };
  }
  resetTransform() { this._matrix = UPRIGHT; }
  translate(x, y) { this.transform(1, 0, 0, 1, x, y); }
  scale(x, y) { this.transform(x, 0, 0, y, 0, 0); }
  rotate(angle) { this.transform(Math.cos(angle), Math.sin(angle), -Math.sin(angle), Math.cos(angle), 0, 0); }

  createLinearGradient(...numbers) { return new Gradient(1, numbers); }
  createRadialGradient(...numbers) { return new Gradient(2, numbers); }
  createConicGradient(...numbers) { return new Gradient(3, numbers); }
  createPattern(image, way) {
    if (!image?._sheet) return null;
    const [again, nothing] = [1, 2];
    return new Pattern(image, [way === "repeat-y" || way === "no-repeat" ? nothing : again, way === "repeat-x" || way === "no-repeat" ? nothing : again]);
  }

  createImageData(width, height) { return new ImageData(width.width ?? width, width.height ?? height); }
  getImageData(x, y, width, height) {
    [x, y, width, height] = [x, y, width, height].map(Math.floor);
    const bytes = $engine.pull("canvas", [this.canvas._sheet(), x, y, width, height].join(), 0);
    return new ImageData(new Uint8ClampedArray(bytes.buffer, bytes.byteOffset, bytes.length), width, height);
  }
  putImageData({ data, width, height }, x, y, left = 0, top = 0, wide = width, high = height) {
    const head = Float32Array.of(this.canvas._sheet(), x, y, width, height, left, top, wide, high);
    $engine.pour(PUT, [head, new Uint8Array(data.buffer, data.byteOffset, data.length)]);
  }

  /** Sends one shape. The numbers are in the order of `Head` in `canvas.rs`. */
  _paint(what, path, style, { mode = this.globalCompositeOperation, matrix = this._matrix, words, at = [0, 0, 1], brush = brushOf(style) } = {}) {
    let way = MODES.indexOf(mode);
    if (way < 0) {
      hint(`the way \`${mode}\` to mix colors in a canvas is not known`);
      way = 0;
    }
    const shadow = colorOf(this.shadowColor);
    const lines = what === STROKE;
    const head = Float32Array.of(
      this.canvas._sheet(), what, way, this.globalAlpha, ...matrix,
      this.lineWidth, CAPS.indexOf(this.lineCap), JOINS.indexOf(this.lineJoin), this.miterLimit, this.lineDashOffset,
      ...shadow, this.shadowBlur, this.shadowOffsetX, this.shadowOffsetY,
      brush[0], this.imageSmoothingEnabled ? 1 : 0, words?.id ?? 0, ...at,
    );
    $engine.pour(PAINT, [head, path instanceof Float32Array ? path : Float32Array.from(path), brush[1], lines ? this._dashes : none, filterOf(this.filter)]);
  }
  /** Both `fill()` and `fill(path, "evenodd")` are allowed. */
  _which(path, rule) {
    if (path instanceof Path2D) return [movedBy(path._path, this._matrix), rule];
    return [this._path, path];
  }
  beginPath() {
    this._path = [];
    this._pen = this._start = null;
    this._closed = false;
  }
  fill(...values) {
    const [path, rule] = this._which(...values);
    this._paint(rule === "evenodd" ? EVEN_ODD : FILL, path, this.fillStyle);
  }
  stroke(path) { this._paint(STROKE, this._which(path)[0], this.strokeStyle); }
  clip(...values) {
    const [path, rule] = this._which(...values);
    const state = this._kept.at(-1);
    if (state && !state.clips) {
      state.clips = true;
      $engine.canvas("save", this.canvas._sheet());
    }
    this._paint(rule === "evenodd" ? CLIP_EVEN_ODD : CLIP, path, "#000");
  }
  isPointInPath(...values) {
    const own = values[0] instanceof Path2D ? values.shift() : undefined;
    const [x, y, rule] = values;
    return isInside(this._which(own)[0], x, y, rule);
  }
  setLineDash(dashes) {
    const all = [...dashes].map(Number);
    if (all.some((dash) => !(dash >= 0))) return;
    this._dashes = all.some((dash) => dash > 0) ? Float32Array.from(all.length % 2 ? [...all, ...all] : all) : none;
  }
  getLineDash() { return [...this._dashes]; }

  _box(x, y, w, h) {
    const pen = new Pen();
    pen._matrix = this._matrix;
    pen.rect(x, y, w, h);
    return pen._path;
  }
  fillRect(x, y, w, h) { this._paint(FILL, this._box(x, y, w, h), this.fillStyle); }
  strokeRect(x, y, w, h) { this._paint(STROKE, this._box(x, y, w, h), this.strokeStyle); }
  clearRect(x, y, w, h) {
    const { globalAlpha, shadowColor, filter } = this;
    Object.assign(this, { globalAlpha: 1, shadowColor: "transparent", filter: "none" });
    this._paint(FILL, this._box(x, y, w, h), "#000", { mode: "destination-out" });
    Object.assign(this, { globalAlpha, shadowColor, filter });
  }

  drawImage(image, ...at) {
    if (!image?._sheet) return hint("only canvases and images can be drawn into a canvas");
    const [width, height] = [image.naturalWidth || image.width, image.naturalHeight || image.height];
    const [sx, sy, sw, sh, x, y, w, h] = at.length > 4 ? at : [0, 0, width, height, at[0], at[1], at[2] ?? width, at[3] ?? height];
    const number = image._sheet();
    if (!number || !sw || !sh || !w || !h) return;
    const [u, v] = [w / sw, h / sh];
    const brush = [4, Float32Array.of(number, 0, 0, u, 0, 0, v, x - sx * u, y - sy * v, sx, sy, sx + sw, sy + sh)];
    this._paint(FILL, this._box(x, y, w, h), null, { brush });
  }

  measureText(text) {
    const { width, ascent, descent, above, below, left, right, top, bottom } = wordsOf(String(text), this);
    const [from, base] = [this._from(width), this._base({ ascent, descent, above, below })];
    return {
      width, actualBoundingBoxLeft: -left - from, actualBoundingBoxRight: right + from,
      actualBoundingBoxAscent: -top - base, actualBoundingBoxDescent: bottom + base,
      fontBoundingBoxAscent: ascent - base, fontBoundingBoxDescent: descent + base,
      emHeightAscent: above - base, emHeightDescent: below + base,
      alphabeticBaseline: -base, hangingBaseline: ascent * 0.8 - base, ideographicBaseline: -descent - base,
    };
  }
  /** Where text of a width begins, seen from the place it is written to. */
  _from(width) {
    const { textAlign: way, direction } = this;
    if (way === "center") return -width / 2;
    return way === "right" || way === (direction === "rtl" ? "start" : "end") ? -width : 0;
  }
  /** How far the line below its letters is from the place it is written to. */
  _base({ ascent, descent, above, below }) {
    switch (this.textBaseline) {
      case "top": return above;
      case "hanging": return ascent * 0.8;
      case "middle": return (above - below) / 2;
      case "bottom": return -below;
      case "ideographic": return -descent;
      default: return 0;
    }
  }
  _write(what, text, x, y, most, style) {
    const words = wordsOf(String(text), this);
    if (most <= 0) return;
    const narrow = most < words.width ? most / words.width : 1;
    this._paint(what, none, style, { words, at: [x + this._from(words.width * narrow), y + this._base(words), narrow] });
  }
  fillText(text, x, y, most) { this._write(FILL, text, x, y, most, this.fillStyle); }
  strokeText(text, x, y, most) { this._write(STROKE, text, x, y, most, this.strokeStyle); }
}

// ------------------------------------------------------------------ canvases

/** How the address of a picture begins that a canvas made. */
const COPY = "data:image/png;canvas,";

/** Canvases, as elements of a page or on their own in a worker. `later` runs something soon. */
export function canvasOf(Base, later) {
  class Canvas extends Base {
    constructor(width = 300, height = 150) {
      super("canvas");
      this._size = [width, height];
    }
    get width() { return this._size[0]; }
    set width(value) { this._resize(value, this.height); }
    get height() { return this._size[1]; }
    set height(value) { this._resize(this.width, value); }
    _resize(width, height) {
      this._size = [Math.max(0, Math.floor(width) || 0), Math.max(0, Math.floor(height) || 0)];
      if (this._number) $engine.canvas("size", this._number, ...this._size);
      this._context?.reset(false);
    }
    /** Only made when somebody draws: the canvas of the page never needs it. */
    _sheet() { return (this._number ??= sheet($engine.canvas("make", ...this._size), this)); }
    getContext(kind) {
      if (kind !== "2d") return null;
      return (this._context ??= new Context2D(this));
    }
    /** Only for pictures of the same page: there is no file behind it. */
    toDataURL() { return `${COPY}${$engine.canvas("copy", this._sheet())}`; }
    toBlob(done) { later(() => done(null)); }
    transferToImageBitmap() { return bitmap(this); }
    convertToBlob() { return Promise.reject(new Error("a canvas cannot become a file here")); }
  }
  /** A picture that stays as it is now, of a canvas, an image or pixels. */
  function bitmap(from, x = 0, y = 0, width = from.width, height = from.height) {
    const canvas = new Canvas(width, height);
    const context = canvas.getContext("2d");
    if (from instanceof ImageData) context.putImageData(from, -x, -y);
    else context.drawImage(from, x, y, width, height, 0, 0, width, height);
    canvas.close = () => {};
    return canvas;
  }
  return { Canvas, bitmap, COPY };
}
