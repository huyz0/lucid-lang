//! A number behind a read-write lock that several objects share.
use std::{
    cell::RefCell,
    sync::{Arc, RwLock},
};

// host: Shared
pub struct Shared {
    count: Arc<RwLock<u32>>,
    log: RefCell<Vec<u32>>,
}

impl Shared {
    // expect: proved Arc fields of the object do not share
    fn locked(&self) -> bool {
        let mut count = self.count.write().unwrap();
        self.log.borrow_mut().push(*count);
        if *count < 10 {
            return false;
        }
        *count -= 10;
        true
    }

    // expect: proved concurrent calls may interleave
    fn upgraded(&self) -> bool {
        let count = *self.count.read().unwrap();
        if count < 10 {
            return false;
        }
        *self.count.write().unwrap() = count - 10;
        true
    }

    // expect: unsupported is cloned
    fn cloned(&self) -> bool {
        let count = self.count.clone();
        *count.write().unwrap() -= 10;
        true
    }

    // expect: proved concurrent calls may interleave
    fn exclusive(&mut self) -> bool {
        let count = *self.count.read().unwrap();
        self.log.get_mut().clear();
        if count >= 10 {
            *self.count.write().unwrap() -= 10;
        }
        count >= 10
    }
}
