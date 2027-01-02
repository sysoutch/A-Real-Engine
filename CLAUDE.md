# A Real Engine

A game engine in Rust, for 2D and 3D, meant to become production
ready. It is for the owner's own games, and open source (MIT) for everyone else.
Website: https://arealengine.com. Code: https://github.com/sysoutch/A-Real-Engine.

## Read first

- `memory-bank/tasks.md`: the whole plan with IDs
- `memory-bank/progress.md`: what was done, checked and not checked, newest first
- `memory-bank/architecture.md` and `memory-bank/decisions.md`
- `memory-bank/moving.md`: what a new computer needs

## How the owner wants to work

- Focus on implementing. Keep tests short, and do as much at once as is sensible.
- Track the plan in `memory-bank/`. Update tasks and progress with every feature.
- Real icon sets (Phosphor), never emojis, in the editor, in games and on the website.
- Say in simple words what was checked and what was not.
- Never mention detailed amounts of anything on the website, in clips or in release notes, such as "19 weapons" or "23 maps".
  Say what there is without counting it.
- Never say that something is "made from numbers" in the editor, the guides, the website, clips or release notes. It confuses.
  Say where one does it: "in the Inspector", "from a script", "with sliders in the editor", or just "built in".
- Readers are both beginners and developers. Use the real terms (procedural, normal map, ambient occlusion, global illumination,
  volumetric light, depth of field, draw call) and explain them once in a few plain words. No invented names for things that have one.
- Never compare with other engines, such as "Like in Unity", in the editor, the guides, the website, clips or release notes.
  No page about another engine, and no code that runs scripts of one.
- Commit finished work locally. Never push, publish or deploy without being asked.
- Ask before downloading anything.
- This repository will be public. Keep names, email addresses, server addresses
  and passwords out of files, commits and builds. Files in `dist/` contain the
  Windows user name; copies in the website's folder must not.

## Structure

- The visible name is "A Real Engine". Crates, folders and the C# namespace stay
  `real_*` and `RealEngine`.
- Feature crates depend only on `real_engine` (`real_script` also on
  `real_scene`, `real_net` and `real_audio`). `real_props`, `real_vehicles` and `real_geometry` also use `real_clean`, which cleans up meshes.
  `real_runtime` joins them, and `real_editor` builds on that.
- The website is in the repository A-Real-Engine-Website, whose folder `a-real-engine-website` lies next to this one: `site/` goes online,
  `tools/` has its scripts. They read `docs/`, `CHANGELOG.md` and the games from here. From another checkout, name it in `REAL_ENGINE`.
  Pictures of the guides are there too: `docs/` and the README link to them on arealengine.com, so they show up on GitHub after a deploy.
- `real_props` makes things (crates, doors, rocks) and figures from numbers. No generated models
  come into this repository: their licenses do not allow it everywhere. The `.glb` files of the games that show things
  are written by `cargo run --example game_models`, never by hand, then rebuild the games.
  `cargo run --example write -- <folder>` writes one of each kind to look at. Platforms of every body and topping in both looks, with their triangles:
  `cargo run --example platforms -- --shot <folder>`. All kinds near and far, with fewer triangles: the example `props_far`, which also says how far the colors are apart. A new kind also needs its picture for the
  menu: `cargo run --bin real_editor -- --shot crates/real_editor/kinds kinds`.
- `real_sprites` makes pictures from 3D models for the editor and the demos
  (desktop only). Games never contain it.
- New script functions work in all languages: add them to
  `crates/real_script/csharp/Api.cs`, and their types for TypeScript to
  `crates/real_script/src/js/types.rs` (tests check both). Then run
  `cargo run --example script_api` to renew `docs/script-api.md`.
- New editor icons go through `crates/real_editor/src/icons.rs`.
- The engine is made to be used with an assistant. Its tools are listed in
  `crates/real_editor/src/assistant/tools/list.rs` (larger groups have a file of
  their own next to it): when the editor learns something
  new, add or extend a tool for it, then run
  `cargo run --bin real_editor -- --tools docs/assistant-tools.md` (a test checks
  this). What an assistant has to know goes into
  `.claude/skills/real-engine/SKILL.md`, which new projects get a copy of.
- `.mcp.json` connects this repository's own editor. An open editor locks
  `real_editor.exe`: close it with the tool `editor_close` before building.
