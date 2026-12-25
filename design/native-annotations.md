# Native annotations

An annotation is a line in a model that starts with `@` and says where the real code is. It changes
nothing about the model. The lesson [Bind your code](https://huyz0.github.io/qedo/docs/connect/bind/)
shows the first ones, and [Bindings](bindings.md) says what the code may look like.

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

```qedo
@location("../src", package="bank")
@bind("Bank")
@reset("set")
@observe("balances")
model "Bank"

@field("available")
var balance: 0..30 = 30

actor Teller count 2:
    @bind("withdraw")
    @commit("return")
    action debit:
        when balance >= 10
        balance -= 10
```

| Annotation | Before | What it says |
| --- | --- | --- |
| `@location("src")`, `@location(package="bank")`, `@location("src", package="bank")` | model, actor, action | Where the code is: a path, a package, or a path with a package |
| `@location(url="http://localhost:8080")` | model | The URL of a service, for [`qedo service`](#verification-without-application-edits) |
| `@bind("Bank")`, `@bind("Alt.kt", "Alt.debit")` | model, actor, action | The type or the method, alone or with its file |
| `@field("available")` | variable | The field or getter that holds the variable. A proof needs the field. |
| `@ignore` | variable, actor, action | Leave it out of the comparison with the code. `qedo check` still sees it. `qedo bind` needs a method for every action, so there it works for variables only. `qedo prove`, `qedo instrument` and `qedo service` need every variable. |
| `@reset("set")` | model, actor | The method or endpoint that sets the state. For a service only before the model. |
| `@observe("balances")` | model, actor | The method or endpoint that returns the state. For a service only before the model. |
| `@commit("return")` | action | Where the step happens. `"return"` is the only choice, and the default. |

Put an annotation on a line of its own before the declaration, with the same indentation.
Arguments are quoted strings. Only `@location` may repeat, and `@ignore` stands alone.

`qedo check` never reads the code, so it works where the code is missing.

## Finding local sources

Run `qedo locations model.qed` to list the matching sources at each
explicit location. Output includes the model path and declaration line.
The command reads local files only. A URL is a service target, so this
command rejects it.

* `@location("src")` searches below the model's directory. Use a specific
  file to restrict the location. Repeat the annotation for multiple roots.
* `@location(package="com.example")` searches the enclosing roots by
  declared Java, Kotlin or Go package. Rust and TypeScript use matching
  directory components, such as `com/example`. A package name is an exact
  filter. Combine it with a path to limit the search.
* An actor inherits the model roots. An action inherits its enclosing
  roots. Child paths resolve under each inherited directory, or beside an
  inherited file. A package filter is inherited unless explicitly replaced.
* Each explicit location must find a supported file. Results are sorted and
  deduplicated. Directory searches skip build outputs, dependencies and
  symlinks just as inline project discovery does.

## Inspecting local bindings

Run `qedo bindings model.qed` to print a JSON plan without executing
application code. The model name supplies the default host. A model or
actor can override it with `@bind("demo.Bank")`. Reset and observation
methods inherit independently. An action can keep that host and bind a
method with `@bind("withdraw")`, or select another implementation with
`@bind("Alt.kt", "Alt.debit")`. A file argument acts as a location under
the inherited roots and must identify exactly one file. Combining it with
a location on the same declaration is an error.

The report uses qualified actor names and byte offsets for actions.
A null method means the action still needs convention discovery.
Variable names default to their Qedo spelling. Use `@field("total")`
to change the implementation name. Two variables cannot claim one field.
Ignored actors, actions and variables appear under `ignored`. Ignoring an
actor excludes its whole subtree. Keep legacy attachment headers separate
from native annotations.

## Discovery

Run `qedo bindings model.qed --resolve` to select a file and find each
method declaration. With just `@location("src")`, a model named Bank
looks for Bank and maps Teller.debit to debit. Go uses Debit. Conventional
reset and observe methods (Reset and Observe in Go) are included when
present. Tests use one that you do not name only if it is the only method of its name,
if the parameters of reset have the names of the variables, and if observe takes nothing and returns something.
Otherwise they read the fields. Explicit method names must exist, and have no overloads. The definition offset is the
UTF-8 byte position of the method name in the selected source.

Discovery checks direct methods of Java, Kotlin and TypeScript classes
or interfaces, Go interfaces and structs, and Rust traits and structs. It rejects duplicate hosts,
overloads and multiple actions targeting the same method. Narrow a search
with a package-qualified host or a file binding. Field names describe the
expected state mapping. The implementation compiler checks signatures and
visibility when building an adapter.

## Verification without application edits

Add `@location("attached/Bank.java")` directly above the model declaration
in a copy of examples/bank.qed saved as examples/native-bank.qed.
Then run these commands from the repository root.

```sh
qedo bind examples/native-bank.qed
qedo prove examples/native-bank.qed --impl Bank --action Teller.transfer
qedo instrument examples/native-bank.qed --impl Bank --action Teller.transfer --actor-id teller -o Staged.java
```

Generated adapters require a single host and complete action mappings. Without
a method for reset or observation, the adapter
[reads the fields of the type](bindings.md#state), by their `@field` names,
and leaves out variables with `@ignore`. The parameters of reset and the values of an
observation follow the order of the variables in the model. The [results of the methods](bindings.md#refusals)
say whether the code refused. Field aliases identify direct fields for sequential
proofs and trace emission, and JSON keys for services. Proofs and staged
instrumentation select one action and use the existing direct-field
recognizer. They can work without reset or observe methods. The only
supported commit point is the successful return, also the default.
Instrumentation writes a new file. Existing sidecars and comment headers
remain supported separately.

### Proofs from compiler output

Add `--lower` to check the method as the compiler sees it. This accepts
local variables, helpers, early returns, pointers, bounded loops and mutexes,
where the recognizer above needs a fixed shape. It works for Go, Java, Kotlin,
Rust and TypeScript, and uses the compiler of the language: Go 1.25, JDK 17 or
later, `rustc`, or Node.js with the project's `typescript`.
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

`@field` can name a field of a struct stored in the object. Parameters of the
action match the method's by name. The report names the source line of a
counterexample, says whether calls can interleave and lists every assumption.
[Flow programs](flow-format.md) explains what a proof covers and how to add
a language.

For a disposable HTTP test service, annotate the model and action like this.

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

Only `qedo service bank.qed --base-url http://localhost:8080` sends
requests. It resets service state. The origin must match exactly. Use
JSON keys `id` and `accepted` for the actor ID and result. The arguments of an
action with parameters are sent beside the ID, under their names in the model, so
an action of an actor with several copies cannot have a parameter called `id`. The existing
service sidecar supports custom names for the ID and the result.

## Studio

Studio highlights annotation names and reports syntax, argument and
declaration errors through the browser checker. For a model opened from a
[GitHub repository](../web/studio/README.md#open-a-github-repository), it also
finds the method of each action in that repository. For other models it treats
paths and packages as text. It never contacts endpoints.

## Language server

Run `qedo lsp` through an editor's Language Server Protocol client.
Use stdio, the file pattern `*.qed` and language ID `qedo`. Put the
Qedo executable on PATH and open the folder containing both models and
implementation files.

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

The server accepts full-document edits. It publishes parser and type
diagnostics and offers completions after `@`. Clients supporting semantic
tokens can highlight annotations, keywords, strings and integers.
Positions use UTF-16. Editing does not require an implementation checkout.

Use Go to Definition on an action header or its annotation to open the
mapped method declaration. Only that request searches local sources.
The model can have unsaved edits. Implementation files are read from disk.
Navigation needs a local file URI and a workspace root. It accepts relative
paths within the workspace and rejects symlinks, missing sources and
ambiguous methods. HTTP targets are never contacted.
