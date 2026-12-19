# Proposal 10: Marble as Tokens and Places

> Style: **tokens and places**, inspired by Petri nets. The model is a table of
> bowls. Marbles sit in bowls. Moves pick marbles up from some bowls and drop
> them into others. That's the whole language.

## 1. Philosophy

TLA+ asks a beginner to think in predicates over primed and unprimed variables.
That is a powerful idea, but it is not a picture. A Petri net *is* a picture,
and its semantics fit in one sentence a teenager can repeat back:

> **A move can happen when every bowl it takes from has the marbles it needs.
> When it happens, those marbles leave, and new marbles land in other bowls.**

Design principles:

1. **Everything is physical.** State = marbles in bowls. No hidden variables. If
   you can't see it on the board, it doesn't exist.
2. **Moves are local.** A move only touches the bowls it names. This makes
   concurrency the *default*: two moves that touch different bowls are obviously
   independent, which is exactly how you explain race conditions.
3. **Marbles can carry a label** (a colour, a number, a name). This is the
   "coloured Petri net" extension that keeps models short without abandoning
   the picture: a marble labelled `alice` is still one marble.
4. **The file and the board are the same thing.** Every construct in the text
   has exactly one drawing, and the browser editor round-trips both ways.
5. **Rules are stated about bowls.** "There is never more than one marble in
   `crossing`" reads like a sentence and is drawn as a red line on the bowl.

Vocabulary (kept deliberately small; no Greek, no symbols a teen has to look up):

| Marble word | Petri net term | TLA+ analogue |
|---|---|---|
| `bowl` | place | a variable (a bag of values) |
| `marble` | token | a value |
| `move` | transition | an action |
| `take` / `put` | input / output arcs | `x` / `x'` |
| `board` | marking | a state |
| `start` | initial marking | `Init` |
| `always` | safety invariant | `[]P` |
| `eventually` | liveness | `<>P` |
| `never stuck` | deadlock freedom | `[](ENABLED Next)` |

## 2. Syntax

### 2.1 Shape of a file

```marble
model TrafficLight

kinds                        -- optional: names for marble labels
  Colour = red | green | yellow

bowls
  light : Colour             -- a bowl that holds Colour marbles
  timer                      -- a bowl of plain (unlabelled) marbles

start
  light has red
  timer has 3                -- three plain marbles

move go_green
  take red from light
  put green into light

...

rules
  always   count(light) == 1
  never stuck
```

Sections, always in this order: `model`, `kinds?`, `bowls`, `start`, one or
more `move`, `rules`. Indentation-sensitive (like Python) so there are no braces
to balance. Comments start with `--`.

### 2.2 Bowls and marbles

```marble
bowls
  queue  : Name              -- holds labelled marbles
  tokens                     -- holds plain marbles
  seat   : Name, holds 1     -- capacity: the checker treats overflow as a bug
  log    : list of Name      -- ordered bowl (a tube): take from front, put on back
```

- A plain bowl is a counter. `timer has 3` means three marbles.
- A labelled bowl is a bag (multiset). `queue has alice, bob, bob`.
- `holds N` sets a capacity. Putting a marble into a full bowl is reported as
  an error with a trace, never silently ignored.
- `list of` makes an ordered tube. This is the one concession to FIFO channels,
  which come up constantly in distributed-system models.

### 2.3 Moves

```marble
move name(p : Kind, q : Kind)       -- parameters are picked by the checker
  when  p != q                      -- optional guard on labels
  take  p from a                    -- take one marble labelled p from bowl a
  take  2 from b                    -- take two plain marbles
  look  q in c                      -- needs q in c, but leaves it there (read arc)
  check  d is empty                 -- inhibitor arc: bowl must be empty
  put   p into c
  put   q + 1 into counter          -- labels can be small arithmetic
```

Semantics, in teen words:

1. The checker tries **every choice** of parameters.
2. A choice is *ready* if every `take`/`look` can be satisfied and every `when`
   and `check` is true.
3. Doing the move removes all `take` marbles at once, then adds all `put`
   marbles at once. A move is **atomic**: nothing else happens in between.