- Presets for new projects are in `crates/real_editor/src/templates`, and their
  scripts in `crates/real_editor/templates/scripts`, in Lua, TypeScript and C#. Change all three:
  tests compare how they play. Those in `javascript` are made from TypeScript, never by hand:
  `node crates/real_editor/templates/scripts/tools/javascript.mjs`. Pictures of a project made and played in each
  language: `cargo run --bin real_editor -- --shot <folder> languages`. A test makes and plays
  every combination, so add new choices to `options.rs` first. The hub
  shows a picture of each preset (`"previews 2d-kart"` makes some of them). The pictures of 2D presets are taken from 3D models
  (`templates/art.rs`): `cargo run --bin real_editor -- --shot crates/real_editor/templates/pictures art [start of a name]`, then build
  again. `phones [start of a name]` shows presets on a phone. The preset Realistic room (from `games/quiet_room`) and the finished games in the hub are not in the program: `build.rs` of the editor lists the files of these
  folders of `games` with their checksums, and the editor downloads them from this repository on GitHub, from the tag of its version, else from `main` (`templates/starters.rs`). So push changed games before
  giving anybody an editor. One built from source takes them from the folder `games` next to it. The whole way, in a copy of the editor elsewhere: `--shot <folder> starters`, with `LOCALAPPDATA` set to an empty folder.
  For finished games: a new one also needs a line in `templates/finished.rs`, `icons.rs`, the tool `project_create`, `docs/projects.md` and the skill,
  and a picture (`"previews finished"`). `"presets finished"` makes and plays them all. After changing what a preset makes, run
  `cargo run --bin real_editor -- --shot crates/real_editor/previews previews`.
- After changing `docs/`, run `node ../a-real-engine-website/tools/update.mjs`.
- The website's styles are SCSS in `../a-real-engine-website/tools/scss`, one file per part of the
  page. The same command builds them into `../a-real-engine-website/site/css/site.css` (needs
  `npm install -g sass`). Never edit `site.css` by hand. The foot of every page
  is written in `update.mjs` too.

## Checks before a commit

After a small change, only the crates it touches: `cargo quick -p real_paths` (`quick` is in `.cargo/config.toml`: tests without building
the examples, which have none).

Build and run programs without `-p`: `cargo build --bin real_editor`, `cargo run --example look_around -- ...`. With `-p`, Cargo chooses other features of
the libraries for each crate, and then builds them and the whole engine once more for it. That is where most of the waiting came from.

Everything once, before a push or at the end of a larger piece of work, not after every step:

```
cargo quick --workspace
cargo clippy --workspace --all-targets
cargo fmt --check
cargo check --release --bin real_editor --bin real_player --bin real_mcp
```

The last one finds what only exists in builds for tests (`cfg(debug_assertions)`): none of the others builds a program for release, GitHub does.

- The same with a page that shows how far it is: `node tools/progress/run.mjs full`, also `crates <name ...>`, `games [name ...]` (in Chrome) `build [name ...]` and `web` (all games for browsers).
  The page is `target/progress/index.html` (in the `target` folder that Cargo uses). A browser needs no server for it, the app's Browser pane does: "progress" in `.claude/launch.json`.
- Pictures of the editor: `cargo run --bin real_editor -- --shot <folder>`
- Pictures of a demo: `cargo run --example coin_rush -- --shot <folder>`
- Pictures of every menu and level of Coin rush, at any size and in both styles:
  `cargo run --example coin_rush -- --tour <folder> 390x844 "low poly" fingers`.
  `--cards <folder>` makes the pictures of its choice of levels, which go smaller
  into `games/coin_rush/images/level_N.jpg`.
- The tiles of 2D levels: `python games/tools/tiles/build.py` draws the meadow and
  the island (seen from above) into `crates/real_editor/templates/tiles`. Every tool and state of painting:
  `cargo run --bin real_editor -- --shot <folder> tiles`, and `"tiles narrow"`, `"tiles small"`,
  `"tiles large"` for other windows. `"tiles preset"` plays the 2D jump and run in both styles.
  Speed of a map of 1000 by 1000: `cargo run --example level -- --time`.
- The texture generator: `cargo run --bin real_editor -- --shot <folder> textures` for the window in all states and sizes. All kinds in all looks on balls:
  `cargo run --release --example balls -- <folder> [kind]`. Pictures of its guide: `docs_pictures.py textures`.
