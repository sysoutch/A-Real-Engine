# Architecture

| Crate | Owns |
| --- | --- |
| `real_engine` | App loop, time, input, transforms, assets, renderer |
| `real_physics` | Rapier 2D and 3D behind shared components |
| `real_particles` | Emitters; writes `Billboards` every frame |
| `real_audio` | Sound effects, music, positional audio |
| `real_scene` | Component registry, RON scenes, prefabs |
| `real_demos` | Small games that show and test the engine; uses all crates |

Each feature crate exposes `pub fn plugin(app: &mut App)`, used as
`app.add_plugin(real_physics::plugin)`. Feature crates depend on `real_engine`,
never on each other.

Several sessions may work in this folder at once:

- Do not commit, switch branches or discard changes. The main session commits.
- Change only your own crate. Ask before touching `real_engine`.
- Build and test with `-p <crate>`.
- Write notes to `memory-bank/progress-<crate>.md`, not to shared files.

Stage order: `Startup`, then per frame `FixedUpdate` and `FixedPost` (zero or
more times), `PreUpdate`, `Update`, `PostUpdate`, draw. Physics writes smooth
positions in `PreUpdate`. `GlobalTransform` is written in `PostUpdate` by
`EngineSet::Transforms`; run after that set to read it.
