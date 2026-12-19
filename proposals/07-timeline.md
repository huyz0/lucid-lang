# Proposal 07: Marble, Timeline-First

> **Style:** timeline / trace-first. You describe *what is allowed to happen over time*,
> and the primary picture is a sequence diagram: one vertical **lane** per actor,
> one **marble** per step, arrows for messages, and time flowing down the page.

---

## 1. Philosophy

TLA+ asks you to think in *states* and *next-state relations*. That's powerful, but
it isn't how most people (teenagers included) naturally explain a system. People
tell **stories**:

> "Alice checks the balance. Then Bob checks the balance. Then Alice takes out
> 60. Then Bob takes out 60. Now the bank gave away 120 but only had 100."

That story *is* the bug. A timeline-first Marble puts that story front and center:

1. **Lanes are the nouns.** Each actor (a traffic light, an ATM, a philosopher) is
   a lane. A lane has a little bit of private state (`has`).
2. **Steps are the verbs.** A step is something a lane can do when a condition
   holds. Every time a step happens, a *marble* is dropped onto that lane's
   timeline. A run of the system is just a stack of marbles.
3. **Rules are about histories, not just snapshots.** You can say "this must
   never be true" (a snapshot rule), but you can also say "this *sequence of
   events* must never happen" or "every time X happens, Y happens later". These
   are written as patterns over the timeline, in close-to-English words:
   `never`, `then`, `always`, `followed by`, `between … and …`.
4. **Stories are tests.** You can write down a history you *expect* to be
   possible (`story`) or one that must be impossible (`forbidden story`). The
   checker confirms it, and draws it.
5. **The picture is the output.** When a rule is broken, you don't get a wall
   of variable dumps; you get the shortest sequence diagram that breaks the
   rule, with the marbles that matter glowing red.

The name fits too: *marble diagrams* are already a well-known way to draw
streams of events over time (ReactiveX uses them). Marble generalizes them to
whole concurrent systems.

### Design rules for the language

- Every keyword is an English word a 14-year-old already knows. No `□`, `◇`, `'`,
  `UNCHANGED`, `\E`, `/\`.
- Anything a lane doesn't `set` stays the same. No frame conditions.
- All types are **finite and small** (`0..5`, `Red | Green`, `list of 3 Fork`), so
  the checker can explore every possibility and always gives an answer.
- One step = one atomic marble. If you want something to be interruptible,
  split it into two steps. This makes "where can things interleave?" visible:
  it's exactly the gaps between marbles.

---

## 2. The language

### 2.1 Building blocks at a glance

```marble
model Name                     -- every file is one model

type Color = Red | Yellow | Green          -- enumeration
const N = 5                                -- constant

shared money: 0..200 = 100                 -- state every lane can see

lane kind ATM                              -- a template for lanes
  has phase: Idle | Checked | Done = Idle  -- private state (with start value)

  step check when phase is Idle:           -- a step: name, guard, effects
    set phase to Checked

  on refund(amount) from Bank:             -- a step triggered by a message
    set money to money + amount

lanes                                      -- the actual actors
  Alice is ATM
  Bob is ATM

-- rules (properties)
always money >= 0                          -- snapshot rule
never Alice.check then Bob.check           -- history rule
every Alice.check is followed by Alice.withdraw  -- liveness rule

-- stories (scenarios)
story "happy path": Alice.check, Alice.withdraw
forbidden story "double spend": Alice.withdraw, Alice.withdraw
```

### 2.2 Values and types

| Write                          | Means                                   |
|--------------------------------|-----------------------------------------|
| `0..10`                        | whole number from 0 to 10               |
| `yes/no`                       | boolean (`yes`, `no`)                   |
| `Red \| Yellow \| Green`       | one of these names                      |
| `Held(by: 0..4) \| Free`       | a name that can carry data              |
| `list of 5 Fork`               | fixed-length list                       |
| `set of Name`                  | set (bounded by its element type)       |
| `queue of 3 Msg`               | bounded FIFO                            |
| `{ x: 0..3, y: 0..3 }`         | record                                  |

Arithmetic that leaves a range is an error the checker reports *as a
counterexample* ("this step tried to set `money` to -20"), not a crash.

### 2.3 Lanes and steps

```marble
lane kind Counter
  has n: 0..3 = 0

  step tick when n < 3:
    set n to n + 1

  step reset when n is 3:
    set n to 0
