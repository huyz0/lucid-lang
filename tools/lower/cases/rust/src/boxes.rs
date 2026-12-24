//! Writes through a `Box`, and types that only look like its pointer.
struct Pair {
    a: i32,
    b: i32,
}

/// The translator does not see that the crate has these types.
macro_rules! pointers {
    ($($name:ident)*) => {
        $(struct $name {
            a: i32,
            b: i32,
        })*
    };
}

pointers!(BoxRaw Unique NonNull);

mod own {
    macro_rules! like_a_box {
        ($name:ident) => {
            pub struct $name<T> {
                pub a: T,
                pub b: T,
            }
        };
    }
    like_a_box!(Box);
}

#[derive(Clone, Copy)]
struct Two<'a> {
    x: &'a i32,
    y: &'a i32,
}

mod alloc {
    pub mod boxed {
        pub struct BoxRaw {
            pub a: i32,
            pub b: i32,
        }
    }
}

// host: Boxes
pub struct Boxes {
    n: i32,
}

impl Boxes {
    // expect: proved
    fn field(&mut self) -> bool {
        if self.n < 10 {
            return false;
        }
        let mut pair = Box::new(Pair { a: 1, b: 2 });
        pair.a = 10;
        pair.b = 8;
        self.n -= pair.a;
        true
    }

    // expect: wrong update
    fn other_field(&mut self) -> bool {
        if self.n < 10 {
            return false;
        }
        let mut pair = Box::new(Pair { a: 1, b: 2 });
        pair.a = 8;
        pair.b = 10;
        self.n -= pair.a; // here
        true
    }

    // expect: proved
    fn reference(&mut self) -> bool {
        if self.n < 10 {
            return false;
        }
        let mut amount = Box::new(3);
        let inside = &mut *amount;
        *inside += 7;
        self.n -= *amount;
        true
    }

    // expect: proved
    fn raw(&mut self) -> bool {
        if self.n < 10 {
            return false;
        }
        let mut pair = BoxRaw { a: 1, b: 2 };
        pair.a = 10;
        pair.b = 8;
        self.n -= pair.a;
        true
    }

    // expect: wrong update
    fn raw_other(&mut self) -> bool {
        if self.n < 10 {
            return false;
        }
        let mut pair = BoxRaw { a: 1, b: 2 };
        pair.a = 8;
        pair.b = 10;
        self.n -= pair.a; // here
        true
    }

    // expect: wrong update
    fn unique_other(&mut self) -> bool {
        if self.n < 10 {
            return false;
        }
        let mut pair = Unique { a: 1, b: 2 };
        pair.a = 8;
        pair.b = 10;
        self.n -= pair.a; // here
        true
    }

    // expect: unsupported cannot look into this NonNull
    fn non_null_other(&mut self) -> bool {
        if self.n < 10 {
            return false;
        }
        let mut pair = NonNull { a: 1, b: 2 };
        pair.a = 8;
        pair.b = 10;
        self.n -= pair.a;
        true
    }

    // expect: wrong update
    fn own_path(&mut self) -> bool {
        if self.n < 10 {
            return false;
        }
        let mut pair = alloc::boxed::BoxRaw { a: 1, b: 2 };
        pair.a = 8;
        pair.b = 10;
        self.n -= pair.a; // here
        true
    }

    // expect: proved
    fn nested(&mut self) -> bool {
        if self.n < 10 {
            return false;
        }
        let mut pair = Box::new(Box::new(Pair { a: 1, b: 2 }));
        pair.a = 10;
        pair.b = 8;
        self.n -= pair.a;
        true
    }

    // expect: unsupported cannot look into this Box
    fn own_box(&mut self) -> bool {
        if self.n < 10 {
            return false;
        }
        let (less, more) = (8, 10);
        let two = Two { x: &less, y: &less };
        let mut pair = own::Box { a: two, b: two };
        pair.a.y = &more;
        self.n -= *pair.a.x;
        true
    }

    // expect: unsupported cannot look into this Box
    fn own_box_given(&mut self) -> bool {
        if self.n < 10 {
            return false;
        }
        self.n -= 10 + first(own::Box { a: 5, b: 3 });
        true
    }
}

fn first(pair: own::Box<i32>) -> i32 {
    pair.a
}
