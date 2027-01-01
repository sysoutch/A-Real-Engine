// Asks a lobby everything that games ask, and says what does not work:
//   node check.mjs [ws://127.0.0.1:7780]
// It works with the program real_lobby too, because both speak the same language.
const address = process.argv[2] ?? 'ws://127.0.0.1:7780';
const PATIENCE_MS = 5000;
const GAME = `check ${Date.now()}`;

const same = (what, is, should) => {
  if (JSON.stringify(is) !== JSON.stringify(should)) throw new Error(`${what}: ${JSON.stringify(is)} instead of ${JSON.stringify(should)}`);
  console.log(`good  ${what}`);
};

class Player {
  constructor() {
    this.heard = [];
    this.socket = new WebSocket(address);
    this.socket.onmessage = ({ data }) => this.add(JSON.parse(data));
    this.socket.onclose = () => this.add('closed');
    this.opened = new Promise((resolve, reject) => {
      this.socket.onopen = resolve;
      this.socket.onerror = () => reject(new Error(`${address} does not answer`));
    });
  }

  add(one) {
    this.heard.push(one);
    this.wake?.();
  }

  async say(ask) {
    await this.opened;
    this.socket.send(typeof ask === 'string' ? ask : JSON.stringify(ask));
    return this;
  }

  async next() {
    const end = Date.now() + PATIENCE_MS;
    while (!this.heard.length) {
      if (Date.now() > end) return 'nothing';
      await new Promise((resolve) => { this.wake = resolve; setTimeout(resolve, 100); });
    }
    return this.heard.shift();
  }
}

const host = async (more = {}) => {
  const player = await new Player().say({ host: { game: GAME, guests: 1, ...more } });
  return [player, (await player.next()).hosting];
};
const join = (code, game = GAME) => new Player().say({ join: { game, code } });
const refused = async (what, player, why) => {
  same(what, await player.next(), { refused: why });
  same(`${what}, and the connection ends`, await player.next(), 'closed');
};

const [ada, { code, servers, relays }] = await host();
same('a host gets a code', /^[A-Z0-9]{5}$/.test(code), true);
same('and servers for its address outside', Array.isArray(servers), true);

// With a relay, everybody gets a login for it. Without one, nobody hears of it.
const isLogin = ({ urls, username, credential }) => urls.every((url) => /^turns?:/.test(url)) && username && credential;
same(relays ? 'and a login for the relay' : 'no relay is set up', (relays ?? []).every(isLogin), true);
const withoutLogins = ({ joined }) => ({ joined: { servers: joined?.servers, relays: joined?.relays?.every(isLogin) } });
const joined = withoutLogins({ joined: { servers, relays } });

const ben = await join(` ${code.toLowerCase()} `);
same('a guest joins, however the code is written', withoutLogins(await ben.next()), joined);
const { guest } = await ada.next();
same('the host hears of it', guest > 0, true);
await ada.say({ pass: { to: guest, note: { offer: 'hello' } } });
same('a message to the guest', await ben.next(), { from: { guest: 0, note: { offer: 'hello' } } });
await ben.say({ pass: { note: { answer: 'hi' } } });
same('a message to the host', await ada.next(), { from: { guest, note: { answer: 'hi' } } });
await refused('a full game', await join(code), 'this game is full');

await ada.say({ forget: { guest } });
same('a connected guest is let go', await ben.next(), 'closed');
const cat = await join('');
same('without a code, a game in the same home', withoutLogins(await cat.next()), joined);
const other = (await ada.next()).guest;
cat.socket.close();
same('a guest that leaves', await ada.next(), { gone: other });

await refused('a wrong code', await join('ZZZZZ'), 'there is no game with this code');
await refused('another game', await join(code, 'another'), 'this code belongs to another game');
await ada.say({ open: false });
await new Promise((resolve) => setTimeout(resolve, 200));
await refused('a closed game', await join(code), 'this game lets nobody in now');
await ada.say({ open: true });
await new Promise((resolve) => setTimeout(resolve, 200));

const dan = await join(code);
await dan.next();
const unwanted = (await ada.next()).guest;
await ada.say({ forget: { guest: unwanted, why: 'another version' } });
await refused('an unwanted guest', dan, 'another version');

const eve = await join(code);
await eve.next();
ada.socket.close();
await refused('the host leaves', eve, 'the host left');
const [back, again] = await host({ code });
same('a host that comes back has its code', again.code, code);
await refused('nonsense', await new Player().say('hello'), 'this was not understood. Is the game newer than the lobby?');
await refused('a guest without a game', await new Player().say({ open: true }), 'this makes no sense here');
back.socket.close();
console.log('Everything works');
process.exit(0);
