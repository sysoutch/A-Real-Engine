//! Gets programs with a window going on computers whose graphics driver fails.
//!
//! A driver that crashes takes the whole program with it, so nothing inside of
//! it can help any more. The first start therefore happens in a second process,
//! and this one watches: if it ends before it showed a picture, the next way to
//! the graphics card is tried. What worked is kept in a file, and later starts
//! go that way without a second process.
//!
//! One bad start can have other reasons, so a slower way is not kept for good:
//! after some starts the first one gets another chance, and if it fails again,
//! the wait for the next one is twice as long.

use std::fmt::Write as _;
use std::fs::{create_dir_all, read_to_string, write, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use crate::graphics_choice::AUTO;

/// Tells the second process which way to go, as a place in [`WAYS`].
const CHOSEN: &str = "REAL_GRAPHICS_TRY";
/// What a program ends with that could not start and said why.
const TOLD: i32 = 3;
/// So many pictures on the screen mean that it works.
const ENOUGH: u32 = 20;
/// After so many good starts on a slower way, the first one is tried again.
const FIRST_WAIT: u32 = 5;
/// It never takes more starts than this.
const LONGEST_WAIT: u32 = 80;
/// A report that grew longer than this starts anew.
const LONGEST_REPORT: u64 = 200_000;

/// The first one twice: drivers have been seen to crash while they translate
/// the shaders for the first time, and to work with what they kept of that.
const WAYS: [(&str, wgpu::Backends); 4] = [
    ("Vulkan", wgpu::Backends::VULKAN),
    ("Vulkan again", wgpu::Backends::VULKAN),
    ("DirectX 12", wgpu::Backends::DX12),
    ("OpenGL", wgpu::Backends::GL),
];

/// The names that scripts use for the ways, without the second try of the first one.
const NAMES: [(&str, usize); 3] = [("vulkan", 0), ("directx", 2), ("opengl", 3)];

struct Start {
    way: usize,
    files: Files,
    began: Instant,
}

static START: OnceLock<Start> = OnceLock::new();
static FAILED: OnceLock<String> = OnceLock::new();
/// The game asked to be started again once its window is closed.
static AGAIN: AtomicBool = AtomicBool::new(false);
/// Whether it came as far as the graphics card.
static ASKED: AtomicBool = AtomicBool::new(false);
static PICTURES: AtomicU32 = AtomicU32::new(0);

/// The graphics libraries that may be used in this process.
pub(crate) fn allowed() -> wgpu::Backends {
    ASKED.store(true, Ordering::Relaxed);
    START
        .get()
        .map_or(wgpu::Backends::all(), |start| WAYS[start.way].1)
}

/// The graphics library that the player asked for, or `auto`. `None` where one cannot choose.
pub(crate) fn wanted() -> Option<&'static str> {
    let wish = START.get()?.files.wish();
    let name = NAMES.iter().find(|(_, way)| Some(*way) == wish);
    Some(name.map_or(AUTO, |(name, _)| name))
}

/// Starts with this one from the next time on, if it works.
pub(crate) fn want(name: &str) {
    if let Some(start) = START.get() {
        let way = NAMES.iter().find(|(known, _)| *known == name);
        start.files.set_wish(way.map(|(_, way)| *way));
    }
}

/// Once the window is closed, the program starts again.
pub(crate) fn start_again_after_this() {
    AGAIN.store(true, Ordering::Relaxed);
}

/// A picture is on the screen.
pub(crate) fn shown() {
    if let Some(start) = START.get() {
        if PICTURES.fetch_add(1, Ordering::Relaxed) + 1 == ENOUGH {
            let seconds = start.began.elapsed().as_secs_f32();
            let way = WAYS[start.way].0;
            start
                .files
                .report(&format!("{way} works, after {seconds:.1} s"));
            start.files.remember(start.way, "works");
            if !is_slower(start.way) {
                start.files.settle();
            }
        }
    }
}

/// Whether this is another library than that of the first way.
fn is_slower(way: usize) -> bool {
    WAYS[way].1 != WAYS[0].1
}

