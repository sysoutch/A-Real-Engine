// How pages reach servers and other players: `fetch`, `WebSocket` and
// `RTCPeerConnection`, as browsers have them. The engine tells once per frame
// what happened. Handlers run then, so they can use everything else too.

const PARCEL = 19;

export const tell = (name, ...values) => $engine.wires(name, ...values);
/** Those that something can still happen to, by their numbers. */
export const wires = new Map();

const bytesOf = (data) => {
  if (data instanceof ArrayBuffer) return new Uint8Array(data);
  if (ArrayBuffer.isView(data)) return new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
  return null;
};
/** Hands bytes over for the next command. */
const pack = (bytes) => $engine.pour(PARCEL, [bytes]);
/** What came with news: text, or bytes as an ArrayBuffer. */
const unpack = (news) => {
  if (news.text !== undefined && news.text !== null) return news.text;
  const bytes = $engine.pull("wires", "", news.bytes);
  return bytes.byteLength === bytes.buffer.byteLength ? bytes.buffer : bytes.slice().buffer;
};
const mistake = (name, text) => Object.assign(new Error(text), { name });

// ------------------------------------------------------- text, bytes, chance

class Encoder {
  encoding = "utf-8";
  encode(text = "") {
    const bytes = [];
    for (const letter of String(text)) {
      let code = letter.codePointAt(0);
      if (code >= 0xd800 && code < 0xe000) code = 0xfffd;
      if (code < 0x80) bytes.push(code);
      else if (code < 0x800) bytes.push(0xc0 | code >> 6, 0x80 | code & 63);
      else if (code < 0x10000) bytes.push(0xe0 | code >> 12, 0x80 | code >> 6 & 63, 0x80 | code & 63);
      else bytes.push(0xf0 | code >> 18, 0x80 | code >> 12 & 63, 0x80 | code >> 6 & 63, 0x80 | code & 63);
    }
    return Uint8Array.from(bytes);
  }
}

class Decoder {
  encoding = "utf-8";
  constructor(name = "utf-8") {
    if (!/^utf-?8$/i.test(name)) throw new RangeError(`only text in UTF-8 can be read here, not ${name}`);
  }
  decode(data) {
    const bytes = data ? bytesOf(data) : [];
    const parts = [];
    let text = [];
    let at = bytes[0] === 0xef && bytes[1] === 0xbb && bytes[2] === 0xbf ? 3 : 0;
    while (at < bytes.length) {
      const first = bytes[at++];
      const more = first < 0x80 ? 0 : first >= 0xc2 && first < 0xe0 ? 1 : first >= 0xe0 && first < 0xf0 ? 2 : first >= 0xf0 && first < 0xf5 ? 3 : -1;
      let code = more > 0 ? first & (0x3f >> more) : first;
      let left = more;
      while (left > 0 && (bytes[at] & 0xc0) === 0x80) {
        code = code << 6 | bytes[at++] & 63;
        left--;
      }
      const least = [0, 0x80, 0x800, 0x10000][more];
      const isWrong = left !== 0 || code < least || code > 0x10ffff || (code >= 0xd800 && code < 0xe000);
      text.push(isWrong ? 0xfffd : code);
      if (text.length === 4096) {
        parts.push(String.fromCodePoint(...text));
        text = [];
      }
    }
    return parts.join("") + String.fromCodePoint(...text);
  }
}

/** For what else hands text and bytes over. */
export const hand = { pack, encode: (text) => new Encoder().encode(text), decode: (bytes) => new Decoder().decode(bytes) };

const LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
function toBase64(text) {
  let result = "";
  const codes = Array.from(String(text), (letter) => letter.charCodeAt(0));
  if (codes.some((code) => code > 255)) throw mistake("InvalidCharacterError", "btoa takes only letters up to 255");
  for (let at = 0; at < codes.length; at += 3) {
    const all = codes[at] << 16 | (codes[at + 1] ?? 0) << 8 | (codes[at + 2] ?? 0);
    const four = [18, 12, 6, 0].map((shift) => LETTERS[all >> shift & 63]);
    result += four.map((letter, index) => (index > codes.length - at ? "=" : letter)).join("");
  }
  return result;
}
function fromBase64(text) {
  const letters = String(text).replace(/\s/g, "").replace(/={1,2}$/, "");
  if (/[^A-Za-z0-9+/]/.test(letters) || letters.length % 4 === 1) throw mistake("InvalidCharacterError", "this is not base64");
  let result = "", all = 0, bits = 0;
  for (const letter of letters) {
    all = (all << 6 | LETTERS.indexOf(letter)) & 0xffffff;
    bits += 6;
    if (bits >= 8) result += String.fromCharCode(all >> (bits -= 8) & 255);
  }
  return result;
}

