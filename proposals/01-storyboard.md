# Proposal 01: Marble as a Storyboard

> **Style:** storyboard and state machine (statecharts made of scenes and transitions)
> **One-line pitch:** You draw a comic strip of your system. Marble plays every possible comic strip and shows you the one where things go wrong.

---

## 1. Philosophy

TLA+ asks you to think in predicates over primed variables (`x' = x + 1`). That works well for experts and is hard for everyone else. Most people already understand systems as **stories**: "the light is red, then it turns green, then yellow". Comics, flowcharts, video game levels and board games all work this way.

Marble-Storyboard is built on four ideas a teenager already has:

| Everyday idea | Marble word | TLA+ equivalent |
|---|---|---|
| A character in the story | `actor` | a process / part of the state |
| Where the character is right now | `scene` | a value of a control-state variable |
| Something the character carries or remembers | `has` | a state variable |
| Moving from one panel to the next | `when ... go ...` | an action (`Next` disjunct) |
| A rule that must never break | `never` / `always` | an invariant |
| Something that must eventually happen | `eventually` | a liveness property |

Design rules for the language:

1. **Every model is a picture.** Each `actor` is a statechart. The source code and the diagram are two views of the same thing, and editing either one updates the other.
2. **Plain words, no symbols you can't say aloud.** `and`, `or`, `not`, `is`, `becomes`. No `/\`, `\/`, `'`, `[]`, `<>`.
3. **A step is one panel.** In one step exactly one transition fires. That is the whole concurrency model, and it is the same as TLA+'s interleaving semantics.
4. **Bugs are replays.** A counterexample is not a text dump. It is a storyboard: a row of panels you can step through, with the broken rule shown in red.
5. **Finite by default.** Every `has` value must have a small, declared range so the checker always finishes. Bigger models are opt-in.

---

## 2. Syntax

### 2.1 Overall shape

```marble
story "Name of the model"

  # shared things every actor can see
  world has
    counter: 0..3 = 0

  actor Name [count N]
    has
      local: kind = start
    starts in SceneA

    scene SceneA
      when <condition>
        do <changes>
        go SceneB          # optional, stay in scene if absent
      when ...

    scene SceneB ...

  rules
    never <condition>              "message shown when broken"
    always <condition>             "message"
    eventually <condition>         "message"
    whenever <A> then eventually <B>  "message"

  check
    steps up to 50
    fair  Name                     # optional fairness
```

### 2.2 Grammar (EBNF, simplified)

```ebnf
story      = "story" STRING block(item) ;
item       = world | actor | kinds | rules | check ;
kinds      = "kind" IDENT "is" IDENT { "|" IDENT } ;      (* enums *)
world      = "world" "has" block(var) ;
actor      = "actor" IDENT [ "count" INT ] block(actor_item) ;
actor_item = "has" block(var) | "starts" "in" IDENT | scene ;
var        = IDENT ":" type "=" expr ;
type       = INT ".." INT | IDENT | "yes/no" | "list of" type "max" INT
           | "set of" type ;
scene      = "scene" IDENT [ "(" "waiting" | "done" ")" ] block(transition) ;
transition = "when" expr [ "pick" IDENT "from" expr ]
             block( { "do" change } [ "go" IDENT ] ) ;
change     = target "becomes" expr | target "+=" expr | target "-=" expr
           | "add" expr "to" target | "remove" expr "from" target ;
rules      = "rules" block(rule) ;
rule       = ("never" | "always" | "eventually") expr STRING
           | "whenever" expr "then" "eventually" expr STRING ;
check      = "check" block( "steps up to" INT | "fair" IDENT | "start" ... ) ;
expr       = ordinary arithmetic, comparisons, and/or/not,
             "X is in Scene", "any A where ...", "every A where ...",
             "count of A where ...", "me", "left neighbour", "right neighbour" ;
```

Indentation is significant (like Python), so there are no braces or semicolons to forget.

### 2.3 Key semantics, in one paragraph each

- **State** = the scene of every actor + every `has` value (world and local).
- **A step** picks any one enabled `when` from any one actor instance and applies all of its `do` lines *at once* (all right-hand sides read the old values, like TLA+ primes, but nobody has to write a prime).
- **`actor X count 5`** makes five copies, `X#1` .. `X#5`. Inside, `me` is the current copy. `left neighbour` / `right neighbour` wrap around (handy for rings).
- **`pick v from S`** is non-determinism: the checker tries every choice.
- **Hierarchy (statecharts):** a scene may contain sub-scenes. `go Parent` enters the parent's first sub-scene; a `when` on a parent fires from any sub-scene. This keeps big models readable without changing the semantics.
- **Deadlock:** a state where no `when` is enabled and not every actor is in a scene marked `(done)` is reported as a bug automatically.

