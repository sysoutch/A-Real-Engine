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
- Never compare with other engines, such as "Like in Unity", in the editor, the guides, the website, clips or release notes.
  No page about another engine, and no code that runs scripts of one.
- Commit finished work locally. Never push, publish or deploy without being asked.
- Ask before downloading anything.
- This repository will be public. Keep names, email addresses, server addresses
  and passwords out of files, commits and builds. Files in `dist/` contain the
  Windows user name; copies in `website/` must not.

## Structure

- The visible name is "A Real Engine". Crates, folders and the C# namespace stay
  `real_*` and `RealEngine`.
- Feature crates depend only on `real_engine` (`real_script` also on
  `real_scene`). `real_runtime` joins them, and `real_editor` builds on that.
- `real_props` makes things (crates, doors, rocks) and figures from numbers. No generated models
  come into this repository: their licenses do not allow it everywhere. The `.glb` files of the games that show things
  are written by `cargo run -p real_props --example game_models`, never by hand, then rebuild the games.
  `cargo run -p real_props --example write -- <folder>` writes one of each kind to look at. Platforms of every body and topping in both looks, with their triangles:
  `cargo run -p real_runtime --example platforms -- --shot <folder>`. A new kind also needs its picture for the
  menu: `cargo run -p real_editor -- --shot crates/real_editor/kinds kinds`.
- `real_sprites` makes pictures from 3D models for the editor and the demos
  (desktop only). Games never contain it.
- New script functions work in all languages: add them to
  `crates/real_script/csharp/Api.cs`, and their types for TypeScript to
  `crates/real_script/src/js/types.rs` (tests check both). Then run
  `cargo run -p real_runtime --example script_api` to renew `docs/script-api.md`.
- New editor icons go through `crates/real_editor/src/icons.rs`.
- The engine is made to be used with an assistant. Its tools are listed in
  `crates/real_editor/src/assistant/tools.rs` (larger groups have a file of
  their own next to it): when the editor learns something
  new, add or extend a tool for it, then run
  `cargo run -p real_editor -- --tools docs/assistant-tools.md` (a test checks
  this). What an assistant has to know goes into
  `.claude/skills/real-engine/SKILL.md`, which new projects get a copy of.
- `.mcp.json` connects this repository's own editor. An open editor locks
  `real_editor.exe`: close it with the tool `editor_close` before building.
- Presets for new projects are in `crates/real_editor/src/templates`, and their
  scripts in `crates/real_editor/templates/scripts`, in Lua, TypeScript and C#. Change all three:
  tests compare how they play. Those in `javascript` are made from TypeScript, never by hand:
  `node crates/real_editor/templates/scripts/tools/javascript.mjs`. Pictures of a project made and played in each
  language: `cargo run -p real_editor -- --shot <folder> languages`. A test makes and plays
  every combination, so add new choices to `options.rs` first. The hub
  shows a picture of each preset (`"previews 2d-kart"` makes some of them). The pictures of 2D presets are taken from 3D models
  (`templates/art.rs`): `cargo run -p real_editor -- --shot crates/real_editor/templates/pictures art [start of a name]`, then build
  again. `phones` shows all presets on a phone. After changing what a preset makes, run
  `cargo run -p real_editor -- --shot crates/real_editor/previews previews`.
- After changing `docs/`, run `node website/tools/update.mjs`.
- The website's styles are SCSS in `website/tools/scss`, one file per part of the
  page. The same command builds them into `website/css/site.css` (needs
  `npm install -g sass`). Never edit `site.css` by hand. The foot of every page
  is written in `update.mjs` too.

## Checks before a commit

```
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --check
```

- Pictures of the editor: `cargo run -p real_editor -- --shot <folder>`
- Pictures of a demo: `cargo run -p real_demos --example coin_rush -- --shot <folder>`
- Pictures of every menu and level of Coin rush, at any size and in both styles:
  `cargo run -p real_demos --example coin_rush -- --tour <folder> 390x844 "low poly" fingers`.
  `--cards <folder>` makes the pictures of its choice of levels, which go smaller
  into `games/coin_rush/images/level_N.jpg`.
- The tiles of 2D levels: `python games/tools/tiles/build.py` draws the meadow and
  the island (seen from above) into `crates/real_editor/templates/tiles`. Every tool and state of painting:
  `cargo run -p real_editor -- --shot <folder> tiles`, and `"tiles narrow"`, `"tiles small"`,
  `"tiles large"` for other windows. `"tiles preset"` plays the 2D jump and run in both styles.
  Speed of a map of 1000 by 1000: `cargo run -p real_tiles --example level -- --time`.
- Objects that become sprites: `cargo run -p real_editor -- --shot <folder> flat` (menus, window, sides, palettes, put in
  their place, and all of them under a moving lamp), and `sprites` for the states of the window.
