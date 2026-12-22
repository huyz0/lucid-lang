//! State in atomics and cells.
use std::{
    cell::Cell,
    sync::atomic::{AtomicU32, Ordering::SeqCst},
};

// host: Counter
pub struct Counter {
    n: AtomicU32,
    calls: Cell<u32>,
}

impl Counter {
    // expect: proved concurrent calls may interleave
    fn separate(&self) -> bool {
        if self.n.load(SeqCst) < 10 {
            return false;
        }
        self.n.fetch_sub(10, SeqCst);
        self.calls.set(self.calls.get().saturating_add(1));
        true
    }

    // expect: proved
    fn exchanged(&self) -> bool {
        let n = self.n.load(SeqCst);
        n >= 10 && self.n.compare_exchange(n, n - 10, SeqCst, SeqCst).is_ok()
    }

    // expect: wrong guard
    fn weak(&self) -> bool {
        let n = self.n.load(SeqCst);
        let done = n >= 10 && self.n.compare_exchange_weak(n, n - 10, SeqCst, SeqCst).is_ok();
        done // here
    }

    // expect: proved
    fn updated(&self) -> bool {
        self.n
            .fetch_update(SeqCst, SeqCst, |n| n.checked_sub(10))
            .is_ok()
    }

    // expect: wrong refusal-after-write
    fn returned(&self) -> bool {
        let old = self.n.fetch_sub(10, SeqCst); // here
        old >= 10
    }
}