---

## 3. Worked examples

### 3.1 Traffic light (the "hello world")

```marble
story "Traffic light at a crossing"

  kind Colour is red | green | yellow

  actor Light
    starts in Red
    scene Red
      when button_pressed or timer_done
        go Green
    scene Green
      when timer_done
        go Yellow
    scene Yellow
      when timer_done
        go Red

  actor Walker
    starts in Waiting
    scene Waiting
      when Light is in Red
        go Crossing
    scene Crossing
      when true
        go Across
    scene Across (done)

  world has
    button_pressed: yes/no = no
    timer_done: yes/no = yes      # timer is abstract: always may tick

  rules
    never Walker is in Crossing and Light is in Green
          "A walker is on the road while cars have green!"
    eventually Walker is in Across
          "The walker never got across."

  check
    steps up to 20
    fair Light
```

**What Marble finds:** the `never` rule *fails*. Storyboard shown to the user:

```
 Panel 1            Panel 2              Panel 3
┌──────────────┐   ┌──────────────┐    ┌──────────────┐
│ Light: RED   │ → │ Light: RED   │ →  │ Light: GREEN │  ✖ rule broken
│ Walker: wait │   │ Walker: CROSS│    │ Walker: CROSS│
└──────────────┘   └──────────────┘    └──────────────┘
   Walker starts      Light changes while
   crossing           walker is still on the road
```

The fix a student writes: the light may only leave `Red` when `Walker is not in Crossing`. Re-run, all green ticks. This is the whole learning loop in 2 minutes.

### 3.2 Bank transfer race condition

Two ATMs withdraw from one account. Each reads the balance, then writes it later. This is the classic lost-update bug.

```marble
story "Two cash machines, one account"

  world has
    balance: 0..100 = 100
    paid_out: 0..200 = 0

  actor ATM count 2
    has
      seen: 0..100 = 0
      amount: 0..100 = 60
    starts in Idle

    scene Idle
      when true
        do seen becomes balance         # step 1: read
        go Checking

    scene Checking
      when seen >= amount
        go Paying
      when seen < amount
        go Refused

    scene Paying
      when true
        do balance becomes seen - amount   # step 2: write (stale!)
        do paid_out += amount
        go Finished

    scene Refused (done)
    scene Finished (done)

  rules
    always balance + paid_out = 100
          "Money appeared out of nowhere!"
    never balance < 0
          "The account went negative."

  check
    steps up to 20
```

**Counterexample storyboard** (6 panels, actors are columns, so you see interleaving as a "swim-lane comic"):

```
           ATM#1            ATM#2            world
Panel 1   Idle             Idle             balance 100, paid 0
Panel 2   Checking seen=100                 
Panel 3                    Checking seen=100
Panel 4   Paying                            
Panel 5                    Paying
Panel 6   Finished                          balance 40, paid 60
Panel 7                    Finished         balance 40, paid 120   ✖
          "Money appeared out of nowhere!"  40 + 120 ≠ 100
```

The visualiser highlights `seen=100` in ATM#2 at panel 3 in orange with the tooltip *"this value is stale from panel 6 on"*, because Marble tracks which reads were overwritten. That single highlight teaches what a race condition is better than a paragraph.

**Fix in the language:** merge read and write into one `when` (one panel = atomic), or add a `world has lock: none | ATM = none` and guard with `when lock is none do lock becomes me`.

### 3.3 Dining philosophers

```marble
story "Five philosophers, five forks"

  actor Fork count 5
    has
      held_by: none | Philosopher = none
    # forks have no scenes: they are pure data ("props")

  actor Philosopher count 5
    starts in Thinking

    scene Thinking
      when true
        go Hungry

    scene Hungry
      scene WantLeft
        when Fork[me].held_by is none
          do Fork[me].held_by becomes me
          go WantRight
      scene WantRight
        when Fork[right neighbour].held_by is none
          do Fork[right neighbour].held_by becomes me
          go Eating

    scene Eating
      when true
        do Fork[me].held_by becomes none
        do Fork[right neighbour].held_by becomes none
        go Thinking

  rules
    never any Philosopher p where p is in Eating
          and (right neighbour of p) is in Eating
          "Two neighbours are eating with the same fork!"
    whenever Philosopher#1 is in Hungry
      then eventually Philosopher#1 is in Eating
          "Philosopher 1 starved."

  check
    steps up to 40
    fair Philosopher
```

