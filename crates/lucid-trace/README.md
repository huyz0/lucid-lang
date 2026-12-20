# lucid-trace (Rust)

Check real Rust code against a Lucid model, both ways the spec describes in §8.5:

- **Trace checking.** Log a step event wherever the code takes a step the model has. Events go through your normal logger, then `lucid verify model.lucid app.log` checks every logged run.
- **Generated tests.** `lucid tests model.lucid -o tests.json` writes test cases. `testing::run` drives your code through them with an `Adapter` and reports the first difference in each.

## Logging steps

```rust
use lucid_trace::{Tracer, TracingSink};

let tracer = Tracer::new(TracingSink); // through `tracing`
tracer
    .step("transfer")
    .actor("Teller", 1)
    .state("alice", alice)
    .state("bob", bob)
    .emit();
```

With `tracing-subscriber`'s JSON formatter each event is one JSON line with a `lucid` field, which `lucid verify` finds among your other logs. Other sinks: `JsonLines` (any `Write`), `Memory` (tests), or implement `Sink`. Values are anything `serde` can serialize; `HashSet` and `BTreeSet` become arrays.

## Running generated tests

```rust
use lucid_trace::testing::{self, Adapter, Step};

struct BankAdapter(Bank);
impl Adapter for BankAdapter {
    fn reset(&mut self, init: &Step) { /* put the code in init.state */ }
    fn run(&mut self, step: &Step) -> Result<(), String> { /* take the step, Err = refused */ }
    fn observe(&self) -> serde_json::Map<String, serde_json::Value> { /* variables by model name */ }
}

let file = testing::TestFile::parse(&std::fs::read_to_string("tests.json")?)?;
testing::run(&file, || BankAdapter(Bank::new())).assert_passed();
```

A failure reads like `✗ test 1: step 3 (Teller[1] transfer): the code refused it: transfer refused`.

`examples/bank.rs` and `tests/bank.rs` check three bank implementations against `examples/bank.lucid`: a correct one, one with a lost update (found by trace checking) and one with an off-by-one guard (found by the generated tests).