- Objects that become sprites: `cargo run --bin real_editor -- --shot <folder> flat` (menus, window, sides, palettes, put in
  their place, and all of them under a moving lamp), and `sprites` for the states of the window.
  `"fake 3d"` shows a van and a figure as sprites from all around beside the real ones, `"fake 3d web"` exports them for browsers
  (then `node web/fields.mjs <folder>/web <pictures>`), and `docs_pictures.py fake-3d` makes the clip of the guide.
  Whole scenes: `"fake 3d scene"` shows the window and a village in all looks, `"fake 3d games [name]"` turns starter games into it and plays them. Their pictures: `docs_pictures.py fake-3d-scene`.
- The asset library lies in the repository A-Real-Engine-Assets next to this one. `python games/tools/library/build.py <its folder>` writes our entries,
  `cargo run --bin real_editor -- --library <its folder> [ids]` checks them, takes their pictures and writes the list; then `update.mjs`. Its commits need the noreply
  address of GitHub. Pictures of the tab: `cargo run --bin real_editor -- --shot <folder> "library <its folder>"`, and `"library-camp <its folder>"` for the pictures of the website. `"library-link <its folder>"` shows what links of the website lead to. `"library-systems <its folder>"` plays the Melt Gun in new projects, `"library-inventory <its folder>"` the inventory.
  Its models of geometry nodes are described in `games/tools/library/geometry/*.md`. After changing one: `cargo run --example geometry_files -- games/tools/library/geometry`, then `build.py`.
  The inventory is in `games/tools/library/inventory` and `inventory.py`, which writes its prefabs there, never by hand. Its C# version is only there. Play it without a window: `cargo quick -p real_runtime --test inventory`.
  The server gets it from GitHub every hour (`../a-real-engine-website/tools/fetch_library.sh`, installed by `assets_setup.ps1`).
- Every ready-made interface part in every state and theme:
  `cargo run --example interface_parts -- --tour <folder> 390x844
  fingers`. Its scene is written by `python games/tools/interface_parts/build.py`.
  The editor's Interface tab: `cargo run --bin real_editor -- --shot <folder> parts`.
- The start screen of exported games ("Made with"): `cargo run --example made_with -- <folder> [project] [logo]`, and its settings: `cargo run --bin real_editor -- --shot <folder> start`. The frame limits of a project: `frames`.
- The card while the editor starts and the loading screen of projects: `cargo run --bin real_editor -- --shot <folder> opening`.
- A copy of a scene, made with the mouse: `cargo run --bin real_editor -- --shot <folder> copy`.
- The sprites of the Platformer: `python crates/real_demos/tools/platformer_pictures.py`.
  The letters of Glyph Mine: `cargo run --example letter_pictures -- <photos>`, `python
  games/tools/glyph_mine/sheet.py <photos>`, then `build.py`. The things of the Platformer are also on the front page, smooth, as pixel art and as ASCII, in a slider:
  `python ../a-real-engine-website/tools/made.py`, then `small.py` and `update.mjs`.
- Fields of scripts, for objects and events, set with the mouse and played: `cargo run --bin real_editor -- --shot <folder> fields`.
  `"fields web"` exports a small game with a script in every language for browsers, and `node web/fields.mjs <folder>/web <pictures>` plays it in Chrome.
  An editor takes the player `web_player` that lies next to it, else the first `dist/web_player` in the folders above it. With a shared `target` folder that can be an older one of another checkout.
- Geometry nodes in the tab Nodes, connected with the mouse in all states and sizes: `cargo run --bin real_editor -- --shot <folder> "geometry nodes"`.
- Fields of geometry nodes in the Inspector, set with the mouse in all states and sizes: `cargo run --bin real_editor -- --shot <folder> geometry`.
- Room for tabs and the interface in the Scene tab, clicked through in three window sizes: `cargo run --bin real_editor -- --shot <folder> room`. `"flat presets"` shows the Scene tab of all 2D presets.
- The player that compiles JavaScript with V8: `cargo build --release --config .cargo/v8.toml --features real_runtime/v8 --bin real_player_fast`. An editor finds it next to it. `installer/build.ps1` builds it another way.
- Input actions: `cargo run --bin real_editor -- --shot <folder> input` uses the tab Input with mouse and keys in all states and sizes. The actions of the presets are in
  `crates/real_editor/templates/game.input.ron`: a new project gets those whose names its scripts have in quotes. `games/crate_crash` shows two players and keys changed while playing:
  `cargo run --example crate_crash -- --shot <folder>`, `--tour <folder> 390x844 fingers` for its menus. `python games/tools/crate_crash/build.py` writes its scene.
  Pictures of the guide: `docs_pictures.py input`. How fast it is: `cargo run --release --example speed`.
