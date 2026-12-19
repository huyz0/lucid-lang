# Proposal 05: Marble as Typed Code

> **Style:** typed programming-language syntax (Rust / TypeScript flavoured: records, enums, functions).
> **One-line pitch:** If you can read a small TypeScript or Rust program, you can read a Marble model. The checker then shows you every way it can go wrong as a playable animation.

---

## 1. Philosophy

TLA+ is powerful but asks newcomers to learn three things at once: set theory notation, temporal logic, and an unusual "an action is a predicate over primed variables" mental model. Most teenagers who code today have touched Python, JavaScript, Scratch or Roblox Lua. They already understand:

- variables and types,
- `if` / `match`,
- functions,
- "this runs, then that runs".

Marble-as-typed-code keeps those, and adds just **four new ideas**:

| New idea | Keyword | Plain-English meaning |
|---|---|---|
| State | `state { ... }` | "Everything the world remembers." |
| Action | `action name(...) when cond { ... }` | "A thing that *can* happen, if `cond` is true." |
| Rule that must always hold | `always` | "This must never be broken, in any reachable moment." |
| Thing that must eventually happen | `eventually` / `leads_to` | "Sooner or later, this has to come true." |

Design principles:

1. **Looks like code, means math.** Every construct has a precise transition-system meaning, but the surface is ordinary imperative-looking code. Assignments inside an action are *atomic*: an action is one step.
2. **Types are the state space.** Bounded types (`0..5`, enums, fixed-size collections) tell the checker exactly how big the world is. No hidden infinity, so the checker always terminates or tells you why not.
3. **Nondeterminism is explicit and named.** `any x in S` and `action foo(x: T)` mean "try every choice". This is the one genuinely new idea and gets the most teaching attention.
4. **Errors are stories.** A counterexample is a numbered sequence of steps you can scrub through like a video, not a wall of text.
5. **No hidden operators.** No `[]`, `<>`, `~>`, `\E`, `UNCHANGED`. Words only (`always`, `eventually`, `leads_to`, `any`, `all`). Unchanged is the default: if you don't assign a field, it keeps its value.

---

## 2. Syntax overview

### 2.1 Types

```rust
type Money = 0..100;                 // bounded integer range
enum Light { Red, Yellow, Green }    // finite choice
record Account { owner: Name, balance: Money }

// Built-in bounded collections
list<T, max N>        // ordered, up to N items
set<T>                // over a finite T
map<K, V>             // total map from finite K to V
```

`Int` without a range is allowed but produces a checker warning: "This number has no limit, the checker might run forever. Add a range like `0..10`."

### 2.2 Model, constants and state

```rust
model Name {
    const N: Int = 3;                // can be overridden in the checker UI with a slider

    state {
        field: Type = initial_value,
        ...
    }

    // optional: several possible starting worlds
    init {
        field = any v in 0..2;
    }
}
```

### 2.3 Actions

```rust
action name(param: Type, ...) when guard {
    field = expr;
    other.field = expr;
}
```

- The `when` guard says *when* the action is allowed. If omitted, it's always allowed.
- Parameters are **explored, not passed**: the checker tries every value of every parameter type.
- The body is executed atomically as one step. Inside the body:
  - `let x = expr;` for locals,
  - `if` / `match` for branching,
  - `for x in collection { ... }` (bounded),
  - `any x in S` for a nondeterministic pick inside the step,
  - `fail "message"` to declare the step illegal (treated as a bug report).
- Reads inside the body always see the **old** state, unless the field was already assigned earlier in the same body (sequential, like normal code). This is the deliberate choice that makes it feel like ordinary programming. Under the hood it compiles to TLA+-style "next-state relation".

### 2.4 Processes (concurrency made visible)

Concurrency bugs are the whole point of a model checker, so Marble gives them first-class syntax. A `process` is a little program with its own program counter. Each `step` label is one atomic step. Between steps, **any other process may run**.

```rust
process Worker(id: 0..2) {
    var local: Money = 0;      // per-process variable

    step read  { local = counter; }
    step write { counter = local + 1; }
}
```

This desugars to actions with a hidden `pc[id]` field. Teens can see the interleaving directly: every `step` is a "pause point" where someone else can sneak in.

### 2.5 Properties

