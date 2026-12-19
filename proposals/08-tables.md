# Proposal 08: Marble as Tables

> **Style:** the model *is* a handful of spreadsheet-like tables.
> Every behaviour is a row. Every condition is a cell. If you can read a bus timetable, you can read a Marble model.

---

## 1. Philosophy

TLA+ asks you to write a formula like `Next == \E p \in Procs : Take(p) \/ Eat(p)` and then imagine the state graph in your head. Most people, teenagers included, already know a different tool for describing "in this situation, do that": **the table**. Timetables, game rule cards, school timetables, Excel sheets and decision tables in business software all use it.

Marble-Tables builds on that habit:

1. **A model is a document of tables.** There are a few kinds, each with a fixed shape: *Things* (the state), *Moves* (the actions), *Always* / *Never* (safety), *Eventually* (liveness), and *Players* (who runs in parallel).
2. **One row = one possible step.** A row's `when` cells must all match; its `then` cells say what changes. Anything not mentioned stays the same. That rule is the whole semantics. There is no separate "UNCHANGED" bookkeeping.
3. **Blank means "don't care".** An empty `when` cell matches anything; an empty `then` cell changes nothing.
4. **The table is the visualisation.** When the checker runs, it lights up the rows that fired, greys out rows that can *never* fire, and replays bugs as a new table of steps with the changed cells highlighted. The source and the picture are the same object.
5. **Plain text first, grid editor second.** The file format is Markdown pipe tables (`.marble.md`), so it diffs nicely in Git and renders on GitHub as-is. The browser app is a spreadsheet editor over the same file. CSV/XLSX import is a bonus.

The design target: a 14-year-old opens a model on GitHub, *before* installing anything, and can say what it does.

---

## 2. The language

### 2.1 File layout

A model is a Markdown file. `#` gives the model name. Each `##` heading starts a table whose *kind* is the heading's first word. Prose between tables is free-form commentary and is ignored by the checker, which makes it literate by default.

```
# <Model name>

## Things          ← state variables (required, exactly one)
## Players         ← parallel actors (optional)
## Moves [: name]  ← actions (one or more tables)
## Always          ← must hold in every state
## Never           ← must hold in no state
## Eventually      ← liveness goals
## Check           ← checker settings (optional)
```

### 2.2 Things table (state)

| column      | meaning                                                                 |
|-------------|-------------------------------------------------------------------------|
| `thing`     | variable name                                                           |
| `kind`      | its type: `one of a, b, c` · `number 0..10` · `yes/no` · `list of K` · `who` (a player) · `nobody or who` |
| `per`       | optional: `player` gives each player its own copy, `fork` etc. gives each item of a range its own copy |
| `starts as` | initial value; `any` means "every allowed value" (the checker tries them all) |

Types are always **finite**. That is a deliberate choice: the checker is exhaustive and finishes, and a teenager never meets "TLC ran out of memory on an unbounded Nat".

### 2.3 Players table (concurrency)

| column  | meaning                                   |
|---------|-------------------------------------------|
| `group` | name of a kind of player, e.g. `teller`   |
| `count` | how many copies: `2`, or `1..3` to check every size |
| `names` | optional names, e.g. `Ann, Ben`; otherwise `teller 1`, `teller 2` |

Inside a Moves table, a `who` column says which group a row belongs to. The row then exists **once per player**, and in that row `me` refers to the player taking the step. Interleaving is the default: one player moves per step, picked by the checker in every possible order. That is the same semantics as TLA+'s `\E p \in Procs : Step(p)`, but nobody has to write the quantifier.

### 2.4 Moves table (actions)

Header cells start with a role word:

| header          | role                                                                 |
|-----------------|----------------------------------------------------------------------|
| `move`          | the row's name (shows up in traces)                                  |
| `who`           | the player group this row runs for (optional)                        |
| `when <expr>`   | guard: the cell holds a pattern that `<expr>` must match             |
| `then <thing>`  | update: the cell holds the new value of `<thing>`                    |
| `note`          | free text, ignored                                                   |

All `when` cells in a row are ANDed. All `then` cells are applied **at the same time** (simultaneous assignment, read from the old state, like primed variables in TLA+). Rows are ORed: any enabled row may fire. If two rows match at once, that is *real* nondeterminism, which is intentional. The editor shows a small ⑂ badge so it is never accidental.

