/// The real jar.
pub struct Jar {
    pub cookies: i64,
    pub eaten: i64,
}

impl Jar {
    /// Gives a kid one cookie, or says no when the jar is empty.
    pub fn take(&mut self, _kid: u32) -> bool {
        if self.cookies == 0 {
            return false;
        }
        self.cookies -= 1;
        self.eaten += 1;
        true
    }

    pub fn reset(&mut self, cookies: i64, eaten: i64) {
        self.cookies = cookies;
        self.eaten = eaten;
    }

    pub fn observe(&self) -> (i64, i64) {
        (self.cookies, self.eaten)
    }
}
