// Everything about JavaScript scripts that is easier to do in JavaScript. The
// same file runs in browsers and in the engine's own JavaScript on computers.
// It is called once, before any script:
//
// - `compile(file, code)` turns text into the value of its expression
// - `read(op, low, high)` reads a property of an object, the most common call
// - `place(op, low, high, x, y, z)` sets a property to a vector
// - `call(op, values)` does everything else
// - `items` lists the functions of the engine, and `ops` the internal ones
//
// Simple values pass as they are. Others are lists that start with their kind,
// see `KIND`. Returns what the engine calls.
//
// `lists` has `pour(op, lists)` and `pull(kind, name, part)`, which pass typed
// lists, for three.js. On computers also `shapes(what, lists, numbers)`, which
// changes many points at once, see `shapes.rs`, and `maths`, see `maths.rs`.
(function (compile, read, place, call, items, ops, lists) {
"use strict";

const [pour, pull, shapes, maths] = lists;

const KIND = { problem: 0, vector: 4, entity: 5, list: 6, map: 7 };
/** Lists inside lists that can be handed to the engine. */
const MAX_DEPTH = 16;

/** A mistake in how the engine is used. */
class ScriptError extends Error {}
ScriptError.prototype.name = "ScriptError";

/** "look_at" is `lookAt` in JavaScript. */
const camel = (name) => name.replace(/_([a-z0-9])/g, (_, letter) => letter.toUpperCase());

/** Ends a chain of prototypes, so that wrong names are errors, not undefined. */
function strict(owner, missing) {
  const usual = Object.prototype;
  const hint = (key) => {
    const known = camel(key);
    return known !== key && known in owner ? `. It is called \`${known}\` in JavaScript` : "";
  };
  Object.setPrototypeOf(owner, new Proxy(Object.create(null), {
    get(_, key, self) {
      // `then` and `toJSON` are asked for by JavaScript itself.
      if (typeof key === "symbol" || key in usual || key === "then" || key === "toJSON") {
        return Reflect.get(usual, key, self);
      }
      throw new ScriptError(missing(key) + hint(key));
    },
    set(_, key) {
      key = String(key);
      throw new ScriptError(missing(key) + (hint(key) || ". Keep your own values in this"));
    },
  }));
}

// -------------------------------------------------------------------- vectors

class Vector {
  constructor(x = 0, y = 0, z = 0) {
    this.x = x;
    this.y = y;
    this.z = z;
  }
  plus(other) {
    needVector(other, "plus");
    return new Vector(this.x + other.x, this.y + other.y, this.z + other.z);
  }
  minus(other) {
    needVector(other, "minus");
    return new Vector(this.x - other.x, this.y - other.y, this.z - other.z);
  }
  /** With a number, or part by part with a vector. */
  times(by) {
    if (typeof by === "number") {
      return new Vector(this.x * by, this.y * by, this.z * by);
    }
    needVector(by, "times");
    return new Vector(this.x * by.x, this.y * by.y, this.z * by.z);
  }
  dividedBy(by) {
    if (typeof by === "number") {
      return new Vector(this.x / by, this.y / by, this.z / by);
    }
    needVector(by, "dividedBy");
    return new Vector(this.x / by.x, this.y / by.y, this.z / by.z);
  }
  negated() {
    return new Vector(-this.x, -this.y, -this.z);
  }
  equals(other) {
    return other instanceof Vector && this.x === other.x && this.y === other.y && this.z === other.z;
  }
  length() {
    return Math.sqrt(this.x * this.x + this.y * this.y + this.z * this.z);
  }
  normalized() {
    const length = this.length();
    return length > 0 ? this.dividedBy(length) : new Vector();
  }
  dot(other) {
    needVector(other, "dot");
    return this.x * other.x + this.y * other.y + this.z * other.z;
  }
  cross(other) {
    needVector(other, "cross");
    return new Vector(
      this.y * other.z - this.z * other.y,
      this.z * other.x - this.x * other.z,
      this.x * other.y - this.y * other.x,
    );
  }
  distance(other) {
    return this.minus(other).length();
  }
  /** The place that is `part` (0 to 1) of the way to `other`. */
  lerp(other, part) {
    return this.plus(needVector(other, "lerp").minus(this).times(part));
  }
  limited(longest) {
    const length = this.length();
    return length > longest ? this.times(longest / length) : this.copy();
  }
  copy() {
    return new Vector(this.x, this.y, this.z);
  }
  toString() {
    const short = (part) => String(Number(Number(part).toPrecision(3)));
    return `(${short(this.x)}, ${short(this.y)}, ${short(this.z)})`;
  }
  [Symbol.toPrimitive](wanted) {
    if (wanted === "number") {
      throw new ScriptError("vectors cannot be used with - * / < >. Use a.minus(b), a.times(2) and so on");
    }
    return this.toString();
  }
}

function needVector(value, method) {
  if (!(value instanceof Vector)) {
    throw new ScriptError(`${method} needs a vector, not ${kindOf(value)}`);
  }
  return value;
}

const vec = (x, y, z) => new Vector(x, y, z);

function kindOf(value) {
  if (value === undefined || value === null) return String(value);
  if (value instanceof Vector) return "a vector";
  if (value instanceof Entity) return "an object";
  if (value instanceof Script) return "a script";
  if (Array.isArray(value)) return "a list";
  const kinds = { number: "a number", string: "text", boolean: "true or false", function: "a function" };
  return kinds[typeof value] ?? "something else";
}

// -------------------------------------------------------------------- objects

const LOW = Symbol("low");
const HIGH = Symbol("high");

/** An object of the game. Its number has 64 bits, which are two numbers here. */
class Entity {
  constructor(low, high) {
    this[LOW] = low;
    this[HIGH] = high;
    Object.freeze(this);
  }
  /** Whether an object that was kept in a variable is still in the game. */
  get exists() {
    return typeof read(getters.name, this[LOW], this[HIGH]) === "string";
  }
  /** Another script of an object: `other.script("health").hurt(5)`. */
  script(wanted) {
    for (const state of scriptsOf(this)) {
      if (state.self && isWanted(state, wanted)) return state.self;
    }
    return null;
  }
  /** Calls a function in all scripts of an object that have it. */
  send(name, ...values) {
    for (const state of scriptsOf(this)) {
      if (!state.self || state.failed) continue;
      const run = state.self[name] ?? state.self[camel(name)];
      if (typeof run === "function") guarded(state, run, ...values);
    }
    // Scripts in other languages hear it a moment later.
    ask(ops.send, [this, name, ...values]);
  }
  toString() {
    const name = read(getters.name, this[LOW], this[HIGH]);
    return typeof name === "string" ? name : "(removed object)";
  }
  toJSON() {
    return this.toString();
  }
}

// The same object is always the same value, so `===`, Map and Set work. The
// lower half of a number is used again after an object is gone, so this never
// holds more than the game once had at the same time.
const objects = new Map();

function entity(low, high) {
  const known = objects.get(low);
  if (known && known[HIGH] === high) return known;
  const made = new Entity(low, high);
  if (!known || known[HIGH] < high) objects.set(low, made);
  return made;
}

// ------------------------------------------------------------- calls to Rust

/** Turns an answer of the engine into a value. */
function received(answer) {
  if (typeof answer !== "object" || answer === null) return answer;
  switch (answer[0]) {
    case KIND.vector:
      return new Vector(answer[1], answer[2], answer[3]);
    case KIND.entity:
      return entity(answer[1], answer[2]);
    case KIND.list:
      return answer.slice(1).map(received);
    case KIND.map: {
      const fields = {};
      for (let at = 1; at < answer.length; at += 2) fields[answer[at]] = received(answer[at + 1]);
      return fields;
    }
    default:
      throw new ScriptError(answer[1]);
  }
}

function sent(value, depth = MAX_DEPTH) {
  switch (typeof value) {
    case "number":
    case "string":
    case "boolean":
      return value;
    case "undefined":
      return null;
    case "bigint":
      return Number(value);
    case "object":
      break;
    default:
      throw new ScriptError("functions cannot be used here");
  }
  if (value === null) return null;
  if (value instanceof Vector) {
    for (const part of ["x", "y", "z"]) {
      if (typeof value[part] !== "number") {
        throw new ScriptError(`the \`${part}\` of a vector is not a number`);
      }
    }
    return [KIND.vector, value.x, value.y, value.z];
  }
  if (value instanceof Entity) return [KIND.entity, value[LOW], value[HIGH]];
  if (value instanceof Script) {
    throw new ScriptError("this is a script, not an object. Use its `entity`");
  }
  if (depth === 0) throw new ScriptError("there are too many lists inside each other");
  if (Array.isArray(value)) return [KIND.list, ...value.map((item) => sent(item, depth - 1))];
  const fields = [KIND.map];
  for (const [key, inner] of Object.entries(value)) {
    if (inner !== undefined) fields.push(key, sent(inner, depth - 1));
  }
  return fields;
}

function ask(op, values) {
  const all = values.map((value, index) => {
    try {
      return sent(value);
    } catch (problem) {
      throw new ScriptError(`argument ${index + 1}: ${problem.message}`);
    }
  });
  return received(call(op, all));
}

const getters = Object.create(null);
const setters = Object.create(null);
/** What scripts can use without importing it. */
const known = { vec, Vector, Script: null, Entity, ScriptError };

function property(name) {
  const [getter, setter] = [getters[name], setters[name]];
  Object.defineProperty(Entity.prototype, camel(name), {
    configurable: true,
    get() {
      return received(read(getter, this[LOW], this[HIGH]));
    },
    set(value) {
      if (setter === undefined) throw new ScriptError(`\`${camel(name)}\` cannot be changed`);
      if (value instanceof Vector) {
        received(place(setter, this[LOW], this[HIGH], value.x, value.y, value.z));
      } else {
        // The first argument is the object, which nobody wrote.
        received(call(setter, [[KIND.entity, this[LOW], this[HIGH]], sent(value)]));
      }
    },
  });
}

items.forEach(({ name, kind }, op) => {
  if (kind === "get") {
    getters[name] = op;
  } else if (kind === "set") {
    setters[name] = op;
  } else if (kind === "method") {
    Object.defineProperty(Entity.prototype, camel(name), {
      configurable: true,
      writable: true,
      value(...values) {
        const all = values.map((value, index) => {
          try {
            return sent(value);
          } catch (problem) {
            throw new ScriptError(`argument ${index + 1}: ${problem.message}`);
          }
        });
        return received(call(op, [[KIND.entity, this[LOW], this[HIGH]], ...all]));
      },
    });
  } else {
    const run = (...values) => ask(op, values);
    const [group, inner] = name.split(".");
    if (inner === undefined) {
      known[camel(name)] = run;
    } else {
      known[camel(group)] ??= {};
      known[camel(group)][camel(inner)] = run;
    }
  }
});
Object.keys(getters).forEach(property);
// So that the constructor does not meet the error for wrong names.
Entity.prototype[LOW] = 0;
Entity.prototype[HIGH] = 0;
strict(Entity.prototype, (key) => `objects have no \`${key}\``);
for (const [name, group] of Object.entries(known)) {
  if (typeof group === "object" && group !== null) {
    strict(group, (key) => `there is no \`${name}.${key}\``);
  }
}

function show(value) {
  if (typeof value === "string") return value;
  if (value instanceof Error) return describe(value);
  if (value instanceof Vector || value instanceof Entity) return value.toString();
  if (typeof value === "function") return `function ${value.name}`;
  if (typeof value !== "object" || value === null) return String(value);
  if (value instanceof Script) return `script ${value.constructor.name}`;
  if (value instanceof Map || value instanceof Set) value = [...value];
  try {
    return JSON.stringify(value, (_, inner) => (typeof inner === "bigint" ? String(inner) : inner));
  } catch {
    return String(value);
  }
}

const log = (level) => (...values) => void call(ops.log, [level, values.map(show).join("  "), sent(current?.entity)]);
known.print = log("info");
const begun = new Map(); // what console.time started
const nothing = () => {};
known.console = Object.freeze({
  log: log("info"),
  info: log("info"),
  debug: log("info"),
  table: log("info"),
  dir: log("info"),
  trace: log("info"),
  group: log("info"),
  groupCollapsed: log("info"),
  groupEnd: nothing,
  clear: nothing,
  warn: log("warn"),
  error: log("error"),
  assert: (right, ...values) => void (right || log("error")("this is not true:", ...values)),
  time: (name = "default") => void begun.set(name, Date.now()),
  timeEnd: (name = "default") => log("info")(`${name}: ${Date.now() - begun.get(name)} ms`),
});

// --------------------------------------------------------------------- errors

/** Files under the names that they have in the traces of errors. */
const traced = new Map();

/** The places in scripts that an error went through, the newest first. */
function trace(problem) {
  const places = [];
  for (const line of String(problem.stack ?? "").split("\n")) {
    const found = /([^\s()@]+\.[jt]s):(\d+)/i.exec(line);
    const file = found && traced.get(found[1]);
    // What the engine brings is not where the mistake is.
    if (!file || file.startsWith("engine:")) continue;
    const name = /^\s*at (?:async )?(?:new )?([\w$.#]+) \(/.exec(line) ?? /^([\w$.#]+)@/.exec(line);
    places.push({ at: `${file}:${found[2]}`, name: name ? name[1] : "" });
  }
  return places;
}

function describe(problem) {
  if (!(problem instanceof Error)) return show(problem);
  const text = String(problem.message || problem.name);
  // Loading a file already put the place in front.
  if (problem.placed) return text;
  // A function that calls itself is named once.
  const places = trace(problem).filter(({ at }, index, all) => at !== all[index - 1]?.at);
  const [first, ...rest] = places;
  if (!first) return text;
  const below = rest.map(({ at, name }) => `\n    ${at}${name ? ` in ${name}` : ""}`);
  return `${first.at}: ${text}${below.length ? "\ncalled from:" + below.join("") : ""}`;
}

/** One object with one script gets the blame if the engine has to stop it. */
let current = null;

function fail(state, problem) {
  if (!state.failed) {
    state.failed = true;
    call(ops.report, [state.file, describe(problem), sent(state.entity)]);
  }
}

const NO_ASYNC =
  "scripts cannot wait with async and await, because the engine only listens while it runs a " +
  "script. Use this.task(function* () { … yield 1; … })";

function guarded(state, run, ...values) {
  const before = current;
  current = state;
  try {
    const result = run.apply(state.self, values);
    if (result instanceof Promise) {
      if (state.isPage) {
        result.catch((problem) => fail(state, problem));
      } else {
        result.catch(() => {});
        throw new ScriptError(NO_ASYNC);
      }
    }
  } catch (problem) {
    fail(state, problem);
  }
  current = before;
}

// ---------------------------------------------------------------------- files

const loaded = new Map(); // what each file exports
const users = new Map(); // which files import each file
const loading = []; // files being loaded, the newest last

/** An error that names its place already. */
function placed(text) {
  const problem = new ScriptError(text);
  problem.placed = true;
  return problem;
}

const codes = new Map(); // what is run for each file

function codeOf(file) {
  let known = codes.get(file);
  if (!known) {
    const code = call(ops.code, [file, false]);
    known = { code };
    if (typeof code !== "string") {
      // Pages may wait with `await` outside of functions, scripts may not.
      const again = call(ops.code, [file, true]);
      known = { problem: code[1], page: typeof again === "string" ? again : null };
    }
    codes.set(file, known);
  }
  return known;
}

function load(file) {
  const done = loaded.get(file);
  if (done) return done;
  if (loading.includes(file)) {
    throw new ScriptError(`\`${file}\` imports itself, directly or through other files`);
  }
  const { code, problem } = codeOf(file);
  if (problem) throw placed(problem);
  return enter(file, code, "function").module;
}

/** Runs the code of a file. `kind` is what kind of function it becomes. */
function enter(file, code, kind) {
  // Traces are cut into words, so names in them have no spaces.
  const name = encodeURI(file).replace(/[()@]/g, (letter) => "%" + letter.charCodeAt(0).toString(16));
  traced.set(name, file);
  const own = { ...known };
  if (file.startsWith("engine:")) own.$engine = engine;
  // What a page imports is a part of the page, also without three.js in it.
  if (loading.some((other) => other !== PAGE && isOfPage(other))) helpers.add(file);
  if (!BEFORE.includes(file) && isOfPage(file)) Object.assign(own, pageOf().names);
  const names = Object.keys(own);
  // Two functions, so that scripts can use the engine's names for their own.
  const start = `(function(${names.join()}){return ${kind}($import,$export,$all){"use strict";`;
  const module = { values: {}, changeable: new Set() };
  let result;
  loading.push(file);
  try {
    let run;
    try {
      run = compile(name, `${start}${code}\n}})`);
    } catch (problem) {
      if (problem.line) throw placed(`${file}:${problem.line}: ${problem.message}`);
      throw problem;
    }
    result = run(...names.map((name) => own[name]))(
      (wanted, list) => importFrom(file, wanted, list),
      (values, changeable) => {
        for (const [name, get] of Object.entries(values)) {
          Object.defineProperty(module.values, name, { get, enumerable: true, configurable: true });
        }
        changeable.forEach((name) => module.changeable.add(name));
      },
      (wanted) => {
        const other = moduleOf(file, wanted);
        for (const name of Object.keys(other.values)) {
          if (name === "default" || name in module.values) continue;
          const get = () => other.values[name];
          Object.defineProperty(module.values, name, { get, enumerable: true });
          if (other.changeable.has(name)) module.changeable.add(name);
        }
      },
    );
  } finally {
    loading.pop();
  }
  loaded.set(file, module);
  return { module, result };
}

function moduleOf(user, wanted) {
  const file = call(ops.find, [wanted, user]);
  if (!file) {
    // Tools for pages let them import these, too.
    const other = /\.(css|png|jpe?g|webp|gif|svg|hdr|exr|glb|gltf|mp3|ogg|wav)(\?.*)?$/i.test(wanted);
    if (other) return { values: { default: wanted }, changeable: new Set() };
    throw new ScriptError(`there is no script named \`${wanted}\``);
  }
  if (!users.has(file)) users.set(file, new Set());
  users.get(file).add(user);
  return load(file);
}

function importFrom(user, wanted, list) {
  const { values, changeable } = moduleOf(user, wanted);
  if (!list) return values;
  return list.map((name) => {
    if (!(name in values)) {
      if (call(ops.find, [wanted, user])?.startsWith("engine:")) {
        throw new ScriptError(`the three.js of this engine has no \`${name}\``);
      }
      const what = name === "default" ? "no `export default`" : `no \`export\` named \`${name}\``;
      throw new ScriptError(`\`${wanted}\` has ${what}. If that is a type, write \`import type\``);
    }
    if (changeable.has(name)) {
      throw new ScriptError(
        `\`${name}\` is made with \`let\`, and whoever imports it would not see it change. ` +
          `Export it with \`const\`, or put it into an object: export const game = { ${name}: … }`,
      );
    }
    return values[name];
  });
}

// ---------------------------------------------------------- pages, three.js

const PAGE = "engine:three/page.js";
/** What the page itself is made of, and has to be there before it. */
const BEFORE = [PAGE, ...["canvas", "wires", "sounds", "events", "workers", "packets"].map((name) => `engine:three/${name}.js`)];
const threes = new Map(); // which files use three.js, directly or not
/** What stands in for a browser's page. Made when a file needs it. */
let page = null;
/** Whose page it is when nobody else is running. */
let host = null;
/** What went wrong in functions of the page, to say each thing once. */
const told = new Set();

const helpers = new Set();
/** The names of the files that code imports. A pattern alone needs seconds for all of a large game. */
function importsOf(code) {
  const names = [], name = /"((?:[^"\\]|\\.)*)"|'((?:[^'\\]|\\.)*)'/y;
  for (const start of ["$import(", "$all("]) {
    for (let at = code.indexOf(start); at >= 0; at = code.indexOf(start, at + 1)) {
      name.lastIndex = at + start.length;
      const found = name.exec(code);
      if (found) names.push(found[1] ?? found[2]);
    }
  }
  return names;
}
const isOfPage = (file) => usesThree(file) || helpers.has(file);
function usesThree(file) {
  if (file.startsWith("engine:")) return true;
  if (threes.has(file)) return threes.get(file);
  threes.set(file, false); // for files that import each other
  const { code, page } = codeOf(file);
  const uses = importsOf(code ?? page ?? "").some((wanted) => {
    const other = call(ops.find, [wanted, file]);
    return other && usesThree(other);
  });
  threes.set(file, uses);
  return uses;
}

/** What the files that make up three.js can use. */
const engine = {
  api: known,
  vec,
  command: (name, ...values) => ask(ops.three, [name, ...values]),
  canvas: (name, ...values) => ask(ops.canvas, [name, ...values]),
  wires: (name, ...values) => ask(ops.wires, [name, ...values]),
  sounds: (name, ...values) => ask(ops.sounds, [name, ...values]),
  pour: (op, lists) => received(pour(op, lists)),
  /** Numbers, or `false` for what JavaScript has to do itself, as always in browsers. */
  shapes: shapes ?? (() => false),
  /** Matrices and the places of all objects, or nothing in browsers. */
  maths,
  pull(kind, name, part) {
    const answer = pull(kind, name, part);
    return Array.isArray(answer) ? received(answer) : answer;
  },
  owner: () => current ?? host,
  /** Calls a function of a page. As in browsers, others go on after a mistake. */
  run(state, self, run, ...values) {
    if (!state || state.stopped || resting.has(state.entity)) return undefined;
    const before = current;
    current = state;
    let result;
    try {
      result = run.apply(self, values);
      if (result instanceof Promise) result.catch((problem) => engine.report(state, problem));
    } catch (problem) {
      engine.report(state, problem);
    }
    current = before;
    return result;
  },
  /** Runs the text of a worker, whose names are those of everything in it. */
  evaluate(file, text) {
    const name = encodeURI(file);
    traced.set(name, file);
    try {
      compile(name, text, true);
    } catch (problem) {
      if (problem.line) throw placed(`${file}:${problem.line}: ${problem.message}`);
      throw problem;
    }
  },
  report(state, problem) {
    const text = describe(problem);
    if (state?.isWorker) return void engine.wires("fail", text);
    if (told.has(text)) return;
    told.add(text);
    call(ops.report, [state?.file ?? "", text]);
  },
};

function pageOf() {
  if (!page) {
    page = load(PAGE).values.page;
    // Browsers have these already.
    if (typeof innerWidth === "undefined") {
      for (const name of ["innerWidth", "innerHeight", "devicePixelRatio"]) {
        Object.defineProperty(globalThis, name, { get: () => page.names.window[name], configurable: true });
      }
    }
  }
  return page;
}

const runsPage = (state) => state.isPage && state.started;
/** Takes away what a script has on the page. The page itself is only empty when no other script uses it. */
const leavePage = (state) => page?.drop(state, !order.some((other) => other !== state && runsPage(other)));

/** A file that is the script of a page, not a class. */
function programOf(file) {
  const Program = class extends Script {
    start() {
      const state = stateOf.get(this);
      host = state;
      told.clear();
      pageOf().begin();
      // Every start makes its world anew.
      const forget = (name, seen) => {
        if (seen.has(name) || name.startsWith("engine:")) return;
        seen.add(name);
        loaded.delete(name);
        for (const [used, by] of users) if (by.has(name) && isOfPage(used)) forget(used, seen);
      };
      forget(file, new Set());
      const { code, page: waiting, problem } = codeOf(file);
      if (!code && !waiting) throw placed(problem);
      return enter(file, code ?? waiting, "async function").result;
    }
  };
  Program.isProgram = true;
  return Program;
}

// --------------------------------------------------------------------- timers

/** The state of a script, by the script. */
const stateOf = new WeakMap();
/** An existing script that gets the fields of a new version. */
let adopting = null;

// How far a change is, from the part of the time that has passed.
const eases = {
  linear: (t) => t,
  smooth: (t) => t * t * (3 - 2 * t),
  in: (t) => t * t * t,
  out: (t) => 1 - (1 - t) ** 3,
  // Goes a little too far and comes back.
  back: (t) => 1 + 2.7 * (t - 1) ** 3 + 1.7 * (t - 1) ** 2,
  bounce(t) {
    for (const [end, middle, height] of [[1, 0, 0], [2, 1.5, 0.75], [2.5, 2.25, 0.9375], [2.75, 2.625, 0.984375]]) {
      if (t <= end / 2.75) {
        const rest = t - middle / 2.75;
        return 7.5625 * rest * rest + height;
      }
    }
    return 1;
  },
};

function addTask(self, task) {
  const state = stateOf.get(self);
  if (!state) throw new ScriptError("this is only possible from start() on, not in fields or the constructor");
  (state.tasks ??= []).push(task);
  return task;
}

function needFunction(run, method) {
  if (typeof run !== "function") {
    throw new ScriptError(`${method} needs a function, not ${kindOf(run)}`);
  }
}

function needSeconds(seconds, method) {
  if (typeof seconds !== "number") {
    throw new ScriptError(`${method} needs seconds, not ${kindOf(seconds)}`);
  }
}

/** The base of every script. */
class Script {
  constructor() {
    // A constructor may return another object, and the fields of the classes
    // below are then made on that one. So an object that is in use can get
    // what a new version of its script has, even its #private fields.
    if (adopting) {
      const self = adopting;
      adopting = null;
      return self;
    }
  }
  /** Replaced by the object itself before `start`. */
  get entity() {
    throw new ScriptError("this.entity is not there yet in fields and the constructor. Use it in start()");
  }
  /** Calls a function once, after some seconds. */
  after(seconds, run) {
    needSeconds(seconds, "after");
    needFunction(run, "after");
    return addTask(this, { left: seconds, run });
  }
  /** Calls a function again and again. */
  every(seconds, run) {
    needSeconds(seconds, "every");
    needFunction(run, "every");
    return addTask(this, { left: seconds, every: seconds, run });
  }
  /** Runs a function* that waits with `yield`. */
  task(run) {
    const steps = typeof run === "function" ? run.call(this, this) : run;
    if (steps instanceof Promise) {
      steps.catch(() => {});
      throw new ScriptError(NO_ASYNC);
    }
    if (typeof steps?.next !== "function") {
      throw new ScriptError("task needs a function with a star: this.task(function* () { … yield 1; … })");
    }
    return addTask(this, { left: 0, steps });
  }
  /** Calls a function every frame with a number that goes from 0 to 1. */
  tween(seconds, run, options = {}) {
    needSeconds(seconds, "tween");
    needFunction(run, "tween");
    const ease = Object.hasOwn(eases, options.ease ?? "smooth") && eases[options.ease ?? "smooth"];
    if (!ease) throw new ScriptError(`there is no ease named \`${options.ease}\``);
    return addTask(this, { left: 0, seconds, passed: 0, ease, run, done: options.done });
  }
  /** Ends what `after`, `every`, `task` or `tween` started. */
  cancel(task) {
    if (task) task.cancelled = true;
  }
}
known.Script = Script;

/** Returns whether the task goes on. */
function step(state, task, delta) {
  if (task.cancelled) return false;
  if (task.ease) {
    task.passed += delta;
    const over = task.passed >= task.seconds;
    guarded(state, task.run, over ? 1 : task.ease(task.passed / task.seconds));
    if (over && task.done && !task.cancelled) guarded(state, task.done, state.self);
    return !over;
  }
  task.left -= delta;
  if (task.left > 0) return true;
  if (!task.steps) {
    guarded(state, task.run, state.self);
    // After a long frame, skip what was missed.
    if (task.every !== undefined) task.left = Math.max(task.left + task.every, 0);
    return task.every !== undefined;
  }
  let goesOn = false;
  guarded(state, () => {
    const { done, value } = task.steps.next();
    if (done) return;
    if (value !== undefined && value !== null && typeof value !== "number") {
      throw new ScriptError(`yield needs seconds, or nothing to wait for the next frame, not ${kindOf(value)}`);
    }
    task.left = value ?? 0;
    goesOn = true;
  });
  return goesOn;
}

function runTasks(state, delta) {
  const tasks = state.tasks;
  if (!tasks) return;
  state.tasks = null; // new ones are added to a fresh list meanwhile
  const kept = tasks.filter((task) => state.failed || step(state, task, delta));
  if (state.tasks) kept.push(...state.tasks);
  state.tasks = kept.length > 0 ? kept : null;
}

// ----------------------------------------------------------- scripts, objects

const classes = new Map(); // by file, `null` while broken
const broken = new Map(); // what is wrong with files that do not work
const fileOf = new WeakMap(); // by class, also those of old versions
const usual = new WeakMap(); // the simple fields of a new script, by class
const byObject = new Map(); // lists of states, by object
let order = []; // all states, oldest first
let resting = new Set(); // objects that are not active

function classOf(file) {
  if (classes.has(file)) return classes.get(file);
  let made = null;
  try {
    if (!call(ops.find, [file, ""])) throw new ScriptError("there is no such file");
    const { code, page } = codeOf(file);
    const text = code ?? page ?? "";
    const isClass = text.startsWith("$export({") && /^\$export\(\{(?:[^{}]*,)?"default":/.test(text.slice(0, text.indexOf("}") + 1));
    const found = !isClass && usesThree(file) ? programOf(file) : load(file).values.default;
    if (typeof found !== "function" || !(found.prototype instanceof Script)) {
      throw new ScriptError("a script has to say: export default class Name extends Script { … }");
    }
    made = found;
  } catch (problem) {
    const text = describe(problem);
    classes.set(file, null);
    // Other changes should not show the same mistake again.
    if (broken.get(file) !== text) call(ops.report, [file, text]);
    broken.set(file, text);
    return null;
  }
  broken.delete(file);
  classes.set(file, made);
  fileOf.set(made, file);
  return made;
}

/** A field for another object, until the script gets the object itself. */
class Slot {
  constructor(name) {
    if (name !== undefined && name !== null && typeof name !== "string") {
      throw new ScriptError(`object needs the name of an object, or nothing, not ${kindOf(name)}`);
    }
    this.name = name ?? null;
  }
}

/** What should happen, chosen in the inspector. The script says when. */
class Event {
  constructor(calls = []) {
    Object.defineProperty(this, "calls", { value: calls });
  }
  fire(...values) {
    for (const { object, function: name, has_value: isFixed, value } of this.calls) {
      if (object?.exists) object.send(name, ...(isFixed ? [value] : values));
    }
  }
}
known.object = (name) => new Slot(name);
known.event = () => new Event();

/** A value from the inspector as the script gets it in this field. */
function given(before, value) {
  if (before instanceof Event) return new Event(Array.isArray(value) ? value : []);
  if (value === false && (before instanceof Slot || typeof before !== "boolean")) return null;
  return value instanceof Vector ? value.copy() : value;
}

/** Lists are for events. A field that is none any more cannot use them. */
const isUsable = (before, value) => before instanceof Event || !Array.isArray(value);

/** Puts objects into the fields that nobody chose one for. */
function fillSlots(state) {
  for (const [name, value] of Object.entries(state.self)) {
    if (value instanceof Slot) {
      state.self[name] = value.name === null ? null : ask(ops.link, [state.entity, value.name]);
    }
  }
}

const isSimple = (value) =>
  typeof value === "number" || typeof value === "boolean" || typeof value === "string" || value instanceof Vector;

const isSame = (a, b) => Object.is(a, b) || (a instanceof Vector && a.equals(b));

/** The fields that the inspector could show, with their values. */
function simpleFields(self) {
  const fields = new Map();
  for (const [name, value] of Object.entries(self)) {
    if (isSimple(value)) fields.set(name, value instanceof Vector ? value.copy() : value);
  }
  return fields;
}

function setUp(state, self) {
  // Not a field of its own, so it is neither copied nor shown.
  Object.defineProperty(self, "entity", {
    value: state.entity,
    configurable: true,
    enumerable: false,
    writable: false,
  });
  state.self = self;
  stateOf.set(self, state);
}

function applyValues(state) {
  for (const [name, value] of Object.entries(state.values ?? {})) {
    const before = state.self[name];
    if (isUsable(before, value)) state.self[name] = given(before, value);
  }
  fillSlots(state);
}

function make(state, type) {
  const before = current;
  current = state;
  try {
    const self = new type();
    if (!usual.has(type)) usual.set(type, simpleFields(self));
    setUp(state, self);
    applyValues(state);
  } catch (problem) {
    fail(state, problem);
  }
  current = before;
}

/** Gives a script that is in use the newest version of its class. */
function renew(state, type) {
  const self = state.self;
  const old = usual.get(Object.getPrototypeOf(self).constructor) ?? new Map();
  const kept = Object.entries(self);
  const oldType = Object.getPrototypeOf(self);
  const before = current;
  current = state;
  try {
    Object.setPrototypeOf(self, type.prototype);
    adopting = self;
    let made = self;
    try {
      new type();
    } catch (problem) {
      adopting = null;
      if (!(problem instanceof TypeError)) throw problem;
      // A class in between that did not change has #private fields, which
      // cannot be made twice on one object. Then it has to be another one.
      made = new type();
    }
    const fresh = simpleFields(made);
    usual.set(type, fresh);
    for (const [name, value] of kept) {
      // What nobody changed gets the value of the new version.
      const untouched = old.has(name) && fresh.has(name) && isSame(old.get(name), value);
      if (!untouched) made[name] = value;
    }
    setUp(state, made);
    applyChangedValues(state, kept);
  } catch (problem) {
    adopting = null;
    Object.setPrototypeOf(self, oldType);
    fail(state, problem);
  }
  current = before;
}

/** Settings from the inspector stay, unless the script changed them. */
function applyChangedValues(state, kept) {
  const had = new Map(kept);
  for (const [name, value] of Object.entries(state.values ?? {})) {
    const before = state.self[name];
    if ((!had.has(name) || isSame(had.get(name), value)) && isUsable(before, value)) {
      state.self[name] = given(before, value);
    }
  }
  fillSlots(state);
}

/** The scripts of an object. Created now if the object is new. */
function scriptsOf(object) {
  const known = byObject.get(object);
  if (known) return known;
  const wanted = ask(ops.scripts, [object]);
  if (!wanted) return [];
  const list = [];
  byObject.set(object, list);
  for (const { file, values } of wanted) {
    const state = { file, entity: object, values, self: null, started: false, failed: false, tasks: null };
    state.isPage = usesThree(file);
    list.push(state);
    order.push(state);
    const type = classOf(file);
    if (type) make(state, type);
  }
  return list;
}

const label = (file) => /([^/.]*)[^/]*$/.exec(file)[1];

/** `wanted` is a class, or the name of a file with or without folder. */
function isWanted(state, wanted) {
  if (typeof wanted === "function") {
    return state.self instanceof wanted || fileOf.get(wanted) === state.file;
  }
  return state.file === wanted || label(state.file) === wanted;
}

// ------------------------------------------------------------- for the engine

let position = 0; // in `order`, to go on after a script was stopped

return {
  create(...ids) {
    ids.map(received).forEach(scriptsOf);
  },

  run(method, delta, from) {
    const name = camel(method);
    // Scripts can add others while they run.
    for (let index = from; index < order.length; index++) {
      position = index;
      const state = order[index];
      if (!state.self || state.failed || resting.has(state.entity)) continue;
      if (method === "start") {
        if (!state.started) {
          state.started = true;
          if (state.self.start) guarded(state, state.self.start);
        }
      } else if (state.started) {
        if (method === "update") runTasks(state, delta);
        const run = state.self[name];
        if (run && !state.failed) guarded(state, run, delta);
      }
    }
  },

  /** The engine stopped whatever was running. Returns where to go on. */
  blame(problem, isKnown) {
    if (current) {
      fail(current, problem);
      current.stopped = true;
    } else if (!isKnown) {
      // No script ran yet, but one was being read.
      call(ops.report, [loading[0] ?? "", describe(problem)]);
    }
    current = null;
    adopting = null;
    loading.length = 0;
    return position + 1;
  },

  /** Scripts of objects that are not active do nothing. */
  rest(...ids) {
    resting = new Set(ids.map(received));
  },

  deliver(target, method, ...values) {
    if (resting.has(received(target))) return;
    const name = camel(method);
    const all = values.map(received);
    for (const state of [...(byObject.get(received(target)) ?? [])]) {
      const run = state.started && !state.failed && state.self?.[name];
      if (typeof run === "function") guarded(state, run, ...all);
    }
  },

  /** Forgets objects that are gone. */
  drop(...ids) {
    const gone = new Set(ids.map(received));
    gone.forEach((object) => byObject.delete(object));
    const leaving = order.filter((state) => gone.has(state.entity));
    order = order.filter((state) => !gone.has(state.entity));
    leaving.forEach(leavePage);
    if (leaving.includes(host)) host = order.findLast(runsPage) ?? null;
  },

  /** Loads changed files again, and those that use them. */
  reload(...files) {
    const old = new Set();
    const mark = (file) => {
      if (old.has(file)) return;
      old.add(file);
      users.get(file)?.forEach(mark);
    };
    files.forEach(mark);
    old.forEach((file) => broken.delete(file));
    // Whatever was wrong with these may be right now.
    [...broken.keys()].forEach(mark);
    for (const file of old) {
      loaded.delete(file);
      codes.delete(file);
    }
    threes.clear();
    for (const file of old) {
      if (!classes.has(file)) continue;
      const previous = classes.get(file);
      classes.delete(file);
      const type = classOf(file);
      if (!type) {
        // Keep going with the version that worked.
        classes.set(file, previous);
        continue;
      }
      for (const state of order) {
        if (state.file !== file) continue;
        state.failed = state.stopped = false;
        state.isPage = usesThree(file);
        if (state.isPage) leavePage(state);
        if (type.isProgram) {
          state.started = false;
          state.tasks = null;
          make(state, type);
        } else if (state.self) renew(state, type);
        else make(state, type);
      }
      call(ops.log, ["info", `${file} was loaded again`]);
    }
  },

  /** What a browser does between two pictures. Tells whether files load. */
  page() {
    return page ? page.frame() : false;
  },

  /** One step of a worker, which has no page and no objects. See `worker.rs`. */
  worker(step, ...values) {
    host ??= { file: "", isWorker: true };
    page ??= { names: {} };
    return load("engine:three/worker.js").values[step](...values.map(received));
  },

  /** A promise ended with a mistake that nobody caught. */
  rejected(problem) {
    engine.report(host, problem);
  },

  /** What the editor offers to change. Names starting with _ are private. */
  properties(file) {
    const type = classOf(file);
    if (!type || broken.has(file)) return null;
    try {
      const self = new type();
      const shown = [];
      for (const [name, value] of Object.entries(self)) {
        if (name[0] === "_") continue;
        if (isSimple(value)) shown.push({ name, value });
        else if (value instanceof Slot) shown.push({ name, kind: "object", value: value.name });
        else if (value instanceof Event) shown.push({ name, kind: "event" });
      }
      for (let part = type.prototype; part && part !== Script.prototype; part = Object.getPrototypeOf(part)) {
        for (const [name, { value }] of Object.entries(Object.getOwnPropertyDescriptors(part))) {
          if (typeof value === "function") shown.push({ name, kind: "function" });
        }
      }
      return sent(shown);
    } catch (problem) {
      call(ops.report, [file, describe(problem)]);
      return null;
    }
  },
};
})
