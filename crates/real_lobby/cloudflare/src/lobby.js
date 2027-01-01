// The same lobby as the program real_lobby, and it speaks the same language
// (crates/real_net/src/lobby/mod.rs): the host gets a code, others join with it, and the
// lobby passes their first messages on. Then they talk directly, and it has nothing to do.
import { DurableObject } from 'cloudflare:workers';
import { Relays } from './relays.js';

// Letters and digits that nobody mistakes for others.
const LETTERS = 'ACDEFGHJKLMNPQRTUVWXY34679';
const CODE_LENGTH = 5;
const LARGEST_TEXT = 16 * 1024;
const LONGEST_NAME = 100;
const LARGEST_NUMBER = 0xffffffff;
const MOST_GUESTS = 0xffff;
// Who only opens a connection and says nothing useful has to leave.
const TIME_TO_SAY_MS = 15_000;
// A guest is connected to its host long before that.
const TIME_TO_JOIN_MS = 60_000;
// Texts per second, and how many at once.
const USUAL_RATE = 20;
const MOST_AT_ONCE = 100;
// A host that waits for long gets a new login for the relay with the next guest.
const LOGIN_GETS_OLD_MS = 60 * 60_000;
const MOST_CONNECTIONS = 2000;
const MOST_FROM_ONE_ADDRESS = 40;
const DONE = 1000;

const words = (text, between) => (text ?? '').split(between).map((word) => word.trim()).filter(Boolean);
const tidyCode = (code) => code.replace(/[^a-z0-9]/gi, '').toUpperCase();
const isCode = (code) => code?.length === CODE_LENGTH && [...code].every((letter) => LETTERS.includes(letter));
const isNumber = (value, most) => Number.isInteger(value) && value >= 0 && value <= most;

// Chosen by chance: after a rest, nobody remembers which numbers were used before.
function newNumber(isTaken) {
  for (;;) {
    const [number] = crypto.getRandomValues(new Uint32Array(1));
    if (number > 0 && !isTaken(number)) return number;
  }
}

