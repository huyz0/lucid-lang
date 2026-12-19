# Proposal 02 — Marble as Plain-English Rules

> **Style:** controlled natural language. A Marble model reads like a rulebook
> for a board game: *things*, *rules*, and *promises*. A teenager should be able
> to read a model out loud and understand it before they know it is "code".

---

## 1. Philosophy

TLA+ is powerful but asks the reader to think in set theory, primed variables
(`x' = x + 1`) and temporal-logic symbols (`[]`, `<>`, `~>`). Most of the
*ideas* behind it are simple, though:

| TLA+ idea          | What a 14-year-old would call it          |
|--------------------|-------------------------------------------|
| state variables    | "the things on the board"                  |
| `Init`             | "how the game starts"                      |
| action / `Next`    | "a move someone is allowed to make"        |
| invariant `[]P`    | "this must never break"                    |
| liveness `<>P`     | "this must happen eventually"              |
| fairness           | "nobody gets ignored forever"              |
| counterexample     | "here's a replay of how it went wrong"     |

This proposal makes those plain words *the actual syntax*. Four principles:

1. **Read-aloud test.** Every line must make sense when read aloud. No symbols
   that don't exist on a phone keyboard except `+ - * < > =` and quotes.
2. **Small, fixed vocabulary.** About 40 keywords, each an ordinary English
   word (`when`, `then`, `never`, `always`, `eventually`, `each`, `some`, `is`,
   `becomes`). No synonyms — "controlled" means one way to say each thing, so
   the parser stays strict and error messages stay precise.
3. **Rules, not programs.** There are no loops, functions-with-bodies, or
   assignment order. A model is an unordered list of rules; the checker tries
   every rule in every order. This is exactly TLA+'s semantics, just phrased
   as rules.
4. **The picture is part of the language.** Every thing has a default drawing
   (a light, a box with a number, a person at a table), and the counterexample
   is shown as an animated replay, not a text trace.

---

## 2. The language

### 2.1 File shape

```marble
model "Traffic Light"

things:
  ...

start:
  ...

rules:
  ...

promises:
  ...

picture:            (optional)
  ...
```

Sections are fixed and always in this order. Indentation (2 spaces) groups
lines, like Python or YAML. Comments start with `--` or `note:`.

### 2.2 Things (state)

```marble
things:
  light is one of red, yellow, green
  cars waiting is a number from 0 to 5
  balance of each account is a number from 0 to 100
  holder of each fork is nobody or a philosopher
```

* `X is one of a, b, c` — an enumeration (finite, so the checker can explore it).
* `X is a number from A to B` — bounded integer. Bounds are **required**; this
  is what makes model checking finite and is explained to users as "the size
  of the board".
* `X is yes or no` — boolean.
* `X of each Y is ...` — a map/function over a finite group `Y`.
* `X is a list of Y, at most N long` — bounded sequence (queues, mailboxes).
* `X is a group of Y` — a set.

Groups (the "constants" of TLA+) are declared up front:

```marble
groups:
  accounts are alice, bob
  philosophers are ana, ben, cy
  forks are f1, f2, f3
```

Multi-word names are allowed (`cars waiting`) because the grammar knows every
declared name; the lexer does longest-match against the symbol table. This is
the single biggest readability win and the single biggest parsing cost (see §6).

### 2.3 Start

```marble
start:
  light is red
  cars waiting is 0
  balance of each account is 50
```

