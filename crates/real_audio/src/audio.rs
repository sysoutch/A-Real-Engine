use std::collections::HashMap;

use bevy_ecs::prelude::*;
use kira::DefaultBackend;
use real_engine::prelude::{Handle, Time, Vec3};

use crate::device::{Device, Mix, Playing, SMOOTH};
use crate::spatial::{hear, world_matrix, Ear, Nodes, Sounds, SourceState};
use crate::synth::Random;
use crate::{AudioListener, AudioSettings, AudioSource, Falloff, Group, Sound};

/// Seconds between attempts to start a loop that could not start.
const RETRY: f32 = 0.5;

/// Identifies one playing copy of a sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SoundId(u64);

/// Options for [`Audio::play_with`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Play {
    pub group: Group,
    pub volume: f32,
    /// Playback speed: 2 is one octave higher and twice as fast.
    pub pitch: f32,
    /// Random pitch change per play: 0.1 means up to 10% up or down. Keeps
    /// repeated sounds such as footsteps from sounding mechanical.
    pub pitch_variation: f32,
    /// -1 is left, 1 is right.
    pub pan: f32,
    /// Plays until [`Audio::stop`].
    pub looping: bool,
    /// Where in the world it plays, or `None` for everywhere.
    pub position: Option<Vec3>,
    /// Only used with a position.
    pub falloff: Falloff,
}

impl Default for Play {
    fn default() -> Self {
        Self {
            group: Group::default(),
            volume: 1.0,
            pitch: 1.0,
            pitch_variation: 0.0,
            pan: 0.0,
            looping: false,
            position: None,
            falloff: Falloff::default(),
        }
    }
}

impl Play {
    /// Plays at a fixed place in the world.
    pub fn at(position: Vec3) -> Self {
        Self {
            position: Some(position),
            ..Self::default()
        }
    }
}

/// Options for [`Audio::play_music_with`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Music {
    pub volume: f32,
    pub looping: bool,
    /// Seconds to fade this music in and the previous music out.
    pub fade: f32,
}

impl Default for Music {
    fn default() -> Self {
        Self {
            volume: 1.0,
            looping: true,
            fade: 0.0,
        }
    }
}

enum Output {
    /// Not tried yet, or waiting for the first click in a browser.
    Closed,
    Open(Box<Device>),
    /// There is no device; everything runs silently.
    Silent,
}

/// Plays sounds and music. Requests take effect at the end of the frame.
#[derive(Resource)]
pub struct Audio {
    output: Output,
    music: Option<Voice>,
    voices: Vec<Voice>,
    sources: HashMap<Entity, Voice>,
    paused: [bool; Group::ALL.len()],
    all_paused: bool,
    random: Random,
    next_id: u64,
    warned_no_listener: bool,
}

impl Default for Audio {
    fn default() -> Self {
        Self::new(Output::Closed)
    }
}

impl Audio {
    fn new(output: Output) -> Self {
        Self {
            output,
            music: None,
            voices: Vec::new(),
            sources: HashMap::new(),
            paused: Default::default(),
            all_paused: false,
            random: Random::default(),
            next_id: 0,
            warned_no_listener: false,
        }
    }

    /// Never opens an audio device. Everything else behaves the same.
    pub fn silent() -> Self {
        Self::new(Output::Silent)
    }

    /// False if there is no audio device, or in a browser before the player's
    /// first click or key press.
    pub fn has_device(&self) -> bool {
        matches!(self.output, Output::Open(_))
    }

    /// Opens the default device again, for example from an options menu after
    /// headphones were plugged in. Music and sources start over.
    pub fn reconnect(&mut self) {
        self.output = Output::Closed;
        self.voices.retain(|voice| voice.looping);
        let sources = self.sources.values_mut();
        for voice in sources.chain(&mut self.voices).chain(&mut self.music) {
            voice.playing = None;
        }
    }

