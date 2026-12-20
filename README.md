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

## Status

The language spec is written ([`design/lucid-spec-v0.md`](design/lucid-spec-v0.md)), the parser is done, and the first model checker works from the command line:

```text
cargo run --release -p lucid-checker -- check crates/lucid-core/tests/scenarios/peterson.lucid
```

Models can also be drawn: `lucid check --json` writes the model's structure and
every trace as JSON, the React components in [`web/lucid-react`](web/lucid-react)
draw it (model diagram, state view, trace timeline, sequence diagram, state
graph, and an interactive viewer that links them), and
[`lucid-render`](web/lucid-render) saves any of those views as SVG or PNG:

```text
cargo build --release -p lucid-checker
cd web && npm ci && npm run build
LUCID=../target/release/lucid node lucid-render/dist/bin.js ../examples/transfer.lucid --all --format png
```

Real code can be checked against a model too (§8.5 of the spec). The code
logs a small JSON event at each step through its usual logger, `lucid verify`
checks every logged run against the model, and `lucid tests` writes test
cases from the model for the code's own test suite:

```text
lucid verify examples/bank.lucid app.log
lucid tests examples/bank.lucid -o bank-tests.json
```

Libraries for writing the events and running the generated tests plug into
each language's usual logging: [Rust](crates/lucid-trace) (`tracing`),
[Go](libs/go) (`slog`), [Java and Kotlin](libs/jvm) (SLF4J) and
[TypeScript](web/lucid-trace) (pino, winston, console, OpenTelemetry). Each
has the bank example: a correct implementation, one with a lost update that
trace checking catches, and one with an off-by-one guard that the generated
tests catch.

AI coding agents can learn Lucid from the skill in [`skills/lucid`](skills/lucid):

```text
npx skills add huyz0/lucid-lang
```

The browser editor is next.

| Folder | What lives there |
| --- | --- |
| [`proposals/`](proposals/) | Competing language design proposals, one file each: `NN-style-name.md` |
| [`research/`](research/) | Prior-art notes: TLA+, PlusCal, Alloy, P, Quint, Promela/SPIN, Scratch, statecharts |
| [`design/`](design/) | The final, chosen language spec and its rationale |
| [`crates/`](crates/) | Rust workspace for the implementation: the parser is in `lucid-core`, the checker in `lucid-checker`, and `lucid-wasm-viz` exposes the checker to the browser |
| [`web/`](web/) | TypeScript: the React renderer, the `lucid-render` image tool, a demo viewer page and the `@lucid-lang/trace` library |
| [`libs/`](libs/) | Libraries for checking real code against a model: Go and Java/Kotlin |
| [`skills/lucid/`](skills/lucid/) | Agent skill that teaches Lucid to AI coding agents; its models are checked in CI |
| [`examples/`](examples/) | Small models with bugs to find, used by the renderer's tests |

## Planned architecture

    crates/
      lucid-core      lexer, parser and AST (done)
      lucid-checker   explicit-state model checker: invariants, deadlock, patterns,
                      `possible` and `always possible`, liveness under fairness (done)
      lucid-wasm-viz  WebAssembly binding: check(source) -> Lucid View JSON (done)
      lucid-trace     Rust library: step events through `tracing`, generated-test runner (done)
    libs/
      go              Go library: step events through `slog`, generated-test runner (done)
      jvm             Java/Kotlin library: SLF4J, JUnit 5 dynamic tests (done)
    web/
      lucid-react     React components that draw models, states and traces as SVG (done)
      lucid-render    lucid-render command: any view as SVG or PNG (done)
      demo            a page with the interactive viewer over the test models
      lucid-trace     TypeScript library: pino/winston/OTel sinks, test runner (done)

## License

Dual-licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
