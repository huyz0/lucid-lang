---
slug: /events
sidebar_label: Events, scenarios and monitors
---

# Events, scenarios and monitors

Some [rules](properties.md) are not about how things are, but about what happens and in which order: “nobody bakes twice in a row”, “no cake before dinner”. For them, you write a small story, made of events.

## What is an event? {#events}

An **event** is something that happens in one step. Here two kids eat, and somebody bakes when the jar is empty. `actor Kid count 2` makes [two copies](language/actors.md#copies), `Kid[1]` and `Kid[2]`:

```qedo
model "Two kids"

var jar: 0..2 = 2

actor Kid count 2:
    action Eat:
        when jar > 0
        jar -= 1

action Bake:
    when jar == 0
    jar = 2
```

| Event        | When it happens                                                          |
| ------------ | ------------------------------------------------------------------------ |
| `Bake`       | this action happens                                                      |
| `Kid[1].Eat` | this copy does it                                                        |
| `Kid.Eat`    | any of the copies does it                                                |
| `[jar == 0]` | not a step, but a condition in square brackets: a moment when it is true |

In a rule for each kid, write the name that you gave it, as in [the same one twice](#same-twice).

**Watch out:** an action stands there without its parameters. Write `Eat`, not `Eat(n: 2)`. To ask for a number, use a condition: `[was jar == 2 and jar == 0]`.

For one event alone, there is `last step is`: `never last step is Bake` says that nobody ever bakes. After [`last step is`](properties.md#last-step) you can write every kind of event from this table.

### Messages and steps of a process {#message-events}

In a model where actors [send each other messages](learn/talk.mdx), or do [one thing after another](language/actors.md#processes), those are events too. Here, a kid sends an order for one or two cookies, and says goodbye:

```qedo
model "Order cookies"

type Msg = Order(n: 1..2) | Bye

channel post: Msg max 2

actor Kid count 2:
    process:
        pick n from 1..2
        send Order(n: n) on post
        then leave
        send Bye on post

actor Baker:
    var baked: 0..2 = 0

    on Order(n: k) from post:
        baked = k

    on Bye from post:
        baked = 0
```

| Event                        | When it happens                                                                                                                                                             |
| ---------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Kid[1].leave`               | a step of a process, by the name behind its `then`. The first step is called `start`.                                                                                       |
| `Kid[1] sends Order`         | a message goes out                                                                                                                                                          |
| `Kid[1] sends _`             | any message goes out                                                                                                                                                        |
| `Baker receives Order(n: 2)` | a message arrives. You can name what must be in it.                                                                                                                         |
| `Baker receives Order(n: k)` | a message arrives, and `k` is the number in it. You can use `k` [after `last step is …`](properties.md#last-step), and in the lines below an `on` of a [monitor](#monitors) |

**Watch out:** `then` has two meanings. In a process, it ends a step. Between two events, it means “some time later”.

## Events in order {#patterns}

You join events with `then`. The examples below use this jar with two cookies, if they show no other model:

```qedo
model "Cookie jar"

var jar: 0..2 = 2

action Eat:
    when jar > 0
    jar -= 1

action Bake:
    when jar == 0
    jar = 2
```

### Some time later: `then` {#then}

`A then B` fits if `A` happens, and `B` some time later. Other things may happen in between.

| Rule                           | Result  | In words                                       |
| ------------------------------ | ------- | ---------------------------------------------- |
| `never (Bake then Bake)`       | ✗ fails | it happens: somebody eats both, and then again |
| `never (Bake then [jar == 1])` | ✗ fails | after baking, one is left at some moment       |

You can go on: `Eat then Eat then Bake`.

**Watch out:** each event needs a step of its own. `Bake then [jar == 2]` doesn’t look at the jar right after that `Bake`, but only after a later step. To say what a step leaves behind, write `always (last step is Bake implies jar == 2)`.

### Right after: `then immediately` {#immediately}

`A then immediately B` fits only if `B` is the very next step.

| Rule                                 | Result  | In words                              |
| ------------------------------------ | ------- | ------------------------------------- |
| `never (Bake then immediately Bake)` | ✓ holds | nobody bakes twice in a row           |
| `never (Eat then immediately Bake)`  | ✗ fails | after the last cookie, somebody bakes |

### Not this in between: `without` {#without}

`A then, without C, B` fits if `C` doesn’t happen between the two. Mind both commas.

| Rule                                   | Result  | In words                               |
| -------------------------------------- | ------- | -------------------------------------- |
| `never (Bake then, without Eat, Bake)` | ✓ holds | nobody bakes again before anybody eats |
| `never (Eat then, without Bake, Eat)`  | ✗ fails | two are eaten from one batch           |

## A story that must not happen: `never` {#never}

Put the story in parentheses after `never`. If it can happen, Qedo shows it:

```qedo
model "Cookie jar"

var jar: 0..2 = 2

action Eat:
    when jar > 0
    jar -= 1

action Bake:
    when jar == 0
    jar = 2

expect "nobody eats two in a row": never (Eat then immediately Eat)
```

```text
✗ "nobody eats two in a row" fails after 2 steps:
  0. initial state: jar = 2
  1. Eat: jar = 1
  2. Eat: jar = 0
  the pattern is complete here
```

A **pattern** is another word for such a story.

### The same one twice {#same-twice}

If a rule is about the same kid in both events, go through the kids with [`for each`](properties.md#for-each):

```qedo
model "Two kids"

var jar: 0..2 = 2

actor Kid count 2:
    action Eat:
        when jar > 0
        jar -= 1

action Bake:
    when jar == 0
    jar = 2
```

| Rule                                                         | Result  | In words                             |
| ------------------------------------------------------------ | ------- | ------------------------------------ |
| `for each k in Kid: never (k.Eat then, without Bake, k.Eat)` | ✗ fails | the same kid can take both cookies   |
| `never (Kid.Eat then immediately Kid.Eat)`                   | ✗ fails | two are eaten in a row, by anybody   |
| `never (Kid[k].Eat then Kid[k].Eat)`                         | ✗ error | `k` is not known in the second event |

**Watch out:** a name that you make in one event is not known in the next one. It works the same way with what is in a message: `for each n in 1..2: never (Baker receives Order(n: n) then Baker receives Order(n: n))`.

## A story that can happen: `scenario` {#scenarios}

A **scenario** is an example, or a small test of your model: this story must be possible.

```qedo
model "Cookie jar"

var jar: 0..2 = 2

action Eat:
    when jar > 0
    jar -= 1

action Bake:
    when jar == 0
    jar = 2

scenario "two cookies, and a new batch": Eat then Eat then Bake
scenario "bake at once" (impossible): [jar == 2] then immediately Bake
```

```text
✓ "scenario: two cookies, and a new batch" holds; it is reached in 3 steps:
  0. initial state: jar = 2
  1. Eat: jar = 1
  2. Eat: jar = 0
  3. Bake: jar = 2
✓ "scenario: bake at once" holds
```

- A scenario holds if one story contains these events, in this order. Qedo prints the story.
- With `(impossible)`, it holds if no story does. That is the same as `expect "…": never (…)`.

If you make the model stricter later and forget something, a scenario tells you that a good story is no longer possible:

```qedo
model "Forgot to bake"

var jar: 0..2 = 2

action Eat:
    when jar > 0
    jar -= 1

done when jar == 0

scenario "three cookies": Eat then Eat then Eat
```

```text
✗ "scenario: three cookies" fails: no run contains this sequence of events: a run can get to `Eat then Eat`, but `Eat` never follows
```

A **run** is a story from a start of the model, one step after another. Qedo says how far the best one gets, and which event is missing after that. Here are some of the ways it can say so:

```qedo
model "Stories that can't happen"

var jar: 0..2 = 2

action Eat:
    when jar > 0
    jar -= 1

action Bake:
    when jar == 0
    jar = 2

action Burn:
    when jar > 2
    jar = 0

scenario "burn first": Burn then Eat
scenario "too many": [jar > 2] then Eat
scenario "burn later": Bake then Burn
scenario "at once": Eat then Bake then immediately Bake
scenario "still full": Bake then, without Eat, Bake
scenario "full again": Bake then immediately [jar == 2]
```

```text
✗ "scenario: burn first" fails: no run contains this sequence of events: `Burn` never happens
✗ "scenario: too many" fails: no run contains this sequence of events: `[jar > 2]` is never true
✗ "scenario: burn later" fails: no run contains this sequence of events: a run can get to `Bake`, but `Burn` never follows
✗ "scenario: at once" fails: no run contains this sequence of events: a run can get to `Eat then Bake`, but `Bake` is never the very next step
✗ "scenario: still full" fails: no run contains this sequence of events: a run can get to `Bake`, but `Bake` never follows without `Eat` in between
✗ "scenario: full again" fails: no run contains this sequence of events: a run can get to `Bake`, but `[jar == 2]` is never true after the very next step
```

In the stories “at once” and “still full”, somebody does bake again later, but only after eating. The jar in “full again” is full right after `Bake`, but a condition needs a step of its own, and the next one is `Eat`. And why does nobody burn cookies? Qedo says [that too](checking.md#never-happened):

```text
Never happened: Burn.
  Burn always waits for `jar > 2` (line 14)
```

## A helper that watches and takes notes: `monitor` {#monitors}

Some rules need a memory: “never more than two orders at the same time”, “who has eaten, and who hasn’t?” The model itself doesn’t remember that, and it shouldn’t, only for a rule. A **monitor** does. It stands beside the model, watches what happens, and writes it down in variables of its own.

```qedo
model "Fair kids"

var jar: 0..2 = 2

actor Kid count 2:
    action Eat:
        when jar > 0
        jar -= 1

action Bake:
    when jar == 0
    jar = 2

monitor "share the batch":
    var eaters: set of Kid = {}
    on Kid[k].Eat:
        assert Kid[k] not in eaters, "one kid took both"
        eaters = with(eaters, Kid[k])
    on Bake:
        eaters = {}
```

```text
✗ no runtime errors fails after 1 step:
  0. initial state: jar = 2, eaters (monitor) = {}
  1. Kid[1].Eat: jar = 1, eaters (monitor) = {Kid[1]}
  Kid[1].Eat tried a step and hit an error: one kid took both
```

- `var eaters` is a variable of the monitor. The model can’t see it.
- `on Kid[k].Eat:` says what to do when a kid eats. `k` is the number of that kid. This happens in the same step, and the monitor sees the model as it is after the step.
- `assert` says what must be true at that moment, with a message for you.
- `{}` is an empty set, and [`with`](language/functions.md#with-without) puts one more thing into it.

A monitor can use all [statements](language/actions.md#statements-in-an-action-handler-or-process-step) that work with its own variables, such as `if`. It can read the variables of the model, but it can’t change them or send a message. A `when` in a monitor only says when it takes the note: if it is false, the monitor does nothing.

**Watch out:** if an `assert` below an `on` is false, or a note doesn’t fit its type, that is an error, and Qedo doesn’t go on from there. So let a counter stop at its end: `n = min(n + 1, 3)`.

### What a monitor can say {#monitor-parts}

| Part                       | What it does                                                                                       |
| -------------------------- | -------------------------------------------------------------------------------------------------- |
| `var n: 0..3 = 0`          | a note, with its first value                                                                       |
| `on Bake:`                 | does something when [an event](#events) happens                                                    |
| `on [jar == 0]:`           | does something after each step that leaves the condition true, but not at the start                |
| `assert n < 3, "too many"` | below an `on`: must be true when that happens. Directly in the monitor: must be true all the time. |
| `pending when n > 0`       | must not stay true for ever                                                                        |

Here is one with the last three:

```qedo
model "Hungry Ana"

var jar: 0..2 = 2
var hungry: bool = false

action GetHungry:
    when not hungry
    hungry = true

action Eat:
    when hungry and jar > 0
    jar -= 1
    hungry = false

action Bake (unfair):
    when jar == 0
    jar = 2

monitor "she gets something":
    var waiting: bool = false
    on GetHungry:
        waiting = true
    on Eat:
        waiting = false
    assert jar <= 2, "too many cookies"
    pending when waiting
```

```text
✓ "she gets something: too many cookies" holds
✗ "she gets something (not pending forever)" fails after 6 steps (a run that repeats forever):
  0. initial state: jar = 2, hungry = false, waiting (monitor) = false
  1. GetHungry: hungry = true, waiting (monitor) = true
  2. Eat: jar = 1, hungry = false, waiting (monitor) = false
  3. GetHungry: hungry = true, waiting (monitor) = true
  4. Eat: jar = 0, hungry = false, waiting (monitor) = false
  5. GetHungry: hungry = true, waiting (monitor) = true
  6. nothing more happens (the run stays here) (back to step 5; repeats forever)
    Bake could happen while this repeats, but it is `(unfair)`, so nothing forces it
```

**Pending** means that something is still open. Ana waits, the jar is empty, and whoever bakes may stay away, because [`Bake` is `(unfair)`](properties.md#fairness-what-liveness-assumes). So the monitor waits for ever.

If you can say it with `leads to`, do that: `hungry leads to not hungry` is shorter. Use a monitor when you would have to count, or to remember who did what.

**Watch out:** the notes of a monitor are part of what Qedo has to try. Keep their types small, as in the model itself.

## Next {#next}

How do kids and bakers talk to each other? [Messages, faults and time](messaging.md) explains it.