    /// Plays a sound effect once.
    pub fn play(&mut self, sound: Handle<Sound>) -> SoundId {
        self.play_with(sound, Play::default())
    }

    pub fn play_with(&mut self, sound: Handle<Sound>, options: Play) -> SoundId {
        self.next_id += 1;
        let id = SoundId(self.next_id);
        self.voices.push(Voice {
            id,
            group: options.group,
            volume: options.volume,
            pitch: options.pitch * (1.0 + self.random.signed() * options.pitch_variation),
            pan: options.pan,
            looping: options.looping,
            place: options.position.map(|position| (position, options.falloff)),
            ..Voice::new(sound)
        });
        id
    }

    /// Fades a sound out over `fade` seconds. Does nothing if it has ended.
    pub fn stop(&mut self, id: SoundId, fade: f32) {
        if let Some(index) = self.voices.iter().position(|voice| voice.id == id) {
            self.voices.swap_remove(index).stop(fade);
        }
    }

    /// Stops everything started with [`Audio::play`], but not music or sources.
    pub fn stop_all(&mut self, fade: f32) {
        for voice in self.voices.drain(..) {
            voice.stop(fade);
        }
    }

    /// Whether a sound started with [`Audio::play`] has not ended yet.
    pub fn is_playing(&self, id: SoundId) -> bool {
        self.voices.iter().any(|voice| voice.id == id)
    }

    /// Loops `sound` as music, crossfading from the previous music over `fade`
    /// seconds. Does nothing if it is already the current music, so every
    /// scene can simply ask for its own.
    pub fn play_music(&mut self, sound: Handle<Sound>, fade: f32) {
        let options = Music {
            fade,
            ..Music::default()
        };
        self.play_music_with(sound, options);
    }

    pub fn play_music_with(&mut self, sound: Handle<Sound>, options: Music) {
        if let Some(music) = self.music.as_mut().filter(|music| music.sound == sound) {
            music.looping = options.looping;
            self.set_music_volume(options.volume, options.fade);
            self.resume_music(options.fade);
            return;
        }
        self.stop_music(options.fade);
        self.music = Some(Voice {
            group: Group::Music,
            volume: options.volume,
            looping: options.looping,
            fade_in: options.fade,
            ..Voice::new(sound)
        });
    }

    pub fn stop_music(&mut self, fade: f32) {
        if let Some(music) = self.music.take() {
            music.stop(fade);
        }
    }

    pub fn pause_music(&mut self, fade: f32) {
        self.set_music_paused(true, fade);
    }

    pub fn resume_music(&mut self, fade: f32) {
        self.set_music_paused(false, fade);
    }

    /// Changes the volume of the current music only, for example to make room
    /// for dialogue. The player's setting is in [`AudioSettings`].
    pub fn set_music_volume(&mut self, volume: f32, fade: f32) {
        if let Some(music) = &mut self.music {
            music.volume = volume;
            music.mix_fade = fade.max(SMOOTH);
        }
    }

    /// The current music, or `None` after it was stopped or has ended.
    pub fn music(&self) -> Option<Handle<Sound>> {
        self.music.as_ref().map(|music| music.sound)
    }

    /// Freezes a group, for example the effects while a menu is open.
    pub fn set_group_paused(&mut self, group: Group, paused: bool) {
        self.paused[group as usize] = paused;
    }

    /// Freezes all sound, for example while the game is in the background.
    pub fn set_all_paused(&mut self, paused: bool) {
        self.all_paused = paused;
    }

    fn set_music_paused(&mut self, paused: bool, fade: f32) {
        if let Some(music) = &mut self.music {
            music.paused = paused;
            music.pause_fade = fade.max(SMOOTH);
        }
    }

    fn open_device(&mut self, settings: &AudioSettings) {
        if !matches!(self.output, Output::Closed) || !device_allowed() {
            return;
        }
        self.output = match Device::open::<DefaultBackend>(Default::default(), settings) {
            Ok(device) => Output::Open(Box::new(device)),
            Err(error) => {
                log::warn!("no audio device, continuing without sound: {error}");
                Output::Silent
            }
        };
    }
}

