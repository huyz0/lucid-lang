# Qedo language specification, v0

> Status: draft v0.4, 2026-12-20. Concluded from the ten style proposals (see [`evaluation.md`](evaluation.md)), tightened in v0.2, then checked feature by feature against TLA+, Quint, Alloy, P, SPIN, UPPAAL and nuXmv in v0.3 (see [`gap-review.md`](gap-review.md) and §13).
> Qedo is a formal modeling language in the spirit of TLA+, written in Rust and run in the browser. It is built from simple, familiar concepts, so anyone who can read a short Python program can read a Qedo model.

**In one line:** describe your system as state plus the steps that change it; Qedo tries every possible order of steps and shows you, step by step, the run where a property breaks.

> **What is built.** This document describes the v1.0 target. These parts do not exist yet:
>
> - **Language:** `sync` channels, `defer`, `urgent`, `state` blocks and `pause when`. A model that uses one of them gets an error.
> - **Checker settings:** `memory approximate`, the strategies `pct` and `coverage`, and `engine symbolic` or `engine induct` in a `check` block. They give a note, and the check runs without them. [`qedo induct`](induction.md) is a command of its own: it proves many rules for every size at once, and with `--steps N` it is the bounded symbolic engine, for rules about single states.
> - **Checker:** symmetry for rings and for liveness (§8.3), the proof attempt for `conserved` before the search (`qedo induct` proves such rules), and estimates such as "violated in 0.3% of runs".
> - **Explanations in results:** a drawing of the wait-for cycle of a deadlock (a line below the run names it).
> - **Commands:** `fmt`, `repl`, `graph` and export to ITF. What was planned as `sim` is `qedo check --simulate`, and `qedo check` runs the scenarios that `test` was for.
> - **Editors and Studio:** the block editor, the action table, the size of the state space before a check, marks for stale reads, the jump to the step that last wrote a value, checking on several cores in the browser, and hover, rename and formatting in the language server. Studio has its own rename.
>
> The [skill](../skills/qedo/SKILL.md) describes the language as it works today.

---

## 1. Principles

