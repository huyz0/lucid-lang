//! Numbers that wrap.

// host: Small
pub struct Small {
    n: u8,
    signed: i8,
}

impl Small {
    // expect: proved
    fn plain(&mut self) -> bool {
        if self.n < 10 {
            return false;
        }
        self.n -= 10;
        true
    }

    // expect: wrong failure
    fn overflows(&mut self) -> bool {
        let next = self.n + 10; // here
        if next < 20 {
            return false;
        }
        self.n = next - 20;
        true
    }

    // expect: proved
    fn wrapped(&mut self) -> bool {
        let next = self.n.wrapping_sub(10);
        let (same, low) = self.n.overflowing_sub(10);
        if low || next != same {
            return false;
        }
        self.n = next;
        true
    }

    // expect: proved
    fn saturated(&mut self) -> bool {
        let enough = self.n.saturating_sub(9) > 0;
        if enough {
            self.n = self.n.saturating_sub(10);
        }
        enough
    }

    // expect: proved
    fn converted(&mut self) -> bool {
        let wide = i32::from(self.n) - 10;
        match u8::try_from(wide) {
            Ok(n) => self.n = n,
            Err(_) => return false,
        }
        true
    }

    // expect: proved
    fn signs(&mut self) -> bool {
        self.signed = -3;
        let raw = self.signed as u8;
        let ok = match self.signed {
            -3 => raw == 253 && self.signed.abs() == 3,
            _ => false,
        };
        if self.n < 10 || !ok || 'a' as u8 != 97 {
            return false;
        }
        self.n -= 10;
        true
    }

    // expect: unsupported depends on a value
    fn divides(&mut self) -> bool {
        if self.n < 10 {
            return false;
        }
        self.n = self.n / 2;
        true
    }
}