4. If several moves are ready, *any one* may happen next. That's
   nondeterminism, explained as "you don't get to choose who goes first".

Atomicity being the unit of the move is the key teaching lever: to model a
race, you split one move into two (see the bank example).

### 2.4 Number marbles

Sometimes a bowl is "a number" (a balance, a counter). Marble allows a
**number bowl**, which holds exactly one marble with a number on it:

```marble
bowls
  balance : number, start 100
```

`take b from balance` / `put b - 10 into balance` is the explicit form; the
shorthand `change balance to balance - 10` desugars to it. The board draws a
number bowl as a single big marble with the value printed on it.

### 2.5 Groups (structure without abstraction overload)

Repeated structure is written once with `for each`:

```marble
kinds
  Phil = 1..5

bowls
  thinking, hungry, eating : Phil
  fork : Phil                 -- fork i is a marble labelled i
```

Arithmetic on labels supports `+`, `-`, `mod`, comparisons, and `next(p)` /
`prev(p)` for wrap-around ranges.

## 3. Rules (properties)

Rules are written as sentences about bowls:

```marble
rules
  always  count(crossing) <= 1
  always  count(fork) + 2 * count(eating) == 5     -- a conservation law
  always  balance(alice) + balance(bob) == 200
  always  not (red in ns and red in ew) is false   -- any boolean expression
  never   green in ns and green in ew              -- sugar for always not
  never stuck                                      -- no deadlock
  eventually  bob in done                          -- liveness, under fairness
  every hungry p eventually eating p               -- leads-to: hungry p ~> eating p
  fair move eat                                    -- weak fairness for a move
```

Built-in helpers: `count(bowl)`, `count(label in bowl)`, `x in bowl`,
`bowl is empty`, `sum(bowl)` for number marbles.

Two extras that fall out of Petri nets for free and are great for teaching:

- `always conserved fork, eating*2` asks the checker to *prove* a weighted
  marble count never changes (a P-invariant). It's checked symbolically by
  linear algebra, not by exploring states, so it works for unbounded models.
- `bounded` asks "can any bowl grow forever?", reported with a pumping trace
  (a loop that adds marbles each time round).

## 4. Worked examples

### 4.1 Traffic light (two directions)

```marble
model Crossroads

kinds
  Colour = red | green | yellow
  Road   = ns | ew

bowls
  light : (Road, Colour)       -- a marble is a pair, e.g. (ns, red)
  turn  : Road                 -- whose turn it is to go green

start
  light has (ns, red), (ew, red)
  turn  has ns

move go_green(r : Road)
  take r from turn
  take (r, red) from light
  look (other(r), red) in light      -- the other road must be red
  put  (r, green) into light

move go_yellow(r : Road)
  take (r, green) from light
  put  (r, yellow) into light

move go_red(r : Road)
  take (r, yellow) from light
  put  (r, red) into light
  put  other(r) into turn

rules
  never   (ns, green) in light and (ew, green) in light
  always  count(light) == 2
  never stuck
  fair move go_green, go_yellow, go_red
  every r eventually (r, green) in light
```

The board: two big bowls side by side, each holding a coloured marble; a small
`turn` bowl between them with an arrow marble. Running the simulator animates
marbles rolling along the arcs.

**Teaching beat:** delete the `look (other(r), red)` line. The checker finds
`go_green(ns), go_yellow(ns), go_red(ns), go_green(ew)` is fine, but removing
`turn` too lets both roads go green; the counterexample shows two green
marbles at once with the broken rule glowing red.

### 4.2 Bank transfer race condition

Two transfers run at once. Each reads the balance, then writes it back. The
bug: both read before either writes.

```marble
model BankRace

kinds
  Who = t1 | t2

bowls
  balance : number, start 100
  ready   : Who                  -- transfer hasn't started
  read    : (Who, number)        -- transfer has read a value, holds it in hand
  done    : Who

start
  ready has t1, t2

-- step 1: read the balance (look, don't take: reading doesn't change it)
move read_balance(w : Who, b : number)
  take w from ready
  look b in balance
  put  (w, b) into read

-- step 2: write balance = what I read - 30
move write_balance(w : Who, b : number, old : number)
  take (w, b) from read
  take old from balance
  put  b - 30 into balance
  put  w into done

rules
  always  sum(balance) >= 0
  -- when both are done, 60 should be gone
  always  count(done) == 2 implies sum(balance) == 40
```

