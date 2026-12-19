# Lucid: gap review against other modeling languages

> Status: review of spec v0.2, 2026-12-19. Result: spec v0.3 (see `lucid-spec-v0.md` §13).
> Method: list what each established tool offers to modelers, mark whether Lucid v0.2 had it, then add, defer or reject each gap with a reason.

## 1. Tools compared

| Tool | Kind | Why it matters for Lucid | Sources checked |
|---|---|---|---|
| TLA+ with TLC, Apalache, TLAPS | general state-machine specs | the reference Lucid is modelled on | [TLC config file docs](https://docs.tlapl.us/using:tlc:config_file), [TLA+ web explorer](https://docs.tlapl.us/using:tla_web_explorer) |
| PlusCal | algorithm language that compiles to TLA+ | closest analogue of Lucid processes | (TLA+ docs) |
| Quint | typed, programmer-friendly TLA | closest analogue of Lucid's goals | [Quint language summary](https://quint.sh/docs/lang), [What Quint does](https://quint.sh/docs/what-does-quint-do) |
| Alloy 6 | relational logic + temporal logic | structural modeling, instance finding | [Alloy 6](https://alloytools.org/alloy6.html) |
| P | communicating state machines | distributed systems at AWS/Microsoft | [P state machines](https://p-org.github.io/P/manual/statemachines), [P monitors](https://p-org.github.io/P/manual/monitors), [What is P](https://p-org.github.io/P/whatisP) |
| SPIN / Promela | processes + channels, LTL | protocol verification, reductions | [Promela reference](https://web.mit.edu/spin_v6.4.7/Doc/Quick.html) |
| UPPAAL | timed automata | real-time systems, query language | [UPPAAL tutorial](https://www.fi.muni.cz/~xpelanek/IA158/uppaal-tutorial.pdf) |
| nuXmv / NuSMV | symbolic model checking | CTL, IC3, infinite-state SMT | [nuXmv features](https://nuxmv.fbk.eu/features.html) |
| mCRL2, CSP/FDR | process algebra | action-based properties, refinement, divergence (livelock) | general literature; not used for exact claims |

## 2. Gaps found and decisions

"v0.2" says whether the previous spec covered it. "Decision" is what v0.3 does.

### 2.1 Data and expressions

| Feature | Seen in | v0.2 | Decision |
|---|---|---|---|
| Tuples | TLA+, Quint, Alloy | ❌ | **Added**: `(a, b)`, type `(T, U)`. |
| Set algebra: union, intersection, difference, powerset | TLA+, Quint, Alloy | ◐ (`with`/`without` only) | **Added**: `\|`, `&`, `-`, `powerset(S)`, `subset of`. |
| map / filter over collections | Quint (`map`, `filter`, `fold`), TLA+ | ❌ | **Added** as Python-style comprehensions: `{f(x) for x in S if P}`, `[… for …]`. `fold` not added: `sum`, `count`, `min`, `max`, `all`, `some` cover the common cases. |
| Transitive closure / graph reachability | Alloy `^`, TLA+ by recursion | ❌ | **Added**: `closure(R)`, `reachable(R, a, b)` for relations `set of (T, T)`. |
| `ENABLED` / `enabled` | TLA+, Quint | ❌ | **Added**: `enabled A` predicate, usable in properties. |
| Strings | Quint (`str`), TLA+ | ❌ | **Rejected**: names are enums or `const Names = {…}`. Strings add little to finite models and bloat state. |
| Recursive data types | TLA+ (sets of sequences), Alloy | ❌ | **Rejected** for the explicit engine; bounded lists, sets and maps cover models up to v1.0. |

### 2.2 Behaviour

| Feature | Seen in | v0.2 | Decision |
|---|---|---|---|
| Dynamic creation of processes | Promela `run`, P `new` | ❌ | **Added**: `actor Worker pool 4` and `spawn Worker(…)`; desugars to a fixed pool with an `alive` flag. |
| Broadcast / multicast send | UPPAAL broadcast channels, common in protocols | ❌ | **Added**: `broadcast m on inbox` sends to every copy's channel in one step. |
| Unhandled messages: defer / ignore | P `defer`, `ignore` | ◐ (undefined) | **Added**: default is that an unmatched head message blocks (visible as deadlock); `ignore Msg` drops it, `defer Msg` lets later ones be delivered first. |
| Assertions inside steps | Promela `assert`, P `assert` | ◐ (`fail`) | **Added**: `assert P, "message"`. |
| Observer state machines | P spec monitors (hot/cold), SPIN never claims | ◐ (stateless patterns) | **Added**: `monitor` blocks that observe events, keep their own state, can `fail`, and can be `pending` (P's hot states) for liveness. |
| Step priorities | UPPAAL, Promela | ❌ | **Deferred** to v1.x: priorities change semantics in subtle ways and are rarely needed outside real-time models. |
| Probabilistic choice | UPPAAL SMC, PRISM | ❌ | **Added as advanced, simulation only**: `pick v from S weighted {…}` feeds statistical estimates in `simulate`; exhaustive engines treat it as plain nondeterminism. |
| Dense real-time clocks | UPPAAL | ❌ | **Rejected**: discrete timers only. Dense time needs zone-based algorithms, a different checker. Point users to UPPAAL. |

### 2.3 Properties

| Feature | Seen in | v0.2 | Decision |
|---|---|---|---|
| Recoverability: "from every reachable state it is still possible to reach P" (`AG EF P`) | nuXmv CTL, mCRL2 μ-calculus; not expressible in LTL (TLA+, SPIN, Alloy) | ❌ | **Added**: `always possible P`. Cheap in the explicit engine (backward reachability). Unique among the TLA-family tools. |
| Properties about which action ran (action-based) | TLA+ action formulas, mCRL2, P monitors | ◐ (patterns only) | **Added**: `last step is E` predicate usable in any formula. |
| Livelock / non-progress cycles | SPIN `progress` labels, FDR divergence, P hot states | ◐ (expressible only indirectly) | **Added**: `progress` marks on actions and steps; checker reports any fair cycle that makes no progress. |
| Reachability `E<>`, invariance `A[]`, leads-to `-->` | UPPAAL | ✅ | already covered by `possible`, `always`, `leads to`. |
| Vacuity warnings | industrial model checkers; Alloy's core highlighting serves a similar need | ❌ | **Added**: warnings when a property passes vacuously (for example `A leads to B` where A never holds). |

### 2.4 Checker controls

| Feature | Seen in | v0.2 | Decision |
|---|---|---|---|
| State constraints (bound exploration) | TLC `CONSTRAINT` | ❌ | **Added**: `explore only where P`. |
| Views (fingerprint only some variables) | TLC `VIEW` | ❌ | **Added**: `ignore x` in `check`, with a warning that results may be unsound if `x` matters. |
| Derived values in traces | TLC `ALIAS` | ❌ | **Added**: `show name = expr` in `view`. |
| Keep going after a violation | TLC `-continue` | ◐ | **Added as default**: one shortest counterexample per property, all properties reported. |
| Symmetry with liveness | TLC warns liveness cannot be checked with symmetry | ◐ (unstated) | **Fixed**: symmetry is used for a liveness property only when the property and fairness are symmetric; otherwise off for that property, and the banner says so. |
| Approximate (bitstate) hashing | SPIN | ❌ | **Added**: `memory approximate`, reported as incomplete. |
| Search strategies for random testing | P (random, PCT), SPIN swarm | ◐ | **Added**: `strategy random \| pct \| coverage`, `seed N`. |
| Postconditions / statistics | TLC `POSTCONDITION` | ◐ (coverage) | **Added**: statistics in every result (states, depth, per-action counts). Postconditions not added. |

### 2.5 Tooling

| Feature | Seen in | v0.2 | Decision |
|---|---|---|---|
| REPL | Quint | ❌ | **Added**: `lucid repl`. |
| Conditional breakpoints while simulating | TLA+ debugger | ❌ | **Added**: `pause when P` in explore mode. |
| State-graph export | TLC `-dump dot` | ◐ | **Added**: `lucid graph --dot/--json`. |
| "Why is this unreachable?" | Alloy unsat-core highlighting | ❌ | **Added**: for a failing `possible`/`scenario`, the editor shows guards that never became true on any path toward the target. |
| Instance finding (configurations) | Alloy `run` | ◐ | **Documented**: a model with `any` initial values, `assume` and `possible`, and no actions, is a configuration search; the symbolic engine is the right backend. |

## 3. Things Lucid deliberately does not do

Dense real-time clocks (UPPAAL), interactive theorem proving (TLAPS, PVerifier), unbounded recursive data, strings, process-algebra syntax (CSP/mCRL2 operators), and exact probabilistic model checking (PRISM, Storm). Each is a different kind of tool. Lucid's answer is `--tla` export for proofs and unbounded specs, and pointing users to UPPAAL or PRISM for real-time or probabilistic questions.

## 4. Net effect

After this round, every feature in the comparison table is either in the core, in the advanced tier, or explicitly rejected with a reason. The two additions with no equivalent in TLA+, Quint, Alloy, P or SPIN are **`always possible`** (recoverability) and **one-option network faults with fair loss**. Both are cheap in the explicit checker.
