---
slug: /language/actors
sidebar_label: Actors and processes
---

# Actors and processes

An **actor** is somebody or something that takes steps: a kid, a server, a program that runs in the background. Most mistakes in real programs come from several of them doing things at the same time.

There can be many **copies** of one actor. They all do the same things, and each has variables of its own. Qedo tries every order in which their steps can happen.

New to words such as `var` and `expect`? See [Words in the examples](types.md#words). It also says how to try an example. Words such as `always` and `eventually` are explained in [Rules](../properties.md).

## Actors {#actors}

```qedo
model "Two kids and a jar"

var jar: 0..4 = 4

actor Kid count 2:
    var eaten: 0..3 = 0

    action Eat:
        when jar > 0 and eaten < 3
        jar -= 1
        eaten += 1

done when jar == 0

expect "no cookie goes missing": always jar + (sum k in Kid: k.eaten) == 4
```

- `actor Kid count 2` makes two copies, `Kid[1]` and `Kid[2]`.
- `var eaten` is inside, so each kid has its own.
- `jar` is outside, so both use the same one.
- `Eat` can be done by either kid.

These things can stand in an actor:

| Inside an actor                                             | What it is                                              |
| ----------------------------------------------------------- | ------------------------------------------------------- |
| [`var`](variables.md#actor-variables)                       | something that each copy remembers                      |
| [`action`](actions.md#actions)                              | something that each copy can do                         |
| [`process`](#processes)                                     | a list of steps that each copy does one after another   |
| [`def`](expressions.md#helpers)                             | a name for a calculation with the variables of the copy |
| [`on`](../generated/messaging.md#sending-and-receiving)     | what the copy does when a message arrives               |
| [`ignore`](../generated/messaging.md#sending-and-receiving) | messages that the copy throws away                      |
| [`timer`](../generated/messaging.md#discrete-time)          | a clock that counts down                                |

An actor can also break down or stop for a while. For this it has [options](../generated/messaging.md#faults), as in `actor Server (may crash):`.

### How many are there? {#copies}

| This line              | You get                                | One of them | `me.id`        |
| ---------------------- | -------------------------------------- | ----------- | -------------- |
| `actor Grandma:`       | one                                    | `Grandma`   | 1              |
| `actor Kid count 2:`   | two, with numbers                      | `Kid[1]`    | 1 or 2         |
| `actor Kid in Names:`  | one for each name in a set             | `Kid[ana]`  | `ana` or `ben` |
| `actor Helper pool 2:` | room for two, who [come and go](#pool) | `Helper[1]` | 1 or 2         |

Use names if it matters who somebody is, and numbers if they are all alike.

```qedo
const Names = {ana, ben}

var jar: 0..2 = 2

actor Kid in Names:
    var eaten: 0..4 = 0
    action Eat:
        when jar > 0
        jar -= 1
        eaten += 1

actor Grandma:
    var baked: 0..1 = 0
    action Bake:
        when jar == 0 and baked == 0
        jar = 2
        baked = 1

done when jar == 0 and Grandma.baked == 1

expect "Ana can get two": possible Kid[ana].eaten == 2
```

For a start, two or three copies are enough. Most mistakes need no more, and each copy makes much more work for Qedo. To check several numbers, use a constant, as in `count N`, and [try it with several sizes](variables.md#sweep).

### Who am I? `me` {#me}

Inside an actor, `me` is the copy that takes the step. `me.id` is its number or its name.

```qedo
var spoon: Kid or none = none

actor Kid count 2:
    action Grab:
        when spoon == none
        spoon = me

    action PutBack:
        when spoon == me
        spoon = none
```

With `me`, a kid can write down that **it** has the spoon, and only the one who has it can put it back.

A name alone, such as `eaten`, means the variable of this copy. For another one, say whose it is:

```qedo
var jar: 0..2 = 2

actor Kid count 2:
    var eaten: 0..2 = 0

    action Eat:
        when jar > 0
        jar -= 1
        eaten += 1

    action Give:
        pick other from Kid
        when other != me and eaten > 0 and other.eaten == 0
        eaten -= 1
        other.eaten += 1

done when jar == 0
```

**Watch out:** `pick other from Kid` can also pick the kid itself. That is why `other != me` is there.

### From outside {#from-outside}

In rules and in other actors, write the copy, a dot and the variable:

```qedo
actor Kid count 2:
    var eaten: 0..2 = 0
```

| Write                        | You get | In words                           |
| ---------------------------- | ------- | ---------------------------------- |
| `Kid[1].eaten`               | `0`     | what the first kid ate             |
| `all k in Kid: k.eaten == 0` | `true`  | `Kid` alone is the set of all kids |
| `sum k in Kid: k.eaten`      | `0`     | what they ate together             |

### Actors that come and go: `pool` {#pool}

Some actors are not there from the start: a helper who is called for one job, or a program that starts for one request. `pool 2` keeps room for two of them. `spawn` calls one, and gives values to its variables:

```qedo
var orders: 0..3 = 3
var baked: 0..3 = 0

actor Helper pool 2:
    var cookies: 0..3 = 0
    process:
        assert cookies > 0, "called without an order"
        then bake
        baked += 1

action Call:
    when orders > 0
    spawn Helper(cookies: orders)
    orders -= 1

done when baked == 3

expect "all orders get baked": eventually baked == 3
```

- At first, no helper is there.
- `spawn Helper(cookies: orders)` wakes one up. Variables that you don’t name get their first value.
- If both are busy, `Call` can’t happen until one is free.
- At the end of its process, or at `stop` in the process, the helper leaves, forgets everything, and can be called again.

**Watch out:** a helper that isn’t there counts as [done](#places). So “all helpers are done” is also true before the first one comes. To know how much work is finished, count it, as `baked` does.

**Watch out:** only the process can send a helper home. A helper that has actions and no process stays for ever. And `stop` in an action only skips the lines below it.

## One thing after another: a process {#processes}

An action is one step. A **process** is a list of steps that a copy does in order. Between two of them, anybody else can do something.

```qedo
model "One cookie each"

var label: 0..2 = 2

actor Kid count 2:
    var seen: 0..2 = 0

    process:
        seen = label
        then take
        label = seen - 1

expect "two kids, two cookies": always ((all k in Kid: k is done) implies label == 0)
```

`then take` ends a step and gives the next one the name `take`. The first step is called `start`. So a kid first reads the label, and later writes one less.

```text
✗ "two kids, two cookies" fails after 4 steps:
  0. initial state: label = 2, Kid[1].seen = 0, Kid[1] is at start, Kid[2].seen = 0, Kid[2] is at start
  1. Kid[1] ran step start: Kid[1].seen = 2, Kid[1] is at take
  2. Kid[2] ran step start: Kid[2].seen = 2, Kid[2] is at take
  3. Kid[1] ran step take: label = 1, Kid[1] is done
  4. Kid[2] ran step take: Kid[2] is done
```

Both kids read 2 before anybody wrote. This is a [race](../learn/many.mdx). Without the `then`, reading and writing would be one step, and the rule would hold.

An actor can have only one process, but also actions and messages beside it. Those can happen at any moment in between.

### The end of a step: `then` {#then}

| This line              | What it does                                                             |
| ---------------------- | ------------------------------------------------------------------------ |
| `then take`            | ends the step. The next one is called `take`.                            |
| `then`                 | ends the step. Qedo calls the next one after its line, such as `line 6`. |
| `then take (progress)` | the same, and `take` is [useful work](../properties.md#livelock)         |

```qedo
var bowl: 0..2 = 0

actor Baker:
    process:
        bowl = 1
        then stir
        bowl = 2
        then
        bowl = 0

expect "it gets full": possible bowl == 2 and not (Baker is at stir)
```

Put a `then` where somebody else can get in between in the real world: after you read from a database, after you send something, before you take a lock. More steps than that only make more work for Qedo.

A name from `let` or `pick` is gone after `then`. To keep a value, store it in a `var` of the actor, as `seen` does.

### Wait: `when` in a process {#wait}

At the beginning of a step, `when` makes the process wait until the condition is true:

```qedo
var spoon: bool = true

actor Kid count 2:
    process:
        when spoon
        spoon = false
        then eat
        spoon = true

expect "one at a time": never (Kid[1] is at eat and Kid[2] is at eat)
```

Looking at the spoon and taking it happen in one step, so two kids can’t both take it.

If the condition never becomes true, the process waits for ever. If nobody else can do anything either, Qedo reports a [deadlock](../properties.md#deadlock-and-termination).

### Again and again: `loop` {#loop}

A process ends after its last line. With `loop:`, it starts again:

```qedo
var spoon: bool = true

actor Kid count 2:
    var meals: 0..2 = 0

    process:
        loop:
            when spoon
            spoon = false
            then eat
            meals = min(meals + 1, 2)
            spoon = true

expect "one at a time": never (Kid[1] is at eat and Kid[2] is at eat)
expect "the first kid can eat twice": possible Kid[1].meals == 2
```

Each round ends a step, just as if there were a `then` at the bottom. `loop` works only in a process.

You can also use [`for`](actions.md#for) with a `then` inside. Then each round is a step of its own. In the rule, [`was plates`](../properties.md#was) is the number before the step:

```qedo
var plates: 0..3 = 0

actor Kid:
    process:
        for n in 1..3:
            plates += 1
            then next_plate

expect "one plate at a time": always (plates <= was plates + 1)
```

### Stop early: `stop` {#stop}

`stop` ends the process of this copy. The lines below it are not done.

```qedo
var jar: 0..3 = 1

actor Kid count 2:
    var sad: bool = false

    process:
        if jar == 0:
            sad = true
            stop
        jar -= 1

expect "one of them is sad": always ((all k in Kid: k is done) implies (some k in Kid: k.sad))
```

### Where is it? `is at` and `is done` {#places}

Qedo remembers at which step each copy is. You can ask about it, in rules and in steps:

```qedo
var spoon: bool = true

actor Kid count 2:
    process:
        when spoon
        spoon = false
        then eat
        spoon = true
```

| Write                         | You get | In words                                      |
| ----------------------------- | ------- | --------------------------------------------- |
| `Kid[1] is at start`          | `true`  | the step `start` is the next one that it does |
| `Kid[1] is at eat`            | `false` | it isn’t there yet                            |
| `Kid[1] is done`              | `false` | it has reached the end, or `stop`             |
| `all k in Kid: k is at start` | `true`  | for all of them                               |

“Is at eat” means that the step before `eat` is over and `eat` itself is still to come. For something that takes a while, such as holding a spoon, this is the time while it lasts.

When every process is done and nothing else can happen, that is a good ending. You need no `done when` for it.

**Watch out:** a step can have two names, if two ways lead to it. That happens after an `if` with a `then` in each part, or when a `loop` goes back to `start`. If you ask with `is at`, give every `then` before the same step the same name, and don’t name the last `then` of a loop.

### Options {#process-options}

`process (unfair):` means that the copy may stop at any place and never go on. `process (strongly fair):` means that it gets its turn even if it can only go on now and then. They mean the same as [for actions](actions.md#options).

```qedo
var jar: 0..1 = 1

actor Kid:
    process (unfair):
        jar = 0

expect "the kid can eat": possible jar == 0
```

## Next {#next}

Actors can also [send messages](../generated/messaging.md) to each other. And the lesson [Many at once](../learn/many.mdx) shows what goes wrong with two quick kids.
