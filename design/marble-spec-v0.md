# Marble language specification, v0

> Status: draft v0, 2026-12-19. Concluded from the ten style proposals; see [`evaluation.md`](evaluation.md) for how and why.
> Marble is a formal modeling language in the spirit of TLA+ that a teenager can read, written in Rust and run in the browser.

**One-line pitch:** write your system like a short Python program; Marble plays every possible order of events and shows you, as a comic strip, the one where it goes wrong.

---

## 1. Principles

1. **Read it aloud.** Keywords are ordinary English words. No `/\`, `\/`, `'`, `[]`, `<>`, `~>`, `\E`, `UNCHANGED`.
2. **One new idea.** Everything looks like ordinary code except one thing: a step is atomic, and `then` marks where someone else can cut in. That is where race conditions live, and Marble makes it visible in the source.
3. **Finite and honest.** Every value has a declared, small range, so the checker always finishes. Results say exactly what was checked: "No bug found in 12,480 situations with 2 ATMs. Not a proof for 3 ATMs."
4. **Everything not changed stays the same.** No frame conditions.
5. **Every model is a picture, every bug is a story.** The browser draws the state automatically and plays back the shortest counterexample as panels, lanes and arrows tied to source lines.
6. **Beginner core, expert depth.** A teen learns the core in an afternoon (§2 to §5). Advanced features (§6) appear only when a model uses them, so the beginner never sees them and the expert never runs out of room.
7. **Generic core, no forced metaphor.** The core is plain typed variables, guarded atomic actions and actors, the same general shape as TLA+ and Quint. Metaphors from the proposals (bowls of marbles, board games, letters) are used only for teaching and pictures, never as the way you must write a model. "Marble" is the name of the tool, after marble diagrams of events on a timeline, not a modeling style.
8. **Exit ramps.** Models export to TLA+ and traces to standard JSON, so Marble is a stepping stone, not a dead end.

---

## 2. The core language

### 2.1 Shape of a file

A model is one `.marble` file. Indentation (4 spaces) groups lines. Comments start with `#`.

```marble
model "Name of the model"

const N = 3                       # a parameter; the UI shows a slider
type Colour = red | yellow | green

var light: Colour = red           # shared state, with a type and a start value
var cars: 0..5 = 0

action CarArrives:                # one atomic step
    when cars < 5                 # guard: only possible when this is true
    cars = cars + 1

always "never too many cars": cars <= 5
```

Top-level items, in any order: `model`, `const`, `type`, `var`, `def`, `action`, `actor`, `channel`, properties (§4), `story` (§4.5), `picture` (§5.4), `check` (§5.1).

### 2.2 Types and values

All types are finite. The editor shows the size of the state space the types imply ("this model has at most 6 × 4 × 2 = 48 situations per ATM").

| Write | Means | Example values |
|---|---|---|
| `0..10` | whole number in a range | `0`, `7` |
| `yes/no` | boolean | `yes`, `no` (also `true`/`false`) |
| `red \| yellow \| green` | enumeration (named in a `type`) | `red` |
| `Held(by: Phil) \| Free` | enum whose cases carry data | `Held(by: 2)`, `Free` |
| `(owner: Name, money: 0..100)` | record | `(owner: ana, money: 5)` |
| `set of T` | set over a finite type | `{}`, `{1, 2}` |
| `list of T max N` | ordered list, at most N long | `[]`, `[a, b]` |
| `map T to U` | total map from a finite type | `{a: 0, b: 3}`, `map p in Phil to 0` |
| `T or none` | optional | `none`, `ana` |
| `Phil` (an actor kind) | a reference to one actor | `Phil[2]`, `me` |

Going out of range is reported as a bug with a trace ("`balance` tried to become -20 but it must stay in 0..100"), never a crash. The checker also warns when a value *touches* the edge of its range, because the real bug might be just beyond it.

Operators: `+ - * / mod`, `== != < <= > >=`, `and or not`, `in`, `not in`. Built-ins: `len`, `sum`, `min`, `max`, `count p in S where …`, `all x in S where …`, `some x in S where …`, `add x to s`, `remove x from s`, `first`, `rest`, `append`. Ternary: `a if cond else b`. `match` over enums.

