use jar::Jar;
use qedo_trace::testing::{run, Adapter, Step, TestFile};
use serde_json::{json, Map, Value};

struct OwnAdapter(Jar);

impl Adapter for OwnAdapter {
    /// Fills the jar as the first step of the test says.
    fn reset(&mut self, first: &Step) {
        self.0.cookies = first.state["cookies"].as_i64().unwrap();
        self.0.eaten = first.state["eaten"].as_i64().unwrap();
    }

    /// Lets a kid take a cookie, and compares the answer with the one that the test wants.
    fn run(&mut self, step: &Step) -> Result<(), String> {
        if step.step.as_deref() != Some("take") {
            return Err(format!("the jar has no step {:?}", step.step));
        }
        let kid = step.id.as_ref().and_then(Value::as_u64).unwrap_or(0);
        let (got, want) = (self.0.take(kid as u32), !step.refuse);
        if got != want {
            return Err(format!("the jar said {got}, the model says {want}"));
        }
        Ok(())
    }

    /// Looks into the jar.
    fn observe(&self) -> Map<String, Value> {
        let mut seen = Map::new();
        seen.insert("cookies".into(), json!(self.0.cookies));
        seen.insert("eaten".into(), json!(self.0.eaten));
        seen
    }
}

#[test]
fn own_adapter() {
    let file = TestFile::load("tests/generated/tests.json").unwrap();
    let new_jar = || OwnAdapter(Jar { cookies: 0, eaten: 0 });
    run(&file, new_jar).assert_passed();
}
