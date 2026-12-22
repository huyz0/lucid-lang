# Lucid

**A formal modeling language as easy as Scratch and as rigorous as TLA+.**

Lucid lets you describe how a system behaves (a traffic light, a bank transfer, a multiplayer game lobby, a distributed lock) and then *watch* every possible way it can run. A model checker explores all reachable states and, when something goes wrong, plays the bug back to you as an animation you can step through in the browser.

The goal: a curious teenager should be able to read a Lucid model, predict what it does, and find a concurrency bug in it, in the same afternoon.

## Why

TLA+, Alloy, Promela and friends are powerful but hard to approach: unfamiliar math notation, text-only counterexamples, and tooling that assumes a background in logic. Lucid keeps the core idea (model states and transitions, then check properties over *all* behaviors) and changes everything around it:

- **Readable first.** Plain words over symbols. A model reads like a short story about the system.
- **Visual by default.** Every model renders as a diagram; every counterexample replays as an animation.
- **Small and honest.** A small core language with a precise meaning, so "it passed" means something.
- **Runs anywhere.** Written in Rust, compiled to WebAssembly, runs in a browser tab with nothing to install.

## Try it

```sh
cargo install --git https://github.com/huyz0/lucid-lang lucid-checker   # installs `lucid`
lucid check examples/transfer.lucid
```

Two transfers read both balances, then write them back:

```lucid
actor Transfer count 2:
    var a: 0..100 = 0
    var b: 0..100 = 0
    process:
        a = alice
        then read_bob
        b = bob
        then write
        alice = a - 10
        bob = b + 10

expect "money is conserved": always alice + bob == 100
```

The checker finds the shortest run that loses money:

```text
✗ "money is conserved" fails after 6 steps:
  1. Transfer[1] ran step start: Transfer[1].a = 50, Transfer[1] is at read_bob
  2. Transfer[2] ran step start: Transfer[2].a = 50, Transfer[2] is at read_bob
  3. Transfer[1] ran step read_bob: Transfer[1].b = 50, Transfer[1] is at write
  4. Transfer[1] ran step write: alice = 40, bob = 60, Transfer[1] is done
  5. Transfer[2] ran step read_bob: Transfer[2].b = 60, Transfer[2] is at write
  6. Transfer[2] ran step write: bob = 70, Transfer[2] is done
```

`lucid check` exits 0 when every property holds, 1 when one fails, 2 for a
mistake in the model, and 3 when states or time ran out before the end.

## Learn more

- [The language, as it works today](skills/lucid/SKILL.md), with one page per topic. AI coding agents can install it as a skill: `npx skills add huyz0/lucid-lang`.
- [The specification](design/lucid-spec-v0.md), which also covers what is planned. It says at the top what is not built yet.
- [Changes](CHANGELOG.md), [how to contribute](CONTRIBUTING.md) and [how to report a security problem](SECURITY.md).

## Status

Version 0.0.1: the language and the command line may still change. The parser,
the checker (invariants, deadlock, `possible` and `always possible`, liveness
under fairness, event patterns, monitors), the drawings, Studio and the
libraries for Java, Kotlin, Go, Rust and TypeScript work. The checker is
compared with TLC on ten models in CI.

## Drawings and Studio

`lucid check --json` writes the model's structure and
every trace as JSON, the React components in [`web/lucid-react`](web/lucid-react)
draw it (model diagram, state view, trace timeline, sequence diagram, state
graph, and an interactive viewer that links them), and
[`lucid-render`](web/lucid-render) saves any of those views as SVG or PNG:

```text
cargo build --release -p lucid-checker
cd web && npm ci && npm run build
LUCID=../target/release/lucid node lucid-render/dist/bin.js ../examples/transfer.lucid --all --format png
```

[Lucid Studio](web/studio/README.md) lets you edit a specification as code or a visual model, run the checker and explore state graphs in your browser. Drafts stay in memory until you close or reload the page.

## Checking real code

Real code can be checked against a model too (§8.5 of the spec). The code
logs a small JSON event at each step through its usual logger, `lucid verify`
checks every logged run against the model, and `lucid tests` writes test
cases from the model for the code's own test suite:

```text
lucid verify examples/bank.lucid app.log
lucid tests examples/bank.lucid -o bank-tests.json
```