### 2.3 State

```marble
var balance: 0..100 = 100          # one start value
var mode: Colour = any             # every value is a possible start
var seen: map ATM to 0..100 = map a in ATM to 0
```

`= any` (or `= pick from S`) makes several start states; the checker tries them all.

### 2.4 Actions: atomic steps

```marble
action Name:
    when <condition>             # optional guard, must come first
    <statements>                 # all of these happen as ONE step
```

Statements: assignment `x = e` (also `x += e`, `x -= e`), `f[k] = e`, `r.field = e`; `let x = e`; `if / elif / else`; `match`; bounded `for x in S:`; `pick v from S` (nondeterministic choice: the checker branches on every value); `fail "message"` (this step is a bug).

**Semantics in one sentence (shown to learners as a cartoon):** the world starts in its start values; then, again and again, the checker picks any action whose `when` is true and runs its whole body as one step; it tries every possible choice.

Inside one step, statements run top to bottom like normal code (a later line sees an earlier assignment). The *step as a whole* is atomic: nobody else can run between its lines. A variable not assigned keeps its value.

Parameters are explored, not passed: `action Deposit(amount: 1..5):` is sugar for `pick amount from 1..5`.

### 2.5 Actors: many copies of the same thing

```marble
actor ATM count 2:               # makes ATM[1], ATM[2]
    has seen: 0..100 = 0         # private state, one copy per ATM
    action Read:
        seen = balance           # `seen` means my own copy
```

- `actor X count N` or `actor X in {ana, ben}` creates a family. Inside, `me` is the copy taking the step, `left` / `right` are ring neighbours, `X[i].field` reads another copy.
- An action inside an actor is one action *per copy*. Copies interleave in every possible order.
- Copies are interchangeable unless a property names one, so the checker applies symmetry reduction automatically.
- `actor Controller:` with no `count` is a single named actor.

### 2.6 Processes and `then`: where interleaving happens

The one idea Marble exists to teach. A `process` is a little program with its own position marker. **Each `then` is a pause point where any other actor may run.** Lines between two `then`s are one atomic step.

```marble
actor Transfer count 2:
    has a: 0..100 = 0
    process:
        a = alice                # step 1: read
        then
        alice = a - 10           # step 2: write
        bob = bob + 10
```

- `then` may carry a label (`then write`), which names the step in traces and history rules. The first step is named `start`; other unlabelled steps are named by line number.
- `when cond` at the start of a step means "wait here until this is true".
- `loop:` repeats its body forever. `if`, `for`, `match` do not create steps by themselves.
- `done` ends the process. A process that reaches the end of its body is done.
- The position marker (`Transfer[1].at`) is ordinary state: properties can use it (`Transfer[1] is at write`), and the visualizer draws it as a token moving through a statechart of the steps.
- An actor may have both a `process` and free `action`s.

Lowering: each step becomes a guarded action on `at`. This is exactly what PlusCal does, but without a separate language.

### 2.7 Helpers

```marble
def free(f: Fork) = holder[f] == none
def total = alice + bob
```

`def` is a pure, named expression (no side effects). Recursion is allowed only on a decreasing bounded argument.

---

## 3. Messages and faults

Distributed systems are about messages, so channels are built in (from P, SPIN and the actor proposals).

```marble
type Msg = Request(from: Client, amount: 1..3) | Reply(ok: yes/no)

channel net: Msg max 3 (lossy, duplicate, reorder)

actor Client count 2:
    action Ask:
        send Request(from: me, amount: 2) on net

actor Server:
    has total: 0..20 = 0
    on Request(c, amt) from net:        # a step: take one message, react
        total += amt
        send Reply(ok: yes) on net
```