/// Browsers block audio until the player clicks or presses a key. An audio
/// device opened before that would stay silent for good.
#[cfg(target_arch = "wasm32")]
fn device_allowed() -> bool {
    use js_sys::Reflect;
    let get = |object: &_, key: &str| Reflect::get(object, &key.into()).ok();
    get(&js_sys::global(), "navigator")
        .and_then(|navigator| get(&navigator, "userActivation"))
        .and_then(|activation| get(&activation, "hasBeenActive"))
        .and_then(|active| active.as_bool())
        // Old browsers cannot tell, so just try.
        .unwrap_or(true)
}

#[cfg(not(target_arch = "wasm32"))]
fn device_allowed() -> bool {
    true
}

/// A page around the game can have volumes of its own, on top of the game's:
/// `data-music` and `data-sounds` of the page, from 0 to 1.
#[cfg(target_arch = "wasm32")]
fn page_volumes(settings: &AudioSettings) -> AudioSettings {
    use js_sys::Reflect;
    let get = |object: &_, key: &str| Reflect::get(object, &key.into()).ok();
    let page = get(&js_sys::global(), "document")
        .and_then(|document| get(&document, "documentElement"))
        .and_then(|page| get(&page, "dataset"));
    let share = |name| {
        let value = page.as_ref().and_then(|page| get(page, name));
        let value = value.and_then(|value| value.as_string()?.parse::<f32>().ok());
        value.map_or(1.0, |value| value.clamp(0.0, 1.0))
    };
    let sounds = share("sounds");
    AudioSettings {
        music: settings.music * share("music"),
        effects: settings.effects * sounds,
        voice: settings.voice * sounds,
        interface: settings.interface * sounds,
        ..settings.clone()
    }
}

/// One sound the game wants to hear, whether or not a device plays it.
struct Voice {
    id: SoundId,
    sound: Handle<Sound>,
    group: Group,
    volume: f32,
    pitch: f32,
    pan: f32,
    looping: bool,
    paused: bool,
    place: Option<(Vec3, Falloff)>,
    fade_in: f32,
    mix_fade: f32,
    pause_fade: f32,
    /// `None` until the end of the frame it was requested in.
    playing: Option<Playing>,
    /// What `playing` was last told.
    sent: Sent,
    retry_in: f32,
    /// Its entity still had an audio source this frame.
    seen: bool,
}

#[derive(Clone, Copy, PartialEq)]
struct Sent {
    mix: Mix,
    looping: bool,
    paused: bool,
}

struct Context<'a> {
    device: Option<&'a mut Device>,
    sounds: &'a Sounds,
    ears: &'a [Ear],
    paused: [bool; Group::ALL.len()],
    delta: f32,
}

impl Voice {
    fn new(sound: Handle<Sound>) -> Self {
        Self {
            id: SoundId(0),
            sound,
            group: Group::default(),
            volume: 1.0,
            pitch: 1.0,
            pan: 0.0,
            looping: false,
            paused: false,
            place: None,
            fade_in: 0.0,
            mix_fade: SMOOTH,
            pause_fade: SMOOTH,
            playing: None,
            sent: Sent {
                mix: Mix::new(1.0, 1.0, 0.0),
                looping: false,
                paused: false,
            },
            retry_in: 0.0,
            seen: true,
        }
    }

    fn stop(self, fade: f32) {
        if let Some(playing) = self.playing {
            playing.stop(fade);
        }
    }

    fn mix(&self, ears: &[Ear]) -> Mix {
        let (gain, pan) = match &self.place {
            Some((position, falloff)) => hear(ears, *position, falloff),
            None => (1.0, 0.0),
        };
        Mix::new(self.volume * gain, self.pitch, self.pan + pan)
    }

