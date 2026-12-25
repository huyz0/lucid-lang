# Checking real code against a Qedo model

Two commands check that an implementation follows a model, in any language:

- `qedo verify model.qed app.log [more.log …] [--gap N | --complete] [--json]`: trace checking. The code logs a small JSON event at each step it takes; `verify` checks every logged run is a run of the model. Finds bad interleavings under real concurrency. Exit 0 all runs conform, 1 one does not, 2 model or log error.
- `qedo tests model.qed -o tests.json [--cover steps|states|transitions] [--max N] [--bind FILE] [--check] [-- COMMAND]`: test generation. Writes paths through the model; an adapter in the code's test suite replays them and compares state. Finds missing behaviour and wrong results. Use both.

Both use the model's first sweep combination.

## Step events

A step event is a JSON object under the key `qedo` anywhere in a JSON log line. Other text, also before the JSON as in `12:00 [main] INFO {…}`, and JSON without `qedo` are skipped, so normal application logs work. An event in a record that is not valid JSON (`NaN` from Python, a line that was cut off) is skipped, with a note that names the line if the key `"qedo":` is there with the start of the object.

```json
{"level":"INFO","msg":"qedo step","qedo":{"init":true,"state":{"alice":30,"bob":0}}}
{"level":"INFO","msg":"qedo step","qedo":{"step":"transfer","actor":"Teller","id":1,"state":{"alice":20,"bob":10}}}
```

| Field | Meaning |
| --- | --- |
| `step` | action name (`transfer`), process step label (`start`, `write`, `line 12`), or handler (`on Reply` or `Reply`) |
| `actor`, `id` | the copy: `"actor": "Teller", "id": 1` is `Teller[1]` (`id` is the key for `actor A in S`); omit `id` for a single actor, omit both for a top-level action; `"actor": "Teller[1]"` also works |
| `state` | optional; variables right after the step, by trace names: `alice`, `Transfer[1].a`. In a copy's event a bare non-global name is that copy's variable. Any subset; the rest is inferred |
| `init` | `true` for an event giving the initial state instead of a step |
| `end` | `true` for the last event of a run, with the final `state` instead of a step: log it when all threads are done |
| `run` | optional; separates independent runs in one log (one per test or request) |
| `seq` | optional number; if the steps of a run have one, they are ordered by it, so lines may be out of order. The numbers must be shared by the whole run: a tracer counts only its own events |

The `qedo` value may also be a string holding that JSON (flat-string loggers; OTLP `{"key":"qedo","value":{"stringValue":"…"}}` is recognised).

Values: numbers, `true`/`false`, `null` for `none`, `"Idle"` for an enum or field-less variant, `{"Send": {"to": 2}}` for a variant with fields, `"Client[2]"` for a copy, objects for records, arrays for lists, tuples and sets (any order), objects for maps (`{"1": true}`) or `[key, value]` pair arrays.

Name model steps after the code's operations so mapping is obvious.

### When to log

Log a step after its last write and **before releasing the lock** that protects the state, with the values just written. In code without locks (one thread, `async`), log before the next `await` or yield. The libraries number an event (`seq`) when it is emitted, and `verify` sorts by that number, so an event emitted after the release can get its number too late, when another thread's step already has one. Then:

- a correct run can fail: the log has the second transfer first;
- a mistake can pass: code that entered before the door was unlocked conforms if the two events swap;
- values read after the release may be another thread's.

If the step sends a message, emit the event before the send: the receiver does not wait for your lock and may log its step first. If the send can fail, let the receiver take the same lock, and emit after the send.

Create one tracer per run and share it between all threads. Then the lines may reach the log in any order. Each tracer counts from 0, so events that two tracers or processes write for the same run get equal numbers. `verify` refuses such a log (exit 2), and one in which only some steps have a `seq`, because it cannot know the order. An `init` event may go without: it comes before the numbered steps. So may an `end` event: it comes after them. If no step has a `seq`, the order in the file counts, and with several files the order in which you give them.

