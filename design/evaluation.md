# Marble: evaluation of the 10 style proposals

> Status: decision record, 2026-12-19. Input: `proposals/01..10`. Output: `design/marble-spec-v0.md`.

## 1. What we were choosing

Ten threads each designed Marble in a different surface style. All ten agree on the same core semantics, because they all aim at TLA+'s practical subset:

- state is a finite set of bounded variables,
- a step is one atomic guarded action, picked nondeterministically (interleaving),
- anything not assigned stays the same (no `UNCHANGED`),
- safety = invariants, liveness = eventually / leads-to under fairness, deadlock checked by default,
- counterexamples are shortest traces (BFS), shown visually.

So the real choice is **surface syntax, concurrency vocabulary, and visualization**, not the underlying logic. That made it possible to score them independently and then combine the best ideas, instead of crowning one proposal unchanged.

## 2. Criteria and weights

| Criterion | Weight | What a 5 means |
|---|---|---|
| Teen readability | 30% | A 14-year-old reads the bank race example aloud on first sight and explains the bug. Few keywords, no symbols to look up, no ambiguity traps. |
| Visualizability | 25% | The model and its counterexamples have a natural, precise picture that the browser can draw *automatically*, without custom drawing code. |
| Feature richness | 25% | Covers what TLA+/TLC, Quint, Alloy 6, P and SPIN offer (see section 4): rich bounded data, processes, channels, faults, full property set, fairness, scenarios, multiple engines. |
| Rust/WASM implementability | 20% | A small team can build a correct parser, type checker and fast checker in Rust that runs in a Web Worker. Penalised for natural-language parsing, dual editors, or exotic semantics. |

## 3. Scores

Scores are 1 to 5. Total is the weighted sum scaled to 100.

| # | Proposal | Read | Visual | Features | Impl | **Total** |
|---|---|---|---|---|---|---|
| 07 | Timeline (lanes, history rules, stories) | 4 | 5 | 5 | 3 | **86** |
| 01 | Storyboard (statecharts, comic-strip traces) | 4 | 5 | 4 | 4 | **85** |
| 04 | Actors (characters and letters) | 4 | 5 | 4 | 4 | **85** |
| 06 | Minimal Python (`then` splits steps) | 4 | 3 | 4 | 5 | **79** |
| 05 | Typed code (Rust/TS flavoured) | 3 | 3 | 5 | 5 | **78** |
| 09 | Board game (board, pieces, "you lose if") | 5 | 4 | 3 | 3 | **77** |
| 10 | Tokens and places (Petri nets) | 3 | 5 | 3 | 4 | **74** |
| 02 | Plain-English rules | 5 | 3 | 4 | 2 | **73** |
| 03 | Visual blocks (Scratch, 1:1 text) | 5 | 4 | 2 | 2 | **68** |
| 08 | Tables (Markdown decision tables) | 4 | 4 | 2 | 3 | **66** |

### Rationale per proposal

**07 Timeline (86).** Strongest *ideas*: history rules (`never A.check then B.withdraw`) compiled to watcher automata, `story` / `forbidden story` scenarios that catch over-constrained models, lasso traces drawn as "repeats forever", wait-for rings for deadlock, and a single Trace JSON shared by CLI and browser. Loses implementability points because pattern watchers multiply state, and its `lane kind` / `set x to` surface is wordier than needed.

**01 Storyboard (85).** The best counterexample UI of the ten: comic panels, swim lanes, click-a-value provenance ("last written in panel 3 by line 14"), stale-read highlighting, and a "What if?" branch simulator. Statecharts give a precise picture of control flow. Weak on data-heavy models, and full Harel hierarchy is a semantic trap.

**04 Actors (85).** Best distributed-systems story: private state, letters, a post office that can lose/duplicate/reorder, deadlock shown as a ring of hourglasses, sequence diagrams that *are* the bug. This is what P and SPIN are used for in industry. Weak for shared-memory algorithms (mutexes need a "box" actor).

**06 Minimal Python (79).** Best *surface*: 18 keywords, indentation, `x = x + 1`, `pick v from S`, and one new idea, `then`, which marks exactly where another process may cut in. Smallest implementation (processes lower to guarded actions). Weak visual story on its own, and "looks like Python" sets sequential-execution expectations that the visualizer must correct.

**05 Typed code (78).** Best type system: bounded ranges, enums, records, `list<T, max N>`, maps; the type tells you the state-space size before checking. Precise and tool-friendly (LSP, formatter). Too much punctuation (`;`, `{}`, `#[fair]`, `=>`) for the teen target.

**09 Board game (77).** Most readable metaphor for absolute beginners ("you lose if", "nobody can move in the middle of your turn", "game ends when"). Auto-drawable board. The metaphor strains for networks and clocks, and English-like precedence (`A + B is not 20`) is a parsing hazard.

**10 Tokens (74).** Beautiful, exact pictures (Petri nets) and two unique features: conservation laws checked by linear algebra (P-invariants, which work even unbounded) and boundedness checks. But "take/put marbles" is an indirect way to write ordinary variables, and it confuses beginners on plain state.

**02 English rules (73).** Most read-aloud friendly, and it contributed good wording (`whenever … eventually`, `again and again`, `can it happen that …?`, default weak fairness). Multi-word identifiers parsed by longest match against the symbol table are a serious implementation and error-message risk.

**03 Visual blocks (68).** Lowest entry barrier and shape-checked syntax. But it needs two editors kept in 1:1 sync, blocks get unwieldy past ~200 lines, and the feature tiers break its readability promise. **Kept as a later front end** over the chosen text syntax, not as the language.

