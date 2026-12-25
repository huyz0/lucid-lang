# Attached models

A **mapping file** is a small file that says which part of your code belongs to which part of the model.
Use it if you may change neither the model nor the code. [Three ways to bind](bindings.md#three-ways-to-bind) compares it
with annotations in the model and comments in the code.

| You want to… | See |
| --- | --- |
| let Qedo write the file | [Let Qedo write it](#let-qedo-write-it) |
| write or change it yourself | [Mapping rules](#mapping-rules) |
| have one file less | [Keep the mapping with the model](#keep-the-mapping-with-the-model) |
| prove a method | [Static proofs](#static-proofs) |
| add log lines to a method | [Runtime instrumentation](#runtime-instrumentation) |
| test a service over HTTP | [External HTTP services](#external-http-services) |

## Let Qedo write it

Here is a jar in Go, and a model of it:

```go
// src/kitchen.go
package kitchen

type Jar struct{ cookies int }

func (j *Jar) Take(kid int) bool {
	if j.cookies == 0 {
		return false
	}
	j.cookies--
	return true
}
```

```qedo
model "Jar"

var cookies: 0..3 = 3

actor Kid count 2:
    action take:
        when cookies > 0
        cookies -= 1
```

This command looks into the code and writes the file:

```sh
qedo attach jar.qed --to src/kitchen.go -o jar.attach.yaml
```

```yaml
model: Jar
source: src/kitchen.go
host: Jar
state: cookies
action.Kid.take: Take
```

Then name the file whenever a command needs it:

```sh
qedo bind jar.qed --attach jar.attach.yaml -o src/binding_test.go
```

This writes the [adapter](bindings.md#adapters), with which [generated tests](https://huyz0.github.io/qedo/docs/real-code/#generated-tests) call your code.
Neither command changes the model or the code.

`qedo attach` finds a type with the name of the model, and methods with the names of the actions, in Go with a capital. If
your names are others, help it with these options, or write the file by hand:

| Option | What it says |
| --- | --- |
| `--to FILE` | the file with the code |
| `-o FILE` | where to write. Without it, the text goes to the screen. It never replaces a file, because you may have changed it. |
| `--host Shelf` | the name of the type |
| `--reset Fill` | the method that sets the values |
| `--observe Look` | the method that returns the values |
| `--package kitchen` | the package, if Qedo should not take the one of the file |
| `--inline` | writes the text [for the model file](#keep-the-mapping-with-the-model) |

## Mapping rules

Each line has a word, a colon and a value. This file is for a shelf where all names are different from those in the model:

```yaml
# Lines like this one are notes for people.
model: Jar
source: src/kitchen.go
host: Shelf
field.cookies: inside
ignore: eaten
action.Kid.take: Grab
```

| Line | What it says |
| --- | --- |
| `model: Jar` | the name of the model. If it is not one word, write `_` for the other characters: `Lemonade_stand`. If it starts with a digit, write `_` in front: `_3_jars`. |
| `source: src/kitchen.go` | the file with the code. The path starts at the folder of the model. Write `/` between folders, also on Windows. |
| `host: Shelf` | the class, struct, interface or trait in the code |
| `action.Kid.take: Grab` | the method of this action. Every action needs a line. Outside of actors it is `action.take`. |
| `field.cookies: inside` | the field or [getter](bindings.md#state) of this variable, if it has another name |
| `ignore: eaten` | variables that tests do not compare, with spaces in between |
| `reset: Fill` | the method that sets the values. Most code [does not need it](bindings.md#state). |
| `observe: Look` | the method that returns the values. Most code does not need it either. |
| `state: cookies eaten` | the order in which `reset` takes the values and `observe` returns them |
| `package: kitchen` | the package. You rarely need it, because Qedo takes it from the file. In TypeScript, it is the name of another file to import, without its ending: `my-jar`. |

- Values have no quotes, and nothing is indented.
- **Watch out:** the names in `state` are only as right as you write them. If two of them have changed places, the tests fail.
- `reset` and `observe` are used only if the file names them. `qedo attach` writes them if it finds `reset` with parameters that have the names of the variables, and `observe` that returns something.
- In Java, `observe` can return an object. Then list its getters too: `observe: balances getFirst getSecond`.
- Each name must belong to one method in this file. A type can inherit nothing that you need, and two methods cannot share a name. Otherwise bind a small class around it.
- A proof and `qedo instrument` need `reset`, `observe`, `state` and every variable. They refuse `field` and `ignore`, and structs.

The names of the results and what counts as a no are the same for all ways to bind: see [Arguments](bindings.md#arguments), [State](bindings.md#state)
and [Refusals](bindings.md#refusals).

## Keep the mapping with the model

The same lines can stand at the top of the model file, as a comment between two marks. Then you have one file less, and no command needs
`--attach`:

```qedo
# @qedo.attach
# model: Jar
# source: src/kitchen.go
# host: Jar
# state: cookies
# action.Kid.take: Take
# @qedo.end

model "Jar"

var cookies: 0..3 = 3

actor Kid count 2:
    action take:
        when cookies > 0
        cookies -= 1
```

`qedo attach --inline` prints these lines, for you to copy. `qedo check` skips them.

Use one way only. If there is a file and also a comment, the command stops with `provide exactly one attachment`.

## Try the bank example

The Qedo repository has a bank in Rust to try all this with. Run these from its root folder:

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

`--to` starts at the folder of the model, so it begins with `../`. The other files start at the folder where you are. `diff` prints
nothing, because the new adapter is the same as the one in the repository. The last command runs the tests with it: on a
correct bank, and on wrong ones that must fail.

## Release plan

1. Isolate the change on the published binding engine in PR #13. Keep existing source annotations compatible.
2. Add a sidecar and a model comment header with identical semantics. Reject conflicting inputs, invalid names, incomplete mappings and ambiguous methods.
3. Discover exact action names on a selected type in a single source file. Generate a reviewable mapping without editing that file.
4. Generate native test adapters for Rust, Go, Java, Kotlin and TypeScript. Exercise both accepted and refused actions with existing runners.
5. Test both formats, source preservation, invalid configurations and a defective implementation. Document the workflow and limits.
6. Open a PR, run automated review and CI, fix actionable findings and rerun checks. Merge into main after the binding engine lands and verify the resulting commit.

## Static proofs

A test tries some numbers. A **proof** shows that a method follows its action for all numbers. It needs the program
[Z3](https://github.com/Z3Prover/z3) on your PATH. Try it with [a bank in Java](../examples/attached/Bank.java), from the root of the Qedo repository:

```sh
qedo prove examples/bank.qed --attach examples/attached/bank.attach.yaml \
  --impl Bank --action Teller.transfer
```

`--impl` names the class with the code. It can be another one than `host`, for example if `host` is an interface.

| Exit code | What it means |
| --- | --- |
| 0 | proved |
| 1 | not true. Qedo prints numbers for which the method does something else. |
| 2 | no answer: the method is too complicated for this kind of proof, or Z3 gave up |

This kind of proof reads the text of the method, and knows only one simple shape. The model must have exactly two variables, and
the method must change both. So the jar above is too small for it, but [`--lower`](native-annotations.md#proofs-from-compiler-output) can prove it.

1. The method begins with a comparison of the first field with a number, and says no: `if (this.alice < 10) return false;`
2. Then it changes each field once, in the order of `state`, with `+=` or `-=` and a number, not with `++` or `--`.
3. It ends with `return true;`, in Rust with `true`.

In the same way, the action has one `when` at the start, and changes each variable at most once. Write the object in front of
each field: `this.` in Java, Kotlin and TypeScript, `self.` in Rust, and `b.` in Go, where the receiver must be called `b`. In Rust and Go, the no stands in
braces. In the others, it has none.

For nearly every other method, use annotations and [`qedo prove --lower`](native-annotations.md#proofs-from-compiler-output). It
accepts much more. The lesson [Prove a method](https://huyz0.github.io/qedo/docs/connect/prove/) shows it.

**What such a proof does not show:** it looks at one call that nobody disturbs. It does not look at two calls at the same time, or at other methods. It
believes that the fields hold the values that `state` names, and that `reset` and `observe` are right.

With `--smt-out DIR`, you get the questions that Qedo asked Z3.

## Runtime instrumentation

[`qedo verify`](https://huyz0.github.io/qedo/docs/real-code/#step-events) compares a log with the model. If your method has the simple shape from
[Static proofs](#static-proofs), Qedo can add the line that writes the log. It writes a new file, and yours stays as it is.
This example needs a JDK. Run it from the root of the Qedo repository:

```sh
mkdir -p target/trace
qedo instrument examples/bank.qed --attach examples/attached/bank.attach.yaml \
  --impl Bank --action Teller.transfer --actor-id teller -o target/trace/Bank.java
javac -d target/trace target/trace/Bank.java examples/attached/RunBank.java
java -cp target/trace RunBank 2>target/trace/bank.log
qedo verify examples/bank.qed target/trace/bank.log
```

The program tries four transfers. Three work, and each writes an event with the teller and both balances. The fourth is refused,
so it writes nothing. To test a no, use [generated tests](https://huyz0.github.io/qedo/docs/real-code/#generated-tests) with `--negative`.

- `--actor-id teller` names the parameter that holds the number of the copy. Leave it out if the actor has no copies.
- Use the new file in place of the old one, in a build for tests only. The values stand in the log, so don't use real data.
- The events go where the program writes its errors. Write one run into each log, and start it as the model starts.
- Only this one action writes events.
- The command never replaces a file.

## External HTTP services

`qedo service` tests a program that answers over HTTP. It needs neither your code nor a library: it sends the
[generated tests](https://huyz0.github.io/qedo/docs/real-code/#generated-tests) as requests, and compares the answers.

**Watch out:** it sends real requests, and sets the data of the service again before each test. Use a service that is only for tests.

Try it with [a small bank](../examples/attached/bank_service.py). Start it in one terminal:

```sh
python3 examples/attached/bank_service.py 8080
```

In another terminal, run this. It needs the program `curl`:

```sh
qedo service examples/bank.qed --attach examples/attached/service.attach.yaml \
  --base-url http://127.0.0.1:8080
```

The bank passes six tests. In two of them it has to say no. Stop it with Ctrl+C.

The [mapping file for a service](../examples/attached/service.attach.yaml) has paths in place of methods:

| Line | What Qedo sends | What the service must answer |
| --- | --- | --- |
| `reset: /test/reset` | `POST` with all values that the test starts with, as JSON | a status from 200 to 299 |
| `action.Teller.transfer: /transfer` | `POST` with the number of the copy and the arguments: `{"id":1,"amount":2}`. An action without either gets `{}`. | such a status, and `{"accepted":true}` or `{"accepted":false}` |
| `observe: /balances` | `GET`, after the reset and after each action | such a status, and a JSON object with all values. It may hold more. The order counts in a list, but not in a set. |

Your service may use other names:

| Line | What it says |
| --- | --- |
| `id: teller` | the number of the copy is called `teller`, not `id` |
| `accepted: ok` | the answer is called `ok`, not `accepted` |
| `state.alice: fromBalance` | the variable `alice` is called `fromBalance`, when it is set and when it is read |

- Each action needs a line. A path starts with `/` and has only letters, digits, `_`, `-` and `/`.
- `--base-url` is the start of the address, without a path or a password.
- An action of an actor with several copies cannot have a parameter with the name of the number, such as `id`.
- The copies must have numbers, and an action can have only one possible result.
- The service must do each step at once. If it only puts the work into a queue, the values are not there yet. Nobody else can use it at the same time.

| Exit code | What it means |
| --- | --- |
| 0 | all tests passed |
| 1 | the service did something else than the model, for example changed a value although it said no. Qedo names the test and the step. Step 0 is the reset. |
| 2 | no answer: a mistake in the mapping, a service that does not answer or answers something else than JSON, or more than 100 tests. Then use `--max 500`. |

It stops at the first failure. It waits 10 seconds for each answer, and does not follow an answer that leads to another address.

## Delivery tasks

Each phase ships in a separate PR. Run automated review, fix findings with
regression tests, rerun CI, merge into main and verify the resulting tree
before moving to the next phase.

| Phase | Tasks | Acceptance criteria |
| --- | --- | --- |
| 4. Static proofs | Load the mapping from either format, resolve the selected implementation, translate sequential model updates and compare guard and state effects using the existing SMT solver. | Prove a matching action, find wrong guards and writes, reject unsupported code and preserve input bytes. |
| 5. Runtime instrumentation | Locate successful commits in unannotated methods, write instrumented build copies, record post-state and actor identity, then verify the captured trace. | Run a real instrumented fixture, accept valid events, detect a faulty update and leave production files unchanged. |
| 6. External services | Map generated cases to HTTP operations, check responses and observed state, and report the failing case and step. | Exercise a local HTTP service, catch bad responses, mutations on refusal and transport failures, and document isolation and side effects. |