```

- `when` is the guard. If it's false, the step can't happen right now.
- Effects inside a step happen **all at once** (atomically). Reads see the
  values from *before* the step.
- `choose x from S:` inside a step means "any of these could happen"; each
  choice becomes a different branch the checker explores.
- `stop` inside a step means this lane is finished (its lane ends with a
  ■ terminator in the diagram).

Lanes are created in the `lanes` block:

```marble
lanes
  NS is Light with color = Green, peer = EW   -- override start values
  EW is Light with peer = NS
  Phil(i) is Philosopher for i in 0..N-1      -- a family of lanes
```

A family of identical lanes lets the checker use symmetry (see §5).

### 2.4 Messages

Messages are what make sequence diagrams interesting, so they're built in.

```marble
lane kind Light
  has peer: Light

  step hand_over when color is Red:
    send your_turn to peer             -- arrow leaves this lane

  on your_turn:                        -- runs when that message is at
    set color to Green                 -- the front of my inbox
```

- Each lane has an inbox (`inbox size 3` by default; changeable per lane).
- `send m to L` puts `m` at the back of L's inbox. Sending to a full inbox
  blocks the step (it's not allowed until there's space).
- `on m from X:` is a step whose guard is "the front of my inbox is `m` (from X)".
  It can also have an extra `when`.
- Options per lane kind: `inbox is unordered` (any message may arrive first) and
  `messages can be lost` (the network may drop a send). These are how you model
  unreliable networks without writing the network yourself.

### 2.5 Fairness, in plain words

Liveness ("something good eventually happens") needs assumptions about who
gets to run. Marble uses two phrases on steps:

```marble
  step eat when ... keeps trying:   -- weak fairness: if it stays possible,
                                    -- it will eventually happen
  step eat when ... never gives up: -- strong fairness: if it's possible again
                                    -- and again, it will eventually happen
```

Steps without these may be ignored forever (the "lazy scheduler").

---

## 3. Rules: writing properties as timelines

This is the heart of the proposal. A rule is checked against *every possible
history*. There are four kinds.

### 3.1 Snapshot rules (`always`)

```marble
always money >= 0
always not (NS.color is Green and EW.color is Green)
```

`always P` means: at every moment on every timeline, P is true. (This is a
TLA+ invariant.)

### 3.2 Forbidden histories (`never … then …`)

A **pattern** is a sequence of *events* separated by `then`. An event is a step
marble (`Alice.check`), a message arrow (`Alice -> Bob: your_turn`), or a
moment where something is true (`moment where money < 10`).

```marble
never Alice.withdraw then Alice.withdraw
```

"There must be no history where Alice withdraws, and later Alice withdraws
again." The events don't need to be next to each other: other marbles may
happen in between. To control the gaps:

```marble
never A.check then B.withdraw then A.withdraw
  where A, B are ATM and A is not B
```

- `where` introduces **pattern variables** that range over lanes or values.
  (Here: "someone withdraws in the gap between your check and your withdraw.")
- `then right after` forces two events to be adjacent.
- `then, without X, ` forbids X in that gap:
  `never A.check then, without A.check, A.withdraw then A.withdraw`
- `between E1 and E2, never E3` is sugar for `never E1 then, without E2, E3`.
- `stuck` is a built-in moment: no step is possible and not every lane has
  stopped (a deadlock).

Patterns compile to small automata that watch the timeline (§5), so they can
be as long as you like without blowing up the checker.

### 3.3 Promises (`every … is followed by …`)

```marble
every Phil(i).get_hungry is followed by Phil(i).eat
every Alice -> Bank: request is followed by Bank -> Alice: reply
  within 6 steps                                 -- optional bound