**Marble finds a deadlock** (no rule needed, deadlock is always checked):

```
Panel 1-5:  each philosopher goes Thinking → Hungry
Panel 6-10: each philosopher grabs the LEFT fork
Panel 11:   every philosopher is in WantRight, every fork is held.
            Nobody can move. ✖ DEADLOCK
```

The browser view draws this as the famous round table: five circles, five fork icons, each fork with an arrow to its holder, and a red **cycle** drawn through the "waiting for" arrows. The cycle *is* the explanation.

Fix: philosopher #5 picks up the right fork first (an `if me is Philosopher#5` variation of `WantLeft`), and the deadlock disappears; the liveness rule then also passes under `fair Philosopher`.

---

## 4. Invariants and properties

| You write | Meaning | TLA+ |
|---|---|---|
| `never P "msg"` | P is false in every reachable state | `[](~P)` |
| `always P "msg"` | P is true in every reachable state | `[]P` |
| `eventually P "msg"` | every run reaches a P state | `<>P` |
| `whenever A then eventually B "msg"` | every A is followed by a B | `[](A => <>B)` |
| *(automatic)* deadlock | some actor is stuck and not `(done)` | `[](ENABLED Next \/ Done)` |
| `fair X` | X's enabled transitions can't be ignored forever | `WF_vars(X)` |

Design notes:

- Every rule **must** have a human message. The message, not the formula, is what shows up on the failure panel.
- Conditions use the same vocabulary as transitions (`is in`, `any ... where`, `count of ... where`), so there is one small language to learn, not two.
- `eventually` without `fair` produces a friendly warning: *"Without fairness, Marble is allowed to make an actor stand still forever. Did you mean `fair Light`?"*. This one message heads off the most confusing part of TLA+ liveness.

---

## 5. How the checker finds and shows counterexamples

### 5.1 Checking

1. **Compile** the story to a flat transition system: a state is a fixed-size byte vector (scene index per actor instance + packed `has` values; ranges are declared so widths are known).
2. **Safety (`never`/`always`, deadlock):** breadth-first search over states with a hash set of fingerprints (64-bit). BFS guarantees the **shortest** counterexample, which matters for teaching: a 4-panel comic beats a 40-panel one.
3. **Liveness (`eventually`, `whenever`):** build the reachable graph, then find a fair cycle that avoids the goal (Tarjan SCC with fairness constraints on each SCC). The counterexample is a "lasso": a path plus a loop.
4. **Symmetry reduction:** `actor X count N` instances are interchangeable unless a rule names one (`Philosopher#1`). The checker sorts them to a canonical order, typically shrinking the state space by N!.
5. **Budget:** `steps up to K` bounds depth. If the search is cut short, the UI says *"No bug found in K steps (12,480 situations explored). Not a proof."* in plain words.

### 5.2 Showing

The browser has three linked views of the same trace:

- **Storyboard strip:** horizontal comic panels. Each panel shows every actor's statechart in miniature with the current scene lit up, and the `has` values as labelled boxes. Values that changed since the previous panel pulse once. The final panel has a red border and the rule's message.
- **Swim lanes:** one row per actor, time going right. Shows interleaving at a glance; good for races (example 3.2).
- **Custom scene view (optional):** a `picture` block in the model maps state to shapes (e.g. round table, cars and road). Kept tiny: circles, boxes, arrows, labels, positioned on a grid. This is how the dining philosophers table is drawn.

Interaction:

- Scrub with a slider or arrow keys; play as an animation.
- Click any `has` value to see the panel where it was last written and by which transition (the line of source is highlighted).
- **Lasso traces** (liveness) are drawn as a strip that loops back with a curved arrow and the label *"…and this repeats forever"*.
- **"What if?" mode:** at any panel, click a different enabled transition to branch the story and explore by hand. This is a guided simulator, and it is how students build intuition before running the checker.

