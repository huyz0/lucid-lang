---
slug: /real-code
sidebar_label: Checking real code
---

# Checking real code

A model shows how a program should work. This page is about the next question: does the program really do that? Qedo has two commands for it, and they work with every programming language.

- `qedo verify` reads a **log**, a kind of diary that your program writes while it runs. It says whether everything in the diary can also happen in the model.
- `qedo tests` writes **tests** from the model. Each is a small story: what happens, and how things must look after each step. Your program plays the stories.

| You want to find…                                                               | Use                                                |
| ------------------------------------------------------------------------------- | -------------------------------------------------- |
| mistakes that show only when several things happen at once                      | logs, and best of all [`explore`](#finding-a-race) |
| a wrong number, a missing step, a “yes” that should be a “no”                   | [tests](#generated-tests)                          |
| what went wrong in a real run, perhaps of a program that runs on many computers | [logs](#step-events)                               |
| any mistake in one method, for every number and every moment                    | a proof with [`qedo prove`](connect/prove.mdx)     |

If this is new to you, start with the lessons [Generate tests](connect/generate-tests.mdx) and [Check real runs from logs](connect/logs.mdx). They have whole programs in five languages. This page is for looking things up.

If the model has several sizes, such as `N in 1..3`, both commands use only the first one.

## The log: step events {#step-events}

Here is a jar with three cookies and two kids. All logs on this page belong to this model:

```qedo title="jar.qed"
model "Jar"

var cookies: 0..3 = 3
var eaten: 0..3 = 0

actor Kid count 2:
    action take:
        when cookies > 0
        cookies -= 1
        eaten += 1

done when cookies == 0

expect "no cookie goes missing": always cookies + eaten == 3
```

A program with this jar writes one line for each step. Such a line is called a **step event**:

```json title="party.log"
{"qedo":{"init":true,"state":{"cookies":3,"eaten":0},"seq":0}}
{"qedo":{"step":"take","actor":"Kid","id":1,"state":{"cookies":2,"eaten":1},"seq":1}}
{"qedo":{"step":"take","actor":"Kid","id":2,"state":{"cookies":1,"eaten":2},"seq":2}}
{"qedo":{"end":true,"state":{"cookies":1,"eaten":2},"seq":3}}
```

`qedo verify jar.qed party.log` reads it:

```text
Jar: 1 run checked, all conform to the model
  ✓ the run conforms (4 events)
```

To **conform** means to follow the model.

The lines are in **JSON**, a way to write down data that nearly every program can read and write. You don’t have to write them by hand: there are [libraries](#libraries) for Go, Java, Kotlin, Rust and TypeScript.

A line can hold more than the event, such as the time, and other lines may stand in between. Qedo looks for the word `qedo` in each JSON line, and skips everything else:

```json title="mixed.log"
The party begins!
{"time":"15:00","msg":"start","qedo":{"init":true,"state":{"cookies":3}}}
{"time":"15:01","msg":"somebody sings"}
{"time":"15:02","msg":"cookie","qedo":{"step":"take","actor":"Kid","id":2,"state":{"cookies":2}}}
```

```text
Jar: 1 run checked, all conform to the model
  ✓ the run conforms (2 events)
```

If your logger writes plain text and no JSON, put the whole object into the line: `15:00 [main] INFO {"qedo":{…}}`.

**Watch out:** the object must be real JSON. A line that was cut off isn’t, and a number that is `NaN`, which Python writes, isn’t either. Qedo can’t read such a line. If it still finds `"qedo":{` there, it goes on without the event and tells you:

```json title="broken.log"
{"qedo":{"init":true,"state":{"cookies":3}}}
{"qedo":{"step":"take","actor":"Kid","id":1,"state":{"cookies":NaN}}}
```

```text
note: broken.log line 2: cannot read the record of this event: it is no JSON from `NaN` on. It is skipped, so a wrong step may not show; `--complete` makes this an error
Jar: 1 run checked, all conform to the model
  ✓ the run conforms (1 event)
```

### The fields of an event {#fields}

Each event has one of `step`, `init` and `end`. You can leave out the others.

| Field         | Example                 | What it says                                                                                                                                                                           |
| ------------- | ----------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `step`        | `"step":"take"`         | [what happened](#step-names)                                                                                                                                                           |
| `actor`, `id` | `"actor":"Kid","id":1`  | who did it, here `Kid[1]`. For `actor Kid in Names`, the `id` is the name: `"id":"ana"`. For an actor without copies, leave out `id`. For an action outside of actors, leave out both. |
| `state`       | `"state":{"cookies":2}` | [the values](#values) right after the step. The more you write, the more Qedo can compare.                                                                                             |
| `init`        | `"init":true`           | this is the beginning, and no step                                                                                                                                                     |
| `end`         | `"end":true`            | this is the end, and no step. Write it when all threads are done, with the last values.                                                                                                |
| `run`         | `"run":"monday"`        | the name of [the run](#runs), if one log holds several                                                                                                                                 |
| `seq`         | `"seq":2`               | [the number of the event](#order) in its run                                                                                                                                           |

**Threads** are parts of a program that run at the same time, like the kids at the jar.

### What happened: `step` {#step-names}

| In the model                                            | Write                                                                  |
| ------------------------------------------------------- | ---------------------------------------------------------------------- |
| `action take` of an actor                               | `"step":"take"` with `actor` and `id`                                  |
| `action Bake` outside of actors                         | `"step":"Bake"`                                                        |
| a step of a `process` with a name, as after `then rest` | `"step":"rest"`                                                        |
| the first step of a `process`                           | `"step":"start"`                                                       |
| a step of a `process` without a name                    | `"step":"line 12"`, with its line in the model. Better give it a name. |
| `on Please from mail`                                   | `"step":"on Please"`, or only `"step":"Please"`                        |

Here is a model with most of them. Ana writes a letter to Grandma and waits for a cookie:

```qedo title="post.qed"
model "Post"

type Letter = Please | Cookie

channel to_grandma: Letter max 1
channel to_ana: Letter max 1

actor Ana:
    process:
        send Please on to_grandma
        then wait
        receive Cookie from to_ana

actor Grandma:
    on Please from to_grandma:
        send Cookie on to_ana
```

```json title="post.log"
{"qedo":{"step":"start","actor":"Ana"}}
{"qedo":{"step":"on Please","actor":"Grandma"}}
{"qedo":{"step":"wait","actor":"Ana"}}
```

```text
Post: 1 run checked, all conform to the model
  ✓ the run conforms (3 events)
```

If you give the steps in the model the names that your program uses, everybody sees at once what belongs together.

**Watch out:** if an action has something in parentheses, as in `action take(n: 1..2)`, a log has no field for `n`. Qedo looks for any `n` that fits. So log the values that the step changes.

### The values: `state` {#values}

Take the names from the model: `cookies`, or `Kid[1].happy` for a variable of an actor (with names, `Kid[ana].happy`). In an event of Kid 1, `happy` alone means `Kid[1].happy`. You can leave out variables. Then Qedo works them out from the model.

```qedo
type Mood = sad | glad
type Letter = Please | Cookie(n: 1..3)
type Bag = { apples: 0..3, open: bool }

actor Kid count 2
```

| Type                 | A value in the model            | In the log                 |
| -------------------- | ------------------------------- | -------------------------- |
| `0..3`               | `2`                             | `2`                        |
| `bool`               | `true`                          | `true`                     |
| `Mood`               | `sad`                           | `"sad"`                    |
| `0..3 or none`       | `none`                          | `null`                     |
| `Letter`             | `Please`                        | `"Please"`                 |
| `Letter`             | `Cookie(2)`                     | `{"Cookie":{"n":2}}`       |
| `Kid`                | `Kid[2]`                        | `"Kid[2]"`                 |
| `Bag`                | `Bag { apples: 1, open: true }` | `{"apples":1,"open":true}` |
| `list of 1..3 max 3` | `[3, 1]`                        | `[3,1]`                    |
| `set of 1..3`        | `{1, 2}`                        | `[2,1]`, in any order      |
| `(1..3, bool)`       | `(1, true)`                     | `[1,true]`                 |
| `map 1..2 to bool`   | `{1: true, 2: false}`           | `{"1":true,"2":false}`     |
| `map 1..2 to bool`   | `{1: true, 2: false}`           | `[[1,true],[2,false]]`     |

A map needs a value for each key. A channel is written like a list of messages, and one that is `per Kid` has the name `box[Kid[1]]`. Leave out channels with `reorder`: Qedo keeps their messages in an order of its own.

### Several runs in one log: `run` {#runs}

A **run** is one story from the beginning to the end: one party, one test, one customer. If a log holds several, give each a name. A tracer of a [library](#libraries) then writes it into each event: use `tracer.WithRun("monday")` in Go, `tracer.withRun("monday")` in Java and Kotlin, `tracer.with_run("monday")` in Rust, and `new Tracer(sink, { run: "monday" })` in TypeScript. Qedo checks each run by itself:

```json title="week.log"
{"qedo":{"run":"monday","init":true,"state":{"cookies":3}}}
{"qedo":{"run":"tuesday","init":true,"state":{"cookies":3}}}
{"qedo":{"run":"monday","step":"take","actor":"Kid","id":1,"state":{"cookies":2}}}
{"qedo":{"run":"tuesday","step":"take","actor":"Kid","id":1,"state":{"cookies":1}}}
```

```text
Jar: 2 runs checked, 1 failed
  ✓ run "monday" conforms (2 events)
  ✗ run "tuesday" does not conform at week.log line 4: Kid[1] take
    How the model explains the run up to there:
    0. initial state: cookies = 3, eaten = 0
    then the log has Kid[1] take, but after this step the model has cookies = 2, the log has 1
```

### The order: `seq` {#order}

Lines that several threads write can get mixed up in the file. So the libraries give each event a number, and Qedo sorts by it. In this log, the last two lines have changed places, and it still conforms:

```json title="mixed-up.log"
{"qedo":{"init":true,"state":{"cookies":3},"seq":0}}
{"qedo":{"step":"take","actor":"Kid","id":2,"state":{"cookies":1},"seq":2}}
{"qedo":{"step":"take","actor":"Kid","id":1,"state":{"cookies":2},"seq":1}}
```

```text
Jar: 1 run checked, all conform to the model
  ✓ the run conforms (3 events)
```

- The object in a library that writes the events is called a **tracer**. Make one for each run, and share it between all threads. Two tracers would both count from 0, and Qedo refuses a run with the same number twice.
- Either all steps of a run have a number, or none. Without numbers, the order in the file counts. With several files, it is the order in which you name them.
- `init` always comes first and `end` last. They can go without a number.

## When to write the event {#when-to-log}

**Write it after the last change of the step, and before you let go of the lock.** A [lock](glossary.md) makes sure that only one thread at a time uses the jar.

| Your code                                      | When to write the event                                                             |
| ---------------------------------------------- | ----------------------------------------------------------------------------------- |
| has a lock                                     | after the last change, before you let go of the lock                                |
| has no lock and one thread, such as TypeScript | after the last change, before the next `await`                                      |
| sends a message in the step                    | before it sends. Otherwise, the other side can answer, and log that, before you do. |
| changes a database                             | [see below](#database)                                                              |

What happens if you write it later, when the lock is free again? Another kid can come in between. Then:

- Two events can change places, and Qedo complains about a program that is right.
- Two events can change places so that a mistake looks right, and Qedo says yes to a program that is wrong.
- The values that you read may already be those of the other kid.

If sending can fail, write the event only after it worked. Then let the other side take the same lock before it writes its own event.

### With a database {#database}

A **transaction** is a group of changes to a database that happens as a whole or not at all. The last command, the **commit**, makes it count, and it can still fail. So write the event after the commit. But then the order of the events is no longer sure. The database has to give the number:

1. Make a table with a single row that holds a counter. All programs of the run share it.
2. As the last thing before the commit, raise the counter by 1 and remember its value. Nobody else can raise it until your commit is done, so the numbers follow the order of the commits.
3. After the commit, write the event with this value as `seq`. The libraries choose their own numbers, so write these events yourself.

Leave out `seq` in `init` and `end`. If you use [`--complete`](#complete), they need one: the value of the counter before the first step, and one more than the last.

The automatic numbers of a database (`nextval`, auto-increment) don’t work here: somebody can get number 5 and commit before number 4. Use this in tests and not for real customers. All transactions wait for each other at the counter, and if the program stops right after a commit, the event is lost.

## Read the answer of `qedo verify` {#reading-verify-results}

Here, both kids saw three cookies, and both wrote down that two are left:

```json title="race.log"
{"qedo":{"init":true,"state":{"cookies":3,"eaten":0}}}
{"qedo":{"step":"take","actor":"Kid","id":1,"state":{"cookies":2,"eaten":1}}}
{"qedo":{"step":"take","actor":"Kid","id":2,"state":{"cookies":2,"eaten":2}}}
```

```text
Jar: 1 run checked, 1 failed
  ✗ the run does not conform at race.log line 3: Kid[2] take
    How the model explains the run up to there:
    0. initial state: cookies = 3, eaten = 0
    1. Kid[1].take: cookies = 2, eaten = 1
    then the log has Kid[2] take, but after this step the model has cookies = 1, the log has 2
```

Read it from top to bottom:

1. The line with `✗` names the first event that doesn’t fit, and its line in the log. Everything before it is fine.
2. Then comes the story so far, told by the model.
3. The last line says what doesn’t fit, for example which value the model expects and which one the log has.

The end of the last line tells you where to look:

| Qedo says                                                                          | What it means                                                                                                   |
| ---------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------- |
| `after this step the model has cookies = 1, the log has 2`                         | The step is allowed, but a value is wrong. Often two threads were in each other’s way.                          |
| `the model allows no step here`                                                    | Nothing more can happen in the model, but your program went on.                                                 |
| `the model does not allow it here (possible steps: …)`                             | The step comes too early or too late. In the parentheses is what could happen instead.                          |
| ``Kid[1] has no step called `grab` (its steps: take)``                             | The name of the step is wrong, or the model doesn’t have this step yet.                                         |
| ``the model has no actor copy `Cat[1]` ``                                          | The name or the `id` is wrong, or the model has too few copies.                                                 |
| ``the model has no variable `cokies` ``                                            | The name in `state` is wrong.                                                                                   |
| `` `cookies`: 9 is not a value of type 0..3 ``                                     | The value doesn’t fit the type in the model.                                                                    |
| `no initial state of the model fits`                                               | Your program begins in another way than the model.                                                              |
| `no logged step explains the last state`                                           | Something changed between the last step and `end`. An event is missing in your code.                            |
| `the run follows the model, but at Kid[1] take it breaks "no cookie goes missing"` | Your program does what the model says, but the model breaks a rule of its own. Run [`qedo check`](checking.md). |

`qedo verify` also checks the rules of the model about one moment, such as `always cookies >= 0`. It doesn’t say that something is missing at the end: a program that stops early still conforms.

**What can happen between two events without one of its own?** If the model allows it, messages can get lost, arrive twice or be ignored, the clock can tick, and an actor can crash and start again. For everything else, use `--gap`.

### Options {#verify-options}

| Option          | What it does                                                                                                                                                                                                                                                                                       |
| --------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `--complete`    | also fails if [an event is missing](#complete)                                                                                                                                                                                                                                                     |
| `--gap 2`       | allows up to 2 steps between two events that your program didn’t log. Not together with `--complete`.                                                                                                                                                                                              |
| `--json`        | prints the answer for a program instead of a person                                                                                                                                                                                                                                                |
| `--model NAME`  | chooses a model, if the file has several                                                                                                                                                                                                                                                           |
| `--studio FILE` | only for a model that stands [in the comments of your code](generated/implementation-bindings.md#phase-5--inline-contracts), and not in a `.qed` file: writes a new file that [Studio can play](generated/studio-guide.md#replay-a-run-of-real-code). With `--impl TYPE`, it also shows your code. |

The exit code, a number that a script can read, is 0 if all runs conform, 1 if one doesn’t, and 2 if there is a mistake in the model or the log.

### Find missing events: `--complete` {#complete}

A log can have holes: a place in your code writes no event, or a line got lost. Three things help you see it:

1. **Write the values with each step.** Without them, two kids who overwrite each other’s number look like two kids who don’t. Qedo prints a note if a step changes values outside of the actors, and the event has none of them. If a step only takes or gives back a lock, you can ignore this note.
2. **Write `end` with the last values.** If a step is missing, they often don’t fit.
3. **Use `--complete`.** Then a run fails if it has no `init`, no `end`, or a hole in the numbers.

This log has lost the event with number 1:

```json title="hole.log"
{"qedo":{"init":true,"state":{"cookies":3},"seq":0}}
{"qedo":{"step":"take","actor":"Kid","id":1,"state":{"cookies":2},"seq":2}}
{"qedo":{"end":true,"state":{"cookies":2},"seq":3}}
```

Without `--complete`, that is only a note:

```text
note: in the run no event has the `seq` 1, so the log may lack steps; `--complete` makes this a failure
Jar: 1 run checked, all conform to the model
  ✓ the run conforms (3 events)
```

`--complete` finds lines that got lost. It also stops at an event that it [can’t read](#step-events). It can’t find a step for which your code has no event, or a run that isn’t in the log at all.

## Try every order: `explore` {#finding-a-race}

A **race** is a mistake that shows only when the timing is bad. A log shows only the order that really happened, so it can miss a race for years. `explore` is a function in the libraries. It runs the same calls again and again, in every order in which they can get in each other’s way, and compares each run with the model.

[Find a race in your code](workflows/find-a-race.mdx) shows a whole test in five languages. It fails like this if a kid counts the cookies too early:

```text
explore: 4 of 6 orders fail.
In the order 1,2,2,1, where each number is a call that runs up to its next checkpoint or its end:
  1 is Kid 1
  2 is Kid 2
```

These are the parts of such a test:

| Part         | What it is                                                                                                                                                                                                                                                                                                         |
| ------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| the tracer   | writes the events. Each order gets a new one, and a new jar. Don’t give it a name for the run.                                                                                                                                                                                                                     |
| a checkpoint | a mark in your code where somebody else may come in: `tracer.checkpoint(1)`, in Go `tracer.Checkpoint(1)`, and in TypeScript `await tracer.checkpoint(1)`. The number is only for you. In normal use, the mark does nothing. Only in TypeScript, its `await` lets other code run for a moment, like every `await`. |
| the calls    | what happens at the same time, such as “Kid 1 takes a cookie”. There must be two or more, and the model needs a copy of the actor for each.                                                                                                                                                                        |
| the state    | a function that returns the values of all variables of the model. If you leave one out, Qedo can miss a mistake in it.                                                                                                                                                                                             |

**Where do checkpoints go?** Where somebody else could come in: between reading a value and writing it, before you take a lock, around something slow. Never put one inside of a lock. In TypeScript, put one only beside an `await` that your code already has. Where there is none, nobody can come in between, and the mark itself would make a race.

**What does a call return?** `true` if it took its step, and `false` if your code said no. In Rust, `Ok(())` and an `Err` also work. If a call takes several steps, it returns how many:

| Language        | A call with several steps                               |
| --------------- | ------------------------------------------------------- |
| Go              | `qedo.Call{Name: "Kid 1", Run: …}` instead of `OneStep` |
| Rust            | returns a `usize`                                       |
| Java and Kotlin | `.steps("Kid 1", …)` instead of `.call`                 |
| TypeScript      | returns a number                                        |

### Options of `explore` {#explore-options}

| To…                                           | Go                | Rust                           | Java and Kotlin    | TypeScript        |
| --------------------------------------------- | ----------------- | ------------------------------ | ------------------ | ----------------- |
| run one order again                           | `Only: "1,2,2,1"` | `only: Some("1,2,2,1".into())` | `.only("1,2,2,1")` | `only: "1,2,2,1"` |
| allow more orders than 1000                   | `Max: 5000`       | `max: 5000`                    | `.max(5000)`       | `max: 5000`       |
| try some random orders, if there are too many | `Sample: 200`     | `sample: Some(200)`            | `.sample(200)`     | `sample: 200`     |
| choose a model from a file with several       | `Model: "Jar"`    | `model: Some("Jar".into())`    | `.model("Jar")`    | `model: "Jar"`    |

When the race is gone, delete the option that runs only one order.

### When `explore` can’t help {#explore-limits}

The test also fails if it can’t be sure: a call took a step without an event, no call came to a checkpoint, your code said no to every call, or there are too many orders. The message says what to do.

- **It tries only these calls and these checkpoints.** A race at a place without a checkpoint doesn’t show. Nor does a call that got a “no” although the model allows it: for that, use [tests](#generated-tests).
- **Your code must do the same each time.** It can’t depend on the clock, on random numbers, or on something that is left over from the order before.
- **A call can’t wait for another call,** for example for its message. Only one runs at a time, so it would wait for ever.
- **Threads that a call starts** must end before the call does, and must not come to a checkpoint. In TypeScript this is so for the parts of a `Promise.all`.
- **In TypeScript, write `await` before `explore`,** or the test ends before anything was tried.
- **It doesn’t find two threads that touch the same memory at the very same moment.** For this, run the calls really at the same time: in Go with `go test -race`, in Rust with `loom`, and in Java and Kotlin with `jcstress`.

**Watch out:** some tools don’t run a test again if they think that nothing has changed. After a change to the model or a new version of Qedo, use `go test -count=1`, or `gradle test --rerun`.

To see how many orders it tried, use `go test -v`, `cargo test -- --nocapture`, `gradle test -i` or `vitest run --reporter=default`.

For tools of your own, `qedo schedules` prints a list of orders, and `Replay` or `replay` in the libraries runs one of them without checking it. [Bindings in depth](generated/implementation-bindings.md#phase-6--controlled-concurrency-exploration) has the details.

## Tests from the model: `qedo tests` {#generated-tests}

```sh
qedo tests jar.qed --cover steps -o tests.json
```

For the jar above, this writes two tests. This is the first one:

```json title="tests.json"
{
  "name": "test 1",
  "steps": [
    { "init": true, "state": { "cookies": 3, "eaten": 0 } },
    { "step": "take", "actor": "Kid", "id": 1, "state": { "cookies": 2, "eaten": 1 } }
  ]
}
```

Begin with three cookies. Kid 1 takes one. Now there must be two, and one is eaten. The names are those of the [log](#fields).

### How many tests? {#cover}

| Option                | What the tests try                                                                                 | For the jar |
| --------------------- | -------------------------------------------------------------------------------------------------- | ----------- |
| `--cover steps`       | each step of each copy, once                                                                       | 2 tests     |
| `--cover states`      | a way to each state                                                                                | 1 test      |
| `--cover transitions` | each step in each state where it can happen. You get this if you write nothing.                    | 4 tests     |
| `--negative`          | also each step in each state where it can’t happen. Your code must say no, and nothing may change. | 2 more      |

### More options {#tests-options}

| Option          | What it does                                                                                                   |
| --------------- | -------------------------------------------------------------------------------------------------------------- |
| `-o FILE`       | writes the tests into this file. Without it, they go to the screen.                                            |
| `--max 5000`    | writes at most 5000 tests. Without it, the most is 1000, and a note tells you if that wasn’t enough.           |
| `--check`       | writes nothing, and fails if the file is [no longer up to date](#in-ci)                                        |
| `--model NAME`  | chooses a model, if the file has several                                                                       |
| `--bind FILE`   | also writes [the adapter](#adapter)                                                                            |
| `--attach FILE` | with `--bind`: takes the connection between model and code from a [mapping file](generated/attached-models.md) |

After `--`, you can write a command that [runs the tests](#one-command-from-model-to-result).

### What is in the file {#test-file}

| Part             | What it says                                                                                                                                                  |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `"init":true`    | how the test begins                                                                                                                                           |
| `"state":{…}`    | all variables right after the step. It leaves out where a `process` is, and what a `let` holds.                                                               |
| `"args":{"n":2}` | the values in the parentheses of an `action take(n: 1..2)`. There is a step for each value, so keep these types small.                                        |
| `"refuse":true`  | from `--negative`: here, your code must say no                                                                                                                |
| `"open":true`    | the model allows several results here, for example after a [`pick`](language/actions.md#pick). Make your code take the one in the test, or use a log instead. |
| `"id":"a1d070…"` | a mark for the whole file. It changes when the tests change.                                                                                                  |

### The adapter {#adapter}

The tests don’t know your code. An **adapter** is a small piece of code in between, like a plug for another country. It does three things:

| It has to…  | For the jar                                                                                                                              |
| ----------- | ---------------------------------------------------------------------------------------------------------------------------------------- |
| **reset**   | put three cookies into a new jar, as the first step of the test says                                                                     |
| **run**     | let a kid take a cookie, if the step is `take`, and compare the jar’s yes or no with what the test wants. If they differ, stop the test. |
| **observe** | look into the jar and return the values, with the names from the model. Values that you leave out are not compared.                      |

You need not write it yourself: [`qedo bind`](connect/bind.mdx) makes it from marks in the model or in your code. If you want to, the pages for [Go](generated/go.md#running-generated-tests), [Java and Kotlin](generated/jvm.md#running-generated-tests), [Rust](generated/rust.md#running-generated-tests) and [TypeScript](generated/typescript.md#running-generated-tests) show one.

- What counts as a “no”? That depends on the language. [Refusals](generated/bindings.md#refusals) lists all of it.
- A set can come in any order. But if it has a value twice, the test fails.
- Go and TypeScript can’t hold whole numbers above 9007199254740991 exactly, so they refuse tests with them. Use smaller numbers in the model.
- To read a value from `args`, use `step.Arg("n")` in Go, `arg(step, "n")` in TypeScript and `step.arg("n")` elsewhere.

## One command from model to result {#one-command-from-model-to-result}

One command can write the tests, write the adapter, and run both:

```sh
qedo tests --negative jar.qed -o tests.json --bind binding_test.go -- go test ./...
```

| Part                     | What it does                                                                   |
| ------------------------ | ------------------------------------------------------------------------------ |
| `--negative jar.qed`     | reads the model. It also needs to know [where your code is](connect/bind.mdx). |
| `-o tests.json`          | writes the tests                                                               |
| `--bind binding_test.go` | writes the adapter. Leave it out if you wrote your own.                        |
| `-- go test ./...`       | runs the tests, with the command for your language                             |

You also write one small test, once, that joins the two files. [Generate tests](connect/generate-tests.mdx#run-them) has it for five languages.

At the end, Qedo counts: `6 of 6 tests in tests.json ran and passed`.

| Exit code | What it means                                                                                                                                                                                 |
| --------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 0         | All tests ran and passed.                                                                                                                                                                     |
| 1         | A test failed, or `--check` found an old file.                                                                                                                                                |
| 2         | There is no answer: a mistake in the model, a method that Qedo can’t find, a command that doesn’t start, more tests than `--max` allows, or [tests that didn’t run](#when-tests-did-not-run). |

**Watch out:** the tests compare your code with the model. Whether the model is right is another question. So run [`qedo check`](checking.md) first.

### When tests did not run {#when-tests-did-not-run}

A test command can be happy although it never ran the new tests. Qedo notices:

```text
go succeeded, but 6 of 6 tests in tests.json did not run or did not pass: test 1, test 2, test 3, ...
does the command run a test that loads this file, with a current Qedo library, where it can see the variable QEDO_RECEIPT?
```

Look at these, one after another:

1. **Does the command run the test that loads the file?** If you are not sure, run all tests.
2. **Does the test load the file that `-o` names,** and not an older copy?
3. **Did Gradle skip the tests?** It does if they passed before. Write `--rerun` right after the task: `./gradlew test --rerun`. If your project uses the configuration cache, also add `--no-configuration-cache`.
4. **Is the library as new as `qedo`?** Use the same version for both. TypeScript also needs Node.js 20.16, 22.3 or newer.
5. **Do the tests run on another machine,** or in a container (a closed box for programs)? Then run `qedo` there too. For tests in a browser, use only `qedo tests -o`, and run them yourself.

How does Qedo know? It makes an empty file and puts its name into the environment variable `QEDO_RECEIPT`. After each test that passed, the library adds a line to it: the `id` of the test file, a tab, and the name of the test. If you write a library of your own, do the same. If there is no such variable or file, do nothing.

If your tests also run on code that is wrong on purpose, choose only the test of the real code. A test counts as soon as it passed once.

### On your build server {#in-ci}

A **build server** tries your program after every change. Save both files with your code, and add `--check`:

```sh
qedo tests --negative --check jar.qed -o tests.json --bind binding_test.go -- go test ./...
```

If somebody changes the model and forgets the files, this fails and names the file. Otherwise it runs the tests. Tell your formatter to leave both files alone. [Check on every change](workflows/ci.md) shows a whole setup.

`qedo tests` and `qedo bind` replace only files that Qedo has written. They never write over yours.

## Libraries {#libraries}

A library writes the events, runs the tests, and has `explore`:

| Language        | Name                                 | Its page                              |
| --------------- | ------------------------------------ | ------------------------------------- |
| Go              | `github.com/huyz0/qedo/libs/go`      | [Go](generated/go.md)                 |
| Java and Kotlin | `io.github.huyz0.qedo`, from Java 17 | [Java and Kotlin](generated/jvm.md)   |
| Rust            | `qedo-trace`                         | [Rust](generated/rust.md)             |
| TypeScript      | `@qedo/trace`                        | [TypeScript](generated/typescript.md) |

You can’t get them from the usual places for packages yet. [Use it in your own project](connect/generate-tests.mdx#use-it-in-your-own-project) shows what to do instead.

This writes one event, with a jar that holds `cookies` and `eaten`:

| Language        | One event                                                                                    |
| --------------- | -------------------------------------------------------------------------------------------- |
| Go              | `tracer.Step("take").Actor("Kid", 1).Set("cookies", cookies).Set("eaten", eaten).Emit()`     |
| Java and Kotlin | `tracer.step("take").actor("Kid", 1).set("cookies", cookies).set("eaten", eaten).emit()`     |
| Rust            | `tracer.step("take").actor("Kid", 1).state("cookies", cookies).state("eaten", eaten).emit()` |
| TypeScript      | `tracer.step("take").actor("Kid", 1).set("cookies", cookies).set("eaten", eaten).emit()`     |

In the same way, `init()` begins the first event and `end()` the last one. In Go they are `Init()` and `End()`.

The tracer needs to know where the events go. Such a place is called a **sink**:

| Where to                      | Go                              | Java and Kotlin        | Rust                   | TypeScript                                    |
| ----------------------------- | ------------------------------- | ---------------------- | ---------------------- | --------------------------------------------- |
| the log that your program has | `qedo.SlogSink{Logger: logger}` | `Sinks.slf4j(logger)`  | `TracingSink`          | `sinks.pino(logger)`, `sinks.winston(logger)` |
| a file, or the screen         | `qedo.NewJSONLines(file)`       | `Sinks.jsonLines(out)` | `JsonLines::new(file)` | `sinks.jsonLines(write)`                      |
| memory, for a test            | `&qedo.Memory{}`                | `Sinks.memory()`       | `Memory::default()`    | `sinks.memory()`                              |

Your log has to write JSON, one object on each line. Every logger in this table can do that, but some have to be told.

**Another language?** Write the JSON lines yourself, with the [fields](#fields) above. For tests, read the [file](#test-file) and write a loop that does what the [adapter](#adapter) needs.
