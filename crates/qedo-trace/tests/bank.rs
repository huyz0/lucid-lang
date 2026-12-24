//! Three implementations of `examples/bank.qed`, checked both ways:
//! generated tests find the one that refuses a transfer the model allows,
//! and trace checking finds the one that loses updates under concurrency.

use qedo_checker::conform::{events, schedules, testgen, verify};
use qedo_trace::testing::{self, Adapter, Step, TestFile};
use qedo_trace::{Memory, Tracer};
use serde_json::{json, Map, Value};
use std::sync::{Arc, Mutex};

#[path = "bank/accounts.rs"]
mod accounts;
#[path = "bank/ledger.rs"]
mod ledger;
#[path = "bank/math.rs"]
mod math;
#[path = "bank/posting.rs"]
mod posting;
#[path = "bank/reverse.rs"]
mod reverse;
#[path = "bank/standard.rs"]
mod standard;
#[path = "bank/state.rs"]
mod state;

fn model() -> qedo_checker::ir::Model {
    let src = qedo_checker::conform::project::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/bank.rs"),
        None,
    )
    .unwrap()
    .model;
    let parsed = qedo_core::parse(&src);
    qedo_checker::compile::compile(&src, &parsed.model)
        .unwrap()
        .remove(0)
}

// @qedo.model Bank Bank
// @qedo.default
// @qedo.include bank/accounts.rs
// @qedo.include bank/state.rs
// @qedo.include bank/racy.rs
// @qedo.include bank/math.rs
// @qedo.include bank/ledger.rs
// @qedo.include bank/posting.rs
// @qedo.include bank/standard.rs
// @qedo.include bank/reverse.rs
// @qedo.state alice bob
// @qedo.reset set
// @qedo.observe balances
// @qedo.action Teller.transfer transfer
// @qedo.enabled alice >= 10
// @qedo.ensures alice == old(alice) - 10
// @qedo.ensures bob == old(bob) + 10
// @qedo.done alice < 10
// @qedo.invariant "money is conserved": alice + bob == 30
// @qedo.possible "Bob can get everything": bob == 30
trait Bank: Send + Sync {
    fn set(&self, alice: i64, bob: i64);
    fn transfer(&self, teller: u32) -> bool;
    fn balances(&self) -> (i64, i64);
}

/// Correct: one lock around the whole transfer.
struct Locked {
    b: Mutex<crate::accounts::Book>,
    tracer: Tracer,
}

impl Locked {
    fn open_account(&self, id: u32) -> bool {
        self.b.lock().unwrap().open_account(id)
    }
    fn close_account(&self, id: u32) -> bool {
        self.b.lock().unwrap().close_account(id)
    }
}

impl Bank for Locked {
    fn set(&self, alice: i64, bob: i64) {
        let b = self.b.lock().unwrap();
        b.accounts[&1].balance.set(alice);
        b.accounts[&2].balance.set(bob);
    }
    fn transfer(&self, teller: u32) -> bool {
        // @qedo.yield self.tracer teller
        self.tracer.checkpoint(teller); // qedo:generated
        let b = self.b.lock().unwrap();
        if b.accounts[&1].balance.get() < 10 {
            return false;
        }
        let writer: &dyn crate::posting::Posting = if teller == 1 {
            &crate::standard::StandardPosting
        } else {
            &crate::reverse::ReversePosting
        };
        // Read the teller's account first, then orient the transfer Alice to Bob.
        let first = &b.accounts[&teller];
        let second = &b.accounts[&(3 - teller)];
        let mut source = first;
        let mut destination = second;
        if teller == 2 {
            source = destination;
            destination = first;
        }
        writer.post(
            source,
            destination,
            b.accounts[&1].balance.get(),
            b.accounts[&2].balance.get(),
        );
        let after = (b.accounts[&1].balance.get(), b.accounts[&2].balance.get());
        // @qedo.commit Teller.transfer self.tracer teller alice=after.0 bob=after.1
        self.tracer // qedo:begin
            .step("transfer")
            .actor("Teller", teller)
            .state("alice", after.0)
            .state("bob", after.1)
            .emit(); // qedo:generated
        true
    }
    fn balances(&self) -> (i64, i64) {
        let b = self.b.lock().unwrap();
        (b.accounts[&1].balance.get(), b.accounts[&2].balance.get())
    }
}

impl Locked {
    fn balance_of(&self, id: u32) -> Option<i64> {
        self.b
            .lock()
            .unwrap()
            .accounts
            .get(&id)
            .map(|a| a.balance.get())
    }

