# Qedo

Say it "KED-oh". The name comes from *QED*, the letters that end a proof.

**A formal modeling language as easy as Scratch and as rigorous as TLA+.**

Qedo lets you describe how a system behaves (a traffic light, a bank transfer, a multiplayer game lobby, a distributed lock) and then *watch* every possible way it can run. A model checker explores all reachable states and, when something goes wrong, plays the bug back to you as an animation you can step through in the browser.

The goal: a curious teenager should be able to read a Qedo model, predict what it does, and find a concurrency bug in it, in the same afternoon.

## Why

TLA+, Alloy, Promela and friends are powerful but hard to approach: unfamiliar math notation, text-only counterexamples, and tooling that assumes a background in logic. Qedo keeps the core idea (model states and transitions, then check properties over *all* behaviors) and changes everything around it:

- **Readable first.** Plain words over symbols. A model reads like a short story about the system.
- **Visual by default.** Every model renders as a diagram; every counterexample replays as an animation.
- **Small and honest.** A small core language with a precise meaning, so "it passed" means something.
- **Runs anywhere.** Written in Rust, compiled to WebAssembly, runs in a browser tab with nothing to install.

## Try it

```sh
cargo install --git https://github.com/huyz0/qedo qedo-checker   # installs `qedo`
qedo check examples/transfer.qed
```

Two transfers read both balances, then write them back:

```qedo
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

`qedo check` exits 0 when every property holds, 1 when one fails, 2 for a
mistake in the model, and 3 when nothing failed but states or time ran out
first, or a `possible` goal was not found in the part that was explored.

## Learn more

- [The language, as it works today](skills/qedo/SKILL.md), with one page per topic. AI coding agents can install it as a skill: `npx skills add huyz0/qedo`.
- [The specification](design/qedo-spec-v0.md), which also covers what is planned. It says at the top what is not built yet.
- [Changes](CHANGELOG.md), [how to contribute](CONTRIBUTING.md) and [how to report a security problem](SECURITY.md).

## Status

Version 0.0.1: the language and the command line may still change. The parser,
the checker (invariants, deadlock, `possible` and `always possible`, liveness
under fairness, event patterns, monitors), the drawings, Studio and the
libraries for Java, Kotlin, Go, Rust and TypeScript work. The checker is
compared with TLC on 39 models in CI, 29 of them ported from the
[official TLA+ examples](https://github.com/tlaplus/Examples).

## Drawings and Studio

`qedo check --json` writes the model's structure and
every trace as JSON, the React components in [`web/qedo-react`](web/qedo-react)
draw it (model diagram, state view, trace timeline, sequence diagram, state
graph, and an interactive viewer that links them), and
[`qedo-render`](web/qedo-render) saves any of those views as SVG or PNG:

```text
cargo build --release -p qedo-checker
cd web && npm ci && npm run build
QEDO=../target/release/qedo node qedo-render/dist/bin.js ../examples/transfer.qed --all --format png
```

[Qedo Studio](web/studio/README.md) lets you edit a specification as code or a visual model, run the checker and explore state graphs in your browser. Drafts stay in memory until you close or reload the page.

## Checking real code

Real code can be checked against a model too (§8.5 of the spec). The code
logs a small JSON event at each step through its usual logger, `qedo verify`
checks every logged run against the model, and `qedo tests` writes test
cases from the model for the code's own test suite:

```text
qedo verify examples/bank.qed app.log
qedo tests examples/bank.qed -o bank-tests.json
```

One command can write the test cases and the code that connects them, then run
your own tests. Use the same line in CI with `--check`, which fails if the model
has changed and the generated files have not:

```sh
cd libs/go
qedo tests --negative examples/jar/jar.qed -o examples/jar/tests.json \
  --bind examples/jar/binding_test.go -- go test ./examples/jar
```

It fails if the command succeeds without running every generated test.

To prove rules for any number of actors instead of one size, use
[`qedo induct examples/lock.qed`](design/induction.md). To check a detailed
design against a simpler one, write
[`refines "bank.qed"`](design/refinement.md) in the detailed model.
There are [built-in models](design/patterns.md) of locks, leases, retries,
sagas and other common designs to check against. To build a model from other
files, write [`use "lock.qed" as Lock`](design/modules.md).

To get a second opinion from TLC or carry on in TLA+, write the model as a
TLA+ module with [`qedo export --tla`](design/tla-export.md).

Libraries for writing the events and running the generated tests plug into
each language's usual logging: [Rust](crates/qedo-trace) (`tracing`),
[Go](libs/go) (`slog`), [Java and Kotlin](libs/jvm) (SLF4J) and
[TypeScript](web/qedo-trace) (pino, winston, console, OpenTelemetry). Each
has the bank example: a correct implementation, one with a lost update that
trace checking catches, and one with an off-by-one guard that the generated
tests catch.

Use [native annotations](design/native-annotations.md) such as `@location("src")`
above the model or `@bind("withdraw")` above an action to map existing code.
Inspect matches with `qedo bindings model.qed --resolve`.

The [extension for VS Code](https://huyz0.github.io/qedo/docs/vscode) checks models,
steps through runs and draws diagrams. For other editors there are
[`qedo lsp`](design/native-annotations.md#language-server) for editor support,
[`qedo dap`](https://huyz0.github.io/qedo/docs/debug) to step through a run in an editor,
and `qedo mcp` as a server for [AI agents](https://huyz0.github.io/qedo/docs/ai#give-the-agent-tools).

To leave application sources unchanged, [attach a model](design/attached-models.md)
using a separate YAML mapping or a comment header in the model. Both generate
the same test adapters as source bindings. Use `qedo prove` for supported
sequential methods or `qedo instrument` for a separate trace build. To
exercise a disposable HTTP service, [run generated cases against its API](design/attached-models.md#external-http-services).

For Java, Kotlin, Go, Rust and TypeScript, [source bindings](design/implementation-bindings.md)
generate typed adapters from `// @qedo.` comments. Run `qedo tests --negative` with
these adapters to check that disabled actions refuse without changing state.
[Regenerate the adapters of the examples](examples/bind-bank.sh) from the repository root.