    /// Starts or updates the sound. Returns false once it has ended.
    fn update(&mut self, context: &mut Context) -> bool {
        let wanted = Sent {
            mix: self.mix(context.ears),
            looping: self.looping,
            paused: self.paused,
        };
        self.retry_in -= context.delta;
        // Loops that began without a device join in once there is one.
        let start = match &self.playing {
            None => true,
            Some(playing) => {
                playing.is_silent()
                    && self.looping
                    && self.retry_in <= 0.0
                    && context.device.is_some()
            }
        };
        if start {
            self.start(wanted, context);
        }
        let Some(playing) = &mut self.playing else {
            return false;
        };

        if self.sent.mix != wanted.mix {
            playing.set_mix(wanted.mix, self.mix_fade);
        }
        if self.sent.looping != wanted.looping {
            playing.set_looping(wanted.looping);
        }
        if self.sent.paused != wanted.paused {
            playing.set_paused(wanted.paused, self.pause_fade);
        }
        self.sent = wanted;
        self.mix_fade = SMOOTH;
        self.pause_fade = SMOOTH;

        let frozen = self.paused || context.paused[self.group as usize];
        let elapsed = if frozen || self.looping {
            0.0
        } else {
            context.delta * wanted.mix.pitch
        };
        !playing.finished(elapsed)
    }

    fn start(&mut self, wanted: Sent, context: &mut Context) {
        self.sent = Sent {
            paused: false,
            ..wanted
        };
        let Some(sound) = context.sounds.get(self.sound) else {
            if self.playing.is_none() {
                log::warn!("tried to play a sound that is not in Assets<Sound>");
            }
            self.retry_in = RETRY;
            self.playing = Some(Playing::Silent { seconds_left: 0.0 });
            return;
        };
        let silent = Playing::Silent {
            seconds_left: sound.seconds(),
        };
        // Loops out of earshot wait, so a large level can have many of them.
        let audible = wanted.mix.volume > 0.0 || !self.looping || self.place.is_none();
        self.playing = Some(match &mut context.device {
            Some(device) if audible => device
                .play(sound, self.group, wanted.mix, self.looping, self.fade_in)
                .unwrap_or_else(|error| {
                    log::debug!("could not start a sound: {error}");
                    self.retry_in = RETRY;
                    silent
                }),
            _ => silent,
        });
        if wanted.paused {
            // Never let the first moments of a paused sound through.
            self.pause_fade = 0.0;
        }
    }
}

/// Stops the oldest copies of sounds that play too often.
fn limit_copies(voices: &mut Vec<Voice>, sounds: &Sounds) {
    if voices.iter().all(|voice| voice.playing.is_some()) {
        return;
    }
    let mut counts: Vec<(Handle<Sound>, usize)> = Vec::new();
    // Highest id first: the newest copies stay.
    voices.sort_unstable_by_key(|voice| std::cmp::Reverse(voice.id.0));
    let stopped = voices.extract_if(.., |voice| {
        let index = counts
            .iter()
            .position(|(sound, _)| *sound == voice.sound)
            .unwrap_or_else(|| {
                counts.push((voice.sound, 0));
                counts.len() - 1
            });
        counts[index].1 += 1;
        let max = sounds.get(voice.sound).map_or(1, |sound| sound.max_copies);
        counts[index].1 > max
    });
    for voice in stopped {
        voice.stop(SMOOTH);
    }
}

