# qedo-checker

The explicit-state model checker for Qedo.

```text
cargo run --release -p qedo-checker -- check model.qed [more.qed …]
```

`qedo check --json model.qed` prints the same results as Qedo View JSON
(`src/json.rs`): the model's structure (variables, actors and their process
steps, channels with their senders and receivers, `view` hints), every result
with its trace, and the whole state graph of small models. The renderer in
`web/qedo-react` reads it.

`qedo verify model.qed run.log …` checks runs of real code, logged as step
events (§8.5 of the spec), against the model; `--gap N` allows up to N unlogged
steps between events, `--complete` fails runs that may lack events, and `--json`
writes the result as Qedo View JSON.
`qedo tests model.qed [-o tests.json]` writes test cases that cover the
model's steps, states or transitions (`--cover`), capped by `--max`. With `--bind FILE` it
also writes the adapter, and `-- COMMAND` runs the project's own tests and checks
that every generated test passed in them. Both live in `src/conform/`.

Options of `qedo check`:

| Option | Effect |
|---|---|
| `--workers N` | threads (default: every core); results are the same for any number |
| `--progress` | progress lines on standard error every 5 s (on by default in a terminal) |
| `--time-limit T` | stop exploring after `90s`, `10m` or `2h`; the report says it is incomplete |
| `--max-states N`, `--max-depth N` | override the model's `max states` and `max depth` |
| `--simulate [--runs N] [--seed N]` | random runs instead of every state (`engine simulate`) |
| `--no-symmetry` | turn symmetry reduction off (`symmetry off`) |
| `--skip-orders` | skip orders of steps that cannot matter (`skip orders on`) |
| `--disk DIR` | keep explored states and steps in files in `DIR` instead of memory, and write a checkpoint to `DIR/checkpoint.bin` at the start, every 10 minutes (`--checkpoint-every T`) and when `--time-limit` stops the search (Unix only) |
| `--disk DIR --resume` | continue from the checkpoint in `DIR`; refused if the model, its settings or the files changed. In a sweep, a model that ended starts from its last checkpoint, and one that the earlier run did not reach starts from the beginning |

Exit status: 0 when every property holds (or every run conforms) (an incomplete check says so in the
report), 1 when one fails or could not be checked, 2 for a model error.

## How it works

1. **Compile** (`compile/`): names are resolved and the model becomes a flat
   transition system (`ir.rs`). Each action, process, message handler and fault
   is a *unit* (the unit of fairness); its body is a small instruction program.
   Processes are split into atomic steps at `then` and at the end of each `loop`
   pass. Sweeps in `check` produce one model per combination of constants.
2. **Explore** (`explore.rs`, `exec.rs`, `eval.rs`): breadth-first search over
   states (vectors of values), so a counterexample to a rule about states or
   steps is a shortest one, unless the check is cut short or skips orders.
   States are expanded in batches on all workers and merged in state order, so
   numbering and results do not depend on the number of threads. Invariants,
   `possible`, runtime errors and deadlock are decided during the search, as
   are the state conditions later checks need. The steps between states are
   stored only when a later check follows them: temporal rules, `always
   possible`, event patterns, scenarios, and `conserved` when runs start with
   different values. Otherwise each state costs its encoding, 16 bytes for its
   place and the step that found it, and 11 to 21 bytes in the hash table.
   - **Storage** (`store.rs`): each state is encoded to compact bytes in a
     segmented arena and found through an open-addressing hash table split
     into 64 shards by hash; a successor reuses the bytes of the slots it did
     not change. `ignore x`
     encodes `x` after the state's identity, so it is kept but not compared.
   - **Speed**: a step records only the slots it writes (`exec.rs`), so trying
     a step copies nothing and its successor is encoded by copying the
     parent's stored bytes in runs; sets and maps are flat sorted arrays
     (`sorted.rs`); states, frames and change lists reuse per-thread buffers;
     runs of 32 states share their result buffers; table entries are
     prefetched ahead of their lookups.
   - **On disk** (`disk.rs`, `column.rs`, `checkpoint.rs`): with `--disk`,
     states go to `states.bin` a segment at a time, and the lists with an
     entry per state or step to files of their own, a million entries at a
     time. The files are mapped back read-only. Comparisons and expansion read
     the bytes as before, and the system keeps in memory only what fits.
     The hash table stays in memory (11 to 21 bytes per state), as do the
     newest entries, a byte per state when steps are stored, a bit per state
     for each condition of `always possible` and temporal rules, and what
     later checks build, such as the search behind a temporal rule. Mapped pages count as memory of the process in tools such
     as `top`, but the system takes them back when it needs them. If writing
     fails, what is not written yet stays in memory and the report says so.
     A checkpoint is taken between batches: the states and the
     graph (what is on disk by place and hash, the rest in full),
     where each invariant or `possible` was settled (replayed on resume to
     rebuild its trace), the state conditions and counts. It ends with a
     checksum, is written to a new file and renamed into place, and is tied
     to a hash of the source, the model's place in a sweep and its
     settings. A resumed run reports exactly what an uninterrupted one does.
   - **Many cores**: workers also look up each step's kind, so the merge
     does not. A batch's new states are entered in the table by all threads
     at once, one shard each, under provisional numbers; the merge then
     numbers them in order (as one thread would) and the threads rewrite
     their entries. Only the bookkeeping of edges stays serial.
   - **Skipping orders** (`reduce.rs`, with `skip orders on`): partial-order
     reduction with stubborn sets. What each step may touch is worked out from
     the compiled model. In a state, only the steps of a few units are
     followed if no other unit can get in their way, no rule looks at what
     they change, and one of them leads to a state not expanded yet. Off when
     a rule follows steps or a monitor watches them (the report says why).
   - **Symmetry** (`symmetry.rs`): copies of an actor that nothing tells apart
     (no `A[i]`, `.id`, ordering on copies, asymmetric initial state) are
     interchangeable; each state is stored in a canonical arrangement. Not used
     with liveness or event-pattern properties. Traces are replayed into real
     runs.
   - **Simulation** (`engine simulate`): random runs, computed in parallel and
     merged in run order; every visited state is fully expanded, so failures
     are real, but a pass is not a proof.
