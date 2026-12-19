# Proposal 06: Marble as a minimal, Python-like language

> One of ten parallel design proposals for **Marble**: a formal modeling language in the spirit of TLA+ that a teenager can read, written in Rust and visualised in the browser.
> Style assigned to this proposal: **minimal and indentation-based**. Think "PlusCal, but it looks like the Python you learned at school".

---

## 1. Philosophy

1. **If you can read a Python `for` loop, you can read a Marble model.** Indentation is structure. No braces, no `/\` and `\/`, no primes (`x'`), no `UNCHANGED`.
2. **Tiny keyword set.** 18 keywords in total, and most of them already mean the right thing in English. A beginner's cheat sheet fits on one index card.
3. **A model is a story about marbles in boxes.** State is a handful of named boxes (variables). An action picks marbles up and moves them. A rule (invariant) says something that must *always* be true about the boxes. The checker shakes the bag in every possible order and tells you if a rule ever breaks.
4. **Every step is atomic unless you say otherwise.** An `action` runs as one indivisible step. Concurrency bugs appear exactly where you split work across several steps, which is where they appear in real life.
5. **The error message is a comic strip.** When a rule breaks, you get a short, numbered, animated trace of boxes changing, not a wall of text.
6. **No hidden maths, but no lies either.** Under the hood Marble is a labelled transition system with temporal properties, the same thing TLA+ checks. The surface hides notation, not meaning.

### The whole keyword list

```
model   var     const   action   process   when    then
always  eventually  never   leads_to   pick   from   in
if      else    for     and/or/not (operators, not counted)
```

(`def` and `return` exist for pure helper functions, but a first model never needs them.)

---

## 2. Syntax in one page

```marble
model Name                      # one model per file

const N = 3                      # fixed for a run, can be overridden in the UI
var  x = 0                       # a box with a starting value
var  queue = []                  # values: ints, bools, strings, lists, sets {}, maps {k: v}, records (a: 1, b: 2)

action Increment:                # one atomic step
    when x < N                   # guard: the step is only possible if this is true
    x = x + 1                    # plain assignment; everything not assigned stays the same

action Reset:
    when x == N
    x = 0

always x <= N                    # invariant: true in every reachable state
eventually x == N                # liveness: every run gets here at some point
```

Rules:

| Concept | Marble | TLA+ equivalent |
|---|---|---|
| State variable | `var x = 0` | `VARIABLE x` + `Init == x = 0` |
| Guard | `when cond` | `cond /\ ...` |
| Update | `x = x + 1` | `x' = x + 1` (and `UNCHANGED` for the rest, automatic here) |
| Choice (non-determinism) | `pick v from S` | `\E v \in S : ...` |
| Atomic step | `action Name:` | a disjunct of `Next` |
| Multi-step process | `process Name in S:` + `then` | PlusCal `process` with labels |
| Invariant | `always P` / `never P` | `[]P` / `[]~P` |
| Liveness | `eventually P`, `P leads_to Q` | `<>P`, `P ~> Q` |
| Fairness | `action Foo (fair):` | `WF_vars(Foo)` |

### Choice

`pick` is the only source of non-determinism inside an action. The checker tries **every** choice.

```marble
action Deposit:
    pick amount from 1..5
    balance = balance + amount
```

An action with a parameter is sugar for a `pick`: `action Move(p in Players):` tries every player.

### Processes and `then`

A `process` is a little program that runs one *step* at a time. Each `then` marks where another process is allowed to cut in. This is the one idea a learner has to absorb, and it is the idea the whole language exists to teach.

```marble
process Worker in {"A", "B"}:
    var tmp = 0                  # local box, one per worker
    tmp = counter                # step 1: read
    then
    counter = tmp + 1            # step 2: write
```

Each worker gets an automatic program counter (`Worker["A"].at`) that the visualiser shows as a moving token.

`when` inside a process means "wait here until this is true". `loop:` repeats forever. `if`/`else` and `for` work as in Python and do not create steps on their own.