```rust
always   name: bool_expr;                    // safety invariant
always   name: all a in accounts: a.balance >= 0;
eventually name: bool_expr;                  // liveness
leads_to name: cond_a => cond_b;             // whenever a, eventually b
never    name: bool_expr;                    // sugar for always !expr
```

Fairness is chosen per action with an attribute, defaulting to *weak fairness for processes* (the common case people actually mean):

```rust
#[fair] action tick() { ... }
#[unfair] process Lazy { ... }
```

### 2.6 Views (how it's drawn)

The visual layer is declared in the same file, so the model "comes with its own cartoon". Views are optional; without one Marble auto-draws a table of state fields plus a state graph.

```rust
view {
    lamp(light, colors: { Red: "red", Yellow: "gold", Green: "green" });
    table(accounts, columns: [owner, balance]);
    ring(philosophers, label: p => p.status);
}
```

Built-in widgets: `lamp`, `counter`, `table`, `ring`, `queue`, `grid`, `arrows` (who-holds-what), `timeline`.

---

## 3. Worked examples

### 3.1 Traffic light (the "hello world")

```rust
enum Light { Red, Green, Yellow }

model TrafficLight {
    state {
        light: Light = Red,
        cars_waiting: 0..3 = 0,
    }

    action car_arrives() when cars_waiting < 3 {
        cars_waiting = cars_waiting + 1;
    }

    action car_leaves() when light == Green && cars_waiting > 0 {
        cars_waiting = cars_waiting - 1;
    }

    #[fair]
    action change() {
        light = match light {
            Red    => Green,
            Green  => Yellow,
            Yellow => Red,
        };
    }

    // Safety: the light never jumps from Green straight to Red.
    // (expressed using `prev`, the value one step ago)
    always no_skip: !(prev.light == Green && light == Red);

    // Liveness: every waiting car eventually gets a green light.
    leads_to cars_get_green: cars_waiting > 0 => light == Green;

    view {
        lamp(light, colors: { Red: "red", Yellow: "gold", Green: "green" });
        queue(cars_waiting, icon: "🚗");
    }
}
```

What a teen learns: `state` is memory, `action` is something that can happen, `#[fair]` means "this won't be ignored forever", and the checker proves the properties for *every* order of events, not just one test run.

### 3.2 Bank transfer race condition

The classic "check then act" bug. Two transfers run at once from the same account.

```rust
type Money = 0..10;
enum Who { Alice, Bob }

model Bank {
    state {
        balance: map<Who, Money> = { Alice: 10, Bob: 0 },
    }

    // Two transfer processes, each moving 7 from Alice to Bob.
    process Transfer(id: 0..1) {
        var seen: Money = 0;

        step check {
            seen = balance[Alice];
            if seen < 7 { done; }        // not enough money, give up
        }
        step withdraw {
            balance[Alice] = seen - 7;   // BUG: uses stale `seen`
        }
        step deposit {
            balance[Bob] = balance[Bob] + 7;
        }
    }

    // Money is neither created nor destroyed (once all transfers are finished).
    always money_conserved:
        all_done() => balance[Alice] + balance[Bob] == 10;

    // Nobody goes negative (here: the type would also catch an underflow).
    always no_overdraft: balance[Alice] >= 0;

    fn all_done() -> bool { all t in Transfer: t.finished }

    view {
        table(balance, title: "Bank");
        timeline(Transfer, show: [pc, seen]);
    }
}
```

**What the checker reports:**

```
✗ Bug found after 6 steps: Bob ends up with money that never existed.

  #  who          step       Alice  Bob   note
  0  (start)                 10     0
  1  Transfer 0   check      10     0     T0 sees 10
  2  Transfer 1   check      10     0     T1 sees 10   ← both think there's enough!
  3  Transfer 0   withdraw   3      0
  4  Transfer 1   withdraw   3      0     T1 writes 10-7 = 3, overwriting
  5  Transfer 0   deposit    3      7
  6  Transfer 1   deposit    3      14    ✗ 14 doesn't fit in Money (0..10)
     (with a bigger Money type, money_conserved fails here: 3 + 14 = 17, not 10)
```

Marble actually reports the **first** thing that breaks: here the bounded type `Money` overflows at step 6, which itself is a good lesson ("Bob got money that never existed"). The fix the tutorial walks through: merge `check` and `withdraw` into one atomic step (a "lock"), rerun, all green.