**Cell language.** Cells hold tiny expressions, never statements:

| in a `when` cell | means                              | in a `then` cell     | means                     |
|------------------|------------------------------------|----------------------|---------------------------|
| *(blank)*        | anything                           | *(blank)*            | unchanged                 |
| `red`            | equals `red`                       | `green`              | becomes `green`           |
| `not red`        | anything but `red`                 | `+1` / `-5`          | add / subtract from itself|
| `> 0`, `<= cap`  | comparison                         | `balance - 50`       | arithmetic on old values  |
| `red, yellow`    | one of these                       | `me`                 | the player taking the step|
| `= other thing`  | equals another thing's value       | `nobody`             | clears a `who` thing      |
| `yes` / `no`     | boolean                            | `any of 1, 2`        | nondeterministic choice   |

`thing[x]` indexes a `per` thing: `step[me]`, `fork[left(me)]`. Built-ins: `left(i)`, `right(i)` (ring neighbours), `count of`, `every`, `some`, `sum of`. That is the core expression language. Bounded records, sets and maps plus non-recursive helpers come from the extra tables in §7.1. There are no recursive functions and no unbounded values. Anything bigger is a sign the model should become another table.

### 2.5 Always / Never tables (safety)

```
## Always
| name           | if                     | then                  |
|----------------|------------------------|-----------------------|
| money is kept  |                        | sum of balance = 100  |
```

Each row is a property `if ⇒ then`, checked in every reachable state. A blank `if` means "in every state". `Never` rows have a single `situation` column and are the mirror image: easier to write for "two cars must never both have green".

**Getting stuck** (deadlock: no row can fire) is always reported, unless a `## Check` row says `stuck is ok when: <expr>` (e.g. when everybody is `done`).

### 2.6 Eventually table (liveness)

```
## Eventually
| name            | whenever          | sooner or later   | fair to      |
|-----------------|-------------------|-------------------|--------------|
| hungry gets fed | state[p] = hungry | state[p] = eating | every player |
```

This is TLA+'s `P ~> Q` (leads-to). `fair to` states fairness in plain words: `every player` (weak fairness per player: a player who can keep moving eventually gets a turn), `move <name>`, or `nobody`. A row with only `sooner or later` is `<>Q` from the start state.

### 2.7 Check table (settings)

```
## Check
| setting           | value              |
|-------------------|--------------------|
| players teller    | 2..3               |
| stuck is ok when  | every step = done  |
| max steps         | 30                 |
```

---

## 3. Worked examples

### 3.1 Traffic light

```markdown
# Traffic light

## Things
| thing | kind                        | starts as |
|-------|-----------------------------|-----------|
| light | one of red, green, yellow   | red       |
| cars  | number 0..3                 | 0         |

## Moves
| move       | when light | when cars | then light | then cars |
|------------|------------|-----------|------------|-----------|
| arrive     |            | < 3       |            | +1        |
| turn green | red        | > 0       | green      |           |
| drive      | green      | > 0       |            | -1        |
| turn amber | green      |           | yellow     |           |
| turn red   | yellow     |           | red        |           |

## Never
| name                | situation                    |
|---------------------|------------------------------|
| queue overflows     | cars > 3                     |

## Eventually
| name             | whenever  | sooner or later | fair to        |
|------------------|-----------|-----------------|----------------|
| waiting car goes | cars > 0  | light = green   | move turn green |
```

Read it out loud: *"When the light is red and there are cars, turn it green."* That sentence *is* the row.

What the checker shows: 12 reachable states. All rows fire at least once, so none are greyed. The liveness row passes *only because of* `fair to: move turn green`. Remove it and the checker produces a **lasso**: a run where cars keep arriving and leaving while the light loops red → (never turns) … (see §4.3).

### 3.2 Bank transfer race condition

Two tellers each withdraw £50 from an account holding £100. Each one reads the balance, then later writes back `what I saw − 50`. That is the classic lost-update bug.

