# Checking Qedo models

## Commands

| Command | Does | Exit |
| --- | --- | --- |
| `qedo check a.qed [b.qed …]` | checks each model, prints results | 0 all hold, 1 a property fails or the model cannot start, 2 a mistake in the model or the command, 3 nothing failed but `max states` or the time limit stopped the check, or a `possible` goal was not found in the part that was explored |
| `qedo check --json a.qed` | the same as Qedo View JSON (one file) | same |
| `qedo patterns [name]` | lists the built-in models for `refines`, or prints one | 0, 2 unknown name |
| `qedo library [name]` | lists the built-in modules for `use`, or prints one | 0, 2 unknown name |
| `qedo induct a.qed` | proves rules for every value of the swept constants (needs `z3`) | 0 all proved, 1 an initial state breaks a rule, 2 not proved |
| `qedo induct --suggest a.qed` | the same, and looks for helper rules that a proof needs (up to 10 minutes) | as above, and 1 when a rule fails in a run |
| `qedo induct --steps 8 a.qed` | looks for a run of at most 8 steps that breaks a rule, also with large numbers (needs `z3`) | 1 found one, 3 none, 2 not decided |
| `qedo export --tla a.qed [--out DIR]` | writes the model for TLA+'s checker, TLC | 0, 2 the model has a mistake or a step without a translation |
| `qedo verify …`, `qedo tests …` | check real code against the model | see conformance.md |

Options of `qedo check`:

| Option | Effect |
| --- | --- |
| `--max-states N`, `--max-depth N` | override `max states` and `max depth` of the `check:` block |
| `--time-limit T` | stop after `90s`, `10m` or `2h`, also in the middle of a state with very many choices, which then counts as not explored; the result is then incomplete. Rules about whole runs are still checked on the part found, so the command can take longer |
| `--simulate`, `--runs N`, `--seed N` | follow random runs instead of visiting every state |
| `--no-symmetry` | the same as `symmetry off` |
| `--skip-orders` | the same as `skip orders on` |
| `--workers N` | threads to use (default: every core); the results do not depend on it |
| `--progress` | progress lines (on by default in a terminal) |
| `--disk DIR` | keep states and steps in a folder instead of memory, for models that do not fit, with a checkpoint at the start, every 10 minutes (or as `--checkpoint-every T` says) and when the time limit stops the search (not on Windows); use a folder of its own for each run |
| `--disk DIR --resume` | continue from that checkpoint; with several sizes, each continues from its own, and those not reached yet start from the beginning. A time limit includes reading the checkpoint, and a state that it cut is done again, so give it time for both |
| `--model PATTERN`, `--exclude-model PATTERN` | choose models by name when a source has several |

## Reading results

```
Checking "Two transfers"
  ✗ "money is conserved" fails after 6 steps:
    0. initial state: alice = 50, bob = 50, Transfer[1].a = 0, …, Transfer[1] is at start, …
    1. Transfer[1] ran step start: Transfer[1].a = 50, Transfer[1] is at read_bob
    …
  ✓ "both transfers can finish" holds; it is reached in 6 steps:
  ✓ no runtime errors
  ✓ no deadlock
15 reachable states, 18 steps, longest shortest path 6.
```

