# lucid-checker

The explicit-state model checker for Lucid.

```text
cargo run --release -p lucid-checker -- check model.lucid [more.lucid …]
```

`lucid check --json model.lucid` prints the same results as Lucid View JSON
(`src/json.rs`): the model's structure (variables, actors and their process
steps, channels with their senders and receivers, `view` hints), every result
with its trace, and the whole state graph of small models. The renderer in
`web/lucid-react` reads it.

`lucid verify model.lucid run.log …` checks runs of real code, logged as step
events (§8.5 of the spec), against the model; `--gap N` allows up to N unlogged
steps between events and `--json` writes the result as Lucid View JSON.
`lucid tests model.lucid [-o tests.json]` writes test cases that cover the
model's steps, states or transitions (`--cover`), capped by `--max`. Both live
in `src/conform/`.

Exit status: 0 when every property holds (or every run conforms) (an incomplete check says so in the
report), 1 when one fails or could not be checked, 2 for a model error.

## How it works

1. **Compile** (`compile/`): names are resolved and the model becomes a flat
   transition system (`ir.rs`). Each action, process, message handler and fault
   is a *unit* (the unit of fairness); its body is a small instruction program.
   Processes are split into atomic steps at `then` and at the end of each `loop`
   pass. Sweeps in `check` produce one model per combination of constants.
2. **Explore** (`explore.rs`, `exec.rs`, `eval.rs`): breadth-first search over
   states (vectors of values), so every counterexample is a shortest one.
   Invariants, `possible`, runtime errors and deadlock are decided during the
   search. The state graph is kept (compressed edges) for the later checks.
3. **Graph checks**: `always possible` with one backward search, `conserved`
   per edge, event patterns and scenarios with a product search.
4. **Liveness** (`live.rs`): the negated formula becomes a generalized Büchi
   automaton (GPVW tableau); the product with the state graph is searched for a
   fair strongly connected component (weak and strong fairness per unit), and
   the result is a lasso trace ("repeats forever").
5. **Report** (`report.rs`): plain-language results as in §8.4 of the spec.

## Not implemented yet

`enabled`, `sync` channels, `defer`, modules (`use`), symmetry reduction,
partial-order reduction, simulation, approximate memory, `may pause`. The
checker says so when a model asks for them instead of ignoring the request.

## Tests

| File | What it checks |
|---|---|
| `tests/golden.rs` | Full reports of the small feature models in `tests/cases/`, the 26 ported classics (`tests/expected/`) and the TLA+ mirrors (`tests/tlc/`). `UPDATE_GOLDEN=1` rewrites them; review the diff. |
| `tests/runtime.rs` | Every runtime error message, one tiny model each. |
| `tests/compile_errors.rs` | Model errors, one snippet each. |
| `tests/conform.rs` | Trace checking and test generation with the models in `tests/conform/`; generated tests of every example and classic are checked as logs and must conform. |
| `tests/cli.rs` | Exit codes and output of the `lucid` command. |
| `tests/json.rs` | Lucid View JSON of the examples, the classics and some feature cases, saved as the renderer's fixtures in `web/lucid-react/test/fixtures` (`UPDATE_GOLDEN=1` rewrites them). |
| `tests/tlc/cross_check.py` | Compares state counts and counterexample lengths with TLC: `python3 tests/tlc/cross_check.py tla2tools.jar target/release/lucid`. |

Coverage must stay at or above 95% of lines, and `cargo mutants -p lucid-checker`
must report no missed mutants.
