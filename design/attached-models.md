# Attached models

Map a standalone model to an existing testable API. The mapping lives beside
the model or in its opening comments. Neither command edits application files.

## Try the bank example

Run from the repository root with the native CLI on PATH. Use a fresh output
directory. The source path in both formats and in `--to` is relative to the
model's directory. CLI input and output file arguments use the working directory.

```sh
mkdir -p target/attached
lucid attach examples/bank.lucid --to ../crates/lucid-trace/tests/bank.rs \
  --reset set --observe balances -o target/attached/bank.attach.yaml
lucid bind examples/bank.lucid --attach target/attached/bank.attach.yaml \
  -o target/attached/bank.rs
lucid tests --negative examples/bank.lucid -o target/attached/tests.json
diff -u crates/lucid-trace/tests/generated/bank.rs target/attached/bank.rs
cargo test -p lucid-trace --test bank
```

The example compares the generated adapter with the one compiled by the Rust
bank suite. The suite exercises a correct bank, a faulty guard and incorrect
refusals. For your application, compile the generated adapter in the test
module and supply a fresh instance through the [native runner](implementation-bindings.md#phase-2--compilation).
Generating an adapter alone does not execute tests or prove correctness.

## Keep the mapping with the model

Add `--inline` to the discovery command without `-o` and paste the printed
header before the model declaration. For example, the Bank header is

```lucid
# @lucid.attach
# model: Bank
# source: ../crates/lucid-trace/tests/bank.rs
# host: Bank
# reset: set
# observe: balances
# state: alice bob
# action.Teller.transfer: transfer
# @lucid.end
```

Run `lucid bind examples/bank.lucid` to print the adapter. Regular model checks
ignore this header. The sidecar is the same block without the two markers or
comment prefixes. Choose one format. Providing both is an error. Existing
`lucid bind model.lucid source.kt` uses source annotations independently.
Attachment commands print to stdout by default and refuse to overwrite files with `-o`.

## Mapping rules

* Use a flat YAML subset, one plain `key: value` per line. Use ASCII identifiers
  and forward slashes in paths. No nested keys, quoted values or expressions.
* Discovery defaults to the model name, `reset`, `observe`, and each action's
  final name (capitalized in Go). Override with `--host`, `--reset`, `--observe`
  and `--package`. For renamed actions, write the mapping directly, e.g.
  `action.Teller.transfer: pay`. List every variable in reset argument and
  snapshot order. Check this order before running tests.
* Select one Rust trait, Go interface, or Java, Kotlin or TypeScript class
  or interface in a single file. Use `package` for Go's package or TypeScript's
  sibling module name, and optionally for JVM packages. For Java snapshot
  objects, list getters after the method, e.g. `observe: balances getFirst getSecond`.
* Discovery checks unique direct method names. Overloads, inherited methods
  and multi-file declarations require a simpler test-facing API. The compiler
  checks signatures and visibility. The test suite owns construction, dependency
  setup and cleanup. An API lacking reset, observation or Boolean action results
  may require a test fixture. See the [binding contract](implementation-bindings.md#phase-1--contract).

## Release plan

1. Isolate the change on the published binding engine in PR #13. Keep existing source annotations compatible.
2. Add a sidecar and a model comment header with identical semantics. Reject conflicting inputs, invalid names, incomplete mappings and ambiguous methods.
3. Discover exact action names on a selected type in a single source file. Generate a reviewable mapping without editing that file.
4. Generate native test adapters for Rust, Go, Java, Kotlin and TypeScript. Exercise both accepted and refused actions with existing runners.
5. Test both formats, source preservation, invalid configurations and a defective implementation. Document the workflow and limits.
6. Open a PR, run automated review and CI, fix actionable findings and rerun checks. Merge into main after the binding engine lands and verify the resulting commit.

This release covers test generation. Static proofs from attachments, live instrumentation and remote services are separate work.
