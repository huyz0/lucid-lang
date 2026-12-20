# Checking real code against a Lucid model

Two commands check that an implementation follows a model, in any language:

- `lucid verify model.lucid app.log [more.log …] [--gap N] [--json]`: trace checking. The code logs a small JSON event at each step it takes; `verify` checks every logged run is a run of the model. Finds bad interleavings under real concurrency. Exit 0 all runs conform, 1 one does not, 2 model or log error.
- `lucid tests model.lucid -o tests.json [--cover steps|states|transitions] [--max N]`: test generation. Writes paths through the model; an adapter in the code's test suite replays them and compares state. Finds missing behaviour and wrong results. Use both.

Both use the model's first sweep combination.

## Step events

A step event is a JSON object under the key `lucid` anywhere in a JSON log line. Other lines, and JSON without `lucid`, are skipped, so normal application logs work.

```json
{"level":"INFO","msg":"lucid step","lucid":{"init":true,"state":{"alice":30,"bob":0}}}
{"level":"INFO","msg":"lucid step","lucid":{"step":"transfer","actor":"Teller","id":1,"state":{"alice":20,"bob":10}}}
```

| Field | Meaning |
| --- | --- |
| `step` | action name (`transfer`), process step label (`start`, `write`, `line 12`), or handler (`on Reply` or `Reply`) |
| `actor`, `id` | the copy: `"actor": "Teller", "id": 1` is `Teller[1]` (`id` is the key for `actor A in S`); omit `id` for a single actor, omit both for a top-level action; `"actor": "Teller[1]"` also works |
| `state` | optional; variables right after the step, by trace names: `alice`, `Transfer[1].a`. In a copy's event a bare non-global name is that copy's variable. Any subset; the rest is inferred |
| `init` | `true` for an event giving the initial state instead of a step |
| `run` | optional; separates independent runs in one log (one per test or request) |
| `seq` | optional number; if every event of a run has one, events are ordered by it (merge logs from several threads or machines) |

The `lucid` value may also be a string holding that JSON (flat-string loggers; OTLP `{"key":"lucid","value":{"stringValue":"…"}}` is recognised).

Values: numbers, `true`/`false`, `null` for `none`, `"Idle"` for an enum or field-less variant, `{"Send": {"to": 2}}` for a variant with fields, `"Client[2]"` for a copy, objects for records, arrays for lists, tuples and sets (any order), objects for maps (`{"1": true}`) or `[key, value]` pair arrays.

Where to log: right after the code commits the change that the model's step makes (after the lock is released or the transaction commits), with the values it just wrote. Name model steps after the code's operations so mapping is obvious.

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

Other reasons: unknown actor, copy or step; the step is not allowed there (guard false, or the process is at another step; the possible steps are listed); a value outside its type. Invariants without temporal operators are checked along the way. Message loss, duplication, ignored messages and clock ticks may happen unlogged between events; `--gap N` also allows up to N unlogged steps of any kind, for code that logs only some steps. A run that stops early still conforms: `verify` checks safety only.

## Generated tests

```json
{"lucid_tests":1,"model":"Bank","cover":"steps","types":{"alice":"int","bob":"int"},
 "tests":[{"name":"test 1","steps":[
   {"init":true,"state":{"alice":30,"bob":0}},
   {"step":"transfer","actor":"Teller","id":1,"state":{"alice":20,"bob":10}}]}]}
```

`--cover transitions` (default) reaches every step from every reachable state; `states` every state; `steps` every step of every copy (fewest tests). `--max` caps tests (default 1000). Each `state` is the whole state after the step, without process positions and locals. A step with `"open": true` has several possible outcomes in the model; make the code take the one in the test, or record that run and use `verify`.

An adapter has three operations: `reset(initial step)` puts the code in the initial state, `run(step)` makes the code take the step (fail or throw if the code refuses it), `observe()` returns variables by model name. Variables not observed are not compared.

## Libraries

Each writes events through the host's own logger and runs generated tests. They live in the lucid-lang repo and are not on package registries yet: depend on the repo (git or path dependency).

| Language | Where | Log a step | Run tests |
| --- | --- | --- | --- |
| Rust | `crates/lucid-trace` | `Tracer::new(TracingSink).step("transfer").actor("Teller", 1).state("alice", a).emit()` | `testing::run(&TestFile::parse(&json)?, \|\| Adapter…).assert_passed()`; trait `Adapter { reset, run -> Result<(), String>, observe }` |
| Go | `libs/go`, `import lucid "github.com/huyz0/lucid-lang/libs/go"` | `lucid.NewTracer(lucid.SlogSink{Logger: l}).Step("transfer").Actor("Teller", 1).Set("alice", a).Emit()`; `lucid.SetOf(…)` for sets | `lucid.ForEach(t, file, func() lucid.Adapter {…}, lucid.Options{})` after `lucid.LoadTests("tests.json")` |
| Java/Kotlin | `libs/jvm` (`io.github.huyz0.lucid`, Java 17) | `Tracer(Sinks.slf4j(logger)).step("transfer").actor("Teller", 1).set("alice", a).emit()` | `LucidTests.dynamicTests(TestFile.load(path)) { Adapter… }` in a JUnit 5 `@TestFactory`; `Runner.run` for others |
| TypeScript | `web/lucid-trace` (`@lucid-lang/trace`) | `new Tracer(sinks.pino(logger)).step("transfer").actor("Teller", 1).set("alice", a).emit()`; sinks `pino`, `winston`, `consoleJson`, `otel`, `jsonLines`, `memory` | `forEachTest(parseTests(json), () => new Adapter(), it)` (vitest or jest); `runTests` returns a report |

Other Rust sinks: `JsonLines`, `Memory`. Go: `NewJSONLines(w)`, `Memory`, `SinkFunc`. JVM: `Sinks.jsonLines(out)`, `Sinks.memory()`. With a JSON log formatter (tracing-subscriber JSON, slog JSONHandler, logstash encoder, pino) each event lands as one line `verify` can read.

Each library has a bank example (`examples/bank.lucid` in the repo): a correct implementation, one with a lost update that `verify` catches, and one with an off-by-one guard that generated tests catch.
