//! Three implementations of `examples/bank.lucid`, checked both ways:
//! generated tests find the one that refuses a transfer the model allows,
//! and trace checking finds the one that loses updates under concurrency.

use lucid_checker::conform::{events, testgen, verify};
use lucid_trace::testing::{self, Adapter, Step, TestFile};
use lucid_trace::{Memory, Tracer};
use serde_json::{json, Map, Value};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Barrier, Mutex};
use std::time::Duration;

fn model() -> lucid_checker::ir::Model {
    let src = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/bank.lucid"
    ))
    .unwrap();
    let parsed = lucid_core::parse(&src);
    lucid_checker::compile::compile(&src, &parsed.model)
        .unwrap()
        .remove(0)
}

trait Bank: Send + Sync {
    fn set(&self, alice: i64, bob: i64);
    fn transfer(&self, teller: u32) -> bool;
    fn balances(&self) -> (i64, i64);
}

/// Correct: one lock around the whole transfer.
struct Locked {
    b: Mutex<(i64, i64)>,
    tracer: Tracer,
}

impl Bank for Locked {
    fn set(&self, alice: i64, bob: i64) {
        *self.b.lock().unwrap() = (alice, bob);
    }
    fn transfer(&self, teller: u32) -> bool {
        let mut b = self.b.lock().unwrap();
        if b.0 < 10 {
            return false;
        }
        b.0 -= 10;
        b.1 += 10;
        self.tracer
            .step("transfer")
            .actor("Teller", teller)
            .state("alice", b.0)
            .state("bob", b.1)
            .emit();
        true
    }
    fn balances(&self) -> (i64, i64) {
        *self.b.lock().unwrap()
    }
}

/// Buggy: reads, then writes later, so two tellers can both read 30.
struct Racy {
    alice: AtomicI64,
    bob: AtomicI64,
    tracer: Tracer,
}