fn works() -> bool {
    PICTURES.load(Ordering::Relaxed) >= ENOUGH
}

/// Whether another way to the graphics card could help. It cannot if a file is
/// damaged, for example.
fn could_help() -> bool {
    ASKED.load(Ordering::Relaxed) && !works()
}

/// The graphics card stopped answering. Before the first pictures, another way
/// may still work.
pub(crate) fn lost(reason: &str) {
    if let Some(start) = START.get() {
        start
            .files
            .report(&format!("the graphics card is gone: {reason}"));
        if !works() {
            std::process::exit(1);
        }
    }
}

/// The window closes, because there are no graphics. Says why.
pub(crate) fn failed(problem: &str) {
    FAILED.set(problem.into()).ok();
}

/// Adds a line to the report, for example which graphics card is used.
pub(crate) fn note(text: &str) {
    if let Some(start) = START.get() {
        start.files.report(text);
    }
}

/// When the first way gets another chance.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Wait {
    /// Starts until then.
    left: u32,
    /// How many it will be after that.
    next: u32,
    /// The slower way that worked, while the first one has its chance.
    known: Option<usize>,
}

/// Where a program keeps what worked, and its report.
#[derive(Clone)]
struct Files {
    folder: Option<PathBuf>,
    name: String,
    version: String,
}

impl Files {
    fn path(&self, ending: &str) -> Option<PathBuf> {
        let folder = self.folder.as_ref()?;
        Some(folder.join(format!("{}{ending}", self.name)))
    }

    /// The way of the last start, and whether it worked. Another version of the
    /// program finds out anew.
    fn last(&self) -> Option<(usize, bool)> {
        let text = read_to_string(self.path(" graphics.txt")?).ok()?;
        let mut lines = text.lines();
        if lines.next()? != self.version {
            return None;
        }
        let name = lines.next()?;
        let way = WAYS.iter().position(|way| way.0 == name)?;
        Some((way, lines.next()? == "works"))
    }

    fn remember(&self, way: usize, state: &str) {
        if let (Some(folder), Some(path)) = (&self.folder, self.path(" graphics.txt")) {
            create_dir_all(folder).ok();
            write(
                path,
                format!("{}\n{}\n{state}\n", self.version, WAYS[way].0),
            )
            .ok();
        }
    }

    /// The way that the player asked for.
    fn wish(&self) -> Option<usize> {
        let text = read_to_string(self.path(" graphics wish.txt")?).ok()?;
        WAYS.iter().position(|way| way.0 == text.trim())
    }

    fn set_wish(&self, way: Option<usize>) {
        let (Some(folder), Some(path)) = (&self.folder, self.path(" graphics wish.txt")) else {
            return;
        };
        match way {
            Some(way) => {
                create_dir_all(folder).ok();
                write(path, WAYS[way].0).ok();
            }
            None => {
                std::fs::remove_file(path).ok();
                // What worked with the wish is not what works best.
                self.forget();
            }
        }
    }

    fn wait(&self) -> Wait {
        let read = || {
            let text = read_to_string(self.path(" graphics again.txt")?).ok()?;
            let mut lines = text.lines();
            if lines.next()? != self.version {
                return None;
            }
            Some(Wait {
                left: lines.next()?.parse().ok()?,
                next: lines.next()?.parse().ok()?,
                known: lines
                    .next()
                    .and_then(|name| WAYS.iter().position(|way| way.0 == name)),
            })
        };
        read().unwrap_or(Wait {
            left: FIRST_WAIT,
            next: FIRST_WAIT * 2,
            known: None,
        })
    }

    fn set_wait(&self, wait: Wait) {
        if let (Some(folder), Some(path)) = (&self.folder, self.path(" graphics again.txt")) {
            create_dir_all(folder).ok();
            let known = wait.known.map_or("", |way| WAYS[way].0);
            let Wait { left, next, .. } = wait;
            write(path, format!("{}\n{left}\n{next}\n{known}\n", self.version)).ok();
        }
    }

