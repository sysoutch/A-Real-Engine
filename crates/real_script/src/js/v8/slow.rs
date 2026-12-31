//! Catches calls that take far too long, with the feature `profile`:
//! `REAL_PROFILE_SLOW=<milliseconds>` says what a script does while it goes
//! on, and afterwards for how much of it the thread worked. The rest of the
//! time it waited, or other programs had the processor.

use std::ffi::c_void;
use std::mem::transmute;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use v8::{Context, IsolateHandle, Local, StackTrace, UnsafeRawIsolatePtr};

const SETTING: &str = "REAL_PROFILE_SLOW";
/// How many functions of those that called each other are told.
const DEEP: usize = 14;

/// What counts as too long, if anybody asked.
fn limit() -> Option<Duration> {
    static LIMIT: OnceLock<Option<Duration>> = OnceLock::new();
    *LIMIT.get_or_init(|| {
        let asked = std::env::var(SETTING).ok()?;
        Some(Duration::from_millis(asked.parse().ok()?))
    })
}

/// Seen from another thread, again and again: a call has been going on for so long.
pub(super) fn look(isolate: &IsolateHandle, took: Duration) {
    if limit().is_some_and(|limit| took > limit) {
        isolate.request_interrupt(tell_place, std::ptr::null_mut());
    }
}

unsafe extern "C" {
    /// The library for Rust has it too, but only offers it inside a context.
    #[link_name = "v8__Isolate__GetCurrentContext"]
    fn current_context(isolate: UnsafeRawIsolatePtr) -> *const Context;
}

unsafe extern "C" fn tell_place(isolate: UnsafeRawIsolatePtr, _: *mut c_void) {
    // Safety: V8 calls this in the middle of a script, so there is a context until
    // this returns. A `Local` is a pointer to it that is never null.
    let context = unsafe {
        transmute::<*const Context, Option<Local<'_, Context>>>(current_context(isolate))
    };
    let Some(context) = context else { return };
    v8::callback_scope!(unsafe scope, context);
    let Some(stack) = StackTrace::current_stack_trace(scope, DEEP) else {
        return;
    };
    let frames = (0..stack.get_frame_count()).filter_map(|index| stack.get_frame(scope, index));
    let places: Vec<_> = frames
        .map(|frame| {
            let name = frame.get_function_name(scope);
            let name = name.map(|name| name.to_rust_string_lossy(scope));
            format!("{}:{}", name.unwrap_or_default(), frame.get_line_number())
        })
        .collect();
    eprintln!("slow, now in {}", places.join(" < "));
}

/// How long this thread has worked so far, as far as the system tells.
#[cfg(windows)]
fn worked() -> Option<Duration> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThread() -> *mut c_void;
        fn GetThreadTimes(
            thread: *mut c_void,
            made: *mut u64,
            ended: *mut u64,
            kernel: *mut u64,
            user: *mut u64,
        ) -> i32;
    }
    let [mut made, mut ended, mut kernel, mut user] = [0_u64; 4];
    // Safety: all four are as large as the times of Windows, two halves of 32 bits.
    let known = unsafe {
        GetThreadTimes(
            GetCurrentThread(),
            &mut made,
            &mut ended,
            &mut kernel,
            &mut user,
        )
    };
    // In steps of 100 nanoseconds.
    (known != 0).then(|| Duration::from_nanos((kernel + user) * 100))
}

#[cfg(not(windows))]
fn worked() -> Option<Duration> {
    None
}

/// One call.
pub(super) struct Call {
    begin: Instant,
    worked: Option<Duration>,
}

impl Call {
    pub fn begin() -> Self {
        let worked = limit().and_then(|_| worked());
        Self {
            begin: Instant::now(),
            worked,
        }
    }

    /// `part` is what came to its end.
    pub fn done(&self, name: &str, part: &str) {
        let took = self.begin.elapsed();
        if limit().is_none_or(|limit| took < limit) {
            return;
        }
        let worked = match (self.worked, worked()) {
            (Some(before), Some(now)) => format!("{} ms", (now - before).as_millis()),
            _ => "unknown".into(),
        };
        eprintln!(
            "slow: {name}, {part}, {} ms, of which the thread worked {worked}",
            took.as_millis()
        );
    }
}
