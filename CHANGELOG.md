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
- With symmetry reduction, a rule about steps, such as one with `was`, is checked at every step. It could hold or miss a step where an action chooses a copy, as in `action Assign(to: Client)`: a step to another copy could count as one to the same copy. A failing run now always ends with a step that breaks the rule.
- A run shown with symmetry reduction could have an impossible step with three or more copies that are keys of a map, two actors that refer to each other, or many copies. With `ignore history`, a run could show values of `history` that it never had.
- `conserved` of a value that names an actor copy no longer holds just because symmetry reduction treats the copies as one, and the order of `A - {me}` is no longer lost to it.
- `h.x = …` where `h` is a variable, list element or field that holds an actor copy now changes that copy. It used to report that `h.x` has the wrong type.
- A model whose `assume` conditions rule out every initial state is an error. All its properties used to hold.
- `on M from inbox` for a channel with a queue per copy is an error that asks which queue. It used to read the first copy's.
- A pool copy goes back to its pool with every one of its initial values, not only the first.
- Leaving the `int` range is no longer reported as a deadlock.
- `qedo induct` tells a copy of an actor from the id of what it is for, and takes no copy of `Helper in Client` where a type wants a `Client`, as `qedo check` does. It could prove rules about such values that are wrong.
- `qedo induct` goes through the set of a `for` in the order of its values, each once, as `qedo check` does. It used to take the items of `{b, a}` as written, so a rule about the last one could be proved though it was wrong.
- For `actor Client in Ids`, `me in m` finds the key `me.id` of a map, as `m[me]` and `me in ids` do.
- `values(m)` is `[]` for an empty map that was written `{}`. It used to be an error.
- A message with a name that has a value, as in `for each v in …: never (A receives Hi(n: v))`, is now one with that value. The name can come from `for each`, `all`, `some`, a set, a `for`, a parameter of a `def`, or `A[p]` in `A[p] receives Hi(n: p)`, where it is the number (or key) of the copy. It used to be any message, so rules could wrongly fail, and `possible` rules wrongly hold.
- Studio no longer marks a property as holding when the check stopped early. It says that no failure was found so far.
- Symmetry reduction no longer treats copies as one when a step sends to the queue of a numbered copy, like `inbox[1]`.
- A model with `may pause` no longer gets a note that its copies are still fair. They were already unfair, as the option asks. The note about lossy channels no longer suggests `process (strongly fair)` for such an actor, where it has no effect.
- Symmetry reduction no longer treats copies as one when they are the keys of another actor, as in `actor Desk in Clerk`.
- In `some` and `all`, an error for one value no longer counts if another value decides the result. It used to depend on the order of the values, and with symmetry reduction on the order of the copies.
- Symmetry reduction no longer treats copies as one when a map takes the last of several copies for a key, as in `{0: p for p in P}`.
- A `loop` in a process no longer runs two passes in one step, or forever, when its body ends in a `match` or `for` of which only some ways through reach a `then`.
- `==` between copies of two actors, one of them the key of the other, no longer depends on the side.
- A restart gives a variable with `= any of {me}` the name of the copy again, as at the start, if its type has names.
- Every message of a `lossy` or `duplicate` channel can be lost or repeated. In `[A, B, A]`, only the first `A` could be.
- A constant can go through copies of an actor, as in `K in {A[1], A[2]}`. It used to crash the checker. Records in such values keep their fields. A check could mix them up.
- The order of records in a set, as `first` and `choose` go through them, no longer depends on what the model uses first. Records are compared field by field, in the order in which the names of fields first appear in the types. A name that is an enum value too comes before the others.
- `ignore x` together with `engine simulate` no longer crashes. Simulated runs now tell states apart by every variable, so each run shown is real.
- `engine simulate` (`--simulate`) no longer crashes on some models whose interchangeable copies of actors start with `any` values.
- A `then` in one branch of an `if` or `match` no longer ends the names of the other branches. Using such a name there was an error.
- A `when` after an `if` or `match` whose branches all end their step is no longer an error.
- When both branches of an `if` end with a `then` of a different name and the same step follows, a process is now only at the name that it came by. It used to be at both, so a rule about one of them saw the other's states too, and `(progress)` on one counted for both.
- `x.lo = 1` or `x[0] = 1`, where the type of `x` is a constant set of records, tuples, lists or maps, is now allowed when the whole new value is in the set. It used to look for the 1 itself in the set, so it reported errors that were none, and a set such as `{Cfg { lo: 0 }, 3}` let `x.lo = 3` pass.
- A constant set of copies, as in `const Some = {A[red]}`, can now be a type when `A` is an `actor A in S`. A set of tuples, lists, sets or maps with elements of `S` now takes copies inside such values too, as `S` itself does.
- A message that names a copy of an `actor A in S` only by its element, as in `on Hi(red) from net`, `S sends Hi(from: red)`, `case red:` or `ignore red`, now matches the copy `A[red]`. It never matched, so the handler never ran and `never` rules held whatever was sent.
- A `match` on a parameter of an action, or on the name of a `pick` or `for` that goes through a type, a constant or a variable, with a case for every value is now complete, as for a variable. When every case ended in `then`, a `when` after it was an error, and a loop took one more step that did nothing.
- The documents disagreed on when code should log a step. It is before the lock is released, not after: two events that are logged later can swap, so a correct run may fail `qedo verify` and a mistake may pass.
- Studio opens the report of `qedo verify --studio` for a log with an `init` event, a single actor or an action outside actors. It used to refuse the file.
- `qedo tests` gives variables under `ignore` the values that the steps of the test lead to. A test could mix the values of different runs, so correct code failed it. A test ends where the next step is not possible with the real values, and another one covers that step.
- A definition can be called `next` in the file that declares it. `next(x)` was always read as a rule about the next step.
- `qedo check model.qed | head` no longer ends with an error of its own when `head` stops reading.
- `qedo verify` finds an event after other text in brackets, as in `12:00 [main] INFO {"qedo": …}`, and after color codes. It used to skip the rest of such a line without a word, so a mistake in it went unseen.
- `qedo verify` tells about an event that it cannot read, because its record holds `NaN` or was cut off. It used to skip it without a word. With `--complete` this is now an error.