- Scripts made of nodes: `cargo run --bin real_editor -- --shot <folder> nodes` shows the Nodes tab in all
  states and sizes, `nodes game` makes a small game with the mouse only and plays it, and `nodes export`
  exports it and two presets for Windows and browsers (needs `web\build.ps1 -Player`). How an AI
  writes them as Markdown is in `crates/real_script/src/nodes/markdown`; tests read the examples in the guide and the skill.
- The same for Glyph Mine: `cargo run --example glyph_mine -- --tour
  <folder> 390x844 fingers`. Its scenes, prefabs, sounds and images are written by
  `python games/tools/glyph_mine/build.py` from the letters in `games/glyph_mine/art`
  and the maps in `levels`: change those and the builder, never the files it writes.
- Gem digger shows ground made of volume: `cargo run --example gem_digger
  -- --shot <folder>`. `python games/tools/gem_digger/build.py` writes its scene,
  prefabs and small models. Its ground is `terrain/cliffs.terrain`, shaped in the editor.
- Landscape shows water, grass, snow, a road and reflections: `cargo run --example landscape -- --shot <folder>`, and `--tour <folder> 390x844 fingers`
  for its menu. Its ground, snow and scene are written by the example `landscape_files`, never by hand.
- Quiet room shows realistic light: `cargo run --release --example quiet_room -- --shot <folder>`.
  `python games/tools/quiet_room/build.py [images]` writes its models, materials and scene, and with `images` also its
  textures. After that, or after changing `render/bounce`, find out its light anew: `cargo run --release --bin real_editor --
  --light games/quiet_room scenes/main.scene.ron`. The button for it in the editor: `cargo run --release --bin real_editor -- --shot <folder> light`.
- The Melt Gun of the library is in `games/tools/library/melt_gun` and `melt_gun.py`, its models and sounds come from `cargo run --example melt_gun`. Meltdown gets the same files from its builder.
- Meltdown shows rock that melts: `cargo run --example meltdown -- --shot
  <folder>`. `python games/tools/meltdown/build.py` writes its scene. All states of melting:
  `cargo run --example states -- <folder> high`.
- The music of the games comes from the Beat Maker of URage. `node games/tools/music.mjs
  [--new] [names]` renders the songs in `games/tools/music` (the Beat Maker opens them)
  for the games and the website, and `--new` composes others. Rebuild the games after it.
- Browser: `web\build.ps1 coin_rush -Package real_demos`, then the "web" server in
  `.claude/launch.json`. Add `?webgl` to the address to test WebGL2.
  `python ../a-real-engine-website/tools/games.py` copies the builds of the games into
  `../a-real-engine-website/site/play` without the Windows user name and updates their sizes. Git leaves
  out the large `game_bg.wasm`: `python ../a-real-engine-website/tools/publish_games.py` uploads them to the
  public repository A-Real-Engine-Games. That is a push, so only when asked, and before a
  deploy, which stops if a game is missing there. With the deploy the server fetches new ones
  itself (`fetch_games.sh`). Pages take a game from the own server, and from GitHub only if
  that fails. On this computer they take the local files; add `?online` to skip those.
- A game goes off the website with `away: true` in `../a-real-engine-website/site/play/play.js`, and `update.mjs`: its page says that it comes back,
  and neither the server nor GitHub keeps its program. Taking the word out brings it back. Then `publish_games.py`, and a deploy.
- After every change to a shader: rebuild the games, start the "website" server
  and run `node web/check.mjs [address] [folder]`. It plays them in a Chrome of
  its own as a phone, with WebGPU and WebGL. Browsers refuse shaders that Windows
  accepts, and the game is then black. For a build that is not on the website, start
  the "web" server: `node web/check.mjs http://localhost:8080 <folder> 9451 glyph_mine`.
- The choice of WebGPU or WebGL with a restart: `node web/choice.mjs <folder>` plays a small game with the newest `dist/web_player` in Chrome.
- When the graphics card is taken away: `node web/lost.mjs [address] [folder] [games]` does it to games on the "website" server in Chrome. In a window,
  `REAL_GRAPHICS_LOSE=400` takes it away from debug builds every 400 pictures, and the third time within a minute they give up.
- Never start several games, demos, editors or browsers with games at once, also not for
  checks and pictures: one after the other.
- The game type Hybrid in every look with every camera: `cargo run --bin real_editor -- --shot <folder> hybrid`, and `"hybrid wide"` and `"hybrid high"` for phones. The demo
  `games/hybrid` is made of it: `--shot <folder> "hybrid project"`, then `python games/tools/hybrid/build.py <folder>`, never by hand. Its pictures: the example `hybrid`, and
  `python ../a-real-engine-website/tools/pictures.py hybrid`.