### Properties

```marble
always total == 100                       # safety
never  len(eating) > 1 and ...            # same as always not (...)
eventually light == "green"              # liveness (needs fairness to be meaningful)
hungry(p) leads_to eating(p)  for p in Phils   # quantified leads-to
```

Properties can have a name and a friendly message that is shown in the counterexample:

```marble
always "money is never created or destroyed": alice + bob == 100
```

---

## 3. Worked examples

### 3.1 Traffic light

```marble
model TrafficLight

var light = "red"

action Go (fair):
    when light == "red"
    light = "green"

action Slow (fair):
    when light == "green"
    light = "yellow"

action Stop (fair):
    when light == "yellow"
    light = "red"

always light in {"red", "yellow", "green"}
never  light == "green" and light == "red"      # trivially true, a good first "rule"
eventually light == "green"
```

What the learner sees: three circles connected in a loop in the **state graph** panel, a light icon that changes colour as you step, and three green ticks. Then the exercise: add a pedestrian button and a rule "never green while people are walking".

```marble
var walking = false

action PressButton:
    when light == "red" and not walking
    walking = true

action Crossed:
    when walking
    walking = false

never "cars and people at the same time": light == "green" and walking
```

The checker finds it in 3 steps: `PressButton`, `Go`. The fix (`when light == "red" and not walking` on `Go`) is one line.

### 3.2 Bank transfer race condition

```marble
model BankTransfer

var alice = 50
var bob   = 50

process Transfer in {1, 2}:          # two transfers run at the same time
    var a = 0
    var b = 0
    a = alice                        # read Alice's balance
    then
    b = bob                          # read Bob's balance
    then
    alice = a - 10                   # write back
    bob   = b + 10

always "money is never created or destroyed": alice + bob == 100
never  alice < 0
```

The checker reports:

```
✗ Rule broken: "money is never created or destroyed"
  alice + bob == 100   was   40 + 70 = 110   (expected 100)

  Step 1  Transfer 1   a = alice        → a₁ = 50
  Step 2  Transfer 2   a = alice        → a₂ = 50
  Step 3  Transfer 1   b = bob          → b₁ = 50
  Step 4  Transfer 1   write            → alice = 40, bob = 60
  Step 5  Transfer 2   b = bob          → b₂ = 60
  Step 6  Transfer 2   write            → alice = 40, bob = 70   ← boom
```

In the browser this is a timeline with two lanes (one per transfer), coloured blocks for each step, and the two balance boxes filling and draining like jars of marbles. The "aha": Transfer 2 read Alice *before* Transfer 1 wrote her back.

The fix teaches atomicity by deleting the `then`s and turning it into one `action`, or teaches locks:

```marble
var lock = none

process Transfer in {1, 2}:
    when lock == none                # wait for the lock
    lock = self
    then
    alice = alice - 10
    bob = bob + 10
    lock = none
```

### 3.3 Dining philosophers

```marble
model DiningPhilosophers

const N = 3
const Phils = 0..N-1

var fork = {i: none for i in Phils}          # who holds each fork

def left(p):  return p
def right(p): return (p + 1) % N

process Phil in Phils:
    loop:
        when fork[left(self)] == none        # pick up left fork
        fork[left(self)] = self
        then
        when fork[right(self)] == none       # pick up right fork
        fork[right(self)] = self
        then                                 # eat (this step is "eating")
        fork[left(self)] = none
        fork[right(self)] = none

never "deadlock": stuck                       # built-in: no action is possible
always for p in Phils: not (fork[left(p)] == p and fork[right(p)] != p and Phil[p].at == "eat")
```

`stuck` is a built-in boolean that is true when no action or process step can run. The checker finds the classic trace in 3 steps (every philosopher grabs the left fork). The visual is a round table: plates, forks drawn as sticks that jump into a philosopher's hand, and the table turns red when nobody can move.

Fix exercise: make the last philosopher pick up the right fork first.

```marble
        var first  = right(self) if self == N-1 else left(self)
        var second = left(self)  if self == N-1 else right(self)
```