A database transaction can still fail when it commits, so log it after the commit, but take its number inside. As the last statement before the commit, raise one counter row that the whole run shares, and log its value as `seq`. The row stays locked until the commit, so the numbers follow the order of the commits. A database sequence (`nextval`, auto-increment) or a version per row does not. Leave `seq` out of the `init` and `end` events, or for `--complete` give them the counter's value before the first and one more than the last. The libraries number events themselves, so write these events by hand. Use this in tests, not in production: transactions wait for each other on the counter, or fail and must be retried under stricter isolation, and a crash after the commit loses the event.

## Reading `verify` results

It tracks every model state consistent with the events so far. A failing run names the first event no model step explains:

```
Bank: 1 run checked, 1 failed
  ✗ the run does not conform at run.log line 4: Teller[2] transfer
    How the model explains the run up to there:
    0. initial state: alice = 30, bob = 0
    1. Teller[1].transfer: alice = 20, bob = 10
    then the log has Teller[2] transfer, but after this step the model has alice = 10, the log has 20
```

Other reasons: unknown actor, copy or step; the step is not allowed there (guard false, or the process is at another step; the possible steps are listed); a value outside its type. Invariants without temporal operators are checked along the way. Message loss, duplication, ignored messages and clock ticks may happen unlogged between events; `--gap N` also allows up to N unlogged steps of any kind, for code that logs only some steps.

A log can miss a step because the code has no event there, or because a line was lost. Three things help:

- Log the values with the step. If a step was logged without any of the shared variables (those outside an actor) that it changes, a note says so: two threads that overwrote each other's work look the same as two that did not. Ignore it for a step that only takes or releases a lock: a second owner fails anyway, because the model does not allow it.
- End each run with an `end` event that holds the final state, read from the code when all threads are done. A missing step then often shows, because the logged steps do not lead to that state. Not always: a step that changed nothing, or overwrote another's work, leaves the state that the log explains.
- `--complete` fails a run (exit 1) unless it starts with an `init` event, finishes with an `end` event, and every event has a `seq` with no number left out. This finds lost lines, not steps without an event in the code, nor a run that is missing entirely. It also refuses a log with an event that it cannot read (exit 2). Without the flag, both are only a note.

A run that stops early still conforms: `verify` checks safety only.

## Finding a race

A log only shows the order that happened. To look for a race, run the same calls in every order. One call does it. In Go, Rust, Kotlin or Java, and TypeScript:

```go
qedo.Explore(t, "bank.qed", func(tr *qedo.Tracer) qedo.System {
	b := NewBank(tr) // logs its steps with tr
	return qedo.System{
		Calls: []qedo.Call{
			qedo.OneStep("Teller 1", func() bool { return b.Transfer(1) }),
			qedo.OneStep("Teller 2", func() bool { return b.Transfer(2) }),
		},
		State: func() map[string]any {
			return map[string]any{"alice": b.Alice(), "bob": b.Bob()}
		},
	}
}, qedo.ExploreOptions{})
```

```rust
explore("bank.qed", |tracer| {
    // Bank logs its steps with the tracer.
    System::new(Bank::new(tracer), |b| json!({"alice": b.alice(), "bob": b.bob()}))
        .call("Teller 1", |b| b.transfer(1))
        .call("Teller 2", |b| b.transfer(2))
}, &Options::default());
```

```kotlin
Explore.explore("bank.qed") { tracer ->
    val bank = Bank(tracer) // logs its steps with the tracer
    Explore.Calls { mapOf("alice" to bank.alice, "bob" to bank.bob) }
        .call("Teller 1") { bank.transfer(1) }
        .call("Teller 2") { bank.transfer(2) }
}
```

```ts
// import { explore } from "@qedo/trace/explore"
await explore("bank.qed", (tracer) => {
  const bank = new Bank(tracer); // logs its steps with the tracer
  return {
    calls: { "Teller 1": () => bank.transfer(1), "Teller 2": () => bank.transfer(2) },
    state: () => ({ alice: bank.alice, bob: bank.bob }),
  };
});
```

