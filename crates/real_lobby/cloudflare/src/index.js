// The way in: hands every player to the lobby.
export { Lobby } from './lobby.js';

const ABOUT = 'This is a lobby of A Real Engine. Write its address into the field Lobby of your project, with wss:// in front.';
const LONGEST_PATH = 100;

export default {
  async fetch(request, env) {
    if (request.headers.get('Upgrade') !== 'websocket') return new Response(ABOUT);
    // Each path is a lobby of its own, so large games can have one each: wss://…/my-game
    const { pathname } = new URL(request.url);
    if (pathname.length > LONGEST_PATH) return new Response('This path is too long', { status: 414 });
    return env.LOBBY.get(env.LOBBY.idFromName(pathname)).fetch(request);
  },
};
