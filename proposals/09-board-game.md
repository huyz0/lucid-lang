# Proposal 09: Marble as a board game

> Style: **board-game metaphor**. A model is a board game. The board is the state, the pieces sit on the board, moves change the board, and "you lose if" rules are the things that must never happen. The model checker is a tireless player who tries every possible sequence of moves, looking for a way to lose.

---

## 1. Philosophy

Almost every teenager already knows how to read board-game rules. They know that:

- there is a **board** with spaces and **pieces** on it,
- a game starts from a **setup**,
- on each turn, a **player** picks one of the **moves** that is allowed right now,
- some situations mean **you lose**, and some mean **you win**,
- a game can get **stuck** (nobody can move) or go on **forever**.

These ideas map directly onto TLA+:

| Board-game idea | TLA+ / formal-methods idea |
|---|---|
| board + pieces | state variables |
| setup | `Init` |
| move (with "only if" condition) | action (guard + effect) |
| a turn | one step of `Next` |
| players taking turns in any order | interleaving concurrency |
| "you lose if" | safety invariant |
| "eventually you must" | liveness property |
| "stuck" (no legal moves) | deadlock |
| the checker "plays every game" | exhaustive state-space exploration |
| a losing game replay | counterexample trace |

The design rule: **if a word would confuse someone who has never studied computer science, replace it with a board-game word.** No `\A`, no `'` primes, no `UNCHANGED`. Anything a move doesn't mention stays where it is, just as a pawn stays on its square if you move a different one.

The second rule: **every model can be drawn.** The language is designed so the browser can always render the board automatically, with no extra drawing code. Spaces become boxes, pieces become tokens, counters become dials, and a counterexample becomes a replay you can step through like a chess game.

---

## 2. The language at a glance

```marble
game "Name"

board:                       -- what exists (state)
  space <name> holds <type>
  counter <name> from <lo> to <hi>
  ...

pieces:                      -- kinds of things (types)
  ...

setup:                       -- initial state
  ...

players:                     -- who can move (processes)
  ...

move <name> by <player>:     -- actions
  only if <condition>
  then <changes>

you lose if <condition>      -- safety invariants
you must eventually <cond>   -- liveness
game ends when <condition>   -- intended terminal states (not deadlock)
```

A file is read top to bottom like a rulebook. Each section has a fixed heading, so a reader always knows where to look.

### 2.1 Pieces (types)

```marble
pieces:
  color is one of red, yellow, green          -- enum
  coin is a number from 0 to 10               -- bounded integer
  flag is yes or no                            -- boolean
  card has                                      -- record
    owner: player
    value: coin
```

All types are **finite** (bounded). This is a deliberate restriction: the checker must be able to play every game. Bounds are written in plain words (`from 0 to 10`) so the reader sees the size of the game.

### 2.2 The board (state)

```marble
board:
  light: color                                 -- a single slot
  account A: coin                              -- named slots
  account B: coin
  fork[1..5]: player or empty                  -- a row of slots
  hand of each player: list of card            -- one slot per player
  bag: set of card                             -- an unordered bag
```

`X of each player` creates one slot per player, which is how per-process local state is written. `or empty` makes a slot optional (it can hold nothing).

### 2.3 Setup (Init)

```marble
setup:
  light is red
  account A is 10
  every fork is empty
  any number from 0 to 3 goes in counter     -- nondeterministic start
```

`any ... goes in` means "try every possibility". That is the only way to introduce nondeterminism, and it uses the same word everywhere (`any`).

### 2.4 Players (processes)

```marble
players:
  philosopher 1..5
  teller T1, T2
  the world                                    -- the environment, an anonymous mover
```

Players exist so moves can be grouped and so fairness can be stated per player. A model with no interesting concurrency can just use `the world`.

### 2.5 Moves (actions)

```marble
move "take left fork" by philosopher p:
  only if fork[p] is empty
      and p is thinking
  then
    fork[p] becomes p
    p is now hungry
```

- `only if` is the guard. If it is false, the move is not allowed on this turn.
- `then` lists the changes. `becomes` / `is now` assign. Everything not mentioned **stays put**.
- All changes inside one move happen **at the same instant** (atomic step). This is the most important rule to teach: "a move is one turn, and nobody else can move in the middle of your turn."
- A move with `by philosopher p` is really one move per philosopher; `p` is "whoever is moving".
- `pick any x from S` inside a move means "the player chooses", and the checker tries every choice.

