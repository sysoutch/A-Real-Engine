# Progress

Newest first. Task IDs refer to `tasks.md`. Feature crates keep their own
`progress-<crate>.md`.

## 2026-12-22

- DEMO-1 and DEMO-2 done: `cargo run -p real_demos --example platformer` and
  `--example knockdown`. A bot plays both in the tests. In the browser, keyboard
  and mouse clicks work and both draw correctly.
  - Not checked: frame rate on any platform, sound by ear, mouse look in a
    browser (the built-in browser refuses the mouse lock), gamepads, phones.
- PHYS-1 to 7, PART-1 to 6 and AUD-1 to 4 done. `EngineSet::Transforms`,
  `Stage::PreUpdate` and stretched billboards added to the core for them.

- SCEN-1 to SCEN-6 done in `real_scene`: registry, RON scenes, prefabs,
  loading and unloading, file versions, player saves.
  - Meshes, materials and images are saved by name (`Assets::add_named`).
  - Overrides apply to a prefab's first entity only, not to its children.
  - Player saves use files, so they do not work in the browser yet.
- Physics, particles and audio started in separate sessions.
- Renderer working, with water, snow and ice, and grass. See them with
  `cargo run --example shaders`.
  - Sprites and the orthographic camera are written but not checked on screen.
  - No glTF import, mipmaps, bloom or culling yet.
- Core done: app loop, time, input, transforms, window.
- SHIP-2 started: the shader showcase runs in a browser with WebGPU and with
  WebGL2 (5.7 MB before compression). Frame rate, input and phones not tested.
- Git is set up on branch `main`, on this computer only.
- Browser build: `web/build.ps1`, then `node web/serve.mjs`. Add `?webgl` to
  the address to test without WebGPU.
- Volumetrics (VOL) and optional ray tracing (RT) added to the plan.
- Taskitty is not installed, so planning lives in this folder.