    /// Counts a start on a slower way that works. Says whether the first one
    /// gets its chance now.
    fn is_due(&self, way: usize) -> bool {
        let mut wait = self.wait();
        let is_due = wait.left == 0;
        if is_due {
            // Written before the attempt, which may end in any way.
            wait = Wait {
                left: wait.next,
                next: (wait.next * 2).min(LONGEST_WAIT),
                known: Some(way),
            };
        } else {
            wait.left -= 1;
        }
        self.set_wait(wait);
        is_due
    }

    /// The first way works again. The waiting stays as long as it was, in case
    /// that it only works now and then.
    fn settle(&self) {
        let wait = self.wait();
        if wait.known.is_some() {
            self.set_wait(Wait {
                known: None,
                ..wait
            });
        }
    }

    /// The ways in the order to try them, or `Err` with the one that is known
    /// to work.
    fn order(&self) -> Result<Vec<usize>, usize> {
        let all = 0..WAYS.len();
        let first = |first: usize| {
            let others = all.clone().filter(move |way| *way != first);
            [first].into_iter().chain(others)
        };
        if let Some(wish) = self.wish() {
            return match self.last() {
                Some((way, true)) if way == wish => Err(wish),
                _ => Ok(first(wish).collect()),
            };
        }
        match self.last() {
            Some((way, true)) if is_slower(way) && self.is_due(way) => {
                // If it fails, back to what worked.
                let others = all.clone().filter(|other| ![0, way].contains(other));
                Ok([0, way].into_iter().chain(others).collect())
            }
            Some((way, true)) => Err(way),
            // It ended before it showed anything, or the computer did.
            Some((way, false)) => Ok(match self.wait().known {
                Some(known) if !is_slower(way) => first(known).collect(),
                _ => {
                    let mut ways: Vec<usize> = all.collect();
                    ways.rotate_left((way + 1) % WAYS.len());
                    ways
                }
            }),
            None => Ok(all.collect()),
        }
    }

    fn forget(&self) {
        if let Some(path) = self.path(" graphics.txt") {
            std::fs::remove_file(path).ok();
        }
    }

    fn report(&self, text: &str) {
        let (Some(folder), Some(path)) = (&self.folder, self.path(" report.txt")) else {
            return;
        };
        create_dir_all(folder).ok();
        let long = path
            .metadata()
            .is_ok_and(|about| about.len() > LONGEST_REPORT);
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .append(!long)
            .truncate(long)
            .open(path);
        if let Ok(mut file) = file {
            writeln!(file, "{} {}: {text}", self.name, self.version).ok();
        }
    }
}

/// Runs a program that opens a window, on whatever way to the graphics card
/// works here. `version` is the program's own. Give it `start`, which returns
/// when the window is closed. Call it before anything else happens, because the
/// program may be started a second time from here.
pub fn start_safely(
    version: &str,
    start: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    // Whoever chose a library wants to see what it does.
    if !cfg!(windows) || std::env::var_os("WGPU_BACKEND").is_some() {
        return finish(start());
    }
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    let name = program.file_stem().unwrap_or_default();
    let files = Files {
        folder: std::env::var_os("LOCALAPPDATA")
            .map(|base| Path::new(&base).join("A Real Engine").join("reports")),
        name: name.to_string_lossy().into_owned(),
        version: version.into(),
    };
    let chosen = std::env::var(CHOSEN).ok().and_then(|way| way.parse().ok());
    if let Some(way) = chosen.filter(|way| *way < WAYS.len()) {
        // Programs that this one starts choose for themselves.
        std::env::remove_var(CHOSEN);
        let result = run(&files, way, start);
        return match result {
            Err(problem) if could_help() => {
                files.report(&problem);
                std::process::exit(1);
            }
            result => result,
        };
    }
    let ways = match files.order() {
        Ok(ways) => ways,
        Err(way) => match run(&files, way, start) {
            Err(problem) if could_help() => {
                files.report(&problem);
                (0..WAYS.len()).collect()
            }
            result => return result,
        },
    };
    watch(&files, &ways, |way| {
        Command::new(&program)
            .args(std::env::args_os().skip(1))
            .env(CHOSEN, way.to_string())
            .spawn()
    })
}

