# How `games.profdata` is made

Clang puts the parts of QuickJS that run all the time together, if it knows which ones those are. That is recorded
while a game with much JavaScript plays, and makes scripts about a sixth faster. A profile that no longer fits does no
harm: functions that have changed are built as without one. Record it anew after larger changes to `quickjs.c`, and with
a new version of Clang, which must be the one that builds the engine.

In Git Bash, with LLVM in `C:/Program Files/LLVM`:

```
export QUICKJS_RECORD=<an empty folder>
export QUICKJS_RECORD_LIBRARIES="C:/Program Files/LLVM/lib/clang/21/lib/windows"
cargo build --release --example three_play
target/release/examples/three_play <project> <pictures> "2:+Enter 2.2:-Enter 7:+KeyW 12:-KeyW 18:end"
unset QUICKJS_RECORD QUICKJS_RECORD_LIBRARIES
"C:/Program Files/LLVM/bin/llvm-profdata" merge -o vendor/rquickjs-sys/quickjs/games.profdata <the folder>/*.profraw
```

Then build again. The programs made for recording are slow, so never measure or give away those.
