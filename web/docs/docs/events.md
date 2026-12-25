---
slug: /events
sidebar_label: Events, scenarios and monitors
---

# Events, scenarios and monitors

Some [rules](properties.md) are not about how things are, but about what happens and in which order: “nobody bakes twice in a row”, “no cake before dinner”. For them, you write a small story, made of events.

## What is an event? {#events}

An **event** is something that happens in one step. Here are two kids, a baker and a channel for messages, so that every kind of event can happen:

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
    action Rest:
        when baked > 0
        baked = 0
    on Order(n: k) from post:
        baked = k
    on Bye from post:
        baked = 0

scenario "a kid orders two, and gets them": Kid[1] sends Order(n: 2) then Baker receives Order(n: 2) then Baker.Rest
```

| Event                        | When it happens                                                                                     |
| ---------------------------- | --------------------------------------------------------------------------------------------------- |
| `Bake`                       | an action that belongs to no actor                                                                  |
| `Baker.Rest`, `Kid[1].Eat`   | an action of this actor, or of this copy                                                            |
| `Kid.Eat`                    | an action of any copy                                                                               |
| `Kid[1].leave`               | a step of [a process](language/actors.md#processes), by its name. The first step is called `start`. |
| `Kid[1] sends Order`         | a message goes out                                                                                  |
| `Baker receives Order(n: 2)` | a message arrives. You can name fields that it must have.                                           |
| `Kid[1] sends _`             | any message at all                                                                                  |
| `[baked == 2]`               | not a step, but a condition in square brackets: a moment when it is true                            |

In a rule for each kid, write the name that you gave it: `for each k in Kid: never (k.leave then k.start)`.

**Watch out:** an action stands there without its parameters. Write `Eat`, not `Eat(n: 2)`. To ask for a number, use a condition: `[was jar == 2 and jar == 0]`.

For one event alone, there is `last step is`: `never last step is Bake` says that nobody ever bakes. After [`last step is`](properties.md#last-step) you can write every kind of event from this table.

## Events in order {#patterns}

You join events with `then`. All examples from here on use this jar with two cookies, if they show no other model:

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

| Rule                                                         | Result  | In words                           |
| ------------------------------------------------------------ | ------- | ---------------------------------- |
| `for each k in Kid: never (k.Eat then, without Bake, k.Eat)` | ✗ fails | the same kid can take both cookies |
| `never (Kid.Eat then immediately Kid.Eat)`                   | ✗ fails | two are eaten in a row, by anybody |

**Watch out:** a name that you make in one event is not known in the next one. `Kid[k].Eat then Kid[k].Eat` is an error. It works the same way with what is in a message: `for each n in 1..2: never (Baker receives Order(n: n) then Baker receives Order(n: n))`.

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
✗ "scenario: three cookies" fails: no run contains this sequence of events
```

A **run** is a story from a start of the model, one step after another.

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
- `assert` is a rule with a message.

A monitor can use all [statements](language/actions.md#statements-in-an-action-handler-or-process-step) that work with its own variables, such as `if`. It can read the variables of the model, but it can’t change them, send a message or stop a step. So it never changes what can happen in the model. A `when` in a monitor only says when it takes the note: if it is false, the monitor does nothing.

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
```

**Pending** means that something is still open. Ana waits, the jar is empty, and Grandma may stay away, because [`Bake` is `(unfair)`](properties.md#fairness-what-liveness-assumes). So the monitor waits for ever.

If you can say it with `leads to`, do that: `hungry leads to not hungry` is shorter. Use a monitor when you would have to count, or to remember who did what.

**Watch out:** the notes of a monitor are part of what Qedo has to try. Keep their types small, as in the model itself.

## Next {#next}

How do kids and bakers talk to each other? [Messages, faults and time](generated/messaging.md) explains it.
