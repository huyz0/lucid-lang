//! State behind locks.
use std::sync::{Arc, Mutex, MutexGuard, RwLock};

pub struct State {
    n: i64,
    open: bool,
}

#[derive(Debug)]
pub struct Low;

// host: Bank
pub struct Bank {
    state: Mutex<State>,
    other: Mutex<State>,
    shared: Arc<Mutex<i64>>,
    limit: RwLock<i64>,
}

impl Bank {
    // expect: proved every access holds the lock state
    fn locked(&self) -> bool {
        let mut state = self.state.lock().unwrap();
        if state.n < 10 {
            return false;
        }
        state.n -= 10;
        true
    }

    // expect: proved every access holds the lock state
    fn result(&self) -> Result<i64, Low> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.check(&state)?;
        state.n = state.n.checked_sub(10).ok_or(Low)?;
        let left = state.n;
        drop(state);
        Ok(left)
    }

    fn check(&self, state: &State) -> Result<(), Low> {
        if state.n >= 10 {
            Ok(())
        } else {
            Err(Low)
        }
    }

    // expect: proved every access holds the lock state
    fn matched(&self) -> bool {
        if let Ok(mut state) = self.state.lock() {
            if state.n >= 10 {
                *state = State { n: state.n - 10, open: true };
                return true;
            }
        }
        false
    }

    // expect: proved every access holds the lock state
    fn helper(&self) -> bool {
        let state = self.guard();
        self.take(state)
    }

    fn guard(&self) -> MutexGuard<'_, State> {
        self.state.lock().expect("not poisoned")
    }

    fn take(&self, mut state: MutexGuard<State>) -> bool {
        let State { n, open } = &mut *state;
        let enough = *n >= 10;
        if enough {
            *n -= 10;
            *open = false;
        }
        enough
    }

    // expect: proved concurrent calls may interleave
    fn split(&self) -> bool {
        if self.state.lock().unwrap().n < 10 {
            return false;
        }
        self.state.lock().unwrap().n -= 10;
        true
    }

    // expect: wrong update
    fn wrong_lock(&self) -> bool {
        if self.state.lock().unwrap().n < 10 {
            return false;
        }
        self.other.lock().unwrap().n = 10;
        true // here
    }

    // expect: proved every access holds the lock state
    fn other_locks(&self) -> bool {
        let mut state = self.state.lock().unwrap();
        if state.n < 10 {
            return false;
        }
        *self.shared.lock().unwrap() = 3;
        let limit = *self.limit.read().unwrap();
        *self.limit.write().unwrap() = limit / 2;
        state.n -= 10;
        true
    }
}
