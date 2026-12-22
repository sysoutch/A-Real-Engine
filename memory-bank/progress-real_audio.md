# Progress: real_audio

Done: AUD-1, AUD-2, AUD-3, AUD-4. Checked with `cargo test -p real_audio` and a
wasm32 check. Not yet heard in a real game or run in a browser.

## Example

```rust
use real_audio::*;

app.add_plugin(real_audio::plugin);

fn setup(mut sounds: ResMut<Assets<Sound>>, mut audio: ResMut<Audio>, mut commands: Commands) {
    let coin = sounds.add(Synth::coin().into());
    let theme = sounds.add(Sound::streamed(&include_bytes!("theme.ogg")[..]).unwrap());

    audio.play(coin);
    audio.play_with(coin, Play { pitch_variation: 0.1, ..Play::at(Vec3::X) });
    audio.play_music(theme, 1.5); // crossfades; does nothing if already playing

    commands.spawn((Camera::orthographic(10.0), AudioListener::two_d()));
    commands.spawn((
        Transform::from_xyz(4.0, 0.0, 0.0),
        AudioSource::looping(coin).with_falloff(Falloff::new(1.0, 12.0)),
    ));
}
```

- Volumes: change the `AudioSettings` resource; it implements serde.
- Tests and tools: insert `Audio::silent()` before the plugin.
- `cargo test -p real_audio -- --ignored` also tries the real device, muted.

## How it works

- `Audio` holds what the game wants to hear. `sync_audio` runs in `PostUpdate`
  and makes the device match. Without a device, sounds count down silently, so
  `is_playing` and `finished` still work.
- Distance and pan are computed here, not with kira's spatial tracks. That
  allows ignoring Z and has no limit on tracks per source.
- Looping sources out of earshot do not start until they can be heard.
- In browsers the device opens after the first click or key press. Music and
  loops join in then; one-shots before it are lost.

## Known gaps

- Web: no streaming, so music is decoded into memory (about 20 MB per minute
  at 44.1 kHz). `Sound::streamed` handles this by itself.
- Streamed music stays compressed in memory; it is not read from disk.
- Each group plays at most 256 sounds; extra one-shots are silent.
- If the device is unplugged and no other exists, sound returns only after
  `Audio::reconnect()`. Switching to another default device is automatic.
- No Doppler, reverb or occlusion. kira has effects for the first game that
  needs them.
- Nothing pauses by itself when the window loses focus; call
  `Audio::set_all_paused`.

## Wanted from real_engine

- A public system set for `propagate_transforms`, so other crates can run after
  it. Until then `spatial.rs` computes the world matrix from `Transform` and
  `ChildOf` itself, and ignores values written directly to `GlobalTransform`.
- `Handle<T>`: `Debug` should not need `T: Debug`; `Hash` would help too.