Splitting a real operation into several moves is how you **model race conditions**: if "read the balance" and "write the balance" are two separate moves, another player can move in between. That idea is shown visually in example 2.

### 2.6 Turns

By default **any player may take any allowed move on any turn** (interleaving). Two optional modifiers:

```marble
turns: take turns in order        -- round-robin, rarely used
turns: anyone may move            -- default
```

### 2.7 Rules (properties)

```marble
you lose if account A + account B is not 20         -- safety
you lose if two philosophers hold the same fork
you lose if nobody can move                           -- deadlock (on by default)

you must eventually see light is green                -- liveness
every hungry philosopher must eventually eat          -- liveness with "every"
it must always be possible to reach light is red      -- reachability ("always can")
```

- **`you lose if`** is a safety invariant. The checker looks for any reachable board where it's true.
- **`you must eventually`** is liveness. The checker looks for a game that goes on forever (a loop) without it ever happening.
- **Deadlock is a loss by default.** If the model has legitimate endings, write `game ends when <condition>` and those boards are not counted as stuck.
- **`leads to`** is spelled as `whenever X, eventually Y`.

### 2.8 Fairness

Liveness needs fairness. Board-game wording:

```marble
fair play: every player who can keep moving will get a turn    -- weak fairness for all
fair play for philosopher: ...                                  -- per-role
```

Default is **no fairness**, and the checker says so when a liveness counterexample relies on someone being ignored forever ("Philosopher 3 was never given a turn. Add `fair play` if that can't happen in real life.").

### 2.9 Drawing hints (optional)

The board draws itself, but authors can nudge it:

```marble
look:
  fork[1..5] arranged in a circle
  philosopher p sits between fork[p] and fork[p+1]
  light drawn as traffic-light
  color red shows 🔴, yellow shows 🟡, green shows 🟢
```

---

## 3. Worked examples

### 3.1 Traffic light

```marble
game "Traffic light"

pieces:
  color is one of red, yellow, green

board:
  light: color
  walk sign: yes or no

setup:
  light is red
  walk sign is yes

players:
  the controller

move "go green" by the controller:
  only if light is red
  then
    walk sign is now no
    light becomes green

move "slow down" by the controller:
  only if light is green
  then light becomes yellow

move "stop" by the controller:
  only if light is yellow
  then
    light becomes red
    walk sign is now yes

you lose if light is green and walk sign is yes     -- cars and walkers both go
you must eventually see light is green
fair play: every player who can keep moving will get a turn

look:
  light drawn as traffic-light
```

**What the browser shows.** A traffic light and a walk sign on the board. A side panel shows the *game map*: 3 boards connected in a loop (red → green → yellow → red). All three boards are coloured "safe". The panel reads: *"3 boards reached. You never lose. The light always turns green eventually."*

**Teaching variation.** Delete `walk sign is now no` from "go green". The checker immediately reports:

> **You lose in 1 move.**
> Start: light 🔴, walk sign ✅ → move *go green* → light 🟢, walk sign ✅ 💥
> Rule broken: *you lose if light is green and walk sign is yes*.

### 3.2 Bank transfer race condition

Two tellers each move 5 coins from A to B. Each transfer is split into "look at the balance" and "write the balance", which is how real code behaves without locks.

```marble
game "Two tellers, one bank"

pieces:
  coin is a number from 0 to 20
  step is one of idle, looked, done

board:
  account A: coin
  account B: coin
  notepad of each teller: coin          -- what the teller read
  progress of each teller: step

setup:
  account A is 10
  account B is 10
  every notepad is 0
  every progress is idle

players:
  teller T1, T2

move "look at A" by teller t:
  only if progress of t is idle
      and account A >= 5
  then
    notepad of t becomes account A
    progress of t is now looked

move "write A and pay B" by teller t:
  only if progress of t is looked
  then
    account A becomes notepad of t - 5
    account B becomes account B + 5
    progress of t is now done

game ends when every progress is done

you lose if account A + account B is not 20      -- money appeared or vanished
```

**Counterexample (shown as a replay).**

| Turn | Who | Move | A | B | T1 notepad | T2 notepad |
|---|---|---|---|---|---|---|
| 0 | | setup | 10 | 10 | 0 | 0 |
| 1 | T1 | look at A | 10 | 10 | **10** | 0 |
| 2 | T2 | look at A | 10 | 10 | 10 | **10** |
| 3 | T1 | write A and pay B | **5** | **15** | 10 | 10 |
| 4 | T2 | write A and pay B | **5** | **20** | 10 | 10 💥 |

