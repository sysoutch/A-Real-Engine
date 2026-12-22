# Progress: real_particles

Done: PART-1, PART-2, PART-3, PART-4, PART-5, PART-6. Not started: PART-7 (GPU
simulation).

## Use

```rust
app.add_plugin(real_particles::plugin);

// Looping, in 3D.
commands.spawn((ParticleEmitter::new(presets::fire()), Transform::from_xyz(0.0, 1.0, 0.0)));
// One explosion in 2D. The entity despawns by itself.
commands.spawn((ParticleEmitter::new(presets::explosion().in_2d()), Transform::from_xyz(3.0, 2.0, 5.0)));
// Custom settings with a flipbook image.
let settings = EmitterSettings {
    rate: 40.0,
    shape: Shape::Cone { angle: 0.3, radius: 0.1 },
    lifetime: (0.5, 1.5).into(),
    flipbook: Some(Flipbook { columns: 4, rows: 4, play: FlipbookPlay::OverLifetime }),
    ..Default::default()
};
commands.spawn(ParticleEmitter::new(settings).with_image(image));
// Control: emitter.start(), .stop(), .restart(), .is_playing(), .is_finished()
```

Pictures: `cargo run -p real_particles --example particles -- --shot <folder>`.
The folder must exist.

## Good to know

- `ParticleEmitter` saves as its settings only; missing fields use defaults. The
  image must be assigned again after loading a scene.
- Emitters aim along their own +Y. Gravity and wind use the world's axes.
- Scaling the transform scales the whole effect, including gravity and speed.
  Use that for 2D worlds measured in pixels.
- Without a seed, the random numbers depend on the entity. Set `seed` when a
  result must repeat.
- The plugin clears `Billboards` every frame. Add your own in
  `Stage::PostUpdate`, `.after(ParticleSet)`.
- `presets::explosion` and `presets::dust` play once and despawn their entity.

## Known gaps

- `Billboard` is square, so sparks are dots and not streaks. It would need a
  width and height, or a stretch direction, in `real_engine`.
- Particles show a hard edge where they cut into geometry. Fixing it needs
  scene depth in the sprite shader.
- `Billboard` colors are clamped to 0..1, so there is no HDR glow until REND-9.
- No collision, sub-emitters, trails, or culling of emitters out of view.
- Flipbook frames may bleed into each other at the edges when filtered; leave a
  transparent border around each frame.
- Speed has no curve over lifetime. Drag, gravity, wind and turbulence shape it.

## Requests for real_engine

- A public system set for `propagate_transforms`. This crate and `real_physics`
  currently find it by system name, which fails silently if it is renamed, or if
  the `debug` feature of `bevy_ecs` is turned off.
- Non-square billboards, see above.
