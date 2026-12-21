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

## Static proofs

With Z3 on PATH, check the [plain Java bank](../examples/attached/Bank.java)
from the repository root.

```sh
lucid prove examples/bank.lucid --attach examples/attached/bank.attach.yaml \
  --impl Bank --action Teller.transfer
```

For an inline model header omit `--attach`. Choose the concrete implementation
in the mapped file with `--impl`. The host API and the implementation may be
different types. The caller is responsible for their relationship. This
mode resolves syntax in a single file and rejects `--compiler` and `--model`.
Use `--smt-out DIR` to inspect the obligations. A proof exits 0, a counterexample
exits 1 and unsupported input or solver failure exits 2.

The proof compares one sequential action on bounded integer states satisfying
the invariants. It checks initial domain membership, the guard, success on
enabled writes and the resulting state. A mapping assumes that the two fields
in state order store the model values and that reset and observation agree
with them. It assumes compiled code, ordinary integer fields with no property
side effects and no interference. It does not verify those assumptions,
reachability, concurrent calls, or other actions.

Use one leading `when` followed by linear scalar assignments, writing each
variable at most once so every write is checked against its bounds. Updates see
earlier writes. The host method must reject with an early comparison of the
first field to a nonnegative decimal literal, update each field in order with
`+=` or `-=` and a nonnegative decimal literal, then return a Boolean literal.
Use explicit receivers (`this`, Rust `&mut self`, Go pointer receiver `b`).
Java, Kotlin and TypeScript use an unbraced refusal as in the example.
Rust and Go use a braced refusal. Rust ends with a Boolean tail expression.

## Runtime instrumentation

Build a separate copy with a trace statement immediately before its successful
return. This example requires a JDK. Run from the repository root with a fresh
output directory.

```sh
mkdir -p target/trace
lucid instrument examples/bank.lucid --attach examples/attached/bank.attach.yaml \
  --impl Bank --action Teller.transfer --actor-id teller -o target/trace/Bank.java
javac -d target/trace target/trace/Bank.java examples/attached/RunBank.java
java -cp target/trace RunBank 2>target/trace/bank.log
lucid verify examples/bank.lucid target/trace/bank.log
```

The example attempts four transfers. Three succeed and emit JSON records with
the action, teller ID and both updated balances. The fourth is refused. Use
negative test cases to check refusals and whether they mutate state.

Use a sidecar or omit `--attach` for a model header. Supply the in-scope
numeric ID variable with `--actor-id` for counted actors only. Compile the
new file in place of the original in the test build. An existing output
is never overwritten. This works with the direct-field method shapes described
above, without requiring a solver. The generated Rust, Go, JVM or TypeScript
code uses standard diagnostic output. Go uses the built-in `println` and
TypeScript uses `console.error`. Capture one sequential run per log, starting
from the model's initial state. Only the selected action is observed.
Logging reads both fields and can change timing. Use isolated test data
because these values appear in the log.

## Delivery tasks

Each phase ships in a separate PR. Run automated review, fix findings with
regression tests, rerun CI, merge into main and verify the resulting tree
before moving to the next phase.

| Phase | Tasks | Acceptance criteria |
| --- | --- | --- |
| 4. Static proofs | Load the mapping from either format, resolve the selected implementation, translate sequential model updates and compare guard and state effects using the existing SMT solver. | Prove a matching action, find wrong guards and writes, reject unsupported code and preserve input bytes. |
| 5. Runtime instrumentation | Locate successful commits in unannotated methods, write instrumented build copies, record post-state and actor identity, then verify the captured trace. | Run a real instrumented fixture, accept valid events, detect a faulty update and leave production files unchanged. |
| 6. External services | Map generated cases to HTTP operations, check responses and observed state, and report the failing case and step. | Exercise a local HTTP service, catch bad responses, mutations on refusal and transport failures, and document isolation and side effects. |
