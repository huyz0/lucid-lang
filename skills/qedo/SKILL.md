---
name: qedo
description: Write, check and debug Qedo formal models (.qed files), and check real code against them with qedo verify and qedo tests. Use for any task that mentions Qedo, a .qed file, the qedo command, or model checking a concurrent or distributed design with Qedo. Qedo is a new language, so do not guess its syntax from TLA+, Quint or Python.
---

# Qedo

Qedo is a formal modeling language in the spirit of TLA+, with Python-like syntax. A model is variables, actions that change them in atomic steps, and named properties. `qedo check` explores every reachable state and prints the shortest run that breaks each property.

## Get the `qedo` command

```sh
cargo install --git https://github.com/huyz0/qedo qedo-checker   # installs `qedo`
# or, inside a clone: cargo build --release -p qedo-checker  ->  target/release/qedo
```

`qedo check model.qed` exits 0 when every property holds, 1 when one fails, 2 on a model error, and 3 when nothing failed but the check ran out of states or time, or did not find a `possible` goal in the part it explored, so it proves nothing. A result that says `Incomplete` is not a proof either, even with exit code 0 (`max depth`, `explore only where`, random runs).

## Workflow

1. Write the model with the smallest types that still show the behaviour (`0..3`, not `int`; `count 2`, not 10).
2. Add a `possible` property for the goal, so a pass cannot come from a model where nothing happens.
3. Run `qedo check`. A model error names the line and usually a fix. A failure prints a trace: each numbered line is one atomic step and the variables it changed.
4. Decide whether the trace is a bug in the design (fix the design) or in the model (fix the model). Never weaken a property just to make it pass.

## Core syntax

```qedo
model "Tellers"

const N = 2
type Phase = idle | busy                 # enum; with fields: Data(n: 0..3) | Ack
var balance: 0..100 = 30                 # every var: bounded type + initial value
var lock: Teller or none = none          # optional; an actor type holds a copy
var phase: Phase = idle

action Refill (unfair):                  # one atomic step; may never happen
    when balance < 10 and lock == none   # guards come before any change
    balance += 50

actor Teller count N:                    # copies Teller[1], Teller[2]; me, me.id
    var seen: 0..100 = 0                 # one per copy
    process (strongly fair):             # a sequential program
        loop:
            when lock == none            # waits until true
            lock = me
            phase = busy
            then read                    # ends a step; names the next one `read`
            seen = balance
            then write
            if seen >= 10:
                balance = seen - 10
            lock = none
            phase = idle

expect "never two writers": always (count t in Teller: t is at write) <= 1
expect "lock matches phase": always (lock == none) == (phase == idle)
expect "balance can run low": possible balance < 10
expect "tellers keep working": for each t in Teller: always eventually t is at write
```

Without `(strongly fair)` the last property fails: under the default weak fairness one teller can keep taking the lock while the other starves. The checker shows that run as a lasso that "repeats forever".

## Rules that trip agents up

- Indent with 4 spaces (tabs are rejected). Use `#` comments, `and`/`or`/`not`, `==`/`!=`. There are no braces, semicolons, primes (`x'`) or `UNCHANGED`. There is no string type: quoted text only names things (`model`, `expect`, `scenario`, `monitor`) or gives messages (`fail`, `assert`).
- `when` must come before any assignment or `send` in a step.
- Lines in a step run in order, and later lines see earlier assignments. The whole step is atomic. Variables not assigned keep their value.
- `then` exists only in a `process`. An `action` is always one step. Each pass of `loop:` ends a step.
- `let` and `pick` last only until the next `then`. Use a `var` to keep a value across steps.
- Wrap `all`/`some`/`count`/`sum x in S: …` in parentheses inside a larger expression. Comparisons do not chain.
- Leaving a type's range (`0..3` reaching 4), a bad index, `first([])` or dividing by zero is a reported violation, not wraparound. Use `mod` to wrap.
- `a..b` is an inclusive set. `range(a, b)` is a half-open list, as in Python.
- Every action, process and handler of every copy is weakly fair by default (TLA+ assumes nothing). Mark actions the environment may never take `(unfair)`. Use `(strongly fair)` when a unit is enabled only on and off.
- Deadlock is checked automatically. Declare intended end states with `done when P` (a run where every process has finished is also fine), or add `check:` with `deadlock off`.
- Every `expect` has a unique quoted name.
- Designed but not usable yet: `enabled A`, `sync` channels, `defer`, `urgent`, `state` blocks, `pause when`, and the commands `qedo fmt`, `export`, `repl` and `test`. `memory approximate` and simulation strategies other than `random` only add a note. Usable checker settings: `ignore x` (left out of state identity), `symmetry auto|off` (interchangeable actor copies are reduced automatically, except with liveness or event-pattern properties), `skip orders on` (steps that do not affect each other are followed in one order), `engine simulate` with `runs` and `seed`. Command line: `--workers N`, `--time-limit 10m`, `--progress`, `--simulate`, `--no-symmetry`, `--skip-orders`, `--max-states N`, `--max-depth N`, `--disk DIR` (states and steps on disk, checkpoints) and `--disk DIR --resume`.

## Read more only when you need it

| File | Read it for |
| --- | --- |
| [references/language.md](references/language.md) | types, records, unions, collections, operators, built-ins, every statement, `match`, `def`, actor kinds (`in`, `pool`, `spawn`), modules (`use`) |
| [references/properties.md](references/properties.md) | `always`/`eventually`/`leads to`/`until`/`next`, `possible`, `always possible`, `was`, `last step is`, `progress`, fairness, event patterns, `scenario`, `monitor`, `conserved`, deadlock |
| [references/messaging.md](references/messaging.md) | channels, `send`/`receive`/`on … from`, `broadcast`, `reorder`/`lossy`/`duplicate`, crash and restart, timers |
| [references/checking.md](references/checking.md) | the `check:` block, constant sweeps, `int` bounds, state-space limits, reading results, error messages, JSON output, drawing SVG/PNG |
| [references/views.md](references/views.md) | the `view:` block: colours, bars, groups of states in Studio |
| [references/conformance.md](references/conformance.md) | checking real code: step events in logs, `qedo verify`, `qedo tests`, the Rust, Go, Java/Kotlin and TypeScript libraries |

Complete models that pass `qedo check`, to copy patterns from:

| File | Shows |
| --- | --- |
| [examples/peterson.qed](examples/peterson.qed) | mutual exclusion with a `process`, `loop`, labelled steps, `leads to` |
| [examples/dining_philosophers.qed](examples/dining_philosophers.qed) | `def`, strong fairness, `progress`, `always possible`, pairwise `for each` |
| [examples/alternating_bit.qed](examples/alternating_bit.qed) | lossy channels, message handlers, `scenario` |
| [examples/two_phase_commit.qed](examples/two_phase_commit.qed) | `actor A in Set`, `per` channels, `broadcast`, `reorder`, `done when` |
| [examples/client_server_bank.qed](examples/client_server_bank.qed) | records, `pick`, `receive` + `match`, a `monitor` with `pending when`, `was` |
| [examples/lost_update_bug.qed](examples/lost_update_bug.qed) | a model that fails on purpose, and how to read its trace |
