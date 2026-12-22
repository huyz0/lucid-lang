# Contributing

## Build and test

You need stable Rust. Some tests of `lucid prove` also need `z3` on the `PATH`.

```sh
cargo test --workspace
cargo test --release -p lucid-checker --test suite golden   # the slow models
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

The other parts have their own instructions: [`web/`](web/README.md), [`web/studio/`](web/studio/README.md), [`libs/go/`](libs/go/README.md) and [`libs/jvm/`](libs/jvm/README.md).

## What a change needs

- **A test that fails without it.** CI changes the lines you touched in small ways and expects a test to fail each time (`cargo mutants`), and at least 95% of lines must be covered.
- **For the checker, a model with a known answer.** `crates/lucid-checker/tests/cases` holds models with their expected output; `UPDATE_GOLDEN=1 cargo test -p lucid-checker --test suite` rewrites it, so read the difference before you commit it. Wrong verdicts go in `tests/suite/soundness.rs`, which checks each with and without symmetry reduction.
- **For the language, the documents too:** [the skill](skills/lucid/SKILL.md) says what works today (its examples are checked in CI), and [the specification](design/lucid-spec-v0.md) says what is meant to.
- A line in [`CHANGELOG.md`](CHANGELOG.md) when users would notice it.

By contributing you agree that your work is licensed under both [MIT](LICENSE-MIT) and [Apache-2.0](LICENSE-APACHE).
