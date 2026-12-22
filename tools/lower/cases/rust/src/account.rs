//! Methods that take 10 from an account, in many shapes.
use std::{
    collections::HashMap,
    fmt,
    ops::{Deref, SubAssign},
    rc::Rc,
};

const LIMIT: i32 = 5 * 2;
static STEP: i32 = 10;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Refusal {
    Low { left: i32 },
    Closed,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "refused")
    }
}

#[derive(Debug)]
pub struct Wrapped(Refusal);

impl From<Refusal> for Wrapped {
    fn from(refusal: Refusal) -> Self {
        Wrapped(refusal)
    }
}

impl From<i32> for Wrapped {
    fn from(left: i32) -> Self {
        Wrapped(Refusal::Low { left })
    }
}

#[derive(Default)]
pub struct Totals {
    n: i32,
    list: Vec<i32>,
}

struct Noisy;

impl Drop for Noisy {
    fn drop(&mut self) {}
}

pub trait Rule {
    fn allows(&self, n: i32) -> bool;
    fn twice(&self, n: i32) -> bool {
        self.allows(n) && self.allows(n)
    }
}

pub struct Limit(i32);

impl Limit {
    const LEAST: i32 = 10;
}

impl Rule for Limit {
    fn allows(&self, n: i32) -> bool {
        n >= self.0
    }
}

fn enough(n: i32) -> Result<(), Refusal> {
    if n < LIMIT {
        return Err(Refusal::Low { left: n });
    }
    Ok(())
}

fn take_from(n: &mut i32, by: i32) {
    *n -= by;
}

fn pick<'a>(first: bool, a: &'a mut i32, b: &'a mut i32) -> &'a mut i32 {
    if first {
        a
    } else {
        b
    }
}

// host: Account
pub struct Account {
    n: i32,
    calls: u32,
    totals: Totals,
    boxed: Box<Totals>,
    list: [i32; 4],
    items: Vec<i32>,
    names: HashMap<String, i32>,
    last: Option<i32>,
    rule: Box<dyn Rule>,
    limit: Limit,
    seen: Rc<Vec<i32>>,
    ratio: f64,
}

impl Account {
    // expect: proved it needs &mut self
    fn plain(&mut self) -> bool {
        if self.n < 10 {
            return false;
        }
        self.n -= 10;
        true
    }

    // expect: wrong guard
    fn wrong_guard(&mut self) -> bool {
        if self.n < 11 {
            return false; // here
        }
        self.n -= 10;
        true
    }

    // expect: wrong update
    fn wrong_update(&mut self) -> bool {
        if self.n < 10 {
            return false;
        }
        self.n -= 9; // here
        true
    }

    // expect: proved
    fn constants(&mut self) -> bool {
        if self.n < Limit::LEAST {
            return false;
        }
        self.n -= STEP;
        true
    }

    // expect: proved
    fn result(&mut self) -> Result<i32, Refusal> {
        enough(self.n)?;
        self.n -= 10;
        Ok(self.n)
    }

    // expect: proved
    fn converted(&mut self) -> Result<i32, Wrapped> {
        enough(self.n)?;
        self.n -= 10;
        Ok(self.n)
    }

    // expect: proved
    fn option(&mut self) -> Option<i32> {
        let left = self.n.checked_sub(10).filter_low()?;
        self.n = left;
        Some(left)
    }

    // expect: wrong guard
    fn wrong_option(&mut self) -> Option<i32> {
        if self.n > 10 {
            self.n -= 10;
            return Some(self.n);
        }
        None // here
    }

    // expect: proved
    fn closures(&mut self) -> Result<(), String> {
        let n = self.n;
        let left = Some(n)
            .and_then(|n| if n >= 10 { Some(n - 10) } else { None })
            .ok_or_else(|| Refusal::Low { left: n })
            .map_err(|e| format!("{e}: {n}"))?;
        self.n = left;
        Ok(())
    }

    // expect: proved
    fn combined(&mut self) -> bool {
        let low = Some(self.n).map_or(true, |n| n < 10);
        let take = move || if low { 0 } else { 10 };
        self.n -= take();
        !low
    }

    // expect: proved
    fn referenced(&mut self) -> bool {
        let n = &mut self.n;
        if *n < 10 {
            return false;
        }
        take_from(n, 10);
        true
    }

    // expect: proved
    fn picked(&mut self) -> bool {
        if self.n < 10 {
            return false;
        }
        let mut other = 30;
        *pick(true, &mut self.n, &mut other) -= 10;
        *pick(false, &mut self.n, &mut other) -= 10;
        other == 20
    }

    // expect: wrong update
    fn wrong_pick(&mut self) -> bool {
        if self.n < 10 {
            return false;
        }
        let mut other = 0;
        *pick(false, &mut self.n, &mut other) -= 10;
        true // here
    }

    // expect: proved
    fn matched(&mut self) -> bool {
        match self.n {
            i32::MIN..=-1 => false,
            0 | 1 | 2 | 3 | 4 => false,
            n if n < 10 => false,
            n => {
                self.n = n - 10;
                true
            }
        }
    }

    // expect: proved
    fn looped(&mut self) -> bool {
        if self.n < 10 {
            return false;
        }
        for i in 0..4 {
            self.n -= i;
        }
        let mut i = 0;
        while i < 4 {
            self.n -= 1;
            i += 1;
        }
        true
    }

