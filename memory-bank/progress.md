# Progress

Newest first. Task IDs refer to `tasks.md`. Feature crates keep their own
`progress-<crate>.md`.

## 2026-12-22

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
- The engine compiles for the web, but starting in a browser is not written.
- Git is not installed, so there is no version history.
- Taskitty is not installed, so planning lives in this folder.
