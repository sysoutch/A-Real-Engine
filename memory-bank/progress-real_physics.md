# Progress: real_physics

Done: PHYS-1, PHYS-2, PHYS-3, PHYS-4, PHYS-5, PHYS-6, PHYS-7, PHYS-9.
Not started: PHYS-8 (debug drawing needs REND-14).

## Usage

```rust
app.add_plugin(real_physics::plugin);

// Level geometry: a collider without a body. `Dimension` defaults to D3.
commands.spawn((Transform::default(), Collider::rect(Vec2::new(20.0, 1.0)), Dimension::D2));

// A crate.
commands.spawn((
    Transform::from_xyz(0.0, 5.0, 0.0),
    RigidBody::dynamic(),
    Collider::rect(Vec2::ONE).with_layers(LAYER_CRATE, u32::MAX),
    Dimension::D2,
));

// A player. In FixedUpdate, set the horizontal velocity and jump.
commands.spawn((
    Transform::from_xyz(0.0, 2.0, 0.0),
    CharacterController::default(),
    Collider::capsule(0.3, 1.8),
    Dimension::D2,
));
fn play(mut players: Query<(&mut Velocity, &CharacterState)>, input: Res<Input>) {
    for (mut velocity, state) in &mut players {
        velocity.linear.x = 5.0;
        if state.grounded && input.key_pressed(KeyCode::Space) {
            velocity.linear.y = 6.0;
        }
    }
}

// Queries and messages.
fn look(physics: Res<Physics>, mut entered: MessageReader<TriggerStarted>) {
    let filter = PhysicsFilter::mask(LAYER_CRATE);
    let hit = physics.raycast(Dimension::D2, Vec3::ZERO, Vec3::X, 10.0, filter);
}
```

## Good to know

- A `Collider` below a `RigidBody` in the hierarchy joins that body.
- `Transform` is the simulated pose in `FixedUpdate`. In `Update`, order camera
  systems `.after(PhysicsSet::Interpolate)` to follow the smooth, drawn pose.
- Changing `Transform` teleports dynamic and fixed bodies. Kinematic bodies
  sweep there and push things; add `Teleport` to jump.
- Settings components use `serde`; no Rapier handles are stored in components.
  Do not save `CharacterState` or `Teleport`.
- `Joint` stores two entities. Loading a scene must remap them with
  `Component::map_entities`.
- `src/backend.rs` is compiled twice, once in `dim2.rs` and once in `dim3.rs`.
- 2D characters use `src/walk2d.rs`, because Rapier 0.36 only recognizes walls
  and steep slopes in 2D when walking right.

## Known gaps

- Queries see the world as of the last fixed step. Something spawned or moved
  since then is found one step later.
- Dynamic bodies parented to other moving bodies are supported but not tested.
  Use a joint, or a child collider, where possible.
- Non-uniform scale on spheres and capsules uses the largest axis. Skewed
  hierarchies are not supported.
- Characters do not crouch or resize by themselves, and rotating platforms do
  not turn the character.
- Transform propagation in `real_engine` is private, so the plugin finds it by
  its system name, which needs the `bevy_ecs` "debug" feature. If that system is
  renamed, interpolation breaks and `interpolation_does_not_feed_back` fails.

## Wanted from real_engine

- A public system set for `propagate_transforms`, to replace that lookup.
- A stage or set that always runs first in `Update`, so that cameras follow
  smoothly without explicit ordering.