3. **Graph checks**: `always possible` with one backward search, `conserved`
   per step (or per state, when the steps are not stored), event patterns and scenarios with a product search.
4. **Liveness** (`live.rs`): the negated formula becomes a generalized Büchi
   automaton (GPVW tableau); the product with the state graph is searched for a
   fair strongly connected component (weak and strong fairness per unit; the
   product's edges are one flat array), and
   the result is a lasso trace ("repeats forever").
5. **Report** (`report.rs`): plain-language results as in §8.4 of the spec.

## Not implemented yet

`sync` channels, `defer`, symmetry for liveness and for sets of
named values, rotational symmetry, skipping orders of steps for rules that
follow steps, simulation strategies other than `random`, and approximate
memory. The checker says so when a model asks for them instead of ignoring the
request.

## Tests

| File | What it checks |
|---|---|
| `tests/golden.rs` | Full reports of the small feature models in `tests/cases/`, the 26 ported classics (`tests/expected/`) and the TLA+ mirrors and ports (`tests/tlc/`). `UPDATE_GOLDEN=1` rewrites them; review the diff. |
| `tests/runtime.rs` | Every runtime error message, one tiny model each. |
| `tests/compile_errors.rs` | Model errors, one snippet each. |
| `tests/conform.rs` | Trace checking and test generation with the models in `tests/conform/`; generated tests of every example and classic are checked as logs and must conform. |
| `tests/symmetry.rs` | Symmetry reduction keeps one state per class, keeps verdicts, replays real traces, and stays off where copies are told apart. |
| `tests/reduce.rs` | Skipping orders of steps keeps every verdict, in chosen and in random models, and looks at the expected number of states. |
| `tests/visit.rs` | The expression walker behind `ignore` warnings. |
| `tests/cli.rs` | Exit codes and output of the `qedo` command. |
| `tests/json.rs` | Qedo View JSON of the examples, the classics and some feature cases, saved as the renderer's fixtures in `web/qedo-react/test/fixtures` (`UPDATE_GOLDEN=1` rewrites them). |
| `tests/suggest.rs` | Helper rules that `src/suggest/` finds make a proof possible, with the real solver. |
| `tests/benchmarks.rs` | `qedo induct` proves the main rule of five of the models in `bench/models/`, one with `--suggest` and one with rules that it found before (`bench/helpers/`). |
| `bench/bench.py` | Times and peak memory of larger models in `bench/models/` (not run in CI). |
| `tests/tlc/cross_check.py` | Compares state counts and counterexample lengths with TLC: `python3 tests/tlc/cross_check.py tla2tools.jar target/release/qedo`. |
| `tests/tlc/cross_check_examples.py` | Compares the 29 models in `tests/tlc/examples`, ported from the [official TLA+ examples](https://github.com/tlaplus/Examples), with the originals. It takes the `specifications` folder of that repository as a third argument. |

Coverage must stay at or above 95% of lines, and `cargo mutants -p qedo-checker`
must report no missed mutants.