---

## 4. How the checker finds and shows counterexamples

### Checking

1. **Breadth-first search** over all reachable states (same as TLC's default). BFS gives the **shortest** counterexample, which matters a lot for teaching: a 3-step story beats a 40-step one.
2. States are hashed (64-bit fingerprint) into a seen-set. Symmetry reduction is opt-in with `const Phils = symmetric 0..N-1`.
3. Safety (`always`, `never`, `stuck`) is checked on every new state.
4. Liveness (`eventually`, `leads_to`) is checked after exploration by finding strongly connected components in the state graph that violate the property under the declared fairness (Tarjan's SCC, then lasso extraction).
5. Hard budget: by default stop at 1,000,000 states and say so plainly ("I checked 1,000,000 situations and found no problem, but I didn't finish. Try a smaller N.").

### Showing

The browser UI has four panels, all driven by the same trace:

| Panel | What it shows |
|---|---|
| **Code** | The model, with the line that runs in the current step highlighted. |
| **Boxes** | Every variable as a labelled box. Numbers are jars of marbles, sets are bags, maps are rows of boxes, process `at` is a token on a mini flowchart. Changed boxes glow. |
| **Timeline** | One lane per process (or one lane for plain actions). Each step is a block; click to jump. A slider scrubs the trace. |
| **State graph** | The explored graph (sampled when large). The counterexample path is drawn in red. Lasso loops for liveness bugs are drawn as a circle. |

Optional **picture blocks** let a model draw itself, with a tiny declarative scene format:

```marble
draw:
    for p in Phils:
        circle at ring(p, N) label p colour ("red" if stuck else "white")
    for i in Phils:
        stick from ring(i, N) to ring(fork[i] ?? i, N)
```

Ships with shapes (circle, box, stick, text, light) and layouts (row, grid, ring). No CSS, no coordinates needed for the common cases.

A teacher mode turns any trace into a "what happens next?" quiz: the UI hides the next state and asks the student to predict it.

---

## 5. Feature-rich by design: the "power layer"

The beginner surface above is the first 20%. Everything below is opt-in and uses the same indentation style, so a learner never meets it until they need it. The goal is to **match or beat every mainstream tool on features** while keeping the day-one syntax unchanged.

### 5.1 Messaging and channels (P, Promela)

```marble
channel inbox: queue of Msg (capacity 2, lossy, reorder)    # bounded FIFO; faults are flags

process Client:
    send inbox, ("ping", self)
    then
    receive reply from inbox when reply.to == self           # blocks until a matching message
```

`lossy`, `reorder`, `duplicate` are built-in network fault switches, so distributed-protocol models (Raft, two-phase commit) need no hand-written network code. Unbounded channels are allowed with a depth bound on the checker.

### 5.2 Fairness and richer temporal logic (TLA+)

- `(fair)` is weak fairness, `(strong fair)` is strong fairness, per action or per process.
- Full LTL operators in readable form: `always`, `eventually`, `leads_to`, `always eventually` (infinitely often), `eventually always` (stabilises), `until`, `next`.
- `enabled(Action)` built-in, same meaning as TLA+'s `ENABLED`.
- **Action properties**: `always step: balance_after >= balance_before` lets you constrain transitions, like TLA+'s `[][A]_v`. Old/new values are written `old x` and `x`.

### 5.3 Refinement (TLA+'s super-power)

```marble
model QueueImpl implements Queue:      # Queue is another .mbl file
    map items = buffer[head:tail]      # refinement mapping
```

The checker verifies that every step of `QueueImpl` is either a step of `Queue` or a stutter. Counterexamples show both models side by side, with the abstract step that "should" have happened.

### 5.4 Structural / relational modelling (Alloy)

```marble
sig Person
sig Group: members: set of Person

fact: for g in Group: len(g.members) >= 1
find example where some p in Person: not any(p in g.members for g in Group)   # "run" in Alloy
check for 4: no g in Group: g in g.members                                    # bounded "check"
```

`sig`/`fact`/`find` are backed by a SAT encoding (see 5.5) and render as a node/edge diagram, like the Alloy visualiser, using the same `draw:` system.

### 5.5 Multiple engines (TLC, Apalache, SPIN, Alloy)

| Engine | Use | Backend |
|---|---|---|
| `explore` | exhaustive BFS, shortest traces, safety + liveness | native Rust, in WASM and CLI |
| `simulate` | random walks, millions of steps, huge models | native Rust |
| `swarm` | many randomised DFS runs with different orderings (SPIN swarm) | CLI, multi-core |
| `symbolic` | bounded model checking and k-induction over SMT, unbounded ints, inductive invariant checking (Apalache) | CLI with Z3/cvc5; z3.wasm in the browser for small models |
| `relational` | Alloy-style instance finding | SAT (varisat / CaDiCaL bindings) |

Reductions: symmetry sets, **partial-order reduction** for processes (SPIN-style, safe because `then` boundaries are explicit), state constraints (`limit len(queue) <= 3`), and view abstraction (`view (alice, bob)` hashes only those).

### 5.6 Types, modules and tooling (Quint, P)

- Optional type annotations with full inference: `var balance: int 0..100 = 50`. Types are checked before running, Quint-style.
- Enums and tagged unions: `type Light = Red | Yellow | Green`, `match` with exhaustiveness checks.
- Modules: `import queue`, `from raft import Log`, parameterised instances `use Queue(capacity = 3) as Q`.
- Standard library: sets, sequences, maps, bags, `sum`, `min`, `max`, `sorted`, quantifiers `any`/`all`.
- **REPL** (`marble repl`) and an in-browser console to fire actions by hand.
- **LSP server** (hover types, go-to-definition, inline "this step is atomic" hints) for VS Code and the web editor.
- **Formatter** (`marble fmt`), canonical.
- **Test blocks**: `test "transfer works": run Transfer(1) to end; assert alice == 40` (Quint `run`).
- **Trace export** in ITF JSON (Quint/Apalache interop) and TLA+ trace format; **TLA+ export** of the lowered IR so serious users can hand a model to TLC/TLAPS.
- **Model-based testing**: `marble gen-tests --target rust|ts|python` emits traces as test cases against a real implementation through a small adapter, like P's test harness and Quint connect.
- **Coverage report**: which actions and lines were never enabled, highlighted in red in the editor (catches vacuous models).
- **Shareable playground links**: model + constants + trace encoded in the URL.

### 5.7 Feature comparison

✓ = built-in, ◐ = partial or via add-on, ✗ = not available.

| Feature | **Marble** | TLA+/TLC | PlusCal | Apalache | Quint | Alloy 6 | P | Promela/SPIN |
|---|---|---|---|---|---|---|---|---|
| Beginner-readable syntax | ✓ | ✗ | ◐ | ✗ | ◐ | ◐ | ◐ | ◐ |
| Automatic frame (no `UNCHANGED`) | ✓ | ✗ | ✓ | ✗ | ✗ | ✗ | ✓ | ✓ |
| Processes with visible interleaving points | ✓ (`then`) | ✗ | ✓ (labels) | ✗ | ✗ | ✗ | ✓ (machines) | ✓ |
| Message channels + network faults | ✓ | ✗ | ◐ | ✗ | ✗ | ✗ | ✓ | ✓ (no faults) |
| Safety invariants | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Liveness + weak/strong fairness | ✓ | ✓ | ✓ | ◐ | ◐ | ✓ | ✓ | ✓ |
| Action (step) properties | ✓ | ✓ | ✓ | ✓ | ◐ | ✓ | ◐ | ◐ |
| Refinement checking | ✓ | ✓ | ✓ | ◐ | ✗ | ◐ | ✗ | ✗ |
| Explicit-state exhaustive | ✓ | ✓ | ✓ | ✗ | ✓ | ✗ | ✓ | ✓ |
| Symbolic / SMT bounded checking | ✓ | ✗ | ✗ | ✓ | ✓ | ✗ | ✗ | ✗ |
| Inductive invariant checking | ✓ | ◐ | ✗ | ✓ | ✓ | ✗ | ✗ | ✗ |
| Relational instance finding | ✓ | ✗ | ✗ | ✗ | ✗ | ✓ | ✗ | ✗ |
| Random simulation | ✓ | ✓ | ✓ | ◐ | ✓ | ✗ | ✓ | ✓ |
| Partial-order reduction | ✓ | ✗ | ✗ | ✗ | ✗ | ✗ | ◐ | ✓ |
| Symmetry reduction | ✓ | ✓ | ✓ | ✗ | ✗ | ✓ | ✗ | ◐ |
| Static types | ✓ (inferred) | ✗ | ✗ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Unit tests / runs in the model | ✓ | ✗ | ✗ | ✗ | ✓ | ◐ | ✓ | ✗ |
| Model-based test generation | ✓ | ◐ | ◐ | ◐ | ✓ | ✗ | ✓ | ◐ |
| REPL | ✓ | ◐ | ✗ | ✗ | ✓ | ◐ | ✗ | ✗ |
| LSP / editor support | ✓ | ✓ | ✓ | ✓ | ✓ | ◐ | ◐ | ◐ |
| Runs fully in the browser | ✓ | ✗ | ✗ | ✗ | ◐ | ✗ | ✗ | ✗ |
| Animated, code-linked counterexamples | ✓ | ◐ | ◐ | ✗ | ◐ | ✓ (instances) | ◐ | ◐ |
| User-defined visual scenes (`draw:`) | ✓ | ◐ (animation module) | ✗ | ✗ | ✗ | ◐ (themes) | ✗ | ✗ |
| Coverage of actions/lines | ✓ | ✓ | ✓ | ✗ | ✗ | ✗ | ◐ | ✓ |
| Machine-checked proofs | ✗ | ✓ (TLAPS) | ✓ (TLAPS) | ✗ | ✗ | ✗ | ✗ | ✗ |
| Interop / export | TLA+, ITF | — | TLA+ | ITF | ITF, TLA+ | — | C#/C | C |

Marble's honest gap is **deductive proofs**: TLAPS has no counterpart. The plan is to export the lowered model to TLA+ so a team can move to TLAPS if they need proofs, rather than build a prover.

---

## 6. Rust / WASM implementation sketch

```
marble/
  crates/
    marble-syntax/    # lexer (indent → INDENT/DEDENT tokens), parser (hand-written, recursive descent), AST, spans
    marble-check/     # name resolution, type inference (simple: int, bool, str, set, list, map, record, none)
    marble-ir/        # lowers processes to plain guarded actions with explicit pc variables
    marble-eval/      # interpreter over the IR; Value enum with structural hashing
    marble-mc/        # BFS explorer, fingerprint set, SCC liveness, POR, symmetry, simulation, trace reconstruction
    marble-smt/       # symbolic engine: BMC + k-induction via Z3/cvc5 (CLI) or z3.wasm (browser)
    marble-sat/       # relational engine for sig/fact/find (Alloy-style)
    marble-lsp/       # language server (tower-lsp)
    marble-export/    # TLA+ and ITF trace export, test generation
    marble-cli/       # `marble check model.mbl`, `marble trace --json`
    marble-wasm/      # wasm-bindgen API: parse, check (streaming progress), step, trace
  web/                # TypeScript + Svelte (or Solid) UI; canvas/SVG renderer for boxes, timeline, graph
```

Key decisions:

- **Indentation lexer** in the style of CPython: a stack of indent widths emits `INDENT`/`DEDENT`. Tabs are an error with a friendly message.
- **Processes are sugar.** `marble-ir` turns each `process` into a set of actions guarded by `pc[self] == "label_k"`. Each `then` boundary is a label; the user never sees labels unless they name them (`then "eat"`). This keeps the model checker tiny: it only ever sees guarded atomic actions, exactly like TLA+'s `Next`.
- **Values** are an enum (`Int(i64)`, `Bool`, `Str(Rc<str>)`, `Set(BTreeSet)`, `List(Vec)`, `Map(BTreeMap)`, `Record`, `None`). Ordered collections give canonical hashing for free.
- **State** is a `Vec<Value>` indexed by variable slot; fingerprint with `ahash`/`xxh3`.
- **Explorer** runs in a Web Worker so the UI never freezes; it streams progress (`states`, `depth`, `queue`) every 50 ms. Native CLI uses `rayon` for parallel BFS by level.
- **Trace format** is JSON: a list of `{action, process, line, state, changed}` records. The UI is a pure function of this, so traces can be saved, shared as URLs, and embedded in lessons.
- **Error messages** are first-class: every diagnostic has a span, a plain-English sentence, and where possible a "did you mean" fix (using `ariadne`/`miette`-style rendering in the CLI and inline squiggles in the web editor via CodeMirror 6).
- Size target: the WASM bundle under 500 KB gzipped so the playground loads instantly on a school Chromebook.

Roadmap: (1) parser + interpreter + random simulation, (2) BFS safety checker + trace UI, (3) processes/`then` + channels, (4) liveness + fairness, (5) `draw:` blocks, (6) symmetry, POR and parallel BFS, (7) types, modules, REPL, LSP, tests, (8) refinement, (9) symbolic and relational engines, TLA+/ITF export.

---

## 7. Strengths and weaknesses vs TLA+ and friends

### Strengths

- **Readable on first contact.** A teenager who knows basic Python reads every example above without a glossary. TLA+'s `/\`, `\/`, `'`, `UNCHANGED`, `[f EXCEPT ![x] = y]` are each a separate wall.
- **Frame problem solved by default.** Variables you don't assign stay the same, which removes TLA+'s most common beginner bug (forgotten `UNCHANGED`).
- **Concurrency is the central teaching idea.** `then` makes interleaving visible in the source code itself; you can point at exactly where another process can cut in.
- **Shortest, visual counterexamples** with a code-highlight + boxes + timeline view, rather than TLC's text trace.
- **One file, zero config.** No separate `.cfg` file; constants live in the model and can be tweaked with sliders in the UI.
- **Small implementation.** Because processes lower to guarded actions, the core checker is a few thousand lines of Rust.

### Weaknesses

- **No deductive proofs.** No TLAPS equivalent; infinite-state reasoning is limited to what SMT bounded checking and k-induction can do. Export to TLA+ is the escape hatch.
- **Indentation is fragile in copy/paste** (forums, chat apps, slides). Mitigation: the playground auto-fixes indentation and the formatter is canonical.
- **"Looks like Python" sets false expectations.** Learners may expect sequential semantics, side effects in helper functions, or unbounded loops to work. Helpers are pure; `loop:` inside a process is about steps, not CPU. Diagnostics need to explain this carefully.
- **Big surface for a "minimal" language.** The power layer (channels, refinement, `sig`, engines) roughly doubles the keyword count. Mitigation: the beginner set stays 18 keywords, power keywords are only reserved inside files that opt in with `use advanced`, and the playground hides them.
- **Many engines means many implementations to keep consistent.** The explicit-state engine is the reference; others are tested against it on a shared corpus of models.
- **State explosion is still real.** Friendly syntax doesn't make N=10 dining philosophers cheap. The UI has to teach small models and symmetry.
- **Two ways to model concurrency** (`action` vs `process`) could confuse. Mitigation: lessons start with `action` only, and `process` arrives in lesson 3 together with the race condition that motivates it.

---

## 8. One-line verdict

Marble-minimal bets that the fastest route to "I get formal methods" is **Python-shaped code plus one new idea (`then`)**, with the checker's output drawn as an animated comic strip. It keeps a language a 14-year-old can read on day one, then grows into a toolkit that matches TLA+, Quint, Alloy, P and SPIN feature for feature, except machine-checked proofs.
