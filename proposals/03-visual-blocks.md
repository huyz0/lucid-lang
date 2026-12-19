# Proposal 03: Marble as Visual Blocks

> Style: Scratch-like snap-together blocks with an exact 1:1 text form.
> Author: design thread 3 of 10. Status: proposal, for comparison against the other nine.

## 1. Philosophy

A formal model is a description of a little world: some **things** that hold values, some **moves**
that change them, and some **rules** that must never break. TLA+ writes that world in set theory,
and that is the wall a teenager hits first. Marble writes it with blocks they already know how to
read, because Scratch, MakeCode and App Inventor taught a whole generation what an `if` block
and a `forever` block look like.

Four ideas drive the design:

1. **Shape is grammar.** A block can only snap where it makes sense. A boolean (hexagon) cannot go
   into a number slot (rounded oval). Most syntax errors become impossible to make rather than
   errors to explain.
2. **Colour is meaning.** Every category has one colour that stays the same in the editor, in the
   text form's syntax highlighting, and in the counterexample replay. Orange = state, blue = moves,
   red = rules, green = goals, purple = processes.
3. **Blocks and text are the same program.** Every block has exactly one text line, and every text
   line has exactly one block. Switching views never loses anything, so students can start in
   blocks and graduate to text without porting. Git diffs, code review and LLMs work on the text.
4. **The checker plays the bug back.** A failed check is not a trace dump; it is a replay. The
   blocks that ran light up step by step, values animate on the state board, and the broken rule
   flashes red.

What Marble deliberately does **not** expose: sets of sets, primed variables, `[][Next]_vars`,
stuttering, temporal formulas. All of these exist inside the checker; the student sees "moves",
"always" and "eventually".

## 2. Core concepts (the five block families)

| Family | Colour | Shape | Teen-level meaning | TLA+ equivalent |
|---|---|---|---|---|
| **World** (state) | orange | hat + variable rows | "What exists and what it starts as" | `VARIABLES`, `Init` |
| **Move** (action) | blue | C-shaped hat with a guard slot | "Something that can happen when…" | an action disjunct of `Next` |
| **Rule** (invariant) | red | hexagon hat | "This must always be true" | `[]Inv` |
| **Goal** (liveness) | green | hexagon hat with flag | "This must eventually happen" | `<>P`, `P ~> Q` |
| **Crowd** (processes) | purple | wrapper around moves | "Many copies of the same actor" | `\A self \in Procs` / PlusCal process |

Reporter blocks (ovals = numbers/text, hexagons = true/false) plug into slots:
`count of`, `all … are`, `some … is`, `+ - * mod`, `= ≠ < >`, `and or not`, `pick any`.

### 2.1 Types (kept small on purpose)

- `number from A to B` (always bounded, so the checker can finish)
- `yes/no`
- `one of {red, green, yellow}` (enumerations, shown as coloured chips)
- `list of T, length N` and `map from <enum or range> to T`
- `bag of T` (unordered collection, for message queues)

No unbounded integers, no strings beyond enum chips, no arbitrary sets of sets. If a model needs
more, that is a sign it should move to the text form with an advanced library, not that the core
should grow.

## 3. The text form (1:1 with blocks)

Each block is one keyword-led line; C-shaped blocks become indented bodies with `end`. The grammar
is line-oriented so the block editor can round-trip it losslessly (comments become sticky-note
blocks attached to the block below).

```
model <Name>

world
  <var> : <type> starts <expr>
  ...
end

move <name> [for each <p> in <Crowd>]
  when <condition>          # guard: the move can only happen if this is true
  set <var> to <expr>       # all `set` lines happen at the same instant
  ...
end

rule <name>
  always <condition>
end

goal <name>
  eventually <condition>            # or: whenever <c> then eventually <d>
  [fairly]                          # assume moves that stay possible are not ignored forever
end

crowd <Name> = <enum or range>      # a group of identical actors
```

Semantics in one paragraph (shown to students as a cartoon): **the world starts in its starting
values. Then, again and again, the checker picks any move whose `when` is true and does all of its
`set` lines at once. It tries every possible choice.** That is the whole of TLA+'s `Init /\ [][Next]_vars`
told without a single symbol.

Rules that keep that sentence true:

- All `set` lines in a move read the *old* values and write together (no ordering surprises).
- A variable not mentioned in a move keeps its value (no `UNCHANGED` boilerplate).
- `pick any x in S` inside a move creates a branch for each choice (non-determinism made visible:
  the block shows a little dice icon).