```

This is liveness (TLA+'s `~>`, "leads to"). Without `within`, it only makes
sense with fairness (§2.5), and the checker tells you if you forgot it
("this promise can't be checked: no step `keeps trying`").

Also available:

```marble
eventually NS.color is Green            -- on every timeline, at some point
always eventually NS.color is Green     -- again and again, forever
```

### 3.4 Stories (`story`, `forbidden story`)

```marble
story "full cycle":
  NS.slow, NS.stop, NS -> EW: your_turn, EW.slow, EW.stop

forbidden story "both green":
  NS.slow, NS -> EW: your_turn, EW gets your_turn
```

- `story` = "this must be *possible*" (a reachability check). Great for
  catching models that are too strict, the classic TLA+ trap where the spec is
  "safe" because nothing can ever happen. The checker draws a matching
  timeline as a *witness*.
- `forbidden story` = `never` with the events listed by name; just a friendlier
  spelling for beginners.
- Comma means `then` (gaps allowed). `,,` means `then right after`.

### 3.5 Cheat sheet vs TLA+

| Marble                                   | TLA+ (roughly)                          |
|------------------------------------------|-----------------------------------------|
| `always P`                               | `[]P` (invariant)                       |
| `never E1 then E2`                       | safety property via history variable    |
| `every E1 is followed by E2`             | `E1 ~> E2`                              |
| `eventually P`                           | `<>P`                                   |
| `always eventually P`                    | `[]<>P`                                 |
| `never stuck`                            | deadlock check                          |
| `story …`                                | `~(...)` invariant you *want* violated  |
| `keeps trying` / `never gives up`        | `WF_vars(A)` / `SF_vars(A)`             |

---

## 4. Worked examples

### 4.1 Traffic light (messages, a bug, and the fix)

Two lights at a crossing hand the right of way to each other by message.

```marble
model TrafficLight

type Color = Red | Yellow | Green

lane kind Light
  has color: Color = Red
  has peer: Light

  step slow when color is Green:
    set color to Yellow

  step stop when color is Yellow:
    set color to Red
    send your_turn to peer

  on your_turn keeps trying:
    set color to Green

lanes
  NS is Light with color = Green, peer = EW
  EW is Light with peer = NS

always not (NS.color is not Red and EW.color is not Red)
never stuck
always eventually EW.color is Green

story "one full cycle":
  NS.slow, NS.stop, EW gets your_turn, EW.slow, EW.stop, NS gets your_turn
```

The checker answers:

```
✔ always not (NS.color is not Red and EW.color is not Red)   6 states
✔ never stuck
✔ always eventually EW.color is Green
✔ story "one full cycle"   (witness: 6 marbles)
```

**The bug a student will write.** "Let's be efficient and tell the other light
as soon as we turn yellow":

```marble
  step slow when color is Green:
    set color to Yellow
    send your_turn to peer        -- moved here
```

Now the checker shows:

```
NS                       EW
│ ● color = Green        │ ● color = Red
│                        │
◉ slow                   │
│ color = Yellow         │
│ ──── your_turn ──────▶ │
│                        ◉ gets your_turn
│                        │ color = Green
╞════════ ✘ rule broken: NS is Yellow and EW is Green ═════════╡
```

Three marbles, and the arrow that caused it is red. A teenager can read that.

### 4.2 Bank transfer race (forbidden histories)

Two ATMs share one account. Each withdraw is *two* steps (look, then take), so
another ATM can sneak in between.

```marble
model BankRace

shared balance: 0..100 = 100
shared paid_out: 0..200 = 0

lane kind ATM
  has seen: 0..100 = 0
  has phase: Idle | Checked | Done = Idle

  step check when phase is Idle:
    set seen to balance
    set phase to Checked

  step withdraw when phase is Checked and seen >= 60:
    set balance to seen - 60        -- uses the OLD number it saw
    set paid_out to paid_out + 60
    set phase to Done

  step refuse when phase is Checked and seen < 60:
    set phase to Done

lanes
  Alice is ATM
  Bob is ATM

-- money is never created or destroyed
always balance + paid_out is 100

-- the shape of the bug, written as a timeline
never A.check then B.withdraw then A.withdraw
  where A, B are ATM and A is not B
