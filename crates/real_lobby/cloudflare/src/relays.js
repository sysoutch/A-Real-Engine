// Logins for Cloudflare's relays (TURN), which pass a game on between players who cannot
// reach each other directly, or who shall not see each other's address.
const ADDRESS = 'https://rtc.live.cloudflare.com';
// A match has to end before its login does.
const LOGIN_LASTS_S = 24 * 60 * 60;
// Several players get the same one, so that not everybody who asks costs a request.
const SAME_LOGIN_MS = 10 * 60_000;
const PATIENCE_MS = 4000;

export class Relays {
  constructor({ TURN_KEY_ID, TURN_KEY_API_TOKEN, TURN_ADDRESS }) {
    this.key = TURN_KEY_ID;
    this.token = TURN_KEY_API_TOKEN;
    this.address = TURN_ADDRESS || ADDRESS;
    this.known = null;
    this.until = 0;
  }

  // { relays: [{ urls, username, credential }] }, or nothing without a key. Who can connect
  // directly still does when Cloudflare gives no login.
  async get() {
    if (!this.key || !this.token) return {};
    if (!this.known || Date.now() > this.until) {
      this.until = Date.now() + SAME_LOGIN_MS;
      this.known = this.ask().catch((problem) => {
        this.known = null;
        console.error(`No login for the relay: ${problem.message}`);
        return {};
      });
    }
    return this.known;
  }

  async ask() {
    const answer = await fetch(`${this.address}/v1/turn/keys/${this.key}/credentials/generate-ice-servers`, {
      method: 'POST',
      headers: { Authorization: `Bearer ${this.token}`, 'Content-Type': 'application/json' },
      body: JSON.stringify({ ttl: LOGIN_LASTS_S }),
      signal: AbortSignal.timeout(PATIENCE_MS),
    });
    if (!answer.ok) throw new Error(`Cloudflare answers ${answer.status}`);
    const { iceServers } = await answer.json();
    // The others only tell the address outside, and STUN in wrangler.jsonc names one for that.
    const relays = iceServers.filter(({ username }) => username)
      .map(({ urls, username, credential }) => ({ urls: [urls].flat(), username, credential }));
    if (!relays.length) throw new Error('it names none');
    return { relays };
  }
}