Counterexample, shown as a filmstrip of boards:

```
 1. start            balance=100  ready={t1,t2}
 2. read_balance t1  read={(t1,100)}
 3. read_balance t2  read={(t1,100),(t2,100)}
 4. write_balance t1 balance=70   done={t1}
 5. write_balance t2 balance=70   done={t1,t2}   ✗ rule broken: expected 40
```

**The fix in Marble is visual:** add a `lock` bowl with one plain marble.
`read_balance` takes it, `write_balance` puts it back. On the board the student
literally sees there is only one key on the table, and the checker confirms
the rule now holds in all 6 reachable boards.

```marble
bowls
  lock                           -- one plain marble = the key

start
  lock has 1

move read_balance(w : Who, b : number)
  take 1 from lock               -- + this line
  ...
move write_balance(...)
  ...
  put 1 into lock                -- + this line
```

### 4.3 Dining philosophers

```marble
model Philosophers

kinds
  Phil = 1..5

bowls
  thinking : Phil
  has_left : Phil
  eating   : Phil
  fork     : Phil      -- fork p sits between philosopher p and next(p)

start
  thinking has 1..5
  fork     has 1..5

move pick_left(p : Phil)
  take p from thinking
  take p from fork
  put  p into has_left

move pick_right(p : Phil)
  take p from has_left
  take next(p) from fork
  put  p into eating

move put_down(p : Phil)
  take p from eating
  put  p, next(p) into fork
  put  p into thinking

rules
  always conserved fork, has_left, eating*2     -- forks are never lost or doubled
  never stuck
  fair move pick_right, put_down
  every p in thinking eventually p in eating
```

Result: `never stuck` fails. The trace is five `pick_left` moves in a row;
the final board shows every philosopher holding one fork, `fork` empty, and
every move greyed out. The deadlock is the *picture*: an empty bowl in the
middle of the table and nobody can move.

Fix discussed in the tutorial: add a `waiter` bowl with 4 plain marbles that
`pick_left` must take (only four may sit down at once). Checker: all rules hold,
`conserved` proven symbolically.

## 5. Checker and counterexamples

### 5.1 What gets checked

1. **Rules about boards** (`always`, `never`): breadth-first search over
   reachable boards, so the first counterexample found is a **shortest** one.
   Shortest traces matter far more for teenagers than for experts.
2. **`never stuck`**: a board where no move is ready and which isn't marked as
   an `end` board (`end when count(done) == 2`).
3. **Liveness** (`eventually`, `every ... eventually`): nested DFS / SCC search
   on the reachability graph with weak fairness per `fair move`. A failure is a
   *lasso*: a path then a loop that goes round forever.