    fn transfer_between(&self, teller: u32, from: u32, to: u32, amount: i64) -> bool {
        let b = self.b.lock().unwrap();
        let old_source = b.accounts.get(&from).map(|a| a.token.clone());
        let old_target = b.accounts.get(&to).map(|a| a.token.clone());
        drop(b);
        self.tracer.checkpoint(teller);
        let b = self.b.lock().unwrap();
        let Some(source) = b.accounts.get(&from) else {
            return false;
        };
        let Some(target) = b.accounts.get(&to) else {
            return false;
        };
        if !old_source.is_some_and(|old| Arc::ptr_eq(&old, &source.token)) {
            return false;
        }
        if !old_target.is_some_and(|old| Arc::ptr_eq(&old, &target.token)) {
            return false;
        }
        if from == to
            || amount <= 0
            || source.balance.get() < amount
            || target.balance.get() > 2147483647 - amount
        {
            return false;
        }
        source.balance.set(source.balance.get() - amount);
        target.balance.set(target.balance.get() + amount);
        true
    }
}

#[path = "bank/racy.rs"]
mod stale;
use stale::Racy;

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
        b: Mutex::new(accounts::Book::new()),
        tracer,
    }
}

fn racy(tracer: Tracer) -> Racy {
    Racy {
        b: Mutex::new(accounts::Book::new()),
        tracer,
    }
}

include!("generated/bank.rs");

fn tests() -> TestFile {
    let g = testgen::generate(&model(), testgen::Cover::Transitions, 100).unwrap();
    TestFile::parse(&g.doc.text()).unwrap()
}

fn quiet() -> Tracer {
    Tracer::new(|_: &Value| {})
}

#[test]
fn generated_tests_pass_on_the_locked_bank() {
    let report = testing::run(&tests(), || BankBinding(Box::new(locked(quiet()))));
    report.assert_passed();
    assert_eq!(report.summary(), "4 of 4 tests passed\n");
}

#[test]
fn generated_tests_find_the_strict_bank() {
    let report = testing::run(&tests(), || BankBinding(Box::new(Strict(locked(quiet())))));
    assert!(!report.passed());
    assert!(
        report.summary().contains(
            "✗ test 1: step 3 (Teller[1] transfer): the code refused it: refused enabled action"
        ),
        "{}",
        report.summary()
    );
}

fn execute(token: &str, buggy: bool) -> (String, verify::Conformance) {
    let log = qedo_trace::schedule::replay(token, |tracer| {
        let bank: Box<dyn Bank> = if buggy {
            Box::new(racy(tracer))
        } else {
            Box::new(locked(tracer))
        };
        move |id| bank.transfer(id)
    })
    .unwrap();
    let found = events::scan(0, &log).unwrap();
    assert_eq!(found.len(), 2);
    assert_ne!(found[0].id, found[1].id);
    for (i, event) in found.iter().enumerate() {
        assert_eq!(event.seq, Some(i as i64));
        assert_eq!(event.run.as_deref(), Some(token));
        assert_eq!(event.actor.as_deref(), Some("Teller"));
    }
    let mut reports = verify::verify(
        &model(),
        events::runs(found).unwrap(),
        &verify::Options::default(),
    )
    .unwrap();
    (log, reports.remove(0).outcome)
}

