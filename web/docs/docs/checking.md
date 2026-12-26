---
slug: /checking
sidebar_label: Checking models
---

# Checking models

You have written a model. Now Qedo looks at everything that can happen in it. This page explains how to start a check, how to read the answer, which settings there are, and what to do if something goes wrong.

New to all this? Begin with [Your first file](learn/first-file.mdx).

## Commands {#commands}

Write this in a terminal, in the folder with your model:

```sh
qedo check cookie-jar.qed
```

You can also open the model in [Studio](https://huyz0.github.io/qedo/studio/), which checks it in the browser.

For most models this one command is enough. Here are the others that work with a model alone:

| Command                         | What it does                                                                                                                                   |
| ------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------- |
| `qedo check a.qed b.qed`        | checks several models, one after the other                                                                                                     |
| `qedo induct a.qed`             | [proves rules for every size](#proofs-for-every-size), not only for a few                                                                      |
| `qedo induct --suggest a.qed`   | the same, and looks for [helper rules](generated/induction.md#helper-rules) that a proof needs                                                 |
| `qedo induct --steps 8 a.qed`   | looks for a short story that breaks a rule, also with [large numbers](generated/induction.md#runs-that-break-a-rule)                           |
| `qedo patterns`, `qedo library` | lists the [ready-made models](generated/patterns.md) and [definitions](generated/library.md). With a name, it prints one: `qedo patterns lock` |
| `qedo export --tla a.qed`       | writes the model [for another checker](#a-second-opinion-from-tlc)                                                                             |

The commands for real code, such as `qedo verify` and `qedo tests`, are on the page [Command line](command-line.md#check-real-code).

### Options of `qedo check` {#check-options}

An option comes after `check`: `qedo check --time-limit 10m cookie-jar.qed`.

| Option                                 | What it does                                                                                                                                                                                                                                                                                                                                            |
| -------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `--time-limit 10m`                     | stops after this time. Use `s`, `m` or `h`.                                                                                                                                                                                                                                                                                                             |
| `--max-states 1000000`                 | the same as the setting [`max states`](#max-states), only for this time                                                                                                                                                                                                                                                                                 |
| `--max-depth 20`                       | the same as [`max depth`](#max-depth)                                                                                                                                                                                                                                                                                                                   |
| `--simulate --runs 1000 --seed 7`      | follows [random stories](#simulate) instead of trying everything                                                                                                                                                                                                                                                                                        |
| `--no-symmetry`                        | the same as [`symmetry off`](#symmetry)                                                                                                                                                                                                                                                                                                                 |
| `--skip-orders`                        | the same as [`skip orders on`](#skip-orders)                                                                                                                                                                                                                                                                                                            |
| `--workers 2`                          | uses 2 processor cores. Without it, Qedo uses all of them. The answer doesn’t depend on it.                                                                                                                                                                                                                                                             |
| `--progress`                           | shows how far it is. In a terminal, it does so by itself.                                                                                                                                                                                                                                                                                               |
| `--disk states/`                       | keeps its work in this folder instead of the memory, for very big models. Not on Windows. Give each check a folder of its own, and raise `--max-states` too.                                                                                                                                                                                            |
| `--disk states/ --resume`              | goes on from the last time that a check with `--disk` saved. It saves when the time limit is over, and every 10 minutes. The model and the other options must be the same as before, also `--max-states`. Only `--time-limit`, `--workers` and `--checkpoint-every` can change. Without `--resume`, it begins again and replaces what is in the folder. |
| `--checkpoint-every 5m`                | with `--disk`: how often it saves where it is. Without it, every 10 minutes.                                                                                                                                                                                                                                                                            |
| `--json`                               | prints the answer [for a program](#json-and-pictures) instead of a person, for one file                                                                                                                                                                                                                                                                 |
| `--model NAME`, `--exclude-model NAME` | chooses by name, if one file has several models. `"Jar*"` means every name that begins with Jar.                                                                                                                                                                                                                                                        |
| `--all`                                | checks all models in the file, each by itself. Without it or `--model`, a `.qed` file is read as one model.                                                                                                                                                                                                                                             |

### How a script can tell {#exit-codes}

Each command ends with a number, the **exit code**. A script, or the check that runs before a change is merged, can look at it:

| Exit code | What it means for `qedo check`                                                                                                      |
| --------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| 0         | No rule fails.                                                                                                                      |
| 1         | A rule fails, or the model can’t start.                                                                                             |
| 2         | There is a mistake in the model or in the command.                                                                                  |
| 3         | No rule fails, but `max states` or the time limit stopped the check, or a `possible` was not found in the part that Qedo looked at. |

`qedo induct` uses [the same numbers in another way](command-line.md#exit-codes).

**Watch out:** with `max depth`, `explore only where`, an `int` or random stories, the exit code can be 0 although Qedo didn’t see everything. Then the answer says [`Incomplete`](#incomplete).

## Reading results {#reading-results}

Here, a label on the jar says how many cookies are in it. Each of two kids takes one. They read the label, and then write a number that is one smaller:

```qedo
model "Two kids, one label"

var label: 0..2 = 2

actor Kid count 2:
    var seen: 0..2 = 0

    process:
        seen = label
        then write
        label = seen - 1

done when all k in Kid: k is done

expect "it can get to 0": possible label == 0
expect "every cookie counts": always ((all k in Kid: k is done) implies label == 0)
```

```text
Checking "Two kids, one label"
✓ "it can get to 0" holds; it is reached in 4 steps:
  0. initial state: label = 2, Kid[1].seen = 0, Kid[1] is at start, Kid[2].seen = 0, Kid[2] is at start
  1. Kid[1] ran step start: Kid[1].seen = 2, Kid[1] is at write
  2. Kid[1] ran step write: label = 1, Kid[1] is done
  3. Kid[2] ran step start: Kid[2].seen = 1, Kid[2] is at write
  4. Kid[2] ran step write: label = 0, Kid[2] is done
✗ "every cookie counts" fails after 4 steps:
  0. initial state: label = 2, Kid[1].seen = 0, Kid[1] is at start, Kid[2].seen = 0, Kid[2] is at start
  1. Kid[1] ran step start: Kid[1].seen = 2, Kid[1] is at write
  2. Kid[2] ran step start: Kid[2].seen = 2, Kid[2] is at write
  3. Kid[1] ran step write: label = 1, Kid[1] is done
  4. Kid[2] ran step write: Kid[2] is done
✓ no runtime errors
✓ no deadlock
```

Read a story like this:

1. Line 0 is the start, with all variables.
2. Each line after it is one step: first who did what, and behind the colon only what is different now. In step 4, the label stays 1, so it isn’t there.
3. The last line is the moment when the rule breaks. Then go back up and ask at each line: should this have been possible?

Here the mistake is in step 2. The second kid reads the label before the first one has written a new number. So both write 1, and one cookie is never counted.

The story is the shortest one there is. That is not so for rules about what [must happen in the end](properties.md#temporal-liveness-over-fair-runs), for [random stories](#simulate), with [`skip orders on`](#skip-orders), and if the check was stopped early.

Below that, Qedo prints how many states it looked at, and a `Note` about [copies that are alike](#symmetry).

Two rules are always there, also if you don’t write them: `no runtime errors` ([what counts as one](language/actions.md#errors)) and `no deadlock` ([nobody is stuck](properties.md#deadlock-and-termination)).

### What a line can say {#result-words}

| Qedo prints                                                     | What it means                                                                                            |
| --------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------- |
| `holds`                                                         | The rule is true in everything that Qedo looked at.                                                      |
| `relies on fairness: …`                                         | The rule holds only because of [these promises](properties.md#relies). Are they true?                    |
| `holds; it is reached in 2 steps`                               | It can happen, and here is a story that shows it.                                                        |
| `fails after 2 steps`                                           | It can break, and here is a story that shows it.                                                         |
| `no reachable state satisfies it`                               | A `possible` that can’t happen. Often Qedo also says [which part is never true](properties.md#possible). |
| `no run contains this sequence of events`                       | A [scenario](events.md#scenarios) that can’t happen, and often how far a story gets.                     |
| `could not be checked: not found in the part that was explored` | Qedo was [stopped](#incomplete) before it found what a `possible` asks for.                              |
| `no step is possible here, and this is not a finished state`    | Everybody is stuck. This is a [deadlock](properties.md#deadlock-and-termination).                        |
| `waits for …, but …`                                            | What somebody needs before it can go on, [when everybody is stuck](properties.md#waits).                 |
| `(back to step 1; repeats forever)`                             | The story [goes round for ever](properties.md#lasso) from here.                                          |
| `could happen while this repeats, but …`                        | The part that repeats leaves this out, [and nothing forces it](properties.md#lasso).                     |
| `nothing more happens (the run stays here)`                     | The story stops, because nobody has to do anything.                                                      |
| `the pattern is complete here`                                  | The [events](events.md) of a `never (…)` have all happened.                                              |
| `from here, the condition can never become true again`          | There is no way back. This belongs to [`always possible`](properties.md#always-possible).                |
| `tried a step and hit an error`                                 | Something went wrong in the middle of a step, for example a number got too big.                          |
| `(for k = Kid[1])`                                              | The rule has a [`for each`](properties.md#for-each), and fails for this one.                             |
| `lose a message from post`, `time passes`, `Kid[1] crashes`     | A step that nobody in the model does. It comes from a [channel, a timer or a fault](messaging.md).       |

### Did everything happen? `Never happened` {#never-happened}

If an action never took place, Qedo says so:

```qedo
model "Nobody can bake"

var jar: 0..2 = 2

action Eat:
    when jar > 1
    jar -= 1

action Bake:
    when jar == 0
    jar = 2

done when jar == 1
```

```text
Never happened: Bake.
  Bake always waits for `jar == 0` (line 10)
```

It is not a failure, but often a mistake. Here, `Eat` should say `jar > 0`. In a model where nothing happens, nearly every rule holds.

The line below says what the step waits for, in every state. A step of a process is listed too, if there is something to say. If the process never gets to it, the line says `is never reached`. If another step has the same name, the line number of the step stands behind it. Qedo leaves such reasons out:

- if it [couldn’t look at everything](#incomplete), if a step hit an error, or if there are more than a million states,
- with [`ignore`](#ignore) and `skip orders on`,
- if everybody is stuck, because the [deadlock](properties.md#waits) already says what each one waits for,
- for a step that waits for more than three different things, or that has very many choices,
- for a step that may be in its own way, such as one that sends two messages where one fits,
- for an action of a copy that is never spawned.

### Did it look at everything? `Incomplete` {#incomplete}

If Qedo could try everything, there is a line such as `All 4 properties hold in all 9 reachable states.` or, if a rule failed, only the number of states. A state is **reachable** if some story leads to it.

If it had to stop before, it says `Incomplete`:

```qedo
var steps: int = 0

action Walk:
    steps += 1

expect "never below zero": always steps >= 0
```

```text
Incomplete: exploration stopped at the `int` range. Results cover only the explored part; a pass is not a proof.
```

An `int` has no end, so Qedo stops at [8](#int). A ✓ then only means that nothing was found so far. A ✗ is still right, because the story it shows can happen. There is one exception: a rule with [`always possible`](properties.md#always-possible) can also fail because the way back needs a bigger number than 8. So for such a rule, use a range, or [look at bigger numbers](#int).

A line that starts with `Note` is not a failure. Often it says how Qedo [saved work](#symmetry), that a setting does nothing, or that [a rule says nothing](properties.md#vacuity).

## The `check:` block {#the-check-block}

Settings stand at the end of the model, below `check:`, one on each line:

```qedo
model "Jars of every size"

const Size = 2
var jar: 0..Size = Size

action Eat:
    when jar > 0
    jar -= 1

action Bake:
    when jar == 0
    jar = Size

expect "it can get empty": possible jar == 0

check:
    Size in 1..3
    max depth 20
```

| I want to…                                                        | Setting                       | Without it           |
| ----------------------------------------------------------------- | ----------------------------- | -------------------- |
| [try several sizes](#sweep)                                       | `Size in 1..3`                | the value of `const` |
| [say how far an `int` goes](#int)                                 | `int in 0..20`                | -8 to 8              |
| [look only at the first steps](#max-depth)                        | `max depth 20`                | no limit             |
| [stop a check that gets too big](#max-states)                     | `max states 100000`           | 5,000,000            |
| [leave out what comes after a certain point](#explore-only-where) | `explore only where jar < 10` | nothing is left out  |
| [allow the model to stop anywhere](#deadlock-off)                 | `deadlock off`                | `deadlock on`        |
| [look at each copy by itself](#symmetry)                          | `symmetry off`                | `symmetry auto`      |
| [save work if the steps don’t depend on each other](#skip-orders) | `skip orders on`              | `skip orders off`    |
| [try random stories only](#simulate)                              | `engine simulate`             | `engine explore`     |
| [leave a variable out of the comparison](#ignore)                 | `ignore eaten`                | nothing              |

### Several sizes: `Size in 1..3` {#sweep}

Qedo checks the model once for each value of a [constant](language/variables.md#const):

```qedo
const Size = 2
var jar: 0..Size = Size

action Eat:
    when jar > 0
    jar -= 1

action Bake:
    when jar == 0
    jar = Size

expect "never 3": never jar == 3

check:
    Size in 1..3
```

```text
All 3 properties hold in all 2 reachable states (Size = 1).
```

```text
✗ "never 3" fails after 0 steps:
  0. initial state: jar = 3
```

The rule holds for 1 and 2 and fails for 3. Behind the name of the model, Qedo writes which one it is about: `(Size = 3)`.

With two such lines, it tries every pair. You can also name the values: `Size in {2, 5}`. This is called a **sweep**.

`qedo verify` and `qedo tests`, which look at real code, use only the first one.

### How far an `int` goes: `int in` {#int}

An `int` can be any whole number, so Qedo has to stop somewhere:

```qedo
var steps: int = 0

action Walk:
    steps += 1

expect "a long walk": possible steps == 20

check:
    int in 0..20
```

```text
Incomplete: exploration stopped at the `int` range. Results cover only the explored part; a pass is not a proof.
```

It is better to give the variable [a range](language/types.md#range), such as `0..20`. Then Qedo can look at everything, and tells you if a number leaves it.

### Only the first steps: `max depth` {#max-depth}

```qedo
var steps: 0..100 = 0

action Walk:
    when steps < 100
    steps += 1

done when steps == 100

expect "not far": always steps <= 3

check:
    max depth 3
```

```text
✓ "not far" holds
```

```text
Incomplete: exploration stopped at the maximum depth. Results cover only the explored part; a pass is not a proof.
```

The rule is false, but nobody gets far enough in 3 steps to see it. So use `max depth` to get a quick first answer, and take it away later.

### A limit for the size: `max states` {#max-states}

A big model could fill the memory of your computer. After 5 million states, Qedo gives up. `max states 100000` lets it give up sooner, and a larger number later:

```qedo
var steps: 0..100 = 0

action Walk:
    when steps < 100
    steps += 1

done when steps == 100

expect "she arrives": possible steps == 100

check:
    max states 50
```

```text
? "she arrives" could not be checked: not found in the part that was explored
```

```text
Incomplete: exploration stopped at the maximum number of states. Results cover only the explored part; a pass is not a proof.
```

A `?` means that Qedo doesn’t know. Before you raise the limit, try to [make the model smaller](#keeping-the-state-space-small).

### Not further than this: `explore only where` {#explore-only-where}

Qedo looks at a state where the condition is false, but not at what comes after it:

```qedo
var steps: 0..100 = 0

action Walk:
    when steps < 100
    steps += 1

done when steps == 100

expect "not more than 5": always steps <= 5

check:
    explore only where steps < 5
```

```text
✓ "not more than 5" holds
```

```text
Incomplete: exploration stopped at `explore only where`. Results cover only the explored part; a pass is not a proof.
```

At 5 steps the condition is false, so the walk ends there. It is good for counters that grow and are not what you want to check.

### Stopping is fine: `deadlock off` {#deadlock-off}

```qedo
var jar: 0..2 = 2

action Eat:
    when jar > 0
    jar -= 1

check:
    deadlock off
```

Qedo no longer reports [a moment when nobody can do anything](properties.md#deadlock-and-termination). It is better to say with `done when` where it is fine to stop.

### Copies that are alike: `symmetry` {#symmetry}

If both kids are alike, “Ana has the spoon” and “Ben has the spoon” are the same story with other names. Qedo looks at only one of them. This is called **symmetry**, and it saves a lot of work:

```qedo
model "Three kids"

var jar: 0..4 = 4

actor Kid count 3:
    var eaten: 0..4 = 0

    action Eat:
        when jar > 0
        jar -= 1
        eaten += 1

done when jar == 0
```

```text
All 2 properties hold in all 11 reachable states.
```

```text
Note: symmetry: the copies of `Kid` are interchangeable, so states that differ only in which copy is which were checked once (`symmetry off` checks every one).
```

With `symmetry off`, the same model has 35 states. The answers are the same. Switch it off if you want to count all states.

Qedo finds out by itself when it can do this. It can’t, for example, if a rule is about [what must happen in the end](properties.md#temporal-liveness-over-fair-runs) or about [events](events.md).

### Orders that don’t matter: `skip orders on` {#skip-orders}

If Ana washes her plate and Ben washes his, it makes no difference who is first. With this setting, Qedo tries only one order for such steps:

```qedo
model "Three plates"

actor Kid count 3:
    var plate: 0..2 = 0

    action Wash:
        when plate < 2
        plate += 1

done when all k in Kid: k.plate == 2

expect "not washed too often": always all k in Kid: k.plate <= 2

check:
    skip orders on
```

The answers stay the same, but a story may no longer be the shortest one. It helps when actors do several things on their own. It doesn’t help much if every step touches the same variable, such as one jar.

Some rules need all orders, such as those with `was`, `eventually` or [events](events.md). Then Qedo tries all of them and says so in a `Note`. The name in books is **partial-order reduction**.

### Random stories: `engine simulate` {#simulate}

If a model is far too big, let Qedo follow some stories by chance:

```qedo
var jar: 0..2 = 2

action Eat:
    when jar > 0
    jar -= 1

action Bake:
    when jar == 0
    jar = 2

expect "never empty": never jar == 0

check:
    engine simulate
    runs 100
    seed 1
```

```text
✗ "never empty" fails after 2 steps:
  0. initial state: jar = 2
  1. Eat: jar = 1
  2. Eat: jar = 0
```

```text
Incomplete: a simulation follows only some runs. Each failure shown is real; a pass is not a proof.
```

- `runs 100` says how many stories.
- `seed 1` is where the dice begin. With the same number, you get the same stories again.
- At each point, every step that can happen next is as likely as the others. A [`pick`](language/actions.md#pick) from 9 values makes 9 such steps. With [`weighted`](language/actions.md#weighted), a `pick` takes some values more often.

### A variable that only takes notes: `ignore` {#ignore}

Two states are different if any variable is different. A variable that only counts for you makes many states out of one. With `ignore`, Qedo doesn’t look at it when it compares:

```qedo
model "Count for me"

var jar: 0..2 = 2
var eaten: 0..100 = 0

action Eat:
    when jar > 0
    jar -= 1
    eaten = min(eaten + 1, 100)

action Bake:
    when jar == 0
    jar = 2

expect "not too many": always jar <= 2

check:
    ignore eaten
```

```text
All 3 properties hold in all 3 reachable states.
```

Without `ignore`, there would be over a hundred.

**Watch out:** nothing else may depend on this variable, neither a `when` nor a rule. Otherwise Qedo can miss a mistake, or report one that isn’t there. It warns you with a `Note` if something reads the variable.

### Settings that do nothing yet {#no-effect}

`memory` and `strategy` are accepted, but Qedo has only one kind of each. If you ask for another one, it says so:

```qedo
var jar: 0..2 = 2

action Eat:
    when jar > 0
    jar -= 1

check:
    memory approximate
    deadlock off
```

```text
Note: Approximate memory is not implemented yet; states were stored exactly.
```

## Keeping the state space small {#keeping-the-state-space-small}

Qedo looks at every state, and the number of states grows fast. A jar with 0 to 3 cookies has 4 states. With two kids who each have eaten 0 to 3, it could be 4 × 4 × 4. All states together are called the **state space**.

If a check takes too long, do this, in this order:

1. **Fewer copies.** Two or three kids are enough to find most mistakes. Use a constant and try 1, 2 and 3.
2. **Smaller types.** Does the jar need 100 cookies? If the mistake can happen with 100, it can mostly happen with 2.
3. **Shorter lists and channels.** `max 2` instead of `max 5`.
4. **Counters that stop.** `min(n + 1, 3)` for “three or more”. Or leave out what only counts, or name it below [`ignore`](#ignore).
5. **Fewer steps in a process.** Put a [`then`](language/actors.md#then) only where somebody else can really get in between.
6. **Fewer starts.** `var jar: 0..3 = any` makes four of them.

Only then use a larger [`max states`](#max-states), if the memory is too small together with [`--disk`](#check-options), or [random stories](#simulate).

## Common model errors {#common-model-errors}

If there is a mistake in the text of the model, Qedo prints the line and points at the place:

```qedo
var jar: 0..3 = 3

action Eat:
    when jar > 0
    jra -= 1
```

```text
error: `jra` is not defined
```

These are the ones that you will meet most often:

| Qedo says                                                                         | You may have written      | What to do                                                             |
| --------------------------------------------------------------------------------- | ------------------------- | ---------------------------------------------------------------------- |
| `jra is not defined`                                                              | `jra -= 1`                | Look for a typing mistake.                                             |
| `eaten is not defined`                                                            | `always eaten < 3`        | The variable belongs to an actor. Say whose: `Kid[1].eaten`.           |
| `expected the end of the line, found '='`                                         | `expect "a": jar = 3`     | One `=` stores a value. To compare, write `==`.                        |
| `expected ':' after the action's name, found end of line`                         | `action Eat`              | Put a colon at the end: `action Eat:`.                                 |
| `this line is indented more than the line before it`                              | `jar -= 1`                | Lines that belong together start at the same place.                    |
| `comparisons do not chain`                                                        | `0 < jar < 3`             | Write `0 < jar and jar < 3`.                                           |
| `these can never be equal: the left side is {red, green}, the right side is 3`    | `light == 3`              | The two sides have different types. One of them is the wrong variable. |
| `when must come before any change in a step`                                      | `when jar > 0`            | Move the `when` to the top of the step.                                |
| `then is only allowed in a process`                                               | `then rest`               | Write [a process](language/actors.md#processes), or two actions.       |
| `before was set in an earlier step; a let or pick lasts only until the next then` | `let before = jar`        | Keep the value in a `var` of the actor.                                |
| `an actor may have only one process`                                              | `process:`                | Put both into one, or use actions.                                     |
| `no process has a step named bed`                                                 | `Kid is at bed`           | Use a name that stands behind a `then`, or `start`.                    |
| `Kid has no step named bake`                                                      | `Kid is at bake`          | The step belongs to another actor.                                     |
| `always possible is about one state, so it cannot use was or last step is`        | `always possible was jar` | Use `always` or `never` for rules about steps.                         |
| `defer is not supported by the checker yet`                                       | `defer A`                 | See [what doesn’t work yet](language/modules.md#not-supported-yet).    |
| `jar is declared more than once`                                                  | `var jar: 0..3 = 4`       | Use another name for one of them.                                      |
| `this case can never match: the value is always one of {red, green}`              | `case Order:`             | The name belongs to another type.                                      |
| `any needs a type with a small, fixed set of values, but this type is unbounded`  | `int = any`               | Use a range, such as `0..3`.                                           |
| `constants, types and sizes cannot use the definition top`                        | `type T = 0..top`         | Make `top` a `const`.                                                  |
| `unknown check setting max deep`                                                  | `max deep 3`              | See [the settings](#the-check-block).                                  |

With messages, these come up too:

| Qedo says                                                                                                     | You may have written  | What to do                                             |
| ------------------------------------------------------------------------------------------------------------- | --------------------- | ------------------------------------------------------ |
| `Order needs its fields, like Order(…)`                                                                       | `send Order on post`  | Say what is in it: `Order(n: 1)`.                      |
| `Bye has no fields; write it without parentheses`                                                             | `Bye()`               | Write `Bye`.                                           |
| `a message handler needs from channel`                                                                        | `on Bye:`             | Write `on Bye from post:`.                             |
| `this channel has one queue per actor copy; say which`                                                        | `on Bye from box:`    | Write `box[me]`.                                       |
| `post is a channel; use it with send … on or from`                                                            | `when len(post) == 0` | A step can’t look into a channel. Count in a variable. |
| `the messages in post have no order, because the channel is reorder; use it with in, len, all, some or count` | `post[0]`             | Ask with `in` or `len`.                                |
| `post never carries this message; its type is Order(n: 1..2) \| Bye`                                          | `on red from post:`   | The message belongs to another type.                   |

Two mistakes show up only when Qedo starts the model. They begin with `Model error`:

| Qedo says                                                                                     | You may have written | What to do                                                        |
| --------------------------------------------------------------------------------------------- | -------------------- | ----------------------------------------------------------------- |
| `Model error: the initial value of jar is 5, outside its type 0..3`                           | `jar: 0..3 = 5`      | Change the first value or the type.                               |
| `Model error: no initial state satisfies the assume conditions, so there is nothing to check` | `assume jar < 2`     | No beginning fits [every `assume`](language/variables.md#assume). |

## Proofs for every size {#proofs-for-every-size}

`qedo check` tries the sizes that you name. If a jar with 1, 2 and 3 cookies works, does one with 1000? `qedo induct` looks for a proof that covers every size at once. It needs the program [Z3](command-line.md#install).

Name the size below `check:`, such as [`Size in 1..3`](#sweep). The proof is then for every `Size`, not only for these three. Without that line, it is a proof for one size only.

It works for rules with `always`, `never` and `conserved`. The answer `NOT PROVED` doesn’t mean that the rule is wrong: often Qedo needs another rule to help. The lesson [Check and prove](learn/prove.mdx) shows how it goes, and [Proofs for every size](generated/induction.md) has the details. `qedo induct --suggest` looks for such [helper rules](generated/induction.md#helper-rules) by itself, for up to 10 minutes. If it finds none, that says nothing against your rule.

## A second opinion from TLC {#a-second-opinion-from-tlc}

TLA+ is another language for models, and TLC is its checker. `qedo export --tla cookie-jar.qed --out tla` writes your model in that language, so that you can ask TLC too. A few kinds of rules can’t be translated. They are left out, with a line `LEFT OUT` for each. [Export to TLA+](generated/tla-export.md) says how to run it, and how to read its answer.

## Following a simpler model {#following-a-simpler-model}

You can describe the same thing twice: once simply, and once with all details. With `refines`, Qedo checks that the detailed model does only what the simple one allows. This is called **refinement**. Here, a kid with a spoon follows the ready-made model of a lock, where only one can hold something at a time:

```qedo
model "One spoon"

var spoon: Kid or none = none

actor Kid count 2:
    process:
        loop:
            when spoon == none
            spoon = me
            then eat
            spoon = none

refines "patterns/lock" where:
    Owners means Kid
    held means map k in Kid: k is at eat
```

Each line with `means` explains a word of the simple model in the words of this one. [Refinement](generated/refinement.md) goes through it slowly, and [Patterns](generated/patterns.md) lists the ready-made models.

## Answers for programs, and pictures {#json-and-pictures}

`qedo check --json cookie-jar.qed` prints the answer as **JSON**, a form that programs can read easily. Below `models`, there is one entry for each size. These are the parts that you will need most:

| Part of the JSON          | What is in it                                                                                                                                                |
| ------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `name`, `sweep`           | the name of the model, and the size                                                                                                                          |
| `check.all_hold`          | `true` if every rule holds, in what Qedo looked at                                                                                                           |
| `check.incomplete`        | why Qedo couldn’t look at everything. If it could, this list is empty.                                                                                       |
| `check.results`           | for each rule its `name`, its `verdict`, and the story as `trace`. The verdict is `holds`, `fails`, `witnessed` for a `possible` with a story, or `unknown`. |
| `relies`, in a result     | the [promises](properties.md#relies) that a rule which holds relies on, if there are any                                                                     |
| `check.coverage`          | for each action whether it `happened`, on which lines it stands, and `why` it never happened, if Qedo can say                                                |
| `check.states`            | the number of states                                                                                                                                         |
| `check.graph`             | all states and steps, if there are at most 64 states and no orders were skipped                                                                              |
| `check.error`             | why the model could not start                                                                                                                                |
| `errors`, beside `models` | the mistakes in the text of the model. Then there are no models.                                                                                             |

To get a picture, open the model in [Studio](generated/studio-guide.md). To save one as a file, use the program `qedo-render` in the Qedo repository:

```sh
cd web && npm ci && npm run build -w qedo-react -w qedo-render
node qedo-render/dist/bin.js model.qed --view sequence -o story.svg
```

`--view` can be `model`, `state`, `timeline`, `sequence` or `graph`. `sequence` is the one with the messages. [Drawings and colours](views.md) shows each of them, and how to choose the colours and shapes for `state`.

## Next {#next}

- [Check and prove](learn/prove.mdx) shows a check and a proof side by side.
- [Checking real code](real-code.md) compares your program with the model.