### 3.3 Dining philosophers

```rust
const N: Int = 3;
type Id = 0..N-1;
enum Mood { Thinking, Hungry, Eating }

model Philosophers {
    state {
        fork_owner: map<Id, Option<Id>> = all None,   // who holds fork i
    }

    fn left(p: Id)  -> Id { p }
    fn right(p: Id) -> Id { (p + 1) % N }

    #[fair]
    process Philosopher(p: Id) {
        var mood: Mood = Thinking;

        loop {
            step get_hungry { mood = Hungry; }

            step take_left when fork_owner[left(p)] == None {
                fork_owner[left(p)] = Some(p);
            }
            step take_right when fork_owner[right(p)] == None {
                fork_owner[right(p)] = Some(p);
                mood = Eating;
            }

            step put_down {
                fork_owner[left(p)]  = None;
                fork_owner[right(p)] = None;
                mood = Thinking;
            }
        }
    }

    // Safety: two neighbours never eat at once.
    always no_shared_fork:
        all p in Id: !(Philosopher[p].mood == Eating
                       && Philosopher[right(p)].mood == Eating);

    // Deadlock freedom is checked automatically (a state with no possible step).
    // Liveness: every hungry philosopher eventually eats.
    leads_to everyone_eats:
        all p in Id: Philosopher[p].mood == Hungry => Philosopher[p].mood == Eating;

    view {
        ring(Philosopher, label: p => p.mood, between: fork_owner);
    }
}
```

**Checker output:** `✗ Deadlock after 6 steps`: each philosopher picks up their left fork. The ring view shows three philosophers each holding one fork with a red pulsing "🔒 stuck" badge. The tutorial fix: philosopher `N-1` picks up `right` first (swap two `step` lines), rerun, deadlock gone.

---

## 4. Invariants and properties, explained for a teenager

| You write | You mean | TLA+ equivalent |
|---|---|---|
| `always x >= 0` | In every moment that can ever happen, x is at least 0. | `[](x >= 0)` |
| `never a && b` | a and b are never true together. | `[]~(a /\ b)` |
| `eventually done` | On every path, at some point `done` becomes true. | `<>done` |
| `leads_to a => b` | Every time a happens, b happens later. | `a ~> b` |
| `prev.x` | The value of x one step ago. | `x` in an action predicate, with `x'` as now |
| `#[fair]` | This action can't be ignored forever if it stays possible. | `WF_vars(A)` |

Deadlock checking is on by default: "the world got stuck and nothing can happen" is always reported, unless the model says `allow_stop;`.

---

## 5. How the checker finds and shows counterexamples

### 5.1 Checking

1. **Compile** the model to a transition system: a state = struct of all fields + each process's `pc` and locals. Each action/step with each parameter choice = one labelled transition.
2. **Breadth-first search** from all initial states. BFS guarantees the **shortest** counterexample, which matters a lot for teaching (short stories are understandable).
3. **Safety** (`always`, `never`, types, `fail`, deadlock) is checked on each new state.
4. **Liveness** (`eventually`, `leads_to`) is checked after exploration: find strongly-connected components in the state graph where the goal never holds and fairness constraints are satisfied (Tarjan SCC + fairness filtering), producing a **lasso**: a prefix plus a loop that repeats forever.
5. **Symmetry reduction** when a type is marked `#[symmetric]` (e.g. philosophers are interchangeable), cutting state space by up to N!.

### 5.2 Showing

The browser UI has three panes:

```
┌───────────────┬──────────────────────────────┬────────────────────┐
│ Code          │ Picture (the `view`)         │ Steps              │
│ (highlights   │  animated widgets            │ 0 start            │
│  the line     │                              │ 1 Transfer0.check  │
│  that just    │                              │ 2 Transfer1.check ◀│
│  ran)         │                              │ ...                │
│               │ ◀◀  ◀  ▶  ▶▶   [=====o---]   │ ✗ money_conserved  │
└───────────────┴──────────────────────────────┴────────────────────┘
```

