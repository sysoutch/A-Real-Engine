// Events as browsers have them, for pages and for workers, which have no page.

/** What the page adds: its time, and which elements an event passes. */
export const around = { time: () => 0, path: (target) => [target] };

export class PageEvent {
  constructor(type, values = {}) {
    this.type = type;
    this.bubbles = true;
    this.cancelable = true;
    this.defaultPrevented = false;
    this.target = this.currentTarget = null;
    this.timeStamp = around.time();
    Object.assign(this, values);
    // Whether the player did it, or the browser. Some pages do not listen to the rest.
    this.isTrusted = true;
  }
  preventDefault() { this.defaultPrevented = true; }
  stopPropagation() { this._stopped = true; }
  stopImmediatePropagation() { this._stopped = this._ended = true; }
  composedPath() { return around.path(this.target); }
  getModifierState(name) { return this[`${name.toLowerCase()}Key`] === true; }
}

export class Target {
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
    for (const target of event.bubbles ? around.path(this) : [this]) {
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
      if (typeof one.listener === "function") $engine.run(one.owner, this, one.listener, event);
      else $engine.run(one.owner, one.listener, one.listener.handleEvent, event);
      if (event._ended) return;
    }
    const own = this[`on${event.type}`];
    if (typeof own === "function") $engine.run($engine.owner(), this, own, event);
  }
}

// What follows the ? of an address. There is none here, but pages ask for it.
export class Query {
  constructor(from = "") {
    const pairs = typeof from === "string"
      ? from.replace(/^\?/, "").split("&").filter(Boolean).map((pair) => {
        const [name, ...value] = pair.split("=");
        return [name, value.join("=")].map((text) => decodeURIComponent(text.replaceAll("+", " ")));
      })
      : [...(from[Symbol.iterator] ? from : Object.entries(from))];
    this.pairs = pairs.map(([name, value]) => [String(name), String(value)]);
  }
  get size() { return this.pairs.length; }
  get(name) { return this.pairs.find((pair) => pair[0] === name)?.[1] ?? null; }
  getAll(name) { return this.pairs.filter((pair) => pair[0] === name).map((pair) => pair[1]); }
  has(name) { return this.pairs.some((pair) => pair[0] === name); }
  append(name, value) { this.pairs.push([String(name), String(value)]); }
  delete(name) { this.pairs = this.pairs.filter((pair) => pair[0] !== name); }
  set(name, value) {
    const old = this.pairs.find((pair) => pair[0] === name);
    this.pairs = this.pairs.filter((pair) => pair === old || pair[0] !== name);
    if (old) old[1] = String(value);
    else this.append(name, value);
  }
  forEach(visit) { this.pairs.forEach(([name, value]) => visit(value, name, this)); }
  keys() { return this.pairs.map((pair) => pair[0]).values(); }
  values() { return this.pairs.map((pair) => pair[1]).values(); }
  entries() { return this.pairs.map((pair) => [...pair]).values(); }
  [Symbol.iterator]() { return this.entries(); }
  toString() { return this.pairs.map((pair) => pair.map(encodeURIComponent).join("=")).join("&"); }
}