- `channel c: T max N` is a bounded FIFO by default. Options: `reorder` (any message may arrive first), `lossy` (a send may vanish), `duplicate` (a message may arrive twice), `sync` (rendezvous, size 0). Each option only *adds* possible steps; nothing else changes.
- `send m on c` is blocked (the step can't happen) while `c` is full, unless the model says `when full: drop`.
- `on Pattern from c:` is an action whose guard is "a matching message is deliverable", which removes the message. Inside a process, `receive Pattern from c` waits for one.
- Per-actor mailboxes: `channel inbox per Server: Msg max 2` gives each server its own channel `inbox[s]`.
- **Faults:** `actor Server count 3 (may crash)` adds a crash step; `(may crash, restart forgetting total)` adds recovery that resets the named fields. `(may pause)` models a slow node.
- **Clocks (discrete time):** `timer t: 0..5` per actor; `after t ticks` waits; a global `tick` step advances all timers. Bounded, simple, similar in spirit to UPPAAL without dense time.

---

## 4. Properties

Every property has a quoted message; the message, not the formula, is what the counterexample shows.

### 4.1 Safety

```marble
always "money is never created": alice + bob == 100
never  "overdrawn": alice < 0
always "no skipping yellow": not (was light == green and light == red)
always "balance only goes down": balance <= was balance
```

`never P` is `always not P`. `was x` is the value of `x` just before the most recent step, giving step properties (TLA+ `[][A]_v`) with one easy word.

### 4.2 Deadlock and endings

Deadlock is always checked: a situation where no step is possible is a bug, unless it matches `done when <condition>` (or every process is done). Deadlock traces draw the wait-for ring: who is waiting on whom.

### 4.3 Liveness and fairness

```marble
eventually "the walker gets across": Walker is at across
whenever "hungry philosophers eat": Phil[p] is at hungry then eventually Phil[p] is at eating
again and again "the light keeps cycling": light == green
from some point always "the system settles": mode == stable
```

| Marble | Temporal logic |
|---|---|
| `always P`, `never P` | `[]P`, `[]~P` |
| `eventually P` | `<>P` |
| `whenever A then eventually B` | `[](A => <>B)`, i.e. `A ~> B` |
| `again and again P` | `[]<>P` |
| `from some point always P` | `<>[]P` |
| `P until Q` | `P U Q` (strong until) |
| `whenever A then next B` | `[](A => X B)` |

A free variable in a property (`p` above) is checked for every value.

**Fairness default:** every action and process step is *weakly fair* (if it stays possible, it eventually happens). This flips TLA+'s default because "why does nothing ever happen?" is the most common beginner confusion. Opt out with `action Foo (lazy):`; opt in to strong fairness with `(strongly fair)`. When a liveness result depends on a fairness assumption, the checker says so in plain words ("this only passes because Light is assumed not to stand still forever").

### 4.4 History rules (forbidden sequences of events)

From the timeline proposal: rules over *sequences of events*, which no mainstream tool offers this directly. An event is a step (`ATM[1].Read`, `Transfer[2].write`), a message (`Client[1] -> Server: Request`), or a moment (`moment where alice < 10`).

```marble
never "double withdraw": a.Withdraw then a.Withdraw  for a in ATM
never "stale write": a.Read then b.Write then a.Write  for a, b in ATM where a != b
```

`then` allows other events in between; `then right after` forbids them; `then, without X,` forbids X in the gap. Each rule compiles to a small watcher automaton run alongside the model (checked in its own pass to limit memory).

### 4.5 Reachability, stories and tests

Models that pass because *nothing can happen* are the classic beginner trap. Marble asks you to show the good path exists:

```marble
can happen "both ATMs pay": ATM[1] is done and ATM[2] is done
story "happy path": Client[1].Ask, Server receives Request, Client[1] receives Reply
forbidden story "pay twice": ATM[1].Pay, ATM[1].Pay
```

- `can happen P` passes when a witness trace exists, and the witness is drawn (like Alloy `run`, CTL `EF P`).
- `story` must be possible, `forbidden story` must be impossible. `marble test` runs all of them; they are the model's unit tests.
- **Coverage:** after every check the editor greys out actions and steps that never ran, and warns about them.

### 4.6 Conservation laws

```marble
conserved "forks are never lost": count f in Fork where holder[f] == none + 2 * count p in Phil where p is at eating
```

A linear quantity that no step changes. The checker first tries to prove it per step symbolically (each action preserves the sum), which works for any size, then falls back to exhaustive checking. From the Petri-net proposal.

---

## 5. Checking and visualization

### 5.1 The `check` block

```marble
check:
    N in 2..4                 # sweep: check every value of N
    depth up to 40            # optional bound; result says "not a proof" if hit
    symmetry: auto            # default
    engine: explore           # explore | simulate | symbolic | induct
```

### 5.2 Engines

| Engine | What it gives | Comparable to | Ships in |
|---|---|---|---|
| `explore` (default) | exhaustive BFS, **shortest** counterexample, safety, deadlock, coverage | TLC, SPIN | v0.1 |
| liveness (part of `explore`) | fair-cycle search on SCCs, lasso counterexample | TLC, SPIN acceptance cycles | v0.2 |
| symmetry reduction | canonicalises interchangeable actor copies | TLC symmetry sets | v0.2 |
| partial-order reduction | skips redundant orderings of independent steps (actors with private state make this cheap) | SPIN POR | v0.3 |
| `simulate` | thousands of random runs for big models, all properties incl. liveness on bounded lassos | TLC `-simulate`, Quint `run`, P-Checker | v0.2 |
| `symbolic` | SMT bounded model checking; integer ranges can be large | Apalache, Alloy (SAT) | v0.4 (native CLI first) |
| `induct` | inductive invariant / k-induction: a real proof for all sizes when it succeeds | Apalache `--inductive` | v0.4 |
| `conserved` | linear-algebra invariant proof | Petri-net P-invariants | v0.3 |
| disk spill, multicore | models larger than RAM; Web Worker pool in browser | TLC workers, SPIN swarm | v0.5 |

The explicit engine is the reference; every other engine is tested against it on a shared corpus.

### 5.3 What the learner sees

All views are linked: clicking a panel, lane marble or source line selects the same step everywhere.

- **Storyboard strip:** comic panels, one per step. Each panel shows the board with changed values pulsing; the last panel has a red border and the property's message.
- **Swim lanes / sequence diagram:** one lane per actor, time going down; message arrows between lanes; the "danger gap" between two steps of a split operation is shaded, which is exactly where a race slipped in.
- **Statecharts:** each process drawn as a statechart of its steps, the current position lit.
- **State graph:** for small models, the whole reachable graph, with the counterexample path highlighted.
- **Rule table:** every action as a row; rows that fired light up, rows that never fired are greyed (coverage).
- **Provenance:** click any value to jump to the step and source line that last wrote it; stale reads are highlighted ("this was 100 when ATM[2] read it, but ATM[1] changed it in panel 4").
- **Lasso traces** (liveness) loop back with "…and this repeats forever".
- **Deadlocks** draw the wait-for ring (hourglasses pointing at each other).
- **What if?** At any panel, pick a different enabled step to branch the story by hand. With no checker run, this is the interactive simulator.
- **Narration:** a numbered plain-English account of the trace ("3. ATM[2] read the balance (100). ATM[1] had already decided to pay."), generated from action names and messages.
- Honest result banners: "All 6 rules hold in all 4,812 situations (2 ATMs)." / "Stopped at depth 40: no bug found, not a proof."

### 5.4 Pictures

With no `picture` block, Marble auto-draws: enums as coloured chips, ranges as counters or bars, sets and lists as rows of tokens, maps as rows of labelled boxes, actors as lanes, channels as queues of envelopes. A `picture` block nudges it:

```marble
picture:
    light as traffic light
    Phil arranged in a circle, Fork between neighbours
    holder as arrows from Fork to Phil
    alice, bob as bars
```

Built-in widgets: `traffic light`, `counter`, `bar`, `chip`, `queue`, `table`, `grid`, `circle`, `arrows`, `lamp`. Coordinates and custom SVG are deliberately absent from v0.

---

## 6. Advanced features (opt-in, same vocabulary)

| Feature | Syntax | Inspired by |
|---|---|---|
| Modules | `use "lock.marble" as Lock`, `actor Client is Lock.User`, `with N = 4` | TLA+ `INSTANCE`, Quint modules |
| Assumptions | `assume N >= 2` | TLA+ `ASSUME`, Alloy facts |
| Refinement | `refines "simple-bank.marble" where money means alice + bob` (checked: every step maps to an abstract step or a stutter) | TLA+ refinement |
| Statechart hierarchy | `scene Hungry:` with nested scenes, `on enter` / `on exit` (nesting only; no history states) | Harel statecharts, P |
| Runtime monitoring | `marble monitor log.jsonl` checks a real system's event log against the model's history rules | P PObserve |
| Model-based testing | `marble gen-tests --lang rust,ts,python` turns traces and stories into test skeletons and drivers | Quint MBT, P |
| Trace export | Marble Trace JSON, also Quint ITF-compatible | Quint ITF |
| TLA+ export | `marble export --tla` lowers to TLA+ for TLC, Apalache or TLAPS; also used to cross-check the checker | Quint, PlusCal |
| Blocks editor | Scratch-style blocks, 1:1 with the text form (same AST) | proposal 03 |

---

## 7. Worked examples

### 7.1 Traffic light and walker (hello world)

```marble
model "Crossing"

type Colour = red | green | yellow

var light: Colour = red
var walking: yes/no = no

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
    walking = yes

action FinishWalking:
    when walking
    walking = no

never "cars and people at the same time": light == green and walking
can happen "people do get to walk": walking
```

**Result:** `never` is broken in 2 steps (StartWalking, Go). Fix: add `and not walking` to `Go`. Then all rules hold in 6 situations.

### 7.2 Bank transfer race (the "aha" model)

```marble
model "Two transfers"

var alice: 0..100 = 50
var bob: 0..100 = 50

actor Transfer count 2:
    has a: 0..100 = 0
    has b: 0..100 = 0
    process:
        a = alice
        then read_bob
        b = bob
        then write
        alice = a - 10
        bob = b + 10

always "money is never created or destroyed": alice + bob == 100
never "stale write": t.start then u.write then t.write  for t, u in Transfer where t != u
```

**Result:** broken in 6 steps. The swim lanes show Transfer[2] reading Alice inside Transfer[1]'s danger gap, and provenance highlights `a = 50` in Transfer[2] as stale. Two fixes are taught: delete the `then`s (one atomic step), or add `var lock: Transfer or none = none` with `when lock == none` / `lock = me` at the start.

### 7.3 Dining philosophers (deadlock)

```marble
model "Dining philosophers"

const N = 3
actor Phil count N:
    process:
        loop:
            when holder[left_fork(me)] == none
            holder[left_fork(me)] = me
            then take_right
            when holder[right_fork(me)] == none
            holder[right_fork(me)] = me
            then eat
            holder[left_fork(me)] = none
            holder[right_fork(me)] = none
            then think

def left_fork(p: Phil) = p
def right_fork(p: Phil) = p mod N + 1

var holder: map 1..N to Phil or none = map f in 1..N to none

whenever "every hungry philosopher eats": Phil[p] is at take_right then eventually Phil[p] is at eat
```

**Result:** deadlock in N steps; the round-table picture draws the wait-for ring. Fix: the last philosopher picks up the right fork first; then the liveness rule passes under the default fairness.

### 7.4 Lossy network (distributed)

```marble
model "At-least-once delivery"

type Msg = Data(n: 0..2) | Ack(n: 0..2)
channel net: Msg max 2 (lossy, reorder)

actor Sender:
    has next: 0..3 = 0
    action Send:
        when next < 3
        send Data(n: next) on net
    on Ack(k) from net:
        if k == next:
            next += 1

actor Receiver:
    has got: set of 0..2 = {}
    on Data(k) from net:
        add k to got
        send Ack(n: k) on net

eventually "everything arrives": Receiver.got == {0, 1, 2}
```

**Result:** passes, because `Send` is weakly fair and may resend. Mark `Send (lazy)` and the checker shows a lasso where messages are lost forever.

---

## 8. Implementation (Rust + WASM)

Cargo workspace, matching the repo scaffold (`crates/marble-core`, `marble-checker`, `marble-wasm-viz`) and splitting further as it grows:

```
crates/
  marble-syntax    lexer (logos) + indentation-aware hand-written recursive-descent
                   parser; lossless CST with spans; Elm-style error messages
  marble-core      AST, name resolution, type checker (ranges, enums, records),
                   state-space size estimate, desugaring (process/then → actions on `at`,
                   channels → bounded queues, faults → extra actions)
  marble-ir        flat transition system: packed state layout, guard/effect bytecode
  marble-checker   BFS + fingerprint set + parent table, SCC liveness with fairness,
                   symmetry canonicalisation, POR, simulation, history-rule watchers;
                   no_std-friendly core so it builds for wasm32
  marble-symbolic  (native) SMT encoding via z3, bounded + k-induction
  marble-trace     counterexample → Trace JSON (panels, diffs, provenance, narration)
  marble-wasm-viz  wasm-bindgen API: parse, check (streaming progress), step, enabled
  marble-cli       marble check | sim | test | export | monitor | gen-tests
  marble-lsp       tower-lsp server: diagnostics, hover, go-to-definition, rename, format
web/
  Svelte + TypeScript app; CodeMirror 6 editor with a Lezer grammar;
  ELK.js for statechart and lane layout; SVG rendering; share-by-URL
```

Key choices:
- **State encoding:** fixed-width packed bits (widths come from the bounded types); 64-bit xxh3 fingerprints in a `hashbrown` set; parent pointers for trace rebuild.
- **Evaluation:** guards and effects compiled to a small stack bytecode once, so the hot loop never walks the AST.
- **Browser:** checker in a Web Worker, progress streamed every 100 ms; `wasm-bindgen-rayon` multithreading where `SharedArrayBuffer` is available; memory cap with a friendly "too many situations" message and abstraction hints.
- **Single source of truth:** text. Blocks, tables and diagrams are views over the AST; diagram edits become text edits through spans.
- **Testing:** a corpus of models with known results, cross-checked against TLC via `--tla` export. Study `tla-checker` (tla-rs, MIT) as prior art for a Rust→WASM checker.

---

## 9. Feature comparison

Legend: ✅ built in, ◐ partial / via another tool / awkward, ❌ missing. Marble columns describe the target for v1.0; the roadmap says when each lands. Other tools verified against their docs in December 2026 (sources in `evaluation.md` §4).

| Feature | **Marble** | TLA+ (TLC) | Quint | Alloy 6 | P | SPIN |
|---|---|---|---|---|---|---|
| Beginner-readable syntax | ✅ | ❌ | ◐ | ◐ | ◐ | ◐ |
| Exhaustive checking in the browser | ✅ | ❌ (web explorer is an interpreter, not a checker) | ❌ | ❌ | ❌ | ❌ |
| Animated, linked visual counterexamples | ✅ | ◐ (text traces; web explorer) | ◐ (REPL traces) | ✅ (instance visualizer) | ◐ | ◐ (xspin/ispin) |
| Shortest counterexample | ✅ | ✅ | ✅ (via verify) | ✅ | ◐ | ◐ |
| Safety invariants | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Step (action) properties | ✅ (`was`) | ✅ | ✅ | ✅ (primes) | ◐ | ◐ |
| Liveness with weak/strong fairness | ✅ | ✅ | ◐ (partial) | ✅ | ✅ (hot states) | ✅ |
| Past-time / history properties | ✅ (history rules) | ◐ (history vars) | ◐ | ✅ (past LTL) | ◐ (monitors) | ◐ (never claims) |
| Automatic deadlock check | ✅ | ✅ | ◐ | ❌ | ✅ | ✅ |
| Processes with explicit interleaving points | ✅ (`then`) | ✅ (PlusCal labels) | ◐ | ◐ | ✅ | ✅ |
| Channels with loss/dup/reorder | ✅ (one word) | ◐ (by hand) | ◐ (by hand) | ◐ | ✅ | ✅ (loss by hand) |
| Crash / restart faults | ✅ | ◐ | ◐ | ◐ | ✅ | ◐ |
| Discrete timers | ◐ | ◐ | ◐ | ◐ | ◐ | ◐ |
| Rich bounded data | ✅ | ✅ | ✅ | ✅ | ✅ | ◐ |
| Unbounded data | ◐ (symbolic/induct) | ✅ (spec) / ◐ (TLC) | ◐ | ◐ | ◐ | ❌ |
| Symmetry reduction | ✅ (automatic) | ✅ (manual) | ❌ | ✅ | ❌ | ◐ |
| Partial-order reduction | ✅ | ❌ | ❌ | ❌ | ◐ | ✅ |
| Random simulation | ✅ | ✅ | ✅ | ❌ | ✅ | ✅ |
| Symbolic (SMT/SAT) checking | ◐ (native first) | ◐ (via Apalache) | ✅ (Apalache) | ✅ | ✅ (PSym) | ❌ |
| Inductive invariants / proofs | ◐ (k-induction) | ✅ (TLAPS, Apalache) | ◐ (Apalache) | ◐ (unbounded via nuXmv) | ✅ (PVerifier) | ❌ |
| Refinement checking | ◐ (bounded) | ✅ | ◐ | ◐ | ❌ | ❌ |
| Reachability witnesses / scenario tests | ✅ (`can happen`, `story`) | ◐ | ✅ (`run`, `test`) | ✅ (`run`) | ✅ (test drivers) | ◐ |
| Coverage / dead actions | ✅ | ✅ | ◐ | ❌ | ◐ | ✅ (unreached code) |
| Runtime log monitoring | ◐ (v1.0) | ❌ | ◐ | ❌ | ✅ (PObserve) | ❌ |
| Model-based test generation | ✅ | ❌ | ✅ | ❌ | ✅ | ❌ |
| Export to other tools | ✅ (TLA+, ITF JSON) | n/a | ✅ (to TLA+) | ❌ | ❌ | ❌ |
| LSP / editor support | ✅ | ✅ | ✅ | ◐ | ✅ | ◐ |
| Plain-language errors and results | ✅ | ❌ | ◐ | ◐ | ◐ | ❌ |

**Where Marble wins:** approachability, fast exhaustive checking in the browser with no install, linked visual traces, history rules and stories, one-word network faults, automatic symmetry and POR together, and honest plain-language results.

**Where it deliberately loses:** machine-checked proofs (TLAPS, PVerifier) and unbounded mathematical specifications. Covered by `--tla` export so a model that outgrows Marble moves to TLC, Apalache or TLAPS.

---

## 10. Roadmap

| Version | Scope | Done when |
|---|---|---|
| **v0.1 "Traffic light"** | parser, type checker, actions, actors, `always`/`never`, deadlock, BFS in WASM, storyboard strip, CLI | examples 7.1 and 7.2 check in the browser and in CI |
| **v0.2 "Philosophers"** | `process`/`then`, liveness + fairness, lasso view, symmetry, simulation, swim lanes, provenance, What-if mode | example 7.3 incl. liveness; 1M states/min in the browser |
| **v0.3 "Post office"** | channels, faults, sequence diagram, history rules, `can happen`, stories, coverage, POR, `conserved` | example 7.4; history rule watchers tested |
| **v0.4 "Pro"** | modules, refinement, symbolic + induction (native), TLA+ export cross-checked against TLC, LSP | 20-model corpus agrees with TLC |
| **v0.5 "Classroom"** | blocks editor, rule-table view, guided puzzles, share links, multicore, disk spill | a teen-tester session completes 5 puzzles unaided |
| **v1.0** | stabilised syntax, runtime monitoring, test generation, docs and tutorial book | |

## 11. Open questions

1. **Sequential vs simultaneous assignment inside a step.** v0 chooses sequential (it matches how the code looks); the English-style proposals preferred simultaneous. Revisit after user tests with teens.
2. **Default fairness.** Weak fairness on by default is friendlier but differs from TLA+; the TLA+ exporter must emit it explicitly.
3. **Indentation.** Friendly to read, fragile to paste. The playground auto-fixes indentation and `marble fmt` is canonical.
4. **History-rule cost.** Watchers multiply the state space; checked in separate passes by default.
5. **Symbolic engine in the browser.** z3 has a WASM build but it is large; v0.4 ships it native-first.