```markdown
# Two tellers, one account

## Players
| group  | count | names     |
|--------|-------|-----------|
| teller | 2     | Ann, Ben  |

## Things
| thing   | kind                      | per    | starts as |
|---------|---------------------------|--------|-----------|
| balance | number 0..100             |        | 100       |
| step    | one of start, read, done  | player | start     |
| seen    | number 0..100             | player | 0         |

## Moves
| move  | who    | when step[me] | then seen[me] | then balance  | then step[me] |
|-------|--------|---------------|---------------|---------------|---------------|
| read  | teller | start         | balance       |               | read          |
| write | teller | read          |               | seen[me] - 50 | done          |

## Always
| name                | if                  | then         |
|---------------------|---------------------|--------------|
| both withdrawals hit | every step = done  | balance = 0  |

## Check
| setting          | value             |
|------------------|-------------------|
| stuck is ok when | every step = done |
```

The checker finds the bug in 4 steps and prints the counterexample **as a table**, with the cells that changed in bold:

| # | move        | balance | step Ann | step Ben | seen Ann | seen Ben |
|---|-------------|---------|----------|----------|----------|----------|
| 0 | *(start)*   | 100     | start    | start    | 0        | 0        |
| 1 | Ann: read   | 100     | **read** | start    | **100**  | 0        |
| 2 | Ben: read   | 100     | read     | **read** | 100      | **100**  |
| 3 | Ann: write  | **50**  | **done** | read     | 100      | 100      |
| 4 | Ben: write  | 50      | done     | **done** | 100      | 100      |

❌ `both withdrawals hit`: every step is done, but balance = 50 (expected 0).

**The fix is also a table edit.** Merge the two rows into one atomic row (`when step[me] = start → then balance = balance - 50, step[me] = done`), or add a `lock` thing of kind `nobody or who` with `when lock = nobody → then lock = me` on `read` and `then lock = nobody` on `write`. Re-run, and the row turns green.

### 3.3 Dining philosophers

```markdown
# Dining philosophers

## Players
| group | count | names               |
|-------|-------|---------------------|
| phil  | 3     | Ada, Bo, Cy         |

## Things
| thing | kind                                 | per    | starts as |
|-------|--------------------------------------|--------|-----------|
| mood  | one of thinking, hungry, has left, eating | player | thinking |
| fork  | nobody or phil                       | phil   | nobody    |

Fork `i` sits to the left of philosopher `i`; `right(me)` is my neighbour's index,
so `fork[right(me)]` is the fork on my right.

## Moves
| move       | who  | when mood[me] | when fork[me] | when fork[right(me)] | then mood[me] | then fork[me] | then fork[right(me)] |
|------------|------|---------------|---------------|----------------------|---------------|---------------|----------------------|
| get hungry | phil | thinking      |               |                      | hungry        |               |                      |
| take left  | phil | hungry        | nobody        |                      | has left      | me            |                      |
| take right | phil | has left      |               | nobody               | eating        |               | me                   |
| finish     | phil | eating        |               |                      | thinking      | nobody        | nobody               |

## Never
| name             | situation                                   |
|------------------|---------------------------------------------|
| fork shared      | some p: mood[p] = eating and mood[right(p)] = eating |

## Eventually
| name           | whenever         | sooner or later   | fair to      |
|----------------|------------------|-------------------|--------------|
| nobody starves | mood[p] = hungry | mood[p] = eating  | every player |
```

Result: `fork shared` holds. But the checker reports **stuck** after 6 steps: everyone gets hungry, everyone takes their left fork, and now no row's `when` cells match. The stuck view shows the Moves table with *every row red* and the blocking cell circled in each one (`fork[right(me)]` ≠ `nobody`). Seeing exactly which cell is blocking is the "aha" moment.

The textbook fix is one row edit: give philosopher `Cy` a mirrored `take left`/`take right` pair (a second Moves table `## Moves: lefty` with `who = Cy`), or add a `seats` counter capped at 2. Re-run: no deadlock. The liveness row still needs `fair to: every player`. Without fairness the checker shows a lasso where Ada eats forever while Bo watches.

---

## 4. How the checker finds and shows problems

### 4.1 Algorithm