- `for each p in Crowd` on a move means "any one actor of the crowd can do this move"; inside, `p`
  is that actor, and `my x` is shorthand for `x[p]`.

## 4. Block appearance

Rendered as ASCII here; the browser editor draws them as SVG with real Scratch-style notches.

```
╭─────────────────────────────╮        ╭──────────────────────────────╮
│ 🌍 world                     │ orange │ 🔵 move  go green             │ blue
├─────────────────────────────┤        │   when ⬡ light = red ⬡        │
│  light : one of 🔴🟢🟡  starts 🔴 │        │   ┌──────────────────────── │
╰─────────────────────────────╯        │   │ set light to 🟢           │
                                        │   └──────────────────────── │
╭─────────────────────────────╮        ╰──────────────────────────────╯
│ 🛑 rule  never two greens     │ red
│   always ⬡ … ⬡               │
╰─────────────────────────────╯
```

## 5. Worked example 1: Traffic light

The "hello world". Introduces world, moves, a rule and a goal.

```
model TrafficLight

world
  light  : one of {red, green, yellow} starts red
  button : yes/no starts no
end

move press button
  when button = no
  set button to yes
end

move go green
  when light = red and button = yes
  set light to green
  set button to no
end

move slow down
  when light = green
  set light to yellow
end

move stop
  when light = yellow
  set light to red
end

rule never skips yellow
  always not (light = red and was light = green)
end

goal pedestrians get a turn
  whenever button = yes then eventually light = green
  fairly
end
```

New block introduced: `was <var>` reads the value before the last move. It is the only "time
travel" a beginner needs, and it covers most step-transition rules (TLA+'s `[][A => B]_v`).

Checker result: **all rules hold** over 6 reachable states; the state graph view shows the
red → green → yellow cycle as a ring, with the `press button` edges as small spurs.

## 6. Worked example 2: Bank transfer race condition

The "aha" model: two people share an account and each withdraws without locking. The read and the
write are separate moves, so they can interleave.

```
model SharedAccount

crowd People = {alice, bob}

world
  balance : number from -100 to 100 starts 100
  step    : map from People to one of {idle, read, done} starts idle
  seen    : map from People to number from -100 to 100 starts 0
end

move read balance for each p in People
  when my step = idle
  set my seen to balance
  set my step to read
end

move withdraw 60 for each p in People
  when my step = read and my seen >= 60      # "I checked, there was enough"
  set balance to my seen - 60                # BUG: writes based on a stale read
  set my step to done
end

rule never overdrawn
  always balance >= 0
end

rule money is not created
  always balance + 60 * (count of p in People where step[p] = done) <= 100 + 0
end
```

Checker result: **`money is not created` broken in 4 moves.**

The counterexample, as the student sees it (section 8 explains the UI):

| # | Who | Move | balance | alice | bob |
|---|---|---|---|---|---|
| 0 | | *start* | 100 | idle, seen 0 | idle, seen 0 |
| 1 | alice | read balance | 100 | read, seen 100 | idle |
| 2 | bob | read balance | 100 | read, seen 100 | read, seen 100 |
| 3 | alice | withdraw 60 | 40 | done | read, seen 100 |
| 4 | bob | withdraw 60 | **40** ❌ | done | done |

Both withdrew 60, only 60 left the account. The rule's hexagon turns red and the two `read balance`
blocks get a yellow "these happened back-to-back" bracket.

**The fix**, taught as a single block swap: replace the two moves with one `atomic` move, or add a
lock:

```
world
  ...
  lock : one of People or nobody starts nobody
end

move read balance for each p in People
  when my step = idle and lock = nobody
  set lock to p
  set my seen to balance
  set my step to read
end

move withdraw 60 for each p in People
  when my step = read
  if my seen >= 60 then set balance to my seen - 60
  set my step to done
  set lock to nobody
end
```

Re-run: **all rules hold** (23 states). Students see the state graph shrink and the bad corner
disappear, which is the lesson.

## 7. Worked example 3: Dining philosophers

Shows crowds, neighbours, deadlock, and a liveness goal.