---

## 6. Rust / WASM implementation sketch

```
marble/
  crates/
    marble-syntax/   # lexer (logos), indentation-aware parser (hand-written
                     # recursive descent for good error messages), AST, spans
    marble-check/    # type check: ranges, scene names, kinds; friendly errors
    marble-ir/       # lower AST → flat TransitionSystem { layout, transitions,
                     # rules }; each transition = guard bytecode + effect bytecode
    marble-engine/   # BFS safety, SCC liveness, symmetry, fingerprints
                     # (no_std-friendly core so it compiles to wasm32)
    marble-trace/    # counterexample → Storyboard JSON (panels, diffs, provenance)
    marble-wasm/     # wasm-bindgen API: parse(), check(), step(), enabled()
    marble-cli/      # `marble check file.marble` for CI / native speed
  web/
    # TypeScript + Svelte (or Solid) UI; Monaco editor with Marble grammar;
    # statechart layout via ELK.js; panels rendered to SVG
```

Key choices:

- **State encoding:** `SmallVec<[u8; 64]>` packed bits; fingerprint with `ahash`/`xxh3`. Seen-set is a `hashbrown::HashSet<u64>` plus a parent-pointer table for trace reconstruction.
- **Expression evaluation:** compile guards and effects into a tiny stack bytecode at load time, so the hot loop never walks the AST. A simple interpreter over `&[u8]` state is fast enough to explore millions of states in the browser.
- **Running in the browser:** the engine runs in a Web Worker so the UI never freezes; it streams progress (`states`, `depth`, `queue`) every 100 ms. Optional multi-threading with `wasm-bindgen-rayon` where `SharedArrayBuffer` is available.
- **Two-way editing:** the AST keeps spans; dragging a transition arrow in the diagram emits a text edit for the corresponding `go` line. Text is always the source of truth, so diffs and git still work.
- **Error messages:** Elm-style. Example: *"Scene `Grean` doesn't exist in actor `Light`. Did you mean `Green`?"* with the line underlined.
- **Export:** `marble export --tla` lowers the IR to TLA+ so advanced users can graduate to TLC/Apalache. This also lets us cross-check the engine against TLC in tests.

Rough MVP scope (in order): parser + checker for safety on examples 3.1 and 3.2 → storyboard strip in the browser → deadlock + liveness → symmetry → picture views → two-way diagram editing.

---

## 7. Strengths and weaknesses vs TLA+

*(Section 8 extends the language with the features professional tools have.)*

### Strengths

- **Readable at first sight.** A teenager can read the traffic light model aloud and understand it without knowing what a predicate is.
- **The model is a diagram.** Statecharts are an established visual formalism (Harel), so the picture is precise, not decoration.
- **Atomicity is visible.** "One `when` block = one panel = atomic" makes the granularity of concurrency obvious, which is exactly where race conditions hide. In TLA+ this is buried in how you split `Next`.
- **Counterexamples are stories.** Shortest-path BFS plus comic panels plus swim lanes plus provenance clicks turns a trace into an explanation.
- **Guard rails:** mandatory ranges, automatic deadlock check, warnings about missing fairness, and plain-language results ("not a proof").
- **Exit ramp to TLA+** via export, so it's a stepping stone rather than a dead end.

### Weaknesses