**08 Tables (66).** Great for Git and GitHub rendering, and dead-row / overlapping-row analysis is a nice idea. Wide tables, and every feature has to be a new table kind; logic hides in cells. **Kept as a view** (the "rule table" panel), not as the language.

## 4. Feature verification against existing tools

Proposals wrote their comparison tables from memory. These are the facts checked against current public docs (December 2026) and used in the spec's comparison table:

| Tool | Verified capabilities relevant to Marble | Source |
|---|---|---|
| TLA+ / TLC | Explicit-state checking of invariants and temporal properties with fairness; symmetry sets; random simulation mode; coverage; TLAPS for proofs. Browser: the TLA+ Web Explorer runs a JavaScript interpreter for interactive exploration, but efficient model checking "isn't currently a goal" and it is much slower than TLC. | [TLA+ Web Explorer docs](https://docs.tlapl.us/using:tla_web_explorer), [Toolbox paper](https://arxiv.org/pdf/1912.10633) |
| Apalache | Symbolic (SMT) bounded model checking and inductive-invariant checking for TLA+; default backend of `quint verify`. | [Quint docs](https://quint.sh/docs/what-does-quint-do) |
| Quint | Typed, programmer-friendly TLA-based language; `quint run` random simulator (fast, not exhaustive, not shortest); `quint verify` via Apalache or TLC (exhaustive, shortest); `quint test`; REPL; model-based testing. **Temporal properties are not supported in the simulator and only partially supported overall.** | [What does Quint do](https://quint.sh/docs/what-does-quint-do), [GitHub](https://github.com/informalsystems/quint) |
| Alloy 6 | `var` mutable signatures/fields, primed expressions, future *and past* LTL operators (`always`, `eventually`, `until`, `once`, `historically`, `since`…); bounded checking `for N steps` via SAT; unbounded complete checking only with external NuSMV/nuXmv; lasso trace visualizer with "new fork / new trace" exploration. | [Alloy 6 page](https://alloytools.org/alloy6.html) |
| P | Communicating state machines; spec monitors with `hot`/`cold` states for liveness; P-Checker explores message and failure interleavings with reproducible traces; backends PSym (symbolic), PEx (exhaustive), PVerifier (deductive proofs); PObserve checks production logs against the same monitors; PeasyAI generates models from design docs. | [What is P](https://p-org.github.io/P/whatisP), [Monitors](https://p-org.github.io/P/manual/monitors) |
| SPIN / Promela | Processes, buffered and rendezvous channels, `atomic`/`d_step`, never claims and LTL, `end`/`progress`/`accept` labels, partial-order reduction, bitstate hashing, swarm verification. | [Promela quick reference](https://web.mit.edu/spin_v6.4.7/Doc/Quick.html), [swarm paper](https://www.cefns.nau.edu/~adg326/tse11.pdf) |
| Prior art in Rust | `tla-checker` (tla-rs) is an MIT-licensed Rust TLA+ checker for a subset; core compiles to WebAssembly and can export explorable HTML; has symmetry, liveness/fairness, parameter sweeps. Worth studying; proves a Rust→WASM checker is feasible. | [docs.rs tla-checker](https://docs.rs/crate/tla-checker/0.6.0) |

Corrections to the proposals' tables:
- Quint's liveness support is weaker than several proposals implied (partial, not in simulator).
- P has *both* exhaustive (PEx) and proof (PVerifier) backends now, so "no proofs" is wrong for P.
- Alloy 6's unbounded checking needs an external tool; its default is bounded.
- No mainstream tool does fast exhaustive checking **in the browser with visual traces**; that gap is Marble's opening.

## 5. Decision

**No single proposal wins outright.** The top three (07, 01, 04) are within one point and win on *ideas* and *pictures*, but none has the lightest, most implementable surface. 06 has that surface. So Marble v0 is:

| Layer | Taken from | Why |
|---|---|---|
| Surface syntax: indentation, `var`, `action … when`, `x = x + 1`, `pick`, `then` | **06** Minimal Python | Most readable *code*; smallest parser; one new idea. |
| Bounded types: ranges, enums, records, `list of T max N`, sets, maps; size shown in the editor | **05** Typed code | Finite state space is visible before checking. |
| `actor … count N` with private `has` state, `me`, neighbours | **01** Storyboard, **07** Timeline | Natural unit for drawing lanes and statecharts. |
| Channels with `lossy / duplicate / reorder`, `on Msg` handlers, `receive` waits, `may crash` | **04** Actors, **07** | Matches P and SPIN for distributed systems. |
| Property words: `never`, `always`, `eventually`, `whenever … eventually`, `again and again`, `from some point always`, `can happen` | **01, 02, 09** | English, no symbols; covers TLA+'s practical temporal subset. |
| History rules (`never A then B`), `story` / `forbidden story` | **07** Timeline | Unique vs all existing tools; catches vacuous models. |
| `was x` (value before this step) for step rules | **03** Blocks | One easy "time travel" word instead of primes. |
| `done when` (legit endings vs deadlock) | **09** Board game | Clear wording. |
| `conserved` laws (linear invariants) | **10** Tokens | Cheap, unbounded, great for teaching conservation. |
| Default weak fairness with `lazy` opt-out | **02, 04** | Removes the #1 beginner liveness confusion; checker still explains when a result depends on fairness. |
| Trace viewer: storyboard strip, swim lanes, sequence diagram, provenance, "What if?" branching, lasso "repeats forever", wait-for ring | **01, 04, 07** | The product's main advantage. |
| Auto-drawn board + optional `picture` block | **09, 02, 05** | Every model has a picture, custom drawing optional. |
| Blocks editor and rule-table view | **03, 08** | Later front ends/views over the same AST. |

The full design is in [`marble-spec-v0.md`](marble-spec-v0.md).
