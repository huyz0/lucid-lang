# Bindings

A **binding** says which part of your code belongs to which part of the model. From it `qedo bind`
writes an **adapter**: a small file that lets the generated tests call your code. This page has all the rules.
If you bind something for the first time, start with the lesson
[Bind your code](https://huyz0.github.io/qedo/docs/connect/bind/).

| Part of the model | Part of the code | Rules |
| --- | --- | --- |
| `model` | A class, struct, interface or trait | [Three ways to bind](#three-ways-to-bind) |
| `action` | A method | [Finding the code](#finding-the-code), and [Refusals](#refusals) for how it says no |
| Parameters and copies of an actor | The parameters of the method | [Arguments](#arguments) |
| `var` | A field or a getter | [State](#state) |

Some models [cannot be bound](#models-that-cannot-be-bound), because a test calls one method at a time.

## Three ways to bind

You can write the binding in the model, in the code, or in a file of its own. Use one way for a model.
All three give the same adapter for this code:

```go
// shelf.go
package jar

type Shelf struct{ inside, eaten int }

func (s *Shelf) Grab(kid int) bool {
	if s.inside == 0 {
		return false
	}
	s.inside--
	s.eaten++
	return true
}
```

**1. [Annotations](native-annotations.md) in the model.** Best for a start, because the code stays as it is.
Names that are the same need no annotation. Run `qedo bind jar.qed`.

```qedo
@location("shelf.go")
@bind("Shelf")
model "Jar"

@field("inside")
var cookies: 0..3 = 3
@ignore
var eaten: 0..3 = 0

actor Kid count 2:
    @bind("Grab")
    action take:
        when cookies > 0
        cookies -= 1
        eaten += 1

done when cookies == 0
```

**2. Comments in the code.** Everybody who changes the code sees them. Name every action, because the
command does not look for methods by itself here. Run `qedo bind jar.qed shelf.go`.

```go
// @qedo.model Jar Shelf
// @qedo.field cookies inside
// @qedo.ignore eaten
// @qedo.action Kid.take Grab
```

**3. A [mapping file](attached-models.md).** The model and the code stay as they are. `qedo attach` writes a
first version if methods and fields have the names of the actions and variables. Name the type with `--host` if it is not called like the model.
If the other names differ too, write the file by hand. Run `qedo bind jar.qed --attach jar.attach.yaml`.

```yaml
model: Jar
source: shelf.go
host: Shelf
field.cookies: inside
ignore: eaten
action.Kid.take: Grab
```

This is how to say each thing:

| What | Annotation in the model | Comment in the code | Mapping file |
| --- | --- | --- | --- |
| The file with the code | `@location("shelf.go")` | not needed | `source: shelf.go` |
| The type | `@bind("Shelf")` before `model` | `@qedo.model Jar Shelf` | `model: Jar` and `host: Shelf` |
| The method of an action | `@bind("Grab")` before the action | `@qedo.action Kid.take Grab` | `action.Kid.take: Grab` |
| The field or getter of a variable | `@field("inside")` before the variable | `@qedo.field cookies inside` | `field.cookies: inside` |
| Do not compare a variable | `@ignore` before the variable | `@qedo.ignore eaten` | `ignore: eaten` |
| A method that sets the state | `@reset("set")` before `model` | `@qedo.reset set` | `reset: set` |
| A method that returns the state | `@observe("look")` before `model` | `@qedo.observe look` | `observe: look` |
| The order of the variables for these two | the order in the model | `@qedo.state cookies eaten` | `state: cookies eaten` |

Each comment stands on a line of its own and starts with `//`. An action outside of actors has no prefix, as in
`@qedo.action take Grab`. If the name of the model is not one word, write `_` for the other characters in a
comment or a mapping file: `@qedo.model Lemonade_stand Stand`. Write one more in front if it starts with a digit: `_3_jars`.

Most code needs neither `state` nor `reset` nor `observe` for generated tests: see [State](#state).

### Proofs and logs

The rest of this page is about generated tests. A proof needs less code but a more exact binding. The easiest way
is annotations with [`qedo prove MODEL --lower --action ACTION`](native-annotations.md#proofs-from-compiler-output):

- Every variable needs a field, not a getter, with exactly its name or the name in `@field`. None can be ignored.
- The model must not take in others with `use`.

The other ways have more rules, and each has its own page:

| What you use | Rules |
| --- | --- |
| A mapping file | [Mapping rules](attached-models.md#mapping-rules) and [proofs](attached-models.md#static-proofs) |
| Comments in the code, which must then hold the [whole model](implementation-bindings.md#phase-5--inline-contracts) | [Proofs](implementation-bindings.md#phase-7--static-implementation-proofs) |
| `qedo instrument`, which adds log lines | [Comments in the code](implementation-bindings.md#phase-4--automatic-trace-instrumentation), [annotations](native-annotations.md#verification-without-application-edits), or [a mapping file](attached-models.md#runtime-instrumentation) |

## Finding the code

The command has to find one type, and in it one method for each action. If it stops here, it did not find a name, or it found
several things with this name. Naming the file and the method nearly always helps:

| Qedo says | What to do |
| --- | --- |
| `missing method Shelf.Take` | The method has another name. Name it: `@bind("Grab")`. |
| `no matching source for @location` | The path is wrong. It starts at the folder of the model. |
| `provide exactly one attachment` | The model says nothing about the code yet. Begin with `@location`. |

These are the exact rules. Every action must be bound to a method. With annotations or a mapping file the command stops
if it does not find that method. With comments in the code it stops if an action has no `@qedo.action` line.
It looks for the type and its methods in one file: the one that you name, or the one
with the type that the annotations of the model lead to. In Go it reads every file of
the package, but with annotations or a mapping file the methods must be in the file of the type. For a model in the [comments of several files](implementation-bindings.md#phase-9--project-discovery-and-multi-file-contracts)
it reads all of those. In Rust, a type that is not declared there is taken for a trait, so put the
comments for a struct or enum in the file that declares it.

[Annotations in the model](native-annotations.md) and [attachments](attached-models.md) need
exactly one method of the name, and the command stops otherwise.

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

## Arguments

An **argument** is a value that somebody gives to a method. Here a kid says how many cookies it takes, and whether it wants big ones:

```qedo
actor Kid count 2:
    action take(n: 1..2, big: bool):
        when cookies >= n
        cookies -= n
```

```go
func (j *Jar) Take(ctx context.Context, big bool, kid int, n Cookies) bool
```

The names decide which argument goes where, not their order. Upper
case and `_` make no difference, so `theCoins` in the code is `the_coins` in the model.
The generated adapter shows the result:

```go
accepted = a.target.Take(context.Background(), s.Arg("big").(bool), s.IntID(), Cookies(s.Arg("n").(float64)))
```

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
[does not find](#finding-the-code) in the files, such as inherited ones. If there are two or more,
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

## State

The **state** is the values of all variables at one moment. After each step the test compares those of the model with those of the code.
You need no method for that. The adapter reads them, if the names fit:

| In the model | In the code | |
| --- | --- | --- |
| `var cookies` | a field `cookies` in Go, Rust or TypeScript | found |
| `var cookies` | a method `getCookies()` in Java | found |
| `var cookies` | a property `cookies` in Kotlin | found |
| `var cookies` | a field `inside` | needs its name: [`@field("inside")`](native-annotations.md#field-a-field-with-another-name) |
| `var eaten` | nothing | [`@ignore`](native-annotations.md#ignore-do-not-compare), and tests do not compare it |

These are the exact rules. For a variable `now` the adapter takes what the type has:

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

```go
// @qedo.model Help_desk Desk
// @qedo.field now helping
// @qedo.ignore helped
// @qedo.action join Join
```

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

## Refusals

In the model, `when cookies > 0` says that nobody takes a cookie from an empty jar. With
`qedo tests --negative jar.qed -o tests.json`, the generated tests try it all the same, and the code must say no: it **refuses**. Without
`--negative`, no test tries this. Each of these methods can do that:

```go
func (j *Jar) Take(kid int) bool          // false means no
func (j *Jar) Take(kid int) error         // an error means no
func (j *Jar) Take(kid int) (int, error)  // the same, with a value beside it
```

`qedo bind` reads from the declaration of a method how it says no:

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

**If `qedo bind` stops at a result,** it cannot tell which values mean no. Examples are an object of your own, two `bool` results in Go,
an `Option` in a `Result` in Rust, and `boolean | undefined` in TypeScript. Bind a
small method that returns true or false instead. The command also stops at methods
that are `async` in Rust or `suspend` in Kotlin.

The test stops if the method of reset throws, or if its last result in Go is an `error` or its
result in Rust a `Result`, and it fails.
In TypeScript the adapter waits for its promise.

[`examples/stand.qed`](../examples/stand.qed) has methods that say no in other ways than false in
[Go](../libs/go/examples/stand/stand.go), [Rust](../crates/qedo-trace/stand/stand.rs),
[TypeScript](../web/qedo-trace/stand/stand.ts),
[Kotlin](../libs/jvm/examples/bank-kotlin/src/main/kotlin/stand/Stand.kt) and
[Java](../libs/jvm/examples/bank-kotlin/src/test/java/stand/Booth.java).

## Models that cannot be bound

A test calls one method at a time, and looks at the values afterwards. So the model must be made of actions, each of which one call
can do. It can have actions, and actors whose copies have numbers or names.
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
| A variable in a module | Declare it in the model, and give it to the module using `with` |
| An action in a module | Bind it with a comment in the code or a mapping file, and with the prefix of the module: `action.L.grab: Grab`. [Annotations](native-annotations.md#action-an-action-of-a-module) name it before the `use`: `@action("grab", "Grab")`. |
| Copies or parameters that are tuples, records or other values | Use names or numbers, or write the adapter by hand |

A test that only compares a variable with names of a module expects them as the module has them, such as `L.ana`.

You can also [write the adapter by hand](../skills/qedo/references/conformance.md#generated-tests). It then does what you need.

## Adapters

The adapter is the file that `qedo bind` writes. It stands between the tests and your code, like a plug for another country. You do not
have to change it, but you need to know its name and what it expects. In Go, a test uses it like this:

```go
func TestJar(t *testing.T) {
	file, err := qedo.LoadTests("tests.json")
	if err != nil {
		t.Fatal(err)
	}
	newJar := func() qedo.Adapter { return JarBinding{&Jar{cookies: 3}} }
	qedo.ForEach(t, file, newJar, qedo.Options{})
}
```

[Generate tests](https://huyz0.github.io/qedo/docs/connect/generate-tests/#run-them) has this test in all five languages.

`qedo bind` never makes an object of your type. The test does that, and gives a new one to the adapter for each case. So
constructors, other objects that yours needs and cleaning up belong in the test.

| Language | Adapter | What it expects, and what a method of `observe` returns | Runs the tests |
| --- | --- | --- | --- |
| Java | `JavaBankBinding` | A class or an interface. An array, or an object with getters, which a comment or a mapping file lists after the method: `balances getFirst getSecond`. | JUnit 5 `QedoTests.dynamicTests` |
| Kotlin | `KotlinBankBinding` | A class or an interface. The value if there is one variable, or else an object that can be taken apart, such as a data class. | JUnit 5 `QedoTests.dynamicTests` |
| Go | `BankBinding` | An interface, or a struct, which it holds by pointer. One result for each variable. The adapter is a test file in the same package. | `qedo.ForEach` with `testing.T` |
| Rust | `BankBinding` | A trait, which it holds in a `Box`, or a struct, which it holds directly. One value or a tuple, from a method that takes `&self`. Include the adapter in the test module. | `testing::run` in `#[test]` |
| TypeScript | `BankBinding` | An exported interface or class. An array, also for one variable, and no promise. Methods of actions and of reset can return a promise. | `forEachTest` with Vitest |

`Bank` in these names is the type in your code. Go, Java and Kotlin adapters use the
package of the file that declares the type, unless `// @qedo.package` or `package:` names another. In TypeScript the adapter
imports the file with the type, such as `./my-bank` for `my-bank.ts`, so it goes in the same folder. To import another module
of that folder, name it without its extension: `// @qedo.package bank` or `package: bank`. Comments must do so
if none of the files with them has the type, or several have one of its name. The name can have only letters, digits, `_`, `-` and `.`.

A type in Go, Kotlin, Rust or TypeScript cannot have type
parameters, except those with defaults. Rust uses the surrounding
module. The Rust test crate needs `serde_json` and `qedo-trace`. TypeScript imports the public types of `@qedo/trace`, and its function `arg` for
actions with parameters, so the package must also resolve when the tests run. The examples map this import
to the workspace source for testing before a package build.

### Keeping an adapter up to date

Write one adapter for each model. Without `-o` it prints the adapter.
Keep it in a file of its own. Run `qedo bind` with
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

Compile the adapter in the same CI job that runs the tests. `qedo bind` does not read the
bodies of methods, and the compiler finds what it cannot see, such as a method that is not visible
to the test. If a name is a reserved word of the language, wrap that method or type.

If the model [tries several sizes](https://huyz0.github.io/qedo/docs/checking/#sweep), such as `Size in 1..3` below `check:`, the adapter belongs
to the first of them, and the command warns.