To prove rules for any number of actors instead of one size, use
[`lucid induct examples/lock.lucid`](design/induction.md). To check a detailed
design against a simpler one, write
[`refines "bank.lucid"`](design/refinement.md) in the detailed model.
There are [built-in models](design/patterns.md) of locks, leases, retries,
sagas and other common designs to check against.

Libraries for writing the events and running the generated tests plug into
each language's usual logging: [Rust](crates/lucid-trace) (`tracing`),
[Go](libs/go) (`slog`), [Java and Kotlin](libs/jvm) (SLF4J) and
[TypeScript](web/lucid-trace) (pino, winston, console, OpenTelemetry). Each
has the bank example: a correct implementation, one with a lost update that
trace checking catches, and one with an off-by-one guard that the generated
tests catch.

Use [native annotations](design/native-annotations.md) such as `@location("src")`
above the model or `@bind("withdraw")` above an action to map existing code.
Inspect matches with `lucid bindings model.lucid --resolve`. Run
[`lucid lsp`](design/native-annotations.md#language-server) for editor support.

To leave application sources unchanged, [attach a model](design/attached-models.md)
using a separate YAML mapping or a comment header in the model. Both generate
the same test adapters as source bindings. Use `lucid prove` for supported
sequential methods or `lucid instrument` for a separate trace build. To
exercise a disposable HTTP service, [run generated cases against its API](design/attached-models.md#external-http-services).

For Java, Kotlin, Go, Rust and TypeScript, [source bindings](design/implementation-bindings.md)
generate typed adapters from `// @lucid.` comments. Run `lucid tests --negative` with
these adapters to check that disabled actions refuse without changing state.
[Regenerate the five bank adapters](examples/bind-bank.sh) from the repository root.

```sh
cargo build -p lucid-checker
export LUCID="$PWD/target/debug/lucid"
sh examples/bind-bank.sh
"$LUCID" tests --negative examples/bank.lucid
```

For [automatic trace instrumentation](design/implementation-bindings.md#phase-4--automatic-trace-instrumentation),
place `// @lucid.commit Teller.transfer tracer teller` after a successful transfer
while still holding the lock. `lucid instrument model.lucid source.kt --write`
inserts the event and state snapshot. Use `--check` in CI to detect stale code.
The bank suite tests both successful transfers and a lost update in all five languages.

You can also [generate the model from inline contracts](design/implementation-bindings.md#phase-5--inline-contracts).
The five [multi-file bank projects](design/implementation-bindings.md#phase-9--project-discovery-and-multi-file-contracts)
split state declarations, the racy implementation and arithmetic helpers into separate files.
[Compiler-backed resolution](design/implementation-bindings.md#phase-10--compiler-backed-implementation-resolution)
lets `lucid resolve`, targeted `instrument` and `prove --compiler` select
a concrete action across those files in all five languages.
[Interprocedural proofs](design/implementation-bindings.md#phase-11--interprocedural-proofs-across-files)
follow a guard wrapper into the transfer and check the helper calculations
against the action contract. [Compiler-backed call graphs](design/implementation-bindings.md#phase-12--compiler-backed-call-graphs-and-multi-level-proofs)
link nested calls across the transfer, arithmetic and ledger files.
[Dynamic dispatch proofs](design/implementation-bindings.md#phase-13--dynamic-dispatch-and-state-mutating-helpers)
check both posting implementations and link failing state writes to the selected teller.
[Heap and alias proofs](design/implementation-bindings.md#phase-14--heap-and-alias-analysis)
follow references to mutable accounts across the call and detect a credit
through an alias of the debit account.
[Dynamic lookups and reassignment](design/implementation-bindings.md#phase-15--dynamic-heap-and-alias-analysis)
track account map keys and reference changes separately for each teller.
[Account lifecycle proofs](design/implementation-bindings.md#phase-16--dynamic-allocation-insertion-and-deletion)
check fresh allocation, insertion and deletion for runtime IDs while preserving
Alice and Bob as the two original transfer accounts.
[Runtime transfers and concurrent map changes](design/implementation-bindings.md#phase-17--runtime-transfers-and-concurrent-map-changes)
verify arbitrary endpoints and amounts across a checkpoint, including
closing and reopening an ID while a transfer is suspended.
Pass the project directory to discover `@lucid.part` files or the entry file
to load its explicit `@lucid.include` list.
Use [model discovery and filtering](design/implementation-bindings.md#phase-18--model-discovery-and-filtering)
to select one model or a group. The five bank projects each contain Bank
(the default), BankLimit, Inventory and Door.

```sh
src=libs/go/examples/bank/bank.go
"$LUCID" models libs/go/examples/bank
"$LUCID" check libs/go/examples/bank --model Inventory
"$LUCID" check libs/go/examples/bank --model 'Bank*'
"$LUCID" check libs/go/examples/bank --all --exclude-model Door
"$LUCID" extract libs/go/examples/bank --model Bank
"$LUCID" check "$src"
"$LUCID" tests --negative "$src"
```

[Controlled concurrency exploration](design/implementation-bindings.md#phase-6--controlled-concurrency-exploration)
uses `// @lucid.yield` checkpoints to try different execution orders on real
implementations. The bank tests enumerate all six orders of two calls with one
checkpoint each, check their commit logs and replay a discovered lost update.

```sh
"$LUCID" schedules examples/bank.lucid --action Teller.transfer
cargo test -p lucid-trace --test bank explore_and_replay -- --nocapture
```

[Static implementation proofs](design/implementation-bindings.md#phase-7--static-implementation-proofs)
use Z3 or cvc5 on `PATH` to check the supported two-field transfer pattern
in Java, Kotlin, Go, Rust and TypeScript. The proof checks guards, updates and
one intervening peer transfer under the documented assumptions.

```sh
"$LUCID" prove libs/go/examples/bank/bank.go --impl Locked --action Teller.transfer
# Expect a lost-update counterexample and exit 1
"$LUCID" prove libs/go/examples/bank/bank.go --impl Racy --action Teller.transfer --solver cvc5
```

To prove a method of an existing project without a fixed code shape, use
[`lucid prove --lower`](design/native-annotations.md#proofs-from-compiler-output).
It reads what the compiler of Go, Java, Kotlin, Rust or TypeScript made of the method. [A translator](design/flow-format.md)
adds another language.

[Source-linked replay](design/implementation-bindings.md#phase-8--source-linked-replay-and-diagnostics)
connects proof failures and verified event logs to the original implementation.
Add `--studio report.json` to `prove` or to `verify` with inline contracts.
Choose **Replay report** in Studio to open the snapshot. The JSON includes
the full host source and any replayed values.

## What is where

| Folder | What lives there |
| --- | --- |
| [`proposals/`](proposals/) | Competing language design proposals, one file each: `NN-style-name.md` |
| [`research/`](research/) | Prior-art notes: TLA+, PlusCal, Alloy, P, Quint, Promela/SPIN, Scratch, statecharts |
| [`design/`](design/) | The final, chosen language spec and its rationale |
| [`crates/`](crates/) | Rust workspace for the implementation: the parser is in `lucid-core`, the checker in `lucid-checker`, and `lucid-wasm-viz` exposes the checker to the browser |
| [`web/`](web/) | TypeScript: Lucid Studio (the browser editor), the React renderer, the `lucid-render` image tool, a demo viewer page and the `@lucid-lang/trace` library |
| [`libs/`](libs/) | Libraries for checking real code against a model: Go and Java/Kotlin |
| [`skills/lucid/`](skills/lucid/) | Agent skill that teaches Lucid to AI coding agents; its models are checked in CI |
| [`examples/`](examples/) | Small models with bugs to find, used by the renderer's tests |

## Architecture

    crates/
      lucid-core      lexer, parser and AST
      lucid-checker   explicit-state model checker: invariants, deadlock, patterns,
                      `possible` and `always possible`, liveness under fairness
      lucid-wasm-viz  WebAssembly binding: check(source) -> Lucid View JSON
      lucid-trace     Rust library: step events through `tracing`, generated-test runner
    libs/
      go              Go library: step events through `slog`, generated-test runner
      jvm             Java/Kotlin library: SLF4J, JUnit 5 dynamic tests
    web/
      lucid-react     React components that draw models, states and traces as SVG
      lucid-render    lucid-render command: any view as SVG or PNG
      studio          Lucid Studio: edit, check and explore models in the browser
      demo            a page with the interactive viewer over the test models
      lucid-trace     TypeScript library: pino/winston/OTel sinks, test runner

## License

Dual-licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
