//! Work that takes too long for one frame, such as unpacking a picture.
//!
//! On a computer a thread does it. Browsers have none for this, so there the
//! game does a small step now and then, as it does for songs.

#[cfg(not(target_arch = "wasm32"))]
use std::panic::{catch_unwind, AssertUnwindSafe};

/// Something that can be done in small steps.
pub trait Task: Send + 'static {
    /// Goes on for a few milliseconds at most, and gives whether it is done.
    fn step(&mut self) -> bool;
}

/// A task that came to its end.
pub struct Finished<T> {
    pub task: T,
    /// It broke on the way, and what it holds is not complete.
    pub broken: bool,
}

/// Does tasks one after the other, in the order they were added.
pub struct Worker<T: Task> {
    waiting: usize,
    #[cfg(target_arch = "wasm32")]
    tasks: std::collections::VecDeque<T>,
    #[cfg(not(target_arch = "wasm32"))]
    thread: Option<Thread<T>>,
}

#[cfg(not(target_arch = "wasm32"))]
struct Thread<T> {
    tasks: std::sync::mpsc::Sender<T>,
    /// Only one thread ever reads it; the lock is what lets the game share it.
    finished: std::sync::Mutex<std::sync::mpsc::Receiver<Finished<T>>>,
}

impl<T: Task> Default for Worker<T> {
    fn default() -> Self {
        Self {
            waiting: 0,
            #[cfg(target_arch = "wasm32")]
            tasks: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            thread: None,
        }
    }
}

impl<T: Task> Worker<T> {
    /// How many tasks are not finished, or were not collected yet.
    pub fn waiting(&self) -> usize {
        self.waiting
    }
}

#[cfg(target_arch = "wasm32")]
impl<T: Task> Worker<T> {
    pub fn add(&mut self, task: T) {
        self.waiting += 1;
        self.tasks.push_back(task);
    }

    /// The tasks that are done. In a browser this is also where they are
    /// done, for about `milliseconds`.
    pub fn collect(&mut self, milliseconds: f32) -> Vec<Finished<T>> {
        let started = web_time::Instant::now();
        let mut finished = Vec::new();
        while let Some(task) = self.tasks.front_mut() {
            if started.elapsed().as_secs_f32() * 1000.0 >= milliseconds {
                break;
            }
            if task.step() {
                self.waiting -= 1;
                finished.extend(self.tasks.pop_front().map(|task| Finished {
                    task,
                    broken: false,
                }));
            }
        }
        finished
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl<T: Task> Worker<T> {
    pub fn add(&mut self, task: T) {
        self.waiting += 1;
        let thread = self.thread.get_or_insert_with(start);
        // It only stops when this worker is gone.
        thread.tasks.send(task).ok();
    }

    /// The tasks that are done. In a browser this is also where they are
    /// done, for about `milliseconds`.
    pub fn collect(&mut self, _milliseconds: f32) -> Vec<Finished<T>> {
        let Some(thread) = &mut self.thread else {
            return Vec::new();
        };
        let finished = thread.finished.get_mut();
        let finished = finished.unwrap_or_else(|broken| broken.into_inner());
        let finished: Vec<_> = finished.try_iter().collect();
        self.waiting -= finished.len();
        finished
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn start<T: Task>() -> Thread<T> {
    let (tasks, todo) = std::sync::mpsc::channel::<T>();
    let (done, finished) = std::sync::mpsc::channel();
    let work = move || {
        for mut task in todo {
            let end = catch_unwind(AssertUnwindSafe(|| while !task.step() {}));
            let broken = end.is_err();
            if done.send(Finished { task, broken }).is_err() {
                return;
            }
        }
    };
    let thread = std::thread::Builder::new().name("background".into());
    if let Err(error) = thread.spawn(work) {
        log::error!("could not start a thread for loading: {error}");
    }
    Thread {
        tasks,
        finished: std::sync::Mutex::new(finished),
    }
}

#[cfg(not(target_arch = "wasm32"))]
thread_local! {
    static ALONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Does `work` with [`each`] staying on this one processor, for what is not
/// urgent and must not slow down the game.
pub fn alone<T>(work: impl FnOnce() -> T) -> T {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let before = ALONE.replace(true);
        let result = work();
        ALONE.set(before);
        result
    }
    #[cfg(target_arch = "wasm32")]
    work()
}

/// Works on all processors at once. Browsers have one for us.
///
/// Does `work` for every number below `count`, and gives the results in order.
pub fn each<T: Send>(count: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    #[cfg(not(target_arch = "wasm32"))]
    if count > 2 && !ALONE.get() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        /// More do not help, and other programs need some too.
        const MOST: usize = 8;
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        let next = AtomicUsize::new(0);
        let run = || {
            let mut done = Vec::new();
            loop {
                let index = next.fetch_add(1, Ordering::Relaxed);
                if index >= count {
                    return done;
                }
                done.push((index, work(index)));
            }
        };
        let mut all: Vec<(usize, T)> = std::thread::scope(|scope| {
            let workers: Vec<_> = (0..threads.clamp(1, MOST).min(count))
                .map(|_| scope.spawn(run))
                .collect();
            let results = workers.into_iter().map(|worker| worker.join());
            results
                .flat_map(|result| result.unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
                .collect()
        });
        all.sort_by_key(|(index, _)| *index);
        return all.into_iter().map(|(_, result)| result).collect();
    }
    (0..count).map(work).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Count(u32, u32);

    impl Task for Count {
        fn step(&mut self) -> bool {
            assert!(self.1 != 13, "unlucky");
            self.0 += 1;
            self.0 >= self.1
        }
    }

    #[test]
    fn tasks_end_in_order_and_a_broken_one_stops_no_other() {
        let mut worker = Worker::default();
        for goal in [3, 13, 1] {
            worker.add(Count(0, goal));
        }
        assert_eq!(worker.waiting(), 3);
        let mut finished = Vec::new();
        while worker.waiting() > 0 {
            finished.extend(worker.collect(1.0));
            std::thread::yield_now();
        }
        let ends = finished.iter().map(|end| (end.task.0, end.broken));
        assert!(ends.eq([(3, false), (0, true), (1, false)]));
    }
}
