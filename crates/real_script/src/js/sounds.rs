//! The sound that pages calculate themselves. The names of browsers for it are
//! in `three/sounds.js`, and `real_audio::graph` does the work.
//!
//! In browsers, pages use what the browser has, and nothing here is asked.

#[cfg(target_arch = "wasm32")]
pub(super) use missing::*;
#[cfg(not(target_arch = "wasm32"))]
pub(super) use present::*;

/// The numbers for samples and for commands, see `three/sounds.js`.
pub(super) const FIRST_OP: i32 = 17;
#[cfg(not(target_arch = "wasm32"))]
pub(super) const ROWS: i32 = 18;

#[cfg(not(target_arch = "wasm32"))]
mod present {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::rc::Rc;
    use std::sync::mpsc::{channel, Receiver, Sender};

    use real_audio::graph::{Context, Samples};
    use real_audio::Audio;
    use real_engine::prelude::World;

    use super::super::three::Numbers;
    use super::ROWS;
    use crate::data::{map, Data};

    /// More at once are a mistake of the page.
    const MOST: usize = 1000;

    type Done = (u32, Result<Samples, String>);

    pub(in super::super) struct Sounds {
        last: u32,
        all: BTreeMap<u32, Context>,
        /// Those that should be heard and are not yet.
        fresh: Vec<Context>,
        /// Bytes for the next command.
        parcel: Vec<u8>,
        tell: Sender<Done>,
        hear: Receiver<Done>,
        done: BTreeMap<u32, Samples>,
    }

    impl Default for Sounds {
        fn default() -> Self {
            let (tell, hear) = channel();
            Self {
                last: 0,
                all: BTreeMap::new(),
                fresh: Vec::new(),
                parcel: Vec::new(),
                tell,
                hear,
                done: BTreeMap::new(),
            }
        }
    }

    impl Drop for Sounds {
        fn drop(&mut self) {
            self.all.values().for_each(Context::close);
        }
    }

    /// Those of one world. All end when the scripts do.
    #[derive(Default)]
    pub(in super::super) struct Own(Rc<RefCell<Sounds>>);

    impl Drop for Own {
        fn drop(&mut self) {
            self.0.take();
        }
    }

    impl Own {
        /// Lets the device play what is new.
        pub fn play(&self, world: &mut World) {
            let fresh = std::mem::take(&mut self.0.borrow_mut().fresh);
            if fresh.is_empty() {
                return;
            }
            if let Some(mut audio) = world.get_resource_mut::<Audio>() {
                fresh
                    .into_iter()
                    .for_each(|context| audio.play_graph(context));
            }
        }
    }

    thread_local! {
        /// The ones of the scripts that ran last.
        static SOUNDS: RefCell<Rc<RefCell<Sounds>>> = RefCell::default();
    }

    pub(in super::super) fn enter(own: &Own) {
        SOUNDS.with_borrow_mut(|current| {
            if !Rc::ptr_eq(current, &own.0) {
                *current = own.0.clone();
            }
        });
    }

    fn with<T>(run: impl FnOnce(&mut Sounds) -> T) -> T {
        let sounds = SOUNDS.with_borrow(Rc::clone);
        let mut sounds = sounds.borrow_mut();
        run(&mut sounds)
    }

    const CLOSED: &str = "this AudioContext was closed";

    pub(in super::super) fn pour(op: i32, lists: &[Numbers]) -> Result<Data, String> {
        with(|sounds| {
            match lists {
                [Numbers::Whole(id), Numbers::Bytes(bytes)] if op == ROWS => {
                    let rows = bytes.as_chunks::<8>().0.iter();
                    let rows = rows.map(|bytes| f64::from_le_bytes(*bytes));
                    if let Some(context) = id.first().and_then(|id| sounds.all.get(id)) {
                        context.run(&rows.collect::<Vec<_>>());
                    }
                }
                [Numbers::Floats(rate), Numbers::Whole(ids), channels @ ..] => {
                    let &[context, id] = &ids[..] else {
                        return Err("numbers for samples are missing".into());
                    };
                    let channels = channels.iter().filter_map(|channel| match channel {
                        Numbers::Floats(channel) => Some(channel.clone()),
                        _ => None,
                    });
                    let rate = rate.first().copied().unwrap_or(1.0);
                    let samples = Samples::new(rate.into(), channels.collect());
                    let samples = samples.ok_or("this sound is empty")?;
                    if let Some(context) = sounds.all.get(&context) {
                        context.keep(id, Some(samples));
                    }
                }
                [Numbers::Bytes(bytes)] => sounds.parcel.clone_from(bytes),
                _ => return Err("this is not sound".into()),
            }
            Ok(Data::Nil)
        })
    }