#[test]
fn explore_and_replay_lost_update() {
    let plans =
        schedules::plans(&model(), "Teller.transfer", 1, 100, schedules::Mode::All).unwrap();
    assert_eq!(plans.len(), 6);
    let mut failures = Vec::new();
    for plan in plans {
        assert_eq!(
            execute(&plan, false).1,
            verify::Conformance::Conforms,
            "{plan}"
        );
        let (log, outcome) = execute(&plan, true);
        match outcome {
            verify::Conformance::Conforms => {}
            verify::Conformance::Deviates(d) => {
                assert_eq!(d.line, 2);
                assert!(
                    d.reason
                        .contains("the model has alice = 10, the log has 20"),
                    "{}",
                    d.reason
                );
                println!("lost update on {plan}: {}", d.reason);
                failures.push((plan, log));
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(failures.len(), 4);
    let (token, log) = &failures[0];
    println!("{log}");
    if let Some(dir) = std::env::var_os("QEDO_REPLAY_DIR") {
        use std::io::Write;
        std::fs::File::create_new(std::path::Path::new(&dir).join("rs.log"))
            .unwrap()
            .write_all(log.as_bytes())
            .unwrap();
    }
    assert_eq!(&execute(token, true).0, log);
}

#[test]
fn recorded_runs_conform() {
    let log = Arc::new(Memory::default());
    let l2 = log.clone();
    let record = move |name: &str| Tracer::new(l2.clone()).with_run(name);
    let report = testing::run_recorded(
        &with_probes(),
        || BankBinding(Box::new(locked(quiet()))),
        Some(&record),
    );
    report.assert_passed();
    let found = events::scan(0, &log.lines()).unwrap();
    let rs = verify::verify(
        &model(),
        events::runs(found).unwrap(),
        &verify::Options::default(),
    )
    .unwrap();
    assert_eq!(rs.len(), 6);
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
    let file = TestFile::parse(r#"{"qedo_tests":1,"types":{},"tests":[{"name":"t","steps":[{"init":true,"state":{"b":false}},{"step":"Pick","open":true,"state":{"b":true}}]}]}"#).unwrap();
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

#[test]
fn disabled_transfers_require_refusal_and_unchanged_state() {
    struct Bad(Locked, bool);
    impl Bank for Bad {
        fn set(&self, a: i64, b: i64) {
            self.0.set(a, b)
        }
        fn balances(&self) -> (i64, i64) {
            self.0.balances()
        }
        fn transfer(&self, teller: u32) -> bool {
            if self.0.transfer(teller) {
                return true;
            }
            if self.1 {
                self.set(-10, 40);
                false
            } else {
                true
            }
        }
    }
    let file = with_probes();
    assert_eq!(file.tests.len(), 6);
    testing::run(&file, || BankBinding(Box::new(locked(quiet())))).assert_passed();
    for (mutate, error) in [
        (false, "accepted disabled action"),
        (true, "expected alice = 0, the code has -10"),
    ] {
        let r = testing::run(&file, || {
            BankBinding(Box::new(Bad(locked(quiet()), mutate)))
        });
        assert_eq!(r.summary().matches(error).count(), 2, "{}", r.summary());
    }
}

fn with_probes() -> TestFile {
    let g = testgen::generate_cases(&model(), testgen::Cover::Transitions, 100, true).unwrap();
    TestFile::parse(&g.doc.text()).unwrap()
}

#[test]
fn dynamic_accounts_survive_transfers_and_reopen_fresh() {
    let bank = locked(quiet());
    assert!(!bank.close_account(2));
    assert!(!bank.open_account(0));
    assert!(bank.open_account(17));
    assert!(bank.open_account(42));
    assert!(!bank.open_account(17));
    assert!(bank.transfer(2));
    assert_eq!(bank.balances(), (20, 10));
    bank.b.lock().unwrap().accounts[&17].balance.set(5);
    assert!(!bank.close_account(17));
    assert!(!bank.open_account(17));
    assert_eq!(bank.b.lock().unwrap().accounts[&17].balance.get(), 5);
    bank.b.lock().unwrap().accounts[&17].balance.set(0);
    assert!(bank.close_account(17));
    assert!(!bank.close_account(17));
    assert!(!bank.b.lock().unwrap().accounts.contains_key(&17));
    assert!(bank.open_account(17));
    assert_eq!(bank.b.lock().unwrap().accounts[&17].balance.get(), 0);
    assert!(bank.close_account(42));
    assert!(bank.transfer(1));
    assert_eq!(bank.balances(), (10, 20));
}

#[test]
fn dynamic_transfers() {
    let b = locked(quiet());
    assert!(b.open_account(17) && b.open_account(42));
    assert!(b.transfer_between(1, 1, 17, 20));
    assert!(b.transfer_between(2, 17, 42, 7));
    assert!(!b.transfer_between(1, 17, 17, 1));
    assert!(!b.transfer_between(1, 17, 42, 14));
    assert!(!b.transfer_between(1, 17, 42, -1));
    assert!(!b.transfer_between(1, 17, 99, 1));
    assert!(!b.close_account(17));
    assert_eq!((b.balance_of(17), b.balance_of(42)), (Some(13), Some(7)));
    assert!(b.transfer_between(1, 17, 42, 13) && b.close_account(17));
    assert_eq!(b.balance_of(17), None);
    assert_eq!(b.balance_of(42), Some(20));
}

#[test]
fn mutate_map_during_transfer() {
    for change in ["replace", "remove", "insert", "other", "spend"] {
        let plan = if change == "spend" {
            "1,2,1,2"
        } else {
            "1,2,1"
        };
        qedo_trace::schedule::replay(plan, |tracer| {
            let b = locked(tracer);
            if change != "insert" {
                assert!(b.open_account(42));
            }
            move |id| {
                if id == 2 {
                    return match change {
                        "replace" => b.close_account(42) && b.open_account(42),
                        "remove" => b.close_account(42),
                        "insert" => b.open_account(42),
                        "other" => b.open_account(99),
                        _ => {
                            !b.transfer_between(2, 1, 42, 20)
                                && b.balance_of(42) == Some(20)
                                && b.balance_of(1) == Some(10)
                        }
                    };
                }
                let ok = change == "other" || change == "spend";
                b.transfer_between(1, 1, 42, 20) == ok
                    && b.balance_of(1) == Some(if ok { 10 } else { 30 })
                    && b.balance_of(42)
                        == if change == "remove" {
                            None
                        } else {
                            Some(if ok { 20 } else { 0 })
                        }
            }
        })
        .unwrap();
    }
}

// @qedo.model BankLimit
// @qedo.var remaining: 0..2 = 2
// @qedo.action spend
// @qedo.enabled remaining > 0
// @qedo.ensures remaining == old(remaining) - 1
// @qedo.done remaining == 0
// @qedo.possible "limit reached": remaining == 0

// @qedo.model Inventory
// @qedo.include bank/state.rs
// @qedo.action ship
// @qedo.enabled stock > 0
// @qedo.ensures stock == old(stock) - 1
// @qedo.done stock == 0
// @qedo.possible "sold out": stock == 0
