//! Work on all processors at once. Browsers have one for us.

/// Does `work` for every number below `count`, and gives the results in order.
pub(crate) fn each<T: Send>(count: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    #[cfg(not(target_arch = "wasm32"))]
    if count > 2 {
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