- The asset library lies in the repository A-Real-Engine-Assets next to this one. `python games/tools/library/build.py <its folder>` writes our entries,
  `cargo run -p real_editor -- --library <its folder> [ids]` checks them, takes their pictures and writes the list; then `update.mjs`. Its commits need the noreply
  address of GitHub. Pictures of the tab: `cargo run -p real_editor -- --shot <folder> "library <its folder>"`, and `"library-camp <its folder>"` for the pictures of the website. `"library-systems <its folder>"` plays the systems in new projects.
  The server gets it from GitHub every hour (`website/tools/fetch_library.sh`, installed by `assets_setup.ps1`).
- Every ready-made interface part in every state and theme:
  `cargo run -p real_demos --example interface_parts -- --tour <folder> 390x844
  fingers`. Its scene is written by `python games/tools/interface_parts/build.py`.
  The editor's Interface tab: `cargo run -p real_editor -- --shot <folder> parts`.
- The card while the editor starts and the loading screen of projects: `cargo run -p real_editor -- --shot <folder> opening`.
- The sprites of the Platformer: `python crates/real_demos/tools/platformer_pictures.py`.
  The letters of Glyph Mine: `cargo run -p real_demos --example letter_pictures -- <photos>`, `python
  games/tools/glyph_mine/sheet.py <photos>`, then `build.py`. Both are also in two pictures of the front page:
  `python website/tools/made.py <photos>`.
- Scripts made of nodes: `cargo run -p real_editor -- --shot <folder> nodes` shows the Nodes tab in all
  states and sizes, `nodes game` makes a small game with the mouse only and plays it, and `nodes export`
  exports it and two presets for Windows and browsers (needs `web\build.ps1 -Player`). How an AI
  writes them as Markdown is in `crates/real_script/src/nodes/markdown`; tests read the examples in the guide and the skill.
- The same for Glyph Mine: `cargo run -p real_demos --example glyph_mine -- --tour
  <folder> 390x844 fingers`. Its scenes, prefabs, sounds and images are written by
  `python games/tools/glyph_mine/build.py` from the letters in `games/glyph_mine/art`
  and the maps in `levels`: change those and the builder, never the files it writes.
- Gem digger shows ground made of volume: `cargo run -p real_demos --example gem_digger
  -- --shot <folder>`. `python games/tools/gem_digger/build.py` writes its scene,
  prefabs and small models. Its ground is `terrain/cliffs.terrain`, shaped in the editor.
- Meltdown shows rock that melts: `cargo run -p real_demos --example meltdown -- --shot
  <folder>`. `python games/tools/meltdown/build.py` writes its scene. All states of melting:
  `cargo run -p real_melt --example states -- <folder> high`.
- The music of the games comes from the Beat Maker of URage. `node games/tools/music.mjs
  [--new] [names]` renders the songs in `games/tools/music` (the Beat Maker opens them)
  for the games and the website, and `--new` composes others. Rebuild the games after it.
- Browser: `web\build.ps1 coin_rush -Package real_demos`, then the "web" server in
  `.claude/launch.json`. Add `?webgl` to the address to test WebGL2.
  `python website/tools/games.py` copies the builds of the games into
  `website/play` without the Windows user name and updates their sizes. Git leaves
  out the large `game_bg.wasm`: `python website/tools/publish_games.py` uploads them to the
  public repository A-Real-Engine-Games. That is a push, so only when asked, and before a
  deploy, which stops if a game is missing there. With the deploy the server fetches new ones
  itself (`fetch_games.sh`). Pages take a game from the own server, and from GitHub only if
  that fails. On this computer they take the local files; add `?online` to skip those.
- A game goes off the website with `away: true` in `website/play/play.js`, and `update.mjs`: its page says that it comes back,
  and neither the server nor GitHub keeps its program. Taking the word out brings it back. Then `publish_games.py`, and a deploy.
- After every change to a shader: rebuild the games, start the "website" server
  and run `node web/check.mjs [address] [folder]`. It plays them in a Chrome of
  its own as a phone, with WebGPU and WebGL. Browsers refuse shaders that Windows
  accepts, and the game is then black. For a build that is not on the website, start
  the "web" server: `node web/check.mjs http://localhost:8080 <folder> 9451 glyph_mine`.
- Never start several games, demos, editors or browsers with games at once, also not for
  checks and pictures: one after the other.
- The game type Hybrid in every look with every camera: `cargo run -p real_editor -- --shot <folder> hybrid`, and `"hybrid wide"` and `"hybrid high"` for phones. The demo
  `games/hybrid` is made of it: `--shot <folder> "hybrid project"`, then `python games/tools/hybrid/build.py <folder>`, never by hand. Its pictures: the example `hybrid`, and
  `python website/tools/pictures.py hybrid`.