> **You lose in 4 moves.** A + B is 25, not 20.
> 💡 Turn 2 is where it went wrong: T2 looked at A while T1 was in the middle of a transfer.

The visual replay draws the two tellers as figures with notepads, and the two accounts as coin piles. On turn 2, the "stale" notepad value is highlighted to show that T1 already plans to change it. The checker's hint ("where it went wrong") comes from finding the **last turn after which every continuation loses** (see §4.3).

**Fix**, written the way a student would discover it, by merging the two moves into one turn:

```marble
move "transfer" by teller t:
  only if progress of t is idle and account A >= 5
  then
    account A becomes account A - 5
    account B becomes account B + 5
    progress of t is now done
```

Now the checker says *"9 boards reached, you never lose."* The lesson, "make it one move = make it atomic = use a lock", lands without anyone saying "atomicity".

### 3.3 Dining philosophers

```marble
game "Dining philosophers"

pieces:
  mood is one of thinking, hungry, eating

board:
  fork[1..5]: philosopher or empty
  mood of each philosopher: mood

setup:
  every fork is empty
  every mood is thinking

players:
  philosopher 1..5

-- the fork on my left is fork[p], the one on my right is fork[p+1] (wrapping 5 → 1)
let left of p  = fork[p]
let right of p = fork[p next around 5]

move "get hungry" by philosopher p:
  only if mood of p is thinking
  then mood of p is now hungry

move "pick up left" by philosopher p:
  only if mood of p is hungry and left of p is empty
  then left of p becomes p

move "pick up right" by philosopher p:
  only if mood of p is hungry
      and left of p is p
      and right of p is empty
  then
    right of p becomes p
    mood of p is now eating

move "put down both" by philosopher p:
  only if mood of p is eating
  then
    left of p becomes empty
    right of p becomes empty
    mood of p is now thinking

you lose if nobody can move                        -- (on by default, shown for clarity)
every hungry philosopher must eventually eat
fair play: every player who can keep moving will get a turn

look:
  fork[1..5] arranged in a circle
  philosopher p sits between fork[p] and fork[p next around 5]
  mood thinking shows 💭, hungry shows 😋, eating shows 🍝
```

**Counterexample.**

> **Stuck after 10 moves. Nobody can move.**
> Every philosopher is 😋 hungry and holds their left fork. Each is waiting for the right fork, which their neighbour holds.

The browser draws a round table, five forks and five philosophers, and plays the 10 moves. On the final board it draws **red "waiting for" arrows** from each philosopher to the fork they need, making the cycle visible. That is a wait-for graph, but the student only sees "they're all waiting on each other in a circle."

**Fix** (the classic "one philosopher is left-handed"):

```marble
move "pick up left" by philosopher p:
  only if mood of p is hungry and p is not 5 and left of p is empty
  then left of p becomes p

move "pick up right first" by philosopher 5:
  ...
```

The checker then reports no deadlock, and with `fair play`, that every hungry philosopher eats.

---

## 4. How the checker plays, and how it shows a loss

### 4.1 The search

The checker is described to users as **"the robot player who tries every game"**. Internally:

1. Compile the rulebook to a transition system: state = tuple of board slots (bit-packed), moves = guarded update functions per player instance.
2. **Breadth-first search** from every setup board. BFS means the first losing board found has the **shortest** game that loses, which is the easiest replay to understand.
3. Each board is hashed (fingerprinted) and stored in a visited set.
4. On each new board: check every `you lose if` rule; check if any move is allowed (else deadlock unless `game ends when` holds).
5. Liveness: after BFS, build the board graph and search for **fair cycles** (strongly connected components where the goal never holds and fairness is satisfied, the standard SCC-based approach). Report a *lasso*: a path to a loop, and the loop.
6. **Symmetry reduction** (opt-in, `players are interchangeable`): philosophers 1..5 are canonicalized so the board count stays small.

### 4.2 Limits, said plainly

If the board count exceeds a budget, the checker stops and says: *"This game has more than 1,000,000 boards. Try smaller numbers (e.g. 3 philosophers instead of 5)."* Small-scope thinking is taught as part of the game: shrink the board, check it, grow it.

### 4.3 Showing a counterexample