```
model DiningPhilosophers

crowd Phil = number from 0 to 4

world
  fork   : map from (number from 0 to 4) to (one of Phil or nobody) starts nobody
  state  : map from Phil to one of {thinking, hungry, eating} starts thinking
end

define left  of p = p
define right of p = (p + 1) mod 5

move get hungry for each p in Phil
  when my state = thinking
  set my state to hungry
end

move take left for each p in Phil
  when my state = hungry and fork[left of p] = nobody
  set fork[left of p] to p
end

move take right for each p in Phil
  when my state = hungry and fork[left of p] = p and fork[right of p] = nobody
  set fork[right of p] to p
  set my state to eating
end

move put down for each p in Phil
  when my state = eating
  set fork[left of p] to nobody
  set fork[right of p] to nobody
  set my state to thinking
end

rule no fork sharing
  always all p in Phil are (state[p] = eating implies
                            fork[left of p] = p and fork[right of p] = p)
end

goal nobody starves
  for each p in Phil: whenever state[p] = hungry then eventually state[p] = eating
  fairly
end
```

`define` is a "custom block" (Scratch's *My Blocks*): a pink reporter with a name and a slot.

Checker result: **stuck! (deadlock) after 10 moves.** Every philosopher picked up their left fork.
The visual shows the five philosophers around a table (the checker recognises a `crowd` over
`0..N` plus a `map` keyed by the same range and offers the **ring layout** automatically), every
fork coloured by its holder, and a speech bubble on each: "waiting for right fork".

Deadlock is checked by default: "no move is possible and you didn't say `allow stopping`" is
reported like a broken rule, with its own icon (⏸).

The classic fix (philosopher 4 picks right first) is one `if` block in `take left`/`take right`.
After the fix, `no fork sharing` holds, deadlock is gone, and `nobody starves` holds under
`fairly`; without `fairly` the checker shows a **lasso** (a loop where philosopher 2 is ignored
forever) and explains that "you need to promise the scheduler is fair".

## 8. Properties, and how failures are shown

### 8.1 Property blocks

| Block | Text | Means | Checked as |
|---|---|---|---|
| 🛑 rule | `always P` | P in every reachable state | invariant (BFS) |
| 🛑 rule | `always P` using `was x` | every single move respects P | action property |
| 🏁 goal | `eventually P` | every run reaches P | liveness (SCC / lasso search) |
| 🏁 goal | `whenever P then eventually Q` | P leads to Q | leads-to |
| ⏸ (implicit) | `allow stopping` to disable | never stuck | deadlock check |
| 🔎 example | `can reach P` | some run reaches P (a *witness*) | reachability, shown as a success trace |

`can reach` is unusual for a formal tool but crucial for teaching: students write "it is possible
for both to eat at once" and *see* a run that does it, which makes the model feel real before they
start proving it safe.

Fairness is a single toggle word `fairly` (weak fairness on every move). Advanced users can attach
`fair` to individual moves in the text form; the block editor shows a small ⚖ badge.

### 8.2 Counterexample replay (the main UI)

The browser window has three panes:

```
┌──────────────┬─────────────────────────────┬──────────────────┐
│ Block        │  Stage                       │  Timeline        │
│ palette      │  (state board: auto-layout   │  0 start         │
│              │   of the world: chips, bars, │  1 alice: read   │
│ + script     │   rings, tables)             │  2 bob: read     │
│ canvas       │                              │  3 alice: withdr │
│              │                              │  4 bob: withdr ❌ │
└──────────────┴─────────────────────────────┴──────────────────┘
          [⏮] [◀] [▶] [⏭]   speed ━━●━━   [show all states graph]
```

- **Scrubbing** the timeline highlights, in the script canvas, the exact move block that fired at
  that step (glowing outline, like Scratch's running-script glow) and the `when` condition that
  allowed it.
- **Values that changed** pulse on the stage. Variables are drawn by type: enums as coloured chips,
  numbers as bars with their range, maps as rows or (when the ring heuristic matches) a circle.
- **The broken rule** is shown with each sub-expression evaluated inline, like a debugger watch:
  `balance (40) + 60 * count(2) <= 100` → `160 <= 100` → **false**.
- **Lassos** (liveness failures) are drawn as a timeline that bends back into a loop with a
  "repeats forever" arrow.
- **"What if?" mode:** at any step, the student can pick a different enabled move from a dropdown
  and the checker explores from there. This makes the state space tangible.
- **State graph** view: force-directed graph of all reachable states (capped, with clustering past
  ~2,000 nodes), counterexample path in red. Hovering a node shows the stage for that state.

Every trace also has a **shareable link** (the model text + trace, compressed into the URL hash), so
a teacher can post "here's the bug" in a class chat.

## 9. Rust / WASM implementation sketch

```
marble/
  crates/
    marble-syntax/     # lexer + parser for the text form (logos + hand-written recursive descent)
    marble-ast/        # typed AST; every node carries a stable BlockId
    marble-blocks/     # AST <-> block tree (JSON) mapping, layout hints, round-trip tests
    marble-types/      # type checker: bounded ranges, enum chips, maps, bags
    marble-ir/         # lowered IR: compiled guards & updates over a packed state vector
    marble-check/      # explicit-state model checker
    marble-wasm/       # wasm-bindgen facade used by the web app
    marble-cli/        # `marble check model.marble` for CI and power users
  web/
    editor/            # Blockly-style block canvas (custom SVG renderer, not Blockly itself,
                       #   to keep shapes and colours fully Marble's own) + CodeMirror text view
    stage/             # state board renderer (SVG; canvas fallback for big maps)
    timeline/          # trace player
```

**Single source of truth.** The canonical program is the AST. The block editor edits a block tree
that maps 1:1 to AST nodes (`BlockId` is stored in both), and the text view pretty-prints the same
AST. Edits in either view produce AST patches; a property test (`proptest`) checks
`parse(print(ast)) == ast` and `blocks_to_ast(ast_to_blocks(ast)) == ast` for random ASTs.

**Checker core (`marble-check`):**

- State = `Box<[u32]>` packed vector; each variable gets a fixed slot range computed from its
  bounded type, so hashing and equality are a memcmp.
- Moves are compiled to closures (or a small bytecode for WASM size) `fn(&State) -> SmallVec<State>`;
  `for each p` and `pick any` expand into multiple successors.
- BFS with a `hashbrown` visited set storing 64-bit fingerprints plus a parent pointer table for
  trace reconstruction (shortest counterexamples, which are the easiest to understand).
- Symmetry reduction for `crowd`s when the model never compares actor identities by order
  (detected syntactically), which cuts dining philosophers and bank models a lot.
- Liveness: build the state graph, run Tarjan SCC restricted to fair cycles, emit a lasso.
- Runs in a Web Worker; streams progress (`states found`, `queue size`) every 50 ms; cancelable.
- Native CLI uses `rayon` for parallel BFS; WASM build is single-threaded by default with an
  optional `wasm-bindgen-rayon` path when cross-origin isolation is available.
- Budget: default cap of 1M states in the browser with a friendly "your world is too big, try
  smaller ranges" message that points at the variable contributing most to the state count.

**WASM API (sketch):**

```rust
#[wasm_bindgen]
pub fn parse(text: &str) -> JsValue;                 // AST + diagnostics (with BlockIds)
#[wasm_bindgen]
pub fn blocks_to_text(block_json: &str) -> String;
#[wasm_bindgen]
pub struct Checker { /* ... */ }
#[wasm_bindgen]
impl Checker {
    pub fn new(ast_json: &str, opts: JsValue) -> Result<Checker, JsValue>;
    pub fn step(&mut self, budget_ms: u32) -> JsValue; // progress | Done(result)
    pub fn trace(&self) -> JsValue;                    // [{state, move_block_id, actor}]
    pub fn successors(&self, state_idx: u32) -> JsValue; // for "what if?" mode
}
```

Diagnostics always carry a `BlockId`, so a type error appears as a red outline and a speech bubble
on the offending block, not a line number.

## 10. Strengths and weaknesses vs TLA+

### Strengths

- **Lowest possible entry cost.** Anyone who has used Scratch can read a Marble model in minutes.
  Shape-checking removes most syntax errors before the checker ever runs.
- **Semantics a teenager can state in one sentence** ("pick any possible move, do all its sets at
  once, try every choice"), with no primes, `UNCHANGED`, or stuttering to explain.
- **Counterexamples are animations, not text dumps,** tied back to the exact blocks that ran.
- **`can reach` witnesses and "what if?" mode** make exploration playful, which TLC does not offer.
- **Text form is real code**: diffable, reviewable, LLM-friendly, usable in CI via `marble-cli`.
- **Runs entirely in the browser** (WASM), no Java install, shareable via URL.

### Weaknesses

- **The beginner core is less expressive than TLA+.** No unbounded sets or first-class set theory
  in the teen palette. Section 12 adds an Advanced and a Pro tier (refinement, symbolic checking,
  inductive invariants, proofs via export) so experts are not capped, but those tiers are where
  the "teen-readable" promise weakens.
- **Blocks get unwieldy past ~200 lines.** Scratch has the same problem. Mitigations: collapse
  blocks, `define` custom blocks, and the text form; but large models will live in text.
- **Explicit-state first.** v1 has TLC-like state-explosion limits, made worse by the browser
  memory cap. The symbolic backend in section 12 is real work and lands later.
- **Bounded types are mandatory.** That is a feature for teaching and for termination, but users
  must pick bounds, and a bug that needs `balance = 101` is invisible if the range stops at 100.
  The checker should warn when a value hits the edge of its range.
- **Two editors to maintain.** The 1:1 guarantee costs engineering: every new language feature needs
  a block design, a text form, and round-trip tests.
- **Visual polish is the product.** If the stage auto-layout is poor, the main advantage disappears;
  that UI is a large part of the effort.

## 11. What this proposal contributes to the final Marble, whatever style wins

Even if the final language is text-first, these ideas are cheap to keep and high value:

1. Words over symbols: `world`, `move … when … set`, `rule always`, `goal eventually`, `fairly`.
2. All `set`s in a move are simultaneous; unmentioned variables keep their values.
3. Bounded, colour-coded types so the checker always finishes and the stage can draw them.
4. Counterexample replay that highlights source and animates the state board.
5. `can reach` witnesses and "what if?" exploration.
6. A block editor as an *optional view* over the text AST, for classrooms.

## 12. Feature richness: comparison with other languages and tools

Easy to read must not mean toy. The goal is that a Marble model can do what people reach for TLA+,
Quint, Alloy, P or SPIN to do, with the advanced parts kept out of the beginner palette. Marble is
organised in three tiers that share one AST, one text form and one checker:

- **Core** (teen palette, sections 3 to 8): world, moves, rules, goals, crowds, bounded types.
- **Advanced** (an "Advanced" palette drawer, off by default): messages and channels, parameters,
  modules, general temporal logic, simulation, tests, clocks, probabilities.
- **Pro** (text-first, blocks still exist but are plainer): refinement, symbolic checking,
  inductive invariants, proof export, open-ended parameters.

Every Advanced and Pro feature still has a block, so the 1:1 rule holds.

### 12.1 Feature matrix

Legend: ✅ built in, 🟡 partial or via another tool, ❌ not available. Marble columns show the
tier where the feature lives and whether it is v1 or later (roadmap).

| Feature | TLA+ / TLC | PlusCal | Quint | Apalache | Alloy 6 | P | Promela / SPIN | FizzBee | **Marble** |
|---|---|---|---|---|---|---|---|---|---|
| Readable by a beginner | ❌ math notation | 🟡 | 🟡 programmer syntax | ❌ | 🟡 | 🟡 | 🟡 C-like | ✅ Python-like | ✅ blocks + plain words (Core) |
| Visual / block editing | ❌ | ❌ | ❌ | ❌ | 🟡 instance viewer only | ❌ | ❌ | 🟡 diagrams | ✅ full editor (Core, v1) |
| Safety invariants | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ monitors | ✅ assert / LTL | ✅ | ✅ `rule always` (Core, v1) |
| Action / step properties | ✅ `[][A]_v` | ✅ | ✅ | ✅ | ✅ | 🟡 | 🟡 | ✅ | ✅ `was x` (Core, v1) |
| Liveness + fairness | ✅ WF/SF | ✅ `fair` | ✅ | 🟡 bounded lassos | 🟡 bounded | ✅ hot/cold monitors | ✅ LTL, weak fairness | ✅ | ✅ `eventually`, `fairly`; strong fairness `fair strongly` (Core / Advanced, v1) |
| Full LTL formulas | ✅ | ✅ | ✅ | 🟡 | ✅ | ❌ | ✅ | 🟡 | ✅ `always`, `eventually`, `until`, `next` blocks (Advanced, v1) |
| Reachability witnesses | 🟡 via negated invariant | 🟡 | ✅ `--witnesses` | 🟡 | ✅ `run` | 🟡 | 🟡 | 🟡 | ✅ `can reach` as first-class (Core, v1) |
| Deadlock detection | ✅ | ✅ | 🟡 | ✅ | ❌ | ✅ | ✅ invalid end states | ✅ | ✅ on by default (Core, v1) |
| Processes / actors | 🟡 by hand | ✅ | 🟡 by hand | 🟡 | 🟡 | ✅ machines | ✅ proctypes | ✅ roles | ✅ `crowd` (Core, v1) |
| Atomicity control | by action size | ✅ labels | by action size | by action size | n/a | per handler | ✅ `atomic`, `d_step` | ✅ `atomic`/`serial` blocks | ✅ one move = one atomic step; `step` splits a move (Core, v1) |
| Message channels (sync, FIFO, lossy, unordered) | 🟡 by hand | 🟡 | 🟡 by hand | 🟡 | 🟡 | ✅ events | ✅ channels | ✅ | ✅ `channel` block with `fifo`/`bag`/`lossy`/`duplicating` flags (Advanced, v1) |
| Non-determinism | ✅ `\E` | ✅ `either`/`with` | ✅ `nondet` | ✅ | ✅ | ✅ `choose`/`$` | ✅ `if` with guards | ✅ `any`/`oneof` | ✅ `pick any` (Core, v1) |
| Symmetry reduction | ✅ | ✅ | ❌ | ❌ | ✅ automatic | ❌ | 🟡 | 🟡 | ✅ automatic for crowds (Core, v1) |
| Partial-order reduction | ❌ | ❌ | ❌ | ❌ | n/a | 🟡 | ✅ | ❌ | ✅ for independent crowd moves (roadmap) |
| Random simulation | ✅ `-simulate` | ✅ | ✅ `quint run` | 🟡 | 🟡 | ✅ systematic testing | ✅ | ✅ | ✅ "Shake it" button: random runs, many seeds (Core, v1) |
| Unit tests / scenarios | ❌ | ❌ | ✅ `run` tests | 🟡 | ✅ `check`/`run` | ✅ test cases | 🟡 | 🟡 | ✅ `scenario` block: scripted moves then expectations (Advanced, v1) |
| Interactive REPL / step-by-step | 🟡 | 🟡 | ✅ REPL | ❌ | ✅ evaluator | ❌ | 🟡 interactive mode | 🟡 | ✅ "what if?" mode + text REPL (Core, v1) |
| Counterexample visualisation | 🟡 trace explorer | 🟡 | 🟡 text tables | 🟡 | ✅ graph instances | 🟡 logs | 🟡 MSC charts | ✅ diagrams | ✅ animated stage + block highlight + sequence diagram + state graph (Core, v1) |
| Sequence (message) diagrams | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ MSC | ✅ | ✅ auto when channels are used (Advanced, v1) |
| Parameters / constants | ✅ CONSTANTS | ✅ | ✅ | ✅ | ✅ scopes | ✅ | ✅ `#define` | ✅ | ✅ `setting N = 3` with a slider in the UI (Advanced, v1) |
| Modules / reuse | ✅ EXTENDS / INSTANCE | 🟡 | ✅ modules | ✅ | ✅ | ✅ | 🟡 `#include` | 🟡 | ✅ `use` + custom blocks + shareable block libraries (Advanced, v1) |
| Types / static checking | ❌ untyped (Apalache adds) | ❌ | ✅ | ✅ Snowcat | ✅ | ✅ | ✅ | 🟡 | ✅ bounded types, checked as you snap (Core, v1) |
| Rich data (records, sequences, sets, maps, relations) | ✅ | ✅ | ✅ | ✅ | ✅ relations | ✅ | 🟡 | ✅ | ✅ `record`, `list`, `set`, `map`, `bag`, `relation` (Core: list/map/bag; Advanced: the rest) |
| Unbounded / open parameters | ✅ via proofs | 🟡 | 🟡 | 🟡 | ❌ bounded scopes | ❌ | ❌ | ❌ | 🟡 checked for each size 1..N, plus proof export (Pro, roadmap) |
| Refinement (spec implements spec) | ✅ | ✅ | 🟡 | ✅ | 🟡 | ❌ | ❌ | ❌ | ✅ `implements` block with a mapping (Pro, roadmap) |
| Symbolic / SMT bounded checking | ❌ | via Apalache | ✅ via Apalache | ✅ | ✅ SAT | ❌ | ❌ | ❌ | ✅ SMT backend (Z3 native, bounded depth) (Pro, roadmap) |
| Inductive invariant checking | ❌ | via Apalache | ✅ via Apalache | ✅ | 🟡 | ❌ | ❌ | ❌ | ✅ "is this rule self-sustaining?" check (Pro, roadmap) |
| Machine-checked proofs | ✅ TLAPS | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | 🟡 export to TLA+ for TLAPS (Pro, roadmap) |
| Real-time / clocks | 🟡 by hand | 🟡 | 🟡 | 🟡 | 🟡 | ✅ timers | 🟡 | 🟡 | ✅ `clock` + `after N ticks` (discrete time) (Advanced, roadmap) |
| Probabilities / performance | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | ✅ `pick with chance 10%` + expected-steps report (Advanced, roadmap) |
| State-space size reduction tools (bitstate, disk) | ✅ disk queue | ✅ | n/a | n/a | n/a | 🟡 | ✅ bitstate | 🟡 | ✅ fingerprints, bitstate "quick check" mode, on-disk queue in CLI (CLI, roadmap) |
| Runs in browser, no install | ❌ Java | ❌ | 🟡 | ❌ JVM | ❌ JVM | ❌ .NET | ❌ C toolchain | ✅ web playground | ✅ WASM (v1) |
| Interop | n/a | → TLA+ | → TLA+ / Apalache | TLA+ | n/a | → C#/Java | → C verifier | n/a | ✅ export TLA+ and Quint; import a TLA+ subset (Pro, roadmap) |
| Editor tooling | ✅ VS Code, Toolbox | ✅ | ✅ LSP | 🟡 | ✅ IDE | ✅ | 🟡 | ✅ | ✅ block editor + LSP for VS Code + CLI for CI (v1) |
| Trace links / sharing | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | 🟡 | ✅ model + trace in a URL (Core, v1) |
| Teaching material built in | ❌ | ❌ | 🟡 | ❌ | 🟡 | ❌ | ❌ | 🟡 | ✅ guided levels, hints on broken rules (Core, v1) |

Also considered: NuSMV/nuXmv (BDD and IC3 symbolic checking, CTL; Marble's SMT backend and
inductive check cover the same ground for its use case), UPPAAL (dense-time timed automata with a
graphical editor; Marble only offers discrete time, so hard real-time models stay in UPPAAL),
mCRL2 (process algebra; more theory than Marble wants to show), and Event-B/Rodin (refinement-
first with proofs; Marble's `implements` + TLA+ export is the lighter route).

### 12.2 What the Advanced and Pro blocks look like in text

```
setting N = 3                                  # slider in the UI, CLI: --set N=5

channel net : fifo of Msg, lossy               # also: bag, duplicating, capacity 4

move send ping for each p in Node
  when my state = idle
  send {kind: ping, from: p} on net
end

move receive for each p in Node
  when receive m on net where m.from != p     # guard binds m from the channel
  set my seen to my seen + 1
end

goal always answered
  always (my asked implies eventually my answered) for each p in Node
end

scenario two pings then quiet
  do send ping as 0, send ping as 1, receive as 2
  expect count of net = 1
end

spec Account implements AbstractBank
  map balance to total                         # refinement mapping
end
```

### 12.3 Where Marble is still behind, honestly

- **Proofs:** TLAPS and Event-B can prove properties for every size; Marble v1 can only check
  bounded instances. The export path closes this for experts, not for beginners.
- **Dense real time:** UPPAAL remains the right tool for timed automata with continuous clocks.
- **Code conformance:** P and Coyote test real implementation code against the model. Marble has
  no runtime monitoring in v1; a `marble-monitor` crate that replays production traces against a
  model is a good roadmap item.
- **Maturity:** TLC and SPIN have decades of optimisation. Marble's checker will be slower per state
  at first; the Rust core and symmetry reduction narrow the gap for typical teaching-sized models.

### 12.4 Implementation impact

The extra features add these crates to section 9:

- `marble-smt` (Pro): lowers the IR to SMT-LIB for Z3 (native CLI only; the browser calls a server
  or shows "run this in the CLI").
- `marble-sim`: random and seeded simulation, shared with the "Shake it" button.
- `marble-export`: TLA+ and Quint pretty-printers from the AST.
- `marble-lsp`: language server for the text form, using `tower-lsp`.
- `marble-monitor` (roadmap): checks recorded real-system traces against a model.