/// Makes the device match what the game asked for.
#[allow(clippy::too_many_arguments)]
pub(crate) fn sync_audio(
    mut audio: ResMut<Audio>,
    settings: Res<AudioSettings>,
    sounds: Res<Sounds>,
    time: Res<Time>,
    listeners: Query<(Entity, &AudioListener)>,
    mut sources: Query<(Entity, &mut AudioSource)>,
    nodes: Nodes,
    mut commands: Commands,
) {
    let audio = &mut *audio;
    #[cfg(target_arch = "wasm32")]
    let settings = page_volumes(&settings);
    audio.open_device(&settings);
    if let Output::Open(device) = &mut audio.output {
        device.update(&settings, audio.paused, audio.all_paused);
    }

    let ears: Vec<Ear> = listeners
        .iter()
        .map(|(entity, listener)| Ear::new(*listener, world_matrix(entity, &nodes)))
        .collect();
    let mut context = Context {
        device: match &mut audio.output {
            Output::Open(device) => Some(device),
            _ => None,
        },
        sounds: &sounds,
        ears: &ears,
        paused: audio.paused.map(|paused| paused || audio.all_paused),
        delta: time.real_delta,
    };

    if let Some(music) = &mut audio.music {
        if !music.update(&mut context) {
            audio.music = None;
        }
    }

    limit_copies(&mut audio.voices, &sounds);
    let mut any_placed = audio.voices.iter().any(|voice| voice.place.is_some());
    audio.voices.retain_mut(|voice| voice.update(&mut context));

    for (entity, mut source) in &mut sources {
        if source.state == SourceState::Finished {
            continue;
        }
        // A voice cannot switch to another sound or mixer track.
        let outdated = audio.sources.get(&entity).is_some_and(|voice| {
            source.state == SourceState::Start
                || voice.sound != source.sound
                || voice.group != source.group
        });
        if outdated {
            if let Some(voice) = audio.sources.remove(&entity) {
                voice.stop(SMOOTH);
            }
        }
        if source.state == SourceState::Start {
            source.state = SourceState::Playing;
        }
        let voice = audio
            .sources
            .entry(entity)
            .or_insert_with(|| Voice::new(source.sound));
        any_placed |= source.falloff.is_some();
        voice.volume = source.volume;
        voice.pitch = source.pitch;
        voice.pan = source.pan;
        voice.looping = source.looping;
        voice.paused = source.paused;
        voice.group = source.group;
        voice.place = source.falloff.map(|falloff| {
            let position = world_matrix(entity, &nodes).w_axis.truncate();
            (position, falloff)
        });
        voice.seen = voice.update(&mut context);
        if !voice.seen {
            source.state = SourceState::Finished;
            if source.despawn_when_finished {
                commands.entity(entity).try_despawn();
            }
        }
    }
    // Entities that were despawned or lost their source.
    for (_, voice) in audio
        .sources
        .extract_if(|_, voice| !std::mem::take(&mut voice.seen))
    {
        voice.stop(SMOOTH);
    }

    if any_placed && ears.is_empty() && !audio.warned_no_listener {
        audio.warned_no_listener = true;
        log::warn!("positional sounds need an entity with an AudioListener");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Sound, Synth};
    use kira::backend::mock::{MockBackend, MockBackendSettings};
    use kira::AudioManager;
    use real_engine::prelude::*;

    /// An app with kira's test backend: real mixing, nothing audible.
    fn mock_app() -> App {
        let mut app = App::new();
        let settings = MockBackendSettings { sample_rate: 8000 };
        let device = Device::open::<MockBackend>(settings, &AudioSettings::default()).unwrap();
        app.insert_resource(Audio::new(Output::Open(Box::new(device))));
        app.add_plugin(crate::plugin);
        app
    }

    /// Runs a frame, then mixes `seconds` of audio.
    fn advance(app: &mut App, seconds: f32) {
        app.tick(seconds);
        let mut audio = app.world.resource_mut::<Audio>();
        let Output::Open(device) = &mut audio.output else {
            panic!("no device");
        };
        let manager = device.manager.downcast_mut::<AudioManager<MockBackend>>();
        let backend = manager.unwrap().backend_mut();
        for _ in 0..(seconds * 8000.0 / 128.0).ceil() as u32 {
            backend.on_start_processing();
            backend.process();
        }
    }

    fn tone(app: &mut App, seconds: f32) -> Handle<Sound> {
        let samples = vec![0.1; (seconds * 8000.0) as usize];
        let sound = Sound::from_samples(8000, &samples).with_max_copies(3);
        app.world.resource_mut::<Assets<Sound>>().add(sound)
    }

    fn wav(samples: u32) -> Vec<u8> {
        let mut file = Vec::new();
        file.extend(b"RIFF");
        file.extend((36 + samples * 2).to_le_bytes());
        file.extend(b"WAVEfmt ");
        file.extend(16u32.to_le_bytes());
        file.extend([1, 0, 1, 0]); // PCM, mono
        file.extend(8000u32.to_le_bytes());
        file.extend(16000u32.to_le_bytes());
        file.extend([2, 0, 16, 0]);
        file.extend(b"data");
        file.extend((samples * 2).to_le_bytes());
        file.extend((0..samples).flat_map(|_| 1000i16.to_le_bytes()));
        file
    }

    #[test]
    fn one_shots_are_limited_and_end() {
        let mut app = mock_app();
        let sound = tone(&mut app, 0.2);
        let mut audio = app.world.resource_mut::<Audio>();
        let ids: Vec<_> = (0..5).map(|_| audio.play(sound)).collect();
        advance(&mut app, 0.05);
        let audio = app.world.resource::<Audio>();
        let playing: Vec<_> = ids.iter().map(|id| audio.is_playing(*id)).collect();
        assert_eq!(playing, [false, false, true, true, true]);
        advance(&mut app, 0.25);
        app.tick(0.0);
        assert!(app.world.resource::<Audio>().voices.is_empty());
    }

    #[test]
    fn sources_stop_with_their_entity() {
        let mut app = mock_app();
        let sound = tone(&mut app, 0.1);
        let entity = app
            .world
            .spawn(AudioSource::looping(sound).with_falloff(None))
            .id();
        advance(&mut app, 0.25);
        advance(&mut app, 0.25);
        assert_eq!(app.world.resource::<Audio>().sources.len(), 1);
        app.world.despawn(entity);
        advance(&mut app, 0.1);
        advance(&mut app, 0.1);
        let mut audio = app.world.resource_mut::<Audio>();
        assert!(audio.sources.is_empty());
        let Output::Open(device) = &mut audio.output else {
            panic!("no device");
        };
        assert_eq!(device.sounds_playing(), 0);
    }

    #[test]
    fn position_sets_volume_and_pan() {
        let mut app = mock_app();
        let sound = tone(&mut app, 1.0);
        app.world
            .spawn((Transform::from_xyz(0.0, 0.0, 500.0), AudioListener::two_d()));
        let parent = app.world.spawn(Transform::from_xyz(4.0, 0.0, 0.0)).id();
        let source = AudioSource::looping(sound).with_falloff(Falloff::new(1.0, 11.0));
        let entity = app
            .world
            .spawn((source, Transform::from_xyz(2.0, 0.0, -3.0), ChildOf(parent)))
            .id();
        app.tick(0.01);
        // Distance 6 is halfway, and the curve is quadratic.
        let mix = app.world.resource::<Audio>().sources[&entity].sent.mix;
        assert!((mix.volume - 0.25).abs() < 1e-4, "{mix:?}");
        assert!(mix.pan > 0.5, "{mix:?}");
    }

    #[test]
    fn music_crossfades_and_survives_without_a_device() {
        for mut app in [mock_app(), {
            let mut app = App::new();
            app.insert_resource(Audio::silent());
            app.add_plugin(crate::plugin);
            app
        }] {
            let stream = Sound::streamed(wav(8000)).unwrap();
            let first = app.world.resource_mut::<Assets<Sound>>().add(stream);
            let second = tone(&mut app, 0.2);
            app.world.resource_mut::<Audio>().play_music(first, 0.0);
            app.tick(0.1);
            app.world.resource_mut::<Audio>().play_music_with(
                second,
                Music {
                    looping: false,
                    fade: 0.1,
                    ..Music::default()
                },
            );
            for _ in 0..4 {
                assert_eq!(app.world.resource::<Audio>().music(), Some(second));
                if app.world.resource::<Audio>().has_device() {
                    advance(&mut app, 0.06);
                } else {
                    app.tick(0.06);
                }
            }
            app.tick(0.0);
            assert_eq!(app.world.resource::<Audio>().music(), None);
        }
    }

    /// Run with `--ignored`. Needs an audio device; plays at zero volume.
    #[test]
    #[ignore]
    fn real_device_plays_to_the_end() {
        let mut app = App::new();
        app.add_plugin(crate::plugin);
        app.world.resource_mut::<AudioSettings>().muted = true;
        let effect = tone(&mut app, 0.2);
        let stream = Sound::streamed(wav(1600)).unwrap();
        let music = app.world.resource_mut::<Assets<Sound>>().add(stream);
        let mut audio = app.world.resource_mut::<Audio>();
        let effect = audio.play(effect);
        let once = Music {
            looping: false,
            ..Music::default()
        };
        audio.play_music_with(music, once);
        app.tick(0.0);
        let audio = app.world.resource::<Audio>();
        assert!(audio.has_device() && audio.is_playing(effect));
        std::thread::sleep(std::time::Duration::from_secs(1));
        app.tick(0.0);
        let audio = app.world.resource::<Audio>();
        assert!(!audio.is_playing(effect) && audio.music().is_none());
    }

    /// How browsers play music.
    #[test]
    fn streams_without_a_thread() {
        use kira::info::MockInfoBuilder;
        use kira::sound::{PlaybackState, SoundData};
        use kira::{Decibels, Frame, Panning, PlaybackRate, Tween};
        let stream = |looping| crate::stream::Stream {
            bytes: wav(800).into(),
            volume: Decibels::IDENTITY,
            rate: PlaybackRate(1.0),
            pan: Panning::CENTER,
            looping,
            fade_in: None,
        };
        assert_eq!(crate::stream::seconds(&wav(800).into()), Ok(0.1));
        let info = MockInfoBuilder::new().build();
        let mut out = vec![Frame::ZERO; 2000];

        let (mut once, handle) = stream(false).into_sound().unwrap();
        once.process(&mut out, 1.0 / 8000.0, &info);
        let heard = out.iter().filter(|frame| frame.left > 0.02).count();
        assert!((795..=805).contains(&heard), "{heard}");
        assert_eq!(handle.state(), PlaybackState::Stopped);

        // No gap where it starts again, and twice as many frames at half the rate.
        let (mut round, mut handle) = stream(true).into_sound().unwrap();
        round.process(&mut out, 1.0 / 16000.0, &info);
        let quiet = out[10..].iter().filter(|frame| frame.left < 0.02).count();
        assert_eq!(quiet, 0);
        handle.pause(Tween::default());
        round.process(&mut out, 1.0 / 8000.0, &info);
        assert!(out[1999] == Frame::ZERO && !round.finished());
        handle.resume(Tween::default());
        round.process(&mut out, 1.0 / 8000.0, &info);
        assert!(out[1999].right > 0.02);
        handle.stop(Tween::default());
        round.process(&mut out, 1.0 / 8000.0, &info);
        assert!(round.finished());
    }

    #[test]
    fn loads_files_and_reports_bad_ones() {
        assert_eq!(Sound::from_bytes(&wav(4000)).unwrap().seconds(), 0.5);
        assert!(Sound::from_bytes(b"not a sound").is_err());
        assert!(Sound::streamed(&b"not a sound"[..]).is_err());
        for synth in [
            Synth::jump(),
            Synth::coin(),
            Synth::hit(),
            Synth::explosion(),
            Synth::click(),
        ] {
            let samples = synth.samples();
            let peak = samples.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
            assert!(peak > 0.05 && peak <= 0.5, "{synth:?}: {peak}");
        }
    }
}