fn run(
    files: &Files,
    way: usize,
    start: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    files.remember(way, "tried");
    files.report(&format!("starts with {}", WAYS[way].0));
    let writes = files.clone();
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        writes.report(&format!("{panic}"));
        usual(panic);
    }));
    let about = Start {
        way,
        files: files.clone(),
        began: Instant::now(),
    };
    START.set(about).ok();
    let result = finish(start());
    match &result {
        Ok(()) => {
            // In the report, a start without this line means a crash.
            files.report("closed");
            if !works() {
                // Closed before it was sure.
                files.remember(way, "works");
            }
        }
        // Says nothing about the graphics card.
        Err(_) if !ASKED.load(Ordering::Relaxed) => files.forget(),
        Err(_) => {}
    }
    result
}

/// A window that closes because there are no graphics ends without an error.
fn finish(result: Result<(), String>) -> Result<(), String> {
    result.and_then(|()| match FAILED.get() {
        Some(problem) => Err(problem.clone()),
        None => Ok(()),
    })?;
    if AGAIN.load(Ordering::Relaxed) {
        let program = std::env::current_exe().map_err(|error| error.to_string())?;
        let arguments = std::env::args_os().skip(1);
        let started = Command::new(program).args(arguments).spawn();
        let_come_forward(&started.map_err(|error| error.to_string())?);
    }
    Ok(())
}

/// Starts the program again and again until it shows something.
fn watch(
    files: &Files,
    ways: &[usize],
    start: impl Fn(usize) -> std::io::Result<Child>,
) -> Result<(), String> {
    let mut problems = String::new();
    for &way in ways {
        let name = WAYS[way].0;
        let mut child = start(way).map_err(|error| error.to_string())?;
        let_come_forward(&child);
        let ended = loop {
            if let Some(status) = child.try_wait().map_err(|error| error.to_string())? {
                break status;
            }
            if files.last() == Some((way, true)) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        if ended.success() || files.last() == Some((way, true)) {
            return Ok(());
        }
        if ended.code() == Some(TOLD) {
            std::process::exit(TOLD);
        }
        // Crashes have large numbers that are looked up as hexadecimal ones.
        let code = ended.code().unwrap_or_default();
        let text = format!("{name} ended with {code} (0x{code:X})");
        files.report(&text);
        if files.wish() == Some(way) {
            // It would fail each time.
            files.set_wish(None);
        }
        writeln!(problems, "{text}").ok();
    }
    let report = files.path(" report.txt").unwrap_or_default();
    Err(format!(
        "The graphics card could not be used. A newer driver may help.\n\n{problems}\nWhat happened is in this file:\n{}",
        report.display()
    ))
}

/// The user clicked on this program, so Windows lets only this one open its
/// window in front of the others, unless it passes that on.
fn let_come_forward(child: &Child) {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn AllowSetForegroundWindow(process: u32) -> i32;
        }
        // Safety: takes a number, and fails if there is no such process.
        unsafe { AllowSetForegroundWindow(child.id()) };
    }
    #[cfg(not(windows))]
    let _ = child;
}

/// Shows why a program could not start in a window, because one that was
/// started with a double click has no console to write it to. Then ends it.
pub fn end_with(title: &str, problem: &str) -> ! {
    writeln!(std::io::stderr(), "{problem}").ok();
    message(title, problem, ERROR_ICON);
    std::process::exit(TOLD);
}

/// Asks a question that is answered with yes or no, in a window of the system,
/// for when the program cannot draw one itself. No where there is none.
pub fn ask(title: &str, question: &str) -> bool {
    writeln!(std::io::stderr(), "{question}").ok();
    message(title, question, ERROR_ICON | YES_OR_NO) == YES
}

const ERROR_ICON: u32 = 0x10;
const YES_OR_NO: u32 = 0x4;
const YES: i32 = 6;

#[cfg(windows)]
fn message(title: &str, text: &str, kind: u32) -> i32 {
    use std::ffi::c_void;
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(owner: *mut c_void, text: *const u16, title: *const u16, kind: u32) -> i32;
    }
    let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
    let (title, text) = (wide(title), wide(text));
    // Safety: both texts end with a zero and live until the call returns.
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), kind) }
}

