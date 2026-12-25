# Native annotations

An annotation is a line in a model that starts with `@`. It says which part of your code belongs to
the next line of the model, like a sticker with a name on it. It changes nothing about the model:
`qedo check` gives the same answer with and without it, and never looks for the code.

The commands that use your code read the annotations: `qedo bind`, `qedo tests --bind`, `qedo prove`,
`qedo instrument` and `qedo service`. If this is new to you, start with the lesson
[Bind your code](https://huyz0.github.io/qedo/docs/connect/bind/). [Bindings](bindings.md) says what the
code may look like.

## Delivery plan

Each row is a separate bounded goal and PR. For each phase, run focused tests,
open a PR, request automatic review, fix findings and CI failures, recheck the
latest commit, merge into main and verify the resulting patch.

| Phase | Tasks | Acceptance tests |
| --- | --- | --- |
| 1. Language | Tokenize @, parse arguments and declaration targets, preserve byte spans and diagnose mistakes. | Parse annotated top-level and actor declarations, reject invalid uses and check a model with missing sources offline. |
| 2. Locations | Resolve file, folder, multiple roots and package references relative to the model. | Find files deterministically, handle nested roots and report missing locations without guessing. |
| 3. Bindings | Map model, actor, variable and action declarations with inherited defaults and explicit overrides. | Test field aliases, different source files, exclusions and conflicting mappings. |
| 4. Discovery | Infer conventional types, fields and methods and explain missing or ambiguous matches. | A location alone is sufficient for a matching API. Multiple candidates require selection. |
| 5. Verification | Connect annotations to adapters, static proofs, staged instrumentation and HTTP replay using existing engines. | Exercise each mode, keep earlier formats working and preserve application sources. |
| 6. Studio | Highlight annotations and show parser and declaration errors. | Work offline without reading application sources, resolving locations or navigating to implementation files. |
| 7. Language server | Provide semantic highlighting, diagnostics, completion and workspace-aware go-to-definition across editors. | Test valid and invalid edits, local source jumps and missing or ambiguous definitions. |

## Syntax

| Annotation | Before | What it says |
| --- | --- | --- |
| [`@location("src")`](#location-where-the-code-is) | model, actor, action | where the code is |
| [`@bind("Shelf")`](#bind-a-type-or-method-with-another-name) | model, actor, action | the name of the type or method in the code, if it is not the one in the model |
| [`@field("inside")`](#field-a-field-with-another-name) | variable | the name of the field in the code, if it is not the one in the model |
| [`@action("take", "Grab")`](#action-an-action-of-a-module) | `use`, actor | the name of the method for an action that comes from a module |
| [`@ignore`](#ignore-do-not-compare) | variable, actor, action, `use` | do not compare this with the code |
| [`@reset("Fill")`](#reset-a-method-that-sets-the-values) | model, actor | the method that sets the values |
| [`@observe("Look")`](#observe-a-method-that-returns-the-values) | model, actor | the method that returns the values |
| [`@commit("return")`](#commit-when-the-step-happens) | action | when the step happens |

The rules for writing them:

- An annotation has a line of its own, directly before the thing that it belongs to, and starts in the same column.
- What stands in the parentheses is text in quotes. Only `@ignore` has no parentheses.
- Several can stand below each other, but `@ignore` stands alone. Only `@location` and `@action` can be there twice.
- If the names are the same, you need no annotation. In Go, an action `take` finds the method `Take`.

The examples below all belong to this Go code. It has a jar, and a shelf where everything has another name:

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

type Shelf struct{ inside, eaten int }

func (s *Shelf) Grab(kid int) bool {
	if s.inside == 0 {
		return false
	}
	s.inside--
	s.eaten++
	return true
}

func (s *Shelf) Fill(inside, eaten int) { s.inside, s.eaten = inside, eaten }
func (s *Shelf) Look() (int, int)       { return s.inside, s.eaten }
```

### `@location`: where the code is

The names in the model and in the code are the same here, so this one line is enough:

```qedo
@location("src")
model "Jar"

var cookies: 0..3 = 3

actor Kid count 2:
    action take:
        when cookies > 0
        cookies -= 1
```

Qedo looks for a type `Jar` in the folder `src` beside the model, and for its field `cookies` and its
method `Take`.

| Write | Qedo looks |
| --- | --- |
| `@location("src/kitchen.go")` | in this file |
| `@location("src")` | in this folder and all folders in it |
| `@location(package="kitchen")` | in the package `kitchen`, in the folder of the model and all folders in it |
| `@location("src", package="kitchen")` | in the package `kitchen` below `src` |
| two lines with `@location` | in both places |
| `@location(url="http://localhost:8080")` | nowhere: this is the address of a service, for [`qedo service`](#a-service) |

Before an actor or an action, a path starts at the place that the model names. With `@location("src")` before the model,
`@location("kitchen.go")` before an action means `src/kitchen.go`.

### `@bind`: a type or method with another name

Before the model or an actor, it names the type. Before an action, it names the method:

```qedo
@location("src")
@bind("Shelf")
model "Jar"

var inside: 0..3 = 3
var eaten: 0..3 = 0

actor Kid count 2:
    @bind("Grab")
    action take:
        when inside > 0
        inside -= 1
        eaten += 1
```

Before an action, you can also name the file, the type and the method in one line. The path starts at the `@location` of the model:
`@bind("kitchen.go", "Shelf.Grab")`. If two packages have a type with this name, write the package too: `@bind("kitchen.Shelf")`.

`qedo bind` needs all actions of a model in one type. `qedo prove` looks at one action, so there each can have its own.

### `@field`: a field with another name

The jar in the model has `cookies`, and the shelf in the code has `inside`:

```qedo
@location("src")
@bind("Shelf")
model "Jar"

@field("inside")
var cookies: 0..3 = 3
var eaten: 0..3 = 0

actor Kid count 2:
    @bind("Grab")
    action take:
        when cookies > 0
        cookies -= 1
        eaten += 1
```

It can also name a method that only returns the value, called a **getter**. A [proof](#proofs-from-compiler-output) needs the field itself.
Two variables cannot have the same field.

### `@action`: an action of a module

A model can use the actions of another file, a [module](modules.md). They are bound like those of the model
itself. Say this file is `kids.qed`:

```qedo
model "Kids"

var cookies: 0..3 = 3

actor Kid count 2:
    action take:
        when cookies > 0
        cookies -= 1
```

The shelf in the code calls this action `Grab`. Write that before the `use`, with one line for each action
that has another name in the code:

```qedo
@location("src")
@bind("Shelf")
model "Jar"

@action("Kid.take", "Grab")
use "kids.qed" as K with cookies = inside

var inside: 0..3 = 3
```

- `Kid.take` is the action `take` of the actor `Kid` in the module. An action without an actor is just `take`.
- If `kids.qed` uses a module too, begin with the name that it has there, as in `@action("Inner.take", "Grab")`.
- Annotations in the file of the module do not count.

An actor of your model can [take the place](modules.md#taking-the-place-of-an-actor) of one in the module. Then
write its actions before that actor. Its `@location` and `@bind`, or its `@ignore`, count for them too:

```qedo
@location("src")
@bind("Shelf")
model "Jar"

use "kids.qed" as K with cookies = inside

var inside: 0..3 = 3

@action("take", "Grab")
actor Kid is K.Kid
```

An action that you write in your model yourself has [`@bind`](#bind-a-type-or-method-with-another-name) instead.

**Watch out:** `qedo prove` [cannot prove a model with a module](modules.md#limits) yet.

### `@ignore`: do not compare

Sometimes the model counts something that the code does not have. The jar in the code has no `eaten`:

```qedo
@location("src")
model "Jar"

var cookies: 0..3 = 3
@ignore
var eaten: 0..3 = 0

actor Kid count 2:
    action take:
        when cookies > 0
        cookies -= 1
        eaten += 1
```

`qedo check` still sees `eaten`. But a test cannot find a mistake in it.

**Watch out:** `qedo bind` needs a method for every action, so there `@ignore` is for variables.
`qedo prove`, `qedo instrument` and `qedo service` need every variable.

Before a `use`, it leaves out the actions of the module, except those of an actor that takes the place of one there.
`qedo bind` accepts that only if none is left out.

### `@reset`: a method that sets the values

You need this only if the model can begin in several ways. The test then calls the method with the values that it wants:

```qedo
@location("src")
@bind("Shelf")
@reset("Fill")
model "Jar"

var inside: 0..3 = any
var eaten: 0..3 = 0

actor Kid count 2:
    @bind("Grab")
    action take:
        when inside > 0
        inside -= 1
        eaten += 1
```

The method takes one value for each variable. The names of its parameters decide which is which, or else the
order of the variables in the model. If the model always begins in the same way, each test makes a new object instead.
[State](bindings.md#state) has more about both.

### `@observe`: a method that returns the values

After each step, the test compares the values. It reads the fields by itself, so you rarely need this.
Use it if the values are not in fields. The method returns them in the order of the variables in the model:

```qedo
@location("src")
@bind("Shelf")
@observe("Look")
model "Jar"

var cookies: 0..3 = 3
var eaten: 0..3 = 0

actor Kid count 2:
    @bind("Grab")
    action take:
        when cookies > 0
        cookies -= 1
        eaten += 1
```

**Watch out:** the names do not matter here, only the order. If two variables have changed places, the tests fail.

`@observe` does not work together with `@ignore`.

### `@commit`: when the step happens

`@commit("return")` says that the step has happened when the method returns with a yes. That is what Qedo takes anyway,
and nothing else is possible yet. So you never need this line.

### A service

If your program is a service that answers over HTTP, the annotations name addresses in place of methods:

```qedo
@location(url="http://localhost:8080")
@reset("POST /test/reset")
@observe("GET /balances")
model "Bank"

@field("fromBalance")
var alice: 0..30 = 30
@field("toBalance")
var bob: 0..30 = 0

actor Teller count 2:
    @bind("POST /transfer")
    action transfer:
        when alice >= 10
        alice -= 10
        bob += 10
```

`@field` is the name of the value in the JSON that the service reads and writes. `@reset` and `@observe`
can stand only before the model.

**Watch out:** the next command sends real requests, and it deletes what the service has stored. Use a service that is only for tests:

```sh
qedo service bank.qed --base-url http://localhost:8080
```

The address must be exactly the one in the model. [External HTTP services](attached-models.md#external-http-services)
shows what the requests and answers look like. With annotations, the number of the teller is called `id` and the answer
is `{"accepted":true}` or `{"accepted":false}`. The arguments of an action are sent beside `id`, under
their names in the model, so an action of an actor with several copies cannot have a parameter called `id`.

An action of a module gets its address with `@action("take", "POST /take")`. Its arguments have the name of the
module in front, such as `K.n`.

## Finding local sources

To see which files Qedo finds at each `@location`, run:

```sh
qedo locations jar.qed
```

It prints the line of the `model`, `actor` or `action` below the `@location`, and the file:

```
jar.qed:2 /home/ana/party/src/kitchen.go
```

- A path starts at the folder of the model, and not at the folder where you run the command.
- Each `@location` must lead to a file with code, or the command stops.
- It leaves out folders that hold no code of yours, such as those for build results and dependencies, and does not follow links to other folders.
- `package` is the exact name that stands in a file of Go, Java or Kotlin. For Rust and TypeScript it is a folder: `com.example` means `com/example`.
- An actor takes over the places of the model, and an action those of its actor. A `package` holds there too, until they name another.

## Inspecting local bindings

To see what each action is connected to, run:

```sh
qedo bindings jar.qed --resolve
```

It prints JSON for programs, but you can read it too:

```json
{"actions":{"Kid.take":{"commit":null,"definition":81,"files":["/home/ana/party/src/kitchen.go"],
  "host":"Jar","method":"Take","observe":null,"offset":76,"reset":null}},
 "fields":{"cookies":"cookies"},"ignored":[]}
```

| Part | What it says |
| --- | --- |
| `host`, `method` | the type and the method of this action |
| `files` | where they are |
| `reset`, `observe`, `commit` | what the annotations of the same name say, or `null` |
| `fields` | the field of each variable |
| `ignored` | what has an `@ignore` |
| `offset`, `definition` | where the action is in the model and the method is in the code, counted in bytes from the start of the file |

Without `--resolve`, the command only reads the annotations. It then leaves out the methods that it would have to look for.
Neither form runs your code.

## Discovery

**Discovery** is how Qedo finds what you did not name:

| What | Where Qedo looks |
| --- | --- |
| the type | a type with the name of the model |
| the method of an action | a method with the name of the action, in Go with a capital: `Take` |
| the field of a variable | [a field or getter](bindings.md#state) with the name of the variable |
| a method that sets the values | `reset`, in Go `Reset`. Tests use it only if its parameters have the names of the variables. |
| a method that returns the values | `observe`, in Go `Observe`. Tests use it only if it takes nothing and returns something. |

It stops with a message if it finds nothing, or if it cannot choose:

| Qedo says | What to do |
| --- | --- |
| `missing method Jar.Grab` | Name the method with `@bind`, or with `@action` if the action comes from a module. Or correct the name. |
| `no matching source for @location` | Correct the path. It starts at the folder of the model. |
| `provide exactly one attachment` | The model has no annotation yet. Begin with `@location`. |

- Two types with the same name: name the file in `@location`, or write the package too.
- Two methods with the same name (overloads): bind a small method with a name of its own.
- Two actions cannot share one method.

It finds methods in classes and interfaces of Java, Kotlin and TypeScript, in structs and interfaces of Go, and in
structs and traits of Rust. It does not find those that a type inherits.

## Verification without application edits

With annotations, all of these work without a change to your code. For example, write
`@location("attached/Bank.java")` directly before `model` in a copy of
[`examples/bank.qed`](../examples/bank.qed), save it as `examples/native-bank.qed`, and run from the root of the repository:

```sh
qedo bind examples/native-bank.qed
qedo prove examples/native-bank.qed --impl Bank --action Teller.transfer
qedo instrument examples/native-bank.qed --impl Bank --action Teller.transfer --actor-id teller -o Staged.java
```

| Command | What it does | What it needs |
| --- | --- | --- |
| `qedo bind` | writes the [adapter](bindings.md) for generated tests | one type with a method for every action |
| `qedo prove` | [proves](#proofs-from-compiler-output) that one method follows its action | the program [Z3](https://github.com/Z3Prover/z3) on your PATH, and the fields of all variables. It works without `reset` and `observe`. |
| `qedo instrument` | writes a copy of the file in which one method also [logs its steps](attached-models.md#runtime-instrumentation) | the fields of all variables, and `--actor-id` with the variable that holds the number of the copy |

`qedo prove` without `--lower` and `qedo instrument` accept only models with two variables, and methods of a [very simple shape](attached-models.md#static-proofs).

### Proofs from compiler output

Add `--lower`, and Qedo proves the method as the compiler sees it. This accepts nearly ordinary code:
local variables, calls of other methods, early returns, pointers, loops with an end and locks.
It works for Go, Java, Kotlin, Rust and TypeScript, and needs Z3 and the compiler of the language: Go 1.25, JDK 17 or
later, `rustc`, or Node.js with the package `typescript`, version 5 or 6, in your project. The lesson
[Prove a method](https://huyz0.github.io/qedo/docs/connect/prove/) shows it step by step.
[Build Kotlin first](flow-format.md#java-and-kotlin).

```qedo
@location("account.go")
@bind("Account")
model "Account"

const LIMIT = 3

@field("n")
var n: 0..LIMIT = 0
@field("waiters.len")
var waiting: 0..LIMIT = 0

@bind("Take")
action take(k: 0..LIMIT):
    when waiting == 0 and n + k <= LIMIT
    n += k
```

```sh
qedo prove account.qed --lower --action take
```

`@field` can also name a field inside of another one, as `waiters.len` here. The parameters of the
action and of the method belong together if they have the same name. The report names the source line of a
counterexample, says whether calls can interleave and lists every assumption.
[Flow programs](flow-format.md) explains what a proof covers and how to add
a language.

## Studio

Studio colours annotations and shows mistakes in them while you type. For a model opened from a
[GitHub repository](../web/studio/README.md#open-a-github-repository), it also
finds the method of each action in that repository. For other models it does not look for the code.
It never sends anything to a service.

## Language server

A **language server** is a program that helps your editor to understand a language. Qedo's is `qedo lsp`. For VS Code,
there is an [extension](https://huyz0.github.io/qedo/docs/vscode/) that starts it. Other editors need the program `qedo` on the
PATH, and a few lines of setup.

| In the editor | What you get |
| --- | --- |
| while you type | mistakes in the model, with the place |
| after `@` | the list of annotations |
| **Go to definition** on an action or its annotation | the method in your code |
| colours | for annotations, keywords, texts and numbers |

For example, in Neovim with the built-in LSP client, add this to init.lua.

```lua
vim.filetype.add({ extension = { qed = "qedo" } })
vim.api.nvim_create_autocmd("FileType", {
  pattern = "qedo",
  callback = function()
    vim.lsp.start({
      name = "qedo",
      cmd = { "qedo", "lsp" },
      root_dir = vim.fs.root(0, { ".git" }) or vim.fn.getcwd(),
    })
  end,
})
```

For Helix, add these entries to languages.toml.

```toml
[language-server.qedo]
command = "qedo"
args = ["lsp"]

[[language]]
name = "qedo"
scope = "source.qed"
file-types = ["qed"]
roots = [".git"]
comment-token = "#"
language-servers = ["qedo"]
```

Open the folder that holds both the models and the code. **Go to definition** finds the actions that stand in the model itself, not those of a module. It looks for the code only when you ask for it, and
only inside of that folder. It reads the code as it is saved on the disk, and the model as it is in the editor. It does not
follow links to other folders, and never contacts a service. Everything else works without the code.

For the author of an editor plugin: the server talks over stdio, takes whole documents, counts positions in UTF-16, and uses the
language ID `qedo` for `*.qed`.