const crypto = {
  getRandomValues(list) {
    const bytes = bytesOf(list);
    if (!bytes || bytes.length > 65536) throw mistake("QuotaExceededError", "getRandomValues fills lists of up to 65536 bytes");
    bytes.set($engine.pull("wires", "random", bytes.length));
    return list;
  },
  randomUUID() {
    const bytes = crypto.getRandomValues(new Uint8Array(16));
    bytes[6] = bytes[6] & 15 | 64;
    bytes[8] = bytes[8] & 63 | 128;
    const hex = Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");
    return hex.replace(/^(.{8})(.{4})(.{4})(.{4})/, "$1-$2-$3-$4-");
  },
};

const PORTS = { "http:": "80", "https:": "443", "ws:": "80", "wss:": "443" };
const PARTS = /^([a-z][a-z0-9+.-]*:)\/\/(?:([^/?#@]*)@)?(\[[^\]]*\]|[^/?#:]*)(?::(\d*))?([^?#]*)(\?[^#]*)?(#.*)?$/i;

/** Addresses of servers. */
const addresses = (Query) => class URL {
  constructor(text, base) {
    let whole = String(text).trim();
    let parts = PARTS.exec(whole);
    if (!parts && base !== undefined) {
      const from = new URL(base);
      const place = from.href.slice(0, from.href.indexOf("/", from.protocol.length + 2));
      const folder = from.pathname.slice(0, from.pathname.lastIndexOf("/") + 1);
      if (whole.startsWith("//")) whole = from.protocol + whole;
      else if (whole.startsWith("/")) whole = place + whole;
      else if (whole.startsWith("?")) whole = place + from.pathname + whole;
      else if (whole.startsWith("#") || !whole) whole = place + from.pathname + from.search + whole;
      else whole = place + folder + whole;
      parts = PARTS.exec(whole);
    }
    if (!parts) throw new TypeError(`\`${text}\` is not a whole address`);
    const [, protocol, user = "", hostname, port = "", path, search = "", hash = ""] = parts;
    this.protocol = protocol.toLowerCase();
    [this.username, this.password = ""] = user.split(":");
    this.hostname = hostname.toLowerCase();
    this.port = port === PORTS[this.protocol] ? "" : port;
    const kept = [];
    const steps = path.split("/").slice(1);
    steps.forEach((step, index) => {
      const isLast = index === steps.length - 1;
      if (step === "..") kept.pop();
      else if (step !== ".") kept.push(step);
      if (isLast && (step === ".." || step === ".")) kept.push("");
    });
    this.pathname = `/${kept.join("/")}`.replaceAll(" ", "%20");
    this.hash = hash === "#" ? "" : hash;
    this.searchParams = new Query(search);
    this._search = search === "?" ? "" : search;
    this._asked = this.searchParams.toString();
  }
  get search() {
    // As it was written, until somebody changes it.
    const asked = this.searchParams.toString();
    return asked === this._asked ? this._search : asked && `?${asked}`;
  }
  set search(text) {
    this.searchParams = new Query(String(text));
    this._asked = null;
  }
  get host() { return this.port ? `${this.hostname}:${this.port}` : this.hostname; }
  get origin() { return `${this.protocol}//${this.host}`; }
  get href() {
    const user = this.username && `${this.username}${this.password && `:${this.password}`}@`;
    return `${this.protocol}//${user}${this.host}${this.pathname}${this.search}${this.hash}`;
  }
  toString() { return this.href; }
  toJSON() { return this.href; }
  static canParse(text, base) {
    try { return Boolean(new this(text, base)); } catch { return false; }
  }
};

// --------------------------------------------------------------------- fetch

class Headers {
  constructor(from = []) {
    this.all = new Map();
    for (const [name, value] of from[Symbol.iterator] ? from : Object.entries(from)) this.append(name, value);
  }
  append(name, value) { this.all.set(String(name).toLowerCase(), this.has(name) ? `${this.get(name)}, ${value}` : String(value)); }
  set(name, value) { this.all.set(String(name).toLowerCase(), String(value)); }
  get(name) { return this.all.get(String(name).toLowerCase()) ?? null; }
  has(name) { return this.all.has(String(name).toLowerCase()); }
  delete(name) { this.all.delete(String(name).toLowerCase()); }
  forEach(visit) { this.all.forEach((value, name) => visit(value, name, this)); }
  keys() { return this.all.keys(); }
  values() { return this.all.values(); }
  entries() { return this.all.entries(); }
  [Symbol.iterator]() { return this.all.entries(); }
}

class Response {
  constructor(body = null, { status = 200, statusText = "", headers = [], url = "" } = {}) {
    Object.assign(this, { status, statusText, headers: new Headers(headers), url, bodyUsed: false });
    this._body = typeof body === "string" ? new Encoder().encode(body) : bytesOf(body) ?? new Uint8Array(0);
  }
  get ok() { return this.status >= 200 && this.status < 300; }
  _take() {
    if (this.bodyUsed) return Promise.reject(new TypeError("this answer was read already. Use clone() before"));
    this.bodyUsed = true;
    return Promise.resolve(this._body);
  }
  bytes() { return this._take(); }
  arrayBuffer() { return this._take().then((bytes) => bytes.slice().buffer); }
  text() { return this._take().then((bytes) => new Decoder().decode(bytes)); }
  json() { return this.text().then(JSON.parse); }
  clone() { return new Response(this._body, this); }
}

const isAddress = (text) => /^https?:\/\//i.test(text);
function ask(wanted, { method = "GET", headers = [], body = null, signal } = {}) {
  const address = String(wanted);
  if (!isAddress(address)) {
    return Promise.reject(new TypeError(`\`${address}\` cannot be fetched, only addresses that start with https://. For files of the project, use the loaders of three.js, or import a .js file with the data`));
  }
  return new Promise((done, failed) => {
    if (signal?.aborted) return void failed(signal.reason);
    const list = new Headers(headers);
    let bytes = bytesOf(body);
    if (!bytes && body !== null && body !== undefined) {
      if (!list.has("content-type")) list.set("content-type", "text/plain;charset=UTF-8");
      bytes = new Encoder().encode(String(body));
    }
    pack(bytes ?? new Uint8Array(0));
    const id = tell("fetch", method.toUpperCase(), address, [...list]);
    wires.set(id, {
      owner: $engine.owner(),
      hear(news) {
        if (news.kind !== "answer") return failed(new TypeError(`${address}: ${news.why}`));
        const { status, reason, headers, address: url } = news;
        done(new Response(unpack(news), { status, statusText: reason, headers, url }));
      },
    });
    signal?.addEventListener("abort", () => {
      if (!wires.delete(id)) return;
      tell("drop", id);
      failed(signal.reason);
    });
  });
}

// ---------------------------------------------------------------- connections

export function connections({ Target, PageEvent, Query }) {
  const happen = (target, type, values) => target.dispatchEvent(new PageEvent(type, { bubbles: false, cancelable: false, ...values }));

  class AbortSignal extends Target {
    aborted = false;
    reason = undefined;
    throwIfAborted() { if (this.aborted) throw this.reason; }
  }
  class AbortController {
    signal = new AbortSignal();
    abort(reason = mistake("AbortError", "this was stopped")) {
      if (this.signal.aborted) return;
      Object.assign(this.signal, { aborted: true, reason });
      happen(this.signal, "abort");
    }
  }

  class WebSocket extends Target {
    static CONNECTING = 0;
    static OPEN = 1;
    static CLOSING = 2;
    static CLOSED = 3;
    CONNECTING = 0;
    OPEN = 1;
    CLOSING = 2;
    CLOSED = 3;
    readyState = 0;
    bufferedAmount = 0;
    protocol = "";
    extensions = "";
    binaryType = "arraybuffer";
    constructor(address) {
      super();
      this.url = String(address).replace(/^http/i, "ws");
      if (!/^wss?:\/\//i.test(this.url)) throw mistake("SyntaxError", `\`${address}\` is not an address of a WebSocket, which starts with wss://`);
      this._id = tell("socket", this.url);
      wires.set(this._id, { owner: $engine.owner(), hear: (news) => this._hears(news) });
    }
    _hears(news) {
      if (news.kind === "open") {
        if (this.readyState !== 0) return;
        this.readyState = 1;
        happen(this, "open");
      } else if (news.kind === "message") {
        if (this.readyState === 1) happen(this, "message", { data: unpack(news), origin: this.url });
      } else {
        this.readyState = 3;
        wires.delete(this._id);
        const wasClean = news.code !== 1006;
        if (!wasClean) happen(this, "error", { message: news.why });
        happen(this, "close", { code: news.code, reason: news.why, wasClean });
      }
    }
    send(data) {
      if (this.readyState === 0) throw mistake("InvalidStateError", "this WebSocket is not open yet. Wait for its event `open`");
      if (this.readyState !== 1) return;
      const bytes = bytesOf(data);
      if (!bytes) return void tell("send", this._id, String(data));
      pack(bytes);
      tell("send", this._id);
    }
    close(code = 1000, reason = "") {
      if (this.readyState >= 2) return;
      this.readyState = 2;
      tell("close", this._id, code, String(reason));
    }
  }

  class RTCDataChannel extends Target {
    readyState = "connecting";
    binaryType = "arraybuffer";
    bufferedAmountLowThreshold = 0;
    protocol = "";
    negotiated = false;
    constructor(owner, label, { ordered = true, maxRetransmits = null } = {}) {
      super();
      Object.assign(this, { label, ordered, maxRetransmits, id: owner._channels.size });
      Object.defineProperty(this, "_owner", { value: owner });
    }
    /** What waits to be sent, in all channels of the connection together. */
    get bufferedAmount() { return this.readyState === "open" ? tell("waiting", this._owner._id) ?? 0 : 0; }
    send(data) {
      if (this.readyState !== "open") throw mistake("InvalidStateError", `the channel ${this.label} is not open`);
      const bytes = bytesOf(data);
      let size = bytes?.length ?? String(data).length;
      // Letters take up to three bytes.
      if (!bytes && size * 3 > LARGEST) size = new Encoder().encode(data).length;
      if (size > LARGEST) throw new TypeError(`a message can have ${LARGEST} bytes at most`);
      if (!bytes) return void tell("send", this._owner._id, this.label, String(data));
      pack(bytes);
      tell("send", this._owner._id, this.label);
    }
    close() {
      // Both sides only know the whole connection, so this side stops to listen.
      this._ends();
    }
    _ends() {
      if (this.readyState === "closed") return;
      this.readyState = "closed";
      happen(this, "close");
    }
  }
  const LARGEST = 256 * 1024;

  class RTCSessionDescription {
    constructor({ type, sdp = "" }) { Object.assign(this, { type, sdp }); }
    toJSON() { return { type: this.type, sdp: this.sdp }; }
  }
  class RTCIceCandidate {
    constructor({ candidate = "", sdpMid = "0", sdpMLineIndex = 0 } = {}) { Object.assign(this, { candidate, sdpMid, sdpMLineIndex }); }
    toJSON() { return { candidate: this.candidate, sdpMid: this.sdpMid, sdpMLineIndex: this.sdpMLineIndex }; }
  }

  class RTCPeerConnection extends Target {
    connectionState = "new";
    iceConnectionState = "new";
    iceGatheringState = "new";
    signalingState = "stable";
    localDescription = null;
    remoteDescription = null;
    constructor({ iceServers = [], iceTransportPolicy = "all" } = {}) {
      super();
      const servers = iceServers.flatMap(({ urls }) => urls).filter((address) => /^stuns?:/.test(address));
      const relays = iceServers.map(({ urls, username = "", credential = "" }) =>
        [String(username), String(credential), ...[urls].flat().filter((address) => /^turns?:/.test(address))]);
      const ways = [servers, relays.filter((relay) => relay.length > 2), iceTransportPolicy === "relay"];
      const hidden = { _id: tell("link", ...ways), _channels: new Map(), _candidates: [], _waiting: [], _made: null };
      for (const [name, value] of Object.entries(hidden)) Object.defineProperty(this, name, { value, writable: true });
      wires.set(this._id, { owner: $engine.owner(), hear: (news) => this._hears(news), look: () => this._looks() });
    }
    createDataChannel(label, options) {
      if (this._offered) throw mistake("InvalidStateError", "all channels have to be there before createOffer()");
      const channel = new RTCDataChannel(this, String(label), options);
      this._channels.set(channel.label, channel);
      return channel;
    }
    _description() {
      if (this._made) return Promise.resolve(this._made);
      return new Promise((done, failed) => this._waiting.push({ done, failed }));
    }
    createOffer() {
      if (!this._offered) {
        Object.defineProperty(this, "_offered", { value: true });
        const channels = [...this._channels.values()];
        tell("offer", this._id, channels.map(({ label, ordered, maxRetransmits }) => [label, ordered, maxRetransmits]));
      }
      return this._description();
    }
    createAnswer() {
      if (this.remoteDescription?.type !== "offer") return Promise.reject(mistake("InvalidStateError", "there is no offer to answer"));
      return this._description();
    }
    async setLocalDescription(description) {
      const isAnswer = this.remoteDescription?.type === "offer";
      this.localDescription = new RTCSessionDescription(description ?? await (isAnswer ? this.createAnswer() : this.createOffer()));
      this._signals(isAnswer ? "stable" : "have-local-offer");
      this._tells();
    }
    async setRemoteDescription(description) {
      this.remoteDescription = new RTCSessionDescription(description);
      const isOffer = description.type === "offer";
      tell("describe", this._id, isOffer, description.sdp);
      this._signals(isOffer ? "have-remote-offer" : "stable");
    }
    async addIceCandidate(candidate) {
      const text = typeof candidate === "string" ? candidate : candidate?.candidate;
      // An empty one only says that there are no more.
      if (text) tell("candidate", this._id, text);
    }
    _signals(state) {
      if (this.signalingState === state) return;
      this.signalingState = state;
      happen(this, "signalingstatechange");
    }
    _changes(state) {
      if (this.connectionState === state) return;
      this.connectionState = state;
      this.iceConnectionState = { connecting: "checking" }[state] ?? state;
      happen(this, "iceconnectionstatechange");
      happen(this, "connectionstatechange");
    }
    /** Addresses of this side are only told once the page knows its description. */
    _tells() {
      if (!this.localDescription) return;
      this.iceGatheringState = "gathering";
      for (const candidate of this._candidates.splice(0)) happen(this, "icecandidate", { candidate: new RTCIceCandidate({ candidate }) });
    }
    _hears(news) {
      if (news.kind === "description") {
        this._made = new RTCSessionDescription({ type: news.is_offer ? "offer" : "answer", sdp: news.sdp });
        this._waiting.splice(0).forEach(({ done }) => done(this._made));
        this._changes("connecting");
      } else if (news.kind === "candidate") {
        this._candidates.push(news.text);
        this._tells();
      } else if (news.kind === "connected") {
        this._changes("connected");
      } else if (news.kind === "open") {
        let channel = this._channels.get(news.label);
        const isNew = !channel;
        if (isNew) {
          channel = new RTCDataChannel(this, news.label);
          this._channels.set(news.label, channel);
        }
        if (channel.readyState !== "connecting") return;
        channel.readyState = "open";
        if (isNew) happen(this, "datachannel", { channel });
        happen(channel, "open");
      } else if (news.kind === "message") {
        const channel = this._channels.get(news.label);
        if (channel?.readyState === "open") happen(channel, "message", { data: unpack(news) });
      } else {
        this._end("failed", news.why);
      }
    }
    /** Says it when little waits to be sent again. */
    _looks() {
      const channels = [...this._channels.values()].filter((channel) => channel.readyState === "open");
      if (!channels.length) return;
      const waits = tell("waiting", this._id) ?? 0;
      for (const channel of channels) {
        const isMuch = waits > channel.bufferedAmountLowThreshold;
        if (channel._much && !isMuch) happen(channel, "bufferedamountlow");
        if (channel._much !== isMuch) Object.defineProperty(channel, "_much", { value: isMuch, configurable: true });
      }
    }
    _end(state, why) {
      wires.delete(this._id);
      this._waiting.splice(0).forEach(({ failed }) => failed(mistake("OperationError", why)));
      this._channels.forEach((channel) => channel._ends());
      this._changes(state);
    }
    /** What the page itself ends, only its channels hear of. */
    close() {
      if (this.signalingState === "closed") return;
      tell("drop", this._id);
      this.signalingState = "closed";
      this.connectionState = this.iceConnectionState = "closed";
      this._end("closed", "this connection was closed");
    }
    /** Nothing is measured, but pages that ask can go on. */
    getStats() { return Promise.resolve(new Map()); }
  }

  const names = { WebSocket, RTCPeerConnection, RTCDataChannel, RTCSessionDescription, RTCIceCandidate };
  const missing = {
    AbortController, AbortSignal, Headers, Response, crypto,
    URL: addresses(Query), TextEncoder: Encoder, TextDecoder: Decoder, btoa: toBase64, atob: fromBase64,
    queueMicrotask: (run) => void Promise.resolve().then(run),
  };
  // Browsers have these, and theirs are better.
  for (const [name, value] of Object.entries(missing)) if (typeof globalThis[name] === "undefined") names[name] = value;
  const browsers = globalThis.fetch;
  names.fetch = typeof browsers === "function"
    ? (address, options) => (isAddress(String(address?.url ?? address)) ? browsers.call(globalThis, address, options) : ask(address))
    : ask;

  return {
    names,
    /** Once per frame. */
    frame() {
      if (!wires.size) return;
      for (const news of tell("news")) {
        const wire = wires.get(news.id);
        if (wire) $engine.run(wire.owner, null, wire.hear, news);
      }
      for (const wire of [...wires.values()]) wire.look?.();
    },
    /** Ends those of a script. */
    drop(owner) {
      for (const [id, wire] of wires) {
        if (wire.owner !== owner) continue;
        wires.delete(id);
        if (wire.end) wire.end();
        else tell("drop", id);
      }
    },
  };
}
