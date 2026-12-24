use qedo_trace::explore::{explore, Options, System};
use qedo_trace::Tracer;
use serde_json::json;
use std::sync::Mutex;

struct Count {
    cookies: i64,
    eaten: i64,
}

struct SharedJar {
    count: Mutex<Count>,
    diary: Tracer,
}

impl SharedJar {
    fn take(&self, kid: u32) -> bool {
        self.diary.checkpoint(kid); // Somebody else may come in here.
        let mut jar = self.count.lock().unwrap();
        let seen = jar.cookies;
        if seen == 0 {
            return false;
        }
        jar.cookies = seen - 1;
        jar.eaten += 1;
        let step = self.diary.step("take").actor("Kid", kid);
        step.state("cookies", jar.cookies).state("eaten", jar.eaten).emit();
        true
    }
}

#[test]
fn two_kids_at_once() {
    let new_party = |diary| {
        let count = Mutex::new(Count { cookies: 3, eaten: 0 });
        let state = |jar: &SharedJar| {
            let count = jar.count.lock().unwrap();
            json!({"cookies": count.cookies, "eaten": count.eaten})
        };
        System::new(SharedJar { count, diary }, state)
            .call("Kid 1", |jar| jar.take(1))
            .call("Kid 2", |jar| jar.take(2))
    };
    explore("cookie-jar.qed", new_party, &Options::default());
}