1. Log each step as above, with the tracer that the function gets.
2. Call `tr.Checkpoint(id)` (`tracer.checkpoint(id)` in the others, with `await` in TypeScript) in the code where another thread may come in between: between a read and the write that relies on it, before taking a lock, around a slow call. Never inside a lock. The number does not matter here. With another tracer a checkpoint does nothing.
3. A call returns `true` if it took its step and `false` if the code refused. In Rust, `Ok(())` and an `Err` say the same. If a call takes several steps, it returns how many: write `qedo.Call{Name: "…", Run: …}` in Go, return a `usize` in Rust, use `steps` for `call` in Kotlin and Java, and return a number in TypeScript.
4. The state holds every variable of the model from the code. One that it leaves out is checked only where a step logs it, so a lost update could look right.

The model needs a copy of the actor for every call. If it checks several sizes, the first one counts: with `check: N in 1..3` only one teller is allowed.

Only one call runs at a time, up to its next checkpoint, so every order can be repeated (`Only: "1,2,2,1"`, `only: Some("1,2,2,1".into())` in Rust, `only("1,2,2,1")` in Kotlin and Java, `{ only: "1,2,2,1" }` in TypeScript). The test fails with the simplest order that does not follow the model:

```
explore: 4 of 6 orders fail.
In the order 1,2,2,1, where each number is a call that runs up to its next checkpoint or its end:
  1 is Teller 1
  2 is Teller 2
Bank: 1 run checked, 1 failed
  ✗ run "1,2,2,1" does not conform at the log line 3: Teller[1] transfer
    How the model explains the run up to there:
    0. initial state: alice = 30, bob = 0
    1. Teller[2].transfer: alice = 20, bob = 10
    then the log has Teller[1] transfer, but after this step the model has alice = 10, the log has 20; the model has bob = 20, the log has 10
```

It also fails when it could not try the orders or trust the logs: a call succeeded without logging its step, no call reached a checkpoint, the code refused every call, or there are more than `Max` orders (1000; `Sample: 200` tries random ones instead). A pass covers these calls and these checkpoints only. A race in code between two checkpoints does not show, and neither does a call that was refused although the model allows it.

The code must do the same each time: it cannot depend on clocks, random numbers or anything that outlives one order, such as a global variable.

Calls that wait for each other, such as a sender and a receiver on a channel, cannot be explored: one of them never gets to run. Threads that the code starts itself must not reach a checkpoint, because only the calls are put in order. The test fails with a message in both cases. A call must wait for the threads it starts: one that goes on after the calls returned may be missed. In TypeScript, the test must `await` the `explore` call, or it passes before the orders ran. A call must await all that it starts, and parts of it that run at the same time (`Promise.all`) must not reach a checkpoint.

Only one call runs at a time, so this cannot find data races, such as two threads that write a map without a lock. For those, also run the calls at the same time in a normal test with `go test -race`. In Rust, the compiler refuses them outside `unsafe`, but not an atomic `Ordering` that is too weak. For that, use a tool such as `loom`, and `jcstress` on the JVM.