- The race of `games/race`, in fake 3D, is made by the editor: `cargo run --bin real_editor -- --shot <folder> race` builds and plays it (`"race project"` only builds), then
  `python games/tools/race/build.py <folder>`, never by hand. `cargo run --example race -- --shot <folder>` drives it.
- Pictures of any project without an editor or a window, from given places or with its own camera in a window of any size, also in pixel art:
  `cargo run --example look_around -- <project> <pictures> "<name>=x,y,z>x,y,z <name>=own@1366x768/pixels"`.
- The surfaces of vehicles and figures, which are drawn in `real_vehicles/src/picture.rs` and `real_props/src/figure/dress.rs`, on every kind from several sides, in both looks:
  `cargo run --example surfaces -- <folder> [name]...`.
- Every hairstyle and beard in its four looks, also below hats: `cargo run --example hair -- <folder> [style]...`.
- Fur of every kind, near, far and in every quality: `cargo run --example fur -- --shot <folder>`, and `--time`. Its settings in the editor, and a scene for browsers: `cargo run --bin real_editor -- --shot <folder> fur`.
- Swimming, climbing, riding and all gaits of the horse: `cargo run --example moves -- --shot <folder>`, and
  hands and feet that reach: the example `limbs`.
- A hundred figures that find their way: `cargo run --example walkers -- --shot
  <folder>`, and `-- --measure` for how long a step takes.
- Playing together over the network: `cargo run --example coin_party -- --tour <folder>` lets two players meet in one program, and
  `cargo run --bin real_editor -- --shot <folder> company` (needs `real_player`, so build `real_runtime` first) plays from the editor with a second window. `python games/tools/coin_party/build.py` writes the
  scene. Pictures of the guide: `docs_pictures.py multiplayer`. `real_lobby` is the server where players find each other, and `crates/real_lobby/cloudflare` the same for Cloudflare Workers: change both together, and
  `node crates/real_lobby/cloudflare/check.mjs <address>` asks either of them everything. Relays (TURN) and "Relay only": the client for computers is in `crates/real_net/src/link` (`turn.rs` its messages, `relays.rs` the ways over UDP, TCP and TLS, `pipe.rs` the connections), the example `relay` of `real_net`
  is a relay for tests (with the variable `NO_UDP` only over TCP), and `node web/relay.mjs <pictures>` lets games in Chrome and on the computer meet over it and looks for leaked addresses.
  `three_play` takes a second project with its plays at the end, for two players of a page.
- Speed in a browser: never trust the app's built-in browser for it, which
  slows hidden pages. Measure in a Chrome window of its own.
- Scripts for three.js run in `crates/real_script/src/js/three` (JavaScript) and `three.rs`. Sky garden
  shows it: `cargo run --example sky_garden -- --shot <folder>`. After changes, compare with
  the real three.js: `cargo run --example three_page -- <page.js> games/coin_rush <pictures>`
  for the pages in `games/tools/three_pages/pages`, and `node games/tools/three_pages/chrome.mjs
  <node_modules/three> games/coin_rush <pictures>` for the same ones in Chrome. To play a game that is a page without a window, with keys and
  mouse at given seconds: `cargo run --release --example three_play -- <project> <pictures> "5:+KeyW 6:shot=a 7:end"`.
- Car maker and Ship maker show vehicles made from code: `cargo run --example
  car_maker -- --shot <folder>`, and the same with `ship_maker`. Both are in `src/makers`.
- The logo is a gem whose shape and colors are in `../a-real-engine-website/tools/gem.mjs`. After changing it, run `update.mjs`,
  `share.py`, `edges.py` and `update.mjs` again: they write it for the website, the editor (`gem.rs`, never by hand), the
  installer and all icons.
- What the website is made of is drawn by scripts: `python ../a-real-engine-website/tools/edges.py` (edges between
  its parts, shapes of pictures) and `python ../a-real-engine-website/tools/materials.py` (boards, slabs, paper).
