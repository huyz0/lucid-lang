# Native annotations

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

```lucid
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

Put annotations before a declaration at its indentation. Arguments are quoted
strings. Each annotation occupies a logical line. Only locations may repeat.
`@location` accepts a path, a package, a path with a package, or a service URL.
`@bind` takes a name or a file and name. Both apply to models, actors and
actions. `@reset` and `@observe` take one method or endpoint on a model or
actor. `@field` takes a variable's implementation name. `@commit` names the
commit point of an action. `@ignore` takes no arguments and stands alone on
an actor, variable or action. It never removes behavior from model checking.

The core parser stores annotations by declaration start offset. Annotations
have their own spans, so declaration and expression diagnostics keep their
existing locations. Parsing and model checking do not load implementations.

## Finding local sources

Run `lucid locations model.lucid` to list the matching sources at each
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