Remove `Only` when the race is fixed. `go test -v`, `cargo test -- --nocapture` and `gradle test -i` show how many orders ran and which calls were refused. Jest shows it always, and `vitest run --reporter=default` does (without the option, Vitest hides it from coding agents). Go repeats an old pass (`cached`) if it sees no change: after a new `qedo`, or a change to a model outside the Go module or to one that your model imports, run `go test -count=1`. For Gradle a model is also outside unless it is an input of the `test` task, and the command is `gradle test --rerun` ([how](https://github.com/huyz0/qedo/blob/main/libs/jvm/README.md#finding-a-race)).

`qedo schedules` lists orders, and `Replay` or `replay` in the libraries runs one of them without checking it ([how](https://github.com/huyz0/qedo/blob/main/design/implementation-bindings.md#phase-6--controlled-concurrency-exploration)). You need them only to build something of your own.

## Generated tests

```json
{"qedo_tests":1,"model":"Bank","cover":"steps","id":"2b411dbc9bd04079",
 "types":{"alice":"int","bob":"int"},
 "tests":[{"name":"test 1","steps":[
   {"init":true,"state":{"alice":30,"bob":0}},
   {"step":"transfer","actor":"Teller","id":1,"state":{"alice":20,"bob":10}}]}]}
```

`--cover transitions` (default) reaches every step from every reachable state; `states` every state; `steps` every step of every copy (fewest tests). `--max` caps tests (default 1000). `--negative` also tries each refused step in each state (`"refuse":true`): the code must refuse it and keep its state. The adapter of `qedo bind` takes `false`, an `error` (Go), `Err` or `None` (Rust) and, for methods that are not declared to return true or false, an exception as a refusal; [all results](https://github.com/huyz0/qedo/blob/main/design/bindings.md#refusals).

An action with parameters, as in `action take(n: 1..2):`, becomes one step for each set of arguments, and its steps carry them: `{"step":"take","args":{"n":2},"state":{…}}`. `transitions`, `steps` and `--negative` use every set of arguments, so keep the types of parameters small. Each `state` is the whole state after the step, without process positions and locals. A step with `"open": true` has several possible outcomes in the model, for example after a `pick`; make the code take the one in the test, or record that run and use `verify`.

`id` is a hash of the rest of the file. It changes when the tests do.

An adapter has three operations: `reset(initial step)` puts the code in the initial state, `run(step)` makes the code take the step (fail or throw if the code refuses it), `observe()` returns variables by model name. Variables not observed are not compared. A set can have any order, but a value that it has twice fails the test. Go and TypeScript refuse tests with whole numbers beyond 2^53 - 1, which they cannot hold exactly: use smaller numbers in the model. Read an argument with `step.arg("n")` (Go: `step.Arg("n")`, TypeScript: `arg(step, "n")`), which fails if the test file is older than the parameter.

## One command from model to result

`qedo tests` can also write the adapter and run the project's own tests:

```sh
qedo tests --negative jar.qed -o tests.json --bind binding_test.go -- go test ./...
```

1. `-o` writes the cases. `--negative` also tries each action where the model does not allow it, and wants the code to refuse.
2. `--bind` writes the adapter, as `qedo bind` does. It takes the same inputs: a model with `@bind` or `@location`, `--attach file.yaml`, or `model.qed source.go` for a source file with `// @qedo.` comments. The adapter calls the bound methods and [reads the variables](https://github.com/huyz0/qedo/blob/main/design/bindings.md#state) from fields or getters of the same names. Leave it out if you wrote the adapter by hand.
3. What follows `--` runs as it is, without a shell. Only this part differs between languages.

Exit 0: the command succeeded and every generated test passed in it. The last line counts them: `6 of 6 tests in tests.json ran and passed`. If the model sweeps constants, only their first combination was tested. If a bound such as `max depth` cut the model short, only the explored part was, and a note says so. 1: the command failed, or `--check` found a missing or old file. 2: there is no answer, because of a mistake in the model, a method that `--bind` cannot find, a command that does not start, a `--max` that leaves cases out, or generated tests that did not run.

The tests compare the code with the model. Whether the model itself keeps its rules is for `qedo check` to say, so run that first.

One small test, written once, joins the two files. `Jar` is the code to test, and `CookiesBinding` comes from the adapter:

```go
func TestJarFollowsTheModel(t *testing.T) {
	file, err := qedo.LoadTests("tests.json")
	if err != nil {
		t.Fatal(err)
	}
	qedo.ForEach(t, file, func() qedo.Adapter { return CookiesBinding{&Jar{}} }, qedo.Options{})
}
```

### When tests did not run

A test command can succeed without running the generated tests. Then `qedo tests` exits 2 and says how many it missed:

```
go succeeded, but 6 of 6 tests in tests.json did not run or did not pass: test 1, test 2, test 3, ...
does the command run a test that loads this file, with a current Qedo library, where it can see the variable QEDO_RECEIPT?
```

- Select the test that loads the cases, or run all tests.
- Load the file that `-o` names, not an older copy. Cases made with other options, such as without `--negative`, are other tests.
- Gradle does not repeat tests that passed: write `--rerun` directly after the test task, as in `./gradlew test --rerun`. If the project uses the configuration cache, add `--no-configuration-cache`: the cache can keep the variable of an earlier run.
- Update the library that runs the tests to the same version as `qedo`. TypeScript also needs Node 20.16, 22.3 or newer.
- The tests must see the variable `QEDO_RECEIPT` and write to the file it names. If they run in a container or on another machine, run `qedo` there too. Tests in a browser cannot do this, so there use `qedo tests -o` and run them yourself.

A test counts when it passes once. So if your suite also runs the cases on code that is wrong on purpose, select the test of the real code.

The libraries do this through a file. `qedo tests` names an empty file in the variable `QEDO_RECEIPT`, and after each passed test they add one line to it: the `id` of the tests file, a tab, the name of the test. A runner of your own can do the same. Without the variable, or if the file does not exist, do nothing.

### In CI

Commit both files and add `--check` before `--`. If the model has changed and a file has not, the command exits 1 and names the file. Otherwise the tests run. Exclude both files from formatters. `qedo tests` and `qedo bind` replace only files that they generated, so they never overwrite your own.

The complete example is `libs/go/examples/jar` in the qedo repo.

## Libraries

Each writes events through the host's own logger and runs generated tests. They live in the qedo repo and are not on package registries yet: depend on the repo (git or path dependency).

| Language | Where | Log a step | Run tests |
| --- | --- | --- | --- |
| Rust | `crates/qedo-trace` | `Tracer::new(TracingSink).step("transfer").actor("Teller", 1).state("alice", a).emit()` | `testing::run(&TestFile::parse(&json)?, \|\| Adapter…).assert_passed()`; trait `Adapter { reset, run -> Result<(), String>, observe }` |
| Go | `libs/go`, `import qedo "github.com/huyz0/qedo/libs/go"` | `qedo.NewTracer(qedo.SlogSink{Logger: l}).Step("transfer").Actor("Teller", 1).Set("alice", a).Emit()`; `qedo.SetOf(…)` for sets | `qedo.ForEach(t, file, func() qedo.Adapter {…}, qedo.Options{})` after `qedo.LoadTests("tests.json")` |
| Java/Kotlin | `libs/jvm` (`io.github.huyz0.qedo`, Java 17) | `Tracer(Sinks.slf4j(logger)).step("transfer").actor("Teller", 1).set("alice", a).emit()` | `QedoTests.dynamicTests(TestFile.load(path)) { Adapter… }` in a JUnit 5 `@TestFactory`; `Runner.run` for others |
| TypeScript | `web/qedo-trace` (`@qedo/trace`) | `new Tracer(sinks.pino(logger)).step("transfer").actor("Teller", 1).set("alice", a).emit()`; sinks `pino`, `winston`, `consoleJson`, `otel`, `jsonLines`, `memory` | `forEachTest(parseTests(json), () => new Adapter(), it)` (vitest or jest); `runTests` returns a report |

In the same way, `init()` starts the event with the initial state and `end()` the one with the final state (`Init()` and `End()` in Go).

Other Rust sinks: `JsonLines`, `Memory`. Go: `NewJSONLines(w)`, `Memory`, `SinkFunc`. JVM: `Sinks.jsonLines(out)`, `Sinks.memory()`. With a JSON log formatter (tracing-subscriber JSON, slog JSONHandler, logstash encoder, pino) each event lands as one line `verify` can read.

Each library has a bank example (`examples/bank.qed` in the repo): a correct implementation, one with a lost update that `verify` catches, and one with an off-by-one guard that generated tests catch.
