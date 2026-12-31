//! Finds out which functions of a script take the time, with the feature
//! `profile`. `REAL_PROFILE=<file>,<calls to skip>,<calls to watch>` writes a
//! `.cpuprofile`, which the developer tools of Chrome open. Only the scripts
//! of the game are watched, not its workers.
//!
//! `<file>.calls` next to it has a line for each call: its name, when it began and
//! how long it took, in microseconds before the end of the profile. That finds
//! the few slow ones, which an average hides.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use v8::inspector::{
    Channel, ChannelImpl, StringBuffer, StringView, V8Inspector, V8InspectorClient,
    V8InspectorClientImpl, V8InspectorClientTrustLevel, V8InspectorSession,
};
use v8::{Context, Global, Local, OwnedIsolate, UniquePtr};

const SETTING: &str = "REAL_PROFILE";
/// Flags for V8, such as `--trace-gc` for how long it cleans up its memory.
const FLAGS: &str = "REAL_V8_FLAGS";
/// Between two looks at what runs, in microseconds.
const LOOK_EVERY: u32 = 200;
const GROUP: i32 = 1;

/// Only counts before V8 begins.
pub(super) fn set_flags() {
    if let Ok(flags) = std::env::var(FLAGS) {
        v8::V8::set_flags_from_string(&flags);
    }
}

struct Quiet;
impl V8InspectorClientImpl for Quiet {}

/// Keeps the last answer.
struct Answers(Rc<RefCell<String>>);

impl ChannelImpl for Answers {
    fn send_response(&self, _: i32, message: UniquePtr<StringBuffer>) {
        if let Some(message) = message.as_ref() {
            *self.0.borrow_mut() = message.string().to_string();
        }
    }
    fn send_notification(&self, _: UniquePtr<StringBuffer>) {}
    fn flush_protocol_notifications(&self) {}
}

pub(super) struct Profile {
    file: String,
    from: u32,
    until: u32,
    calls: u32,
    took: Vec<(String, Instant, Duration)>,
    answer: Rc<RefCell<String>>,
    // The session has to go before what it belongs to.
    session: Option<V8InspectorSession>,
    inspector: Option<V8Inspector>,
}

impl Profile {
    pub fn asked() -> Option<Self> {
        // Those of the game begin before their workers.
        static TAKEN: AtomicBool = AtomicBool::new(false);
        let asked = std::env::var(SETTING).ok()?;
        if TAKEN.swap(true, Ordering::Relaxed) {
            return None;
        }
        let mut parts = asked.rsplitn(3, ',');
        let watch: u32 = parts.next()?.parse().ok()?;
        let from: u32 = parts.next()?.parse().ok()?;
        Some(Self {
            file: parts.next()?.into(),
            from,
            until: from + watch,
            calls: 0,
            took: Vec::new(),
            answer: Rc::default(),
            session: None,
            inspector: None,
        })
    }

    fn tell(&self, message: &str) {
        if let Some(session) = &self.session {
            session.dispatch_protocol_message(StringView::from(message.as_bytes()));
        }
    }

    /// Before each call from the engine.
    pub fn next(&mut self, isolate: &mut OwnedIsolate, context: &Global<Context>) {
        self.calls += 1;
        if self.calls == self.from {
            self.begin(isolate, context);
        } else if self.calls == self.until {
            v8::scope_with_context!(let _scope, &mut *isolate, context);
            let end = Instant::now();
            self.tell(r#"{"id":4,"method":"Profiler.stop"}"#);
            self.write();
            self.write_calls(end);
            self.session = None;
        }
    }

    /// After each call from the engine.
    pub fn done(&mut self, name: &str, begin: Instant) {
        if self.session.is_some() {
            self.took.push((name.into(), begin, begin.elapsed()));
        }
    }

    fn write_calls(&self, end: Instant) {
        let lines = self.took.iter().map(|(name, begin, took)| {
            let before = end.saturating_duration_since(*begin);
            format!("{name} {} {}\n", before.as_micros(), took.as_micros())
        });
        let file = format!("{}.calls", self.file);
        if let Err(problem) = std::fs::write(&file, lines.collect::<String>()) {
            log::warn!("{file}: {problem}");
        }
    }

    fn begin(&mut self, isolate: &mut OwnedIsolate, context: &Global<Context>) {
        let inspector = V8Inspector::create(isolate, V8InspectorClient::new(Box::new(Quiet)));
        v8::scope_with_context!(let scope, &mut *isolate, context);
        let context = Local::new(scope, context);
        inspector.context_created(context, GROUP, StringView::empty(), StringView::empty());
        let channel = Channel::new(Box::new(Answers(self.answer.clone())));
        let trust = V8InspectorClientTrustLevel::FullyTrusted;
        self.session = Some(inspector.connect(GROUP, channel, StringView::empty(), trust));
        self.inspector = Some(inspector);
        self.tell(r#"{"id":1,"method":"Profiler.enable"}"#);
        self.tell(&format!(
            r#"{{"id":2,"method":"Profiler.setSamplingInterval","params":{{"interval":{LOOK_EVERY}}}}}"#
        ));
        self.tell(r#"{"id":3,"method":"Profiler.start"}"#);
    }

    fn write(&self) {
        let answer = self.answer.borrow();
        // {"id":4,"result":{"profile":{...}}}
        let profile = answer
            .split_once(r#""profile":"#)
            .and_then(|(_, rest)| rest.strip_suffix("}}"));
        match profile.map(|profile| std::fs::write(&self.file, profile)) {
            Some(Ok(())) => log::info!("what the scripts did is in {}", self.file),
            Some(Err(problem)) => log::warn!("{}: {problem}", self.file),
            None => log::warn!("the profile did not come: {answer:.200}"),
        }
    }
}
