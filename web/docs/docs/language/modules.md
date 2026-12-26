---
slug: /language/modules
sidebar_label: Modules and reserved words
---

# Modules and reserved words

New to words such as `var` and `expect`? See [Words in the examples](types.md#words). It also says how to try an example. Words such as `always` and `eventually` are explained in [Rules](../properties.md).

## Use another model: modules {#modules}

A **module** is a model that another model uses. If you have described a lock once, you don’t have to write it again: take the file and give it a name.

Here is a small model of a spoon that only one can hold. It works on its own, so you can check it:

```qedo title="spoon.qed"
model "Spoon"

actor Owner count 2:
    action Take:
        when free
        held = me

    action PutBack:
        when held == me
        held = none

var held: Owner or none = none

def free = held == none

expect "somebody can have it": possible not free
```

Now the kids who eat soup need a spoon, so they use that file:

```qedo title="soup.qed"
model "Soup"

use "spoon.qed" as Spoon

actor Kid count 2 is Spoon.Owner:
    var full: bool = false

    action Eat:
        when Spoon.held == me
        full = true

done when all k in Kid: k.full

expect "only with a spoon": always (last step is Kid[1].Eat implies Spoon.held == Kid[1])
```

- `use "spoon.qed" as Spoon` takes the file. The path starts from the folder of your own file. `Spoon` is the name that you give it.
- Everything from the file has this name in front: `Spoon.held`, `Spoon.free`.
- `is Spoon.Owner` says that the kids are the owners. They can do what an `Owner` can, `Take` and `PutBack`, and also `Eat`. Without `count`, `in` or `pool`, there would be as many kids as owners in the file, here also two.

A kid and an owner can’t both have a variable or an action with the same name. Qedo tells you if they do.

The rule uses [`last step is`](../properties.md#last-step) to ask who has just done what.

There is no special kind of file for modules. Every model can be one.

### What you get from the file {#module-parts}

| In the other file                                                                                                                                        | In your model                                                       |
| -------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------- |
| `const`, `type`, `var`, `def`, [`channel`](../messaging.md#channels)                                                                                     | yours to use, with the name in front                                |
| `action`, `actor`                                                                                                                                        | they take steps in your model too                                   |
| `assume`                                                                                                                                                 | leaves out beginnings in your model too                             |
| [`fair:`](../properties.md#fair-lines)                                                                                                                   | promises the same in your model                                     |
| `expect`, [`monitor`](../events.md#monitors)                                                                                                             | checked again, as `rule (Spoon)`, because your model may break them |
| `expect` with `possible` as its first word, also behind `for each …:`, [`scenario`](../events.md#scenarios), `done when`, `check`, [`view`](../views.md) | left out, because they are about that file alone                    |

You can use one file twice, with two names. Then you have two spoons.

### Fit it to your model: `with` {#module-with}

`with` gives the module something of yours in place of its own. Here the queue gets another length and other things to put into it:

[`append` and `rest`](functions.md#append) put something at the end and take the first one away.

```qedo title="queue.qed"
model "Queue"

const Size = 2
type Item = 1..2

var waiting: list of Item max Size = []

action Add(x: Item):
    when len(waiting) < Size
    waiting = append(waiting, x)

action Remove:
    when len(waiting) > 0
    waiting = rest(waiting)
```

```qedo title="bakery.qed"
model "Bakery"

type Cake = lemon | chocolate

use "queue.qed" as Orders with Size = 3, Item = Cake

expect "three can wait": possible len(Orders.waiting) == 3
```

| In the module           | You can give it                                          |
| ----------------------- | -------------------------------------------------------- |
| a constant              | a value, such as `3` or `N + 1`                          |
| a type                  | the name of a type, or a range such as `1..3`            |
| a variable or a channel | one of yours. The module then reads and changes it.      |
| an actor                | one of yours. The actor of the module then does nothing. |

Use `with` for an actor if yours has its own steps. Use `is` if yours should do what the actor of the module does.

### Ready-made modules {#library}

Qedo brings some along. You need no file for them:

```qedo
model "Vote"

actor Server count 3:
    var yes: bool = false
    action Vote:
        when not yes
        yes = true

use "library/quorums" as Q with Nodes = Server

def voted = {s for s in Server if s.yes}

done when len(voted) == 3

expect "more than half can say yes": possible Q.is_majority(voted)
```

| Part              | It helps with                                   | Some of its definitions                                         |
| ----------------- | ----------------------------------------------- | --------------------------------------------------------------- |
| `library/quorums` | more than half of a group                       | `is_majority(group)`, `majorities`                              |
| `library/clocks`  | what happened before what, on several computers | `after(mine, received)`, `tick(c, p)`, `merge(a, b)`            |
| `library/graphs`  | things with arrows between them                 | `distance(edges, a, b)`, `has_cycle(edges)`, `connected(edges)` |

[Library](../generated/library.md) explains each of them with an example. There are also [patterns](../generated/patterns.md): models of common designs, such as `patterns/lock`. [The guide to modules](../generated/modules.md) shows a longer example and what doesn’t work.

## Words that you can’t use as names {#reserved-words}

These words already mean something, so a variable, an action or an actor can’t be called like that:

```text
action actor all always and any as assert assume broadcast case channel check
conserved const def elif else enabled eventually expect fail false for from if
implies in is let list loop map match mod model monitor never none not of on or
pick possible process receive scenario send set some spawn stop then true type
until use var view was when where
```

Here is what happens if you try:

```qedo
var list: 0..3 = 0
```

```text
error: expected a variable name, found the keyword 'list' (keywords cannot be used as names)
```

Capital letters make a difference, so `List` is fine. The names of fields are free too: `Request(from: c)` works.

Other words, such as `count`, `max`, `next`, `start`, `timer` and `group`, mean something in certain places only. You can use them as names:

```qedo
var count: 0..3 = 0

action Next:
    count = min(count + 1, 3)
```

Don’t call a variable `me` either. `me` always means [the copy itself](actors.md#me), and Qedo doesn’t warn you.

If you write a `def next(…)`, then `next(x)` calls it. With a space, `next (x == 1)` is about [the next step](../properties.md#next-step).

## What doesn’t work yet {#not-supported-yet}

Some words are planned, but Qedo doesn’t know them yet, and gives an error if you use one:

| Not yet        | What it is meant for                             | What you can do now                                                         |
| -------------- | ------------------------------------------------ | --------------------------------------------------------------------------- |
| `sync` channel | sender and receiver meet in one step             | one action that changes both sides                                          |
| `defer`        | leave a message for later                        | a [`reorder`](../messaging.md#reorder) channel, or store it in a variable   |
| `urgent`       | something that has to happen before time goes on | nothing does the same. `when` can hold back other actions, but not the time |
| `state` blocks | group what an actor does by the state it is in   | a variable with [a few choices](types.md#enum), and `when` lines            |
| `pause when`   | stop a simulation at a certain moment            | a rule such as `never jar == 1`. Qedo shows how it comes to that.           |

The settings `memory approximate`, `engine explicit` and every `strategy` but `random` are accepted in [the check block](../checking.md#the-check-block), but do not change a check for now. Qedo prints a note.