export class Lobby extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    this.servers = words(env.STUN, ' ');
    this.games = words(env.GAMES, ',');
    this.relays = new Relays(env);
    // Who is here, by number: { socket, id, address, since, role, code, … }. Everything but
    // the socket is also attached to the socket, because the lobby forgets its memory while
    // it rests. The sockets stay open meanwhile, and resting costs nothing.
    this.visitors = new Map();
    this.hosts = new Map();
    for (const socket of ctx.getWebSockets()) {
      const kept = socket.deserializeAttachment();
      if (kept && socket.readyState === WebSocket.OPEN) this.remember({ ...kept, socket });
    }
    // How many texts somebody may still send. It may begin anew after a rest.
    this.rates = new Map();
  }

  remember(visitor) {
    this.visitors.set(visitor.id, visitor);
    if (visitor.role === 'host') this.hosts.set(visitor.code, visitor);
  }

  keep(visitor, changes) {
    Object.assign(visitor, changes);
    const { socket, ...kept } = visitor;
    socket.serializeAttachment(kept);
    this.remember(visitor);
  }

  async fetch(request) {
    const address = request.headers.get('CF-Connecting-IP') ?? '';
    const fromThere = [...this.visitors.values()].filter((one) => one.address === address).length;
    if (this.visitors.size >= MOST_CONNECTIONS || fromThere >= MOST_FROM_ONE_ADDRESS) {
      return new Response('Too many connections', { status: 429 });
    }
    const { 0: theirs, 1: socket } = new WebSocketPair();
    this.ctx.acceptWebSocket(socket);
    const id = newNumber((number) => this.visitors.has(number));
    this.keep({ socket }, { id, address, since: Date.now(), role: null });
    await this.wakeIn(TIME_TO_SAY_MS);
    return new Response(null, { status: 101, webSocket: theirs });
  }

  // Sets the alarm, unless it rings earlier anyway.
  async wakeIn(wait) {
    const at = Date.now() + wait;
    const next = await this.ctx.storage.getAlarm();
    if (next === null || next > at) await this.ctx.storage.setAlarm(at);
  }

  // Sends those away who take too long.
  async alarm() {
    const now = Date.now();
    let next = Infinity;
    for (const visitor of [...this.visitors.values()]) {
      if (visitor.role === 'host') continue;
      const end = visitor.since + (visitor.role ? TIME_TO_JOIN_MS : TIME_TO_SAY_MS);
      if (end <= now) this.leave(visitor);
      else next = Math.min(next, end);
    }
    if (next < Infinity) await this.ctx.storage.setAlarm(next);
  }

  async webSocketMessage(socket, text) {
    const visitor = this.visitors.get(socket.deserializeAttachment()?.id);
    if (!visitor) return;
    if (this.isTooFast(visitor.id)) return this.refuse(visitor, 'too many messages');
    let ask;
    try {
      ask = typeof text === 'string' && text.length <= LARGEST_TEXT && JSON.parse(text);
    } catch { /* not understood, as below */ }
    // { "pass": { … } }: one word, and what belongs to it.
    const [[what, value] = []] = Object.entries(ask || {});
    const answer = { host: this.host, join: this.join, pass: this.pass, forget: this.forget, open: this.open }[what];
    if (!answer) return this.refuse(visitor, 'this was not understood. Is the game newer than the lobby?');
    await answer.call(this, visitor, value ?? {});
  }

  webSocketClose(socket) { this.gone(socket); }

  webSocketError(socket) { this.gone(socket); }

  gone(socket) {
    const visitor = this.visitors.get(socket.deserializeAttachment()?.id);
    if (visitor) this.leave(visitor);
  }

  isTooFast(id) {
    const now = Date.now();
    const rate = this.rates.get(id) ?? { may: MOST_AT_ONCE, at: now };
    rate.may = Math.min(MOST_AT_ONCE, rate.may + (now - rate.at) / 1000 * USUAL_RATE) - 1;
    rate.at = now;
    this.rates.set(id, rate);
    return rate.may < 0;
  }

  async host(visitor, { game, guests, code }) {
    if (visitor.role || typeof game !== 'string' || !isNumber(guests, MOST_GUESTS)) return this.nonsense(visitor);
    if (game.length > LONGEST_NAME || (this.games.length && !this.games.includes(game))) {
      return this.refuse(visitor, 'this lobby is for other games');
    }
    const relays = await this.relays.get();
    // While it waited, this one may have left or said something else.
    if (!this.visitors.has(visitor.id)) return;
    if (visitor.role) return this.nonsense(visitor);
    // The code from before, after the way to the lobby broke.
    const own = isCode(code) && !this.hosts.has(code) ? code : this.newCode();
    this.keep(visitor, { role: 'host', code: own, game, most: guests, isOpen: true, since: Date.now() });
    this.sayHosting(visitor, relays);
  }

  sayHosting(host, relays) {
    this.keep(host, { login: Date.now() });
    this.say(host, { hosting: { code: host.code, servers: this.servers, ...relays } });
  }

  // The game that somebody wants to join, or why that does not work.
  find(visitor, { game, code }) {
    const tidy = tidyCode(code);
    const host = tidy ? this.hosts.get(tidy) : this.nearby(game, visitor.address);
    const why = !host ? (tidy ? 'there is no game with this code' : 'there is no open game nearby')
      : host.game !== game ? 'this code belongs to another game'
        : !host.isOpen ? 'this game lets nobody in now'
          : this.guestsOf(host).length >= host.most ? 'this game is full' : null;
    return { host, why };
  }

  async join(visitor, ask) {
    const isSense = () => !visitor.role && typeof ask.game === 'string' && typeof ask.code === 'string';
    if (!isSense()) return this.nonsense(visitor);
    const early = this.find(visitor, ask);
    if (early.why) return this.refuse(visitor, early.why);
    const relays = await this.relays.get();
    // While it waited, this one may have left, and the game may be full.
    if (!this.visitors.has(visitor.id)) return;
    if (!isSense()) return this.nonsense(visitor);
    const { host, why } = this.find(visitor, ask);
    if (why) return this.refuse(visitor, why);
    this.keep(visitor, { role: 'guest', code: host.code, since: Date.now() });
    this.say(visitor, { joined: { servers: this.servers, ...relays } });
    if (relays.relays && Date.now() - host.login > LOGIN_GETS_OLD_MS) this.sayHosting(host, relays);
    this.say(host, { guest: visitor.id });
    await this.wakeIn(TIME_TO_JOIN_MS);
  }

  // A host names the guest. Guests only talk with their host.
  pass(visitor, { to, note }) {
    if (!visitor.role || !note) return this.nonsense(visitor);
    if (visitor.role === 'guest') {
      const host = this.hosts.get(visitor.code);
      if (host) this.say(host, { from: { guest: visitor.id, note } });
      return;
    }
    const guest = this.guestOf(visitor, to);
    if (guest) this.say(guest, { from: { guest: 0, note } });
  }

  // The host is done with a guest, which is connected, or not wanted for a reason.
  forget(visitor, { guest: id, why }) {
    if (visitor.role !== 'host') return this.nonsense(visitor);
    const guest = this.guestOf(visitor, id);
    if (!guest) return;
    if (why) this.say(guest, { refused: String(why) });
    this.leave(guest, { isForgotten: true });
  }

  // The host lets nobody in any more, or again.
  open(visitor, isOpen) {
    if (visitor.role !== 'host') return this.nonsense(visitor);
    this.keep(visitor, { isOpen: isOpen === true });
  }

  guestsOf(host) {
    return [...this.visitors.values()].filter((one) => one.role === 'guest' && one.code === host.code);
  }

  guestOf(host, id) {
    const guest = this.visitors.get(id);
    return guest?.role === 'guest' && guest.code === host.code ? guest : null;
  }

  // The newest open game of somebody in the same home.
  nearby(game, address) {
    const isNear = (host) => host.address === address && host.game === game && host.isOpen && this.guestsOf(host).length < host.most;
    return [...this.hosts.values()].filter(isNear).sort((a, b) => b.since - a.since)[0];
  }

  newCode() {
    for (;;) {
      const chance = crypto.getRandomValues(new Uint32Array(CODE_LENGTH));
      const code = Array.from(chance, (number) => LETTERS[number % LETTERS.length]).join('');
      if (!this.hosts.has(code)) return code;
    }
  }

  say(visitor, text) {
    // Whoever is gone is noticed when the connection closes.
    try { visitor.socket.send(JSON.stringify(text)); } catch { /* gone */ }
  }

  nonsense(visitor) { this.refuse(visitor, 'this makes no sense here'); }

  refuse(visitor, why) {
    this.say(visitor, { refused: why });
    this.leave(visitor);
  }

  leave(visitor, { isForgotten = false } = {}) {
    if (!this.visitors.delete(visitor.id)) return;
    this.rates.delete(visitor.id);
    try { visitor.socket.close(DONE); } catch { /* closed already */ }
    if (visitor.role === 'host') {
      this.hosts.delete(visitor.code);
      for (const guest of this.guestsOf(visitor)) this.refuse(guest, 'the host left');
    } else if (visitor.role === 'guest' && !isForgotten) {
      const host = this.hosts.get(visitor.code);
      if (host) this.say(host, { gone: visitor.id });
    }
  }
}
