//! `explore` with the `qedo` command: it finds the lost update of a bank and
//! passes the bank that has none.

use qedo_trace::explore::{explore, Options, System};
use qedo_trace::Tracer;
use serde_json::json;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::{Mutex, Once};

/// Names the command in QEDO, as CI does. Without it, builds the one of this
/// repository.
fn command() {
    static BUILT: Once = Once::new();
    BUILT.call_once(|| {
        if std::env::var_os("QEDO").is_some() {
            return;
        }
        let build = [
            "build",
            "--message-format=json",
            "-p",
            "qedo-checker",
            "--bin",
            "qedo",
        ];
        let built = std::process::Command::new(env!("CARGO"))
            .args(build)
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&built.stderr);
        assert!(built.status.success(), "{errors}");
        // Where cargo puts it depends on its version.
        let path = String::from_utf8_lossy(&built.stdout)
            .lines()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
            .find_map(|message| Some(message["executable"].as_str()?.to_string()));
        std::env::set_var("QEDO", path.expect("cargo names the command"));
    });
}

fn examples(file: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.join("../../examples").join(file).display().to_string()
}

/// Alice's and Bob's money. Unless it is `safe`, a transfer reads both, lets
/// others in and writes what it read.
struct Bank {
    money: Mutex<(i64, i64)>,
    tracer: Tracer,
    safe: bool,
}

impl Bank {
    fn transfer(&self, teller: u32) -> bool {
        let mut read = *self.money.lock().unwrap();
        self.tracer.checkpoint(teller);
        let mut money = self.money.lock().unwrap();
        if self.safe {
            read = *money;
        }
        if read.0 < 10 {
            return false;
        }
        *money = (read.0 - 10, read.1 + 10);
        self.tracer
            .step("transfer")
            .actor("Teller", teller)
            .state("alice", money.0)
            .state("bob", money.1)
            .emit();
        true
    }
}

fn bank(safe: bool, alice: i64) -> impl Fn(Tracer) -> System<Bank> {
    move |tracer| {
        let bank = Bank {
            money: Mutex::new((alice, 30 - alice)),
            tracer,
            safe,
        };
        let state = |b: &Bank| {
            let (alice, bob) = *b.money.lock().unwrap();
            json!({"alice": alice, "bob": bob})
        };
        System::new(bank, state)
            .call("Teller 1", |b| b.transfer(1))
            .call("Teller 2", |b| b.transfer(2))
    }
}

/// What a test that must fail says.
fn failure(model: &str, system: impl Fn(Tracer) -> System<Bank>, options: &Options) -> String {
    command();
    let failed = catch_unwind(AssertUnwindSafe(|| explore(model, system, options)));
    *failed.unwrap_err().downcast::<String>().unwrap()
}

#[test]
fn no_order_loses_a_transfer() {
    command();
    explore(&examples("bank.qed"), bank(true, 30), &Options::default());
}

#[test]
fn finds_the_lost_update() {
    let why = failure(&examples("bank.qed"), bank(false, 30), &Options::default());
    let start = "explore: 4 of 6 orders fail.
In the order 1,2,2,1, where each number is a call that runs up to its next checkpoint or its end:
  1 is Teller 1
  2 is Teller 2
Bank: 1 run checked, 1 failed
  ✗ run \"1,2,2,1\" does not conform at the log line 3: Teller[1] transfer
";
    assert!(why.starts_with(start), "{why}");
    let end = "the model has alice = 10, the log has 20; the model has bob = 20, the log has 10
To run only this order, set `only: Some(\"1,2,2,1\".into())`.
Other orders that fail: 1,2,1,2  2,1,1,2  2,1,2,1";
    assert!(why.ends_with(end), "{why}");
}

#[test]
fn names_what_it_cannot_check() {
    let why = failure("no-such.qed", bank(true, 30), &Options::default());
    assert!(
        why.contains(" verify could not check the runs (exit "),
        "{why}"
    );
    assert!(why.contains(": 2): no-such.qed: "), "{why}");
    // The model starts with 30.
    let why = failure(&examples("bank.qed"), bank(true, 20), &Options::default());
    assert!(why.starts_with("explore: 6 of 6 orders fail."), "{why}");
}

/// One of the models in a file with several.
#[test]
fn picks_a_model() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/bank.rs");
    let with = |model: &str| Options {
        model: Some(model.into()),
        ..Options::default()
    };
    command();
    explore(file, bank(true, 30), &with("Bank"));
    let why = failure(file, bank(true, 30), &with("NoSuchModel"));
    assert!(why.contains("NoSuchModel"), "{why}");
}