```

Counterexample (shortest, found by breadth-first search):

```
Alice                 bank                    Bob
│                  balance=100                │
◉ check (seen=100)    │                       │
│                     │                       ◉ check (seen=100)
◉ withdraw            │                       │
│              balance=40, paid=60            │
│                     │                       ◉ withdraw
│              balance=40, paid=120  ✘        │
╞═══ ✘ balance + paid_out is 160, not 100 ═══════════════════╡
```

The **gap** between Alice's two marbles is shaded, and Bob's marble that landed
inside it is highlighted: that's exactly the race. The second rule (the
`never` pattern) reports the *same* trace but highlights the three matching
marbles `A.check`, `B.withdraw`, `A.withdraw` with labels `A = Bob, B = Alice`.

**Fix 1: make it one atomic step.** Merge `check` and `withdraw`. Both rules
pass; the shaded gap disappears from the diagram.

**Fix 2: a lock.**

```marble
shared lock: Free | HeldBy(ATM) = Free

  step check when phase is Idle and lock is Free:
    set lock to HeldBy(me)
    ...
  step withdraw when ...:
    ...
    set lock to Free
```

Both rules pass. Add `never stuck` and `every A.check is followed by A.withdraw
or A.refuse` to show the lock doesn't introduce a deadlock.

### 4.3 Dining philosophers (deadlock and starvation)

```marble
model DiningPhilosophers

const N = 5
type Fork = Free | HeldBy(0..N-1)

shared fork: list of N Fork = all Free

lane kind Philosopher(i: 0..N-1)
  has state: Thinking | Hungry | HasLeft | Eating = Thinking
  let left  = i
  let right = (i + 1) mod N

  step get_hungry when state is Thinking:
    set state to Hungry

  step take_left when state is Hungry and fork[left] is Free keeps trying:
    set fork[left] to HeldBy(i)
    set state to HasLeft

  step take_right when state is HasLeft and fork[right] is Free keeps trying:
    set fork[right] to HeldBy(i)
    set state to Eating

  step finish when state is Eating keeps trying:
    set fork[left]  to Free
    set fork[right] to Free
    set state to Thinking

lanes
  Phil(i) is Philosopher for i in 0..N-1

always for each p in 0..N-1:
  Phil(p).state is Eating means fork[p] is HeldBy(p) and fork[(p+1) mod N] is HeldBy(p)

never stuck

every Phil(i).get_hungry is followed by Phil(i).take_right
```

Counterexample for `never stuck`:

```
Phil(0)   Phil(1)   Phil(2)   Phil(3)   Phil(4)
◉ hungry  ◉ hungry  ◉ hungry  ◉ hungry  ◉ hungry
◉ left    │         │         │         │
│         ◉ left    │         │         │
│         │         ◉ left    │         │
│         │         │         ◉ left    │
│         │         │         │         ◉ left
╞══════════════ ✘ STUCK: nobody can move ══════════════╡
   waits-for:  0 → fork1 → 1 → fork2 → 2 → … → 4 → fork0 → 0   (cycle)
