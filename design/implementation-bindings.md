# Checking implementations against Qedo models

## Decision and scope

Use one opt-in source comment format and one generator in the Qedo CLI. Put the
comments on a test fixture or on the production interface. The model owns the
transition rules. It can be handwritten or extracted from the same source
file as the binding. The host compiler type-checks generated calls. The existing
runner drives a fresh implementation per path. This gives Java, Kotlin, Go,
Rust and TypeScript the same conformance checks without five compiler plugins.

[Rattle](https://github.com/anthropics/rattle/tree/main/rattle) generates proof
obligations about an intermediate representation and connects proofs to machine
code under specific assumptions. Qedo checks a finite transition system and
samples the implementation by replaying paths. A green suite means the bound
observations agreed on those paths. It cannot establish linearizability, absence
of hidden side effects, liveness, or correctness for every implementation history.

## Phase 1 — contract

    // @qedo.model Bank Bank
    // @qedo.state alice bob
    // @qedo.reset set
    // @qedo.observe balances
    // @qedo.action Teller.transfer transfer

The first line names the model and host type. Each action maps a
qualified model name to a host method. Omit the actor prefix for top-level
actions. The lines `state`, `reset` and `observe` name methods that set and return the
state. Without them the adapter [reads the fields](#state) of the type. The [parameters of the method](#arguments) take the arguments of the action
and the number of the actor's copy. A true result commits a step. False means refusal.
[Other results](#refusals) work too. If the model's name is not one word, write
`_` for the other characters: `// @qedo.model Lemonade_stand Stand`.

Use one binding per model. Proofs and checkpoints need the first four lines and every
variable, whatever a test can do without. Only standalone lines starting with the exact
comment prefix are directives. The string-only scanner requires keeping examples
out of multiline literals. Project discovery checks comment syntax. Names use ASCII identifiers. The scanner accepts no
host expressions. Constructors, dependencies and cleanup belong to test code.
Use a small typed facade for domain conversions or nonstandard signatures.

### Arguments

The names of the parameters decide which argument goes where, not their order. Upper
case and `_` make no difference, so `theCoins` in the code is `the_coins` in the model.
The generated adapter shows the result:

    // model:  actor Kid count 2:  action take(n: 1..2, big: bool)
    // code:   func (j *Jar) Take(ctx context.Context, big bool, kid int, n Cookies) bool
    accepted = a.target.Take(context.Background(), s.Arg("big").(bool), s.IntID(), Cookies(s.Arg("n").(float64)))

| Parameter of the method | What it takes |
| --- | --- |
| Called like a parameter of the action | that argument |
| Called like the actor (`kid`, `kidId`), or else `id` or `actor` | the number of the copy, from 1, if the actor is declared with `count`. For `actor Kid in Name`, with `type Name = ana \| ben`, it is the name of the copy, and `name` and `kidName` take it too. An optional parameter called `id`, `actor` or `name` takes it only if its type fits. |
| The only one left | the only argument left. If the actor has a number, that must have its place already. The adapter has a comment that says so. |
| The only one of a method for an action without parameters | the number of the copy. The adapter has a comment that says so. |
| `context.Context` in Go | `context.Background()`. This works for the methods of reset and observe too. |
| With a default, optional, or `...` | nothing, if no argument has its name |

If that leaves a parameter or an argument over, `qedo bind` stops and names it. Give both the
same name, or bind a small method that takes only the arguments of the action.
Methods of a Go interface without names for their parameters take the number of the copy
first, then the arguments in the order of the model. So do methods that the command
[does not find](#refusals) in the files, such as inherited ones. If there are two or more,
the adapter has a comment at the call: check it, because two numbers in the wrong order compile too.

A method does not have to take the number of the copy. The adapter then has a comment that
says so, and all copies call the method in the same way.

Whole numbers are converted to the declared type of number, such as `uint8` or a type made from it
in Go, `long` in Java, `bigint` in TypeScript and `usize` in Rust. The command stops if that type
cannot hold every value of the model, or if it is no number, such as a string or a list.

Names of the model, such as `ana` of `type Name = ana | ben`, go into parameters of these types:

| Language | Types for a name |
| --- | --- |
| Go | `string`, or a type made from it, such as `type Kid string` |
| Rust | `&str`, `String` |
| TypeScript | `string`, or a union such as `"ana" \| "ben"` that has every name of the model |
| Java, Kotlin | `String`, or an enum whose constants have the very names of the model. One of another package needs its package at the parameter, such as `people.Kid`. |

For an enum of Go or Rust, bind a small method that takes a string.

The method of reset takes every variable of the model, and nothing else that has no default.
If every variable has a parameter of its name, the names decide. Otherwise the parameters take the
variables in the order of the `state` line, which is needed then. Numbers are converted in the same way.

[`examples/wallet.qed`](../examples/wallet.qed) has methods with parameters in another order and of
other types in [Go](../libs/go/examples/wallet/wallet.go), [Rust](../crates/qedo-trace/wallet/wallet.rs),
[TypeScript](../web/qedo-trace/wallet/wallet.ts),
[Kotlin](../libs/jvm/examples/bank-kotlin/src/main/kotlin/wallet/Wallet.kt) and
[Java](../libs/jvm/examples/bank-kotlin/src/test/java/wallet/Pocket.java).

### State

After each step the test compares the variables of the model with the code. The adapter
needs no method for that. For a variable `now` it takes what the type has:

1. the field `now`
2. or else a field or a method without parameters called `getNow` or `isNow`, or a field whose name differs only in
   upper case and `_`, such as `Now` or `_now`. A public getter comes before private fields. If there
   are several, `qedo bind` stops and names them.
3. in Rust, or else a method `now(&self)`

In the other languages a method `now()` is not taken by itself: `open()` can say whether a door is open, or open it. If it only
returns the value, name it with `field`.

This works for the fields of structs and classes, properties of Kotlin and TypeScript
(also those with `get`), and parameters of constructors that declare one. In Go and
TypeScript private fields work too, except `#now`. In Java and Kotlin a private field needs a method. In Rust
a private field works if the adapter is in the same module or one below. The adapter does not use
methods that are bound to an action, private, static, asynchronous or generic, or that take `&mut self` in Rust.
Members that a type inherits are not found, and two variables cannot come from one member.

If a name differs, or the test should not look at a variable, say so:

    // @qedo.model Help_desk Desk
    // @qedo.field now helping
    // @qedo.ignore helped
    // @qedo.action join Join

`field` takes a variable and the very name of the field or method that holds it. `ignore` takes one or more variables.
Tests then cannot find mistakes in them, and the adapter has a comment that names them.
Checkpoints of `qedo instrument` still record every variable, and use neither line.
If nothing fits, `qedo bind` stops and names the variable.

The values can be of any kind that the [library of the language](../skills/qedo/references/conformance.md) can write as JSON:
numbers, true and false, lists, sets, maps, records, names, and nil or null for `none`. In Go the adapter
gives an empty list or map for nil, takes `map[int]struct{}` and `map[int]bool` for a set, and
calls `Load` on types of `sync/atomic`.

A method that returns the variables is still possible: `observe` names it, and `state` lists the
variables in the order in which it returns them. If the model has one variable, `state` is not needed. With `ignore`,
`state` and the method leave out the ignored variables. Annotations in the model have no `state`, so there `@ignore` works
only without a method that observes.

The binding needs no `reset` either if the model starts in one state. Each test
starts with a new object, and the test compares its state before the first step, so a wrong start fails.
A `reset` without parameters is called for its effect only. It can hide that a new object starts in
a wrong state. So [annotations in the model](native-annotations.md#discovery) and `qedo attach` find a method
by the name `reset` only if its parameters have the names of the variables, or no names, as an interface of Go allows. Otherwise name it. If the model has several initial states, the code must
take them: name a method with a parameter for each variable, all of them true or false,
whole numbers or names. `qedo bind` stops if a variable has several initial values and nothing sets it.

[`examples/desk.qed`](../examples/desk.qed) has actors with names, a list, a set and `none`, and types without methods for tests in
[Go](../libs/go/examples/desk/desk.go), [Rust](../crates/qedo-trace/desk/desk.rs),
[TypeScript](../web/qedo-trace/desk/desk.ts),
[Kotlin](../libs/jvm/examples/bank-kotlin/src/main/kotlin/desk/Desk.kt) and
[Java](../libs/jvm/examples/bank-kotlin/src/test/java/desk/Counter.java).

### Refusals

A generated test also takes steps that the model does not allow, and the code
must refuse those. `qedo bind` reads from the declaration of a method how it says no.
It looks for the type and its methods in one file: the one that you name, or the one
with the type that the annotations of the model lead to. In Go it reads every file of
the package, but with an attachment or `@bind` the methods must be in the file of the type. For a model in the [comments of several files](#phase-9--project-discovery-and-multi-file-contracts)
it reads all of those. In Rust, a type that is not declared there is taken for a trait, so put the
comments for a struct or enum in the file that declares it.

| Language | Result of the method | The code refused if |
| --- | --- | --- |
| All | true or false | it is false |
| Go | `error`, or other values and an `error` | the error is not nil |
| Go | other values and a `bool` | it is false |
| Go | `bool` and `error` | it is false. True with an error fails the test. |
| Rust | `Result<bool, _>` | it is not `Ok(true)` |
| Rust | another `Result` | it is `Err` |
| Rust | `Option` | it is `None` |
| Java, Kotlin, TypeScript | nothing, a number or a string | the method throws |
| Kotlin, TypeScript | not declared | it is false, or the method throws |

A method that returns nothing, a number or a string and does not throw does not say
whether it refused. Then only the state is compared: it must be as before. A value
beside the answer, such as the one in `Ok` or `Some`, is not compared either. The
adapter has a comment at each method with such a value, which names its type. Read
these comments: if such a type does say yes or no, bind a small method that returns true
or false.

These fail a test and never count as a refusal:

- an exception of a method that is declared to return true or false
- exceptions that show a mistake in Java and Kotlin: `NullPointerException`,
  `ClassCastException`, `IndexOutOfBoundsException`, `ArithmeticException`,
  `ArrayStoreException`, `NegativeArraySizeException`,
  `ConcurrentModificationException` and every `Error`. In Kotlin also
  `UninitializedPropertyAccessException` and `NoWhenBranchMatchedException`.
- `TypeError`, `ReferenceError` and `RangeError` in TypeScript
- a panic in Go or Rust
- null, and in TypeScript `undefined`, from a method in Java or TypeScript that is declared
  to return a number or a string
- a value other than true or false, such as a string or null, from a method in Kotlin or
  TypeScript without a declared result, or from one in TypeScript that is declared to
  return nothing

In TypeScript a method without a declared result can return `undefined` in one case and
true in another. The adapter takes `undefined` as "it does not say". Declare the result
as `boolean` so that the compiler finds the missing answer.

`qedo bind` stops with a message at other results, because it cannot tell which
values are refusals. Examples are an object of your own, two `bool` results in Go,
an `Option` in a `Result` in Rust, and `boolean | undefined` in TypeScript. Bind a
small method that returns true or false instead. The command also stops at methods
that are `async` in Rust or `suspend` in Kotlin.

The test stops if the method of reset throws, or if its last result in Go is an `error` or its
result in Rust a `Result`, and it fails.
In TypeScript the adapter waits for its promise.

With comments in the code, a type can have several methods of one name. The names, number and
types of the arguments decide which one is meant, the names first. One that takes the number of the copy comes before one that does not.
The command stops if several could take them and differ in their results or in what they take.
In TypeScript that includes one whose type the command cannot tell:
the compiler takes the first one that fits. In Java and Kotlin the command also stops if the
compiler could prefer another one than the names, such as one without a default.

With comments in the code, a method can also be missing in the files that the command reads, for
example an inherited one, or a function of TypeScript whose type is in another file. In Kotlin and TypeScript the
adapter then treats it as one without a declared result. In the other
languages it expects true or false from an action, and does not compile if the method returns
something else. If the method of reset is missing there, the adapter ignores an error that it returns,
and only the comparison of the first state can show that it failed.

[Annotations in the model](native-annotations.md) and [attachments](attached-models.md) need
exactly one method of the name, and the command stops otherwise.

[`examples/stand.qed`](../examples/stand.qed) has methods that say no in other ways than false in
[Go](../libs/go/examples/stand/stand.go), [Rust](../crates/qedo-trace/stand/stand.rs),
[TypeScript](../web/qedo-trace/stand/stand.ts),
[Kotlin](../libs/jvm/examples/bank-kotlin/src/main/kotlin/stand/Stand.kt) and
[Java](../libs/jvm/examples/bank-kotlin/src/test/java/stand/Booth.java).

## Phase 2 — compilation

    qedo bind examples/bank.qed path/to/Bank.kt -o GeneratedBank.kt

The extension selects the emitter. Bind the declarations against the compiled
model before writing output. Match every state variable that is not ignored and every action,
including permanently disabled actions. Reject missing, duplicate and extra
names. Resolve action identity by actor type and action name, then dispatch the
copy ID at runtime. The compiler of the target project checks method visibility,
arity and types. No reflection or changes to production bytecode are needed.

Models can have actions, and actors whose copies have numbers or names.
Variables that a method of reset takes, and parameters of actions, must be Boolean, names or integers, and
their ranges and the configured bounds for plain integers
must fit signed 32-bit values for portability.

`qedo bind` stops at a model that a test with one method call at a time cannot follow, and says why.

| In the model | What to do |
| --- | --- |
| A process, whose steps other actors can come between | Write what one method does as one action. To check the steps of real runs, [log them](../skills/qedo/references/conformance.md) and use `qedo verify`. |
| Messages, crashes and time | The same |
| A variable in an actor | Declare it at the top of the model, as a map if the actor has several copies |
| An argument, or a variable that a method of reset takes, with names of a type that a module declares | Declare the type in the model, and give it to the module using `with` |
| Copies or parameters that are tuples, records or other values | Use names or numbers, or write the adapter by hand |

A test that only compares a variable with names of a module expects them as the module has them, such as `L.ana`.

The existing handwritten Adapter API remains available.

### Host conventions

| Input | Generated type | Host conventions, and what a method of `observe` returns | Native entry point |
| --- | --- | --- | --- |
| Java | `JavaBankBinding` | Array, or getters listed after the snapshot method. The bank uses `balances getFirst getSecond` for Kotlin interop. | JUnit 5 `QedoTests.dynamicTests` |
| Kotlin | `KotlinBankBinding` | Scalar for one variable, destructurable snapshot for more. | JUnit 5 `QedoTests.dynamicTests` |
| Go | `BankBinding` | Interface, or a struct, which the adapter holds by pointer. Multiple return values in state order. Use a test file in the same package. | `qedo.ForEach` with `testing.T` |
| Rust | `BankBinding` | Boxed object-safe trait, or a struct, which the adapter holds directly. Single value or tuple. Observing takes `&self`. Use `i64` for integer state. Include the generated file in the test module. | `testing::run` in `#[test]` |
| TypeScript | `BankBinding` | Exported interface or class, tuple snapshot including for one element. Actions can return a promise. | `forEachTest` with Vitest |

The host name in the model directive replaces `Bank` in the generated name.
Add `// @qedo.package bank` for the TypeScript sibling module `./bank`. Go, Java
and Kotlin adapters use the package of the file that declares the type, unless
`// @qedo.package` names another. A type in Go, Kotlin, Rust or TypeScript cannot have type
parameters, except those with defaults. Rust uses the surrounding
module. The Rust test crate needs `serde_json` and `qedo-trace`. TypeScript imports the public types of `@qedo/trace`, and its function `arg` for
actions with parameters, so the package must also resolve when the tests run. The examples map this import
to the workspace source for testing before a package build.

### Build integration and diagnostics

Run the generator once per annotated file. Without `-o` it prints the adapter.
Keep generated files separate from the annotated input. Run `qedo bind` with
`-o` again after each change of the model. It replaces an empty file or an
adapter that it wrote before, and refuses to replace any other file. Run
generation before compiling tests, or check in the outputs and let CI find old
ones:

```sh
qedo bind jar.qed -o binding_test.go --check
```

With `--check` nothing is written. The command exits with 0 when the file is
up to date, 1 when it is missing or old, and 2 when it is not an adapter. Line
endings don't matter, but other changes do, so exclude adapters from your
formatter.

This repository checks in its adapters. The checker integration test invokes the
executable and compares every generated example file, normalizing platform line
endings.

The model parser reports model errors first. Malformed directives report their
source line. A mismatched action list reports both expected and bound names.
Binding errors stop generation before writing. A successful bind can still fail
host compilation, for example if an implementation renames a method. Compile
the generated code as part of the same CI job as the tests. The generator
doesn't inspect method bodies. Rename or wrap identifiers that are host keywords.
Use a single model with one constant assignment. The CLI uses the first model
for a sweep and prints a warning.

## Phase 3 — execution

    qedo tests --negative examples/bank.qed -o tests.json

Add `--bind FILE` to write the adapter too, and `-- COMMAND` to run the host's
tests afterwards, which must run every case. [One command from model to result](../skills/qedo/references/conformance.md#one-command-from-model-to-result)
describes both, and `--check` for CI.

Keep the ordinary positive path cover. Additionally take one shortest prefix
to each reachable model state and probe each disabled action copy on a fresh
instance, once for each set of arguments. Re-evaluate the action with the interpreter. Missing graph edges alone
are ambiguous under exploration limits. Only an empty outcome list means
disabled. A runtime error or a bound is never evidence of refusal. A probe
is the last step, with refuse=true and the source state as its expected state.
The generated adapter checks the boolean result and the runner compares the
snapshot even after a refusal. Probes are test attempts, never committed events.

Positive and negative cases share the test budget. Fail closed on incomplete
exploration or insufficient budget in negative mode. Default generation remains
compatible with ordinary adapters. Use negative mode only with refusal-aware
adapters. A legacy adapter may misinterpret a probe as an enabled action.

### Wire format and recording

The v1 test format gains two optional step fields. `args` holds the arguments of
an action with parameters by name, as in `"args":{"n":2}`. Steps of other actions
do not have it. An absent or false `refuse` keeps the ordinary success expectation. The final step of the first negative bank case is

```json
{"step":"transfer","actor":"Teller","id":1,"refuse":true,"state":{"alice":0,"bob":30}}
```

The dispatch code maps the actor name and action to a method. The runner
observes state after reset and each successful check. A returned false on a
positive step fails immediately. A returned true on a negative step fails even
if the snapshot is unchanged. Returning false on a negative step leads to the
ordinary state comparison. Recorded runs omit refusal attempts, so the remaining
events can be passed to `qedo verify`. The type of each state value continues
to come from the test document.

The default positive cover is transitions. Changing `--cover` changes the
positive paths only. Negative generation checks each action copy with each set of
arguments in each explored state, independent of the positive cover. The total budget defaults to 1,000
cases. Generation costs an extra interpreter call per state, action copy and set of arguments,
plus replay and serialization of each refusal prefix. For large models this can
dominate test size. Reduce the model or increase `--max` explicitly. The command
rejects multiple outcomes and unsupported unit kinds. Run `qedo check`
separately to evaluate the model's own properties.

### Reproducing the bank suite

From the repository root, with the native toolchains and web dependencies installed,

```sh
cargo build -p qedo-checker
export QEDO="$PWD/target/debug/qedo"
"$QEDO" check examples/bank.qed
sh examples/bind-bank.sh
cargo test -p qedo-checker --test bindings --test contracts
cargo test -p qedo-trace --test bank
(cd libs/go && go test -count=1 ./...)
(cd libs/jvm && gradle check --rerun-tasks)
(cd web && npm run typecheck -w qedo-trace && npm test -w qedo-trace)
```

The Go, JVM and TypeScript examples skip CLI-dependent tests without `QEDO`.
Use an absolute path so it survives the working directory changes. Rust's bank
test calls the checker library directly. Keep model and adapter generation on
the same revision. The current wire format does not fingerprint the source.

## Phase 4 — automatic trace instrumentation

The application supplies a tracer and marks each successful commit. The CLI
generates a synchronous event at that point. Calls made outside the test adapter
are covered, including concurrent calls. Test replay and application tracing can
use separate sinks. Avoid recording the runner's observations into the same run
as the application events, which would double-count transitions.

### Placing the marker

Put one standalone marker after all writes in each successful branch, before
releasing the lock or yielding. Place it after the last operation that can fail.
A marker does not fit a step that ends with the commit of a database transaction:
[write that event by hand](../skills/qedo/references/conformance.md#when-to-log).
If the step sends a message, the same section says where the event goes.
For a failed guard, return before the marker. A scheduling
point between the writes and the event can record a different thread's state.
It can also swap the numbers of two events, since the tracer numbers an event when
it is emitted. A correct run may then fail and a step taken too early may pass.
A wrapper observing the object after return would have the same problem.

```kotlin
@Synchronized override fun transfer(teller: Int): Boolean {
    if (alice < 10) return false
    alice -= 10
    bob += 10
    // @qedo.commit Teller.transfer tracer teller
    return true
}
```

The marker contains the qualified model action, tracer path, actor ID path
for counted actors, and optional mappings from model variables to field paths.
Top-level and single-actor actions omit the ID. All model variables are included.
Unmapped variables resolve to the same name in scope. Field paths can refer to
locals or dotted identifiers, including Rust tuple positions. Bind calculations
to locals before the marker. Use side-effect-free fields and ensure that the
sink never re-enters the same critical section.

| Language | Marker after the writes |
| --- | --- |
| Java and Kotlin | `// @qedo.commit Teller.transfer tracer teller` |
| Go | `// @qedo.commit Teller.transfer b.Tracer teller alice=b.alice bob=b.bob` |
| Rust | `// @qedo.commit Teller.transfer self.tracer teller alice=b.0 bob=b.1` |
| TypeScript | `// @qedo.commit Teller.transfer this.tracer teller alice=this.alice bob=this.bob` |

Instrumentation works independently of the test binding declarations. The
compiled model supplies the action names, actor cardinality and state names.
The CLI rejects unknown actions, missing IDs, duplicate or unknown mappings,
and unsupported path syntax. The host compiler resolves the fields. A marker
is a source directive, so keep it out of strings and example comments. The
generator cannot establish that all success paths reach a marker exactly once,
that the marker is protected, or that a field represents the intended variable.

### Regeneration and CI

```sh
src=crates/qedo-trace/examples/bank.rs
"$QEDO" instrument examples/bank.qed "$src"          # preview on stdout
"$QEDO" instrument examples/bank.qed "$src" --write
"$QEDO" instrument examples/bank.qed "$src" --check
cargo run -q -p qedo-trace --example bank > bank.log
"$QEDO" verify examples/bank.qed bank.log
```

The generated statement immediately follows its marker and ends in
`// qedo:generated`. Rust chains also start with `// qedo:begin`. Reserve
these tags for Qedo. Edit the directive and regenerate. When removing a marker,
remove its generated statement too. The CLI rejects orphan tags. Preview and
check leave the input untouched. Check returns 0 when current, 1 when stale,
and 2 for errors. Write validates the entire file first and replaces a changed
regular file via a sibling temporary file. Run it before compilation. The bank
script refreshes the six source files including the Rust executable. The
checker tests run the read-only freshness check on all six.

### Evidence from concurrent calls

Use a shared tracer per execution, configured with a run ID if logs mix runs.
The tracer assigns sequence numbers. The event carries the action, actor copy
and complete post-state. Logging adds no lock around the action and no async
wait. The sink runs on the caller's path and can affect timing and latency.

The schedule explorer tries serial and overlapping calls. In an overlapping
execution both racy tellers can read the same initial balances. Each commits a
transfer based on that snapshot. The following state sequence exposes the bug.

| Step | Model (Alice, Bob) | Locked bank | Racy bank |
| --- | --- | --- | --- |
| Initial | 30, 0 | 30, 0 | 30, 0 |
| First commit | 20, 10 | 20, 10 | 20, 10 |
| Second commit | 10, 20 | 10, 20 | 20, 10 |

The sum stays 30 even in the broken implementation. Trace conformance catches
the missing transfer by comparing the second commit with its required successor.
Both implementations must log two events for every two-call schedule.
Only executed paths are checked. Unrecorded behavior and untested schedules
remain outside this guarantee.

## Phase 5 — inline contracts

The five bank examples now use the same declarative comments. The checker's
[contract tests](../crates/qedo-checker/tests/contracts.rs) keep the
[handwritten bank](../examples/bank.qed) as an independent reference.
Extracting an annotated file produces ordinary Qedo source that can be
reviewed, checked, visualized and used with existing trace tooling.

```go
// @qedo.package bank
// @qedo.model Bank Bank
// @qedo.var alice: 0..30 = 30
// @qedo.var bob: 0..30 = 0
// @qedo.actor Teller count 2
// @qedo.state alice bob
// @qedo.reset Set
// @qedo.observe Balances
// @qedo.action Teller.transfer Transfer
// @qedo.enabled alice >= 10
// @qedo.ensures alice == old(alice) - 10
// @qedo.ensures bob == old(bob) + 10
// @qedo.done alice < 10
// @qedo.invariant "money is conserved": alice + bob == 30
// @qedo.possible "Bob can get everything": bob == 30
```

### Using a contract

```sh
src=libs/go/examples/bank/bank.go
"$QEDO" extract "$src" -o target/bank.qed
"$QEDO" check "$src"
"$QEDO" tests --negative "$src" -o target/bank-tests.json
"$QEDO" verify "$src" bank.log
"$QEDO" bind "$src" -o libs/go/examples/bank/binding_test.go
"$QEDO" instrument "$src" --check
```

Omit `-o` to print the extracted model. The CLI accepts Java, Kotlin, Go,
Rust and TypeScript source extensions in the model position. With one host
file, `bind` and `instrument` use it for both inputs. With two files the
first supplies the model and the second supplies the binding or commit sites.
An explicit external model takes precedence. The library entry point is
`qedo_checker::conform::contracts::extract(source)`.

### Semantics and validation

* `model Name [HostType]` starts a named section. The host type and the
  method on `action` are optional for extraction and required for adapter
  generation. The binding-only directives `package`, `state`, `reset` and
  `observe` describe how to call and inspect code. They contribute no behavior
  to the model. The `commit` markers still specify where to log it.
* Declare `var` entries before use. Each is a Boolean or inclusive finite
  integer range with a literal initial value. The bounds must fit signed 32-bit
  values. Declare actors before their actions. An actor is single by default
  or has a positive `count`. Unqualified actions belong to the top level.
* Each `action` starts a group. Give it one Boolean `enabled` guard. Write
  `enabled true` for an unconditional action. Each `ensures` defines exactly
  one post-state variable by equality. Define each variable once or explicitly
  preserve it with `unchanged x y`. Missing, duplicate or conflicting effects
  are errors. The group continues until the next action or end of file.
* In a post-state expression write `old(x)` to read the value at entry.
  Bare variable reads on the right are ambiguous and rejected. The generator
  computes **all** right-hand sides in fresh local variables before assigning
  any state. Thus `x == old(y)` and `y == old(x)` swap their values even
  though Qedo executes statements sequentially. Locals introduce no extra
  model transitions. A regression test covers swapping, conditional updates,
  Boolean state and collisions with temporary names.
* Guards, `done`, `invariant` and `possible` read the current state directly.
  The last two require distinct quoted labels and emit `always` and
  `possible` expectations. The optional `done` predicate specifies normal
  termination for deadlock checks.
* Expressions use Qedo syntax and its parser. Supported operations include
  arithmetic, comparisons, Boolean connectives and conditional expressions.
  Contract validation checks types and resolves names. The generated source
  must parse and compile before extraction succeeds. Directive errors identify
  the host line. Qedo compiler errors refer to the generated model.
* Arithmetic uses Qedo's integer semantics. Run `check` to detect errors
  in reachable states, including assignments outside the declared range.
  Do not assume the host's integer overflow, division or rounding behavior
  matches the model. No host expressions are evaluated during extraction.

The extractor reads explicit contracts. It does not infer guards from method
bodies, solve arbitrary postconditions or prove equivalence to code. The bank
tests compare model text across languages and compare check reports and all
generated positive and negative paths with the independent reference. Native
tests additionally check the implementations against their own extracted
models. Retain independent properties and negative examples to catch a
specification and implementation that share a mistake.

## Phase 6 — controlled concurrency exploration

In [Go](../libs/go/README.md#finding-a-race),
[Rust](../crates/qedo-trace/README.md#finding-a-race),
[Java and Kotlin](../libs/jvm/README.md#finding-a-race), and
[TypeScript](../web/qedo-trace/README.md#finding-a-race), `Explore` does all of
this in one call: it tries the orders, checks every run and counts the events.
The parts below run a single order, or orders that you choose yourself.

Use the same implementation for ordinary tests and controlled execution.
An annotated **yield** marks where the scheduler may suspend a call. A
**commit** records what actually happened. Put yields outside critical sections.
Holding a mutex across a checkpoint can block another actor that needs the
mutex, which appears as a timeout.

```go
// @qedo.yield b.Tracer teller
```

Run `qedo instrument` to generate a checkpoint using the given tracer and
actor ID. An ordinary tracer returns immediately in Go, Rust and the JVM. In
TypeScript the generated await yields a microtask. Replay supplies a special
tracer that hands control back to the scheduler. The scheduler selects which
actor continues. The checkpoint contains no target order, timing or assertion
about the other actor. No requirement to wait for all readers is encoded.

### Generating and running schedules

```sh
src=libs/go/examples/bank/bank.go
"$QEDO" schedules "$src" --action Teller.transfer
"$QEDO" schedules "$src" --action Teller.transfer --replay 1,2,1,2
"$QEDO" schedules "$src" --action Teller.transfer --points 5 --sample 40 --seed 71
cargo test -p qedo-trace --test bank explore_and_replay -- --nocapture
```

The CLI emits one comma-separated replay token per line. It does not load or
run host code. Feed the output into the native replay helper and verify the
resulting JSON lines. The command with `--replay` validates and emits one token
for rerunning an individual order. The Rust API exposes the same planner as
`qedo_checker::conform::schedules::plans`.

The current workload invokes one action once on each numbered copy of a single
actor type. The model supplies the copy count. `--points N` is the number of
checkpoints each invocation reaches, default one. Each token contains N+1
occurrences of each actor ID. Every occurrence grants a segment up to the next
checkpoint or return. With no checkpoints the only choices are serial orders.
The planner limits a schedule to 256 segments. Exhaustive mode enumerates
distinct multiset permutations in lexicographic order. It returns an error
without emitting partial results if it would exceed `--max` (default 1,000).
`--sample N --seed S` uses Qedo's reproducible random generator to shuffle
the segments N times and omit duplicate orders. The sample count is a draw
budget, limited by `--max`. Sampling can miss bugs.

### Executing a token

The native helper calls a factory with a new tracer. Return an action bound to
one shared target. Each replay constructs a fresh instance from the initial
state. The runner expects a successful Boolean result from each invocation.
Keep disabled-action testing in the sequential negative suite.

| Language | Replay call for one token |
| --- | --- |
| Java | `Schedule.replay(token, t -> new JavaBank(t)::transfer)` |
| Kotlin | `Schedule.replay(token) { t -> java.util.function.IntPredicate(LockedBank(t)::transfer) }` |
| Go | `qedo.Replay(token, func(t *qedo.Tracer) func(int) bool { return NewLocked(t).Transfer })` |
| Rust | `schedule::replay(token, \|t\| { let b = locked(t); move \|id\| b.transfer(id) })` |
| TypeScript | `await replay(token, t => { const b = new SafeBank(t); return id => b.transfer(id); })` |

Go uses goroutines, the JVM and Rust use threads, and TypeScript uses suspended
promises. The controller releases only one segment at a time. It checks the
actor identity and whether the segment yielded or finished. Unexpected
completion, refusal, exceptions or mismatched checkpoints fail the replay. A
ten-second per-segment timeout detects a stalled worker when the controller can
still run. This cannot preempt arbitrary blocking host code, including synchronous
JavaScript loops. Run unbounded workloads with an outer process timeout.

Each commit carries the token as its run name, so a verifier diagnostic identifies
the order to replay. Verify the event count as well as conformance because an
incomplete trace can be a valid prefix. Keep repeated runs of one token in
separate logs. Deterministic replay assumes all relevant interactions occur at
the controlled boundaries and other inputs are stable.

### Bank result

Both implementations have one ledger checkpoint. The locked implementation
reads and commits in one protected segment after the ledger. The racy one reads
before the ledger and commits afterwards. All six tokens are generated from the
same bounds and exercised on fresh instances of both implementations.

| Orders | Locked | Racy |
| --- | --- | --- |
| `1,1,2,2`, `2,2,1,1` | Conforms | Conforms |
| `1,2,1,2`, `1,2,2,1`, `2,1,1,2`, `2,1,2,1` | Conforms | Lost update on the second commit |

The tests choose a failing token from the results and require an identical
replayed event log. Coverage is exhaustive for these cooperative boundaries.
Operations inside a segment, other workloads, hardware memory reorderings and
uncontrolled background threads remain outside the search.

## Phase 7 — static implementation proofs

Use the native CLI with Z3 (default) or cvc5 on `PATH`. Both check the same
SMT-LIB queries. The command reads the annotated source without executing the
bank or generating schedules. Run the normal host build and tests as well.
They check types, dispatch and integration assumptions that the solver cannot see.

```sh
src=libs/go/examples/bank/bank.go
"$QEDO" prove "$src" --impl Locked --action Teller.transfer
"$QEDO" prove "$src" --impl Strict --action Teller.transfer --solver cvc5
"$QEDO" prove "$src" --impl Racy --action Teller.transfer --smt-out target/go-racy
z3 target/go-racy/interference-initial.smt2
```

The last two Qedo commands should exit with 1. Use a fresh output directory.
Qedo creates one standalone file per obligation before invoking the solver
and refuses to overwrite existing files. Each contains the assumptions, scope
and a search for a violation. Run them in the order shown by the CLI.
A satisfying result for a peer query only has meaning after the sequential
queries pass. The CLI requests concrete values for the first violation.

| Source | Proved within scope | Early refusal | Lost update |
| --- | --- | --- | --- |
| [bank.rs](../crates/qedo-trace/tests/bank.rs) | Locked | Strict | Racy |
| [bank.go](../libs/go/examples/bank/bank.go) | Locked | Strict | Racy |
| [bank.ts](../web/qedo-trace/examples/bank.ts) | SafeBank | StrictBank | RacyBank |
| [Bank.kt](../libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/Bank.kt) | LockedBank | StrictBank | RacyBank |
| [JavaBankTest.java](../libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaBankTest.java) | JavaBank | StrictJavaBank | RacyJavaBank |

### Translation and trust boundary

The model side reuses the phase 5 extractor and Qedo type checker. It lowers
bounded integers, comparisons, Boolean connectives, addition and subtraction
from the contract AST into quantifier-free linear integer arithmetic. The
generated temporaries make every right-hand side read the pre-state. Ranges
and `always` invariants define the domain. This includes valid states even
when no execution reaches them. Check `possible`, completion and reachability
separately with `qedo check`.

The implementation side parses the host source with the corresponding
Tree-sitter grammar. It selects the requested type and bound method and matches
whole statements against a narrow grammar. The values of guard thresholds,
operators and update constants come from the method. The proof recognizes
the two-field bank pattern with one checkpoint, a comparison of the first
field against a decimal constant, an immediate false return on rejection,
a constant addition or subtraction per field, the generated commit and a
Boolean result. It also recognizes the examples' snapshot forms, tuple writes
and early refusal wrappers. Local names and statement shapes must match the
supported forms in the linked examples. Extra calls, loops, ambiguous methods,
different locking patterns and unsupported expressions can prevent translation.

| Language | Commit segment | Earlier reads recognized |
| --- | --- | --- |
| Java | synchronized on this | observed pair getters |
| Kotlin | synchronized on this | destructured pair |
| Go | mutex with deferred unlock | locked pair read |
| Rust | mutex guard held through return | observed tuple |
| TypeScript | synchronous code following await | array destructuring |

Trust the host compiler, source selection, state-to-field mapping, distinct
plain integer fields, observation order and helpers. Assume standard lock
semantics, exact integer operations, no reentrancy or state changes from
tracing, and normal completion. Portable state bounds and literals fit signed
32 bits. The one arithmetic operation per write must produce an in-range
result for the proof to pass. The checker does not model wrapping, exceptions,
custom accessors, build-time source transformations or weak memory. It proves
a property of the translated source under those assumptions. It does not
certify compiled binaries or general linearizability.

### Queries and counterexamples

1. Check that the initial state satisfies the domain. This prevents an
   inconsistent invariant from making every subsequent check vacuous.
2. Search the domain for disagreement between the method guard and the
   action guard. Rejection must precede all writes. A wrapper that refuses
   an enabled call is enough to refute it. Phase 11 follows supported
   delegates in project mode. An unchecked delegate prevents a proof.
3. Search enabled states for a refusal after writing, a different post-state,
   a range violation or an invariant violation.
4. For an actor with at least two copies, pause one invocation at the
   checkpoint and let a peer successfully perform the same action. Compare
   the resumed guard and updates with the model at the peer's post-state.
   Preserve any values captured before the checkpoint. For snapshot methods
   try the initial state first to give a directly replayable example, then
   check the entire domain. This covers one intervening successful call.
   Other actions, more peers and interleavings within segments remain outside
   the proof.

All five strict methods refuse at (10, 20). All five racy methods can read
(30, 0), let a peer commit (20, 10), then write (20, 10) again. Two successful
transfers require (10, 20). The total stays 30, so conservation alone would
miss the bug. Phase 6 can reproduce the same failure on the real runtime.

| Result | Exit | Meaning |
| --- | --- | --- |
| PROVED | 0 | Every required violation query was unsatisfiable |
| COUNTEREXAMPLE | 1 | A solver found a satisfying assignment |
| UNSUPPORTED | 2 | Incomplete translation or unchecked delegate |
| UNKNOWN, TIMEOUT | 2 | Inconclusive solver response or solver time limit |
| ERROR | 2 | Solver, protocol or output failure |

`--timeout-ms` sets the solver budget per query (default 5000).
`cargo test -p qedo-checker --test proof -- --nocapture` checks translation
and runs the matrix for each installed solver. CI installs Z3. Tests also
mutate the guard, credit amount and return value while keeping the contract
fixed, and require unsupported statements to fail closed.

## Phase 8 — source-linked replay and diagnostics

The native CLI writes an optional, self-contained Studio report. Start from an
inline host file and choose a fresh file name for each report. A proof
counterexample or a nonconforming log still gives exit 1.

```sh
src=libs/go/examples/bank/bank.go
"$QEDO" prove "$src" --impl Racy --action Teller.transfer --studio lost.json
"$QEDO" prove "$src" --impl Strict --action Teller.transfer --studio guard.json
"$QEDO" verify "$src" run.log --impl Racy --studio observed.json
```

Serve `web/studio` locally and open [the replay viewer](../web/studio/replay.html).
Choose a report, select a run and move the step slider. Click a source
location to compare the host statement with the Qedo declaration, guard or update.

### What the links mean

* The contract reader scopes `enabled`, `ensures` and `unchanged` to the
  action key. Host statement ranges come from Tree-sitter nodes in the
  requested implementation. Yield and commit markers are restricted to that
  method. The same source can contain a correct and two buggy implementations.
* Proof diagnostics print `file:line:column`, role and source excerpt on
  standard error. The strict guard links to the rejection and the enabled
  clause. The lost update links the captured values, checkpoint, intervening
  commit and stale assignments. For a wrong credit, the first differing
  field selects the relevant assignment and postcondition. Parallel tuple
  updates share one source range.
* Proof frames describe symbolic states. The expected state is a comparison
  point. It is never counted as an extra commit. The inspector compares it
  with the actual state and labels model validation separately from the
  implementation result.
* Log frames preserve the checked observations in run order, including the
  deviating event that cannot appear in the model's valid prefix. They show
  only emitted values. Gaps do not invent observed events. The user-supplied
  implementation selects locations and does not establish log provenance.
  Without `--impl`, or when phase 7 cannot translate a method, log reports
  link to contract directives only. A failed observation identifies candidate
  statements. It cannot identify the responsible instruction on its own.

### Snapshot and portability

The separate `qedo-studio/1` JSON document contains the original host file,
extracted model, implementation name, action-indexed ranges and ordered runs.
It leaves the existing `verify --json` output unchanged. Host ranges are
half-open, with one-based lines and Unicode scalar columns. Studio validates
the ranges, handles CRLF and renders excerpts as text. The report contains
the **entire host source** and observed values. Review it before sharing.
Studio reads it locally and runs the model checker. It does not execute the
host source or rerun the external solver.

### Reproduce the five-language bank check

Use a fresh absolute directory. The native tests optionally write the first
discovered lost update per language. Each log file is created exclusively.
Use the toolchains and CLI described above and a built Studio with Chrome.

```sh
export QEDO="$PWD/target/debug/qedo"
export QEDO_REPLAY_DIR="$(mktemp -d)"
cargo test -p qedo-trace --test bank explore_and_replay_lost_update
(cd libs/go && go test -count=1 ./examples/bank)
(cd libs/jvm && gradle --rerun-tasks :examples:bank-kotlin:test)
(cd web/qedo-trace && ../node_modules/.bin/vitest run examples/bank.test.ts)
sh web/studio/bank-reports.sh
python3 -m http.server 8000 --bind 127.0.0.1 --directory web/studio
```

Open `http://127.0.0.1:8000/replay.html` to inspect the 20 reports. For each
language the script produces a proof, a strict guard counterexample,
a lost-update counterexample and a deviating log.

## Phase 9 — project discovery and multi-file contracts

A model belongs to one host language. Its entry file contains one
`// @qedo.model Name HostType`. Other source files join it with one
`// @qedo.part Name` each. The host type can be omitted for model-only
projects. Each file contributes declarations in its own language's line
comments. The example uses an entry file and a state file.

```go
// bank.go
// @qedo.model Bank Bank
// @qedo.include state.go
// @qedo.action Teller.transfer Transfer
// @qedo.enabled alice >= 10
// @qedo.ensures alice == old(alice) - 10
// @qedo.ensures bob == old(bob) + 10
```

```go
// state.go
// @qedo.part Bank
// @qedo.var alice: 0..30 = 30
// @qedo.var bob: 0..30 = 0
// @qedo.actor Teller count 2
const initialAlice = 30
```

### Entry points

* A directory recursively discovers Java, Kotlin, Go, Rust and TypeScript
  sources. Select one root with `--model Name` when several names exist.
  Narrow the directory when two roots share a name, as in the JVM examples.
  Every matching part is included exactly once. The walk skips symbolic links
  and directories named `.git`, `.gradle`, `.idea`, `vendor`, `node_modules`,
  `target`, `build`, `dist` or `out`. No build system or classpath is needed.
* An entry file loads only the parts listed in `@qedo.include`. A listed file
  is required in both modes. Paths are relative to the entry, without spaces,
  absolute paths, symlinks or parent traversal. Only a root can include files.
  List all required parts to keep single-file and directory commands equivalent.
* Use `qedo_checker::conform::project::load` from native Rust code. It returns
  the ordered input paths, original entry source, binding directives and
  type-checked Qedo text. The string-only `contracts::extract` has no
  filesystem context and continues to handle self-contained contracts.

```sh
p=libs/go/examples/bank
"$QEDO" extract "$p" --model Bank
"$QEDO" check "$p" --model Bank
"$QEDO" tests "$p" --model Bank --negative
"$QEDO" bind "$p" --model Bank
"$QEDO" instrument "$p" "$p/bank.go" --model Bank --check
"$QEDO" schedules "$p" --model Bank --action Teller.transfer
"$QEDO" prove "$p" --model Bank --impl Locked --action Teller.transfer
"$QEDO" verify "$p" run.log --model Bank --impl Racy --studio observed.json
```

### Resolution and boundaries

Each candidate containing a marker is parsed independently with the existing
Tree-sitter grammar. Only standalone line comments count. This excludes sample
directives inside multiline strings or block comments. Tree-sitter supplies
syntax and locations. Qedo links fragments by explicit model name, orders the
root first and parts by path, then resolves all variables and actors before
checking expressions. Keep an action and its guard and effects in one file.
Duplicate or missing declarations, conflicting effects and incomplete frames
are errors. Directive and frame diagnostics retain the original file and line.

The implementation follows the same separation as Autoreview's language
dispatch and whole-repository index. Its heuristic symbol matches are unsuitable
as verification evidence. Phase 10 adds compiler-backed selection and cross-file Studio navigation.

### Bank projects

| Language | Entry | State and actor |
| --- | --- | --- |
| Rust | [bank.rs](../crates/qedo-trace/tests/bank.rs) | [bank/state.rs](../crates/qedo-trace/tests/bank/state.rs) |
| Go | [bank.go](../libs/go/examples/bank/bank.go) | [state.go](../libs/go/examples/bank/state.go) |
| TypeScript | [bank.ts](../web/qedo-trace/examples/bank.ts) | [bank-state.ts](../web/qedo-trace/examples/bank-state.ts) |
| Kotlin | [Bank.kt](../libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/Bank.kt) | [BankState.kt](../libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/BankState.kt) |
| Java | [JavaBankTest.java](../libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaBankTest.java) | [BankState.java](../libs/jvm/examples/bank-kotlin/src/test/java/bank/BankState.java) |

The native implementations use their state file's initial-balance constant.
The inline declaration still gives the expected value explicitly. Run
`cargo test -p qedo-checker --test contracts` to compare assembly by file
and directory against the handwritten bank, generated tests and schedules.

## Phase 10 — compiler-backed implementation resolution

The contract, state declarations and concrete method can live in three
different files. Each bank now keeps the safe and strict implementations
beside the contract and puts the racy implementation in a second part.
Start with the model entry or its directory. Include each implementation
part in the project as described in phase 9.

| Language | Compiler selection | Separate implementation |
| --- | --- | --- |
| Java | javac analyzes package siblings with annotation processing disabled. Check subtype, override and signature. | [RacyJavaBank.java](../libs/jvm/examples/bank-kotlin/src/test/java/bank/RacyJavaBank.java) |
| Kotlin | Standalone Kotlin Analysis API loads the source directory, SDK and dependencies. Check overridden callable IDs and parameter and result types. | [RacyBank.kt](../libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/RacyBank.kt) |
| Go | go/packages loads the active non-test package with syntax. go/types checks the pointer method set against the interface and finds the direct method. | [racy.go](../libs/go/examples/bank/racy.go) |
| Rust | Cargo invokes rustc on the integration test. Match a typed MIR method header and source impl location, then check the declared trait in the source. | [bank/racy.rs](../crates/qedo-trace/tests/bank/racy.rs) |
| TypeScript | The TypeScript compiler reads the nearest tsconfig, checks structural assignability to the entry interface and resolves a declared method. | [racy-bank.ts](../web/qedo-trace/examples/racy-bank.ts) |

### Running the compiler path

Use a trusted checkout. Project toolchains may execute build scripts.
From the workspace root with the native dependencies installed, prepare
the helpers for the languages you use. The TypeScript helper pins a JS
compiler API independently of the web workspace's CLI.

```sh
cargo build -p qedo-checker
export QEDO="$PWD/target/debug/qedo"
export QEDO_SYMBOLS_HOME="$PWD/tools/symbols"
(cd tools/symbols/go && go build -o symbols .)
(cd tools/symbols/typescript && npm ci --ignore-scripts)
gradle -p tools/symbols/kotlin installSymbols
(cd libs/jvm && gradle :examples:bank-kotlin:qedoClasspaths)

src=libs/go/examples/bank/bank.go
"$QEDO" resolve "$src" --impl Racy --action Teller.transfer
"$QEDO" instrument "$src" --impl Racy --action Teller.transfer --check
"$QEDO" instrument "$src" --impl Racy --action Teller.transfer --write
"$QEDO" prove "$src" --compiler --impl Racy --action Teller.transfer --studio lost.json
```

The last command should exit 1 with an interference counterexample. The
first teller moves 10 from Alice to Bob. A second stale write leaves the
balances at (20, 10) when the contract requires (10, 20). The strict bank
refuses at exactly 10. The locked bank passes the supported obligations.

### Resolution and editing rules

1. Resolve the model and action binding to a contract type and host method.
   Request compiler declarations for the configured source set. Require
   one matching implementation name. Missing helpers, missing symbols,
   ambiguous results and implementation files outside the project fail.
2. Recheck snapshots after compiler execution. Join the reported path and
   declaration line to the receiver, method and byte range in the parsed
   file. Rust reports the enclosing impl line. Compiler selection never
   silently falls back to source matching.
3. Targeted instrumentation requires a matching commit marker. Validate
   comment nodes and refresh the selected method's checkpoint and event
   statements. With no write flag the CLI prints the complete target file.
   Check mode exits 1 on drift. Write mode rechecks the input before
   replacing that file. Marker placement remains the developer's choice.
4. Compiler-backed proof lowers the selected declaration into the existing
   proof subset. Source-only proof and log navigation use unique syntax
   matches within the project. A Studio report embeds the entry and the
   ordered parts. Each span indexes its own snapshot, with zero for the
   entry and for older reports lacking a file index. Treat reports as
   copies of all included source files.

### Scope and regression tests

The initial signature is a counted actor ID and a Boolean result, including
an awaited TypeScript result. Use simple implementation names, direct
methods and an already type-checkable source set. Java and Kotlin default
to the bank's test and main classpaths respectively. Set
`QEDO_JVM_CLASSPATH` for another module. Rust defaults to a test named
after the entry stem, overridable with `QEDO_RUST_TEST`. Its textual MIR
adapter is compiler-version sensitive and requires a visible trait impl
and an `&self, u32` method returning `bool`. It does not resolve arbitrary
aliases or macro-generated methods. Phase 11 builds on this selection to check supported direct calls.

Run `sh tools/symbols/check-bank.sh` to remove each generated checkpoint
in a temporary copy, require stale detection, regenerate via the compiler
and compare both files byte for byte. Run the phase 8 collection commands
with `export QEDO_COMPILER=1` to check five safe proofs, ten negative
proofs and five native logs. The browser test follows links between
implementation and contract files in the resulting 20 reports.

## Phase 11 — interprocedural proofs across files

Phase 11 introduced direct calls. Phase 12 below extends these calls to nested helpers.
Each bank keeps synchronization, checkpoints and event emission in the transfer
method. Both the safe and racy methods call the same debit and credit functions
in a fourth file. The strict implementation first checks its own guard and
then calls the safe transfer. This gives three independent ways to break the
contract through an incorrect guard, incorrect arithmetic or stale arguments.

| Language | Helper source | Direct call supported here |
| --- | --- | --- |
| Rust | [math.rs](../crates/qedo-trace/tests/bank/math.rs) | An explicit crate module with a path attribute |
| Go | [math.go](../libs/go/examples/bank/math.go) | A function in the same package |
| TypeScript | [bank-math.ts](../web/qedo-trace/examples/bank-math.ts) | A namespace import from a sibling file |
| Kotlin | [TransferMath.kt](../libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/TransferMath.kt) | A member of an internal object |
| Java | [TransferMath.java](../libs/jvm/examples/bank-kotlin/src/test/java/bank/TransferMath.java) | A static method on a final class |

### Proof construction

1. Select the transfer implementation as in phase 10. With `--compiler` the
   native backend resolves the entry method. The proof layer follows a
   restricted set of direct source calls in the loaded project. It uses
   declarations, imports and receiver types from the source snapshots.
2. For a short-circuit wrapper, resolve its concrete superclass, embedded
   pointer or tuple field. Check the refusal condition in the original state.
   Compose the gate with the delegated method's guard, return and writes.
   A fixed gate can now prove the whole supported transfer. Reject unresolved
   targets and additional delegation levels.
3. For each assignment, check which field or saved local is passed to the
   helper. Require a unique definition with a single integer parameter and
   a body returning that parameter plus or minus a decimal literal. Read
   the direction and amount from the implementation. The proof does not
   assign any meaning to the names `credit` or `debit`.
4. Substitute that effect at the call site in the existing linear integer
   queries. A safe invocation reads balances after taking the lock. A racy
   invocation passes values saved before the checkpoint. One peer can
   commit between that read and the writes. From (30, 0) the stale second
   call produces (20, 10) instead of (10, 20).
5. Keep the wrapper, assignment and helper expression as independent spans
   in Studio. A wrong result selects the helper for the differing state
   field. Interference selects the write first so the saved inputs and
   checkpoint stay visible. Reports include the source of every part.

### Running the checks

After phase 10 setup, install Z3 or cvc5 on PATH. The default solver is Z3.
Use a new output directory, since report creation refuses to overwrite files.

```sh
src=libs/go/examples/bank/bank.go
"$QEDO" prove "$src" --compiler --impl Locked --action Teller.transfer
cargo test -p qedo-checker --test proof
```

The solver tests use both installed solvers. In temporary projects they fix
the strict boundary and require a proof, then reduce the credit amount
by one in the deepest helper. Both the direct and corrected delegated implementations must
now produce an update counterexample. Tests also change parameter names and
reject recursive calls, side effects, missing definitions and multiplication.

To add five compiler-backed helper failures to the 20 phase 8 reports, use
the same absolute replay directory after collecting them.

```sh
QEDO_HELPER_DIR="$QEDO_REPLAY_DIR" sh tools/symbols/check-bank.sh
(cd web/studio && node build.mjs && node replay-test.mjs "$QEDO_REPLAY_DIR")
```

### Boundaries

The proof assumes the selected source set matches the build and standard
integer, observation and locking semantics from phase 7. Helpers live in
dedicated source parts with the simple signatures and module forms above.
The supported chain is a guard wrapper, one concrete action, and direct
arithmetic calls. This is a bounded source proof. General dynamic dispatch,
arbitrary imports or aliases, recursion, effectful helpers and unrestricted
call graphs remain outside the fragment. A source snippet without a project
can still refute a wrapper's early refusal but cannot certify its delegate.

## Phase 12 — compiler-backed call graphs and multi-level proofs

The five bank projects now use two arithmetic layers. Each transfer passes
the live balance or the saved snapshot to a debit or credit function. The
ledger adjusts it by nine, and the caller adjusts the result by one. Only
the composed effect matches the contract. The guard wrapper adds another
call before the transfer. The split is deliberate so that a test can change
one layer without editing its caller.

| Language | Intermediate functions | Ledger | Compiler evidence |
| --- | --- | --- | --- |
| Rust | [math.rs](../crates/qedo-trace/tests/bank/math.rs) | [ledger.rs](../crates/qedo-trace/tests/bank/ledger.rs) | rustc MIR definitions and direct call terminators |
| Go | [math.go](../libs/go/examples/bank/math.go) | [ledger.go](../libs/go/examples/bank/ledger.go) | go/types static callees and declaration positions |
| TypeScript | [bank-math.ts](../web/qedo-trace/examples/bank-math.ts) | [bank-ledger.ts](../web/qedo-trace/examples/bank-ledger.ts) | TypeScript resolved signatures and their declarations |
| Kotlin | [TransferMath.kt](../libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/TransferMath.kt) | [Ledger.kt](../libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/Ledger.kt) | Kotlin Analysis API resolved functions and PSI declarations |
| Java | [TransferMath.java](../libs/jvm/examples/bank-kotlin/src/test/java/bank/TransferMath.java) | [JavaLedger.java](../libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaLedger.java) | javac executable elements and declaration trees |

### Using the graph

Rebuild the adapters using the phase 10 setup commands. Then run from the
workspace root with a fresh report path.

```sh
src=libs/go/examples/bank/bank.go
"$QEDO" resolve "$src" --impl Strict --action Teller.transfer
"$QEDO" prove "$src" --compiler --impl Locked --action Teller.transfer
"$QEDO" prove "$src" --compiler --impl Racy --action Teller.transfer --studio race.json
```

The last command should exit 1. The first prints the reachable project calls
from the selected declaration. The proof checks the wrapper and arithmetic
calls it lowers. Framework calls such as locks, observations and tracing
retain their phase 7 assumptions.

Each direct edge identifies a caller declaration by file and line, a
callee name and a destination declaration by file and line. The compiler
adapters report source declarations. Rust MIR can shorten paths, so the
Rust adapter requires a unique matching top-level function in the project
and checks the explicit module binding. The source checker still validates
the receiver, call arguments, signatures and complete bodies. A missing,
ambiguous or inconsistent edge in compiler mode stops the proof. Source-only
mode remains available without build tools.

### Composition and limits

Follow concrete delegates and conjoin the entry gates before the critical
section. Preserve the original pre-state across the checkpoint. For each
assignment follow a chain of pure unary calls. Each layer may add or
subtract a decimal literal on return. Unwind the chain from the leaf to
the caller, keeping the effect and source range of each layer. The
`helper-range` query checks all intermediate results against the portable
signed 32-bit domain. An overflow cannot be hidden by a later subtraction.
The final update and interference queries use the composed effect.

The implementation bounds each helper chain and each delegate chain at
32 levels. Cycles, indirect dispatch, unrestricted recursion, multiple
different destinations for the same callee name in one caller and bodies
outside the supported fragment are unsupported. Locations use declaration
lines, so keep declarations on distinct lines. The graph is scoped to the
selected project and build. These proofs do not establish whole-program
correctness.

### Regression checks

Run the phase 11 test commands with the rebuilt adapters. The temporary
negative projects change the ledger credit from +9 to +8. The caller
still adds one, so Bob receives nine instead of ten. The diagnostics link
the incorrect ledger expression, the intermediate call, the assignment
and the contract. The solver matrix also checks a corrected guard wrapper,
an overflowing intermediate with a correct net effect, and both original
bank bugs. Graph tests remove a required nested edge and change its target
line to ensure neither case silently uses a source-only proof.

## Phase 13 — dynamic dispatch and state-mutating helpers

Each bank now selects a posting implementation through a local interface.
Teller 1 selects the standard order, which writes Alice first. Teller 2
selects the reverse order, which writes Bob first. Both implementations
mutate the live state using two balance arguments. The caller retains the
guard, checkpoint, lock or synchronous section, commit event and return.

| Language | Interface | Teller 1 | Teller 2 | Mutable state |
| --- | --- | --- | --- | --- |
| Rust | [posting.rs](../crates/qedo-trace/tests/bank/posting.rs) | [standard.rs](../crates/qedo-trace/tests/bank/standard.rs) | [reverse.rs](../crates/qedo-trace/tests/bank/reverse.rs) | Shared references to boxed accounts |
| Go | [posting.go](../libs/go/examples/bank/posting.go) | [standard.go](../libs/go/examples/bank/standard.go) | [reverse.go](../libs/go/examples/bank/reverse.go) | Account pointers |
| TypeScript | [posting.ts](../web/qedo-trace/examples/posting.ts) | [standard-posting.ts](../web/qedo-trace/examples/standard-posting.ts) | [reverse-posting.ts](../web/qedo-trace/examples/reverse-posting.ts) | Account references |
| Kotlin | [Posting.kt](../libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/Posting.kt) | [StandardPosting.kt](../libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/StandardPosting.kt) | [ReversePosting.kt](../libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/ReversePosting.kt) | Account references |
| Java | [JavaPosting.java](../libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaPosting.java) | [JavaStandardPosting.java](../libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaStandardPosting.java) | [JavaReversePosting.java](../libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaReversePosting.java) | Account references |

### Resolution and proof

The proof handles a closed choice of two locally constructed concrete
receivers. The recognized selector branches on whether the teller ID is 1.
A caller cannot inject a third receiver in this fragment. In compiler mode
the proof requires an edge to the declared interface method, a dispatch
edge to **each** selected implementation and the nested arithmetic edges
from that implementation. The resolver prints the reachable graph, which
can also contain other compiler candidates outside the local choice.

Java uses javac override checks, Kotlin uses overridden symbols, Go uses
interface satisfaction and method lookup, and TypeScript checks declared
implementations, assignability and resolved signatures. The Rust adapter
matches the trait-object MIR call, trait declaration and concrete impl
locations. All backends check the corresponding source bodies. The same
restricted source analysis is available without compiler evidence.

The solver chooses `dispatch_teller` from 1 and 2. For each field the
post-state is conditional on that choice. Each implementation may write a
bound field once from its matching balance argument and a supported
arithmetic expression. An unwritten field keeps its current value. The
proof checks intermediate arithmetic bounds for the chosen branch.
Repeated writes, writes outside the bound state, unsupported statements,
unresolved targets and incomplete compiler graphs stop the proof.

Both write orders are valid because arguments are copied before the first
write and the caller provides the critical section. The safe caller passes
the balances read after the checkpoint. The racy caller passes the earlier
snapshot. A peer can therefore make the snapshot stale even though each
individual call to the posting helper is protected.

### Reproduction

Rebuild the phase 10 adapters and run the following commands from the
workspace root. Use a fresh directory for Studio reports.

```sh
src=libs/go/examples/bank/bank.go
"$QEDO" resolve "$src" --impl Locked --action Teller.transfer
"$QEDO" prove "$src" --compiler --impl Locked --action Teller.transfer
cargo test -p qedo-checker --test proof
```

Run the phase 8 collection with `QEDO_COMPILER=1` and then run
`QEDO_HELPER_DIR="$QEDO_REPLAY_DIR" sh tools/symbols/check-bank.sh`.
The script mutates temporary copies. It first checks the ledger and restores
it, then changes only the reverse implementation to credit nine. A proof
must identify teller 2 and the exact faulty assignment. Run the Studio
browser test against that directory to check the 30 phase 13 reports and five phase 14 alias reports. The solver
tests also remove a write, duplicate it, remove a dispatch edge and exercise
the original strict guard and lost-update failures.

This phase supports the two-teller selector and posting signatures used
above. It assumes plain state fields, distinct destinations and the phase 7
locking and observation rules. Arbitrary runtime plugins, open receiver
sets, escaping references, callbacks and general heap alias analysis remain
outside the proof.

## Phase 14 — heap and alias analysis

The contract still refers to two integers, `alice` and `bob`. The implementations
project those values from two separately allocated account objects. An
account may have several names in the caller and in the posting method.
The proof must preserve their identity even when the two balances are equal.

| Language | Heap representation | Balance mutation |
| --- | --- | --- |
| Rust | [Boxed accounts inside the mutex](../crates/qedo-trace/tests/bank/accounts.rs) | Shared borrow and `Cell::set` |
| Go | [Pointers in a book](../libs/go/examples/bank/accounts.go) | Pointer field assignment |
| TypeScript | [Readonly object references](../web/qedo-trace/examples/accounts.ts) | Mutable number field |
| Kotlin | [Immutable references](../libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/Accounts.kt) | Volatile integer field |
| Java | [Final references](../libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaBook.java) | Integer field under the monitor |

### From allocation to post-state

1. [Heap lowering](../crates/qedo-checker/src/conform/proof/heap.rs) checks
   the project for one supported book layout with two fresh initializers.
   It maps each balance projection to an allocation slot. Rust snapshots
   the cells into a tuple immediately after posting for the generated trace.
2. Each straight-line local binding copies a slot. The posting call binds
   its first two arguments to the callee parameters in a new scope.
   Its last two arguments are **values** captured before the first write.
   The racy implementation still captures them before the checkpoint.
3. The two compiler-resolved implementations get independent environments.
   Each write records a physical destination, a scalar input and the
   adjustment computed by the nested arithmetic helpers. Writes through
   different names for the same slot take effect in program order. A later
   write replaces the earlier value. Both arithmetic results must be safe.
   Untouched slots keep the current heap value, including a peer's changes.
4. The solver checks the resulting post-state against the action contract
   for each affected teller. A crossed or overlapping write is reported as
   `alias-update` only if the resulting state violates the contract.
   Studio shows the pre-state, expected and actual values and links the
   alias binding, writes, dispatch and allocation.

For example, change only the reverse implementation to bind `payee` to
`source`. With balances (10, 20), the credit first writes 30 to Alice.
The debit then writes 0 to Alice. Bob remains at 20 instead of 30. In the
standard order the same error leaves Alice at 30 and Bob at 20. Either
execution violates the contract, without a race or a change to the math.

### Verification and limits

Run the phase 8 report collection and phase 13 compiler script above. The
script restores the arithmetic mutation before redirecting the payee in a
temporary copy. For TypeScript it disables the unused-parameter diagnostic
only in that copy because the bug leaves `destination` unused. The five
`*-alias.json` files bring the Studio replay suite to 35 reports.
`cargo test -p qedo-checker --test proof` also exercises caller argument
aliasing, extra local references, unknown references, unsupported
initializers and both write orders with the installed solvers.

These proofs assume that the receiver uses the checked book layout, its
two roots remain distinct and stable, and the observation and locking
rules from phase 7 hold. They check one action on invariant states.
Compiler edges verify dispatch and arithmetic calls. The source recognizer
handles the account layouts, signatures and projections shown here.
Rebinding, unknown targets, repeated writes through the identical name,
escaping references and arbitrary heap graphs are outside this fragment.
Construction and unrelated code that could replace roots outside the
action are outside the proof.

## Phase 15 — dynamic heap and alias analysis

The bank now stores mutable accounts in a map. Key 1 holds Alice's account
and key 2 holds Bob's. The contract, generated model and recorded states
still expose two balances. Both the safe and stale implementations fetch
accounts in the order determined by the runtime teller ID.

| Language | Map declaration | Transfer |
| --- | --- | --- |
| Rust | [`HashMap<u32, Account>`](../crates/qedo-trace/tests/bank/accounts.rs) | [bank.rs](../crates/qedo-trace/tests/bank.rs) |
| Go | [`map[int]*Account`](../libs/go/examples/bank/accounts.go) | [bank.go](../libs/go/examples/bank/bank.go) |
| TypeScript | [`ReadonlyMap<number, Account>`](../web/qedo-trace/examples/accounts.ts) | [bank.ts](../web/qedo-trace/examples/bank.ts) |
| Kotlin | [`Map<Int, Account>`](../libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/Accounts.kt) | [Bank.kt](../libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/Bank.kt) |
| Java | [`Map<Integer, Account>`](../libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaBook.java) | [JavaBankTest.java](../libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaBankTest.java) |

### Lookup and assignment semantics

The first lookup uses `teller`. The second uses `3 - teller`. Each result
is a reference. The caller saves both references before normalizing the
transfer direction. For teller 2 it assigns `source = destination`, then
`destination = first`. The saved reference still points to Bob after the
first assignment changes `source`.

| Teller | First and second | After assigning source | At dispatch |
| --- | --- | --- | --- |
| 1 | Alice, Bob | No reassignment | Alice, Bob |
| 2 | Bob, Alice | Alice, Alice | Alice, Bob |

The temporary alias on the second path is legal. No write has happened
yet. Rejecting the transfer as soon as the two references coincide would
produce a false alarm.

[Map lowering](../crates/qedo-checker/src/conform/proof/accounts_map.rs)
checks for a fixed map containing exactly one fresh account per key. It
evaluates each supported key expression for both actor IDs. The existing
two-teller check in the proof generator bounds this enumeration. Each
path keeps its own local bindings through dispatch, so an implementation
can only see the matching teller's arguments. The compiler-backed mode
also verifies the interface and nested helper edges from phases 12 and 13.

An assignment copies the current target of the right-hand side. Earlier
copies keep their targets. Reusing one mutable local for a debit, rebinding
it and writing a credit records two stores to the respective accounts.
Strong updates and intermediate arithmetic checks from phase 14 still
apply. The post-state reads keys 1 and 2 again in contract order, even
when both outgoing arguments alias one account. This keeps the trace
independent of a faulty choice of destination.

### Counterexamples and replay

The compiler test mutates only temporary copies of the correct bank.
For an enabled pre-state of Alice 10 and Bob 20 the expected balances
are Alice 0 and Bob 30.

| Mutation | Failing teller | Actual Alice | Actual Bob | Reason |
| --- | --- | --- | --- | --- |
| Use key 1 for the second lookup | 1 | 30 | 20 | The credit overwrites the debit on Alice |
| Assign `destination = source` after changing source | 2 | 0 | 20 | The debit overwrites the credit on Alice |

Both failures are reported as `alias-update`. The first Studio source
link opens the lookup or reassignment on the failing path. The remaining
links show the posting writes, dispatch and map allocation.

Run the phase 8 report collection with `QEDO_COMPILER=1`, then run
`QEDO_HELPER_DIR="$QEDO_REPLAY_DIR" sh tools/symbols/check-bank.sh`.
The five `*-lookup.json` and five `*-reassign.json` reports bring the
replay suite to 45 cases. Run `node web/studio/replay-test.ts "$QEDO_REPLAY_DIR"`
after building Studio. The proof tests also check duplicate keys, unknown
references, missing keys and reuse of a mutable reference across stores.

### Scope

The proof assumes a stable map with the checked layout and ordinary
collection operations. It accepts decimal keys, the teller ID and one
checked integer addition or subtraction. Braced teller equality guards
may reassign existing mutable locals. Missing keys, unrecognized
expressions, unsupported control flow and structural map mutations inside
the action stop proof generation. The analysis does not cover arbitrary
map sizes, insertions or removals, external replacement of entries,
unbounded allocation, or interference beyond the phase 7 checkpoint model.

## Phase 16 — dynamic allocation, insertion and deletion

The safe bank now supports opening and closing accounts alongside the
existing transfer. IDs 1 and 2 are permanent so that the two-balance
transfer contract and the native logs retain their meaning. Clients choose
additional integer IDs at runtime. The number of additional entries is
independent of the number of tellers.

| Language | Book implementation | Safe bank API |
| --- | --- | --- |
| Rust | [accounts.rs](../crates/qedo-trace/tests/bank/accounts.rs) | [open_account, close_account](../crates/qedo-trace/tests/bank.rs) |
| Go | [accounts.go](../libs/go/examples/bank/accounts.go) | [OpenAccount, CloseAccount](../libs/go/examples/bank/bank.go) |
| TypeScript | [accounts.ts](../web/qedo-trace/examples/accounts.ts) | [openAccount, closeAccount](../web/qedo-trace/examples/bank.ts) |
| Kotlin | [Accounts.kt](../libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/Accounts.kt) | [openAccount, closeAccount](../libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/Bank.kt) |
| Java | [JavaBook.java](../libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaBook.java) | [openAccount, closeAccount](../libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaBankTest.java) |

### Rules and implementation

* Opening succeeds for an absent ID greater than 2. It allocates one
  fresh mutable account at balance zero. Repeating the request returns
  false and preserves the original object and balance.
* Closing succeeds only for a live, non-reserved account with zero balance.
  It removes that key. A missing, funded or reserved account returns false.
* Every operation leaves unrelated entries unchanged. Reopening a retired
  ID must create a distinct account, even if the former account was empty.

The safe banks use the same mutex, monitor or synchronous section as
transfer. Rust owns values in a hash map. Go stores pointers. TypeScript,
Kotlin and Java store object references. TypeScript rejects values outside
the safe integer domain. The native tests open 17 and 42, interleave both
teller orders with account operations, then close and reopen 17. Reference
implementations retain the former object and mutate it after reopening.
Rust prevents a live borrow across map removal and checks the new value.

### Proof model

Running `qedo prove` on the existing transfer project also checks the
book operations. [Lifecycle lowering](../crates/qedo-checker/src/conform/proof/lifecycle.rs)
locates the two method bodies using the host syntax tree. It verifies the
remaining constructor, lowers early rejections, a single map operation and
the return value, then emits these QF_LIA obligations for Z3 or cvc5.

| Obligation | Failure example |
| --- | --- |
| `account-open-guard` | A duplicate open can replace a live account |
| `account-open` | An insertion uses the wrong key, identity or initial balance |
| `account-close-guard` | Closing can discard funds |
| `account-close` | A successful close skips removal or deletes another key |

The solver chooses a request ID, membership bit, balance, identity and
allocation epoch. A missing entry has identity and balance zero. A live
entry has a positive identity at most the current epoch. The next fresh
allocation has identity `epoch + 1`. Removal clears membership without
reusing the retired identity. These are logical identities, independent
of memory addresses and garbage collection. In reference-valued maps,
inserting an existing transfer account can violate freshness even if its
balance is zero.

The proof checks one atomic operation on an arbitrary state satisfying
these assumptions. Because the supported body can write at most one map
entry, checking its key against the request ID also checks preservation
of every other entry. This is separate from the two-teller enumeration.
Compiler mode resolves the transfer call graph. Lifecycle semantics come
from the checked book source. The proof assumes the wrappers forward the
request under the bank lock, ordinary collection semantics and successful
allocation. It does not prove arbitrary wrapper code, garbage collection,
resizing internals, or concurrent map writes outside this discipline.
The additional accounts are outside the original transfer and trace
projection. No deposit, withdrawal or arbitrary-party transfer API is implied.

### Reproduction

Run `cargo test -p qedo-checker --test proof` with Z3 and cvc5 installed.
The mutation tests also remove the duplicate and funded-account guards,
skip each map operation and substitute an existing account where the
language permits reference sharing. Unsupported bodies stop lowering.

Use the phase 8 report collection with `QEDO_COMPILER=1`, then run
`QEDO_HELPER_DIR="$QEDO_REPLAY_DIR" sh tools/symbols/check-bank.sh`.
The script mutates temporary copies, changing the opening balance to 9
and redirecting deletion to key 1. The five pairs of `*-open.json` and
`*-close.json` bring Studio coverage to 55 reports. Run
`node web/studio/replay-test.ts "$QEDO_REPLAY_DIR"` after building Studio
to verify the before, expected and actual views and linked mutation spans.

## Phase 17 — runtime transfers and concurrent map changes

The safe bank accepts a teller, two runtime account IDs and a positive
integer amount. The original `Teller.transfer` example still exercises
the two-account model and its known guard and lost-update bugs. The
runtime API shares its account map and synchronization. It has a separate
contract because money can now leave the two original accounts.

| Language | Safe implementation | Transfer | Read a live balance |
| --- | --- | --- | --- |
| Rust | [Locked](../crates/qedo-trace/tests/bank.rs) | `transfer_between` | `balance_of` |
| Go | [Locked](../libs/go/examples/bank/bank.go) | `TransferBetween` | `BalanceOf` |
| TypeScript | [SafeBank](../web/qedo-trace/examples/bank.ts) | `transferBetween` | `balanceOf` |
| Kotlin | [LockedBank](../libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/Bank.kt) | `transferBetween` | `balanceOf` |
| Java | [JavaBank](../libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaBankTest.java) | `transferBetween` | `balanceOf` |

For example, a Java client can fund two new accounts from the initial 30.

```java
bank.openAccount(17);
bank.openAccount(42);
bank.transferBetween(1, 1, 17, 20);
bank.transferBetween(2, 17, 42, 7);
// Alice 10, Bob 0, account 17 holds 13 and account 42 holds 7.
```

### Commit rules

1. Capture both account identities while holding the bank lock. Release
   the lock before the teller checkpoint. TypeScript uses synchronous
   code on either side of the await. Rust clones a per-allocation
   `Arc<()>` token, allowing the map to move or drop its values while the
   old identity stays pinned. The other languages keep object references.
2. Resolve both keys again in one critical section. Reject if either key
   was absent, was removed, or now refers to a new object. An unrelated
   insertion or deletion does not invalidate the transfer.
3. Reject identical keys, nonpositive amounts, insufficient funds or a
   resulting credit above 2,147,483,647. TypeScript also rejects amounts
   outside its safe integer domain. Read balances at commit, so a racing
   withdrawal can make a previously affordable transfer fail.
4. Debit and credit inside the same critical section. Successful transfers
   preserve the sum and map membership. Refusal leaves the current heap
   unchanged. It never rolls back a peer's successful changes.

This gives the request a specific destination identity. A new account
with the same key cannot receive funds meant for the retired account.

### Proof and diagnostics

[Runtime transfer lowering](../crates/qedo-checker/src/conform/proof/dynamic.rs)
checks the selected receiver's method signature, capture and lookup
statements, checkpoint, lock boundaries, guards and both balance writes.
The source reader supports the five idioms above. In compiler mode the
existing compiler backend resolves the original transfer and its posting
call graph. The additional method is checked from the syntax tree of
that receiver. It is not a separate compiler graph entry.

The solver projects the map onto arbitrary source and destination IDs.
Generation zero denotes absence. Live generations are unique. The
interference relation allows either key to disappear, retain its identity
with a changed balance, or receive a fresh generation above the previous
allocation epoch. It preserves permanent roots and correlates equal keys.
The relation overapproximates peer operations. A general interference
counterexample may need a separate reachability check.

| Query | States examined |
| --- | --- |
| `dynamic-transfer` | Stable map and balances, including missing or identical endpoints |
| `dynamic-reopen` | A live, empty destination is replaced while the source is unchanged |
| `dynamic-interference` | All allowed changes between capture and commit |

The comparison includes acceptance and both resulting balances. Queries
are ordered so a focused witness appears before the general case.
Studio links the capture, checkpoint, live lookup, identity test and
writes. The runtime proof is included when the selected type declares
the supported method. Run, for example,

```sh
qedo prove libs/go/examples/bank/bank.go --compiler --impl Locked \
  --action Teller.transfer --studio bank-runtime.json
```

The additional operations are outside the original two-balance trace
projection. Use fresh instances for the legacy generated traces.
The proof assumes the phase 16 lifecycle discipline, standard locks and
collections, portable balance values and normal returns. It checks one
suspended request across one checkpoint. It does not establish fairness,
deadlock freedom or full histories of arbitrary concurrent programs.

### Reproduction

Each native suite checks the funding example, invalid requests, draining
and closing a funded account, and controlled replay with these schedules.

| Schedule | Peer activity | Required outcome |
| --- | --- | --- |
| `1,2,1` | Close and reopen the destination | Reject the stale request |
| `1,2,1` | Delete the destination | Reject without debit |
| `1,2,1` | Create a previously absent destination | Reject the earlier request |
| `1,2,1` | Open an unrelated account | Transfer succeeds |
| `1,2,1,2` | Both tellers try to spend 20 from 30 | One succeeds, leaving 10 and 20 |

The phase 16 compiler script also changes the destination identity check
to a presence check and changes the credit to subtraction, always in
temporary copies. The five `*-reopen.json` and five `*-dynamic.json`
reports bring the Studio suite to 65 cases. The source-only solver
matrix also removes an identity check and incorrectly rejects exact
balance transfers.

## Phase 18 — model discovery and filtering

Use `qedo models` to inspect named roots without linking includes, generating
adapters or running a solver. Each result gives the name, source path, one-based
header line and default status. Results sort by name, path and line. Add
`--json` for an array of objects with keys `name`, `file`, `line` and `default`.

```sh
p=libs/go/examples/bank
"$QEDO" models "$p"
"$QEDO" check "$p" --model Inventory
"$QEDO" check "$p" --model 'Bank*'
"$QEDO" check "$p" --model Bank --model Door
"$QEDO" check "$p" --all --exclude-model BankLimit
"$QEDO" check "$p" --all --json
```

### Selection

* Names are case-sensitive. Quote patterns so the shell leaves them intact.
  `*` matches zero or more characters and `?` matches one. Repeating
  `--model` takes the union. Each inclusion must match a name. Repeated
  `--exclude-model` filters subtract from that union, or from all roots
  when used alone. An empty selection is an error.
* Without selectors, a host project needs one root or one explicit
  `// @qedo.default` inside a root. The default is local to the input
  being scanned. Duplicate host roots with the same name require a narrower
  input. Listing still shows every location. Commands that produce a single
  artifact, including `extract`, `prove` and `instrument`, accept one exact name.
* Listing and explicit batch checks also discover named `.qed` models.
  A top-level `model "Name"` starts an independent section. Ordinary
  unfiltered checks of standalone files keep the existing parser behavior.
* Checks run in discovery order with independent state spaces. Exit status
  1 indicates a violated property and 2 indicates invalid input. JSON output
  for one check retains the Qedo View document format. Multiple selected
  checks in one input produce an array of documents. Disk checkpoints require
  a single selection.

### Section boundaries and linking

Tree-sitter identifies standalone line comments in the host grammar. Each
`@qedo.model` or `@qedo.part` starts a section that ends at the next header
or end of file. Directives before the first header belong to the first section.
Put each model's bindings and trace markers in its own section. A source may
contribute at most one section per model. The project keeps the original host
text and byte ranges so diagnostics, generated statements and Studio replay
use the corresponding source locations.

Discovery validates headers. Only selected roots resolve includes, link
same-name parts and validate action bodies. For example, an unfinished
Inventory expression or missing include cannot block a Bank proof. A directory
discovers roots recursively. A file lists only roots declared in that file,
even when an included file also declares another root.

### Five-language fixtures

Java, Kotlin, Go, Rust and TypeScript use the same four models. Bank retains
the executable implementations and is the default. The other three exercise
model checking directly from inline contracts.

| Model | Root location | Behavior | Reachable states |
| --- | --- | --- | ---: |
| Bank | Entry | Two tellers transfer money | 4 |
| BankLimit | Entry | Spend a two-unit allowance | 3 |
| Inventory | Entry with a part in the state file | Ship three items until sold out | 4 |
| Door | State file | Toggle between open and closed | 2 |

Run `cargo test -p qedo-checker --test contracts` to exercise these inputs,
including exact and wildcard selection, failure isolation, JSON output and
the hand-written Bank reference. The Studio bank report script selects Bank
explicitly when resolving, instrumenting, proving and replaying the examples.

## Acceptance criteria

For the bank, four positive paths cover six enabled transitions. Two more paths
exercise the two tellers with Alice at zero. A locked implementation passes.
A strict guard refuses at ten. A permissive guard accepts at zero. A method that
returns false after mutating state also fails. Retain the concurrent lost-update
trace test as a separate check. Sequential replay cannot force that interleaving.