### Mistakes that are now errors

- `qedo verify` refuses an event with more than one of `step`, `init` and `end`. `init` used to win. `end` is new: a record that already had a field of that name in its `qedo` object needs another name for it.
- `qedo verify` refuses a run in which two events have the same `seq` or only some steps have one (exit 2). It used to guess the order, so a correct run could fail and a wrong one pass. Share one tracer in a run, and name the runs if a log holds several. An `init` event may go without `seq`: it comes before the numbered steps.
- Comparisons that can never be true (`light == 3`), and patterns that never match (`on Pong` from a channel that only carries `Ping`).
- `p is at label` and `P.step` when the step belongs to another actor.
- `was` and `last step is` where only one state is looked at: `always possible`, `conserved`, `assume`, `done when`, `explore only where`.
- A name from one event of a pattern that is used in another, as `k` in `never (A receives Hi(n: k) then A receives Hi(n: k))`, and a name that is set twice in one event. The values were never compared.
- A message that compares a copy of an actor with a number, as in `never (A[p] sends Hi(from: p))`. Write `Hi(from: A[p])`. For the values of `for each` it is a note, because others may fit. In a monitor, `if p == holder:` with such a `p` and a copy `holder` is an error too.
- A number compared with a copy of an actor through a parameter of a `def` or an action, or a name of a `for` or `pick`: `def mine(p: 1..2) = p == holder`. It was false for every number, without a word. A step that the actor of a parameter does not have (`p.Hop`, `p is at label`) is an error too.
- A monitor that changes a variable of an actor copy (`P[1].x = 1`), or that uses `send`, `broadcast` or `spawn`.
- A constant that `check:` sweeps twice. Only the values given last were used.
- A timer whose range has no 0 (`timer t: 1..3`). It counted down to 0 all the same.
- Constants, types and sizes that call a `def`. They used to become `none`.
- A negative `max` of a channel. It used to count as 0.
- A `let` or `pick` from before a `loop`, or before a `for` that contains a `then`, that is used inside of it. Its value was gone when the body ran a second time.
- A `when` after a change and a `for` whose body ends the step, unless it is clear that the `for` has something to go through. With nothing to go through, the `when` comes late in the same step.
- More than 1000 operators in one line, and types nested more than 64 deep. Very long ones used to crash the checker.

### Added

