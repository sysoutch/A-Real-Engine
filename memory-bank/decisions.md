# Decisions

| Area | Choice | Reason |
| --- | --- | --- |
| Rendering | `wgpu` 30 | Vulkan, DX12, Metal and web; must match `egui-wgpu` |
| Math | `glam` 0.33 | Must match the version Rapier uses |
| Windowing | `winit` 0.30 | 0.31 is still a beta |
| Game objects | `bevy_ecs` on its own | Mature ECS without taking all of Bevy |
| Physics | `rapier2d`, `rapier3d` | One API over both, fixed timestep |
| Editor | `egui`, not Tauri | Draws in the same renderer as the game view |
| Scripting | Lua, then C# and JavaScript/TypeScript, one shared script API | Lua is small and runs everywhere; C# needs the .NET runtime, so desktop first |
| Name | "A Real Engine", chosen by the user. Crates, folders and the C# namespace stay `real_*` and `RealEngine` | Renaming them has no use for anyone |
| License | MIT, open source | Chosen by the user. Everyone may use it, also in games they sell |
| Website | arealengine.com, on the user's own Vultr server | Static files only, so any web server works. Steps in `moving.md` |
| C# | .NET 10 inside the program (hostfxr), compiled with the SDK's own `csc` | No MSBuild, NuGet or network needed, and reloading takes about a second. Players will need .NET too until export brings it along (GAME-12, export) |
| Icons | Phosphor, regular style, through `egui-phosphor` (MIT) | Chosen by the user. No emojis in the editor; new icons go through `real_editor/src/icons.rs` |
| Lua runtime | `omnilua` 0.7.6, standard Lua 5.4 in Rust | Works in the browser. `mlua` needs a C compiler for that, and any script error in `luaur` stopped the whole web page. Young, and slow at vector math, so scripts only see our own API and it can be replaced |
| Game UI | Own crate `real_ui`, not `egui` | Players need a look of its own, gamepads and scene files; `egui` is for tools |
| Text | `cosmic-text` 0.19, with the font from `epaint_default_fonts` | Plain Rust, so it works in the browser; handles all scripts and right-to-left text |
| Models | glTF only, a file acts as a prefab | Open format that all tools export; FBX has no good reader in plain Rust |
| Bump textures | Directions come from neighboring pixels, not stored tangents | Works on every mesh, with less memory. Slightly less exact than tangents |
| three.js | Not supported directly | It is its own renderer; glTF models carry over |
| Scenes | RON text files | Readable and easy to diff |
| Platforms | Windows, web, Android, then Linux, macOS, iOS | Consoles need licensed SDKs |
| Web graphics | WebGPU, with WebGL2 fallback | No compute or storage buffers in core rendering, so both work |
| Blending | In sRGB on every platform | Browsers with WebGPU offer nothing else, and a game should look the same everywhere. To revisit with HDR (REND-9) |
| Volumetrics | Ray marching in fragment shaders, on every platform | No compute shaders, so WebGL2 works with fewer steps |
| Ray tracing | Optional extra after volumetrics, never required | Experimental in `wgpu`, and not available on web or most phones |
| Tests | Short, on behavior that breaks silently | Effort goes into implementation |

## Conventions

- Right-handed, Y up, meters, radians. 3D cameras look down -Z.
- 2D uses the same `Transform`; Z is the draw layer.
- Gameplay that affects physics runs in the fixed-update stage.