- Each numbered line is one atomic step: who ran what, then only the variables that changed. Message steps read `Server received Request(…), sent Reply(…)`; faults and time read `Server crashes`, `lose a message from net`, `time passes`.
- Counterexamples are shortest, except for liveness, in random runs, with `skip orders on`, and when the check was cut short. A liveness failure ends with `(back to step K; repeats forever)` (a lasso), or `nothing more happens (the run stays here)`. Lines below it name what [nothing forces](properties.md#fairness-what-liveness-assumes): `Bake could happen while this repeats, but …`.
- `for each` failures name the instance: `(for t = Teller[1])`.
- `possible` and `scenario` passes print a witness. A `possible` failure says `no reachable state satisfies it` and which part of an `and` is never true, or never together with the ones before it. A `scenario` failure says how far a run gets: ``a run can get to `A then B`, but `C` never follows``. If the search was cut short it is no failure: `not found in the part that was explored`.
- `always possible` failures end with `from here, the condition can never become true again`.
- Runtime errors end with the step that failed and why: `` `m[ana]` would become 4; its type is 0..3 ``.
- `Never happened: …` lists steps that never ran (dead code, or a guard that is never true). Lines below it say why: ``Bake always waits for `jar == 0` (line 10)`` or `is never reached`; only after a complete check without a deadlock, `ignore` or `skip orders on`. Treat it as a hint that the model may not do what you think.
- `Incomplete: …` means a limit cut the search (depth, states, `explore only where`, or an `int` leaving its bound). A pass is then not a proof.
- `Note: …` reports settings that are accepted but not implemented, and properties that hold only because their condition never happens (see properties.md, Vacuity).

## Proofs for every size

`qedo induct` proves `always`, `never` and `conserved` rules by induction, for any number of copies when `check:` sweeps the count. `NOT PROVED` shows a step from a state that may never occur. Do not report it as a bug: run `qedo check` first. If the rule holds there, add a rule that excludes the state shown, usually one that ties a variable to where the processes are, such as `always (all p in Worker: (p is at critical) == (holder == p))`. `qedo induct --suggest` looks for such rules itself: add the `expect "helper …"` lines that it prints to the model. If it runs out of time or finds none, that says nothing against the rule. A rule can also exclude messages, such as `always (all c in Client: Refused not in inbox[c])`. Pools and liveness are not covered. The output ends with `Summary` and `Next steps`: repeat what it says is not sure or not covered when you report the result, and try the commands it names.

## A second opinion from TLC

`qedo export --tla model.qed --out tla` writes `model.tla`, a `model.cfg` with the rules that must hold, and one `model_<rule>.cfg` for each `possible` rule and scenario. A sweep gives one numbered module for each combination. Run TLC with `java -cp tla2tools.jar tlc2.TLC -config model.cfg model.tla`. For a `possible` rule, TLC must report its invariant as violated: that run shows how it happens. `always possible`, `next` and `until` cannot be said in TLA+: such rules are left out, with a line `LEFT OUT` for each. TLC may count more states, because the module remembers the last step for rules that ask about it, and because TLC does not follow `symmetry auto` or `skip orders on`.

## Following a simpler model

`refines "bank.qed" where bob means bob + on_the_way` checks that the model starts like the simpler one and that each step is a step of the simpler model or changes nothing there. `qedo check` and `qedo induct` report both as rules. Give a meaning to each variable of the simpler model that has no variable of the same name. Constants can have meanings too. A constant's meaning must not change, and no meaning can use `was`, `last step is` or `enabled`. The simpler model cannot have channels, timers or pools.

For an actor of the simpler model, give a map from the copies: `Client.paid means map c in Client: …`, `Client is at waiting means map c in Client: …`, `Client is done means …`. A variable or step that the detailed actor also has needs no meaning. `Client means Server` names another actor for the copies. Name every step of the simpler process.

This says what the detailed model may do, not that it does anything. `refines "critical.qed" (progress) where …` also checks that each fair action and process of the simpler model happens, and its rules with `eventually` and `leads to`.

Built-in simpler models: `patterns/lock`, `read_write_lock`, `semaphore`, `lease` (fencing tokens), `once` (idempotency), `retry`, `saga` and `permission`. `qedo patterns lock` prints one. Prefer them to writing the rules yourself:

```text
refines "patterns/lock" where:
    Owners means Worker
    held means map w in Worker: w is at critical
```

## The `check:` block

```qedo
model "Counter sweep"

const N = 2
var total: int = 0
var log: list of 0..3 max 3 = []

actor Worker count N:
    action Add:
        when len(log) < 3
        total += me.id
        log = append(log, me.id)

done when len(log) == 3
expect "total matches the log": always total == (sum i in range(0, len(log)): log[i])
expect "log can fill": possible len(log) == 3

check:
    N in 1..3                  # check once per value
    int in 0..9                # bound for `int` variables
    max depth 10
    explore only where total < 8
```

| Setting | Meaning | Default |
| --- | --- | --- |
| `N in 1..3`, `Top in {2, 3}` | sweep a `const`: one check per combination, headed `(N = 1, Top = 2)`; values may be copies, as in `K in {A[1], A[2]}`, that are there in every combination (they are read with the values that the other constants are declared with) | the `const` value |
| `int in -8..8` | values an `int` may take; leaving it makes the result incomplete | `-8..8` |
| `max depth 40` | stop exploring deeper (incomplete) | none |
| `max states 100000` | stop after this many states (incomplete) | 5,000,000 |
| `explore only where P` | keep states where P is false but do not expand them (TLC `CONSTRAINT`) | off |
| `deadlock off` / `deadlock on` | the automatic deadlock check | on |
| `symmetry auto` / `symmetry off` | check states that differ only in which copy is which once; not used with liveness or event-pattern properties | `auto` |
| `skip orders on` / `skip orders off` | when steps have nothing to do with each other, follow them in one order only (partial-order reduction). Verdicts stay the same, but fewer states are counted and a counterexample may not be the shortest. Helps when copies take several steps on their own variables or pass messages down a line; saves little when every step touches shared state. A note says when it cannot be used: with temporal rules, patterns, `always possible`, rules with `was`, `last step is` or `enabled`, monitors, `ignore`, `max depth`, random runs, or in Studio, which shows the whole graph | `off` |
| `engine explore` / `engine simulate` | visit every state, or follow `runs N` random runs from `seed N`; `pick … weighted` makes some choices more frequent there | `explore` |
| `ignore x` | leave a variable out of what tells states apart (one that only records); `engine simulate` still tells them apart by it | none |
| `memory`, `strategy` | accepted, no effect yet (a note says so) | |

`qedo verify` and `qedo tests` use the first combination of a sweep.

## Keeping the state space small

The checker stores every reachable state. The product of all variable ranges is the worst case, and interleavings of many copies grow fast.

- Use the narrowest range types, `max` on lists, small `count`s (2 or 3 copies find most concurrency bugs).
- Saturate or wrap counters (`min(x + 1, 3)`, `(x + 1) mod 4`) instead of letting them grow; leaving a range is an error.
- Use fewer `then` steps where the code really is atomic; each split multiplies interleavings.
- Variables that only record history (logs, counters for properties) multiply states; bound them, or cut exploration with `explore only where`.
- Over about a million states, shrink the model before raising limits.

## Common model errors

| Message | Fix |
| --- | --- |
| `` `when` must come before any change in a step `` | move guards up, or split the step with `then` (process) |
| `` `k` was set in an earlier step; a `let` or `pick` lasts only until the next `then` `` | store it in an actor `var` |
| `` `then` is only allowed in a process `` | use `actor … process:` or split into several actions |
| `` `x` is not defined `` / `` `Grean` … `` | typo, or an actor variable used outside its actor without `A[i].x` |
| `` `any` needs a type with a small, fixed set of values `` | use a range type, not `int` |
| `` `Data` needs its fields `` / `` `Ping` has no fields `` | `Data(n: 1)`; `Ping` without `()` |
| `a message handler needs from channel` | `on Msg(…) from net:` |
| `this channel has one queue per actor copy; say which` | `inbox[c]`, `inbox[me]` |
| `` `to_client` is a channel; use it with send … on or from `` | a step cannot read a channel, but a rule can; in a step, keep a counter |
| `the messages in net have no order, because the channel is reorder` | `m in net`, `len(net)`, `all m in net: …`, `some`, `count`, `sum`, `{m.n for m in net}` |
| `an actor may have only one process` | merge them, or use actions |
| `these can never be equal` | a typo or the wrong variable: the two sides have different types, such as `light == 3` |
| `this case can never match`, `… never carries this message` | the name in the pattern belongs to another type |
| `` `P` has no step named `x` `` | the label or action belongs to another actor |
| `… is about one state, so it cannot use was or last step is` | use `always` or `never` for conditions on steps |
| `constants, types and sizes cannot use the definition` | write the value out, or make it a `const` |
| `no initial state satisfies the assume conditions` | the `assume`s contradict each other or the initial values |
| `this expression is too long` | a line may chain at most 1000 operators; split it with `def` |
| `unknown check setting` | see the table above |
| `` `sync` / `defer` … not supported by the checker yet `` | rewrite without them (an explicit guard condition, a buffered channel) |

## JSON and pictures

`qedo check --json model.qed` prints `{"version", "models": [{"name", "sweep", "globals", "actors", "channels", "properties", "check": {"states", "all_hold", "incomplete", "coverage": [{"name", "line", "lines", "happened", "why"}], "results": [{"name", "verdict", "reason", "relies", "trace"}], "graph"}}]}`; the state graph is included for models with at most 64 states, unless orders of steps were skipped (then `"skipped_orders": true`). Read it with a script when you need exact values.

In the qedo repo, `web/qedo-render` turns a model into SVG or PNG (model diagram, state, timeline, sequence diagram, state graph):

```sh
cd web && npm ci && npm run build
QEDO=../target/release/qedo node qedo-render/dist/bin.js model.qed --view sequence -o bug.svg
# views: model (default), state --step N, timeline, sequence, graph; --property "name" picks the trace;
# --all --format png --out-dir images/ draws every view
```

A `view:` block in the model chooses colours, bars and groups of states: see [views.md](views.md).