impl Bank for Racy {
    fn set(&self, alice: i64, bob: i64) {
        self.alice.store(alice, Ordering::SeqCst);
        self.bob.store(bob, Ordering::SeqCst);
    }
    fn transfer(&self, teller: u32) -> bool {
        let a = self.alice.load(Ordering::SeqCst);
        let b = self.bob.load(Ordering::SeqCst);
        if a < 10 {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
        self.alice.store(a - 10, Ordering::SeqCst);
        self.bob.store(b + 10, Ordering::SeqCst);
        self.tracer
            .step("transfer")
            .actor("Teller", teller)
            .state("alice", a - 10)
            .state("bob", b + 10)
            .emit();
        true
    }
    fn balances(&self) -> (i64, i64) {
        (
            self.alice.load(Ordering::SeqCst),
            self.bob.load(Ordering::SeqCst),
        )
    }
}

/// Buggy: refuses to empty Alice's account (`>` where the design says `>=`).
struct Strict(Locked);

impl Bank for Strict {
    fn set(&self, alice: i64, bob: i64) {
        self.0.set(alice, bob)
    }
    fn transfer(&self, teller: u32) -> bool {
        self.0.balances().0 > 10 && self.0.transfer(teller)
    }
    fn balances(&self) -> (i64, i64) {
        self.0.balances()
    }
}

fn locked(tracer: Tracer) -> Locked {
    Locked {
        b: Mutex::new((30, 0)),
        tracer,
    }
}

fn racy(tracer: Tracer) -> Racy {
    Racy {
        alice: AtomicI64::new(30),
        bob: AtomicI64::new(0),
        tracer,
    }
}

/// Drives a bank through generated tests.
struct BankAdapter(Box<dyn Bank>);

impl Adapter for BankAdapter {
    fn reset(&mut self, init: &Step) {
        self.0.set(
            init.state["alice"].as_i64().unwrap(),
            init.state["bob"].as_i64().unwrap(),
        );
    }
    fn run(&mut self, step: &Step) -> Result<(), String> {
        let teller = step
            .id
            .as_ref()
            .and_then(Value::as_u64)
            .ok_or("no teller")? as u32;
        if self.0.transfer(teller) {
            Ok(())
        } else {
            Err("transfer refused".into())
        }
    }
    fn observe(&self) -> Map<String, Value> {
        let (a, b) = self.0.balances();
        let mut m = Map::new();
        m.insert("alice".into(), json!(a));
        m.insert("bob".into(), json!(b));
        m
    }
}

fn tests() -> TestFile {
    let g = testgen::generate(&model(), testgen::Cover::Transitions, 100).unwrap();
    TestFile::parse(&g.doc.text()).unwrap()
}

fn quiet() -> Tracer {
    Tracer::new(|_: &Value| {})
}

#[test]
fn generated_tests_pass_on_the_locked_bank() {
    let report = testing::run(&tests(), || BankAdapter(Box::new(locked(quiet()))));
    report.assert_passed();
    assert_eq!(report.summary(), "4 of 4 tests passed\n");
}

#[test]
fn generated_tests_find_the_strict_bank() {
    let report = testing::run(&tests(), || BankAdapter(Box::new(Strict(locked(quiet())))));
    assert!(!report.passed());
    assert!(
        report.summary().contains(
            "✗ test 1: step 3 (Teller[1] transfer): the code refused it: transfer refused"
        ),
        "{}",
        report.summary()
    );
}

/// Runs two tellers at once until Alice is empty and checks the log.
fn concurrent_run(make: impl Fn(Tracer) -> Box<dyn Bank>) -> verify::Conformance {
    let log = Arc::new(Memory::default());
    let bank: Arc<dyn Bank> = Arc::from(make(Tracer::new(log.clone())));
    let start = Arc::new(Barrier::new(2));
    let threads: Vec<_> = (1..=2)
        .map(|t| {
            let (bank, start) = (bank.clone(), start.clone());
            std::thread::spawn(move || {
                start.wait();
                while bank.transfer(t) {}
            })
        })
        .collect();
    for t in threads {
        t.join().unwrap();
    }
    let found = events::scan(0, &log.lines()).unwrap();
    let mut r = verify::verify(&model(), events::runs(found), &verify::Options::default()).unwrap();
    r.remove(0).outcome
}

#[test]
fn trace_checking_passes_the_locked_bank() {
    for _ in 0..5 {
        assert_eq!(
            concurrent_run(|t| Box::new(locked(t))),
            verify::Conformance::Conforms
        );
    }
}

#[test]
fn trace_checking_finds_the_lost_update() {
    // Both tellers read before either writes, so one of them logs a state
    // the model cannot reach. Usually both read 30 and the second event
    // repeats alice = 20; on a slow machine a teller can instead read alice
    // before and bob after the other's write, and its event, logged first,
    // already has the wrong bob. Either way a logged state disagrees.
    let outcome = concurrent_run(|t| Box::new(racy(t)));
    let verify::Conformance::Deviates(d) = outcome else {
        panic!("expected a deviation, got {outcome:?}")
    };
    assert!(d.line <= 2, "deviation at line {}", d.line);
    assert!(
        d.reason.contains("the model has") && d.reason.contains("the log has"),
        "{}",
        d.reason
    );
}

#[test]
fn recorded_runs_conform() {
    let log = Arc::new(Memory::default());
    let l2 = log.clone();
    let record = move |name: &str| Tracer::new(l2.clone()).with_run(name);
    let report = testing::run_recorded(
        &tests(),
        || BankAdapter(Box::new(locked(quiet()))),
        Some(&record),
    );
    report.assert_passed();
    let found = events::scan(0, &log.lines()).unwrap();
    let rs = verify::verify(&model(), events::runs(found), &verify::Options::default()).unwrap();
    assert_eq!(rs.len(), 4);
    assert!(rs
        .iter()
        .all(|r| r.outcome == verify::Conformance::Conforms));
}

#[test]
fn reports_wrong_and_unknown_variables() {
    struct Off;
    impl Adapter for Off {
        fn reset(&mut self, _: &Step) {}
        fn run(&mut self, _: &Step) -> Result<(), String> {
            Ok(())
        }
        fn observe(&self) -> Map<String, Value> {
            let mut m = Map::new();
            m.insert("alice".into(), json!(30));
            m
        }
    }
    let r = testing::run(&tests(), || Off);
    assert!(
        r.summary().contains(
            "✗ test 1: step 1 (Teller[1] transfer): expected alice = 20, the code has 30"
        ),
        "{}",
        r.summary()
    );
    struct Extra;
    impl Adapter for Extra {
        fn reset(&mut self, _: &Step) {}
        fn run(&mut self, _: &Step) -> Result<(), String> {
            Ok(())
        }
        fn observe(&self) -> Map<String, Value> {
            let mut m = Map::new();
            m.insert("carol".into(), json!(0));
            m
        }
    }
    let r = testing::run(&tests(), || Extra);
    assert!(
        r.summary()
            .contains("initial state: the code reports `carol`, which the model does not have"),
        "{}",
        r.summary()
    );
}

#[test]
fn open_steps_say_so() {
    let file = TestFile::parse(r#"{"lucid_tests":1,"types":{},"tests":[{"name":"t","steps":[{"init":true,"state":{"b":false}},{"step":"Pick","open":true,"state":{"b":true}}]}]}"#).unwrap();
    struct No;
    impl Adapter for No {
        fn reset(&mut self, _: &Step) {}
        fn run(&mut self, _: &Step) -> Result<(), String> {
            Ok(())
        }
        fn observe(&self) -> Map<String, Value> {
            let mut m = Map::new();
            m.insert("b".into(), json!(false));
            m
        }
    }
    let r = testing::run(&file, || No);
    assert_eq!(
        r.summary(),
        "0 of 1 tests passed\n  ✗ t: step 1 (Pick): expected b = true, the code has false (the model allows other outcomes here; make the code take this one)\n"
    );
}
