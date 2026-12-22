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
| Lua runtime | `omnilua` 0.7.6, standard Lua 5.4 in Rust | Works in the browser. `mlua` needs a C compiler for that, and any script error in `luaur` stopped the whole web page. Young, and slow at vector math, so scripts only see our own API and it can be replaced |
| three.js | Not supported directly | It is its own renderer; glTF models carry over |
| Scenes | RON text files | Readable and easy to diff |
| Platforms | Windows, web, Android, then Linux, macOS, iOS | Consoles need licensed SDKs |
| Web graphics | WebGPU, with WebGL2 fallback | No compute or storage buffers in core rendering, so both work |
| Volumetrics | Ray marching in fragment shaders, on every platform | No compute shaders, so WebGL2 works with fewer steps |
| Ray tracing | Optional extra after volumetrics, never required | Experimental in `wgpu`, and not available on web or most phones |
| Tests | Short, on behavior that breaks silently | Effort goes into implementation |

## Conventions

- Right-handed, Y up, meters, radians. 3D cameras look down -Z.
- 2D uses the same `Transform`; Z is the draw layer.
- Gameplay that affects physics runs in the fixed-update stage.
