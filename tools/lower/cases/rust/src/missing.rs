//! A model that names a field the type does not have.

// host: Missing
pub struct Missing {
    m: i32,
    boxed: Box<Inner>,
}

pub struct Inner {
    n: i32,
}

impl Missing {
    // expect: unsupported the type has no field boxed.n
    fn missing(&mut self) -> bool {
        self.m -= 10;
        true
    }
}
