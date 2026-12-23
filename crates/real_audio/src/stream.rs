//! Long sounds that are decoded a little at a time while they play, without a
//! thread. Browsers have none for this, and a whole song in memory would be
//! large and stop the game while it is unpacked.

use std::collections::VecDeque;
use std::io::Cursor;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex, MutexGuard,
};

use kira::info::Info;
use kira::sound::{PlaybackState, Region, Sound, SoundData};
use kira::{interpolate_frame, Decibels, Frame, Panning, PlaybackRate, Tween};
use symphonia::core::codecs::{audio::AudioDecoder, CodecParameters};
use symphonia::core::formats::{FormatReader, TrackType};
use symphonia::core::io::MediaSourceStream;

/// Reads a file from the start to the end.
struct Reader {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    rate: u32,
    /// Frames that are still to come.
    left: u64,
    ready: VecDeque<Frame>,
    samples: Vec<f32>,
}

impl Reader {
    fn new(bytes: Arc<[u8]>) -> Result<Self, String> {
        let source = MediaSourceStream::new(Box::new(Cursor::new(bytes)), Default::default());
        let format = symphonia::default::get_probe()
            .probe(
                &Default::default(),
                source,
                Default::default(),
                Default::default(),
            )
            .map_err(|error| error.to_string())?;
        let track = format.default_track(TrackType::Audio);
        let track = track.ok_or("the file contains no audio")?;
        let Some(CodecParameters::Audio(audio)) = &track.codec_params else {
            return Err("the file contains no audio".into());
        };
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(audio, &Default::default())
            .map_err(|error| error.to_string())?;
        Ok(Self {
            track: track.id,
            rate: audio.sample_rate.ok_or("the file has no sample rate")?,
            left: track.num_frames.ok_or("the file has no length")?,
            ready: VecDeque::new(),
            samples: Vec::new(),
            decoder,
            format,
        })
    }

    /// The next frame, or `None` at the end.
    fn next(&mut self) -> Result<Option<Frame>, String> {
        while self.ready.is_empty() && self.left > 0 {
            let packet = self.format.next_packet();
            let Some(packet) = packet.map_err(|error| error.to_string())? else {
                break;
            };
            if packet.track_id != self.track {
                continue;
            }
            let decoded = self.decoder.decode(&packet);
            let decoded = decoded.map_err(|error| error.to_string())?;
            let channels = decoded.spec().channels().count().max(1);
            decoded.copy_to_vec_interleaved(&mut self.samples);
            let frames = self.samples.chunks_exact(channels);
            self.ready.extend(frames.map(|frame| Frame {
                left: frame[0],
                right: frame[usize::from(channels > 1)],
            }));
        }
        let frame = self.ready.pop_front().filter(|_| self.left > 0);
        self.left = self.left.saturating_sub(1);
        Ok(frame)
    }
}

/// How long a file is, in seconds.
pub(crate) fn seconds(bytes: &Arc<[u8]>) -> Result<f32, String> {
    let reader = Reader::new(bytes.clone())?;
    match reader.left {
        0 => Err("the file contains no audio".into()),
        frames => Ok(frames as f32 / reader.rate.max(1) as f32),
    }
}

/// A value that moves to where it should be in a given time.
#[derive(Clone, Copy)]
struct Ramp {
    now: f32,
    goal: f32,
    /// Change per second.
    speed: f32,
}

impl Ramp {
    fn at(now: f32) -> Self {
        Self {
            now,
            goal: now,
            speed: 0.0,
        }
    }

    fn go(&mut self, goal: f32, tween: Tween) {
        self.goal = goal;
        self.speed = (goal - self.now).abs() / tween.duration.as_secs_f32().max(0.001);
    }

    fn step(&mut self, seconds: f32) -> f32 {
        let most = self.speed * seconds;
        self.now += (self.goal - self.now).clamp(-most, most);
        self.now
    }
}

struct Control {
    volume: Ramp,
    rate: Ramp,
    pan: Ramp,
    /// Goes to 0 before it pauses or stops, and up from 0 after that.
    fade: Ramp,
    looping: bool,
    stopping: bool,
    error: Option<String>,
}

struct Shared {
    control: Mutex<Control>,
    done: AtomicBool,
}

impl Shared {
    fn control(&self) -> MutexGuard<'_, Control> {
        self.control
            .lock()
            .unwrap_or_else(|broken| broken.into_inner())
    }
}

/// A file and how it starts.
pub(crate) struct Stream {
    pub bytes: Arc<[u8]>,
    pub volume: Decibels,
    pub rate: PlaybackRate,
    pub pan: Panning,
    pub looping: bool,
    pub fade_in: Option<Tween>,
}

impl SoundData for Stream {
    type Error = String;
    type Handle = StreamHandle;

