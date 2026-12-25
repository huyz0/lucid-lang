# Flow programs

`qedo prove --lower` checks a method that already exists against a model
action. It reads what the compiler made of the method, not the shape of its
source, so renaming a variable or moving code to a helper does not matter.
This page describes the format between the compilers and the prover. You need
it to add a language.

```text
source ──▶ translator for the language ──▶ flow program ──▶ qedo-flow ──▶ Z3 or cvc5
                                                 model ────────┘
```

A translator is a program that uses the compiler of its language. The prover,
the crate `qedo-flow`, contains nothing about any language.

| Language | Translator | Reads |
| --- | --- | --- |
| Go | [`tools/lower/go`](../tools/lower/go/main.go), built in | SSA from `golang.org/x/tools/go/ssa` |
| Java, Kotlin | [`tools/lower/jvm`](../tools/lower/jvm/Lower.java), built in | JVM bytecode |
| Rust | [`crates/qedo-lower-rust`](../crates/qedo-lower-rust/src/lib.rs), part of `qedo` | MIR from `rustc` |
| TypeScript | [`tools/lower/ts`](../tools/lower/ts/lower.cjs), built in | the typed syntax tree from `typescript` |

## Add a language

Qedo runs the translator like this:

```text
<translator> <source file> <type> <method>
```

It prints one flow program and exits 0, or explains the problem on standard
error and exits with another code. For a file `bank.xyz` Qedo uses, in order:

1. the program named in `QEDO_LOWER_XYZ`
2. `qedo-lower-xyz` on `PATH`
3. the built-in translator

The translators for Go and the JVM are compiled on first use, which needs Go
1.25 or JDK 17, or a later one. The one for TypeScript needs Node.js. The result is kept in `QEDO_CACHE`, or `qedo` in the user's cache directory. After an upgrade of Go, or for a `go.mod` that asks for another version, the one for Go is compiled again.

Use `qedo prove --flow program.json` to try a program without a translator.
Add a directory with cases to `tools/lower/cases` and run them all:

```sh
python3 tools/lower/check.py target/debug/qedo xyz
```

The prover does not need changes. `@bind` finds methods by their name in the
source, which needs a parser for the language in `conform/attach.rs`.

## Java and Kotlin

The translator looks for class files in `QEDO_JVM_CLASSPATH`, or else in the
build directories of Gradle and Maven above the source. Build a Kotlin project
first. It refuses class files that are older than the source,
unless you set the variable. The proof then lists that as an assumption. A Java source is
compiled on the spot, and needs `QEDO_JVM_CLASSPATH` only if it uses libraries.
Then the variable must name the directory with the project's own compiled
classes, such as `build/classes/java/main`, and the project must be built again
after each change. Jar files in it are not read. A method that calls a library
is supported only if the variable also names a directory with the class files of
that library.

Final fields that hold a `ReentrantLock` or a plain `Object` count as locks of
the object. A call through an interface is followed if one class in the project
implements it. Annotations do not have to be kept in the class files.

## Rust

The translator runs `cargo rustc`, or `rustc` for a file without a package, and
reads the MIR it prints. The format of MIR can change with each compiler. The
tests use the current stable one. An unknown form is unsupported, and never
guessed.

The method must take `&self` or `&mut self`. Rust guarantees that nothing else
uses the object during a call with `&mut self`, so the report says that such
calls cannot interleave.

| In the source | In the model |
| --- | --- |
| `n: i32`, `Cell<i32>`, `AtomicI32` or `Arc<Mutex<i32>>` | `@field("n")` |
| `state: Mutex<State>` with a field `n` | `@field("state.n")` |
| an enum `stage` | `@field("stage")`, the number of the variant, from 0 |
| `Result` and `Option` as results | `Ok` and `Some` accept the call |

The translation covers builds with and without overflow checks. `debug_assert!`
is left out, as in a release build. `usize` has 64 bits.

A function of another crate is assumed to change only what it gets as `&mut`,
and not to panic. The report names each one. Rust guarantees the first part,
except for `unsafe` code. A function that gets a lock, a cell, a function
pointer, or a closure that changes something is unsupported. So are `async`
methods, trait objects of the crate, generic functions that get a number, and
a crate with its own type named like `Mutex` or `Option`.

## TypeScript

The translator uses the package `typescript` that the project has installed, or
the one next to the file named in `QEDO_TYPESCRIPT`. It needs version 5 or 6
and the compiler option `strictNullChecks`. A file with a type error is refused.

JavaScript runs a method without `await` to its end, so calls of it cannot
interleave. Other code could run at an `await`, so a method that reaches one is
unsupported.

| In the source | In the model |
| --- | --- |
| `n: number` or `#n: number` | `@field("n")` |
| a result `boolean` or `Promise<boolean>` | `true` accepts the call |
| a result object with a boolean `ok` or `success` | `true` there accepts the call |

A number is a whole number within 2<sup>53</sup>. A result beyond that is an
error, because JavaScript would round it.

TypeScript does not check types at run time, so some facts are assumptions.
The report lists each one that the proof uses: a number from outside is whole,
an object of a class was made by that class, and a library function changes
only what it gets.

A method that other classes override, a stored function, a decorated method, a
generator and an object given to other code while the model describes it are
unsupported.

## A program