- Clips on the website: `python ../a-real-engine-website/tools/clips.py [name]` films them anew.
  Programs that film use `real_engine::render::Film` (pictures go straight to ffmpeg, never a file for each), and all that take pictures open `Renderer::for_pictures()`, not `headless`.
  Pictures and clips of the guides: `python ../a-real-engine-website/tools/docs_pictures.py [guide]`.
  Pictures of the front page: `python ../a-real-engine-website/tools/pictures.py [part]`. The part `small` takes those of Meltdown, Gem digger, Car maker and Ship maker
  (and `docs_pictures.py melting digging` those in their guides). The part `hero`
  makes the slides at its top (`img/hero`, in three sizes, also behind the loading bar of the games).
  After either, or after changing a picture in `../a-real-engine-website/site/img`, run
  `python ../a-real-engine-website/tools/small.py` for the smaller sizes, then `update.mjs`.
- A guide's pictures are plain Markdown with a caption:
  `![what it shows](https://arealengine.com/img/docs/x.webp "caption")`. For a clip, link its
  picture to the `.mp4`. Two pictures of the same view that are compared stand in one line,
  `![left](a.webp) ![right](b.webp "caption")`: the website lays them on top of each other with a line to drag
  (`js/pictures.js`, which also opens pictures in a window). Never draw two versions side by side into one picture. `docs_pictures.py room` takes
  those of bounced light. New guides need a title, a line about them and a
  thumbnail (`update.mjs`, `small.py`).
- The pictures that show where a link is shared: `python ../a-real-engine-website/tools/share.py` makes
  one for the first page, each game and each guide. A new game or guide needs a line
  there, and a game also one in `games` of `update.mjs`, which writes its page
  `../a-real-engine-website/site/play/<game>/index.html` from `../a-real-engine-website/site/play/index.html`.
- New Phosphor icons for the website: `python ../a-real-engine-website/tools/icons.py <name>`.
- The player for games exported to browsers: `web\build.ps1 -Player` writes it to
  `dist/web_player`, where an editor built from source finds it. Build it again
  after changes to the engine. It also puts .NET for browsers there (`web/dotnet` names its version), which games
  with C# scripts bring along. How C# is reached is in `crates/real_script`: `Native.cs` and `native.rs` on computers,
  `Browser.cs`, `browser.rs` and the editor's `web_csharp.js` in browsers. Change them together.
- Windows installer: `installer\build.ps1` builds the programs for release and
  packs them with Inno Setup into `dist\installer` (needs
  `winget install JRSoftware.InnoSetup`). It stops if a program contains the
  Windows user name, or if a library has a license that is not on the list in
  `installer/licenses.mjs`. Look at the terms before adding one there. The players for browsers, fast
  JavaScript and other systems are not in it: `installer/pack_players.mjs` packs them for the release, and the editor downloads them at the first export.
- Package for Linux: `installer/linux.sh` on Linux builds the editor and packs it with all players into `dist/installer`
  (`--pack` only packs). `build.yml` does it on an old Ubuntu, and a release takes it along. The files in it that are only for Linux are
  in `installer/linux`. The website shows "Download for Linux" by itself once the newest release has the file (`update.mjs`).
- Updates from within the editor: after changes to `crates/real_editor/src/updates` or `[Code]` in
  `installer/real-engine.iss`, run `installer\test-update.ps1 <folder>` and `python installer/test_update.py <folder>
  [good|forged|breaks|slow|missing|full]`. They update a pretended old version beside the installed one. Pictures of
  all states: `cargo run --bin real_editor -- --shot <folder> updates`.
- A release on GitHub: raise the version in `Cargo.toml`, say what is new in
  `.github/release-notes.md`, commit and push,
  then push a tag that names it (`git tag v0.4.0`, `git push origin v0.4.0`).
  `.github/workflows/release.yml` tests, builds the installer and makes the
  release. The parts are in `build.yml` and run at the same time. It also runs when code on `main` changes, and a
  release takes the installer of that run if it is finished: so push `main` and let it finish before the tag. The parts of the tests
  are in `tests.yml`, for Windows and (`linux.yml`) for Linux. Started by hand under Actions, it makes a draft instead. Only when
  the owner asks. After a release, `node ../a-real-engine-website/tools/update.mjs` renews
  `../a-real-engine-website/site/download/latest.json`,
  which tells editors that a newer version is out, with its checksum and the first points of the
  release notes (keep those under 160 letters); then deploy. The download button finds
  the newest setup by itself when it is clicked (`js/site.js`). The same command puts the notes of a new release into
  `CHANGELOG.md`, from which it makes the page `changelog/` and `changelog.md`. What agents read first is
  `../a-real-engine-website/tools/agents.md`: `update.mjs` adds the list of guides and writes `site/agents.md` from it.
- Website: the "website" server in `.claude/launch.json`, port 8090.
