# Qedo for Rust

The crate `qedo-trace` connects a program in Rust with a [Qedo](https://huyz0.github.io/qedo/) model. It has three parts:

| You want to… | Use |
| --- | --- |
| compare what your program really did with the model | [`Tracer`](#logging-steps), and then `qedo verify` |
| find mistakes that show only when the timing is bad | [`explore`](#finding-a-race) |
| run the tests that Qedo writes from the model | [an adapter](#running-generated-tests), and `qedo tests` |

The examples are about a jar of cookies. If this is new to you, the lessons
[Generate tests](https://huyz0.github.io/qedo/docs/connect/generate-tests/) and [Check real runs from logs](https://huyz0.github.io/qedo/docs/connect/logs/) do all of it
step by step. [Checking real code](https://huyz0.github.io/qedo/docs/real-code/) explains the events, the options and the answers. They are the same in every language.

## Add it to your project

```sh
cargo add --dev --git https://github.com/huyz0/qedo qedo-trace
cargo add --dev serde_json
```

`--dev` is for tests. If your program itself writes events, leave it out. The tests also need the command `qedo` on your `PATH`, or its place in the environment variable `QEDO`.

## Logging steps

This jar writes an event each time when a kid takes a cookie:

```rust
let diary = Tracer::new(JsonLines::new(stdout()));
diary.init().state("cookies", 3).state("eaten", 0).emit();

// Inside of take, while the kid has the lock:
jar.cookies -= 1;
jar.eaten += 1;
self.diary.step("take").actor("Kid", kid).state("cookies", jar.cookies).state("eaten", jar.eaten).emit();

// When all kids are done:
diary.end().state("cookies", jar.cookies).state("eaten", jar.eaten).emit();
```

| Part | What it does |
| --- | --- |
| `Tracer::new(sink)` | makes a tracer, which writes the events and counts them |
| `init()`, `step("take")`, `end()` | begins an event: the start, a step with the name from the model, or the end |
| `actor("Kid", 1)` | says who did it, here `Kid[1]`. For `actor Kid in Names`, write the name. For an actor without copies, write `single("Grandma")`. |
| `state("cookies", 2)` | adds a value from after the step, with its name in the model |
| `emit()` | writes the event. Without it, nothing happens. |
| `with_run("monday")` | gives a tracer whose events carry the name of a run, if one log holds several |

**Write the event after the last change, and before you let go of the lock.** Later, two events can change places. Then Qedo
complains about a program that is right, or says yes to one that is wrong.

**Make one tracer for each run, and share it between all threads.** Two tracers would use the same numbers, and `qedo verify` refuses such a log.

Then compare the log with the model:

```sh
qedo verify cookie-jar.qed party.log
```

### Where the events go

A **sink** is the place where the tracer writes:

| Sink | Where the events go |
| --- | --- |
| `TracingSink` | into your normal log with `tracing`. Use the JSON formatter of `tracing-subscriber`. |
| `JsonLines::new(w)` | one line of JSON for each event, to anything that is `Write`, such as a file or the screen |
| `Memory::default()` | into memory, for a test. `lines()` returns them as a log. Share it with the tracer in an `Arc`. |
| a function of your own | to a closure that takes a `&Value`. It gets the event without the name `qedo`, so write `{"qedo": …}` around it. |

A value can be anything that `serde` can write. `HashSet` and `BTreeSet` fit a `set` in the model.

## Finding a race

A **race** is a mistake that shows only when the timing is bad. `explore` runs the calls in every order in which they can get in each
other's way, and compares each run with the model:

```rust title="tests/race.rs"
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
```

The checkpoint is a line in your own code, here in `take`. It marks a place where another thread may come in. The rest is the test. These are its parts:

| Part | What it is |
| --- | --- |
| `"cookie-jar.qed"` | the model |
| the function `new_party` | makes a new jar for each order, with the tracer that it gets |
| `System::new(jar, state)` | the jar, and a function that returns every variable of the model. If you leave one out, a mistake in it can stay hidden. |
| `.call("Kid 1", …)` | a call that happens at the same time as the others. The model needs a copy of the actor for each. |

Rules for the checkpoints:

- **Between two checkpoints, a call runs alone.** So a race shows only if a checkpoint stands where it happens. In this example, that is the start of `take`. If `take` lets go of the lock between reading and writing `cookies`, the test finds that only with a checkpoint between the two.
- Put one between reading a value and writing it, before taking a lock, and around something slow.
- Never put one inside of a lock.
- The number in it is only for you. With another tracer, a checkpoint does nothing.

Rules for the code:

- It must do the same each time. So it cannot depend on the clock, on random numbers, or on anything that is left over from the order before, such as a `static`.
- A call says how many steps it took. `true`, `()` and `Ok(())` mean one, `false` and an `Err` mean none, and for several it returns a `usize`. For any other result, end with `.is_ok()` or `.is_some()`. Run `async` code with `block_on`.
- A call cannot wait for another call, such as for a message on a channel. Only one runs at a time, so it would wait for ever.
- Threads that a call starts must end before the call does, and must not come to a checkpoint.

### When it fails

A failure shows one order, such as `1,2,2,1`, and the steps up to the mistake. To run only this order again, write `Options { only: Some("1,2,2,1".into()), ..Options::default() }`.
Remove that when the race is gone.

The test also fails if it could not be sure: a call took a step without an event, a checkpoint stood inside of a lock,
no call came to a checkpoint, or there were more than 1000 orders. It does not find a call that got a no although the model allows
it. For that, use [generated tests](#running-generated-tests).

These are all options:

| Option | What it does |
| --- | --- |
| `only: Some("1,2,2,1".into())` | runs one order |
| `max: 5000` | allows more orders than 1000 |
| `sample: Some(200)` | tries 200 random orders instead of all, for tests with very many |
| `seed: 7` | chooses other random orders |
| `timeout: Duration::from_secs(60)` | how long a call may take between two checkpoints. Without it, 10 seconds. |
| `model: Some("Jar".into())` | chooses a model, if the file has several |

`cargo test -- --nocapture` shows how many orders ran, and which calls got a no.

`explore` runs one call at a time. So it cannot find an atomic `Ordering` that is too weak, such as a `Relaxed` that should be a `Release`.
For that, use a tool such as [`loom`](https://docs.rs/loom).

## Running generated tests

Qedo writes the tests into a file:

```sh
mkdir -p tests/generated
qedo tests --negative cookie-jar.qed -o tests/generated/tests.json
```

An **adapter** tells them how to use your code. [`qedo bind`](https://huyz0.github.io/qedo/docs/connect/bind/) can write it for you. This one is written by hand, in `tests/own_adapter.rs`:

```rust title="tests/own_adapter.rs"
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
```

| Part | What it does |
| --- | --- |
| `reset` | puts your code into the state in which the test starts |
| `run` in the adapter | lets your code take one step. It returns an `Err` if your code did not give the answer that the test wants. |
| `observe` | returns the values, with their names in the model. Values that you leave out are not compared. |
| `TestFile::load`, `run` | read the file, and run all tests |
| `assert_passed` | fails the test of Cargo with a list of all failures |

What a test gives to `run` is a step:

| Part of the step | What it holds |
| --- | --- |
| `step.step` | the name of the action, here `take` |
| `step.actor` | the name of the actor, here `Kid` |
| `step.id` | the number of the copy, or its name for `actor Kid in Names` |
| `step.arg("n")` | what stands in the parentheses of the action. A `take(n: 1..2)` has an `n`. |
| `step.state` | all values that the model has after this step |
| `step.refuse` | true if your code must say no here. These steps come from `--negative`. |
| `step.open` | true if the model allows several results here. Make your code take the one in the test. |
| `step.who()` | who it is, as the model writes it: `Kid[1]` |

Each test gets a new adapter, so that it starts with a new jar. The values in a step are those of `serde_json`.

If a step is `open` and your code takes another result, its test fails with `the model allows other outcomes here`, although the code may be right. For such code, [log the steps](#logging-steps) and let `qedo verify` compare.

The function `run_recorded` also writes the values of your code in each test into a log. A wrong yes or no is not in that log, only in the result of the test.

If a test fails, it names the step and the difference:

```text
step 1 (Kid[1] take): expected cookies = 2, the code has 3
```

### Everything in one command

This writes the tests and the adapter, and then runs them. [One command from model to result](https://huyz0.github.io/qedo/docs/real-code/#one-command-from-model-to-result) explains it.
You also need [one small test](https://huyz0.github.io/qedo/docs/connect/generate-tests/#run-them) that uses the new adapter.

```sh
mkdir -p tests/generated
qedo tests --negative cookie-jar.qed -o tests/generated/tests.json --bind tests/generated/binding.rs -- cargo test
```

## Examples

- [`examples/cookie-jar/rust`](../../examples/cookie-jar/rust) has the code on this page.
- [`examples/bank.rs`](examples/bank.rs) and [`tests/bank.rs`](tests/bank.rs) check a bank that is right, one with a race that a log shows, and one with a wrong comparison that the generated tests find.