A loss is shown as a **game replay**, the same way chess sites show a game:

- **Board view**: the drawn board at the current turn. Pieces animate between turns. Changed slots glow.
- **Move list**: "1. T1 look at A, 2. T2 look at A, …" Click any move to jump.
- **Timeline**: a horizontal track per player (swimlanes) showing who moved when. This is the main tool for seeing interleavings: T1 and T2's moves zip together.
- **"Where it went wrong" marker**: the checker computes, for each board on the trace, whether *some* continuation avoids the loss. The last board where escape was still possible is marked ⚠️, and the move after it is highlighted. This answers "which interleaving was the mistake?" without needing the student to reason about it.
- **What-if branching**: at any turn, the user can click another allowed move and keep playing by hand. The board colours each available move green ("you can still win from here"), red ("every game from here loses"), or grey ("unexplored"). This turns the model into a playable puzzle.
- **Loops (liveness)**: shown as a replay that ends in a circular arrow back to an earlier turn, with the caption *"…and this repeats forever. Philosopher 3 never eats."*
- **Game map**: for small models (under ~500 boards), the full state graph is drawn as a map of boards, with the losing path highlighted. It's zoomable, and clicking a node shows that board.

### 4.4 Messages

Messages are written for people:

- ✅ *"You never lose. 1,284 boards checked."*
- ❌ *"You lose in 4 moves. Rule broken: A + B is not 20."*
- ⛔ *"Stuck after 10 moves. Nobody can move, and the game isn't over."*
- 🔁 *"This loop can go on forever, and philosopher 3 never eats."*
- 🤔 *"Your move 'stop' can never happen. Is its `only if` too strict?"* (dead-move detection: a move that's never enabled anywhere is almost always a bug)

---

## 5. Rust / WASM implementation sketch

```
marble/
  crates/
    marble-syntax/    lexer + parser → AST (logos + hand-written Pratt/recursive descent; chumsky is an option)
    marble-check/     name resolution, type/bounds check, "stays put" frame inference
    marble-ir/        lowering: board → slot layout, moves → guarded update bytecode
    marble-engine/    BFS explorer, fingerprint set, SCC liveness, symmetry, trace reconstruction
    marble-explain/   "where it went wrong", dead-move detection, human messages
    marble-wasm/      wasm-bindgen API for the browser
    marble-cli/       `marble check game.marble`
  web/
    TypeScript + SVG/Canvas board renderer, replay UI, game map (e.g. elkjs or d3-force layout)
```

**Key choices**

- **Grammar**: indentation-sensitive like Python (the lexer emits INDENT/DEDENT). Keywords are multi-word phrases (`only if`, `you lose if`, `becomes`), lexed as single tokens to keep the parser simple and error messages precise ("I expected `then` after `only if ...`").
- **Values**: everything is finite, so each piece type gets a small integer encoding; a board is a `Box<[u32]>` or bit-packed `Vec<u64>`. Sets and lists have a declared max size.
- **Moves compile to a tiny bytecode** (guard expression + list of slot writes), evaluated by a stack VM. That's fast enough for millions of boards in WASM and simple to step-debug.
- **Visited set**: `hashbrown::HashSet<u64>` of 64-bit fingerprints (xxh3), plus a parent-pointer table for trace reconstruction. Native CLI can parallelize with `rayon` and a sharded set; WASM runs single-threaded in a Web Worker so the UI never freezes, streaming progress ("12,000 boards…").
- **Liveness**: Tarjan SCC on the explored graph, filtered by fairness constraints, producing a lasso.
- **"Where it went wrong"**: backward pass over the explored graph, marking each board "doomed" if every successor is doomed or losing (attractor computation from game theory, which fits the metaphor neatly). It runs only on demand.
- **Rendering**: the IR includes a *layout schema* derived from `board:` + `look:` (slot kinds, groupings, arrangements). The web renderer is generic: it never needs model-specific code.
- **WASM API**:
  ```rust
  #[wasm_bindgen] pub fn parse(src: &str) -> JsValue;        // AST + diagnostics
  #[wasm_bindgen] pub fn check(src: &str, budget: u32) -> CheckHandle;
  #[wasm_bindgen] impl CheckHandle { pub fn step(&mut self, n: u32) -> Progress; pub fn result(&self) -> JsValue; }
  #[wasm_bindgen] pub fn moves_from(board: JsValue) -> JsValue; // for what-if play
  ```
- **Export to TLA+** (stretch): the IR maps 1:1 onto a TLA+ spec (slots → variables, moves → actions with UNCHANGED inferred), so a student can "graduate" and run TLC on the same model.

---

## 6. Strengths and weaknesses vs TLA+

### Strengths

- **Zero-math entry.** No quantifier symbols, primes, or `UNCHANGED`. A 13-year-old who has read a Monopoly rulebook can read a Marble model.
- **The concurrency lesson is built in.** "Nobody can move in the middle of your turn" is intuitive, and splitting a move in two visibly creates a race. Atomicity becomes a design choice the student can see.
- **Counterexamples are game replays**, with a "where it went wrong" marker and what-if play. TLC gives a text trace; Marble gives a playable puzzle.
- **Deadlock and dead moves are detected by default**, with friendly wording.
- **Frame problem solved by default** ("everything else stays put"), removing TLA+'s most common beginner bug (forgetting `UNCHANGED`).
- **Always drawable**: because all state is declared as board slots with finite types, the renderer never needs custom code.
- **Small-scope mindset** is part of the culture ("try 3 philosophers first").

### Weaknesses

- **Less expressive.** Only finite, bounded types; no unbounded sets, functions-as-values, or refinement mappings. Big systems need abstraction that TLA+ expresses more directly.
- **No refinement / proofs.** TLA+ can check that one spec implements another, and TLAPS can prove things. Marble can only explore.
- **Wordy.** Multi-word keywords are friendly but verbose, and experts may find them slow to write. Mitigation: an editor with autocompletion and snippets.
- **The metaphor strains for some systems.** Network messages, clocks, and distributed protocols are not obviously "board games". (Messages can be modelled as pieces in a `mailbox` slot, which works, but it's a stretch.)
- **Natural-language-ish syntax risks ambiguity**, e.g. `A + B is not 20` vs `A + (B is not 20)`. It needs a carefully specified grammar with fixed precedence and good error messages, and it is harder to parse than a symbolic language.
- **Temporal logic is limited to fixed patterns** (always, eventually, leads-to, always-can-reach). Arbitrary LTL/TLA formulas aren't expressible, but that covers most of what learners need.
- **State explosion** is the same as TLC's, and the WASM single thread is slower than TLC on a big machine. It's fine for teaching-size models and painful for industrial ones.

---

## 7. Going feature-rich: the "expansion packs"

The core above is the "base game" that a teenager learns in an afternoon. To match or beat professional tools, Marble ships **expansion packs**: features that use the same board-game vocabulary and are switched on only when a model needs them. A beginner never sees them; an expert never runs out of room.

### 7.1 Richer pieces (data)
- **Sets, lists, maps, records, tuples, tagged unions** (`shape is circle(radius) or square(side)`), with friendly operators: `x is in S`, `S with x`, `S without x`, `size of S`, `every x in S has ...`, `some x in S has ...`.
- **Open-ended types with check-time bounds**: write `coin is a number` and set bounds only in the check settings (`check with coin up to 20`). This works like TLC's model values and constants, so one model can be checked at several sizes.
- **Constants and parameters** (`rules option players: 3`) for sweeping sizes, like TLA+ `CONSTANTS` and Alloy scopes.
- **Helper rules**: pure functions (`let total = A + B`), recursive definitions with a depth bound.

### 7.2 Richer moves (actions)
- **Turn scripts** (like PlusCal, P state machines, and Promela processes): a player can be written as a sequence of steps with labels, and every label is a place where another player may cut in:
  ```marble
  script for teller t:
    step look:  notepad of t becomes account A
    step write: account A becomes notepad of t - 5
                account B becomes account B + 5
  ```
  This compiles to separate moves, so the race in §3.2 can be written as ordinary code and still be checked.
- **Mailboxes (message passing)**: `mailbox inbox of each server: queue of message`, with `send m to inbox of s`, `take m from inbox of s`. Mailboxes can be marked `can lose`, `can duplicate`, or `can reorder` to model unreliable networks, like P and Promela channels.
- **Dice and choices**: `roll any x from S` (nondeterminism), plus optional **weighted dice** (`roll 1..6 with chance ...`) for probabilistic simulation.
- **Timers**: `after 3 ticks` sugar over a bounded clock slot, for timeouts and simple real-time models.
- **Failures**: `player s can crash` and `can restart` generate the fault moves automatically.

### 7.3 Richer rules (properties)
- Safety (`you lose if`), deadlock, liveness (`must eventually`), leads-to (`whenever X, eventually Y`), always-reachable (`it must always be possible to reach`), stability (`once X, X stays forever`).
- **Full temporal logic** for experts in an `expert rules:` block (LTL with `always`, `eventually`, `next`, `until`), so nothing TLA+ can state about traces is out of reach.
- **Action rules**: `you lose if a move makes balance go down by more than 5` (properties about steps, like TLA+ `[][A]_v`).
- **Fairness**: weak and strong, per player or per move (`fair play`, `strong fair play`).
- **Win conditions as goals**: `show me a game where ...` asks the checker to find a *witness* (like Alloy `run` or Quint's `--invariant` negation trick) and replay it. This is great for "can this even happen?" questions.

### 7.4 Bigger models
- **Rulebook chapters (modules)**: `use "bank.marble"`, with parameters and renaming, like TLA+ `INSTANCE`.
- **Refinement ("same game, more detail")**: `this game plays like "Simple bank" when account A + account B shows as total`. The checker verifies that every detailed game, seen through the mapping, is a legal simple game. This gives TLA+-style refinement checking in plain words.
- **Symmetry** (`players are interchangeable`), **partial-order reduction** for independent moves, and **state constraints** (`only look at boards where ...`) to keep the search small.

### 7.5 More ways to check
| Mode | What it does | Comparable to |
|---|---|---|
| `check` | exhaustive BFS, shortest counterexample | TLC, SPIN, PAT |
| `check deep` | DFS with bit-state hashing for huge spaces | SPIN bit-state |
| `simulate` | random games (optionally weighted dice), thousands per second | TLC `-simulate`, Quint `run`, P |
| `check symbolic` | bounded model checking via an SMT solver (z3 behind a native feature flag), handles big integer ranges | Apalache, Quint `verify` |
| `show me` | find an example game (witness) | Alloy `run` |
| `test` | scripted scenarios: `game test "overdraft": T1 look at A, T2 look at A, expect lose` | Quint tests, P test cases |
| `play` | step through by hand, picking moves (REPL in the browser and CLI) | Quint REPL, TLA+ debugger |
| `explain` | "where it went wrong", dead moves, unused board slots | (unique) |

### 7.6 Tooling
- **Language server** (LSP): completion, hover docs in plain English, go-to-definition, live errors, and live "boards so far" counts in VS Code and the browser editor.
- **Formatter** and **linter** (e.g. "this move changes nothing").
- **Exports**: TLA+ (run TLC/Apalache on the same model), JSON traces (ITF format, compatible with Quint/Apalache tooling), Graphviz/SVG game maps, Mermaid sequence diagrams of a replay.
- **Trace-to-test**: export a counterexample as a Rust/TypeScript/Python test skeleton, to link the model to real code (model-based testing, like Quint's `connect` or P's test harness).
- **Shareable playground**: a URL encodes the model, so a teacher can send a "puzzle" link.
- **Teaching mode**: hides expansion packs, shows hints, and offers "challenge" models where the student must fix a losing game.

---

## 8. Feature comparison

✅ = built in, ◐ = partial or by workaround, ❌ = not available.

| Feature | **Marble (board game)** | TLA+ / TLC | PlusCal | Apalache | Quint | Alloy 6 | P | Promela / SPIN |
|---|---|---|---|---|---|---|---|---|
| Readable by a teenager | ✅ | ❌ | ◐ | ❌ | ◐ | ◐ | ◐ | ◐ |
| Auto-drawn state, no extra code | ✅ | ❌ | ❌ | ❌ | ❌ | ✅ (instances) | ❌ | ❌ |
| Animated counterexample replay | ✅ | ◐ (text, debugger) | ◐ | ◐ | ◐ (text, ITF) | ✅ | ◐ | ◐ (MSC) |
| "Where it went wrong" analysis | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |
| Interactive what-if play | ✅ | ◐ (debugger) | ❌ | ❌ | ✅ (REPL) | ◐ | ❌ | ◐ (interactive sim) |
| Runs fully in the browser | ✅ (WASM) | ❌ | ❌ | ❌ | ◐ | ❌ | ❌ | ❌ |
| Frame inference (no UNCHANGED) | ✅ | ❌ | ✅ | ❌ | ❌ | ❌ | ✅ | ✅ |
| Rich data (sets, maps, records, unions) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ (relations) | ✅ | ◐ |
| Static types | ✅ | ❌ | ❌ | ✅ (inferred) | ✅ | ✅ | ✅ | ✅ |
| Procedural processes with labels | ✅ (turn scripts) | ❌ | ✅ | ❌ | ❌ | ❌ | ✅ | ✅ |
| Message passing / lossy channels | ✅ | ◐ (manual) | ◐ | ◐ | ◐ | ◐ | ✅ | ✅ |
| Fault injection (crash/restart) | ✅ | ◐ | ◐ | ◐ | ◐ | ◐ | ◐ | ◐ |
| Safety invariants | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Deadlock detection by default | ✅ | ✅ | ✅ | ◐ | ❌ | ❌ | ✅ | ✅ |
| Dead-move (never enabled) warning | ✅ | ◐ (coverage) | ◐ | ❌ | ❌ | ❌ | ❌ | ✅ (unreached code) |
| Liveness with fairness | ✅ | ✅ | ✅ | ◐ | ◐ | ✅ | ✅ | ✅ |
| Full LTL / temporal formulas | ✅ (expert block) | ✅ | ✅ | ◐ | ◐ | ✅ | ◐ | ✅ |
| Refinement checking | ✅ | ✅ | ✅ | ✅ | ◐ | ◐ | ◐ | ❌ |
| Explicit-state exhaustive checking | ✅ | ✅ | ✅ | ❌ | ◐ (via TLC) | ❌ | ◐ | ✅ |
| Symbolic / SMT bounded checking | ✅ (native) | ❌ | ❌ | ✅ | ✅ | ✅ (SAT) | ❌ | ❌ |
| Random simulation | ✅ | ✅ | ✅ | ◐ | ✅ | ❌ | ✅ | ✅ |
| Probabilistic choices | ◐ (simulation only) | ❌ | ❌ | ❌ | ❌ | ❌ | ◐ | ❌ |
| Symmetry reduction | ✅ | ✅ | ✅ | ❌ | ❌ | ✅ | ❌ | ❌ |
| Partial-order reduction | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ |
| Find an example (witness) | ✅ (`show me`) | ◐ | ◐ | ◐ | ✅ | ✅ | ❌ | ◐ |
| Unit-test style scenarios | ✅ | ❌ | ❌ | ❌ | ✅ | ✅ (`check`/`run`) | ✅ | ❌ |
| Theorem proving | ❌ (export to TLA+ then TLAPS) | ✅ (TLAPS) | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ |
| LSP / editor support | ✅ | ✅ | ◐ | ❌ | ✅ | ◐ | ◐ | ◐ |
| Trace export (ITF JSON) and test generation | ✅ | ◐ | ◐ | ✅ | ✅ | ◐ | ✅ | ◐ |
| Interop / export to other tools | ✅ (TLA+, ITF, DOT, Mermaid) | — | → TLA+ | ← TLA+ | → TLA+ | ❌ | ❌ | ❌ |

**Where Marble wins:** approachability, visualization, explanation of failures, and browser-native interactive play. It also brings together in one tool what is currently split across several (explicit-state and symbolic checking, simulation, witnesses, tests, and refinement).

**Where Marble does not win:** mechanized proof (TLAPS), and Alloy's relational logic for structural (non-temporal) modelling. Proof is handled by exporting to TLA+. Relational modelling is out of scope for the base game, but the `show me` witness mode covers the most common Alloy use ("find me an example").

**Risk:** this is a lot of surface. The core plus `check`, `simulate`, `play` and `explain` is the v1; mailboxes, turn scripts and refinement are v2; and the symbolic backend and partial-order reduction are v3.

---

## 9. Summary

Marble-as-a-board-game treats a model as a rulebook: **board, setup, players, moves (`only if` / `then`), and `you lose if` rules**. The checker is a robot that plays every possible game and, when it finds a way to lose, shows the shortest losing game as an animated replay, with a marker on the move where things went wrong and the chance to try other moves by hand. The base game gives up TLA+'s mathematical generality in exchange for a model anyone can read and a counterexample anyone can watch, and the expansion packs (rich data, turn scripts, mailboxes, full temporal logic, refinement, symbolic checking, simulation, tests, LSP and exports) match or beat TLA+, Quint, P, SPIN, Apalache and Alloy on everything except mechanized proof.