- A deadlock now says what each one waits for: ``Phil[1] at take_second waits for `free(right(me))` (line 12), but holder[2] = Phil[2] since step 2 (Phil[2])``. If every value in the lines of some copies is about the next one in a circle, a last line names them. In `qedo check --json`, these lines are `waiting` in the trace. `explore` of `qedo mcp`, the Inspector in Studio, the VS Code extension and `QedoViewer` of `@qedo/react` show them too.
- When a rule with `eventually`, `leads to` or `(progress)` fails, lines below the run name what could happen in the part that repeats but never does, and why nothing forces it: ``Bake could happen while this repeats, but it is `(unfair)`, so nothing forces it``. In `qedo check --json`, they are `waiting` in the trace too.
- When such a rule holds only because of fairness, a line below it says which one it needs: `relies on fairness: Eat and Bake happen some day if they stay possible`. In `qedo check --json`, it is `relies` in the result, and in Studio it shows after a click on the rule.
- When a `possible` rule fails, `qedo check` says which of its parts is never true, or never together with the parts before it. For a scenario it says how far a run gets, as in ``a run can get to `Eat then Eat`, but `Bake` never follows``. Below `Never happened`, it says what each step waits for: ``Bake always waits for `jar == 0` (line 10)``. In `qedo check --json`, that is `why` under `coverage`. Only a complete check gives these reasons. The `coverage` no longer says that the first step of a process happened when only an action of the same actor did.
- `pick v from S weighted {a: 9, b: 1}` now makes simulated runs take `a` nine times as often as `b`. The weights were accepted before but had no effect. A weight that is not a whole number from 1, or that depends on the state, is an error, and a weight for a value that is never picked gives a note.
- `qedo.Explore` in the Go library, `explore` in the Rust one, `Explore` in the one for Java and Kotlin, and `explore` in `@qedo/trace/explore` for TypeScript look for races. They run calls in every order that their checkpoints allow, check each run against the model with `qedo verify --complete`, and fail the test with the simplest order that breaks it. They replace a loop over `qedo schedules`, `Replay` and `verify`.
- Logs can show when an event is missing. An event `{"end": true, "state": …}` ends a run and gives its final state, which the logged steps must explain. The libraries write it with `end()` (`End()` in Go). `qedo verify --complete` fails a run without `init` or `end`, or with a number left out of its `seq`. Without the flag, such a number is a note.
- `qedo verify` prints a note when a step was logged without any of the shared variables that it changes, because a lost update could pass there unseen.
- Checks of large models need less memory. The steps between states are stored only when a rule follows them: temporal rules, `always possible`, scenarios, patterns such as `never (A then B)`, and `conserved` when runs start with different values. Raft with 5 million states takes 443 MB instead of 762 MB without its `always possible` rule.
- `--disk` now saves memory: it keeps states and steps in files. For rules about single states and steps, only a hash table of 11 to 21 bytes per state grows in memory. The same Raft check finishes with 260 MB of memory. It used to need as much memory as without `--disk`.
- `--time-limit` stops in the middle of a state whose steps have millions of choices, also with `--disk` and `--simulate`. It used to finish them first. With `--disk` it also stops between two states, no longer only after thousands of them. Checking a state with hundreds of thousands of steps is much faster.
- `skip orders on` in a `check` block, or `qedo check --skip-orders`, follows steps that have nothing to do with each other in one order only (partial-order reduction). It works for rules about single states, deadlocks and errors. Five workers that each prepare alone before taking a lock need 132 states instead of 14,256. Models where every step touches shared state gain little, so it is off unless you ask for it.
- The library for Java and Kotlin, and its example, also build with Gradle 9, and with it on Java 25.
- A note when a property holds only because its condition never happens.
- A note when a fair process may wait forever on a lossy channel.
- `qedo check` exits 3 when nothing failed but states or time ran out first.
- `qedo --version`.
- `qedo mcp` lets AI agents check models, walk through runs, prove rules, compare logs and read about the language, over the Model Context Protocol.
- The extension for VS Code checks models, steps through runs, marks steps that never happen and draws diagrams. It has the `qedo` command in it.
- `qedo lsp` gives editors an outline of a model.
- `qedo dap` steps through a run of a model in any editor that speaks the Debug Adapter Protocol: forwards, back, to breakpoints, or another way at any state.
- `qedo tests … -o tests.json --bind binding_test.go -- go test ./...` takes a model to a passing or failing test in one command: it writes the cases and the adapter, then runs your tests in any language. It fails if a generated test did not run. With `--check` it fails if one of the files is old, for use in CI.
- `qedo tests -o` refuses to replace a file that is not a file of test cases. It used to replace anything, even the model.
- `qedo bind -o` replaces an adapter that it wrote before, so you can run it after each change of the model. It refuses to replace any other file. For code with `// @qedo.` comments it used to replace files written by hand too. With `--check` it writes nothing and exits 1 when the adapter is old, for use in CI.
- `qedo check --json` says which actions, handlers and process steps happen, under `coverage`.
- Studio steps through runs too. **Debug** beside a rule follows its run, forwards and back, with breakpoints, every value and the steps that could happen instead. It is the debugger of `qedo dap`, as part of the page.
- Studio opens models from public GitHub repositories, and links can point to one. For models with annotations it shows which method in the repository implements each action.
- `npm start` in `web/studio` runs Studio on your own computer. It needs only Node.js, and works offline after the first start. It also opens private GitHub repositories, with the sign-in of `gh`, and Bitbucket Cloud repositories, with the sign-in of `twg`.
- Generated tests and bindings work for actions with parameters, such as `action take(n: 1..2)`. Each step of a test carries its arguments, `--cover` and `--negative` use every set of them, and the adapter of `qedo bind` passes them to the method. The arguments used to be left out.
- `qedo prove`, `qedo instrument` and `qedo service` accept a model whose name is not one word, as `qedo bind` does.
- Annotations also reach the actions that a model has from a module. Those with the name of their method need nothing, and `@action("take", "Fetch")` before the `use`, or before an actor with `is`, names another method. `qedo bind` used to stop at such a model.
- Adapters for TypeScript import the file with the type by themselves, also with a mapping file or with comments in the code, so `--package` and `@qedo.package` are needed only for another module, or if the comments are not in the file with the type. Names such as `my-jar.ts` and `jar.service.ts` work.
- `qedo prove --lower` compiles its translator for Go again after an upgrade of Go. The old one could not read the new standard library. The one for Java and Kotlin also runs on an older Java than the one that compiled it.
- `qedo bind` works with structs in Go and Rust, and with methods that do not return true or false. An `error`, `Err`, `None` or exception is a refusal too, and methods without a result are checked by the state. Models can have a name of several words (in comments, write `_` for each character that is not a letter or digit), and Go, Java and Kotlin adapters take the package from the source.
- `qedo bind` matches the arguments of an action with the parameters of the method by name, so their order may differ. It stops where the names do not say what goes where, instead of passing them in the order of the model. Methods may leave out the number of the actor's copy, take a `context.Context` (Go), have optional parameters, and use other types of numbers, such as `uint8`, `long`, `bigint` or `usize`. The method of reset may use such types too, and takes the state by name if every variable has a parameter of its name.
- `qedo bind` needs no methods that set and return the state. It reads fields, properties and getters with the names of the variables, of any type: lists, sets, maps, records and `none` too. `// @qedo.field now helping` names a field that is called differently, and `// @qedo.ignore helped` leaves a variable out of the tests. The lines `reset`, `observe` and `state` are optional if the model starts in one state.
- `qedo bind` works with actors that have names, such as `actor Kid in Name` with `type Name = ana | ben`, and passes names to methods: as a string, or as the constant of an enum in Java and Kotlin. For models that generated tests cannot follow, with processes, messages or variables in actors, it says why and what to do.
- The JVM library writes an `AtomicBoolean` or `AtomicReference` as the value that it holds.
- The libraries compare more exactly in generated tests. A set of the model that the code has with a value twice, such as `[1, 1]` for `{1}`, fails. Java and Kotlin no longer take two large numbers for equal that differ only in the last digits. Go and TypeScript refuse test files with whole numbers beyond 2^53 - 1, which they cannot hold.
- `qedo bindings --resolve` skips files that do not mention the type, so a broken one no longer stops it.
- Studio opens the example named in its address, such as `#example=transfer`, or the model that the address carries.
- `qedo prove --lower` proves methods that already exist in Go, Java, Kotlin, Rust and TypeScript, from what their compiler makes of them.
- `qedo export --tla` writes a model for the tools of TLA+, such as TLC, also one with `choose`, `fold`, `enabled` and rules that look into a channel.
- `qedo induct` proves rules for any number of actors, with messages between them, timers, crashes and restarts. `qedo induct --steps 8` looks for a run of at most 8 steps that breaks a rule, also where numbers are too large for the checker. `qedo induct --suggest` looks for the helper rules that a proof needs, for up to 10 minutes. Each of them ends with a summary that says what was checked, which rules are not sure, and what to try next.
- Rules can look into a channel: `always len(net) <= 2`, `never Release in inbox[s]`.
- `use "lock.qed" as Lock with N = 3` puts the declarations of another file into a model, and `actor Client is Lock.Owner` takes the place of an actor in it.
- `use "library/quorums" as Q` gives a model ready definitions. `qedo library` lists the parts: quorums, clocks and graphs.
- `fair: Take or Give` promises that one of these actions changes something some day if one can, as `WF_vars` does in TLA+. `strongly fair:` and `for each p in Phil:` work too.
- `enabled A` asks in a property whether a step can happen now, `fold t from 0 for x in S: t + x` goes through a collection, and `choose x in S: P` is the first value that fits.
- `refines "simple.qed" where x means …` checks that a model follows a simpler one, which can have actors with variables and processes. With `(progress)`, what must happen there must happen here too.
- `qedo patterns` has eight simpler models to follow.