1. **Compile** tables to a flat IR: a state vector of small integers (enum index, bounded number, player id), one guarded command per (row × player).
2. **Breadth-first explicit-state search** from every initial state (`any` expands), with a hash set of 64-bit fingerprints. BFS gives *shortest* counterexamples, which matters for readability.
3. **Symmetry reduction** for players that have no names-dependent rows (philosophers 1..N are interchangeable): canonicalise states by sorting player slots. This is cheap to implement because the Players table makes symmetry explicit.
4. **Safety** (Always/Never) is checked on each new state; **stuck** is checked when a state has no enabled row.
5. **Liveness**: after BFS, build the state graph, find strongly connected components (Tarjan) where `whenever` held and `sooner or later` never holds, and keep only SCCs that are *fair* (every fair-to player/move that is enabled somewhere in the SCC also fires inside it). Output a **lasso**: prefix + loop.

### 4.2 Table-native diagnostics (things TLA+ can't easily show)

| diagnostic          | how it's shown                                                         |
|---------------------|------------------------------------------------------------------------|
| **Dead row**        | a row that never fired in any reachable state is greyed out with "never happens". This is often the first sign of a modelling typo. |
| **Row heat**        | each row gets a small bar showing how many transitions it accounts for |
| **Overlap ⑂**       | two rows of the same player enabled in the same state. Shown as info, not an error. |
| **Gap**             | for a player in a non-final state, no row covers it. That leads straight to "stuck". |
| **Blocking cell**   | in a stuck state, each row shows the first `when` cell that failed, circled in red |
| **Value range**     | each Things row shows the values it actually reached ("cars: 0..3 ✔"). Unreached values are hinted. |

### 4.3 Counterexample views in the browser

* **Step table** (default): as in §3.2, one row per step, changed cells bold, the move column links back to the source row, and clicking a step highlights that row in the Moves table.
* **Lasso**: same table, with the looping steps bracketed and a ↻ arrow: "from here it repeats forever".
* **Lane view**: for Players models, one swim-lane per player, each step a coloured chip, and shared Things drawn as a band in the middle. This is the race in the bank example drawn as two people reaching for the same box.
* **State graph** (for small models, < 2k states): a force-directed graph where nodes are states and edges are coloured by move row. Clicking a node shows its values as a one-row table.
* **Scrubber**: a slider steps through the trace, animating the Things table cell by cell.

---

## 5. Implementation sketch (Rust → WASM)

```
marble/
├─ crates/
│  ├─ marble-tables   # parse .marble.md (pulldown-cmark tables) + CSV/XLSX (calamine)
│  │                  # → typed AST with source spans per cell
│  ├─ marble-expr     # the tiny cell language: lexer, Pratt parser, type check
│  ├─ marble-ir       # flat guarded-command IR shared with other syntaxes
│  ├─ marble-check    # BFS, fingerprints, symmetry, SCC liveness, diagnostics
│  ├─ marble-wasm     # wasm-bindgen API: compile(), check(cb), step(), explain()
│  └─ marble-cli      # `marble check model.marble.md` for CI
└─ web/               # TS + Svelte (or Solid) grid editor, runs checker in a Web Worker
```

Key choices:

* **Spans per cell.** Every IR node keeps `(table, row, col)`, so any error, dead row or blocking condition maps directly to a cell in the editor. This is the core of the UX and has to be designed in from day one.
* **State encoding.** `Vec<u16>` slots, packed to `u64` words when every slot fits in its bit width. Fingerprint with `ahash`/`xxh3`. The visited set is `hashbrown::HashSet<u64>` (with a fallback to a full-state set for exactness on small models).
* **Guard compilation.** Each `when` cell becomes a predicate on one slot (most are `slot == k` or a range), so rows compile to bitmask checks. That is fast enough for a few million states per second in WASM.
* **Streaming results.** The worker posts progress (`states`, `depth`, `queue`) every 50 ms. The UI can show "explored 41,233 states" live, and cancel.
* **Shared IR.** `marble-ir` is deliberately syntax-agnostic. If the final Marble picks a different main syntax, tables can survive as an *alternative view*: any guarded-command model whose guards are per-slot patterns can be rendered back as a Moves table.
* **Round-tripping.** The grid editor edits the AST and re-prints Markdown with aligned columns, so Git diffs stay minimal and humans can still hand-edit.

Size estimate for a first usable version: parser + cell language about 1.5k LOC, checker about 2k LOC, WASM glue about 300 LOC, editor about 3k LOC TS.

---

## 6. Strengths and weaknesses vs TLA+

### Strengths

