# Attached models

Map a standalone model to an existing testable API. The mapping lives beside
the model or in its opening comments. Neither command edits application files. [Bindings](bindings.md) compares this
with the other ways to bind, and says what the code may look like.

## Try the bank example

Run from the repository root with the native CLI on PATH. Use a fresh output
directory. The source path in both formats and in `--to` is relative to the
model's directory. CLI input and output file arguments use the working directory.

```sh
mkdir -p target/attached
qedo attach examples/bank.qed --to ../crates/qedo-trace/tests/bank.rs \
  --reset set --observe balances -o target/attached/bank.attach.yaml
qedo bind examples/bank.qed --attach target/attached/bank.attach.yaml \
  -o target/attached/bank.rs
qedo tests --negative examples/bank.qed -o target/attached/tests.json
diff -u crates/qedo-trace/tests/generated/bank.rs target/attached/bank.rs
cargo test -p qedo-trace --test bank
```

The example compares the generated adapter with the one compiled by the Rust
bank suite. The suite exercises a correct bank, a faulty guard and incorrect
refusals. For your application, compile the generated adapter in the test
module and supply a fresh instance through the [native runner](bindings.md#adapters).
Generating an adapter alone does not execute tests or prove correctness.

## Keep the mapping with the model

Add `--inline` to the discovery command without `-o` and paste the printed
header before the model declaration. For example, the Bank header is

```qedo
# @qedo.attach
# model: Bank
# source: ../crates/qedo-trace/tests/bank.rs
# host: Bank
# reset: set
# observe: balances
# state: alice bob
# action.Teller.transfer: transfer
# @qedo.end
```

Run `qedo bind examples/bank.qed` to print the adapter. Regular model checks
ignore this header. The sidecar is the same block without the two markers or
comment prefixes. Choose one format. Providing both is an error. Existing
`qedo bind model.qed source.kt` uses source annotations independently.
Both commands print to stdout without `-o`. `qedo attach -o` never replaces a file,
because you may have edited the mapping. `qedo bind -o` replaces an adapter that it
wrote before, but no other file. See
[Build integration](bindings.md#keeping-an-adapter-up-to-date)
for checking in CI that an adapter is up to date.

## Mapping rules

* Use a flat YAML subset, one plain `key: value` per line. Use ASCII identifiers
  and forward slashes in paths. No nested keys, quoted values or expressions.
* Discovery defaults to the model name, `reset`, `observe`, and each action's
  final name (capitalized in Go). Override with `--host`, `--reset`, `--observe`
  and `--package`. For renamed actions, write the mapping directly, e.g.
  `action.Teller.transfer: pay`. List every variable in reset argument and
  snapshot order. Check this order before running tests.
* Discovery leaves out `reset` and `observe` if the type has no methods of those names, or
  several, if the parameters of `reset` do not have the names of the variables, or if `observe` returns nothing.
  The adapter then [reads the fields](bindings.md#state). To use a single method with other parameters, name it. Write
  `field.now: helping` for a field with another name, and `ignore: helped` for
  variables that tests should not compare. Proofs and checkpoints need both
  methods and every variable, and refuse `field` and `ignore`.
* Select one Rust trait or struct, Go interface or struct, or Java, Kotlin or TypeScript class
  or interface in a single file. Use `package` for Go's package or TypeScript's
  sibling module name, and optionally for JVM packages. `qedo bind` finds
  Go's package by itself, but `prove` and `instrument` need the line. With an
  attachment, `prove` and `instrument` do not take structs. For Java snapshot
  objects, list getters after the method, e.g. `observe: balances getFirst getSecond`.
* Discovery checks unique direct method names. Overloads, inherited methods
  and multi-file declarations require a simpler test-facing API. The compiler
  checks signatures and visibility. The test suite owns construction, dependency
  setup and cleanup. An API with
  [results that do not tell a refusal](bindings.md#refusals)
  may require a test fixture. See the [binding contract](bindings.md#three-ways-to-bind).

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
qedo prove examples/bank.qed --attach examples/attached/bank.attach.yaml \
  --impl Bank --action Teller.transfer
```

For an inline model header omit `--attach`. Choose the concrete implementation
in the mapped file with `--impl`. The host API and the implementation may be
different types. The caller is responsible for their relationship. This
mode resolves syntax in a single file and rejects `--compiler` and `--model`.
Use `--smt-out DIR` to inspect the obligations. A proof exits 0, a counterexample
exits 1 and unsupported input or solver failure exits 2.

Add `--lower` to [prove from compiler output](native-annotations.md#proofs-from-compiler-output)
instead, which accepts more code.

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
qedo instrument examples/bank.qed --attach examples/attached/bank.attach.yaml \
  --impl Bank --action Teller.transfer --actor-id teller -o target/trace/Bank.java
javac -d target/trace target/trace/Bank.java examples/attached/RunBank.java
java -cp target/trace RunBank 2>target/trace/bank.log
qedo verify examples/bank.qed target/trace/bank.log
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

## External HTTP services

**Use an isolated test instance with disposable data.** The `service`
command resets the service before each case and sends real action requests.
It leaves the last state in place. It requires no application source or
Qedo library. The API must already provide equivalent operations.

Run the [local example](../examples/attached/bank_service.py) in one terminal.

```sh
python3 examples/attached/bank_service.py 8080
```

In another terminal run the following command with curl on PATH.

```sh
qedo service examples/bank.qed --attach examples/attached/service.attach.yaml \
  --base-url http://127.0.0.1:8080
```

The bank passes six cases, including two refusals. Stop the example with
Ctrl+C. The [service mapping](../examples/attached/service.attach.yaml)
can also go inside a model's `# @qedo.attach` header. Choose a dedicated
service mapping in place of a source binding. The origin is supplied
explicitly on the command line. Use HTTP or HTTPS with no path or credentials.

| Mapping | Request | Required result |
| --- | --- | --- |
| `reset: /test/reset` | POST the initial state as a JSON object | HTTP 2xx. The body is ignored. |
| `action.Teller.transfer: /transfer` | POST `{"teller":1}` for teller 1, or `{}` for an action without an ID. Arguments are added by name: `{"teller":1,"amount":2}` | HTTP 2xx with `{"ok":true}` for success or `{"ok":false}` for refusal |
| `observe: /balances` | GET after each reset and action, including refusals | HTTP 2xx with a JSON object containing all mapped state values |

Write one `action.<qualified name>` entry per action. Paths start with
`/` and contain nonempty segments of letters, digits, underscores or
hyphens. State keys default to variable names. Optional `state.alice:
fromBalance` renames a field for both reset and observation. `id: teller`
renames the default request key `id`. `accepted: ok` renames the default
Boolean response key `accepted`. An action of a counted actor cannot have a
parameter with the same name as the key of the ID. Extra observation fields are ignored.
Qedo compares sets without regard to ordering and checks list elements in order.

The command uses deterministic ordinary actions and numeric IDs for counted
actors. It generates transition tests and refusal probes before sending any
request. Incomplete exploration or exceeding `--max` (default 100 cases)
stops the run. Each curl call has a 10-second timeout and a 1 MiB download
limit. Redirects are rejected. A failed request may already have changed
the service. Check the instance before retrying.

Exit 0 means every sampled path matched. Exit 1 identifies a conformance
mismatch, including mutation on refusal. Exit 2 indicates configuration,
generation, transport or response-format failure. Step 0 is reset. A run
stops at its first failure. The checks assume synchronous operations with
immediately observable state and no concurrent writers.

## Delivery tasks

Each phase ships in a separate PR. Run automated review, fix findings with
regression tests, rerun CI, merge into main and verify the resulting tree
before moving to the next phase.

| Phase | Tasks | Acceptance criteria |
| --- | --- | --- |
| 4. Static proofs | Load the mapping from either format, resolve the selected implementation, translate sequential model updates and compare guard and state effects using the existing SMT solver. | Prove a matching action, find wrong guards and writes, reject unsupported code and preserve input bytes. |
| 5. Runtime instrumentation | Locate successful commits in unannotated methods, write instrumented build copies, record post-state and actor identity, then verify the captured trace. | Run a real instrumented fixture, accept valid events, detect a faulty update and leave production files unchanged. |
| 6. External services | Map generated cases to HTTP operations, check responses and observed state, and report the failing case and step. | Exercise a local HTTP service, catch bad responses, mutations on refusal and transport failures, and document isolation and side effects. |