- **Scrubber:** play the bug like a video; each step highlights the code line that ran and the fields that changed (changed values flash).
- **Process lanes** (`timeline` widget): a swim-lane diagram with one lane per process; makes interleavings obvious. "T1 snuck in here" arrows.
- **Lasso view** for liveness bugs: the looping part is drawn as a circle with a ↻ "this repeats forever" label.
- **"What if" mode:** at any step, click a greyed-out alternative action to branch the story and explore by hand (a guided simulator).
- **State-graph explorer:** for small models, a force-directed graph of all states; bad states are red, the counterexample path is bold. Big models show a summary ("12,481 states, 3 bad").
- **Plain-English explanation:** every failure gets a templated sentence: "`money_conserved` broke because after Transfer 1 ran `withdraw`, Alice + Bob = 17, but it should be 10."

---

## 6. Implementation sketch (Rust + WASM)

```
marble/
├── crates/
│   ├── marble-syntax     # lexer + parser (logos + hand-written Pratt / or chumsky), CST with spans
│   ├── marble-types      # name resolution, type checking, bounded-type size computation
│   ├── marble-ir         # lowered IR: State layout, Transition list, Property list
│   ├── marble-eval       # interpreter for IR expressions & action bodies (no unsafe, deterministic)
│   ├── marble-check      # BFS explorer, state hashing, SCC liveness, symmetry
│   ├── marble-trace      # counterexample -> Trace { steps, diffs, explanations }
│   ├── marble-lsp        # language server (diagnostics, hover shows "state space size")
│   ├── marble-cli        # `marble check model.mbl`, JSON output
│   └── marble-wasm       # wasm-bindgen API for the browser
└── web/                  # TypeScript + Svelte/React; Monaco editor; SVG/Canvas widgets
```

Key decisions:

- **State encoding:** because every type is bounded, each state packs into a compact bit-vector (`Vec<u64>` or `SmallVec`). Hash with `ahash`/`xxh3`; seen-set in a `hashbrown` table. Compact states let a browser tab explore millions of states.
- **Lowering:** processes → actions with explicit `pc`; sequential assignments in an action body → a single next-state function `fn(&State, params) -> Result<Option<State>, Fail>` (guard false → `None`).
- **Evaluation:** start with a tree-walking interpreter over IR (simple, debuggable in WASM). Later: compile IR to a small register bytecode for ~5–10× speed.
- **Browser execution:** checker runs in a **Web Worker** so the UI stays smooth; streams progress (`states_found`, `depth`, `frontier`) via `postMessage`. Hard memory cap with a friendly "model too big, try N=2" message.
- **Parallelism:** native CLI uses `rayon` for parallel BFS frontier expansion; WASM build uses single thread by default, optional `wasm-bindgen-rayon` when cross-origin isolation is available.
- **Trace format (JSON):**
  ```json
  { "property": "money_conserved",
    "kind": "safety",
    "steps": [ { "action": "Transfer[1].withdraw", "span": [412, 440],
                 "changed": { "balance.Alice": [10, 3] }, "state": { ... } } ],
    "loop_start": null,
    "explanation": "..." }
  ```
  The web UI renders only from this format, so the CLI, tests, and VS Code extension all share it.
- **Errors as teaching:** compiler diagnostics use `ariadne`/`miette`-style labelled spans with beginner wording ("`balance` is a map; use `balance[Alice]` to read one entry").
- **Interop:** optional `marble export --tla` to emit TLA+ for users who graduate to TLC/Apalache.

Milestones: (1) parser + typechecker + safety BFS in CLI, (2) WASM + trace viewer, (3) processes + channels + timeline, (4) liveness + fairness, (5) views/widgets + teaching mode, (6) symmetry, POR + bytecode speed-ups, (7) SMT backend (`marble-smt` crate, Z3 native / z3.wasm) for symbolic and inductive checking, (8) refinement, trace validation, test generation.

---

## 7. Feature-rich: matching and beating existing tools

Easy syntax must not mean a toy. Below are the extra features this proposal adds so Marble covers what TLA+, PlusCal, Quint, Alloy, P, Promela/SPIN and Apalache each do best.

### 7.1 Extra language features