* **Zero notation barrier.** No `\E`, `/\`, `'`, or `UNCHANGED`. Rows, cells and "blank means don't care" are all most people need. It renders on GitHub with no tooling.
* **Frame problem solved by layout.** Unmentioned cells stay the same, so the most common TLA+ beginner bug (forgetting `UNCHANGED`) cannot occur.
* **Source = visualisation.** Fired rows, dead rows, blocking cells and traces are shown *on the model itself*, not in a separate trace explorer.
* **Completeness analysis for free.** Decision tables have decades of tooling for gaps and overlaps, and that maps directly onto deadlock and nondeterminism.
* **Approachable for non-programmers.** Product people, students and ops engineers already think in spreadsheets, and XLSX import lowers the barrier further.
* **Good Git hygiene.** Plain Markdown, one row per behaviour, so a diff reads as "added a row: Ben can cancel".

### Weaknesses

* **Wide tables.** Models with many variables produce very wide Moves tables (the dining philosophers table is already 8 columns). Mitigations: allow several Moves tables per player group, hide blank columns in the editor, and allow `then` cells to touch only the variables a table declares.
* **Limited expressiveness, on purpose.** There is no unbounded data, there is no recursion, and refinement only arrives in v2. Real distributed protocols (Paxos, Raft) will feel cramped. TLA+ remains the tool for experts.
* **Logic hidden in cells.** Complex cell expressions (`some p: … and …`) creep back towards formulas. The language must stay strict about keeping cells tiny, or it turns into TLA+ in a grid.
* **Plain-text editing of wide pipe tables is awkward** without the grid editor or a Markdown table formatter.
* **Temporal properties are weaker.** Only safety, leads-to and simple fairness are supported, with no full LTL/TLA formulas. That covers most teaching examples but not everything.
* **No proofs.** Only exhaustive finite checking, with no TLAPS-style theorem proving. Bugs are found only within the chosen bounds (`count 1..3`).

## 7. Feature comparison and the features this proposal adds

Marble must not be a toy, so the table format grows **extra table kinds** that cover what the serious tools offer, while keeping one rule: *every feature is a table with fixed columns*. Rows marked **v1** ship in the first checker; **v2** rows are designed now (the IR reserves room for them) and built after.

### 7.1 Extra table kinds

| table | what it adds | inspired by | ver |
|-------|--------------|-------------|-----|
| `## Kinds` | named enums, bounded **records** (`account = {owner: who, money: 0..100}`), bounded **sets** and **maps** (`set of phil`, `map phil -> 0..3`) | TLA+, Quint, Alloy | v1 |
| `## Mailboxes` | typed message channels between players: `name, from, to, carries, size, order (fifo/bag/lossy)`. Moves get `send box` / `receive box` columns. | Promela/SPIN, P | v1 |
| `## Steps` (per player) | a **program-counter view**: an ordered list of labelled steps (`read → write → done`) that compiles to Moves rows, for algorithm-style models | PlusCal, P state machines | v1 |
| `## Helpers` | named reusable expressions (`free(f) = fork[f] = nobody`), non-recursive only, so cells stay small | TLA+ operators, Quint `def` | v1 |
| `## Scenarios` | **tests**: a sequence of moves (+ expected values) that must be possible / impossible; run in CI with `marble test` | Quint `run`, P tests | v1 |
| `## Explore` | goals to *reach* ("show me a state where both are eating"), producing an example trace instead of a bug | Alloy `run`, TLC `-simulate` | v1 |
| `## Matches` | **refinement**: map this model's Things onto a more abstract model's Things, then check every step is an abstract step or a stutter | TLA+ refinement mappings | v2 |
| `## Assume` | constraints on initial values and parameters (`count >= 2`), with `any` letting the checker try every allowed setting | TLA+ `ASSUME`, Alloy facts | v1 |
| `## Time` | discrete **clocks** with `after N` / `within N` cells for timeouts | UPPAAL (simplified), P timers | v2 |

### 7.2 Checker modes