```sh
cargo build -p qedo-checker
export QEDO="$PWD/target/debug/qedo"
sh examples/bind-bank.sh
"$QEDO" tests --negative examples/bank.qed
```

For [automatic trace instrumentation](design/implementation-bindings.md#phase-4--automatic-trace-instrumentation),
place `// @qedo.commit Teller.transfer tracer teller` after a successful transfer
while still holding the lock. `qedo instrument model.qed source.kt --write`
inserts the event and state snapshot. Use `--check` in CI to detect stale code.
The bank suite tests both successful transfers and a lost update in all five languages.

You can also [generate the model from inline contracts](design/implementation-bindings.md#phase-5--inline-contracts).
The five [multi-file bank projects](design/implementation-bindings.md#phase-9--project-discovery-and-multi-file-contracts)
split state declarations, the racy implementation and arithmetic helpers into separate files.
[Compiler-backed resolution](design/implementation-bindings.md#phase-10--compiler-backed-implementation-resolution)
lets `qedo resolve`, targeted `instrument` and `prove --compiler` select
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
Pass the project directory to discover `@qedo.part` files or the entry file
to load its explicit `@qedo.include` list.
Use [model discovery and filtering](design/implementation-bindings.md#phase-18--model-discovery-and-filtering)
to select one model or a group. The five bank projects each contain Bank
(the default), BankLimit, Inventory and Door.

```sh
src=libs/go/examples/bank/bank.go
"$QEDO" models libs/go/examples/bank
"$QEDO" check libs/go/examples/bank --model Inventory
"$QEDO" check libs/go/examples/bank --model 'Bank*'
"$QEDO" check libs/go/examples/bank --all --exclude-model Door
"$QEDO" extract libs/go/examples/bank --model Bank
"$QEDO" check "$src"
"$QEDO" tests --negative "$src"
```

[Controlled concurrency exploration](design/implementation-bindings.md#phase-6--controlled-concurrency-exploration)
uses `// @qedo.yield` checkpoints to try different execution orders on real
implementations. The bank tests enumerate all six orders of two calls with one
checkpoint each, check their commit logs and replay a discovered lost update.

```sh
"$QEDO" schedules examples/bank.qed --action Teller.transfer
cargo test -p qedo-trace --test bank explore_and_replay -- --nocapture
```

[Static implementation proofs](design/implementation-bindings.md#phase-7--static-implementation-proofs)
use Z3 or cvc5 on `PATH` to check the supported two-field transfer pattern
in Java, Kotlin, Go, Rust and TypeScript. The proof checks guards, updates and
one intervening peer transfer under the documented assumptions.

```sh
"$QEDO" prove libs/go/examples/bank/bank.go --impl Locked --action Teller.transfer
# Expect a lost-update counterexample and exit 1
"$QEDO" prove libs/go/examples/bank/bank.go --impl Racy --action Teller.transfer --solver cvc5
```

To prove a method of an existing project without a fixed code shape, use
[`qedo prove --lower`](design/native-annotations.md#proofs-from-compiler-output).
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
| [`crates/`](crates/) | Rust workspace for the implementation: the parser is in `qedo-core`, the checker in `qedo-checker`, and `qedo-wasm-viz` exposes the checker to the browser |
| [`web/`](web/) | TypeScript: Qedo Studio (the browser editor), the React renderer, the `qedo-render` image tool, a demo viewer page and the `@qedo/trace` library |
| [`libs/`](libs/) | Libraries for checking real code against a model: Go and Java/Kotlin |
| [`skills/qedo/`](skills/qedo/) | Agent skill that teaches Qedo to AI coding agents; its models are checked in CI |
| [`examples/`](examples/) | Small models with bugs to find, used by the renderer's tests |

## Architecture

    crates/
      qedo-core      lexer, parser and AST
      qedo-checker   explicit-state model checker: invariants, deadlock, patterns,
                      `possible` and `always possible`, liveness under fairness
      qedo-wasm-sources  Finds the code that a model describes, for Studio
      qedo-wasm-viz  WebAssembly binding: check(source) -> Qedo View JSON
      qedo-trace     Rust library: step events through `tracing`, generated-test runner
    libs/
      go              Go library: step events through `slog`, generated-test runner
      jvm             Java/Kotlin library: SLF4J, JUnit 5 dynamic tests
    web/
      qedo-react     React components that draw models, states and traces as SVG
      qedo-render    qedo-render command: any view as SVG or PNG
      studio          Qedo Studio: edit, check and explore models in the browser
      demo            a page with the interactive viewer over the test models
      qedo-trace     TypeScript library: pino/winston/OTel sinks, test runner

## License

Dual-licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
