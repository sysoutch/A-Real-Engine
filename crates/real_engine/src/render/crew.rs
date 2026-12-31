//! Threads that work through a line of jobs, such as programs for the graphics
//! card. They end when nothing is left to do.
//!
//! With one thread per job, a script that keeps a picture busy for a while also
//! kept them waiting: only the next picture gave them something to do.

use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

type Work = Box<dyn FnOnce() + Send>;

struct Line<K> {
    /// Somebody waits for these.
    urgent: VecDeque<(K, Work)>,
    /// These are only made ahead.
    later: VecDeque<(K, Work)>,
    threads: usize,
}

pub(super) struct Crew<K> {
    line: Arc<Mutex<Line<K>>>,
    most: usize,
}

impl<K: PartialEq + Send + 'static> Crew<K> {
    /// `most` threads work at the same time. One of them only does what is urgent,
    /// unless it is the only one.
    pub fn new(most: usize) -> Self {
        let line = Line {
            urgent: VecDeque::new(),
            later: VecDeque::new(),
            threads: 0,
        };
        Self {
            line: Arc::new(Mutex::new(line)),
            most: most.max(1),
        }
    }

    /// Gives them something to do. Returns false if the system has no thread for it.
    pub fn add(&self, key: K, is_urgent: bool, work: impl FnOnce() + Send + 'static) -> bool {
        let mut line = locked(&self.line);
        let job = (key, Box::new(work) as Work);
        match is_urgent {
            true => line.urgent.push_back(job),
            false => line.later.push_back(job),
        }
        if self.go(&mut line, is_urgent) {
            return true;
        }
        match is_urgent {
            true => line.urgent.pop_back(),
            false => line.later.pop_back(),
        };
        false
    }

    /// Now somebody waits for this one.
    pub fn hurry(&self, key: &K) {
        let mut line = locked(&self.line);
        let Some(at) = line.later.iter().position(|(one, _)| one == key) else {
            return;
        };
        let job = line.later.remove(at);
        line.urgent.extend(job);
        self.go(&mut line, true);
    }

    /// Leaves out what nobody has begun, and tells what that was.
    pub fn forget(&self) -> Vec<K> {
        let mut line = locked(&self.line);
        let line = &mut *line;
        let jobs = line.urgent.drain(..).chain(line.later.drain(..));
        jobs.map(|(key, _)| key).collect()
    }

    /// Sends for one more thread if there may be one. Returns whether any is there.
    fn go(&self, line: &mut Line<K>, is_urgent: bool) -> bool {
        let most = match is_urgent {
            true => self.most,
            false => usual(self.most),
        };
        if line.threads < most {
            let (all, most) = (self.line.clone(), self.most);
            let started = std::thread::Builder::new().spawn(move || work(&all, most));
            line.threads += started.is_ok() as usize;
        }
        line.threads > 0
    }
}

/// How many threads do what is not urgent.
fn usual(most: usize) -> usize {
    (most - 1).max(1)
}

fn work<K>(all: &Mutex<Line<K>>, most: usize) {
    loop {
        let (_, job) = {
            let mut line = locked(all);
            let is_spare = line.threads > usual(most);
            let next = match line.urgent.pop_front() {
                None if !is_spare => line.later.pop_front(),
                next => next,
            };
            let Some(next) = next else {
                line.threads -= 1;
                return;
            };
            next
        };
        // Whoever asked hears of it, because what the job holds goes away. The others go on.
        catch_unwind(AssertUnwindSafe(job)).ok();
    }
}

fn locked<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    const LONG: Duration = Duration::from_secs(20);

    #[test]
    fn urgent_work_does_not_wait_for_the_rest() {
        let crew = Crew::new(2);
        let (told, heard) = channel();
        let (open, gate) = channel::<()>();
        let first = told.clone();
        // Holds the thread that does what is not urgent.
        let (begun, begins) = channel();
        assert!(crew.add(0, false, move || {
            begun.send(()).unwrap();
            gate.recv().ok();
            first.send(0).unwrap();
        }));
        begins.recv_timeout(LONG).unwrap();
        for key in 1..4 {
            let told = told.clone();
            assert!(crew.add(key, key == 3, move || told.send(key).unwrap()));
        }
        assert_eq!(heard.recv_timeout(LONG), Ok(3));
        crew.hurry(&2);
        assert_eq!(heard.recv_timeout(LONG), Ok(2));
        // One is still in line, and nobody needs it any more.
        assert_eq!(crew.forget(), [1]);
        open.send(()).unwrap();
        assert_eq!(heard.recv_timeout(LONG), Ok(0));
        assert!(heard.recv_timeout(Duration::from_millis(50)).is_err());
    }

    #[test]
    fn a_job_that_breaks_off_stops_no_other() {
        let crew = Crew::new(1);
        let (told, heard) = channel();
        crew.add(0, false, || std::panic::resume_unwind(Box::new(())));
        crew.add(1, false, move || told.send(1).unwrap());
        assert_eq!(heard.recv_timeout(LONG), Ok(1));
    }
}