| Feature | Marble syntax | Borrowed from |
|---|---|---|
| Message channels (bounded, lossy, reordering options) | `channel<Msg, cap 3, lossy, unordered> net;` with `send net(m);` and `step recv when let Some(m) = receive net { ... }` | Promela `chan`, P events |
| State machines with events | `machine Door { state Open { on Close => Closed } ... }` desugars to actions | P, Statecharts |
| Modules and imports | `use std::queue::Queue;` `mod net;` | Quint, TLA+ `EXTENDS` |
| Generic models | `model Queue<T, const CAP: Int>` | Quint, Rust |
| Refinement checking | `refines Spec via { spec_field = expr, ... }` checks every behaviour is allowed by an abstract model | TLA+ refinement mappings |
| Full LTL properties | `always eventually x`, `eventually always y`, `until`, `weak_until` | TLA+, SPIN LTL |
| Structural / relational queries | `find example where all n in Node: reachable(n, root);` | Alloy `run`/`check` |
| Assumptions on constants | `assume N >= 2;` | TLA+ `ASSUME` |
| Pure helper functions and recursion (bounded) | `fn sum(xs: list<Money, max 5>) -> Int` | Quint, TLA+ `RECURSIVE` |
| Unbounded/abstract sets (symbolic backend only) | `set<Int>` without bound, quantifiers `all`/`any` | TLA+, Apalache |
| Record/enum pattern matching | `match msg { Ping{from} => ..., Pong => ... }` | Rust, Quint sum types |
| Tests and examples | `test "two deposits" { run deposit(Alice, 3); run deposit(Alice, 2); expect balance[Alice] == 5; }` | Quint `run`, P test harness |
| Ghost/history variables | `#[ghost] var history: list<Event, max 10>` (not drawn, not counted in symmetry) | TLA+ auxiliary vars |
| Faults and failure injection | `#[may_crash] process Server`, `#[byzantine]`, `lossy` channels | P, Jepsen-style models |
| Real-time / clocks (bounded) | `clock t: 0..10;` with `when t >= 3` guards | UPPAAL (timed automata, simplified) |
| Probabilities (simulation) | `action drop_msg() weight 0.1` | PRISM-lite, P simulation |

### 7.2 Extra checking engines (all behind one `marble check` command)

| Engine | When to use | Comparable to |
|---|---|---|
| Explicit-state BFS (default) | Small/medium models; gives shortest counterexamples | TLC, SPIN |
| Parallel and disk-backed BFS | Large models on desktop/CLI | TLC distributed, SPIN bitstate |
| Bitstate hashing / swarm mode | Huge models, "probably no bug" fast | SPIN bitstate, swarm verification |
| Random simulation and fuzzing | Very big or unbounded models; fast smoke test | TLC `-simulate`, Quint `run`, P systematic testing |
| Symbolic bounded model checking (SMT via Z3/cvc5 natively, z3.wasm in browser) | Unbounded integers, large parameter ranges, inductive invariants | Apalache, Quint `verify` |
| Inductive invariant checker | Proves an invariant for *all* sizes, not just N=3 | Apalache `--inductive`, Ivy |
| Partial-order reduction | Many independent processes | SPIN POR |
| Symmetry reduction | Interchangeable processes/IDs | TLC symmetry sets |
| Liveness with fairness (lasso search) | `eventually`, `leads_to` | TLC, SPIN acceptance cycles |
| Trace validation | Check a log from a real system against the model | TLA+ trace validation, P runtime monitors |

### 7.3 Tooling and visualisation

| Feature | Marble | Closest existing |
|---|---|---|
| Browser playground, zero install | yes (WASM) | Alloy4Fun (Alloy only), Quint has none built in |
| Built-in animated views declared in the model | `view { ... }` | TLA+ Animation module (manual SVG), Alloy visualiser (static) |
| Swim-lane / sequence diagrams of counterexamples | auto from processes and channels | SPIN `-M` MSC, P traces |
| Step-through debugger with "what if" branching | yes | TLA+ debugger (VS Code), Quint REPL |
| State-graph explorer | yes (small models) | TLC dot dump (manual) |
| Plain-English failure explanation | yes | none |
| REPL | `marble repl` | Quint REPL |
| LSP, formatter, VS Code extension | yes | Quint, TLA+ extension |
| Test generation (export counterexamples/paths as unit tests in Rust, TS, Python) | yes | Quint/Informal "model-based testing", P test codegen |
| Export to TLA+ / Quint | `marble export --tla`, `--quint` | Quint to TLA+ |
| Import TLA+ subset | stretch goal | none |
| Shareable links to a model + counterexample | URL-encoded, like Rust Playground | Alloy4Fun |
| Teaching mode (guided lessons, hints, challenges) | yes | none |

