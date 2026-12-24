# qedo-trace (Rust)

Check real Rust code against a Qedo model, both ways the spec describes in §8.5:

- **Trace checking.** Log a step event wherever the code takes a step the model has. Events go through your normal logger, then `qedo verify model.qed app.log` checks every logged run.
- **Generated tests.** `qedo tests model.qed -o tests.json` writes test cases. `testing::run` drives your code through them with an `Adapter` and reports the first difference in each.

## Logging steps

```rust
use qedo_trace::{Tracer, TracingSink};

let tracer = Tracer::new(TracingSink); // through `tracing`
tracer
    .step("transfer")
    .actor("Teller", 1)
    .state("alice", alice)
    .state("bob", bob)
    .emit();
```

Emit the event after the step's last write and before releasing the lock that protects the state. Later, two events can swap: a correct run may fail, and a mistake may pass. Create one tracer per run and share it: two tracers give equal numbers, which `qedo verify` refuses.

With `tracing-subscriber`'s JSON formatter each event is one JSON line with a `qedo` field, which `qedo verify` finds among your other logs. Other sinks: `JsonLines` (any `Write`), `Memory` (tests), or implement `Sink`. Values are anything `serde` can serialize; `HashSet` and `BTreeSet` become arrays.

## Finding a race

`explore` runs calls that happen at the same time in every order, and checks each run against the model:

```rust
use qedo_trace::explore::{explore, Options, System};
use serde_json::json;

#[test]
fn no_race() {
    explore(
        "bank.qed",
        |tracer| {
            // Bank logs its steps with the tracer.
            System::new(Bank::new(tracer), |b| json!({"alice": b.alice(), "bob": b.bob()}))
                .call("Teller 1", |b| b.transfer(1))
                .call("Teller 2", |b| b.transfer(2))
        },
        &Options::default(),
    );
}
```

In the code, call `tracer.checkpoint(id)` where another thread may come in between, outside any lock. Between two checkpoints a call runs alone, so a race shows only if a checkpoint is where it happens. `explore` ignores the number, so any will do. With another tracer a checkpoint does nothing.

A call takes one step of the model if it returns `true`, `()` or `Ok(())`, and none if it returns `false` or an `Err`. For a call that takes several, return how many as a `usize`. For any other result, end with `.is_ok()` or `.is_some()`, and run async code with `block_on`. The function given to `System::new` returns every variable of the model. One that it leaves out is checked only where a step logs it.

The test fails with one order that breaks the model and the steps up to there. It also fails if it could not try the orders or trust the logs: a call that succeeded without logging its step, a checkpoint inside a lock, more than `max` orders (1000), no checkpoint at all. It does not check whether a call that was refused should have been allowed.

The code must do the same each time: it cannot depend on clocks, random numbers or anything that outlives one order, such as a `static`.

Calls that wait for each other, such as a sender and a receiver on a channel, cannot be explored, and threads that the code starts itself must not reach a checkpoint. Both fail the test with a message. A call must wait for the threads it starts: one that goes on after the calls returned may be missed.

Only one call runs at a time, so `explore` cannot find an atomic `Ordering` that is too weak, such as a `Relaxed` that should be `Release`. Test for those with a tool such as [`loom`](https://docs.rs/loom).

Remove `only` when the race is fixed. `cargo test -- --nocapture` shows how many orders ran and which calls were refused. `explore` needs the `qedo` command on the `PATH` or in `QEDO`.

## Running generated tests

```rust
use qedo_trace::testing::{self, Adapter, Step};

struct BankAdapter(Bank);
impl Adapter for BankAdapter {
    fn reset(&mut self, init: &Step) { /* put the code in init.state */ }
    fn run(&mut self, step: &Step) -> Result<(), String> { /* take the step, Err = refused */ }
    fn observe(&self) -> serde_json::Map<String, serde_json::Value> { /* variables by model name */ }
}

let file = testing::TestFile::parse(&std::fs::read_to_string("tests.json")?)?;
testing::run(&file, || BankAdapter(Bank::new())).assert_passed();
```

One command writes the cases and the adapter, then runs the tests ([how it works](../../skills/qedo/references/conformance.md#one-command-from-model-to-result)):

```sh
mkdir -p tests/generated
qedo tests --negative tests/bank.rs -o tests.json --bind tests/generated/bank.rs -- cargo test
```

A failure reads like `✗ test 1: step 3 (Teller[1] transfer): the code refused it: transfer refused`.

`examples/bank.rs` and `tests/bank.rs` check three bank implementations against `examples/bank.qed`: a correct one, one with a lost update (found by trace checking) and one with an off-by-one guard (found by the generated tests).