1. **Familiar concepts, standard names.** A model is variables, actions, actors and properties: the same ideas as any state machine or simulation, named the way programmers already name them. No metaphors to translate (no boards, marbles or letters), and no math notation (`/\`, `'`, `[]`, `<>`, `~>`, `\E`, `UNCHANGED`).
2. **Generic core.** One small set of constructs covers shared-memory algorithms, distributed protocols and plain state machines. Specialised features (channels, faults, timers) are sugar over the core, defined in §6 by what they desugar to.
3. **One new idea.** Everything reads like ordinary code except that a step is *atomic*, and in a process `then` marks where other actors may run. That is where concurrency bugs live, and Qedo makes it visible in the source.
4. **Precise.** Every construct has a defined meaning in terms of states and steps (§5). Readable syntax never means vague semantics.
5. **Finite by default, honest always.** The explicit checker needs finite state; types say how big it is. Results say exactly what was checked: "All 4 properties hold in all 4,812 reachable states (N = 2). Not checked for N = 3."
6. **Every model is a picture, every bug is a trace.** The browser draws state automatically and replays counterexamples as a linked timeline, sequence diagram and state view, tied to source lines.
7. **Small core, opt-in depth.** The core (§2 to §5) is learnable in an afternoon. Advanced features (§9) appear only when a model uses them.
8. **Exit ramps.** Models export to TLA+ and traces to JSON, so Qedo grows into professional tools instead of competing with them.

### Glossary

| Term | Meaning | TLA+ equivalent |
|---|---|---|
| state | the values of all variables at one moment | state |
| initial state | a state the system may start in | `Init` |
| action | a named, guarded change that happens as one atomic step | an action, a disjunct of `Next` |
| step | one action (or process step) running once | a step |
| actor | a component with its own variables; may have many copies | a process / an element of a process set |
| process | an actor's sequential program, split into atomic steps by `then` | PlusCal process with labels |
| run | an infinite sequence of states, each produced by a step (finished runs repeat their last state) | a behavior |
| property | something every run must satisfy | a temporal formula |
| invariant | a property of the form `always P` | `[]P` |
| counterexample | the shortest run (or run prefix, or lasso) that breaks a property | error trace |
| fairness | an assumption that an enabled action is not ignored forever | `WF`, `SF` |

---

## 2. A first model

```qedo
model "Crossing"

type Colour = red | yellow | green

var light: Colour = red
var walking: bool = false

action Go:
    when light == red
    light = green

action Slow:
    when light == green
    light = yellow

action Stop:
    when light == yellow
    light = red

action StartWalking:
    when light == red and not walking
    walking = true

action FinishWalking:
    when walking
    walking = false

expect "cars and people never move together": never (light == green and walking)
expect "people can walk": possible walking
```

**Result:** the first property fails in 2 steps (`StartWalking`, then `Go`). Fix: add `and not walking` to `Go`'s guard. Then both properties hold in all 4 reachable states.

That is the whole workflow: declare state, declare actions, state what you expect, read the trace.

---

## 3. Core language

### 3.1 Files and layout

One model per `.qed` file. Indentation (4 spaces, tabs rejected) groups lines; `qedo fmt` is canonical. Comments start with `#`. Top-level items may appear in any order and may refer to each other: `model`, `const`, `type`, `var`, `def`, `action`, `actor`, `channel`, `monitor`, `expect`, `scenario`, `done when`, `fair`, `view`, `check`, `use`, `assume`.

### 3.2 Types and values

| Type | Values | Notes |
|---|---|---|
| `bool` | `true`, `false` | |
| `0..10`, `-5..5`, `0..N` | whole numbers in the range | bounds may use constants |
| `int` | any whole number | bounded at check time (§8.1); unbounded in the symbolic engine |
| `type Colour = red \| yellow \| green` | `red` … | enumeration |
| `type Msg = Data(n: 0..3) \| Ack(n: 0..3) \| Ping` | `Data(n: 2)`, `Ping` | tagged union (variants with fields) |
| `type Account = { owner: Name, money: 0..100 }` | `Account { owner: ana, money: 5 }` | record |
| `(T, U)` | `(ana, 3)` | tuple; `t[0]`, `t[1]`, or `let (a, b) = t` |
| `set of T` | `{}`, `{1, 2}` | `T` must be finite |
| `list of T max N` | `[]`, `[a, b]` | ordered, at most N long |
| `map K to V` | `{a: 0, b: 3}`, `map k in K: expr` | total function from finite `K` |
| `T or none` | `none` or a `T` | optional |
| `A` (an actor name) | `A[1]`, `me` | a reference to one copy of actor `A` |

A literal `{}` is typed by context (empty set or empty map). Types are structural for records, nominal for enums and unions.

The editor shows the upper bound on state-space size implied by the types, before any checking.

**Operators** (tightest first):

| Level | Operators |
|---|---|
| 1 | `x.f`, `x[i]`, `f(x)`, `was x` |
| 2 | unary `-` |
| 3 | `*`, `/` (integer, truncating), `mod` |
| 4 | `+`, `-` |
| 5 | `==`, `!=`, `<`, `<=`, `>`, `>=`, `in`, `not in`, `is at` |
| 6 | `not` |
| 7 | `and` |
| 8 | `or` |
| 9 | `implies` |
| 10 | `a if c else b` |
| 11 | temporal: `always`, `eventually`, `next`, `until`, `leads to`, `never`, `possible` (only in `expect`) |

Comparisons do not chain (`a < b < c` is an error). **Quantifier-like forms** `all x in S: P`, `some x in S: P`, `count x in S: P`, `sum x in S: e`, `choose x in S: P`, `fold t from e for x in S: b` extend as far right as possible, and must be parenthesised when used inside a larger expression; the compiler rejects an unparenthesised one instead of guessing.

**Built-ins:** `len`, `min`, `max`, `abs`, `first`, `last` (of a list, or the smallest and largest of a set), `rest`, `append(l, x)`, `with(s, x)` / `without(s, x)` (pure set update), `keys` (a set), `values` (a list in key order, so repeated values are kept), `range(a, b)`.

**Collections:** set union `a | b`, intersection `a & b`, difference `a - b`, `a subset of b`, `powerset(S)`. Comprehensions work like Python: `{p.id for p in Phil if p is at eat}`, `[x * 2 for x in l]`, `{k: 0 for k in Names}`.

**Relations and graphs:** a relation is a `set of (T, T)`. `closure(R)` is its transitive closure and `reachable(R, a, b)` asks whether `b` can be reached from `a` (Alloy's `^`). Useful for "no cycles in the wait-for graph" or "every node is connected".

**`enabled A`** is true when action `A` (for example `ATM[1].Withdraw`) could take a step in the current state (TLA+ `ENABLED`). `A` is an action, a process step or a message, as in `last step is A`: `enabled Client[1].start`, `enabled (Server sends _)`. A name in the message is the value it has there: `enabled (Server sends k)` asks for the message `k`. It is for properties, and definitions that they use. A step could make its own answer wrong, so it cannot ask. A step that would hit a runtime error does not count, but one past the bound for `int` does.

**`choose x in S: P`** is the first value that fits (TLA+ `CHOOSE`), and a runtime error if none does. **`fold t from e for x in S: b`** goes through `S` in order: `t` starts as `e` and becomes `b` for each `x`.

**Runtime errors are violations, not crashes.** Leaving a declared range, indexing outside a list, `first` of an empty list, division by zero and overflowing `list … max N` each end the run with a counterexample that names the line ("`balance` would become -20; its type is 0..100").

### 3.3 Constants and variables

```qedo
const N = 3                          # may be swept in `check` (§8.1)
const Names = {ana, ben}             # a finite set of names (an enum is created)

var balance: 0..100 = 100            # one initial value
var mode: Colour = any               # every value of the type is a possible start
var seen: map 1..N to 0..100 = map i in 1..N: 0
```

`= any` and `= any of S` give several initial states; the checker starts from all of them. `assume P` (top level) removes initial states (and constant values in a sweep) where `P` is false.

### 3.4 Actions

```qedo
action Name:
    <guards and statements>          # run as ONE atomic step
```

Statements:

| Statement | Meaning |
|---|---|
| `x = e`, `x += e`, `x -= e`, `m[k] = e`, `r.f = e` | assignment |
| `let x = e` | local name for this step |
| `when c` | guard: if `c` is false, this branch is not a step at all |
| `pick v from S` | nondeterministic choice: the checker branches on every value of `S` |
| `if c: … elif c: … else: …`, `match e: case …` | branching |
| `for x in S: …` | loop over a finite collection (bounded, so it always ends) |
| `fail "message"` | reaching this line is a violation |
| `assert P, "message"` | violation if `P` is false here (same as `if not P: fail "message"`) |

Parameters are sugar for `pick`: `action Deposit(amount: 1..5):` means `pick amount from 1..5` at the start of the body.

**Guards come before effects.** A `when` may follow `let`, `pick` and `if`, but not an assignment or `send`. This keeps every action readable as "under these conditions, do this".

**Inside one step, statements run in order**, like ordinary code: a line sees assignments made by earlier lines of the same step. The step as a whole is atomic: no other step runs between its lines. Variables not assigned keep their values. (`was x` gives the value before the step, §4.3.)

### 3.5 Actors

```qedo
actor ATM count 2:                   # copies ATM[1] and ATM[2]
    var seen: 0..100 = 0             # each copy has its own `seen`
    action Read:
        seen = balance               # `seen` is this copy's; `balance` is global
```

- `actor A count N` creates copies with ids `1..N`; `actor A in Names` creates one copy per name; `actor A` alone is a single copy, referred to as `A`.
- Inside an actor, `me` is the copy taking the step, `me.id` its id, and an unqualified name refers to this copy's variable before a global one. Another copy's variable is `A[i].x`.
- An action inside an actor exists once per copy. All copies of all actors interleave.
- Every model is the same thing underneath: a set of variables and a set of actions. Actors are a naming and drawing convenience, plus the unit of fairness (§5.4) and of symmetry (§8.3).

**Creating actors while running.** `actor Worker pool 4:` declares up to four copies that start *not alive*. `spawn Worker(job: j)` (a statement in any step) brings one unused copy alive with its variables set from the arguments; it is disabled if the pool is full. A copy that finishes its process or runs `stop` returns to the pool. This matches Promela `run` and P `new`, but bounded, and it desugars to a fixed set of copies with an `alive` flag.

### 3.6 Processes

A `process` is an actor's sequential program. Each `then` ends an atomic step; between steps, any other step in the model may run.

```qedo
actor Transfer count 2:
    var a: 0..100 = 0
    var b: 0..100 = 0
    process:
        a = alice                    # step `start`
        then read_bob
        b = bob                      # step `read_bob`
        then write
        alice = a - 10               # step `write`
        bob = b + 10
```

- `then name` labels the step that follows. The first step is `start`; unlabelled steps are named by line number. The step has its label however the process gets there: when a `loop:` ends with `then idle`, its first step is `start` and `idle`. Only where different labels lead to the same step, as when both branches of an `if` end with one, the process is at the label that it came by, and at none of them after a `then` without a label. Back at the first step, a `then` without a label is at `start`.
- `when c` at the start of a step means "this step waits until `c` holds".
- `loop:` repeats forever, and each pass ends a step: going round the loop again starts a new step at the top of the body, as if the body ended with `then`. So what one pass does is never in one atomic step with what the next one does. That holds for a body that may get to its end without a `then`, too, as with an `if` without `else`, a `for` over a set that may be empty, or a `match` without a case for each value. Only where such an `if`, `for` or `match` comes right after a `then` (or after another one that does), and each way through it ends with a `then` as well, nothing is added: if no way through it is taken, nothing has run, and the step goes on with the next pass. `if`, `match`, `for` may contain `then`, so the process is a control-flow graph whose nodes are steps. `for` over a collection with a `then` inside unrolls at compile time.
- `stop` ends the process; so does reaching the end of its body.
- The current step is ordinary state, readable in properties as `Transfer[1] is at write` and `Transfer[1] is done`.
- An actor may have a process, free actions, and message handlers together.

**Desugaring:** each step becomes an action guarded by `at == <step>` that ends by setting `at` to the next step. Processes are therefore not a separate semantic concept, which keeps the checker small.

### 3.7 Helpers

```qedo
def total = alice + bob
def free(f: 1..N) = holder[f] == none
```

`def` names a pure expression. Recursion is allowed only on an argument that strictly decreases in a bounded type, so evaluation always ends. A `def` inside an actor may read that copy's variables and `me`, so it is used only inside the actor.

---

## 4. Properties

Everything you expect is written with `expect`, a name, and a formula. The name is what the counterexample shows.

### 4.1 Invariants (safety)

```qedo
expect "no overdraft": always balance >= 0
expect "no overdraft": never balance < 0               # same thing
expect "money is conserved": always alice + bob == 100
```

### 4.2 Temporal properties (liveness)

Temporal operators compose like ordinary operators:

| Qedo | Meaning | TLA+ / LTL |
|---|---|---|
| `always P` | P holds in every state of every run | `[]P` |
| `never P` | `always not P` | `[]~P` |
| `eventually P` | every run reaches a state where P holds | `<>P` |
| `always eventually P` | P holds again and again, forever | `[]<>P` |
| `eventually always P` | from some point on, P holds forever | `<>[]P` |
| `P leads to Q` | whenever P holds, Q holds then or later | `P ~> Q` |
| `P until Q` | P holds until Q does, and Q does happen | `P U Q` |
| `next P` | P holds after the next step. In a file with a `def next(…)`, `next(…)` without a space calls it | `X P` |
| `for each x in S: F` | F holds for every value of x | `\A x \in S : F` |

Example:

```qedo
expect "the light keeps cycling": always eventually light == green
expect "hungry philosophers eat": for each p in Phil: p is at take_right leads to p is at eat
```

### 4.3 Step properties

`was x` is the value of `x` just before the most recent step (in the initial state, `was x` equals `x`). It turns step rules into invariants:

```qedo
expect "balance never goes up": always balance <= was balance
expect "no skipping yellow": never (was light == green and light == red)
```

### 4.4 Reachability

`possible P` passes if *some* run reaches a state where P holds; the passing run is shown as a witness. It guards against the classic modeling mistake, a model whose properties pass because nothing can happen. Allowed only at the top level of `expect` (it is a branching-time property, `EF P`).

### 4.5 Recoverability

`always possible P` passes if, from **every** reachable state, some continuation can still reach a state where P holds (`AG EF P` in branching-time logic). It answers "can the system always get back to normal?", for example after a crash or a full queue:

```qedo
expect "can always return to idle": always possible (all t in Transfer: t is done)
```

LTL-based tools (TLA+/TLC, SPIN, Alloy, Quint) cannot state this directly; nuXmv and mCRL2 can. The explicit engine checks it with one backward search over the state graph. A failure shows the shortest path to a state from which P is unreachable, and marks that state "no way back".

### 4.6 Properties about steps

`last step is E` is true in a state when the step that produced it was the event `E` (an action, process step or message event, as in §4.9). It can appear in any formula:

```qedo
expect "commits keep happening": always eventually (last step is Server.Commit)
```

**Progress (livelock).** Marking an action or process step `(progress)` declares it as useful work. The checker then reports any fair cycle containing no progress step: the system runs forever without doing anything useful (SPIN's non-progress cycles, FDR's divergence). Shorthand for `always eventually (last step is any progress step)`; a run that has ended or stopped for good (§5.3) is not a livelock, so it counts as progress.

### 4.7 Monitors

A `monitor` watches events without changing the model, keeps its own variables, and reports problems. It is the general form of an event pattern (P's spec machines, SPIN's never claims):

```qedo
monitor "every request is answered":
    var open: set of Client = {}
    on Server receives Request(from: c):
        open = open | {c}
    on Client[c] receives Reply:
        open = open - {Client[c]}
    pending when open != {}           # must not stay pending forever (liveness)
    assert len(open) <= 2, "too many open requests"   # safety
```

`on E:` runs in the same step as event `E`; names in the event (`c` above) are bound to the values that occurred. In `Client[c]` the name is bound to the copy's id, so the copy itself is `Client[c]`. `pending when P` means "a fair run must not have P true forever from some point" (P's hot states). Monitors may read model state but not write it.

### 4.8 Vacuity

A property that passes for a trivial reason is reported with a note: `A leads to B` where `A` never holds, `always (P implies Q)` where `P` is never true, or a `for each` without values. Steps that no run ever takes are listed as `Never happened`. (Later: the same for a `monitor` handler that never runs.)

### 4.9 Event patterns

An **event** is a step of a named action or process step (`ATM[1].Withdraw`, `Transfer[2].write`), a message (`Client[1] sends Request`, `Server receives Request`), or a state condition in brackets (`[alice < 10]`). Patterns join events with `then` (other events may occur in between), `then immediately` (no event in between) or `then, without E,`.

```qedo
expect "no double withdraw": for each a in ATM: never (a.Withdraw then a.Withdraw)
expect "no stale write": for each t, u in Transfer where t != u:
    never (t.start then u.write then t.write)
```

`never (pattern)` is a safety property: no run contains the pattern. Each pattern compiles to a small monitor automaton checked alongside the model. A name in one event (`A receives Hi(n: k)`) has no value in the others: a rule about the same value in several events goes through the values with `for each k in …`, and a message with that `k` is then one with this value. The same is true of a name from `all`, `some`, a set, a `for` or a parameter of a `def` around `last step is A receives Hi(n: k)`, and of the `p` in `A[p] receives Hi(n: p)`, which is the number or key of the copy.

### 4.10 Scenarios

A scenario is a pattern that some run must contain (or, marked `impossible`, that no run may contain). Scenarios are the model's tests; `qedo test` runs them and draws each witness.

```qedo
scenario "happy path": Client[1].Ask then Server receives Request then Client[1] receives Reply
scenario "pay twice" (impossible): ATM[1].Pay then ATM[1].Pay
```

### 4.11 Deadlock and termination

A state with no enabled step is a **deadlock**, reported automatically, unless it is a **legitimate end**: every process is done, or the model declares `done when P` and P holds. (`check: deadlock off` disables the check.) Below the run of a deadlock, a line for each action, handler and process says which condition, message or queue it waits for, what is there instead, and for a value which step set it. A last line names a wait-for cycle if every value in the lines of each copy is about the next one.

### 4.12 Conservation laws

```qedo
expect "forks are never lost": conserved (count f in 1..N: holder[f] == none) + (count p in Phil: p is at take_right) + 2 * (count p in Phil: p is at eat)
```

`conserved e` means no step changes the value of `e` (here: free forks plus forks held always equals N, using the model from §7.2). The checker first tries to prove it step by step with symbolic reasoning (valid for every size), then falls back to exhaustive checking.

---

## 5. Semantics

This section is the reference meaning. Everything else desugars to it.

### 5.1 States and initial states

A **state** assigns a value of the declared type to every variable, including actor variables, process positions and channel contents. The **initial states** are all combinations of initial values (with `any` expanded) that satisfy every `assume`.

### 5.2 Steps

For every action *A* (one per actor copy), and every combination of `pick` choices, the body is evaluated in a state *s*:

1. Statements run in order on a working copy of *s*.
2. If a `when` is false, the branch is **disabled** and produces no step.
3. If a runtime error or `fail` is reached, the branch produces a **violation**.
4. Otherwise the working copy at the end is the **next state** *s′*.

*A* is **enabled** in *s* if at least one branch produces a step. The model's next-state relation is the union of all branches of all actions. Every step that does not violate an invariant moves to *s′*; nothing happens in parallel (interleaving semantics, as in TLA+).

### 5.3 Runs

A **run** is an infinite sequence of states starting in an initial state, where each next state follows by one step. When no step is enabled (a legitimate end or a deadlock), the run repeats its last state forever (stuttering), so liveness properties are still defined. A run may also stay in a state forever when steps are possible there but none of them belongs to a fair unit (§5.4), because nothing forces such a step. It then stays for good, and that is not a deadlock.

### 5.4 Fairness

By default every **fairness unit** is weakly fair: if it is enabled continuously from some point on, it eventually takes a step. A fairness unit is one action of one actor copy, one process of one actor copy, or one message handler of one actor copy. Top-level actions are one unit each.

- `action A (unfair):` / `process (unfair):` removes the assumption (the unit may stand still forever).
- Crashes, restarts, and losing or duplicating a message are never forced.
- `(strongly fair)` asks for strong fairness: if it is enabled again and again, it eventually takes a step.
- Parameters and `pick` choices are not separate units: fairness promises *some* step of the unit, not every choice.
- `fair: Take or Give` is one promise about several actions: if a step of one of them that **changes the state** stays possible, some such step happens. `strongly fair: …` asks only that it is possible again and again. `fair for each p in Phil: p.Take or p.Give` makes a promise for each value. The line names the actor of each action (`Phil.Take`, `Phil[1].Take`, or `p` from `for each p in Phil`), so which actions it is about does not depend on any value. An action in such a line has no promise of its own, and it may be in several lines. A change of a variable that `ignore` names or that belongs to a monitor does not count. These lines are TLA+'s `WF_vars(A)` and `SF_vars(A)`.

This default differs from TLA+, where nothing is fair unless stated. It matches what most people mean, and the TLA+ exporter writes the fairness conditions out explicitly. When a liveness result depends on fairness, the checker says which assumption it relied on ("relies on fairness: Light.Go happens some day if it stays possible").

### 5.5 Properties

An invariant holds if every reachable state satisfies it. A temporal formula holds if every **fair** run satisfies it, under standard LTL semantics over the run's states (with `was` referring to the previous state). `possible P` holds if some reachable state satisfies P. A pattern `never (…)` holds if no finite run prefix contains the pattern.

### 5.6 What the checker can decide

| Property | Explicit engine | Counterexample shape |
|---|---|---|
| invariants, `never`, step properties, runtime errors, deadlock | complete | shortest path (BFS) |
| event patterns, `scenario` | complete | shortest path |
| `possible`, `scenario` witness | complete | shortest path |
| any LTL formula with fairness | complete | lasso: a path, then a cycle that "repeats forever" |
| `conserved` | proof attempt, then complete | shortest path |
| `always possible P` | complete (backward search) | path to a state from which P is unreachable |
| progress, monitors with `pending` | complete | lasso |

"Complete" means for the finite state space defined by the types and the `check` settings. If a bound is hit (depth, `int` range, memory), the result says the check was incomplete.

---

## 6. Messages, faults and time

These features are defined by what they add to the core: channels are variables, and each option adds actions.

### 6.1 Channels

```qedo
type Msg = Request(from: Client, amount: 1..3) | Reply(ok: bool)

channel net: Msg max 3                       # bounded FIFO queue
channel inbox per Server: Msg max 2          # one channel per Server copy: inbox[s]
```

- `send m on c` appends `m`. If `c` is full, the step is disabled (it waits), unless the channel says `(drop when full)`.
- `on Pattern from c:` is an action, guarded by "a message matching `Pattern` is deliverable", that removes it and binds its fields: `on Request(from: x, amount: a) from net:`. Inside a process, `receive Pattern from c` is a step that waits for such a message.
- Deliverable means: the head of the queue (FIFO, default); any message (`reorder`).
- Options, each of which only adds steps: `reorder`; `lossy` (an extra action may delete any message); `duplicate` (an extra action may copy any message); `sync` (no buffer: `send` and a matching `receive` happen as one joint step).
- `broadcast m on inbox` sends `m` to every copy's channel of a `per` channel in one step (UPPAAL-style broadcast). It is disabled if any of them is full, unless the channel drops when full.
- **Unmatched messages.** On a FIFO channel only the head is deliverable. If an actor has no handler matching the head message, the channel is stuck, which shows up as a deadlock or a liveness failure. Inside an actor, `ignore Msg` drops such messages and `defer Msg` lets later messages be delivered first (P's `ignore` and `defer`).
- **Rules can look into a channel.** In `expect`, `def`, `done when`, `assume`, `explore only where` and monitors, `net` and `inbox[s]` are the list of waiting messages, the next one first: `always len(net) <= 2`, `never Release in inbox[s]`, `all m in net: m != Noise`. The messages of a `reorder` channel have no order, so only `in`, `not in`, `len`, `all`, `some`, `count`, `sum` and set comprehensions take them. A step cannot look into a channel, not even through a `def`.
- **Fair loss.** On a `lossy` channel, a message that is sent again and again is eventually delivered (the standard fair-loss link assumption). Without it, every liveness property over a lossy channel would fail trivially. `(unfair loss)` removes the assumption.

### 6.2 Faults

```qedo
actor Server count 3 (may crash, restart resetting log):
```

- `may crash` adds an action that sets the copy's status to crashed; a crashed copy takes no steps and receives nothing.
- `restart resetting x, y` adds an action that brings a crashed copy back with `x, y` reset to their initial values (other variables persist, like a disk).
- `may pause` lets a copy be unfair (it may stop taking steps forever) without crashing.

### 6.3 Discrete time

```qedo
actor Node:
    timer election: 0..5
    process:
        start election for 3
        then
        when election expired
        ...
```

A `timer` is a bounded counter. `start t for k` sets it; a global `tick` action decrements every running timer by one, and `t expired` is true at zero. `tick` is enabled only when no step is *urgent* (`urgent` marks steps that must happen before time passes). This gives bounded, discrete time similar in spirit to timed automata without dense clocks.

---

## 7. Worked examples

### 7.1 Lost update (shared memory)

```qedo
model "Two transfers"

var alice: 0..100 = 50
var bob: 0..100 = 50

actor Transfer count 2:
    var a: 0..100 = 0
    var b: 0..100 = 0
    process:
        a = alice
        then read_bob
        b = bob
        then write
        alice = a - 10
        bob = b + 10

expect "money is conserved": always alice + bob == 100
expect "both transfers can finish": possible (all t in Transfer: t is done)
```

**Result:** "money is conserved" fails in 6 steps. The timeline shows `Transfer[2]` reading `alice` between `Transfer[1]`'s `start` and `write` steps, and the state view marks `Transfer[2].a = 50` as stale after `Transfer[1]` writes 40. Two fixes: merge the steps (delete the `then`s), or add a lock:

```qedo
var lock: Transfer or none = none
# first step:   when lock == none   then   lock = me
# last step:    lock = none
```

### 7.2 Dining philosophers (deadlock and liveness)

```qedo
model "Dining philosophers"

const N = 3
var holder: map 1..N to Phil or none = map f in 1..N: none

def left(p: Phil) = p.id
def right(p: Phil) = p.id mod N + 1

actor Phil count N:
    process:
        loop:
            when holder[left(me)] == none
            holder[left(me)] = me
            then take_right
            when holder[right(me)] == none
            holder[right(me)] = me
            then eat
            holder[left(me)] = none
            holder[right(me)] = none
            then think

expect "no shared fork": for each p, q in Phil where p != q:
    never (p is at eat and q is at eat and (left(p) == right(q) or right(p) == left(q)))
expect "hungry philosophers eat": for each p in Phil: p is at take_right leads to p is at eat
```

**Result:** deadlock after 3 steps (every philosopher holds the left fork); the state view draws the wait-for cycle. Fix: make the philosopher with id `N` take the right fork first. Both properties then hold, the liveness one under default weak fairness. (Copies here are distinguished by `p.id` arithmetic, so the checker applies only rotational symmetry; see §8.3.)

### 7.3 Retransmission over a lossy network

```qedo
model "At-least-once delivery"

type Msg = Data(n: 0..2) | Ack(n: 0..2)
channel to_receiver: Msg max 2 (lossy, reorder)
channel to_sender: Msg max 2 (lossy, reorder)

actor Sender:
    var next: 0..3 = 0
    action Send:
        when next < 3
        send Data(n: next) on to_receiver
    on Ack(n: k) from to_sender:
        if k == next:
            next += 1

actor Receiver:
    var got: set of 0..2 = {}
    on Data(n: k) from to_receiver:
        got = with(got, k)
        send Ack(n: k) on to_sender

done when Sender.next == 3
expect "everything arrives": eventually Receiver.got == {0, 1, 2}
expect "in order": always (all k in Receiver.got: k <= Sender.next)
```

**Result:** both hold: `Send` is weakly fair and keeps resending, and fair loss guarantees a repeated message gets through. Mark the channel `(unfair loss)` and the checker shows a lasso in which every message is lost forever.

---

## 8. Checking

### 8.1 The `check` block

```qedo
check:
    N in 2..4                 # sweep: run the checker once per value
    int in -8..8              # bound for unbounded `int` variables (explicit engine)
    max depth 40              # optional; reaching it makes the result incomplete
    symmetry auto             # auto | off
    engine explore            # explore | simulate | symbolic | induct
    deadlock on
    explore only where len(log) <= 3     # state constraint: do not expand other states
    skip orders on            # follow independent steps in one order only (partial-order reduction)
    ignore history                        # leave variables out of state identity (TLC VIEW)
    memory exact              # exact | approximate (bitstate hashing; result marked incomplete)
    strategy random           # simulate only: random | pct | coverage
    seed 42                   # simulate only: reproducible runs
```

- `explore only where P` (TLC `CONSTRAINT`) keeps states where P is false but does not explore their successors, which makes models with growing logs or counters checkable. Results are marked as covering only that part of the state space.
- `ignore x` treats states that differ only in `x` as the same (TLC `VIEW`). It is sound only if no property or guard depends on `x`; the checker warns when one does. It also says so if the run it shows is not possible with the values that `x` really has, for example because a list gets longer than its type allows. (Leaving `int in` does not count, since that ends only the search.) A run that repeats is followed for up to 1,000 rounds to see this, and for fewer if the values get large or it takes more than a second.
- The checker does not stop at the first violation: it reports one shortest counterexample per property and keeps checking the others.

### 8.2 Engines

| Engine | What it gives | Comparable to | Ships in |
|---|---|---|---|
| `explore` (default) | exhaustive BFS: invariants, patterns, deadlock, `possible`, shortest counterexamples, coverage | TLC, SPIN | v0.1 |
| liveness in `explore` | LTL with fairness via automaton product and fair-SCC search; lasso counterexamples | TLC, SPIN | v0.2 |
| `simulate` | many random runs for models too big to explore; invariants and bounded lassos | TLC `-simulate`, Quint `run`, P-Checker | v0.2 |
| symmetry reduction | canonicalises interchangeable copies (§8.3) | TLC symmetry sets | v0.2 |
| partial-order reduction (`skip orders on`) | skips orderings of independent steps, for rules about single states (counterexamples may then not be the shortest); actor-local variables make independence easy to detect | SPIN POR | v0.3 |
| `symbolic` | SMT bounded model checking; `int` really unbounded | Apalache, Alloy (SAT) | v0.4 (native CLI first) |
| `induct` | inductive invariants and k-induction: a proof for all sizes when it succeeds | Apalache `--inductive` | v0.4 |
| `conserved` proofs | per-step linear reasoning | Petri-net P-invariants | v0.3 |
| scale-out | multicore, Web Worker pool, disk spill | TLC workers, SPIN swarm | v0.5 |

The explicit engine is the reference: every other engine is tested against it on a shared corpus of models.

*Implementation status:* `qedo induct` proves invariants, step rules, the absence of runtime errors and the absence of deadlock for every value of the swept constants ([induction.md](induction.md)). It looks one step back (k = 1) and does not cover pools yet.

### 8.3 Symmetry, stated precisely

Copies of an actor are interchangeable when nothing in the model distinguishes them: no literal index (`Phil[1]`), no arithmetic or ordering on `id`, and no initial value or `assume` that depends on the copy. The checker detects this from the compiled model and applies full symmetry (up to N! fewer states); where copies are distinguished only by ring arithmetic (`id mod N + 1`) it applies rotational symmetry; otherwise none. The result banner reports which was used. For liveness, symmetry is applied only when the property and the fairness assumptions are themselves symmetric (TLC disallows liveness checking with symmetry altogether); otherwise it is switched off for that property.

*Implementation status (checker v0.1):* full symmetry over actor copies is implemented, detected conservatively (copies are also told apart by any ordering on values that may hold copies, `for` loops and list comprehensions over them, and event patterns that bind a copy). Rotational symmetry and symmetry for liveness are not implemented yet: a model with liveness or event-pattern properties is checked without reduction, and a note says so.

### 8.4 Results

Every run ends in one of four plain statements:

- **Holds:** "All 5 properties hold in all 4,812 reachable states (N = 2)."
- **Fails:** the property's name, the shortest counterexample, and for a run that repeats forever, the actions, processes and handlers that are possible but never taken there, because no fairness assumption forces them.
- **Incomplete:** "Stopped at depth 40 / memory limit / `int` bound. No violation found so far; this is not a proof."
- **Model error:** a type or syntax error with the line, the problem, and a suggestion ("`Grean` is not a value of `Colour`. Did you mean `green`?").

Coverage and statistics are reported with every result: states, depth, steps per action, and actions that never ran (greyed in the editor). When a `possible` property or `scenario` fails, the result says **why not**: the part of the goal that is never true with the parts before it, how far a run gets in the scenario, and what the steps that never ran wait for.

### 8.5 Checking real code against a model

A model describes a design. Two commands check that real code follows it, in any language, without parsing that language:

- **`qedo verify model.qed run.log …`** (trace checking) reads step events that the running code wrote into its ordinary logs and checks that each run is a run of the model.
- **`qedo tests model.qed -o tests.json`** (test generation) writes test cases from the model. A small adapter in the code's own test suite drives the real code through each case and compares its state with the model's.

Both use the same event format, so a test case is exactly the log a correct implementation would write. The libraries in `libs/` (Go, Rust, Java/Kotlin, TypeScript) write events and run test cases; they write through the host's own logger (Go `slog`, Rust `tracing`, SLF4J, pino or `console`, OpenTelemetry span events) rather than bringing one.

#### Step events

A step event is a JSON object stored under the key `qedo` anywhere inside a JSON log record:

```json
{"time": "2026-12-20T05:00:00Z", "level": "INFO", "msg": "qedo step",
 "qedo": {"step": "transfer", "actor": "Teller", "id": 1, "state": {"alice": 40, "bob": 10}}}
```

| Field | Meaning |
|---|---|
| `step` | The step taken: an action's name (`transfer`), a process step's label (`start`, `write`, or `line 12` for an unlabelled step), or a message handler (`on Reply`, or just `Reply`). |
| `actor`, `id` | The actor copy that took it: `"actor": "Client", "id": 2` is `Client[2]`. `id` is the copy's number for `count N` actors and its key for `actor A in S`; it is left out for a single actor and both are left out for a top-level action. `"actor": "Client[2]"` also works. |
| `state` | Optional. Variables observed right after the step, by the names traces use: `alice`, `Transfer[1].a`, `net`. Inside an actor's event, a bare name that is not a global means the copy's own variable (in an event of `Transfer[1]`, `a` is `Transfer[1].a`). Any subset may be given; the rest are inferred. |
| `init` | `true` for an event that gives the initial state (with `state`) instead of a step. |
| `end` | `true` for the last event of a run. It gives the final state (with `state`) instead of a step. |
| `run` | Optional. Separates independent runs written to the same log, such as one per test. |
| `seq` | Optional number. When the steps of a run have one, events are checked in `seq` order instead of file order, so lines may be out of order. The numbers must be shared by the whole run; a library's tracer counts only its own events, from 0. Without `seq`, an `init` event comes before numbered steps and an `end` event after them. Two events of a run with equal numbers, or steps with and without one, are an error. |

The value under `qedo` may also be a string holding that object, for loggers whose fields are flat strings (Rust `tracing`, SLF4J key-values, OpenTelemetry attributes; the OTLP JSON form `{"key": "qedo", "value": {"stringValue": "…"}}` is recognised). Text that is not JSON, also before the JSON in the same line, and JSON without a `qedo` key are skipped, so `verify` runs on normal application logs. An event in a record that is not valid JSON (it holds `NaN`, or was cut off) is skipped too. If the key `"qedo":` is there (or `'qedo':`, as Python prints it) with the start of an object or of a string that holds one, a note names the line, and with `--complete` this is an error.

Values are plain JSON: numbers for integers, `true`/`false`, `null` for `none`, strings for enum constants and variants without fields (`"Idle"`), `{"Send": {"to": 2}}` for a variant with fields, strings for actor copies (`"Client[2]"`, `"Server"`), objects for records, arrays for lists, tuples and sets (sets in any order), and objects for maps (keys written as strings: `{"1": true}`, `{"Client[2]": 0}`) or arrays of `[key, value]` pairs.

An event must be numbered in the order the steps happened: emit it after the step's last write and before releasing the lock that protects the state. Emitted later, two events can swap, so a correct run may fail and a step taken too early may pass. Emit it before a message is sent, since the receiver may log first. For a database transaction, raise one counter row, shared by the whole run, as the last statement of the transaction, and log its value as `seq` after the commit. A database sequence does not follow the order of the commits.

#### Trace checking

`verify` keeps the set of model states that agree with the events so far. It starts from every initial state that matches the first `init` event (or every initial state), and for each event keeps the states reached by the named step of the named copy that agree with the event's `state`. The run **conforms** if the set never becomes empty. Otherwise the result names the first event that no model step explains and why:

- the step does not exist (an unknown actor, copy or step name);
- the model does not allow that step there: its guard is false or the process is at another step (the result lists the steps that were possible);
- the step is allowed but leads elsewhere: "after `transfer`, the model has `bob = 20`; the log has `bob = 10`";
- a value does not fit its variable's type.

Invariants (`expect … always P` without temporal operators) are also checked on the way: if every state that matches the log breaks one, the run is reported as breaking it. Message loss, duplication, ignored messages and clock ticks are never logged by code, so they may happen between any two events. `--gap N` also allows up to N unlogged steps of any kind between two events, for code that logs only some steps. The state of an `end` event must be one that the logged steps lead to. `--complete` also fails a run that may lack events: it must start with `init`, finish with `end`, and number every event without leaving one out. A failing run is shown as a trace in the usual views, ending at the event that does not fit (`--json` gives Qedo View JSON). Exit status: 0 when every run conforms, 1 when one does not, 2 for a model or log error.

Trace checking checks safety only: a run that stops early conforms. Liveness and missing behaviour are what generated tests are for.

#### Test generation

`qedo tests` explores the model and writes paths that together cover it:

| `--cover` | Every … is reached by some test |
|---|---|
| `steps` | step of every actor copy that can happen, with every set of arguments |
| `states` | reachable state |
| `transitions` (default) | reachable step from every state, with every set of arguments |

`--bind FILE` also writes the adapter between the tests and the code, and `-- COMMAND` runs the project's own tests afterwards. It is a failure if one of the generated tests does not pass there. With `--check` nothing is written, and an old file is a failure.

The file holds the model's name, an `id` that changes with the tests, each variable's type (so runners can compare sets without regard to order) and the tests:

```json
{"qedo_tests": 1, "model": "Bank", "cover": "transitions", "id": "5e0c1f2a9b3d4871",
 "types": {"alice": "int", "bob": "int", "seen": {"set": "int"}},
 "tests": [{"name": "test 1", "steps": [
   {"init": true, "state": {"alice": 30, "bob": 0}},
   {"step": "transfer", "actor": "Teller", "id": 1, "state": {"alice": 20, "bob": 10}}]}]}
```

Each step's `state` is the whole state after it, without process positions and process locals. A step of an action with parameters holds its arguments by name, as in `"args": {"n": 2}`, so the parameters of an action need different names. A step marked `"open": true` has more than one possible outcome in the model; the adapter should make the code take the one in the test (for example by choosing the same value), or record the run and check it with `verify`. `--max N` caps the number of tests (default 1,000).

A runner takes an adapter with three operations: `reset(initial state)`, `run(step)` and `observe()` (the variables the code can report, by name). For each test it resets, runs each step and compares the observed variables with the expected state, reporting the first difference. Variables the adapter does not observe are not compared. Model-based tests find missing behaviour (the code refuses a step the model allows) and wrong results; trace checking finds bad interleavings that only happen under real concurrency. Use both.

---

## 9. Advanced features

| Feature | Syntax | Inspired by |
|---|---|---|
| Modules (built, [modules.md](modules.md)) | `use "lock.qed" as Lock`, `actor Client is Lock.User`, `use … with N = 4` | TLA+ `INSTANCE`, Quint modules |
| Refinement (built, [refinement.md](refinement.md)) | `refines "simple-bank.qed" where money means alice + bob` (every step maps to an abstract step or a no-op; `(progress)` also maps fairness) | TLA+ refinement |
| Patterns (built, [patterns.md](patterns.md)) | `refines "patterns/lock" where Owners means Worker, held means …`; also read-write locks, semaphores, leases, once, retry, saga and permission | PlusCal and P pattern libraries |
| Hierarchical states | `state Hungry:` blocks with `on enter` / `on exit` inside an actor, as an alternative to `process` for event-driven designs (nesting only, no history states) | Harel statecharts, P state machines |
| Trace checking (built, §8.5) | `qedo verify model.qed app.log` checks a real system's logged runs against the model and its invariants | TLA+ trace validation, P PObserve |
| Model-based testing (built, §8.5) | `qedo tests model.qed` writes test cases; runners for Go, Rust, Java/Kotlin and TypeScript drive real code through them | Quint MBT, P |
| Trace export | Qedo Trace JSON, also Quint ITF-compatible | Quint ITF |
| TLA+ export (built, [tla-export.md](tla-export.md)) | `qedo export --tla` for TLC, Apalache or TLAPS; also used to cross-check the checker | Quint, PlusCal |
| Block editor | blocks that map 1:1 to the text syntax (same AST), for classrooms | proposal 03 |
| Weighted choice (built, without the estimates) | `pick v from S weighted {a: 9, b: 1}` makes `simulate` take `a` nine times as often as `b`, for estimates such as "violated in 0.3% of runs"; exhaustive engines treat it as plain choice. A weight is a whole number from 1, the same in every step, and a value without one counts as 1. The weights divide the steps of the `pick` among its values and do not make its action more frequent | UPPAAL SMC, PRISM (simulation only) |
| REPL | `qedo repl`: load a model, run actions by name, evaluate expressions | Quint REPL |
| Breakpoints | `pause when P` in explore mode stops a simulation when P becomes true | TLA+ debugger |
| State-graph export | `qedo graph --dot`, `--json` | TLC `-dump dot` |
| Configuration search | a model with `any` initial values, `assume` and `possible`, and no actions, finds configurations (best with `engine symbolic`) | Alloy `run` |

---

## 10. Visualization

All views are linked: selecting a step in one selects it everywhere, including the source line that produced it.

| View | Shows | Best for |
|---|---|---|
| **Trace timeline** | one column per step: the action taken, the variables it changed (highlighted), the property message on the failing step | every counterexample |
| **Sequence diagram** | one lane per actor copy, messages as arrows, time downwards; the gap between two steps of a split operation is shaded | races, protocols |
| **State view** | auto-drawn current state: enums as labelled chips, ranges as numbers or bars, sets and lists as rows, maps as tables, actors as cards, channels as queues | understanding a single state |
| **Process graphs** | each process drawn as a graph of its steps, the current step highlighted | control flow, deadlock |
| **State graph** | the whole reachable graph for small models, counterexample path highlighted | teaching, small models |
| **Action table** | one row per action: guard, effect, how often it fired, never-fired rows greyed | coverage |

Interactions: scrub or play the trace; click any value to jump to the step and line that last wrote it, with stale reads flagged; lasso traces loop back with a "repeats forever" marker; deadlocks draw the wait-for cycle; **explore mode** lets you pick any enabled step at any point and branch the run by hand (the interactive simulator); a plain-English narration lists the steps ("3. `Transfer[2]` ran `start`: read `alice` = 50").

### 10.1 The `view` block

The state view is automatic. A `view` block adjusts presentation without changing the transitions or properties of the model.

```qedo
view:
    Phil as ring
    holder as edges from key to value      # draws a map as arrows
    alice, bob as bars
    light as chip colours {red: "#d33", yellow: "#eb0", green: "#2a2"}
    show total = alice + bob               # a derived value shown in every trace step (TLC ALIAS)
```

Widgets: `chip`, `number`, `bar`, `table`, `list`, `queue`, `grid`, `ring`, `edges`, `card`. No coordinates or custom drawing code in v0, so every model stays drawable.

Studio also understands these colour rules inside a `view` block.

```qedo
view:
    Colour as colours {red: "red", yellow: "amber", green: "green"}
    light as state colours {yellow: "#cf9424"}
    Go as transition {colour: "green"}
    state when light == green and walking as colour "red"
```

Type colours provide defaults. A variable palette overrides the default for
matching values. An action palette styles its transitions. A conditional
rule takes a Qedo state expression and a quoted colour. The checker evaluates
these expressions when exporting graph and trace states. Only a boolean
true matches, and the last match determines the exported state's `colour`.

### 10.2 State groups

Inside `view`, `group Name = expression` defines a named grouping for the
reachable graph. Group names are unique within a model and do not introduce
bindings in model expressions. Studio uses the first group by default.

```qedo
view:
    group Phase = Client[1].state
    group FirstClient = Client[1]
    group BothServed = Client[1].state == served and Client[2].state == served
```

Studio evaluates the expression on each stored state. Equal values form one
group. A direct actor selection uses that copy's declared variables, process
position and lifecycle flags. Evaluation failures appear in a separate
undefined group. Grouping preserves the original state IDs, transitions
and property results. Links between groups aggregate directed transitions.

Use a comma-separated list of expressions for a hierarchy. Each successive
expression partitions the states within its parent. Equal child values in
different parents form distinct groups. For example, the first rule below
groups by the first client, then by the second client's phase and finally
by the number of requests handled. The second rule groups by one tuple.

```qedo
view:
    group ByClient = Client[1], Client[2].state, Server.handled
    group Pair = (Client[1].state, Client[2].state)
```

The order of expressions is part of the specification. Which branches are
open is temporary Studio UI state.

---

## 11. Implementation (Rust + WASM)

This was the plan. What was built is simpler: `qedo-core` has the lexer, parser and AST; `qedo-checker` has the compiler, the checker, the command line, the language server and the code that compares models with implementations; `qedo-trace` is the Rust library for step events; `qedo-wasm-viz` is the binding for the browser; and `web/` uses React, CodeMirror, dagre and plain TypeScript. The README lists the folders. The plan is kept here for its reasons:

```
crates/
  qedo-syntax    lexer (logos) + indentation-aware recursive-descent parser;
                  lossless CST with spans; error recovery; precise messages
  qedo-core      AST, name resolution, type checker, state-space size estimate,
                  desugaring: processes → actions on `at`, channels → bounded queues
                  + extra actions, faults and timers → extra actions
  qedo-ir        flat transition system: packed state layout, guard/effect bytecode,
                  fairness units, property automata
  qedo-checker   BFS + fingerprint set + parent table; LTL→Büchi product with
                  fair-SCC search; symmetry; POR; simulation; pattern monitors;
                  no_std-friendly core for wasm32
  qedo-symbolic  (native) SMT encoding via z3: bounded checking, k-induction
  qedo-trace     counterexample → Trace JSON (steps, diffs, provenance, narration)
  qedo-wasm-viz  wasm-bindgen API: parse, check (streaming progress), enabled, step
  qedo-cli       qedo check | sim | test | fmt | export | monitor | gen-tests
  qedo-lsp       tower-lsp: diagnostics, hover, go-to-definition, rename, format
web/
  Svelte + TypeScript; CodeMirror 6 with a Lezer grammar; ELK.js layout; SVG
```

Key choices:
- **State encoding:** fixed-width packed bits (widths from the types); 64-bit xxh3 fingerprints in a `hashbrown` set; parent pointers for trace reconstruction.
- **Evaluation:** guards and effects compiled once to a small stack bytecode, so the hot loop never walks the AST.
- **Browser:** the checker runs in a Web Worker and streams progress every 100 ms; `wasm-bindgen-rayon` multithreading where `SharedArrayBuffer` is available; a memory cap with a clear message and abstraction hints.
- **Text is the source of truth.** Block editor, action table and diagrams are views over the AST; edits made in a diagram become text edits through spans.
- **Testing:** a corpus of models with known results, cross-checked against TLC through `--tla` export. `tla-checker` (tla-rs, MIT) is useful prior art for a Rust checker compiled to WASM.

---

## 12. Feature comparison

Legend: ✅ built in, ◐ partial / via another tool / awkward, ❌ missing. The Qedo column describes the v1.0 target, not this version: see "What is built" at the top, and §14 for when each part lands. Other tools verified against their docs in December 2026 (sources in `evaluation.md` §4).

| Feature | **Qedo** | TLA+ (TLC) | Quint | Alloy 6 | P | SPIN |
|---|---|---|---|---|---|---|
| Readable without learning math notation | ✅ | ❌ | ◐ | ◐ | ◐ | ◐ |
| Exhaustive checking in the browser | ✅ | ❌ (web explorer is an interpreter, not a checker) | ❌ | ❌ | ❌ | ❌ |
| Linked visual counterexamples | ✅ | ◐ (text traces; web explorer) | ◐ (REPL traces) | ✅ (instance visualizer) | ◐ | ◐ (xspin/ispin) |
| Shortest counterexample | ✅ | ✅ | ✅ (via verify) | ✅ | ◐ | ◐ |
| Invariants | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Step properties | ✅ (`was`) | ✅ | ✅ | ✅ (primes) | ◐ | ◐ |
| Full LTL with weak/strong fairness | ✅ | ✅ | ◐ (partial) | ✅ | ◐ (hot states) | ✅ |
| Event-sequence properties | ✅ (patterns) | ◐ (history variables) | ◐ | ✅ (past LTL) | ◐ (monitors) | ◐ (never claims) |
| Reachability witnesses / scenario tests | ✅ | ◐ | ✅ (`run`, `test`) | ✅ (`run`) | ✅ (test drivers) | ◐ |
| Automatic deadlock check | ✅ | ✅ | ◐ | ❌ | ✅ | ✅ |
| Recoverability (`always possible`, CTL `AG EF`) | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ |
| Livelock / non-progress detection | ✅ (`progress`) | ✅ (via LTL) | ◐ | ✅ (via LTL) | ✅ (hot states) | ✅ (progress labels) |
| Observer monitors with state | ✅ (`monitor`) | ◐ (history variables) | ◐ | ◐ | ✅ (spec machines) | ✅ (never claims) |
| Dynamic creation of processes | ✅ (bounded pools) | ◐ (by hand) | ◐ (by hand) | ◐ | ✅ (`new`) | ✅ (`run`) |
| Processes with explicit interleaving points | ✅ (`then`) | ✅ (PlusCal labels) | ◐ | ◐ | ✅ | ✅ |
| Channels with loss / duplication / reordering | ✅ (one option each) | ◐ (by hand) | ◐ (by hand) | ◐ | ✅ | ✅ (loss by hand) |
| Crash / restart faults | ✅ | ◐ | ◐ | ◐ | ✅ | ◐ |
| Broadcast send; defer / ignore unhandled messages | ✅ | ◐ (by hand) | ◐ (by hand) | ◐ | ◐ (defer/ignore built in, broadcast by loop) | ◐ |
| Discrete timers | ◐ | ◐ | ◐ | ◐ | ◐ | ◐ |
| Rich data (records, unions, sets, maps, lists) | ✅ | ✅ | ✅ | ✅ | ✅ | ◐ |
| Unbounded integers | ◐ (symbolic, induct) | ✅ (spec) / ◐ (TLC) | ◐ | ◐ | ◐ | ❌ |
| Symmetry reduction | ✅ (detected automatically) | ✅ (declared by hand) | ❌ | ✅ | ❌ | ◐ |
| Partial-order reduction | ✅ | ❌ | ❌ | ❌ | ◐ | ✅ |
| Random simulation | ✅ | ✅ | ✅ | ❌ | ✅ | ✅ |
| Exploration controls (state constraints, views, approximate hashing) | ✅ | ✅ (`CONSTRAINT`, `VIEW`) | ◐ | ◐ (scopes) | ◐ | ✅ (bitstate) |
| Vacuity warnings / "why not reachable" | ✅ | ❌ | ❌ | ◐ (unsat core) | ❌ | ❌ |
| REPL / interactive simulation | ✅ | ◐ (web explorer) | ✅ | ✅ (evaluator, trace forking) | ❌ | ✅ (interactive mode) |
| Symbolic (SMT/SAT) checking | ◐ (native first) | ◐ (via Apalache) | ✅ (Apalache) | ✅ | ✅ (PSym) | ❌ |
| Inductive invariants / proofs | ◐ (k-induction) | ✅ (TLAPS, Apalache) | ◐ (Apalache) | ◐ (unbounded via nuXmv) | ✅ (PVerifier) | ❌ |
| Refinement checking | ◐ (bounded) | ✅ | ◐ | ◐ | ❌ | ❌ |
| Coverage / dead actions | ✅ | ✅ | ◐ | ❌ | ◐ | ✅ (unreached code) |
| Runtime log monitoring | ✅ (`qedo verify`, §8.5) | ◐ (trace validation with TLC) | ◐ | ❌ | ✅ (PObserve) | ❌ |
| Model-based test generation | ✅ | ❌ | ✅ | ❌ | ✅ | ❌ |
| Export to other tools | ✅ (TLA+, ITF JSON) | n/a | ✅ (to TLA+) | ❌ | ❌ | ❌ |
| LSP / editor support | ✅ | ✅ | ✅ | ◐ | ✅ | ◐ |
| Plain-language errors and results | ✅ | ❌ | ◐ | ◐ | ◐ | ❌ |

**Where Qedo leads:** readability, exhaustive checking in the browser with nothing to install, linked visual traces, recoverability (`always possible`) alongside full LTL, monitors and scenarios, one-option network faults with fair loss, automatic symmetry plus POR, vacuity warnings, and precise plain-language results.

**Where it deliberately does less:** machine-checked proofs (TLAPS, PVerifier), unbounded mathematical specifications, dense real-time clocks (UPPAAL) and exact probabilistic checking (PRISM). `--tla` export hands a model that outgrows Qedo to TLC, Apalache or TLAPS; [`gap-review.md`](gap-review.md) lists every rejected feature and why.

---

## 13. Changes

### v0.4: checking real code

- New §8.5: step events in ordinary JSON logs, `qedo verify` (trace checking, in the style of TLA+ trace validation and P's PObserve) and `qedo tests` (model-based test generation, in the style of Quint/Modelator), with libraries for Go, Rust, Java/Kotlin and TypeScript that write through the host's logger.

### v0.3.1: details settled while building the checker

- Each pass of a `loop` ends a step (§3.6). Without this, the last step of one pass and the first step of the next ran as one atomic step, and Peterson's algorithm had 24 states instead of TLC's 26.
- `values(m)` is a list in key order; `first` and `last` also work on sets (§3.2).
- A run that has ended counts as progress for the livelock check (§4.6).
- In a monitor, `on Client[c] receives …` binds `c` to the copy's id (§4.7).
- A `def` inside an actor is used only inside that actor (§3.7).
- A monitor handler can watch a condition, `on [x == 2 and was x == 1]:`; it runs at most once a step (§4.7).
- `never (A sends M)` with a single event is a pattern, like a longer one.

### v0.3: gap review against other tools

Every feature of TLA+/TLC, Quint, Alloy 6, P, SPIN, UPPAAL and nuXmv was checked; [`gap-review.md`](gap-review.md) has the full table with sources and reasons. Added:

1. **Data:** tuples, set algebra, Python-style comprehensions, `closure` / `reachable` for relations, `enabled A`.
2. **Behaviour:** `assert`, bounded actor pools with `spawn`, `broadcast`, `ignore` / `defer` for unhandled messages.
3. **Properties:** `always possible P` (recoverability), `last step is E`, `progress` for livelock detection, stateful `monitor`s with `pending` (liveness) and `assert` (safety), vacuity warnings.
4. **Checker:** `explore only where`, `ignore x`, approximate hashing, simulation strategies and seeds, one counterexample per property by default, symmetry rules for liveness, statistics and "why not reachable".
5. **Tooling (advanced):** weighted choice for statistical simulation, REPL, breakpoints, state-graph export, configuration search, derived values in traces.
6. **Explicitly rejected:** dense real-time clocks, interactive theorem proving, strings, recursive data, process-algebra syntax, exact probabilistic checking.

### v0.2: generic core and precise semantics

Review goals: a generic core built from familiar concepts, and semantics precise enough to implement without guessing.

1. **Removed metaphors and child-oriented framing.** No storyboards, comics, hourglasses or "danger gaps"; standard names (trace timeline, sequence diagram, wait-for cycle). Widgets are generic (`chip`, `bar`, `ring`, `edges`) instead of `traffic light` / `lamp`. Added a glossary mapping each term to its TLA+ equivalent.
2. **One way to say each thing.** `bool` with `true`/`false` (was `yes/no` and `true/false`); actor state uses `var` like global state (was `has`); `unfair` / `strongly fair` (was `lazy`); `scenario … (impossible)` (was `story` / `forbidden story`); `view` (was `picture`).
3. **Composable properties.** One `expect "name": formula` form with ordinary temporal operators (`always`, `eventually`, `until`, `next`, `leads to`) that combine freely, replacing fixed phrases (`again and again`, `from some point always`, `whenever … then eventually`). Full LTL with fairness is now the stated target.
4. **New §5, Semantics.** Defines states, initial states, step evaluation with `pick`/`when`, enabledness, runs and stuttering at the end, fairness units, and what each engine decides.
5. **Precise grammar points.** Operator precedence table; quantifier forms must be parenthesised inside expressions (the old `conserved` example was ambiguous); guards must come before effects; runtime errors are violations, with a full list.
6. **Generic numbers.** Unbounded `int` is allowed; the explicit engine bounds it in `check`, the symbolic engine does not.
7. **Fixed semantic gaps.** Fair-loss assumption for lossy channels (without it, the old retransmission example's liveness claim was false); `sync` channels as joint steps; precise symmetry conditions (the old dining-philosophers example could not use full symmetry); `done when` and stuttering for finished runs; fairness per actor copy, not per parameter value.
8. **Examples corrected.** Actor ids are explicit (`p.id`), the dining-philosophers model declares its forks and states its safety property, the crossing example's state count is correct (4), and the lossy-network example uses separate channels and states its ordering property.
9. **Channels, faults and timers are defined by desugaring** to variables and actions, so the core stays one concept: variables plus actions.

## 14. Roadmap

| Version | Scope | Done when |
|---|---|---|
| **v0.1 Core** | parser, type checker, actions, actors, invariants, deadlock, `possible`, `always possible`, `assert`, BFS in WASM, trace timeline, statistics, CLI | §2 and §7.1 check in the browser and in CI |
| **v0.2 Concurrency** | processes, LTL + fairness, `last step is`, `progress`, lassos, symmetry, simulation (strategies, seeds), sequence diagram, provenance, explore mode, vacuity warnings | §7.2 including liveness; ~1M states/min in the browser |
| **v0.3 Distributed** | channels (broadcast, defer/ignore), faults, pools and `spawn`, timers, event patterns, monitors, scenarios, coverage, POR, `conserved`, exploration controls | §7.3; pattern monitors tested |
| **v0.4 Pro** | modules, refinement, symbolic + induction (native), configuration search, TLA+ export cross-checked against TLC, LSP, REPL, graph export | a 20-model corpus agrees with TLC |
| **v0.5 Classroom** | block editor, action table, guided exercises, share links, multicore, disk spill | new users finish five exercises unaided in a usability session |
| **v1.0** | stable syntax, docs and tutorial (trace checking and test generation arrived early, §8.5) | |

## 15. Open questions

1. **Sequential assignment inside a step.** Chosen because it reads like code; TLA+ export must translate it to simultaneous primes. Revisit after usability sessions.
2. **Weak fairness by default.** Friendlier, but different from TLA+. Keep, with the checker always naming the assumptions a result depends on.
3. **Indentation-based syntax.** Easy to read, fragile to paste. The playground re-indents on paste and `qedo fmt` is canonical.
4. **Pattern monitor cost.** Each monitor multiplies the state space; patterns are checked in separate passes by default.
5. **Symbolic engine in the browser.** z3 has a WASM build but it is large; v0.4 ships native first.
