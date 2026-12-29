# What is different from rquickjs-sys 0.15.0

This is [rquickjs-sys](https://crates.io/crates/rquickjs-sys) 0.15.0 by Mees Delzenne, with
[QuickJS-ng](https://github.com/quickjs-ng/quickjs) in it. Both are under the MIT license, see `LICENSE` and `quickjs/LICENSE`.
`[patch.crates-io]` in the `Cargo.toml` of the repository puts it in place of the original.

- `quickjs/quickjs.c`: `DIRECT_DISPATCH` is on for Clang on Windows too. The original turns it off for everything
  that says it is `_MSC_VER`, which Clang does as well.
- `quickjs/quickjs.c`: `OP_CMP` compares numbers with a fraction at once (`<`, `<=`, `>`, `>=`, `==`, `!=`, `===`, `!==`).
  The original does this only for whole numbers, and calls a slow function for all others.
- `build.rs`: on Windows it takes `clang-cl.exe` if it finds one: on the `PATH`, in `Program Files/LLVM`, or the one of
  Visual Studio. Without one, or with `CC` or
  `QUICKJS_WITHOUT_CLANG` set, everything is as in the original.
- Left out: everything for WebAssembly, the tools and tests of QuickJS, and the bindings of rarer systems.
  `LICENSE` comes from the crate `rquickjs`, because this one has no file with it.

For a newer version: copy it anew, make these changes again, and raise the version of `rquickjs` with it.