#[cfg(not(windows))]
fn message(_: &str, _: &str, _: u32) -> i32 {
    0
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn a_crash_leads_to_the_next_way() {
        let folder = std::env::temp_dir().join(format!("real-starting-{}", std::process::id()));
        let files = Files {
            folder: Some(folder.clone()),
            name: "test".into(),
            version: "1".into(),
        };
        let ends = |code: &str| Command::new("cmd").args(["/c", "exit", code]).spawn();
        // Access violations at first, and then a window that somebody closes.
        let tries = std::cell::RefCell::new(Vec::new());
        let crash = (0xC000_0005_u32 as i32).to_string();
        let result = watch(&files, &[0, 1, 2, 3], |way| {
            tries.borrow_mut().push(way);
            ends(if way < 2 { &crash } else { "0" })
        });
        assert_eq!((result, tries.into_inner()), (Ok(()), vec![0, 1, 2]));
        let report = read_to_string(files.path(" report.txt").unwrap()).unwrap();
        assert!(report.contains("Vulkan again ended with -1073741819 (0xC0000005)"));

        let problem = watch(&files, &[2, 3], |_| ends("1")).unwrap_err();
        assert!(problem.contains("OpenGL ended with 1"), "{problem}");

        files.remember(2, "works");
        assert_eq!(files.last(), Some((2, true)));
        let newer = Files {
            version: "2".into(),
            ..files
        };
        assert_eq!(newer.last(), None);
        std::fs::remove_dir_all(folder).ok();
    }

    #[test]
    fn a_wish_goes_first_as_long_as_it_works() {
        let folder = std::env::temp_dir().join(format!("real-wish-{}", std::process::id()));
        let files = Files {
            folder: Some(folder.clone()),
            name: "test".into(),
            version: "1".into(),
        };
        files.remember(0, "works");
        files.set_wish(Some(2));
        assert_eq!(files.order(), Ok(vec![2, 0, 1, 3]));
        files.remember(2, "works");
        for _ in 0..20 {
            assert_eq!(files.order(), Err(2), "nothing else is tried in between");
        }
        // Later its driver fails. Another one works, and the wish is given up.
        files.remember(2, "tried");
        let ends = |code: &str| Command::new("cmd").args(["/c", "exit", code]).spawn();
        let result = watch(&files, &files.order().unwrap(), |way| {
            ends(if way == 2 { "1" } else { "0" })
        });
        assert_eq!((result, files.wish()), (Ok(()), None));
        files.set_wish(Some(3));
        files.remember(3, "works");
        files.set_wish(None);
        assert_eq!(files.order(), Ok(vec![0, 1, 2, 3]), "as at first");
        std::fs::remove_dir_all(folder).ok();
    }

    #[test]
    fn the_first_way_gets_another_chance() {
        let folder = std::env::temp_dir().join(format!("real-again-{}", std::process::id()));
        let files = Files {
            folder: Some(folder.clone()),
            name: "test".into(),
            version: "1".into(),
        };
        // How many starts go the known way until the first one is tried.
        let starts = || (0..1000).take_while(|_| files.order() == Err(2)).count();
        files.remember(2, "works");
        assert_eq!(starts(), 5);
        // This attempt was the one that ended the count. It hangs, and somebody ends it.
        files.remember(0, "tried");
        assert_eq!(files.order(), Ok(vec![2, 0, 1, 3]));
        files.remember(2, "works");
        assert_eq!(starts(), 10);
        files.remember(2, "works");
        assert_eq!(starts(), 20);
        // Now it works, and later it fails like any other.
        files.remember(0, "works");
        files.settle();
        assert_eq!(files.order(), Err(0));
        files.remember(0, "tried");
        assert_eq!(files.order(), Ok(vec![1, 2, 3, 0]));
        files.remember(3, "works");
        for _ in 0..40 {
            assert_eq!(files.order(), Err(3));
        }
        assert_eq!(files.order(), Ok(vec![0, 3, 1, 2]));
        std::fs::remove_dir_all(folder).ok();
    }
}