| mode | what it does | compared with | ver |
|------|--------------|---------------|-----|
| exhaustive BFS | shortest counterexamples, safety + stuck | TLC, SPIN | v1 |
| liveness with fairness | leads-to, `<>`, `[]<>`, weak and strong fairness per player/move | TLC, SPIN (LTL) | v1 |
| symmetry + partial-order reduction | players declared symmetric; independent moves (no shared cell) not re-ordered | TLC symmetry, SPIN POR | v1 / v2 |
| random simulation | thousands of random runs for models too big to exhaust, with a seed for replay | TLC `-simulate`, Quint `run`, P | v1 |
| bounded symbolic (SMT) | encode the IR into Z3 for k steps, so wide number ranges don't explode | Apalache, Alloy (SAT), Quint `verify` | v2 |
| parameter sweep | `count 1..4` reruns per size and shows a pass/fail grid | TLC model sets | v1 |
| CI / headless | `marble check`, `marble test`, JSON + SARIF output, exit codes | Quint CLI, Apalache | v1 |
| LSP + formatter | hover types per cell, go-to-row, column alignment | Quint, TLA+ VS Code ext. | v1 |

### 7.3 Head-to-head

✔ = built in · ◐ = partial / awkward · ✘ = missing

| feature | TLA+/TLC | PlusCal | Quint | Alloy | P | SPIN | Apalache | **Marble-Tables** |
|---------|:-------:|:-------:|:-----:|:-----:|:-:|:----:|:--------:|:-----------------:|
| readable by beginners | ✘ | ◐ | ◐ | ◐ | ◐ | ✘ | ✘ | **✔** |
| renders without tools (GitHub) | ✘ | ✘ | ◐ | ✘ | ✘ | ✘ | ✘ | **✔** |
| no frame/UNCHANGED bugs | ✘ | ✔ | ◐ | ✘ | ✔ | ✔ | ✘ | **✔** |
| explicit-state checking | ✔ | ✔ | ✔¹ | ✘ | ✔ | ✔ | ✘ | **✔** |
| symbolic / SMT checking | ✘ | ✘ | ✔¹ | ✔ (SAT) | ✘ | ✘ | ✔ | v2 |
| liveness + fairness | ✔ | ✔ | ◐ | ✘ | ◐ | ✔ | ◐ | **✔** |
| message channels | ◐ manual | ◐ | ◐ manual | ✘ | ✔ | ✔ | ◐ | **✔** |
| records / sets / maps | ✔ | ✔ | ✔ | ✔ | ✔ | ◐ | ✔ | ✔ bounded |
| unbounded data | ✔ | ✔ | ✔ | ✘ | ✔ | ✘ | ◐ | ✘ by design |
| refinement checking | ✔ | ✔ | ◐ | ◐ | ✘ | ✘ | ✔ | v2 |
| test scenarios / runs | ✘ | ✘ | ✔ | ✔ `run` | ✔ | ✘ | ◐ | **✔** |
| random simulation | ✔ | ✔ | ✔ | ✘ | ✔ | ✔ | ✘ | **✔** |
| dead-code / coverage | ◐ | ◐ | ✘ | ✘ | ◐ | ✔ | ✘ | **✔ per row** |
| deadlock with blocking reason | ◐ | ◐ | ✘ | ✘ | ◐ | ◐ | ✘ | **✔ per cell** |
| trace visualisation | ◐ table | ◐ | ◐ REPL | ✔ graph | ◐ | ◐ MSC | ◐ | **✔ table, lanes, graph, scrubber** |
| runs in the browser | ✘ | ✘ | ◐ | ✘ | ✘ | ✘ | ✘ | **✔ WASM** |
| theorem proving | ✔ TLAPS | ✔ | ✘ | ✘ | ✘ | ✘ | ✘ | ✘ |

¹ Quint relies on Apalache for `verify` and on TLC for exhaustive checking through its tooling.

**Where Marble-Tables wins:** readability, no tooling needed to read a model, per-row and per-cell diagnostics, browser-native visualisation, and built-in tests and simulation. **Where it ties:** channels, fairness, bounded data, simulation. **Where it loses on purpose:** unbounded data and theorem proving. Marble targets finite, explainable models, and TLA+/TLAPS remains the expert escape hatch. A `marble export tla` command (v2) can translate the IR to TLA+ so a model can "graduate".

## 8. Tables as a view in the final design

Even if another proposal wins as the main syntax, **the Moves table is a strong candidate for a secondary view**: the editor can show any action-based model as rows, and the diagnostics in §4.2 (dead rows, blocking cells, gaps) work no matter which syntax wrote the model.