    fn into_sound(self) -> Result<(Box<dyn Sound>, StreamHandle), String> {
        let mut fade = Ramp::at(1.0);
        if let Some(tween) = self.fade_in {
            fade = Ramp::at(0.0);
            fade.go(1.0, tween);
        }
        let shared = Arc::new(Shared {
            control: Mutex::new(Control {
                volume: Ramp::at(self.volume.as_amplitude()),
                rate: Ramp::at(self.rate.0 as f32),
                pan: Ramp::at(self.pan.0),
                fade,
                looping: self.looping,
                stopping: false,
                error: None,
            }),
            done: AtomicBool::new(false),
        });
        let sound = Streaming {
            reader: Reader::new(self.bytes.clone())?,
            bytes: self.bytes,
            shared: shared.clone(),
            near: [Frame::ZERO; 4],
            between: 0.0,
            tail: 0,
        };
        Ok((Box::new(sound), StreamHandle(shared)))
    }
}

/// Has the functions of kira's own handles that the device uses.
pub(crate) struct StreamHandle(Arc<Shared>);

impl StreamHandle {
    pub fn set_volume(&mut self, volume: Decibels, tween: Tween) {
        self.0.control().volume.go(volume.as_amplitude(), tween);
    }

    pub fn set_playback_rate(&mut self, rate: PlaybackRate, tween: Tween) {
        self.0.control().rate.go(rate.0 as f32, tween);
    }

    pub fn set_panning(&mut self, pan: Panning, tween: Tween) {
        self.0.control().pan.go(pan.0, tween);
    }

    pub fn set_loop_region(&mut self, region: Option<Region>) {
        self.0.control().looping = region.is_some();
    }

    pub fn pause(&mut self, tween: Tween) {
        self.0.control().fade.go(0.0, tween);
    }

    pub fn resume(&mut self, tween: Tween) {
        let mut control = self.0.control();
        if !control.stopping {
            control.fade.go(1.0, tween);
        }
    }

    pub fn stop(&mut self, tween: Tween) {
        let mut control = self.0.control();
        control.stopping = true;
        control.fade.go(0.0, tween);
    }

    pub fn state(&self) -> PlaybackState {
        match self.0.done.load(Ordering::Relaxed) {
            true => PlaybackState::Stopped,
            false => PlaybackState::Playing,
        }
    }

    pub fn pop_error(&mut self) -> Option<String> {
        self.0.control().error.take()
    }
}

struct Streaming {
    bytes: Arc<[u8]>,
    reader: Reader,
    shared: Arc<Shared>,
    /// The frames around the place that is heard, which is after the second.
    near: [Frame; 4],
    between: f64,
    /// Silent frames after the end.
    tail: usize,
}

impl Streaming {
    fn advance(&mut self, control: &mut Control) {
        let mut next = self.reader.next();
        if matches!(next, Ok(None)) && control.looping {
            next = Reader::new(self.bytes.clone()).and_then(|reader| {
                self.reader = reader;
                self.reader.next()
            });
        }
        let next = next.unwrap_or_else(|error| {
            control.error = Some(error);
            None
        });
        self.near.rotate_left(1);
        self.near[3] = next.unwrap_or(Frame::ZERO);
        self.tail = if next.is_some() { 0 } else { self.tail + 1 };
    }
}

impl Sound for Streaming {
    fn process(&mut self, out: &mut [Frame], dt: f64, _: &Info) {
        out.fill(Frame::ZERO);
        if self.finished() || page_is_hidden() {
            return;
        }
        let shared = self.shared.clone();
        let mut control = shared.control();
        for frame in out {
            let fade = control.fade.step(dt as f32);
            if fade <= 0.0 && control.fade.goal <= 0.0 {
                if control.stopping {
                    shared.done.store(true, Ordering::Relaxed);
                }
                return;
            }
            let volume = control.volume.step(dt as f32);
            let pan = Panning(control.pan.step(dt as f32));
            self.between += control.rate.step(dt as f32) as f64 * self.reader.rate as f64 * dt;
            while self.between >= 1.0 {
                self.between -= 1.0;
                self.advance(&mut control);
            }
            if self.tail >= self.near.len() {
                shared.done.store(true, Ordering::Relaxed);
                return;
            }
            let [a, b, c, d] = self.near;
            // Two songs that fade into each other stay about as loud.
            let loud = volume * (fade * std::f32::consts::FRAC_PI_2).sin();
            *frame = interpolate_frame(a, b, c, d, self.between as f32).panned(pan) * loud;
        }
    }

    fn finished(&self) -> bool {
        self.shared.done.load(Ordering::Relaxed)
    }
}

/// Nobody wants music from a page behind others.
#[cfg(target_arch = "wasm32")]
fn page_is_hidden() -> bool {
    use js_sys::Reflect;
    Reflect::get(&js_sys::global(), &"document".into())
        .and_then(|document| Reflect::get(&document, &"hidden".into()))
        .is_ok_and(|hidden| hidden.is_truthy())
}

#[cfg(not(target_arch = "wasm32"))]
fn page_is_hidden() -> bool {
    false
}