If a thing is not mentioned, **every** allowed value is a possible start
(that's how you say "it could start anywhere").

### 2.4 Rules (actions)

A rule is a named move. It has an optional `who`, a `when` (guard), and a
`then` (effect).

```marble
rule "turn green":
  when light is red
  then light becomes green
```

* `becomes` is the *only* way to change a thing (TLA+'s prime). Anything not
  mentioned in `then` stays the same — no `UNCHANGED` bookkeeping.
* Multiple `then` lines happen **at the same instant** (simultaneous, like a
  TLA+ action). This avoids the "order of assignment" confusion.
* `and`, `or`, `not` combine conditions.

**Rules with a "who"** (parameterised actions):

```marble
rule "a philosopher picks up the left fork":
  for any philosopher p
  when holder of left fork of p is nobody
  then holder of left fork of p becomes p
```

`for any` means "the checker will try this for every possible p". That one
phrase replaces TLA+'s `\E p \in Philosophers : ...`.

**Choice inside a rule** (nondeterminism):

```marble
rule "a car arrives":
  when cars waiting < 5
  then cars waiting becomes cars waiting + some number from 1 to 2
```

`some number from 1 to 2` / `some account` make the checker branch.

**Steps for "processes"** (PlusCal-style labels, but as English):

Concurrency bugs live between steps, so Marble lets you write a *script* that
is split into atomic steps automatically:

```marble
script "transfer" for each worker w:
  step "read":   seen of w becomes balance of alice
  step "check":  when seen of w >= 30, otherwise stop
  step "write":  balance of alice becomes seen of w - 30
                 balance of bob becomes balance of bob + 30
```

Each `step` is one atomic move; between steps, any other rule or worker may
run. The compiler desugars a script into ordinary rules plus a hidden
`step of w` thing — exactly what PlusCal does, but readable.

### 2.5 Promises (properties)

Three kinds, each with one fixed keyword:

```marble
promises:
  never: light is green and light is red            -- safety, invariant
  always: balance of alice + balance of bob is 100  -- safety, invariant
  eventually: light is green                        -- liveness
  whenever cars waiting > 0, eventually light is green   -- leads-to (~>)
  nobody is stuck forever                           -- deadlock-freedom
```

* `never: X` ≡ `always: not X` (both kept because teenagers think in "never").
* `eventually` and `whenever … eventually …` need fairness to be meaningful;
  Marble makes **weak fairness on every rule the default** and lets you turn
  it off with `rule "x" (may be ignored):`. This flips TLA+'s default because
  the most common beginner confusion is "why does nothing ever happen?".
* `nobody is stuck forever` = no deadlock (some rule is always enabled, or a
  `done` state is reached).

Quantified promises read naturally:

```marble
  never: two philosophers hold the same fork
  for each philosopher p, eventually p is eating
```

`two X ...` is sugar for `for some a, b in X where a is not b, ...` — a common
pattern deserving its own phrase.

### 2.6 Picture (optional)

```marble
picture:
  show light as traffic light
  show balance of each account as bar
  show philosophers around a table, forks between them
```

A small set of built-in widgets (`traffic light`, `bar`, `counter`, `box`,
`queue`, `table`, `arrow from X to Y`) bound to things. With no `picture`
section, Marble auto-draws: enums → coloured chips, numbers → counters,
maps → a row of boxes per group member.

### 2.7 Complete keyword list

`model groups things start rules rule promises picture script step for any
each some when then otherwise stop becomes is are one of a number from to
yes no nobody list group at most long and or not never always eventually
whenever forever two show as may be ignored note`

### 2.8 Advanced features (same plain-English style)

Easy to read must not mean toy. Each feature below gives Marble something the
tools in §5 have, and it keeps the read-aloud rule.

**Richer data.**
```marble
things:
  order of each customer is a record with item (one of tea, cake), paid (yes or no)
  inbox of each server is a list of message, at most 3 long
  voters is a group of server
```
Records, tuples (`a pair of X and Y`), sets, bounded lists and maps. Built-in
helpers are words: `size of`, `first of`, `rest of`, `add X to Y`,
`remove X from Y`, `X is in Y`, `biggest of`, `count of each X where ...`.

**Messages and networks** (like P, Promela channels, Quint's message soups):
```marble
channels:
  wire from client to server carries request, may lose, may reorder, at most 2

rule "server answers":
  for any server s
  when s receives request r from wire
  then send reply r to client on back wire
```
`may lose`, `may duplicate`, `may reorder` and `at most N` change how the
channel behaves. The checker explores every loss, duplicate and reorder,
which is the main thing P and SPIN are used for.

**Failures.** `servers may crash`, `may restart forgetting inbox`: crash and
recovery for any group, without writing the failure rules by hand.

**Clocks and timeouts.** `clock is a timer from 0 to 10` and
`when timer of s runs out` give discrete time with ticks the checker controls,
roughly what UPPAAL offers but bounded and simple.

**Reusable parts (modules).**
```marble
use "lock.mbl" as lock for each fork
model "Philosophers, version 2" extends "Dining Philosophers"
```
`use ... as` is a module instance, `extends` is inheritance, and
`with N set to 4` overrides a constant, much like TLA+ `INSTANCE` and Quint
modules.

**Helpers (definitions).** `to decide whether p can eat: ...` and
`to work out the total: ...` are named pure expressions, with no side effects
and no recursion beyond a bounded depth.

**Refinement ("this detailed model behaves like that simple one").**
```marble
promises:
  this model acts like "Simple Bank" where
    money of alice means balance of alice
```
The checker checks that every step maps to a step, or a "stay the same", of
the abstract model. That is TLA+'s killer feature, written in words.

**More property kinds.**
`again and again: P` is `[]<>P`. `from some point on, always: P` is `<>[]P`.
`P until Q`. `can it happen that P?` is a reachability *question* whose answer
is an example run, not a failure; Alloy users rely on this. Strong fairness is
`rule "x" (never ignored, even on and off)`.

**Several ways to check, one language.**
| Mode | What it does | Comparable to |
|---|---|---|
| `marble check` | exhaustive BFS, shortest replay | TLC, SPIN |
| `marble explore --random 10000` | random runs, for big models | Quint `run`, TLC `-simulate`, P |
| `marble prove --depth 20` | symbolic bounded check with an SMT solver (Z3), numbers can be unbounded | Apalache, Kani |
| `marble prove --induction` | inductive invariant check | Apalache `--inductive` |
| `marble play` | REPL and click-to-step simulator | Quint REPL |
| `marble tests` | turns traces into JSON or test cases | Quint ITF traces, P test generation |

**Tooling.** LSP server (hover shows what a thing is, go-to-definition,
rename), formatter, `marble explain` (prints the model back as a paragraph),
trace export (JSON, Quint ITF compatible) and a GitHub Action.

---

## 3. Worked examples

### 3.1 Traffic light

```marble
model "Traffic Light"

things:
  light is one of red, yellow, green
  button pressed is yes or no

start:
  light is red
  button pressed is no

rules:
  rule "someone presses the walk button":
    when button pressed is no
    then button pressed becomes yes

  rule "red turns green":
    when light is red
    then light becomes green

  rule "green turns yellow":
    when light is green and button pressed is yes
    then light becomes yellow

  rule "yellow turns red":
    when light is yellow
    then light becomes red
         button pressed becomes no

promises:
  always: light is red or light is yellow or light is green
  whenever button pressed is yes, eventually light is red
  nobody is stuck forever

picture:
  show light as traffic light
  show button pressed as button
```

Checker result: all promises hold, 6 states explored. Students can then delete
the `button pressed is yes` guard and watch "whenever … eventually" still hold,
then make "someone presses" `(may be ignored)` and break something else —
this is the intended learning loop.

### 3.2 Bank transfer race condition

Two workers each try to move £30 from Alice to Bob. Each does read → check →
write, which is the classic lost-update bug.

```marble
model "Bank Transfer"

groups:
  workers are w1, w2

things:
  balance of alice is a number from 0 to 100
  balance of bob is a number from 0 to 100
  seen of each worker is a number from 0 to 100

start:
  balance of alice is 50
  balance of bob is 0
  seen of each worker is 0

rules:
  script "transfer 30" for each worker w:
    step "look at Alice's balance":
      seen of w becomes balance of alice
    step "make sure there's enough":
      when seen of w >= 30, otherwise stop
    step "move the money":
      balance of alice becomes seen of w - 30
      balance of bob becomes balance of bob + 30

promises:
  always: balance of alice + balance of bob is 50
  never: balance of alice < 0
```

**What the checker reports** (rendered in the browser, see §4):

```
✗ Promise broken: "always: balance of alice + balance of bob is 50"

  Replay (6 moves):
   1. w1 looks at Alice's balance      seen of w1 = 50
   2. w2 looks at Alice's balance      seen of w2 = 50
   3. w1 makes sure there's enough     ✓
   4. w2 makes sure there's enough     ✓
   5. w1 moves the money               alice 20, bob 30
   6. w2 moves the money               alice 20, bob 60   ← total is 80, not 50!
```

The fix is written in the same language — merge the steps so they are atomic:

```marble
    step "check and move the money, all at once":
      when balance of alice >= 30, otherwise stop
      balance of alice becomes balance of alice - 30
      balance of bob becomes balance of bob + 30
```

### 3.3 Dining philosophers

```marble
model "Dining Philosophers"

groups:
  philosophers are ana, ben, cy
  forks are f1, f2, f3

facts:
  left fork of ana is f1,  right fork of ana is f2
  left fork of ben is f2,  right fork of ben is f3
  left fork of cy  is f3,  right fork of cy  is f1

things:
  holder of each fork is nobody or a philosopher
  mood of each philosopher is one of thinking, hungry, eating

start:
  holder of each fork is nobody
  mood of each philosopher is thinking

rules:
  rule "gets hungry":
    for any philosopher p
    when mood of p is thinking
    then mood of p becomes hungry

  rule "picks up left fork":
    for any philosopher p
    when mood of p is hungry and holder of left fork of p is nobody
    then holder of left fork of p becomes p

  rule "picks up right fork and eats":
    for any philosopher p
    when holder of left fork of p is p and holder of right fork of p is nobody
    then holder of right fork of p becomes p
         mood of p becomes eating

  rule "finishes eating":
    for any philosopher p
    when mood of p is eating
    then holder of left fork of p becomes nobody
         holder of right fork of p becomes nobody
         mood of p becomes thinking

promises:
  never: two philosophers are eating with the same fork
  nobody is stuck forever
  for each philosopher p, whenever p is hungry, eventually p is eating
```

(`facts:` declares fixed, never-changing lookups — TLA+ constant definitions.)

Checker finds the deadlock in 7 moves: everyone gets hungry, everyone picks up
their left fork, no rule is possible. The browser shows the round table with
each philosopher clutching one fork and a red "STUCK — no rule can happen"
banner. The classic fix (cy picks up right fork first) is a one-rule edit.

---

## 4. How the checker finds and shows counterexamples

**Search.** Breadth-first exploration of all reachable states (like TLC), so
the first violation found is the **shortest** replay — crucial for teenagers;
a 40-step trace teaches nothing. State hashing with symmetry reduction over
groups (ana/ben/cy are interchangeable) keeps small models tiny.

**Liveness.** Build the state graph, find strongly connected components
(Tarjan), and look for a fair cycle where the `eventually` part never holds.
Reported as a *lasso*: "these 3 moves get you here, then these 4 moves repeat
forever and cy never eats".

**Showing it** — the browser UI has three synced panes:

1. **The model text**, with the rule that fired highlighted at each step and
   the broken promise underlined in red.
2. **The board** — the `picture` widgets animated step by step. Changed things
   pulse; a scrubber (◀ ▶, play/pause) moves through the replay. For lassos,
   the loop part is shown with a ⟳ badge and auto-repeats.
3. **The story** — the trace as numbered English sentences generated from rule
   names and `becomes` lines ("w2 moves the money: alice 50 → 20").

Extra views: a **state map** (force-directed graph of all states, small
models only, bad states red, the counterexample path highlighted) and a
**"what if" mode** where the student clicks enabled rules by hand to step
through the model themselves — the simulator is the best teacher.

Error messages for *language* mistakes are also English and point at words:

```
Line 14: I don't know a thing called "balanse of alice".
         Did you mean "balance of alice"?
Line 20: "light becomes blue" — light can only be red, yellow, or green.
```

---

## 5. Feature comparison with other tools

✅ = built in · ◐ = partial, or needs a workaround or a separate tool · ❌ = missing.
"Marble" means this proposal, including §2.8.

| Feature | TLA+ / TLC | PlusCal | Quint | Apalache | Alloy 6 | P | Promela / SPIN | **Marble (English)** |
|---|---|---|---|---|---|---|---|---|
| Readable by a beginner | ❌ math notation | ◐ | ◐ TypeScript-like | ❌ (TLA+) | ◐ | ◐ C#-like | ◐ C-like | ✅ plain English |
| Unchanged variables stay as they are | ❌ `UNCHANGED` | ✅ | ❌ explicit | ❌ | ✅ (frame conditions) | ✅ | ✅ | ✅ |
| Processes with atomic steps | ◐ by hand | ✅ labels | ◐ | ◐ | ◐ | ✅ state machines | ✅ `proctype` | ✅ `script`/`step` |
| Message channels (loss, reorder) | ◐ by hand | ◐ | ◐ by hand | ◐ | ◐ | ✅ | ✅ | ✅ `channels:` |
| Crash and failure injection | ◐ by hand | ◐ | ◐ | ◐ | ◐ | ✅ failure injection | ◐ | ✅ `may crash` |
| Safety invariants | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Liveness and fairness | ✅ | ✅ | ◐ through TLC/Apalache | ◐ | ✅ (LTL in v6) | ✅ liveness monitors | ✅ LTL | ✅ fair by default |
| Exhaustive model checking | ✅ | ✅ | ◐ through TLC/Apalache | ◐ bounded | ✅ bounded | ◐ systematic testing | ✅ | ✅ |
| Symbolic / SMT checking | ❌ | ❌ | ✅ through Apalache | ✅ | ✅ SAT | ❌ | ❌ | ✅ `prove` (Z3) |
| Random simulation | ✅ | ✅ | ✅ | ✅ | ◐ | ✅ | ✅ | ✅ |
| Shortest counterexample | ✅ BFS | ✅ | ◐ | ✅ | ✅ | ❌ | ◐ | ✅ |
| Refinement checking | ✅ | ✅ | ◐ | ◐ | ◐ | ❌ | ❌ | ✅ `acts like` |
| Mechanical proofs | ✅ TLAPS | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ (later) |
| Static type checking | ❌ (Apalache annotations) | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ bounded types |
| REPL / click-to-step | ❌ | ❌ | ✅ REPL | ❌ | ✅ visualiser | ❌ | ◐ iSpin | ✅ `play` + browser |
| Built-in visualisation | ❌ | ❌ | ❌ | ❌ | ✅ instance graphs | ❌ | ◐ MSC charts | ✅ animated board |
| Runs fully in the browser | ❌ JVM | ❌ | ◐ | ❌ | ❌ JVM | ❌ .NET | ❌ C | ✅ WASM |
| Error messages for beginners | ❌ | ❌ | ◐ | ◐ | ◐ | ◐ | ❌ | ✅ |
| Trace export and test generation | ◐ | ◐ | ✅ ITF | ✅ ITF | ◐ | ✅ | ◐ | ✅ JSON + ITF |
| LSP / IDE support | ✅ VS Code | ✅ | ✅ | ◐ | ◐ | ✅ | ◐ | ✅ |
| Modules and reuse | ✅ | ◐ | ✅ | ✅ | ✅ | ✅ | ◐ | ✅ `use` / `extends` |
| Unbounded data | ✅ (proofs only) | ✅ | ✅ (symbolic) | ✅ | ❌ scopes | ✅ | ❌ | ◐ only in `prove` mode |

**Where Marble wins:** beginner readability, fair by default, no frame
problem, a built-in animated replay, everything running in the browser,
channels and crashes in one line, and every checking mode (exhaustive,
random, SMT, refinement) in one tool. Today a TLA+ user needs TLC, Apalache
and TLAPS from three projects for that.

**Where Marble loses:** no mechanical proofs (TLAPS), and nothing like
Alloy's relational logic for "find any structure that satisfies this". The
`can it happen that ...` question covers the common Alloy use, but relations
and transitive closure (`reachable from`) would need a dedicated design pass.
P and SPIN are faster on very large message-passing state spaces. Marble's
browser checker is capped by memory, and the native CLI is the answer there.

(Feature claims for other tools come from their public docs as of late 2026:
[Quint](https://github.com/informalsystems/quint),
[P](https://p-org.github.io/P/). Verify them before we publish anything
external.)

## 6. Strengths vs. TLA+

* **Readable by non-programmers.** A teacher can project a model and a class can
  follow it; product managers can review a spec.
* **No frame problem.** Unmentioned things stay the same — no `UNCHANGED`.
* **Sensible defaults.** Weak fairness on by default, bounded types required
  (so the model is always checkable), shortest counterexamples.
* **Scripts make concurrency visible.** Every `step` is a visible atomic
  boundary — race conditions become "something happened between these two
  steps", which is the right intuition.
* **Error messages and traces in the same language as the model.**
* **Built-in visualisation** rather than a separate tool.

## 7. Weaknesses vs. TLA+ (honest list)

* **Less expressive.** No unbounded sets, no higher-order functions, no
  refinement mappings, no real proofs (TLAPS). Marble is for *exploring*
  designs, not proving them. An escape hatch (`calculate: ...` with a tiny
  expression language) can be added later.
* **Verbosity.** `balance of alice becomes balance of alice - 30` vs
  `alice' = alice - 30`. Experts will find it slow to write. Mitigation: the
  editor offers autocomplete of thing names; a terse "pro mode" could
  share the same AST.
* **Ambiguity risk.** English invites "but I meant…". Controlled language
  helps, but multi-word names and `of` chains (`holder of left fork of p`)
  need careful grammar design and great errors. Name collisions (`left fork`
  vs `left fork of`) must be rejected at declaration.
* **English-only.** Keywords are English; localisation (Vietnamese, Spanish
  keyword packs) is possible because the keyword set is tiny, but the
  multi-word-name parsing is language-specific.
* **Temporal logic is simplified.** Only `always/never`, `eventually`,
  `whenever … eventually`, `forever`. Nested temporal operators (`[]<>P`) are
  available as `again and again: P` but rarely needed.
* **State explosion is unchanged.** Plain English doesn't make the state space
  smaller; bounded types and symmetry are the main levers.

---

## 8. Rust / WASM implementation sketch

```
marble/
  crates/
    marble-syntax/    lexer + parser → AST (logos + hand-written recursive descent)
    marble-check/     name resolution, typing, desugaring scripts → rules
    marble-core/      IR: State = Vec<Value> (packed), Rule = guard + effects
    marble-mc/        model checker: BFS, hashing, symmetry, SCC liveness
    marble-explain/   trace → English sentences, diffs per step
    marble-smt/       symbolic bounded/inductive checking via Z3 (native CLI; optional z3.wasm in browser)
    marble-lsp/       tower-lsp language server (hover, rename, diagnostics)
    marble-wasm/      wasm-bindgen API: parse(), check(), step(), enabled_rules()
  web/                TypeScript + Svelte/React UI, SVG widgets, Monaco/CodeMirror
```

**Parsing multi-word names.** Two passes: pass 1 reads only the `groups`,
`things` and `facts` headers (their syntax is rigid: `X is ...`, `X of each
Y is ...`) to build a name trie; pass 2 lexes the rest with longest-match
against the trie plus the keyword list. This gives "Did you mean…" for free
via edit distance against the trie. Error recovery per line (each rule line is
independent) keeps the editor responsive. `codespan-reporting`/`ariadne`-style
diagnostics, serialised to JSON for the web UI.

**Core IR.**
```rust
enum Value { Bool(bool), Int(i32), Enum(u16), Id(u16), Nobody, List(SmallVec<[Value; 4]>) }
struct State(Box<[Value]>);                 // one slot per (thing, key)
struct Rule { name: String, params: Vec<Param>, guard: Expr, effects: Vec<(Slot, Expr)> }
enum Prop { Always(Expr), Eventually(Expr), LeadsTo(Expr, Expr), NoDeadlock }
```

**Checker.** `FxHashSet<u64>` of state fingerprints (`ahash`/xxh3), a
`VecDeque` frontier, and a parent-pointer map for trace reconstruction. Native
build uses `rayon` for parallel frontier expansion; WASM build is single-
threaded by default with optional `wasm-bindgen-rayon` when cross-origin
isolation is available. Run the checker in a Web Worker so the UI never
freezes; stream progress (`states seen`, `depth`) back via `postMessage`.
Hard cap (e.g. 2M states in browser) with a friendly "your board is too big —
try smaller numbers" message.

**Liveness.** After BFS, build the graph (states + edges labelled by rule), run
Tarjan SCC, check each SCC for a fair cycle violating the property (standard
tableau-free approach for `<>P` and `P ~> Q` under weak fairness). Return a
lasso `(prefix, cycle)`.

**Explain.** For each step, diff consecutive states, map slots back to thing
names, render `"{rule name}: {thing} {old} → {new}"`. The same diff drives
which widgets pulse in the UI.

**WASM API.**
```ts
const m = marble.parse(source);           // { ok, diagnostics, model }
const r = await marble.check(m, { maxStates: 2_000_000 });
// r = { status: "ok" | "broken", promise, trace: Step[], loopStart?: number, stats }
marble.enabledRules(m, state);            // for "what if" mode
```

**CLI** (`marble check model.mbl`) shares everything except the UI, for CI use
and for students who outgrow the browser.

---

## 9. Recommendation for the final language

Even if another style wins overall, I'd recommend Marble adopt from this
proposal:

1. `becomes` + "everything else stays the same" as the update model.
2. `never / always / eventually / whenever … eventually` as the property words.
3. `script … step …` for concurrent processes with visible atomic boundaries.
4. Weak fairness on by default; BFS shortest counterexamples.
5. Trace-as-English-story beside the animated picture.
6. Channels with `may lose / may reorder`, `may crash`, refinement (`acts like`),
   and the check/explore/prove/play modes from §2.8, so the final language
   matches TLA+, Quint, P and SPIN on features.
7. Multi-word names only if the grammar team is confident in the two-pass
   trie approach; otherwise `snake_case` names with the rest of the English
   syntax intact are a good compromise.