    pub(in super::super) fn pull(name: &str, part: usize) -> Result<Numbers, String> {
        let mut words = name.split(' ');
        let first = words.next().unwrap_or_default();
        let mut number = || words.next().and_then(|word| word.parse::<u32>().ok());
        with(|sounds| {
            if first == "job" {
                let id = number().unwrap_or_default();
                let samples = sounds.done.get_mut(&id).ok_or("this sound is gone")?;
                let channel = samples.channels.get_mut(part).map(std::mem::take);
                let channel = channel.ok_or("there is no such channel")?;
                if part + 1 == samples.channels.len() {
                    sounds.done.remove(&id);
                }
                return Ok(Numbers::Floats(channel));
            }
            let context = first.parse().ok().and_then(|id| sounds.all.get(&id));
            let context = context.ok_or(CLOSED)?;
            let node = number().unwrap_or_default();
            Ok(Numbers::Floats(match name.ends_with("tones") {
                true => context.tones(node, part),
                false => context.heard(node, part),
            }))
        })
    }

    pub(in super::super) fn command(data: &[Data]) -> Result<Data, String> {
        let number = |index: usize| match data.get(index) {
            Some(Data::Number(value)) => *value,
            Some(Data::Bool(value)) => (*value).into(),
            _ => 0.0,
        };
        let Some(Data::Text(name)) = data.first() else {
            return Ok(Data::Nil);
        };
        with(|sounds| {
            if name == "open" {
                if sounds.all.len() >= MOST {
                    return Err(
                        "there are too many AudioContexts. Close those that are done".into(),
                    );
                }
                sounds.last += 1;
                sounds.all.insert(sounds.last, Context::new(number(1)));
                return Ok(Data::Number(sounds.last.into()));
            }
            if name == "done" {
                let mut news = Vec::new();
                while let Ok((id, result)) = sounds.hear.try_recv() {
                    let id_of = ("id", Data::Number(id.into()));
                    news.push(match result {
                        Ok(samples) => {
                            let channels = Data::Number(samples.channels.len() as f64);
                            let rate = Data::Number(samples.rate);
                            sounds.done.insert(id, samples);
                            map([id_of, ("rate", rate), ("channels", channels)])
                        }
                        Err(why) => map([id_of, ("why", why.into())]),
                    });
                }
                return Ok(Data::List(news));
            }
            let id = number(1) as u32;
            let Some(context) = sounds.all.get(&id).cloned() else {
                return Err(CLOSED.into());
            };
            Ok(match name.as_str() {
                "rate" => Data::Number(context.rate()),
                "time" => Data::Number(context.time()),
                "play" => {
                    sounds.fresh.push(context);
                    Data::Nil
                }
                "pause" => {
                    context.set_paused(number(2) != 0.0);
                    Data::Nil
                }
                "close" => {
                    context.close();
                    sounds.all.remove(&id);
                    Data::Nil
                }
                "forget" => {
                    context.keep(number(2) as u32, None);
                    Data::Nil
                }
                "reduction" => Data::Number(context.reduction(number(2) as u32).into()),
                "ended" => {
                    let ended = context.take_ended().into_iter();
                    Data::List(ended.map(|id| Data::Number(id.into())).collect())
                }
                "decode" => {
                    let bytes = std::mem::take(&mut sounds.parcel);
                    sounds.beside(move || {
                        Samples::from_bytes(bytes)
                            .map_err(|why| format!("this sound cannot be read: {why}"))
                    })
                }
                "render" => {
                    let (channels, frames) = (number(2) as usize, number(3) as usize);
                    sounds.beside(move || {
                        let rate = context.rate();
                        let sound = context.render(channels, frames);
                        Samples::new(rate, sound).ok_or("nothing was asked for".into())
                    })
                }
                name => return Err(format!("there is no command `{name}`")),
            })
        })
    }

    impl Sounds {
        /// Does what takes longer on a thread of its own. The answer comes with
        /// `done`.
        fn beside(
            &mut self,
            run: impl FnOnce() -> Result<Samples, String> + Send + 'static,
        ) -> Data {
            self.last += 1;
            let (id, tell) = (self.last, self.tell.clone());
            std::thread::spawn(move || {
                // Nobody hears it if the game ended meanwhile.
                tell.send((id, run())).ok();
            });
            Data::Number(id.into())
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod missing {
    use super::super::three::Numbers;
    use crate::data::Data;
    use real_engine::prelude::World;

    const THEIRS: &str = "browsers have their own AudioContext";

    #[derive(Default)]
    pub(in super::super) struct Own;

    impl Own {
        pub fn play(&self, _: &mut World) {}
    }

    pub(in super::super) fn enter(_: &Own) {}

    pub(in super::super) fn pour(_: i32, _: &[Numbers]) -> Result<Data, String> {
        Err(THEIRS.into())
    }

    pub(in super::super) fn pull(_: &str, _: usize) -> Result<Numbers, String> {
        Err(THEIRS.into())
    }

    pub(in super::super) fn command(_: &[Data]) -> Result<Data, String> {
        Err(THEIRS.into())
    }
}
