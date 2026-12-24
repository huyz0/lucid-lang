//! Two kids empty one jar at the same time, and the jar keeps a diary.
use qedo_trace::{JsonLines, Tracer};
use std::{io::stdout, sync::Mutex, thread, time::Duration};

struct Count {
    cookies: i64,
    eaten: i64,
}

struct SharedJar {
    count: Mutex<Count>,
    diary: Tracer,
}

impl SharedJar {
    /// Gives a kid one cookie, or says no when the jar is empty.
    fn take(&self, kid: u32) -> bool {
        let mut jar = self.count.lock().unwrap();
        let seen = jar.cookies;
        if seen == 0 {
            return false;
        }
        reach_in();
        jar.cookies = seen - 1;
        jar.eaten += 1;
        let step = self.diary.step("take").actor("Kid", kid);
        step.state("cookies", jar.cookies).state("eaten", jar.eaten).emit();
        true
    }
}

/// Getting a cookie out of a jar takes a moment.
fn reach_in() {
    thread::sleep(Duration::from_millis(50));
}

fn main() {
    let jar = SharedJar {
        count: Mutex::new(Count { cookies: 3, eaten: 0 }),
        diary: Tracer::new(JsonLines::new(stdout())),
    };
    jar.diary.init().state("cookies", 3).state("eaten", 0).emit();
    thread::scope(|party| {
        for kid in 1..=2 {
            let jar = &jar;
            party.spawn(move || while jar.take(kid) {});
        }
    });
    let count = jar.count.lock().unwrap();
    jar.diary.end().state("cookies", count.cookies).state("eaten", count.eaten).emit();
}