- Swimming, climbing, riding and all gaits of the horse: `cargo run -p real_runtime --example moves -- --shot <folder>`, and
  hands and feet that reach: the example `limbs`.
- A hundred figures that find their way: `cargo run -p real_demos --example walkers -- --shot
  <folder>`, and `-- --measure` for how long a step takes.
- Speed in a browser: never trust the app's built-in browser for it, which
  slows hidden pages. Measure in a Chrome window of its own.
- Scripts for three.js run in `crates/real_script/src/js/three` (JavaScript) and `three.rs`. Sky garden
  shows it: `cargo run -p real_demos --example sky_garden -- --shot <folder>`. After changes, compare with
  the real three.js: `cargo run -p real_demos --example three_page -- <page.js> games/coin_rush <pictures>`
  for the pages in `games/tools/three_pages/pages`, and `node games/tools/three_pages/chrome.mjs
  <node_modules/three> games/coin_rush <pictures>` for the same ones in Chrome.
- Car maker and Ship maker show vehicles made from code: `cargo run -p real_demos --example
  car_maker -- --shot <folder>`, and the same with `ship_maker`. Both are in `src/makers`.
- The logo is a gem whose shape and colors are in `website/tools/gem.mjs`. After changing it, run `update.mjs`,
  `share.py`, `edges.py` and `update.mjs` again: they write it for the website, the editor (`gem.rs`, never by hand), the
  installer and all icons.
- What the website is made of is drawn by scripts: `python website/tools/edges.py` (edges between
  its parts, shapes of pictures) and `python website/tools/materials.py` (boards, slabs, paper).
- Clips on the website: `python website/tools/clips.py [name]` films them anew.
  Pictures and clips of the guides: `python website/tools/docs_pictures.py [guide]`.
  Pictures of the front page: `python website/tools/pictures.py [part]`. The part `hero`
  makes the slides at its top (`img/hero`, in three sizes, also behind the loading bar of the games).
  After either, or after changing a picture in `website/img`, run
  `python website/tools/small.py` for the smaller sizes, then `update.mjs`.
- A guide's pictures are plain Markdown with a caption:
  `![what it shows](../website/img/docs/x.webp "caption")`. For a clip, link its
  picture to the `.mp4`. New guides need a title, a line about them and a
  thumbnail (`update.mjs`, `small.py`).
- The pictures that show where a link is shared: `python website/tools/share.py` makes
  one for the first page, each game and each guide. A new game or guide needs a line
  there, and a game also one in `games` of `update.mjs`, which writes its page
  `website/play/<game>/index.html` from `website/play/index.html`.
- New Phosphor icons for the website: `python website/tools/icons.py <name>`.
- The player for games exported to browsers: `web\build.ps1 -Player` writes it to
  `dist/web_player`, where an editor built from source finds it. Build it again
  after changes to the engine. It also puts .NET for browsers there (`web/dotnet` names its version), which games
  with C# scripts bring along. How C# is reached is in `crates/real_script`: `Native.cs` and `native.rs` on computers,
  `Browser.cs`, `browser.rs` and the editor's `web_csharp.js` in browsers. Change them together.
- Windows installer: `installer\build.ps1` builds the programs for release and
  packs them with Inno Setup into `dist\installer` (needs
  `winget install JRSoftware.InnoSetup`). It stops if a program contains the
  Windows user name, or if a library has a license that is not on the list in
  `installer/licenses.mjs`. Look at the terms before adding one there.
- Updates from within the editor: after changes to `crates/real_editor/src/updates` or `[Code]` in
  `installer/real-engine.iss`, run `installer\test-update.ps1 <folder>` and `python installer/test_update.py <folder>
  [good|forged|breaks|slow|missing|full]`. They update a pretended old version beside the installed one. Pictures of
  all states: `cargo run -p real_editor -- --shot <folder> updates`.
- A release on GitHub: raise the version in `Cargo.toml`, say what is new in
  `.github/release-notes.md`, commit and push,
  then push a tag that names it (`git tag v0.4.0`, `git push origin v0.4.0`).
  `.github/workflows/release.yml` tests, builds the installer and makes the
  release. The parts are in `build.yml` and run at the same time. It also runs when code on `main` changes:
  only what that saves makes releases faster, so push `main` and let it finish before the tag. Started by hand under Actions, it makes a draft instead. Only when
  the owner asks. After a release, `node website/tools/update.mjs` renews
  `website/download/latest.json`,
  which tells editors that a newer version is out, with its checksum and the first points of the
  release notes (keep those under 160 letters); then deploy. The download button finds
  the newest setup by itself when it is clicked (`js/site.js`). The same command puts the notes of a new release into
  `CHANGELOG.md`, from which it makes the page `changelog/` and `changelog.md`. What agents read first is
  `website/agents.md` (written by hand) and `llms.md`.
- Website: the "website" server in `.claude/launch.json`, port 8090.