```

When the checker finds `stuck`, it also draws a **wait-for ring**: for each
lane, which `when` condition is false and which lane holds the thing it's
waiting on. That ring is the deadlock explanation, computed automatically from
the guards.

**Fix:** make the last philosopher left-handed (`Phil(4)` takes `right`
first). `never stuck` now passes. Removing `keeps trying` from `take_right`
makes the promise fail, and the checker shows a **lasso**:

```
Phil(0)   Phil(1)
◉ hungry  │
◉ left    │
│     ┌───────── repeats forever ─────────┐
│     │   ◉ take_left … ◉ eat … ◉ finish │   Phil(1) keeps eating,
│     └───────────────────────────────────┘   Phil(0) is never served
✘ Phil(0).get_hungry is never followed by Phil(0).take_right
```

Liveness bugs are always a prefix plus a loop; drawing the loop as a bracket
that "repeats forever" is the single most important visual trick for making
liveness understandable.

---

## 5. The checker and how it shows things

### 5.1 What it does

1. **Explore.** Breadth-first search of every reachable state (so the first
   counterexample found is the shortest). States are hashed; visited set in a
   compact hash table.
2. **Watch.** Every `never` pattern, `story`, and promise compiles to a small
   *watcher automaton* (an NFA for safety patterns, a Büchi automaton for
   promises). The checker explores *state × watcher states*. A `never` pattern
   is violated when its watcher reaches its accepting state; a `story` is
   witnessed when its watcher does.
3. **Liveness.** For promises: find a reachable accepting cycle that respects
   fairness (nested DFS or SCC-based, Tarjan with fairness filtering).
4. **Reduce.** Families of identical lanes (`Phil(i) for i in …`) get symmetry
   reduction when the model doesn't treat their indices asymmetrically. Later:
   partial-order reduction, which pairs well with the lane view, since
   independent marbles on different lanes are exactly what POR exploits.
5. **Shrink.** After finding a violation, try to remove marbles that aren't
   needed (delta-debugging on the trace, re-validated by replay), so the
   diagram shows only what matters.

### 5.2 What you see in the browser

The **timeline view** is the main screen:

- **Lanes** as vertical columns, `shared` state as a thin center column.
- **Marbles** on lanes, labeled with the step name. Hover shows the full state
  before and after; changed variables are highlighted.
- **Arrows** for messages from `send` to `on`. In-flight messages sit in a
  small inbox tray next to each lane at every moment.
- **Rule overlay:** the broken rule is drawn as a red band at the moment it
  breaks. For `never` patterns, the matched marbles are circled and numbered
  1, 2, 3 in pattern order, and pattern variables are labeled (`A = Bob`).
- **Gaps:** for each step split into two (like check/withdraw), the "danger gap"
  between them is shaded, so interleavings stand out.
- **Lassos:** loops get a bracket with "repeats forever".
- **Stuck:** a horizontal wall plus the wait-for ring.
- **Scrubber:** drag a slider (or press ←/→) to step through time; the
  lanes animate (traffic lights change color, forks move) if the model has a
  `picture` block (optional per-lane SVG sprites bound to state).
- **What-if:** click any marble and choose "do something else here"; the trace
  forks from that moment and you continue by hand (a guided simulator). This is
  the bridge from "reading" a trace to "exploring" a model.

Secondary views: a **state graph** (for small models, < 2 000 states, laid out
with the counterexample path highlighted) and a **coverage** panel (which steps
ever happened; a step that never happens is flagged as "dead code").

### 5.3 Messages from the checker

Plain sentences, always with a picture link:

```
✘ Rule broken: always balance + paid_out is 100
  After 4 marbles, balance + paid_out is 160.
  Bob withdrew in the gap between Alice's check and Alice's withdraw.
  [show timeline]  [show as table]  [explain]
```

"Explain" uses the watcher automaton to narrate the match step by step.

---

## 6. Implementation sketch (Rust → WASM)

```
marble/
  crates/
    marble-syntax   lexer (logos) + hand-written recursive-descent parser,
                    error recovery, spans for every node; friendly errors
                    ("did you mean `is`?")
    marble-ir       typed IR: lanes, steps (guard + effect list), finite
                    types with bit widths, patterns
    marble-check    explorer, watcher-automaton compiler, liveness, symmetry,
                    trace shrinking; no I/O, no threads required
    marble-trace    Trace JSON format: lanes, marbles, arrows, snapshots,
                    rule overlays, lasso start index
    marble-cli      `marble check file.mbl`, ASCII timelines (like above),
                    JSON output, parallel exploration with rayon
    marble-wasm     wasm-bindgen API: parse(), check(stream callback),
                    simulate(step), replay(trace)
  web/
    timeline renderer (SVG, TypeScript; Svelte or plain web components),
    editor (CodeMirror 6 with a Marble grammar), state-graph view (elk.js)
