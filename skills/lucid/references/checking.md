# Checking Lucid models

## Commands

| Command | Does | Exit |
| --- | --- | --- |
| `lucid check a.lucid [b.lucid …]` | checks each model, prints results | 0 all hold, 1 a property fails, 2 model error, 3 nothing failed but `max states` or the time limit stopped the check |
| `lucid check --json a.lucid` | the same as Lucid View JSON (one file) | same |
| `lucid patterns [name]` | lists the built-in models for `refines`, or prints one | 0, 2 unknown name |
| `lucid induct a.lucid` | proves rules for every value of the swept constants (needs `z3`) | 0 all proved, 1 an initial state breaks a rule, 2 not proved |
| `lucid verify …`, `lucid tests …` | check real code against the model | see conformance.md |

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
26 reachable states, 30 steps, longest shortest path 6.
```

- Each numbered line is one atomic step: who ran what, then only the variables that changed. Message steps read `Server received Request(…), sent Reply(…)`; faults and time read `Server crashes`, `lose a message from net`, `time passes`.
- Counterexamples are shortest. A liveness failure ends with `(back to step K; repeats forever)` (a lasso), or `nothing more happens (the run stays here)`.
- `for each` failures name the instance: `(for t = Teller[1])`.
- `possible` and `scenario` passes print a witness. A `possible` failure says `no reachable state satisfies it`.
- `always possible` failures end with `from here, the condition can never become true again`.
- Runtime errors end with the step that failed and why: `` `m[ana]` would become 4; its type is 0..3 ``.
- `Never happened: …` lists steps that never ran (dead code, or a guard that is never true). Treat it as a hint that the model may not do what you think.
- `Incomplete: …` means a limit cut the search (depth, states, `explore only where`, or an `int` leaving its bound). A pass is then not a proof.
- `Note: …` reports settings that are accepted but not implemented, and properties that hold only because their condition never happens (see properties.md, Vacuity).

## Proofs for every size

`lucid induct` proves `always`, `never` and `conserved` rules by induction, for any number of copies when `check:` sweeps the count. `NOT PROVED` shows a step from a state that may never occur. Do not report it as a bug: run `lucid check` first. If the rule holds there, add a rule that excludes the state shown, usually one that ties a variable to where the processes are, such as `always (all p in Worker: (p is at critical) == (holder == p))`. Channels, pools, timers and liveness are not covered.

## Following a simpler model

`refines "bank.lucid" where bob means bob + on_the_way` checks that the model starts like the simpler one and that each step is a step of the simpler model or changes nothing there. `lucid check` and `lucid induct` report both as rules. Give a meaning to each variable of the simpler model that has no variable of the same name. The simpler model must use actions and shared variables only: no channels, processes, pools or variables inside actors. It does not check progress. Constants can have meanings too.

Built-in simpler models: `patterns/lock`, `read_write_lock`, `semaphore`, `lease` (fencing tokens), `once` (idempotency), `retry`, `saga` and `permission`. `lucid patterns lock` prints one. Prefer them to writing the rules yourself:

```text
refines "patterns/lock" where:
    Owners means Worker
    held means map w in Worker: w is at critical
```

## The `check:` block

```lucid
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
| `N in 1..3`, `Top in {2, 3}` | sweep a `const`: one check per combination, headed `(N = 1, Top = 2)` | the `const` value |
| `int in -8..8` | values an `int` may take; leaving it makes the result incomplete | `-8..8` |
| `max depth 40` | stop exploring deeper (incomplete) | none |
| `max states 100000` | stop after this many states (incomplete) | 5,000,000 |
| `explore only where P` | keep states where P is false but do not expand them (TLC `CONSTRAINT`) | off |
| `deadlock off` / `deadlock on` | the automatic deadlock check | on |
| `symmetry auto` / `symmetry off` | check states that differ only in which copy is which once; not used with liveness or event-pattern properties | `auto` |
| `engine explore` / `engine simulate` | visit every state, or follow `runs N` random runs from `seed N` | `explore` |
| `ignore x` | leave a variable out of what tells states apart (one that only records) | none |
| `memory`, `strategy` | accepted, no effect yet (a note says so) | |

`lucid verify` and `lucid tests` use the first combination of a sweep.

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
| `` `to_client` is a channel; use it with send … on or from `` | channels cannot be read in expressions; keep a counter |
| `an actor may have only one process` | merge them, or use actions |
| `these can never be equal` | a typo or the wrong variable: the two sides have different types, such as `light == 3` |
| `this case can never match`, `… never carries this message` | the name in the pattern belongs to another type |
| `` `P` has no step named `x` `` | the label or action belongs to another actor |
| `… is about one state, so it cannot use was or last step is` | use `always` or `never` for conditions on steps |
| `constants, types and sizes cannot use the definition` | write the value out, or make it a `const` |
| `no initial state satisfies the assume conditions` | the `assume`s contradict each other or the initial values |
| `this expression is too long` | a line may chain at most 1000 operators; split it with `def` |
| `unknown check setting` | see the table above |
| `` `enabled` / `sync` / `defer` / modules … not supported by the checker yet `` | rewrite without them (an explicit guard condition, a buffered channel) |

## JSON and pictures

`lucid check --json model.lucid` prints `{"version", "models": [{"name", "sweep", "globals", "actors", "channels", "properties", "check": {"states", "all_hold", "incomplete", "results": [{"name", "verdict", "reason", "trace"}], "graph"}}]}`; the state graph is included for models with at most 64 states. Read it with a script when you need exact values.

In the lucid-lang repo, `web/lucid-render` turns a model into SVG or PNG (model diagram, state, timeline, sequence diagram, state graph):

```sh
cd web && npm ci && npm run build
LUCID=../target/release/lucid node lucid-render/dist/bin.js model.lucid --view sequence -o bug.svg
# views: model (default), state --step N, timeline, sequence, graph; --property "name" picks the trace;
# --all --format png --out-dir images/ draws every view
```

A `view:` block in the model tunes drawings only: `alice, bob as bars`, `light as chip colours {red: "#d33"}`, `holder as edges from key to value`, `Phil as ring`, `net as queue`, `show total = alice + bob`.