4. **`conserved`** (P-invariants) and **`bounded`**: computed from the
   incidence matrix (Farkas' algorithm / LP), no state exploration needed. For
   coloured nets the checker unfolds labels first.
5. **Capacity overflow** and **type errors** in labels are always on.

State-space reduction that fits the metaphor:

- **Partial order reduction** via stubborn sets: moves that touch disjoint bowls
  commute. This is natural in nets because independence is syntactic.
- **Symmetry** on `kinds` declared `symmetric` (e.g. philosophers): rotating
  labels gives the same board.
- Boards are hashed as sorted multisets; a 64-bit fingerprint table like TLC.

### 5.2 How a counterexample is shown

The browser view has three panes:

1. **The board** (centre): bowls as circles, moves as bars, arcs as arrows.
   During replay, marbles animate along arcs with a short physics roll (the
   brand moment). Bowls involved in the broken rule pulse red, and the rule's
   text is pinned above them with live values (`count(crossing) = 2, needs <= 1`).
2. **The filmstrip** (bottom): one thumbnail per step. Scrub, step, play. Each
   step labelled with the move and its chosen parameters (`write_balance t2`).
3. **The "who could go" panel** (right): at the selected step, every ready
   move is listed; clicking one forks the trace and lets the student explore
   "what if a different move had gone first". This turns the counterexample
   into an interactive what-if, which is the single best way to teach
   interleaving.

For liveness failures the filmstrip bends into a loop with a ↻ badge. For
deadlock, all move bars fade to grey and an empty-bowl highlight explains why
each move is not ready ("`pick_right 3` needs fork 4, but fork is empty").

The **state graph view** (optional tab) draws the reachability graph with the
trace path highlighted, for students ready to see "the space of all futures".

## 6. Implementation sketch (Rust + WASM)

```
marble/
  crates/
    marble-syntax    -- lexer (logos), indentation-aware parser (hand-written
                        recursive descent for good errors), AST, pretty-printer
    marble-core      -- type check, desugar to a coloured net IR
    marble-net       -- IR: places, transitions, arc expressions, guards;
                        unfolding to a plain P/T net where finite
    marble-check     -- explorer (BFS, fingerprints), POR, symmetry,
                        liveness (SCC, fairness), invariants (Farkas/LP)
    marble-trace     -- counterexample format (JSON), what-if replay
    marble-cli       -- `marble check model.mbl`
    marble-wasm      -- wasm-bindgen API: parse, check (incremental, in a Web
                        Worker), step, ready_moves(board)
  web/
    TypeScript + SVG board renderer, layout via ELK (layered) with
    user-pinned positions saved as a side-car `model.mbl.layout.json`
```

Key data types:

```rust
struct Board { bowls: Vec<Bag> }                 // index = place id
enum Bag { Plain(u32), Labelled(SmallMultiset<Value>), Tube(VecDeque<Value>) }

struct Move {
    params: Vec<(Name, KindId)>,
    guard: Expr,
    takes: Vec<Arc>, looks: Vec<Arc>, checks: Vec<Expr>, puts: Vec<Arc>,
}

fn ready(board: &Board, mv: &Move) -> impl Iterator<Item = Binding>;
fn fire(board: &Board, mv: &Move, b: &Binding) -> Result<Board, FireError>;
```

Binding search: pattern-match `take` arcs first, ordered by smallest bowl, to
bind parameters cheaply (the standard coloured-Petri-net binding trick), then
enumerate any still-free parameters over their finite kind.

Browser: checking runs in a Web Worker so the UI stays live; progress streams
as `{boards_seen, frontier, depth}`. A 1M-board model should check in a few
seconds in WASM; a hard cap with a friendly message ("this model has more
than 5 million boards; try fewer philosophers") replaces running out of memory.

Interop: export to PNML (standard Petri net XML) so models open in existing
tools, and a TLA+ export for students who graduate.

## 7. Strengths and weaknesses vs TLA+

**Strengths**

- **Semantics fit in one sentence**, and the diagram *is* the model. No gap
  between "the picture in my head" and "the spec".
- **Concurrency is the default**, not something encoded with interleaving
  predicates. Races, locks, deadlocks and resources all have a physical image
  (a key, an empty bowl, two hands reaching).
- **Atomicity is visible**: one move = one atomic step. Splitting a move is how
  you express a race, which is the lesson most beginners need.
- **Resource reasoning for free**: conservation (P-invariants) and boundedness
  are proved symbolically, with no state explosion.
- **Shortest, animated counterexamples** with a what-if panel.
- 40 years of Petri net theory and tooling (PNML, reduction techniques) to lean on.

**Weaknesses**

- **Data-heavy models are awkward.** Records, functions and nested sets (bread
  and butter in TLA+) become tuples of labels and number bowls. A key-value
  store or Paxos ballot table is clumsier than in TLA+ or a variable-based
  proposal. Mitigation: number, map and record bowls, tubes, and tuple labels
  (section 8.1); still a step behind raw set theory.
- **Refinement is harder to picture.** TLA+'s best trick (spec B implements
  spec A) is supported (see 8.1) as "zoomed-in vs zoomed-out board", but it is
  the least visual feature.
- **Large models get visually busy.** Nets with 30+ bowls need grouping
  (collapsible "tables") and good automatic layout, which is genuinely hard.
- **Liveness and fairness are still the hard part**, as in every tool; the
  marble metaphor helps less here than for safety.
- **Unbounded models** (e.g. ever-growing queues) need capacity limits for
  exhaustive checking, like TLC's state constraints.

**Verdict for the synthesis:** tokens-and-places is the strongest *visual
semantics* of the candidates and the best for teaching concurrency, races and
deadlock. It is weaker for data-rich specs. A good final design might keep
bowls-and-marbles as the **visual model and the meaning of a step** (atomic
take/put, local moves, ready moves panel) while borrowing a friendlier way to
write data from a variable-oriented proposal: a "number bowl" or "record bowl"
is already a variable in disguise, so the two can meet in the middle.

## 8. Feature-rich: matching and beating the existing tools

The core idea stays tiny (marbles, bowls, moves), but the toolset around it
has to be at least as capable as what people already use. Features below
marked **(new)** extend the design above to close a gap found in this
comparison.

### 8.1 Extra features added to close gaps

- **Record and map bowls (new).** `accounts : map Who -> number` is drawn as a
  row of small number bowls, one per key. `users : record {name: Name, age:
  number}` puts a record marble in a bowl. This gives TLA+-style data (functions,
  records, sets) while each piece is still a bowl you can see.
- **Sets and quantifiers in rules (new).** `for all p in Phil: ...`, `exists`,
  `{x in bowl | x > 3}`, `choose`. Spelled in words, not symbols.
- **Modules (new).** `use Lock from "lib/lock.mbl"` imports a sub-board; on
  screen it is a collapsible "table" with only its edge bowls showing. Ships
  with a standard library: lock, semaphore, queue, channel, clock, network
  (lossy / duplicating / reordering).
- **Refinement (new).** `model Bank refines BankSpec mapping balance -> total`
  asks the checker to confirm every board and move of the detailed model maps
  onto a board or move (or a "nothing happened" step) of the simple one. This
  is TLA+'s best feature, explained as "zoomed-in board vs zoomed-out board".
- **Process-style sugar (new).** For people coming from PlusCal or P,
  `process Transfer(w : Who)` with sequential `step` blocks desugars to a
  program-counter bowl plus one move per step. You can always flip to the
  board to see the marbles it produced.
- **Message passing (new).** `channel net : Msg, lossy, reorder` is a tube
  with built-in drop/reorder moves, matching Promela channels and P events.
- **Symbolic / bounded checking (new).** Besides explicit search, a
  `--symbolic` mode encodes `k` steps to SMT (Z3 via `z3-sys`, or the pure-Rust
  `rsmt2` driver) like Apalache, for models with large number ranges. Same
  counterexample viewer.
- **Random simulation and swarm testing (new).** `marble run --random 10000`
  for models too big to search fully, as in TLC simulation mode and Quint's
  `run`.
- **Scenario tests (new).** `test "both transfers finish" { expect reach
  count(done) == 2 }` and `test ... { expect never ... }`, so models live in CI.
- **Trace conformance (new).** Feed a JSON log from a real system; Marble
  replays it on the board and flags the first step the model doesn't allow.
  This is P's and Quint's model-based testing story, made visual.
- **Ghost bowls (new).** Bowls marked `ghost` exist only to state rules
  (history, counts of messages sent) and are drawn dashed.
- **Full temporal operators.** `always`, `eventually`, `leads to` (`every ...
  eventually`), `infinitely often`, `until`, plus weak and strong fairness per
  move (`fair move`, `strongly fair move`).
- **Structural analysis for free.** P-invariants (conservation), T-invariants
  (moves that loop back to the same board), siphons/traps (why a deadlock is
  unavoidable), boundedness. No other mainstream spec tool offers these.

### 8.2 Comparison table

Legend: ✅ yes, 🟡 partial or via add-on, ❌ no.

| Feature | Marble (this proposal) | TLA+ / TLC | PlusCal | Apalache | Quint | Alloy 6 | P | Promela / SPIN | CPN Tools / LoLA |
|---|---|---|---|---|---|---|---|---|---|
| Readable by a teenager | ✅ | ❌ | 🟡 | ❌ | 🟡 | 🟡 | 🟡 | 🟡 | 🟡 |
| Diagram is the model (round-trip) | ✅ | ❌ | ❌ | ❌ | ❌ | 🟡 (instance viz) | ❌ | ❌ | ✅ |
| Animated counterexample replay | ✅ | ❌ (text) | ❌ | ❌ | 🟡 (REPL) | 🟡 | ❌ | 🟡 (iSpin) | 🟡 |
| Interactive "what if" from any step | ✅ | ❌ | ❌ | ❌ | 🟡 | 🟡 | ❌ | ❌ | 🟡 |
| Shortest counterexample | ✅ (BFS) | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ | 🟡 | 🟡 |
| Rich data (records, maps, sets) | ✅ (map/record bowls) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 | ✅ |
| Concurrency as default | ✅ | 🟡 | ✅ | 🟡 | 🟡 | ❌ | ✅ | ✅ | ✅ |
| Message channels built in | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | ✅ | 🟡 |
| Safety invariants | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Liveness + fairness | ✅ | ✅ | ✅ | 🟡 | 🟡 | 🟡 | 🟡 | ✅ | 🟡 |
| Deadlock detection | ✅ | ✅ | ✅ | ✅ | 🟡 | ❌ | ✅ | ✅ | ✅ |
| Refinement checking | ✅ | ✅ | ✅ | 🟡 | ❌ | 🟡 | ❌ | ❌ | ❌ |
| Explicit-state checking | ✅ | ✅ | ✅ | ❌ | 🟡 | ❌ | ✅ | ✅ | ✅ |
| Symbolic / SMT checking | ✅ | ❌ | ❌ | ✅ | ✅ | ✅ (SAT) | ❌ | ❌ | ❌ |
| Random simulation | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 | ✅ | ✅ | ✅ |
| Partial-order reduction | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | 🟡 | ✅ | ✅ |
| Symmetry reduction | ✅ | ✅ | ✅ | ❌ | ❌ | ✅ | ❌ | 🟡 | ✅ |
| Conservation / structural proofs | ✅ | ❌ | ❌ | 🟡 (inductive inv.) | ❌ | ❌ | ❌ | ❌ | ✅ |
| Unit tests / scenarios in file | ✅ | ❌ | ❌ | ❌ | ✅ | ✅ (`run`/`check`) | ✅ | ❌ | ❌ |
| Trace conformance vs real logs | ✅ | 🟡 (manual) | ❌ | ❌ | ✅ | ❌ | ✅ | ❌ | ❌ |
| Modules / standard library | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 | ✅ |
| Typed | ✅ | ❌ | ❌ | ✅ | ✅ | ✅ | ✅ | 🟡 | ✅ |
| Runs fully in the browser | ✅ (WASM) | ❌ (JVM) | ❌ | ❌ | 🟡 | ❌ | ❌ | ❌ | ❌ |
| Theorem proving | ❌ (future: export to TLAPS) | ✅ (TLAPS) | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |
| Export to other tools | ✅ (TLA+, PNML) | 🟡 | ✅ (to TLA+) | n/a | ✅ (to TLA+) | ❌ | ✅ (to C#) | ❌ | ✅ (PNML) |

Notes on the cells: these reflect each tool's mainstream release as of late
2026 to the best of this proposal's knowledge; the synthesis thread should
re-verify any cell it relies on.

### 8.3 Where Marble still loses

- **Proofs.** TLAPS can prove properties for unbounded systems; Marble only
  gets that for structural rules (conservation, boundedness). Plan: export to
  TLA+ so TLAPS can be used later.
- **Pure relational modeling.** Alloy is better for "find me a weird
  structure" problems (file systems, access control) that aren't about steps.
  Marble could add a `find` command over a single board later.
- **Code generation.** P compiles models to running C# code; Marble does not.
  Trace conformance covers the testing half of that.

With the additions in 8.1, Marble matches TLA+ + TLC + Apalache on checking
power for bounded models, matches P and SPIN on concurrency and channels,
and beats all of them on readability, visual debugging, and running with
zero install in a browser.
