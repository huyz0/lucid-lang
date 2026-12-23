# Changes

Notable changes to Qedo, newest first. Versions follow [Semantic Versioning](https://semver.org); before 1.0, a minor version may change the language or the command line.

## Unreleased (0.0.1)

The first release: the parser, the checker, the `qedo` command, the language server, Qedo Studio, the drawing tools, and the libraries that check Java, Kotlin, Go, Rust and TypeScript code against a model.

If you used the repository before this release, these names, results and rules changed.

### The name

- The language was called Lucid. It is now Qedo, model files end in `.qed`, and the command is `qedo`.
- Everything else that carried the old name follows: `@qedo.` annotations, `QEDO_` environment variables, the crates, the npm, Go and Java packages, and the `"qedo"` key of log records. The old names no longer work. To move a project, rename its `.lucid` files and replace `lucid` in annotations, imports and logs.

### Verdicts that were wrong

- A run may now stop for good where only unfair steps are possible: `(unfair)` steps, all steps of a `may pause` actor, crashes, restarts, and losing or duplicating a message. The checker used to force one of them, so rules such as `eventually x` could wrongly pass. If such a rule now fails with "nothing more happens", make the step that must happen fair, or change the rule. Rules with `eventually`, `leads to`, `until`, `next` or `pending when` can change. Rules about single states or steps, state counts and deadlock checks give the same results as before.
- These rules, and `(progress)`, no longer fail because of a fair step that leaves the `int` range or hits an error. The checker took that step as impossible, so it reported runs that stay there or go round without it.
- A `possible` rule or a scenario no longer fails when it was not found in a check that explored only a part, for example because of a time limit. The result is now undecided, and `qedo check` exits 3.
- A property that uses `was` or `last step is` through a `def` is now checked at every step. It used to look only at single states, so `never shrank` held whatever the model did.
- Every choice of a `pick` in a monitor is explored, not only the first.
- `conserved` of a value that names an actor copy no longer holds just because symmetry reduction treats the copies as one, and the order of `A - {me}` is no longer lost to it.
- A model whose `assume` conditions rule out every initial state is an error. All its properties used to hold.
- `on M from inbox` for a channel with a queue per copy is an error that asks which queue. It used to read the first copy's.
- A pool copy goes back to its pool with every one of its initial values, not only the first.
- Leaving the `int` range is no longer reported as a deadlock.
- A pass through a `loop` ends a step even if no `case` of its last `match` fits, or its last `for` has nothing to go through. The check used to run forever.
- For `actor Helper in Client`, `client == helper` is true like `helper == client`, which it was not. For `actor Client in Ids`, `me in m` finds the key `me.id` of a map, as `m[me]` and `me in ids` do.
- `qedo induct` tells a copy of an actor from the id of what it is for, and takes no copy of `Helper in Client` where a type wants a `Client`, as `qedo check` does. It could prove rules about such values that are wrong.
- `qedo induct` goes through the set of a `for` in the order of its values, each once, as `qedo check` does. It used to take the items of `{b, a}` as written, so a rule about the last one could be proved though it was wrong.
- Studio no longer marks a property as holding when the check stopped early. It says that no failure was found so far.
- A model with `may pause` no longer gets a note that its copies are still fair. They were already unfair, as the option asks. The note about lossy channels no longer suggests `process (strongly fair)` for such an actor, where it has no effect.
- `ignore x` together with `engine simulate` no longer crashes. Simulated runs now tell states apart by every variable, so each run shown is real.

### Mistakes that are now errors

- Comparisons that can never be true (`light == 3`), and patterns that never match (`on Pong` from a channel that only carries `Ping`).
- `p is at label` and `P.step` when the step belongs to another actor.
- `was` and `last step is` where only one state is looked at: `always possible`, `conserved`, `assume`, `done when`, `explore only where`.
- Constants, types and sizes that call a `def`. They used to become `none`.
- More than 1000 operators in one line, and types nested more than 64 deep. Very long ones used to crash the checker.

### Added

- Checks of large models need less memory. The steps between states are stored only when a rule follows them: temporal rules, `always possible`, scenarios, patterns such as `never (A then B)`, and `conserved` when runs start with different values. Raft with 5 million states takes 443 MB instead of 762 MB without its `always possible` rule.
- `--disk` now saves memory: it keeps states and steps in files. For rules about single states and steps, only a hash table of 11 to 21 bytes per state grows in memory. The same Raft check finishes with 260 MB of memory. It used to need as much memory as without `--disk`.
- `skip orders on` in a `check` block, or `qedo check --skip-orders`, follows steps that have nothing to do with each other in one order only (partial-order reduction). It works for rules about single states, deadlocks and errors. Five workers that each prepare alone before taking a lock need 132 states instead of 14,256. Models where every step touches shared state gain little, so it is off unless you ask for it.
- A note when a property holds only because its condition never happens.
- A note when a fair process may wait forever on a lossy channel.
- `qedo check` exits 3 when nothing failed but states or time ran out first.
- `qedo --version`.
- `qedo mcp` lets AI agents check models, walk through runs, prove rules, compare logs and read about the language, over the Model Context Protocol.
- The extension for VS Code checks models, steps through runs, marks steps that never happen and draws diagrams. It has the `qedo` command in it.
- `qedo lsp` gives editors an outline of a model.
- `qedo dap` steps through a run of a model in any editor that speaks the Debug Adapter Protocol: forwards, back, to breakpoints, or another way at any state.
- `qedo check --json` says which actions, handlers and process steps happen, under `coverage`.
- Studio opens models from public GitHub repositories, and links can point to one. For models with annotations it shows which method in the repository implements each action.
- `qedo bindings --resolve` skips files that do not mention the type, so a broken one no longer stops it.
- Studio opens the example named in its address, such as `#example=transfer`, or the model that the address carries.
- `qedo prove --lower` proves methods that already exist in Go, Java, Kotlin, Rust and TypeScript, from what their compiler makes of them.
- `qedo induct` proves rules for any number of actors.
- `use "lock.qed" as Lock with N = 3` puts the declarations of another file into a model, and `actor Client is Lock.Owner` takes the place of an actor in it.
- `use "library/quorums" as Q` gives a model ready definitions. `qedo library` lists the parts: quorums, clocks and graphs.
- `enabled A` asks in a property whether a step can happen now, `fold t from 0 for x in S: t + x` goes through a collection, and `choose x in S: P` is the first value that fits.
- `refines "simple.qed" where x means …` checks that a model follows a simpler one, which can have actors with variables and processes. With `(progress)`, what must happen there must happen here too.
- `qedo patterns` has eight simpler models to follow.
