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

The browser front end is next.

| Folder | What lives there |
| --- | --- |
| [`proposals/`](proposals/) | Competing language design proposals, one file each: `NN-style-name.md` |
| [`research/`](research/) | Prior-art notes: TLA+, PlusCal, Alloy, P, Quint, Promela/SPIN, Scratch, statecharts |
| [`design/`](design/) | The final, chosen language spec and its rationale |
| [`crates/`](crates/) | Rust workspace for the implementation: the parser is in `lucid-core`, the checker in `lucid-checker`; the browser crate is a placeholder |

## Planned architecture

    crates/
      lucid-core      lexer, parser and AST (done)
      lucid-checker   explicit-state model checker: invariants, deadlock, patterns,
                      `possible` and `always possible`, liveness under fairness (done)
      lucid-wasm-viz  WebAssembly bindings + browser visualization of states and traces

## License

Dual-licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