- **Less expressive.** No unbounded sets, functions over infinite domains, or refinement mappings. Systems that are naturally "mathematical" (e.g. a spec of a sorting algorithm's result, or Paxos with arbitrary ballots) feel clumsy.
- **Control-flow bias.** Statecharts shine for protocols and devices; data-heavy models (a key-value store's history) end up as one scene with many `when`s, and the picture stops helping.
- **No refinement or proofs.** TLA+ can say "this implementation refines that spec" and TLAPS can prove things; Marble only model-checks bounded instances.
- **Hierarchy semantics are a trap.** Full Harel statecharts (history states, orthogonal regions inside one actor) are subtle. This proposal keeps only nesting and leaves out history and orthogonal regions; separate actors give parallelism instead. Even so, there will be edge cases to document.
- **Indentation-significant syntax** is friendly to read but brittle when copy-pasted from chats or slides.
- **State explosion is still real.** Small ranges and symmetry help, but students will hit "too many situations" and need guidance about abstraction.

## 8. Feature-rich: matching and beating the existing tools

The first seven sections describe the beginner core. This section adds the features the language needs so it can stand next to professional tools. All of them use the same storyboard vocabulary, and each one stays hidden until a model uses it.

### 8.1 Extra language features (beyond the core)

| Feature | Marble-Storyboard syntax | Inspired by |
|---|---|---|
| Records, maps, sets, lists, tuples | `has inbox: list of Msg max 3`, `owner: map Fork to Philosopher` | TLA+, Quint |
| User functions and helpers | `rule is_free(f) = f.held_by is none` | Quint `def`, TLA+ operators |
| Constants and parameters | `given N: 2..5 = 3` (the checker can sweep every value) | TLA+ `CONSTANTS`, Alloy scopes |
| Message channels | `channel to_server: Msg max 2 (lossy, reorder)`, `send m on to_server`, `when receive m from to_server` | P, Promela/SPIN |
| Events and handlers | `on Timeout` blocks inside a scene (event-driven machines) | P state machines |
| Hierarchical scenes, entry/exit actions | `scene Hungry  on enter do ...  on exit do ...` | Harel statecharts, P |
| Code-like sequential bodies | `script` blocks with `then` steps that are desugared into scenes | PlusCal, Promela |
| Faults | `may crash`, `may restart`, `lossy` / `duplicate` / `reorder` channels | P, Jepsen-style models |
| Real time (bounded) | `timer t: 0..5`, `after 3 ticks` (discrete clocks) | UPPAAL (simplified) |
| Modules and reuse | `use "mutex.marble" as Lock`, `actor A is Lock.Client` | TLA+ `INSTANCE`, Quint modules |
| Refinement | `this story refines "spec.marble" mapping balance -> total` | TLA+ refinement, Alloy |
| Structural facts | `fact every Fork is held by at most one Philosopher` | Alloy facts |
| Scenarios (tests) | `scenario "both ATMs pay" expect reachable` / `expect impossible` | Quint `run`, P tests, Alloy `run` |
| Assumptions | `assume amount <= 100` (filters the initial states) | TLA+ `ASSUME`, Alloy |

### 8.2 Property language (everything in TLA+'s practical subset, said in words)

| Marble | Temporal logic |
|---|---|
| `never P`, `always P` | `[]~P`, `[]P` |
| `eventually P` | `<>P` |
| `whenever A then eventually B` | `[](A => <>B)` (leads-to) |
| `again and again P` | `[]<>P` (infinitely often) |
| `from some point always P` | `<>[]P` (stability) |
| `P until Q`, `P stays until Q` | `P U Q`, weak until |
| `whenever A then next B` | `[](A => X B)` (action property) |
| `value x never goes down` | `[][x' >= x]_x` (step invariant) |
| `possible P` | EF P (reachability, checked as a scenario) |
| `fair X`, `strongly fair X` | `WF`, `SF` |
| `in every run of length <= k ...` | bounded LTL |

### 8.3 Checking engines (one model, several engines)

| Engine | What it gives | Comparable to |
|---|---|---|
| Explicit BFS (default) | shortest counterexample, deadlock, safety | TLC, SPIN |
| Liveness via SCC with fairness | lasso counterexamples | TLC, SPIN (Büchi) |
| Symmetry + partial-order reduction | fewer states for many copies of an actor | SPIN POR, TLC symmetry |
| Random simulation | huge models, "run 10,000 random stories" | TLC `-simulate`, Quint `run` |
| Symbolic / SMT bounded mode | larger integer ranges, inductive invariant checking | Apalache, Alloy (SAT) |
| Swarm / parallel | multithreaded native, Web Worker pool in browser | TLC workers, SPIN swarm |
| Coverage report | which `when` lines never fired (dead transitions) | TLC coverage |
| Disk spill (native CLI) | models larger than RAM | TLC disk queue |

### 8.4 Tooling

- **Browser playground**: editor, live diagram, checker, storyboard viewer. Nothing to install.
- **LSP server** (`marble-lsp`, Rust): completion, hover, go to definition, inline errors in VS Code and other editors.
- **CLI** (`marble check`, `marble sim`, `marble test`) for CI, with JSON and JUnit output.
- **Exporters**: TLA+, Graphviz/SVG statecharts, Mermaid, and trace export as JSON, GIF or video.
- **Trace-to-test**: turn a counterexample into a unit test skeleton for Rust, TypeScript or Python (the "model-based testing" idea from P and Quint).
- **Teaching mode**: guided puzzles ("make this rule pass"), hints, and the "What if?" branch simulator.
- **Share links**: a whole model and trace encoded in a URL.

### 8.5 Comparison table

Legend: ✅ built in, ◐ partial or awkward, ❌ missing.

| Feature | **Marble-SB** | TLA+/TLC | PlusCal | Quint | Apalache | Alloy 6 | P | Promela/SPIN |
|---|---|---|---|---|---|---|---|---|
| Beginner-readable syntax | ✅ | ❌ | ◐ | ◐ | ❌ | ◐ | ◐ | ◐ |
| Model is also a diagram | ✅ | ❌ | ❌ | ❌ | ❌ | ◐ (instances) | ◐ | ❌ |
| Runs fully in the browser | ✅ | ❌ | ❌ | ◐ | ❌ | ❌ | ❌ | ❌ |
| Visual, animated counterexamples | ✅ | ❌ | ❌ | ❌ | ❌ | ✅ | ❌ | ◐ (xspin) |
| Shortest counterexample | ✅ | ✅ | ✅ | ◐ | ✅ | ✅ | ◐ | ◐ |
| Safety invariants | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Liveness with fairness | ✅ | ✅ | ✅ | ◐ | ◐ | ✅ | ✅ | ✅ |
| Automatic deadlock check | ✅ | ✅ | ✅ | ◐ | ◐ | ❌ | ✅ | ✅ |
| Message channels and faults | ✅ | ◐ (by hand) | ◐ | ◐ | ◐ | ◐ | ✅ | ✅ |
| Statecharts / hierarchy | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ◐ | ❌ |
| Rich data (sets, maps, records) | ✅ (bounded) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ◐ |
| Unbounded / infinite data | ❌ | ✅ (spec) | ✅ | ✅ | ◐ | ❌ | ◐ | ❌ |
| Symbolic / SMT checking | ◐ (planned) | ❌ | ❌ | ✅ (via Apalache) | ✅ | ✅ (SAT) | ❌ | ❌ |
| Random simulation | ✅ | ✅ | ✅ | ✅ | ◐ | ❌ | ✅ | ✅ |
| Symmetry reduction | ✅ | ✅ | ✅ | ❌ | ❌ | ✅ | ❌ | ◐ |
| Partial-order reduction | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ◐ | ✅ |
| Refinement checking | ◐ (bounded) | ✅ | ✅ | ◐ | ◐ | ◐ | ❌ | ❌ |
| Machine-checked proofs | ❌ | ✅ (TLAPS) | ✅ | ❌ | ◐ (inductive) | ❌ | ❌ | ❌ |
| Scenario / test runs | ✅ | ◐ | ◐ | ✅ | ✅ | ✅ | ✅ | ◐ |
| Discrete time | ◐ | ◐ | ◐ | ◐ | ◐ | ◐ | ◐ | ◐ |
| LSP / editor support | ✅ | ✅ | ✅ | ✅ | ◐ | ◐ | ✅ | ◐ |
| Export to other tools | ✅ (TLA+, Mermaid) | ❌ | ✅ (to TLA+) | ✅ (to TLA+) | ❌ | ❌ | ❌ | ❌ |
| Model-based test generation | ✅ | ❌ | ❌ | ◐ | ❌ | ❌ | ✅ | ❌ |
| Plain-language error messages | ✅ | ❌ | ❌ | ◐ | ❌ | ◐ | ◐ | ❌ |

The ratings for other tools are my best summary from their public documentation and common use. Treat them as a starting point to verify during the synthesis step, not as benchmark results.

**Where Marble-SB wins:** approachability, diagrams, browser-native checking, visual traces, built-in channels and faults, and statecharts together in one tool. No single existing tool combines these.

**Where it deliberately loses:** proofs (TLAPS), unbounded specifications, and the full mathematical freedom of TLA+. The plan is to cover those through **TLA+ export**, so a model can be handed to TLC, Apalache or TLAPS when it outgrows Marble.

---

## 9. When to choose this style

Pick the storyboard style if the main audience is beginners and the main goal is understanding concurrency bugs visually. Borrow its **counterexample storyboard UI** even if a different syntax style wins: the comic/swim-lane/provenance trace viewer is independent of the surface language and is likely the most reusable idea here.
