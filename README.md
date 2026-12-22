# A Real Engine

A game engine for 2D and 3D games, written in Rust. Build scenes in the editor,
write the game in Lua or C#, and run it on Windows or in a browser.

The engine is young. `memory-bank/tasks.md` shows what works and what is planned.

Website, with games to play in the browser and the setup for Windows:
[arealengine.com](https://arealengine.com)

## Start

Install [Rust](https://rustup.rs), then run this in this folder:

```
cargo run -p real_editor
```

Open `games/coin_rush` in the editor and press Play, or play it without the
editor:

```
cargo run -p real_runtime -- games/coin_rush
```

C# scripts also need the .NET SDK 10.

## Guides

- [Working with an assistant](docs/assistant.md) such as Claude, which builds
  and plays the game in the open editor while you watch, and
  [its tools](docs/assistant-tools.md)
- [Scripting in Lua](docs/scripting.md) and [in C#](docs/csharp.md), and
  [all script functions](docs/script-api.md)
- [3D models](docs/models.md)
- [Animation](docs/animation.md)
- [User interfaces](docs/interface.md)

## In the browser

Needs `rustup target add wasm32-unknown-unknown` and
`cargo install wasm-bindgen-cli --version 0.2.130`. In PowerShell:

```
.\web\build.ps1 coin_rush -Package real_demos
node web/serve.mjs
```

Then open http://localhost:8080/coin_rush/.

## License

[MIT](LICENSE). Icons are from Phosphor, also under the
[MIT license](crates/real_ui/icons/LICENSE.txt). The libraries and fonts that the
engine uses have their own licenses.
