# Playing together

Friends play your game together, each on a computer of their own: over the internet or in the same
house, on Windows, on Linux and in browsers. One player is the **host**: that player's computer decides
what happens, and the others are guests. The game goes directly from player to player (**peer to peer**, over
WebRTC), so you need no server that runs it.

![Two players on an island with crates and coins, as the host sees them](https://arealengine.com/img/docs/multiplayer-game.webp "Coin party, the small game that this guide explains.")

Several players at one computer need nothing of this. How they share it is in
[Keys, gamepads and fingers](input.md).

## Try it first

1. Get the project `games/coin_party` from the [code of the engine](https://github.com/sysoutch/A-Real-Engine/tree/main/games/coin_party)
   and open it.
2. Press the button with the two people, next to Play, and choose **2** players.
3. Press **Play**. The game starts in the editor and in one more window.
4. Press **Host a game** in one of them, and **Join** in the other one.

![The menu next to Play, with the number of players and the network between them](https://arealengine.com/img/docs/multiplayer-menu.webp "Up to four players on one computer, and a network as bad as you like.")

Everything the other windows print and every mistake in their scripts is in the console of the editor, with
"Player 2:" in front. Stop closes them.

## Open and join a game

A script opens the game, and gets a short code for friends. Another one joins with it:

```lua
function Menu:on_click(button)
	if button.name == "Host" then
		net.host({ name = "Ada", players = 6 })
	elseif button.name == "Join" then
		net.join(find("Code").text, { name = "Ben" })
	end
end

function Menu:on_net(what, player, text)
	if what == "hosting" then
		print("Friends join with " .. text)
	elseif what == "ended" then
		print("It is over: " .. text)
	end
end
```

All scripts hear `on_net`:

| `what` | When | `player` and `text` |
| --- | --- | --- |
| `"hosting"` | The game is open | 1, and the code |
| `"joined"` | This computer takes part now | Its own number |
| `"player joined"` | Somebody else came | Their number and name |
| `"player left"` | Somebody else went | Their number and name |
| `"ended"` | It is over, or joining did not work | 0, and why |

Guests see the scene of the host. It begins anew for them when they join, and when the host loads another scene, they
get that one too. `net.state()` says how it stands, `net.players()` who is there, and `net.set_open(false)`
lets nobody else in, such as during a round.

## Objects that everybody sees

Add the component **Networked** to objects that move or change, such as players, crates and doors. What always
stays the same, such as the ground and the houses, does not need it.

| Field | What it does |
| --- | --- |
| **Moved by** | **Player**: the computer of the player it belongs to moves it. That feels quick, and is right for figures. **Host**: only the host moves it, for crates, enemies and balls. **Nobody**: every computer moves it by itself, and only messages and shared values are sent |
| **Animation** | Sends which animation is playing |
| **Smooth** | How many seconds behind the others see it. A little delay hides messages that come late (**interpolation**) |
| **Leaves with player** | It vanishes when its player leaves |

Only the host makes and removes such objects: with `spawn` and `destroy`, as usual. They come and go at the guests
by themselves. So the host brings a figure for everyone who joins, and says whose it is:

```lua
function Game:on_net(what, player)
	if what == "player joined" and net.is_host() then
		local figure = spawn("prefabs/player.prefab.ron", vec(0, 2, 0))
		figure.player = player
	end
end
```

`net.is_host()` is also true while somebody plays alone, so you write the game once for both.

## Whose figure is it?

Every computer has all the figures, and the script runs on each of them. It asks first whether the figure is its own:

```lua
function Player:fixed_update()
	if not self.entity.is_mine then
		return
	end
	local want = actions.vector("Move")
	self.entity.velocity = vec(want.x * 5, self.entity.velocity.y, -want.y * 5)
end
```

The camera of each computer follows the figure that `is_mine`.

## Points, health and doors

Values that all have to know are shared by an object. Those who join later get them too:

```lua
figure:share("health", 70)                     -- the host, or the player it belongs to
local health = figure:shared("health") or 100  -- everyone
```

What happens only once is a message, such as a hit or a sound. The same object on the other computer hears it. From
the host it goes to all, and from a guest to the host:

```lua
function Player:on_perform(action)
	if action == "Attack" then
		self.entity:net_send("push", self.ahead)
	end
end

function Player:on_net_message(name, value, player)
	if name == "push" then
		self:push(value) -- the host pushes the crates
	end
end
```

The host does not hear its own messages, so it calls `self:push` directly. `scripts/player.lua` of Coin party shows both.

Two hints that save time:

- Let the **host decide** whatever only one can have, such as who took a coin. Two guests may touch it in the same moment.
- Objects with Networked reach a guest a moment after the rest of the scene. Ask whether `find` found one.

## A bad network

At your desk every message arrives at once. For a friend in another country it takes a while (**latency**, or ping), and
on a phone some never arrive (**packet loss**). Choose such a network in the menu next to Play before you
show your game to anybody. A script can do the same with `net.simulate(0.1, 0.02, 0.05)`: a tenth of a second later,
up to 20 ms more by chance, and one of twenty lost.

If others jump instead of walking, raise **Smooth** a little. If your own figure answers late, it is moved by the host: let the player move it.

## Find each other

Two computers need a place to exchange the first messages: the **lobby**. After that they talk directly.

**In the same house**, the computer of the host is the lobby, and you have to set up nothing. Friends join with its
address, which `net.address()` says there:

```lua
net.join("", { lobby = "192.168.1.20" })
```

Windows may ask the host once whether the game may use the network.

**Over the internet**, you need a lobby that everybody reaches. It only passes on the first messages, and keeps no games and no players.
There are two ways: [Cloudflare](#a-lobby-on-cloudflare) runs it for you, or you run it on a server of your own.

Then write its address into the project: click on empty ground, and open **Project** in the Inspector. The field is called
**Lobby**.

![The settings of the project with the field Lobby](https://arealengine.com/img/docs/multiplayer-lobby.webp "Empty means the computer of the host.")

Games in browsers always need such a lobby, because a browser cannot be one.

## A lobby on Cloudflare

Cloudflare Workers run small programs on Cloudflare's computers, without a server that you have to look after. A small game gets
by with the free plan. You need an account there and [Node.js](https://nodejs.org).

Get the folder `crates/real_lobby/cloudflare` from the [code of the engine](https://github.com/sysoutch/A-Real-Engine/tree/main/crates/real_lobby/cloudflare).
It can lie anywhere. Try it on your computer first. In that folder, this starts it at `ws://127.0.0.1:7780`:

```
npm install
npm run dev
```

In a second window, `npm run check` asks the lobby everything that games ask, and ends with "Everything works".

Then put it online. The first command opens the browser, so that you can sign in:

```
npx wrangler login
npm run deploy
```

The last command prints an address such as `https://game-lobby.your-name.workers.dev`. Write it into the field **Lobby** with
`wss://` instead of `https://`.

Three settings are in `wrangler.jsonc`. After a change, run `npm run deploy` again:

| Setting | What it does |
| --- | --- |
| `GAMES` | Only these games may use the lobby, by the name in the project's settings. Fill it in before you show your game to others |
| `STUN` | The servers that tell players their address outside (**STUN**). Cloudflare's own is there already, and free |
| `TURN_KEY_ID` | The relay for players who cannot or shall not connect directly, see [Relays](#relays-and-hidden-addresses) |

### Tips

- **Watch the free plan.** It has a number of requests for each day, and when they are used up, nobody finds each other until the next day.
  Matches that already run go on, because they do not need the lobby. The current numbers are in Cloudflare's
  [list of prices](https://developers.cloudflare.com/durable-objects/platform/pricing/).
- **It rests while nobody talks.** The lobby is a **Durable Object**, a small program with a memory of its own. Its connections stay
  open while it sleeps (**hibernation**), so a host who waits for friends costs next to nothing.
- **Use an address of your own.** With a domain at Cloudflare, give the lobby a name such as `lobby.example.com` in the dashboard, under the
  domains of the Worker. You can move it elsewhere later, and the games that people already have still find it.
- **Several games, or one large one:** everything after the address is a lobby of its own, such as `wss://lobby.example.com/my-game`.
- **Put it online again at any time.** Connections to the lobby break for a moment then. Hosts come back by themselves and keep their code.
- **No secrets in the game.** What the lobby has to keep to itself, such as the key of a relay, lies at Cloudflare with
  `npx wrangler secret put NAME`, never in the project: anybody can look into an exported game.

How the browser shooter Bottlefield does the same without the engine, with the code for your own web game, is in
[Online multiplayer without a game server](https://urage.net/blog/online-multiplayer-without-a-game-server-webrtc-and-cloudflare-workers).

## A lobby on your own server

`real_lobby` is a small program for Windows and Linux. Build it from the code of the engine:

```
cargo build --release -p real_lobby
real_lobby --address 0.0.0.0:7780 --stun stun:stun.example.com:3478
```

A **STUN** server tells players which address their home has outside. You can run one yourself, such as
coturn, or use one that others offer. Put a web server with a certificate in front of the lobby, so that the address begins with
`wss://`: pages with `https://` may not talk to anything else. Start `real_lobby` with `--behind-proxy` then.

## Relays and hidden addresses

Normally the game goes directly from player to player. That is fast and costs nothing, but has two sides:

- Players see each other's **network address** (IP). It says roughly where somebody lives, and a sore loser can attack it.
- Some networks, such as those of companies and some phones, let nobody through directly.

A **relay** (**TURN**) solves both. It is a server in between that passes everything on. It cannot read or change it, because the
connection is encrypted from player to player. The way gets a little longer, so messages take a little more time, and whoever runs the relay pays for the traffic.

There are two ways to use one:

- **Only where it is needed.** Once the lobby knows a relay, players who cannot reach each other directly use it by themselves. You have to change nothing in the game.
- **Always.** Tick **Relay only** below the field Lobby in the settings of the project. Then no player ever learns the address of another one.
  If the lobby has no relay, the game does not connect at all, and `on_net` hears `"ended"` with the reason. It never goes back to a direct way in secret.

A script can choose it for one match, for example from a menu with "Hide my address":

```lua
net.host({ name = "Ada", relay_only = true })
net.join(code, { name = "Ben", relay_only = true })
```

Each player only hides their own address this way. If all shall be hidden, all have to choose it, and the setting of the project does that.

### A relay from Cloudflare

Cloudflare runs relays all over the world. What goes through them costs money, so look at the
[current prices](https://developers.cloudflare.com/realtime/turn/) first. In Cloudflare's dashboard, open **Realtime** and then **TURN Server**, and create a key.
Write its ID into `TURN_KEY_ID` in `wrangler.jsonc`. Its secret is shown only once. Give it to the lobby, and put the lobby online again:

```
npx wrangler secret put TURN_KEY_API_TOKEN
npm run deploy
```

`npm run check -- wss://game-lobby.your-name.workers.dev` then says "and a login for the relay". The lobby gives every player a login that ends after a day, so nobody can keep it.
Fill in `GAMES` too, so that others do not use your relay for their games.

### A relay on your own server

[coturn](https://github.com/coturn/coturn) is a free relay. Turn on `use-auth-secret` in its settings, and choose a long `static-auth-secret`. Tell the lobby the same
secret in the variable `TURN_SECRET`, and where the relay is:

```
real_lobby --stun stun:turn.example.com:3478 --turn "turn:turn.example.com:3478?transport=udp" --turn "turn:turn.example.com:3478?transport=tcp"
```

Name as many ways as your relay has. **UDP** is the fastest, and the usual one for games. Some networks, such as those of companies, schools and hotels, block it.
There the game goes on over **TCP**, or over **TLS**, which is encrypted like a website and gets through nearly everywhere on port 443:
add `--turn "turns:turn.example.com:443?transport=tcp"`. For TLS, coturn needs a certificate for its name (`cert` and `pkey` in its settings), such as a free one of Let's Encrypt.
Cloudflare has all three ways already.

The game finds the way by itself: it asks over UDP, and if nothing comes back within half a second, over the others too. Over TCP and TLS a lost packet holds up those after it,
so a bad network is felt more there.

## What to know

- When the host leaves, the game is over for all. Say so in `on_net`, where `"ended"` brings the reason.
- Some networks, such as those of companies and some phones, let nobody through directly. Their players need a [relay](#relays-and-hidden-addresses).
- Friends will play fair, strangers may not. With **Moved by: Player** a changed game can put its figure anywhere. Let the host move and check what matters.
- The connection is always encrypted, and nothing that arrives is run as code.
- Players see the network address of whom they play with, as in every game that goes directly from player to player. **Relay only** hides it.
  The lobby and the relay still see it, as every server does.

Every function is in [Script functions](script-api.md). Pages written for three.js use what
browsers have instead: `WebSocket`, `RTCPeerConnection` and `fetch`, see [Games written for three.js](threejs.md).
