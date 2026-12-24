/// The real jar.
pub struct CookieJar {
    pub cookies: i64,
    pub eaten: i64,
}

impl Jar for CookieJar {
    /// Gives a kid one cookie, or says no when the jar is empty.
    fn take(&mut self, _kid: u32) -> bool {
        if self.cookies == 0 {
            return false;
        }
        self.cookies -= 1;
        self.eaten += 1;
        true
    }

    fn reset(&mut self, cookies: i64, eaten: i64) {
        self.cookies = cookies;
        self.eaten = eaten;
    }

    fn observe(&self) -> (i64, i64) {
        (self.cookies, self.eaten)
    }
}

/// The methods that Qedo needs.
pub trait Jar {
    fn take(&mut self, kid: u32) -> bool;
    fn reset(&mut self, cookies: i64, eaten: i64);
    fn observe(&self) -> (i64, i64);
}