    // expect: unsupported too many paths
    fn endless(&mut self) -> bool {
        for item in &self.items {
            self.n += item;
        }
        true
    }

    // expect: proved printing text
    fn printed(&mut self) -> bool {
        if self.n < 10 {
            println!("{} is too low", self.n);
            return false;
        }
        self.n -= 10;
        eprintln!("{}", Refusal::Closed);
        true
    }

    // expect: proved
    fn elsewhere(&mut self) -> bool {
        if self.n < 10 {
            return false;
        }
        self.n -= 10;
        self.calls = self.calls.wrapping_add(1);
        self.totals.n = 3;
        self.boxed.n = 4;
        self.list[1] = 5;
        self.items.push(6);
        self.items[0] = 7;
        self.names.insert("a".to_string(), 8);
        self.last = Some(9);
        self.totals = Totals::default();
        self.ratio *= 1.5;
        for item in self.items.iter_mut() {
            *item = 10;
            break;
        }
        true
    }

    // expect: proved
    fn moved(&mut self) -> bool {
        let refusal = Refusal::Low { left: self.n };
        let copy = refusal.clone();
        let pair = (copy, 10);
        if let Refusal::Low { left } = pair.0 {
            if left >= pair.1 && refusal != Refusal::Closed {
                self.n = left - pair.1;
                return true;
            }
        }
        false
    }

    // expect: proved
    fn swapped(&mut self) -> bool {
        if self.n < 10 {
            return false;
        }
        let mut new = self.n - 10;
        std::mem::swap(&mut new, &mut self.n);
        self.last = Some(new);
        let old = self.last.take();
        old.is_some() && self.last.is_none() && std::mem::replace(&mut self.calls, 0) < 1 << 31
            || true
    }

    // expect: proved
    fn compared(&mut self) -> bool {
        use std::cmp::Ordering::*;
        match self.n.cmp(&10) {
            Less => false,
            Equal | Greater => {
                self.n = self.n.max(10) - 10;
                true
            }
        }
    }

    // expect: proved
    fn operators(&mut self) -> bool {
        let ten = &10;
        if !(&self.n >= ten) {
            return false;
        }
        self.n.sub_assign(ten);
        self.n = -(-self.n);
        self.n = !!self.n;
        self.n + ten == ten + self.n
    }

    // expect: proved
    fn trait_method(&mut self) -> bool {
        if !Limit(10).allows(self.n) {
            return false;
        }
        self.n -= 10;
        true
    }

    // expect: unsupported chosen at run time
    fn dynamic(&mut self) -> bool {
        self.rule.allows(self.n)
    }

    // expect: unsupported chosen at run time
    fn default_method(&mut self) -> bool {
        self.limit.twice(self.n)
    }

    // expect: wrong failure
    fn panics(&mut self) -> bool {
        if self.n < 10 {
            return false;
        }
        assert!(self.n > 10, "no {}", self.n); // here
        self.n -= 10;
        true
    }

    // expect: wrong failure
    fn unwraps(&mut self) -> bool {
        if self.n < 10 {
            return false;
        }
        self.n = Some(self.n).filter_high().unwrap(); // here
        true
    }

    // expect: proved
    fn refuses_by_panic(&mut self) {
        assert!(self.n >= 10);
        assert_ne!(self.n, 9);
        self.n -= 10;
    }

    // expect: wrong failure
    fn out_of_range(&mut self) -> bool {
        if self.n < 10 {
            return false;
        }
        let list = [0, 10];
        let i = self.n as usize;
        self.n = list[i]; // here
        true
    }

    // expect: unsupported runs code
    fn dropped(&mut self) -> bool {
        let _noisy = Noisy;
        true
    }

    // expect: unsupported ends the program
    fn exits(&mut self) -> bool {
        std::process::exit(self.n)
    }

    // expect: unsupported function pointer
    fn pointer(&mut self) -> bool {
        let f: fn(i32) -> i32 = i32::abs;
        f(self.n) > 3
    }

    // expect: unsupported gets a value of type {closure
    fn hidden(&mut self) -> bool {
        let n = &mut self.n;
        self.items.iter().for_each(|i| *n += i);
        true
    }

    // expect: proved
    fn searched(&mut self) -> bool {
        let n = self.n;
        if self.items.iter().any(|i| *i > n || *i == ')' as i32) {
            self.items.retain(|i| *i > 3);
        }
        if n < 10 {
            return false;
        }
        self.n -= 10;
        true
    }

    // expect: unsupported does not take self by reference
    fn owned(self) -> bool {
        true
    }

    // expect: unsupported does not take self by reference
    fn new(n: i32) -> bool {
        n > 3
    }

    // expect: unsupported is async
    async fn later(&mut self) -> bool {
        true
    }

    // expect: unsupported overwritten with an unknown value
    fn escapes(&mut self) -> bool {
        self.names.values().zip([&mut self.n]).count();
        let list = [&mut self.n];
        *list[0] = 3;
        true
    }
}

trait Checks {
    fn filter_low(self) -> Self;
    fn filter_high(self) -> Self;
}

impl Checks for Option<i32> {
    fn filter_low(self) -> Self {
        match self {
            Some(n) if n >= 0 => Some(n),
            _ => None,
        }
    }
    fn filter_high(self) -> Self {
        match self {
            Some(n) if n >= 20 => Some(n - 10),
            _ => None,
        }
    }
}

impl Deref for Account {
    type Target = Totals;

    fn deref(&self) -> &Totals {
        &self.totals
    }
}