```json
{
  "qedo_flow": 1,
  "entry": "Account.Take",
  "fields": ["n"],
  "functions": {
    "Account.Take": {
      "name": "Take", "file": "account.go", "line": 7, "result": "bool",
      "params": [{"name": "a", "type": "ref"}],
      "blocks": [
        [{"op": "get", "to": "n", "of": "a", "field": "n", "type": "i32", "line": 8},
         {"op": "lt", "to": "low", "args": ["n", {"int": 10}], "line": 8},
         {"op": "branch", "if": "low", "then": 1, "else": 2, "line": 8}],
        [{"op": "return", "value": false, "line": 9}],
        [{"op": "sub", "to": "m", "type": "i32", "args": ["n", {"int": 10}], "line": 11},
         {"op": "put", "of": "a", "field": "n", "type": "i32", "value": "m", "line": 11},
         {"op": "return", "value": true, "line": 12}]
      ]
    }
  }
}
```

`functions` holds the entry method and every function it calls. The names of
the keys are free. The first parameter of the entry method is the object the
model describes. `fields` lists the fields of that object, so that a model
cannot name one that does not exist. A name such as `state.n` allows that part
of a struct, and `state` allows every part. Other parameters match the parameters of the action by name.

`result` says how the method reports whether it accepted the call:

| Result | Meaning |
| --- | --- |
| `bool` | `true` accepts and `false` refuses |
| `error` | null accepts and an object refuses |
| `other` | the result is not compared with the model |

A function may have `atomic`, a sentence that says why calls of the method
cannot interleave. Leave it out if locks are the only reason, since the prover
follows those.

Each block is a list of operations. The last one, and no other, is `jump`,
`branch`, `return`, `fail`, `unsupported` or `unreachable`. Execution starts at block 0.
Registers can change and belong to one call. An operation without `line` uses
the line of its function.

An operand is a register name, `true`, `false`, `{"null": true}` or
`{"int": 5}`. Write the number as a string if it needs more than 63 bits.

A type is `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`, `bool`, `ref`
or `num`. A `num` is a JavaScript number. It does not wrap, and the proof
fails if a result could be larger than 2<sup>53</sup> - 1.

## Operations

These store a result in the register `to`.

| Operation | Fields | Result |
| --- | --- | --- |
| `let` | `value` | the value |
| `add` `sub` `mul` | `type` `args` | the result, wrapped to the type |
| `add-overflows` `sub-overflows` `mul-overflows` | `type` `args` | whether the exact result leaves the type |
| `cast` | `type` `value` | the low bits of the value as another whole-number type |
| `eq` `ne` `lt` `le` `gt` `ge` | `args` | a truth value |
| `compare` | `args` | -1, 0 or 1 |
| `not` | `value` | the opposite |
| `and` `or` | `args` | both or either, without skipping one |
| `get` | `of` `field` `type` | a field of an object |
| `at` | `of` `field` | the address of a struct stored in an object |
| `new` | | a new object with zero in every field |
| `object` | | some object that is not null |
| `unknown` | `type` | any value of the type |
| `unique` | `value` | the same address, or a new object with unknown contents if the address is unknown. Only for references that nothing else overlaps. |
| `escape` | `value` | the same value, after code outside the program got it. From then on that code can change the object and all it refers to, so their fields are unknown. The object the model describes cannot escape. |
| `either` | | true in some builds of the program and false in others. The proof covers both. |

These do not need `to`. Only `call` can have it.

| Operation | Fields | Effect |
| --- | --- | --- |
| `call` | `function` `args` | runs another function |
| `put` | `of` `field` `type` `value` | writes a field |
| `copy` | `from` `of` | replaces the struct at the address `of` by the one at `from` |
| `lock` `unlock` | `of` | takes or releases the lock of an object |
| `assume` | `why` | prints an assumption with the proof |
| `jump` | `to-block` | continues in another block |
| `branch` | `if` `then` `else` | continues in one of two blocks |
| `return` | `value`, optional | ends the call |
| `fail` | `why` | panics or throws. Without `why`, the caught failure continues. |
| `unsupported` | `why` | stops the proof if this can be reached |
| `unreachable` | | leaves out a path the compiler proved impossible |
| `mark` | | makes a report name this line for the next result of the method |

An operation can name a block in `catch`. That block runs next if the
operation fails, or if a function it calls fails without a handler of its own.
Reading or writing a field of null also fails.

The field `*` is the value an address points to. After `at self n`, reading
`*` of the result reads the field `n`.

A translator must not guess. Use `unknown` for a value it cannot express and
`unsupported` for an effect it cannot express. Use `assume` for each fact it
relies on, such as a logging function that changes nothing.

## What a proof shows

The prover follows every path from any state that satisfies the ranges and
invariants of the model. It checks that

- the initial state is valid and the action keeps the ranges and invariants
- the method accepts a call exactly when the action is enabled
- a refused call changes no variable of the model
- an accepted call changes the variables as the action does
- a call the model allows does not fail

A constant that the `check` block sweeps stands for every whole number the
`assume` lines allow. `N in 1..3` bounds the model checker, not the proof.

It does not show

- that other methods keep the invariants. Prove or test each one that writes the fields.
- that the constructor produces the initial state
- that concurrent calls behave as single steps, unless the report says that
  every access holds one lock
- properties other than `always`, which it lists

The prover rejects what it cannot follow, and never counts it as proved.
Loops run up to 32 times. Collections are opaque. Writing a field of the
model through a reference of unknown origin is unsupported, because it might
be the same object.
