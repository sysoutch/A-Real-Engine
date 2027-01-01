# Networking: one player as host

Taskitty 31, for 0.6.0. **Done**, see `progress.md` for what was checked. The guide is `docs/multiplayer.md`, the example `games/coin_party`.

- `real_net`: connections (`str0m`, each in a thread of its own; `web-sys` in browsers), our own STUN client, WebSocket (`tungstenite`), the lobby and the
  session with its players. `real_lobby` is the lobby as a program, and `crates/real_lobby/cloudflare` the same for Cloudflare Workers.
- `real_runtime/src/net`: `Networked`, what is sent and how it is smoothed, and the script functions.
- `REAL_NET_TROUBLE="delay jitter loss"` in seconds gives any program a bad network. The editor does it in its menu next to Play (`company.rs`), and its other
  windows are `real_player <project> --player <n> <scene> <file>`, which end when their input closes, so also with an editor that crashed.
- Left: where our lobby runs (owner decides), relays over TCP for exported programs, and a try over two computers and the real internet.

## What it has to do

- One player's computer runs the game and decides (host-authoritative). The others send what they press and get the state back.
- Windows, Linux and browsers play with each other. So it has to be WebRTC: browsers have nothing else that goes directly from player to player.
- Two channels, as Bottlefield has them: `state` (unordered, lost packets stay lost) and `events` (in order, always arrives).
- A small server only for finding each other: rooms with a code, and passing on the first messages. The game itself does not go through it.
- Bottlefield's own `public/js/online/net.js` has to run unchanged. It uses `RTCPeerConnection`, `RTCDataChannel`, `WebSocket` and `fetch`,
  so the layer for pages gets these names. In browsers they are the browser's own, on computers they come from the engine.

## Parts

1. `real_net`: connections behind one interface. In browsers through `web-sys`, on computers through a library, and in memory for tests,
   with delay and loss that can be set.
2. Rooms: `real_lobby`, a small program that anyone can run for their own game. It keeps nothing.
3. For scripts in all languages: `net.host()`, `net.join(code)`, `net.leave()`, players, `net.send(...)`, and events for coming and going.
   Component `Networked`: whose object it is, and which parts of it are sent. Positions of others are smoothed between two states.
4. The names for pages, then a Bottlefield match over two computers.
5. Editor: play with two windows, with delay and loss to try. Assistant tools, guide, a starter project.

What comes in from others is never trusted: sizes and rates are limited, and nothing of it is run as code.

## What was open (the first two got an OK on 2026-12-27)

- **A library for WebRTC on Windows and Linux**, from crates.io. Writing its encryption ourselves would be careless.
  `str0m` fits best: it brings no runtime of its own, so the engine keeps control of when things happen. `webrtc` is the older choice and brings `tokio`.
  Look at size, licenses (against `installer/licenses.mjs`) and builds for Windows and Linux before keeping it.
- **A WebSocket library** (`tungstenite`) for the way to the lobby.
- **Where our lobby runs**, for the games on the website: the owner's server or Cloudflare, as for Bottlefield. Until then it runs on this computer.
- Some networks let nobody through directly. Those players need a relay (TURN), which costs traffic. Without one they get a clear message. With `relay_only`, everybody uses it, and nobody sees the address of another player.