### 7.4 Head-to-head summary

Legend: ✅ first-class, 🟡 partial/indirect, ❌ missing.

| | Marble (this) | TLA+/TLC | PlusCal | Quint | Alloy 6 | P | Promela/SPIN | Apalache |
|---|---|---|---|---|---|---|---|---|
| Teen-readable syntax | ✅ | ❌ | 🟡 | 🟡 | 🟡 | 🟡 | 🟡 | ❌ |
| Static types | ✅ | ❌ | ❌ | ✅ | ✅ | ✅ | 🟡 | 🟡 |
| Processes with visible atomic steps | ✅ | 🟡 | ✅ | 🟡 | ❌ | ✅ | ✅ | 🟡 |
| Channels / messages | ✅ | 🟡 | 🟡 | 🟡 | 🟡 | ✅ | ✅ | 🟡 |
| Explicit-state checking | ✅ | ✅ | ✅ | 🟡 | ❌ | ✅ | ✅ | ❌ |
| Symbolic / SMT checking | ✅ | ❌ | ❌ | ✅ | ✅ (SAT) | ❌ | ❌ | ✅ |
| Full LTL + fairness | ✅ | ✅ | ✅ | 🟡 | 🟡 | 🟡 | ✅ | 🟡 |
| Refinement | ✅ | ✅ | 🟡 | 🟡 | 🟡 | ❌ | ❌ | 🟡 |
| Relational / structural queries | 🟡 | 🟡 | ❌ | ❌ | ✅ | ❌ | ❌ | ❌ |
| Built-in visualisation | ✅ | 🟡 | 🟡 | ❌ | ✅ | 🟡 | 🟡 | ❌ |
| Runs in browser | ✅ | ❌ | ❌ | ❌ | 🟡 | ❌ | ❌ | ❌ |
| Model-based test generation | ✅ | 🟡 | 🟡 | ✅ | ❌ | ✅ | 🟡 | 🟡 |
| Machine-checked proofs | ❌ (non-goal v1) | ✅ (TLAPS) | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ |

Honest gaps: no deductive proof system in v1 (TLAPS-style), and relational modelling is lighter than Alloy's. Both are listed as later research items: an export path to TLAPS via `--tla`, and a `relation` type backed by the SAT/SMT engine.

---

## 8. Strengths and weaknesses vs TLA+

### Strengths

- **Instant familiarity.** Anyone who's written JS/Python/Rust can read it on day one; no Unicode-ish operators.
- **Types catch mistakes early** and double as the state-space bound, so "how big is my model?" is answerable before checking (shown in the editor gutter).
- **`process` / `step` makes atomicity visible.** The #1 thing concurrency beginners miss is "where can I be interrupted?"; here it's literally every `step` boundary.
- **Visualization is part of the language**, not an afterthought, so every model has a picture.
- **Shortest, story-shaped counterexamples** with plain-English explanations.
- **Good tooling story:** LSP, formatter, familiar error messages, VS Code highlighting borrowed from Rust/TS grammars.

### Weaknesses / risks

- **Looks like code, so people expect code semantics.** Users may think actions run "in order" or that `process` steps are threads with real timing. Mitigation: the step-by-step visualizer, and tutorials that hammer "every possibility is tried".
- **Less mathematical power.** No unbounded sets, no refinement mappings, no TLAPS proofs. Abstract specs (e.g. "any linearizable queue") are harder to express than in TLA+'s set-theoretic style.
- **Sequential action bodies hide the primed/unprimed distinction** that experts rely on; translating complex TLA+ specs in is not 1:1.
- **Bounded-only checking** means "passes" only for the sizes you tried (same as TLC in practice, but must be communicated honestly: "No bugs found with N = 3").
- **Bigger grammar** than a minimalist DSL; more parser and type-checker work.
- **Liveness and fairness remain the hardest concept** regardless of syntax; `#[fair]` defaults help but don't eliminate confusion.

### Verdict

This style is the best fit if Marble's audience is "kids who already code a bit" and if the project wants a real language with tooling (LSP, types, imports). It pairs well with a block-based or diagram-first *front end* for younger beginners that compiles down to this same textual form.
