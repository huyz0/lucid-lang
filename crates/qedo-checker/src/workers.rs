//! One private pool per exhaustive search. Only the coordinator submits work,
//! so progress, cancellation and checkpoints stay on the calling thread.

pub(crate) struct Workers {
    #[cfg(not(target_family = "wasm"))]
    count: usize,
    #[cfg(not(target_family = "wasm"))]
    pool: Option<rayon_core::ThreadPool>,
}

impl Workers {
    pub(crate) fn new(count: usize) -> Self {
        #[cfg(target_family = "wasm")]
        let _ = count;
        Self {
            #[cfg(not(target_family = "wasm"))]
            count,
            #[cfg(not(target_family = "wasm"))]
            pool: None,
        }
    }

    /// Mutate disjoint slices in place, with no per-slot locks or result array.
    pub(crate) fn for_each_mut<T: Send>(
        &mut self,
        slots: &mut [T],
        f: impl Fn(usize, &mut T) + Sync,
    ) {
        self.for_each_with(slots, usize::MAX, f, || {});
    }

    /// Run independent work on the caller while the workers process slots.
    /// A zero job budget keeps both phases on the caller.
    /// Both phases finish before this returns, including on the serial path.
    pub(crate) fn for_each_with<T: Send>(
        &mut self,
        slots: &mut [T],
        max_jobs: usize,
        f: impl Fn(usize, &mut T) + Sync,
        alongside: impl FnOnce(),
    ) {
        #[cfg(target_family = "wasm")]
        let _ = max_jobs;
        #[cfg(not(target_family = "wasm"))]
        if self.count > 1 && slots.len() > 1 && max_jobs > 0 {
            // Narrow searches may finish without ever needing a thread.
            if self.pool.is_none() {
                self.pool = rayon_core::ThreadPoolBuilder::new()
                    .num_threads(self.count)
                    .build()
                    .ok();
                if self.pool.is_none() {
                    // Thread creation can fail under resource limits.
                    self.count = 1;
                }
            }
            if let Some(pool) = &self.pool {
                use crossbeam_utils::atomic::AtomicCell;
                use std::sync::atomic::{AtomicUsize, Ordering};
                // An atomic pointer-sized handoff moves each exclusive
                // reference into one worker. Results stay in the input slice.
                let jobs: Vec<_> = slots.iter_mut().map(|x| AtomicCell::new(Some(x))).collect();
                let next = AtomicUsize::new(0);
                pool.in_place_scope(|scope| {
                    for _ in 0..self.count.min(jobs.len()).min(max_jobs) {
                        scope.spawn(|_| loop {
                            let i = next.fetch_add(1, Ordering::Relaxed);
                            let Some(job) = jobs.get(i) else { break };
                            f(i, job.take().expect("each index is claimed once"));
                        });
                    }
                    alongside();
                });
                return;
            }
        }
        for (i, slot) in slots.iter_mut().enumerate() {
            f(i, slot);
        }
        alongside();
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;

    #[test]
    fn serial_and_single_job_batches_do_not_start_threads() {
        let mut serial = Workers::new(1);
        let mut slots = [0; 4];
        serial.for_each_mut(&mut slots, |i, x| *x = i);
        assert_eq!(slots, [0, 1, 2, 3]);
        assert!(serial.pool.is_none());
        let mut parallel = Workers::new(3);
        parallel.for_each_mut(&mut slots[..1], |_, x| *x += 1);
        assert!(parallel.pool.is_none());
    }

    #[test]
    fn zero_budget_keeps_both_phases_on_the_caller() {
        let mut workers = Workers::new(8);
        let mut slots = [0; 4];
        let mut calls = 0;
        workers.for_each_with(&mut slots, 0, |i, x| *x += i + 1, || calls += 1);
        assert_eq!(slots, [1, 2, 3, 4]);
        assert_eq!(calls, 1);
        assert!(workers.pool.is_none());
    }

    #[test]
    fn batches_reuse_threads_and_update_each_slot_once() {
        let mut workers = Workers::new(3);
        let mut slots = [0; 129];
        workers.for_each_mut(&mut slots, |i, x| *x = i);
        let ids = workers
            .pool
            .as_ref()
            .unwrap()
            .broadcast(|_| std::thread::current().id());
        assert_eq!(ids.len(), 3);
        for n in [17, 64, 2, 129, 0] {
            slots.fill(0);
            workers.for_each_mut(&mut slots[..n], |i, x| {
                assert!(ids.contains(&std::thread::current().id()));
                *x += i + 1;
            });
            for (i, &x) in slots.iter().enumerate() {
                assert_eq!(x, if i < n { i + 1 } else { 0 });
            }
        }
    }
}