```

Key choices:

- **State encoding:** each type has a fixed bit width (`0..100` is 7 bits,
  an enum of 3 is 2 bits), so a state packs into a `SmallVec<[u64; 4]>`.
  Hash with `ahash`/`FxHash`; visited set is a `hashbrown` set of packed
  states, with a parent pointer table for trace reconstruction.
- **Step evaluation:** compile guards and effects to a tiny stack bytecode
  per step; interpret it in a tight loop. (Later: per-model codegen to Rust for
  the CLI, keeping the interpreter for the browser.)
- **Watchers:** patterns → Thompson NFA → subset construction (small); promises
  → Büchi via standard LTL→Büchi translation of `G(e1 → F e2)` shapes. Pattern
  variables (`where A, B are ATM`) are expanded into one watcher per binding
  (bounded, since lanes are finite).
- **Browser:** the checker runs in a Web Worker so the UI never freezes; it
  streams progress (`states`, `depth`, `queue`) and stops at a state budget
  (default 1 M in the browser, unlimited in the CLI). Results are a `Trace`
  JSON consumed by the renderer, the same file the CLI writes, so a trace can
  be shared as a link.
- **Determinism:** same model ⇒ same shortest trace, by sorting successor
  generation by (lane order, step order). Important for teaching: everyone in
  the class sees the same diagram.

---

## 7. Feature comparison with other tools

Goal: a beginner should never outgrow Marble because some other tool "can do
X and Marble can't". Below is what the main tools offer, what timeline-first
Marble offers, and what we add (in **bold**) to match or beat them.

### 7.1 The landscape

| Tool | Model style | Checking | Notable strengths |
|------|-------------|----------|-------------------|
| **TLA+ / TLC** | math: states + next-state relation | explicit-state BFS, simulation mode | invariants, full temporal logic, fairness, symmetry, refinement, proofs via TLAPS, huge community |
| **PlusCal** | pseudo-code algorithm → TLA+ | via TLC | processes, labels mark atomic steps, much easier to read than raw TLA+ |
| **Quint** | typed, programmer-friendly TLA | random simulator, TLC and Apalache backends | REPL, type checker, `run` tests, ITF trace format, LSP/VS Code |
| **Apalache** | TLA+ | symbolic bounded model checking (SMT) | inductive invariants, large/unbounded integers, type annotations |
| **Alloy 6** | relations and sets | SAT, bounded scopes | instance visualizer, great for structure/data, temporal operators since v6 |
| **P** | event-driven state machines (actors) | systematic concurrency testing | spec monitors, code generation, used in production at AWS |
| **Promela / SPIN** | processes + channels, C-like | explicit-state, partial-order reduction, bitstate hashing, swarm | LTL, `never` claims, message sequence chart output |
| **FizzBee** | Python-like (Starlark) | explicit-state | very approachable syntax, probabilistic/performance modeling |
| **UPPAAL** | timed automata (graphical) | symbolic, zones | real-time clocks, visual editor and simulator |
| **NuSMV / nuXmv** | synchronous modules | BDD, SAT, IC3 | symbolic checking of big finite systems, CTL and LTL |
| **mCRL2** | process algebra | explicit + symbolic | modal mu-calculus, rich data types, LTS visualization |
| **Event-B / Rodin** | refinement of abstract machines | proofs (+ ProB model checker) | stepwise refinement with proof obligations |

### 7.2 Feature matrix

✔ = yes, ~ = partly / via another tool, ✘ = no. Marble column = this proposal
including the additions in §7.3.

| Feature | TLA+/TLC | PlusCal | Quint | Alloy 6 | P | SPIN | **Marble (07)** |
|---|---|---|---|---|---|---|---|
| Teen-readable syntax | ✘ | ~ | ~ | ~ | ~ | ~ | ✔ |
| Static types | ✘ | ✘ | ✔ | ✔ | ✔ | ✔ | ✔ |
| Invariants | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ |
| History / sequence properties without ghost vars | ~ | ✘ | ✘ | ~ | ✔ (monitors) | ✔ (never claims) | ✔ |
| Liveness + fairness | ✔ | ✔ | ✔ | ~ | ~ | ✔ | ✔ |
| Built-in message passing | ✘ | ✘ | ✘ | ✘ | ✔ | ✔ | ✔ |
| Lossy / unordered channels as options | ✘ | ✘ | ✘ | ✘ | ~ | ~ | ✔ |
| Deadlock check | ✔ | ✔ | ~ | ~ | ✔ | ✔ | ✔ + wait-for ring |
| Reachability tests (“this must be possible”) | ~ | ~ | ✔ | ✔ | ✘ | ~ | ✔ `story` |
| Exhaustive explicit-state | ✔ | ✔ | ✔ | ✘ | ~ | ✔ | ✔ |
| Random simulation | ✔ | ✔ | ✔ | ✘ | ✔ | ✔ | ✔ |
| Symbolic / bounded (SMT/SAT) | ~ (Apalache) | ~ | ✔ | ✔ | ✘ | ✘ | ✔ (CLI) |
| Symmetry reduction | ✔ | ✔ | ~ | ✔ | ✘ | ✘ | ✔ |
| Partial-order reduction | ✘ | ✘ | ✘ | ✘ | ~ | ✔ | ✔ (planned v2) |
| Shortest counterexample | ✔ | ✔ | ~ | ~ | ✘ | ~ | ✔ |
| Counterexample shrinking | ✘ | ✘ | ✘ | ~ | ✘ | ✘ | ✔ |
| Sequence-diagram view | ✘ | ✘ | ✘ | ✘ | ✘ | ✔ (MSC) | ✔ (primary view) |
| Animated domain pictures | ~ (Animation module) | ✘ | ✘ | ~ (themes) | ✘ | ✘ | ✔ `picture` |
| Interactive “what-if” simulator | ~ | ✘ | ✔ (REPL) | ✔ | ✘ | ~ | ✔ |
| Runs fully in the browser | ✘ | ✘ | ~ | ✘ | ✘ | ✘ | ✔ (WASM) |
| Refinement between models | ✔ | ✔ | ~ | ~ | ✘ | ✘ | ✔ (§7.3) |
| Checking real system logs against the model | ~ | ✘ | ~ (ITF) | ✘ | ✔ (PObserve) | ✘ | ✔ (§7.3) |
| Real-time clocks | ~ | ✘ | ✘ | ✘ | ✘ | ✘ | ✔ (§7.3, v2) |
| Probabilities | ✘ | ✘ | ✘ | ✘ | ✘ | ✘ | ✔ (§7.3, v3) |
| Proofs of unbounded correctness | ✔ (TLAPS) | ~ | ~ | ✘ | ✘ | ✘ | ~ (inductive invariants via SMT) |
| Editor support (LSP) | ✔ | ✔ | ✔ | ~ | ✔ | ~ | ✔ |
| Modules / imports | ✔ | ✔ | ✔ | ✔ | ✔ | ~ | ✔ |
| Export to other tools | ✘ | ✔ (→TLA+) | ✔ (→TLA+) | ✘ | ✔ (→code) | ✘ | ✔ (→TLA+, ITF) |

### 7.3 Additions so Marble matches or beats them

These fit the timeline-first style naturally and are part of this proposal.

1. **Trace checking of real logs** (beats P's PObserve and Quint's ITF on
   ease of use). Because a Marble run *is* a list of marbles, a log of a real
   system can be loaded as one:
   ```marble
   check log "prod.jsonl" with mapping:
     event "atm.check"    { atm: A }  is A.check
     event "atm.withdraw" { atm: A }  is A.withdraw
   ```
   Marble replays it against the model, flags the first marble that the model
   says couldn't happen, and evaluates every `never` rule on it. The same
   timeline view shows the real log.
2. **Refinement** (matches TLA+/Event-B). A detailed model says which of its
   steps are "the same marble" as an abstract model's steps; other steps are
   invisible:
   ```marble
   model BankWithLocks refines BankSimple
     A.withdraw  looks like A.take_money
     A.check     is invisible
   ```
   The checker confirms every detailed timeline, with invisible marbles hidden,
   is an allowed abstract timeline. The UI shows both diagrams side by side.
3. **Three engines behind one button**: exhaustive BFS (default), random
   simulation (`marble run --random 10000`) for huge models, and bounded
   symbolic search with an SMT solver (CLI only; Bitwuzla/Z3) for big numeric
   ranges and for proving `always` rules inductive (Apalache-style).
4. **Partial-order reduction and bitstate/swarm mode** (matches SPIN) for big
   models in the CLI.
5. **Clocks** (v2, UPPAAL-lite): `has timer: clock`, guards like
   `when timer > 3`, and promises like `within 5 seconds`. Drawn as a time ruler
   next to the lanes. Checked with zone abstraction.
6. **Chances** (v3, beyond all of the above except FizzBee): `choose with
   chance 1/10: lose message` lets Marble answer "how likely is this bad story?"
   by computing probabilities over the explored graph (a Markov chain).
7. **Tests as first-class** (matches Quint `run` and P test cases): `story`
   blocks run in CI via `marble test`, with JUnit/TAP output.
8. **Interop**: export the model to TLA+ (for TLC/Apalache/TLAPS) and traces
   to ITF JSON, so Marble users can graduate to the heavy tools without
   rewriting. Import ITF traces to view TLA+/Quint counterexamples as Marble
   timelines; this alone makes Marble's viewer useful to existing TLA+ users.
9. **Tooling**: LSP (diagnostics, hover shows a lane's state type, go to
   definition), formatter, REPL (`marble play`), VS Code extension and the
   web playground, sharing a model + trace as a URL.
10. **Code generation stubs** (like P, v3): generate a Rust/TypeScript state
    machine skeleton per lane kind, with the `on`/`step` handlers to fill in,
    plus a runtime monitor that checks `never` rules live.

### 7.4 Honest gaps that remain

- No interactive theorem prover for unbounded proofs; we lean on export to
  TLAPS and SMT-based inductive checks.
- Alloy is still better for pure structure ("find any graph where…"); Marble
  is about behavior over time.
- nuXmv/IC3-style symbolic engines will beat Marble on huge synchronous
  hardware-like models.

---

## 8. Strengths and weaknesses vs TLA+

### Strengths

- **Matches how people explain bugs.** A race condition is "B happened in the
  gap between A's two steps". Marble lets you write exactly that as a `never`
  pattern and shows exactly that as a picture.
- **Sequence diagrams are already familiar** from school projects and software
  docs; there's no new visual language to learn.
- **History rules without history variables.** In TLA+ you'd add ghost
  variables to remember "Alice already checked". Marble's watchers do it for you.
- **Stories catch over-constrained models,** the most common beginner mistake in
  TLA+ (a spec that passes because nothing can happen).
- **Messages and fairness are first-class and named in English,** so the
  common distributed-systems modeling chores (inboxes, lossy networks, WF/SF)
  take one phrase instead of a page.
- **Liveness made visible** via lassos with "repeats forever", and deadlocks
  explained via the wait-for ring.

### Weaknesses

- **Less general than TLA+.** No unbounded sets, no arbitrary first-order
  quantification in rules, no refinement between specs, no proofs (TLAPS).
  Marble is a model checker for small finite worlds on purpose.
- **Actor bias.** Lanes assume the system is "a few actors exchanging
  messages". Data-structure-heavy specs (e.g. a B-tree invariant) fit less
  naturally; they end up as one lane with lots of `shared` state, and the
  timeline view adds little there.
- **Pattern language can get subtle.** `then` vs `then right after` vs
  `then, without X,` is still logic; teens will get it wrong sometimes. The
  "explain" narration helps but doesn't remove the need to think.
- **Big lane counts don't draw well.** Past ~8 lanes the sequence diagram gets
  wide; we'd need lane folding ("show only lanes involved in the bug") which
  is doable from the watcher's matched marbles, but is extra work.
- **Two automata stacked (state × watcher) cost memory.** Many `never` rules
  with pattern variables can multiply the state space; we should check each
  rule in a separate pass by default.

### Where it sits

TLA+ is a mathematician's notebook. Timeline-first Marble is a **comic strip
of your system**: each panel is a marble, the checker draws the strip where
things go wrong, and the rules are written as "this strip must never appear".

---

## 9. Ideas worth borrowing even if another style wins

1. `story` / `forbidden story` as reachability tests with drawn witnesses.
2. `never A then B then C where …` history patterns compiled to watchers.
3. Lasso rendering with a "repeats forever" bracket.
4. Wait-for ring for `stuck`.
5. Trace shrinking plus "danger gap" shading for split steps.
6. One Trace JSON shared by CLI and browser, so a counterexample is a link.
