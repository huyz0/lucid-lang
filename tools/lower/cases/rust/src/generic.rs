//! Code that depends on type parameters.

// host: Holder
pub struct Holder {
    n: i32,
}

fn same<T>(value: T) -> T {
    value
}

fn largest<T: PartialOrd>(a: T, b: T) -> T {
    if a > b {
        a
    } else {
        b
    }
}

mod inner {
    pub struct Helper;

    impl Helper {
        pub fn least() -> i32 {
            10
        }
    }

    pub fn least() -> i32 {
        Helper::least()
    }
}

macro_rules! getter {
    ($name:ident) => {
        impl Holder {
            fn $name(&self) -> i32 {
                self.n
            }
        }
    };
}
getter!(current);

impl Holder {
    // expect: unsupported is generic
    fn generic(&mut self) -> bool {
        same(self.n) > 3
    }

    // expect: unsupported is generic
    fn bounded(&mut self) -> bool {
        largest(self.n, 3) > 3
    }

    // expect: proved
    fn modules(&mut self) -> bool {
        if self.n < inner::least() {
            return false;
        }
        self.n -= inner::Helper::least();
        true
    }

    // expect: unsupported cannot find the code of
    fn generated(&mut self) -> bool {
        self.current() > 3
    }
}
