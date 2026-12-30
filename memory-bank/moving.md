# Moving to another computer

## Copy

The whole folder, with the hidden `.git` folder, but without `target/` (34 GB)
and `dist/`. Both are made again by building. The rest is about 60 MB.

Conversations with Claude do not come along. What it needs to know is in
`CLAUDE.md` and in this folder.

## Install on the new computer

| What | Needed for |
| --- | --- |
| Visual Studio Build Tools with "Desktop development with C++" | Building anything in Rust on Windows |
| V8, optional | Compiles JavaScript as Chrome does: `cargo build --release --config .cargo/v8.toml --features real_runtime/v8 --bin real_player_fast`. Next to an editor, it lets it export games with fast JavaScript. The first build downloads about 40 MB from the releases of `denoland/rusty_v8` on GitHub |
| LLVM (`winget install LLVM.LLVM`), optional | On Windows, `vendor/rquickjs-sys` then builds QuickJS with Clang: scripts in JavaScript and TypeScript are faster on computers. Without it, everything works |
| Rust from rustup.rs (1.100.1 was used) | Everything |
| Git | Saving versions |
| Node.js (26 was used) | The two local web servers and the website's guides |
| .NET SDK 10 (10.0.405 was used) | C# scripts |
| `rustup target add wasm32-unknown-unknown` | Browser builds |
| `cargo install wasm-bindgen-cli --version 0.2.130` | Browser builds. The version must match `Cargo.lock` |
| `winget install JRSoftware.InnoSetup` (6.7.3 was used) | The Windows installer, `installer\build.ps1` |
| `npm install -g sass`, and Python with Pillow | The website's styles, and its picture for shared links |

## Check that it works

1. `cargo quick --workspace`, which is `cargo test` without building the examples. The first time takes long, because it builds
   everything. Without the .NET SDK 10, tests of C# are skipped and still count
   as passed: `cargo test -p real_script csharp -- --nocapture` prints "skipped"
   then. An older SDK is not enough.
2. `cargo run -p real_editor`, open `games/coin_rush` and press Play.
3. `web\build.ps1 coin_rush -Package real_demos`. It fails at the end when
   `wasm-bindgen --version` is not the one in `Cargo.lock`.
4. `git status` shows no changes.

## Next: put the website online

- Address: arealengine.com, registered. Host: the owner's own Vultr server.
  Nothing is set up on it yet.
- Upload `site/` of A-Real-Engine-Website only, never `dist/`. About 40 MB; `tools/` is not
  needed there. All files are static.
- `tools\deploy.ps1` there does it: `-Check` shows what would be sent,
  `-Setup` also installs `tools/nginx.conf` and asks certbot for a
  certificate. The server's name comes from the `AREALENGINE_DEPLOY` variable of
  your user, not from the repository. It refuses files that contain the
  Windows user name.
- The server must send `.wasm` as `application/wasm`, compress it, and use HTTPS
  (WebGPU does not work without it).
- Point the domain's A record (and AAAA for IPv6) to the server, also for `www`.
- Open to search engines and assistants since the settings of 2026-12-23.
  `update.mjs` writes `sitemap.xml`, `llms.md`, `llms-full.md`, `changelog.md` and a Markdown
  copy of each guide. The sitemap is submitted by hand, once, in Google Search
  Console and Bing Webmaster Tools.
- Still missing: where the code will be public, and a contact for the page.
- Sign in to the server with an SSH key. Never store its password in this folder.
