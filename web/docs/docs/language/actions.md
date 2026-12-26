---
slug: /language/actions
sidebar_label: Actions and statements
---

# Actions and statements

An **action** is something that can happen: a kid takes a cookie, a message arrives, a day begins. A **statement** is one line of what the action does, such as `jar -= 1`.

You don’t call an action, and there is no order in which actions happen. Qedo looks at every action that is possible at the moment, and tries them all.

New to words such as `var` and `expect`? See [Words in the examples](types.md#words). It also says how to try an example. Words such as `always` and `eventually` are explained in [Rules](../properties.md).

## What an action is {#actions}

```qedo
model "Cookie jar"

var jar: 0..3 = 3

action Eat:
    when jar > 0
    jar -= 1

action Bake:
    when jar == 0
    jar = 3
```

- `Eat` is the name. Choose a word that says what happens.
- `when jar > 0` says at which moments it can happen. This is called a **guard**. Without a `when`, it can always happen.
- `jar -= 1` says what changes.

One action is one **step**. It happens all at once: nobody sees a half-finished step, and nobody can get in between. If something in the real world takes several steps, write [a process](actors.md#processes) or several actions.

**Can happen** is not **must happen**. In this model `Eat` is possible with 1 cookie, but nothing says when. For rules such as “the jar gets empty some day”, Qedo assumes that an action which stays possible also happens at some time. [Fairness](../properties.md#fairness-what-liveness-assumes) explains this.

### Actions with parameters {#parameters}

With a **parameter**, one action stands for many. Write a name and a type in parentheses:

```qedo
const Names = {ana, ben}
var jar: 0..3 = 3
var eaten: map Names to 0..3 = {ana: 0, ben: 0}

action Eat(who: Names, n: 1..2):
    when jar >= n
    jar -= n
    eaten[who] += n

done when jar == 0
```

You never say who eats, or how many. Qedo tries every kid with every number, so this action stands for four: Ana takes 1, Ana takes 2, Ben takes 1, Ben takes 2.

It is a short way to write [`pick who from Names`](#pick) at the top of the action.

### Options {#options}

An option in parentheses says how much you can rely on an action. It comes after the name and the parameters:

```qedo
var jar: 0..1 = 1

action Eat:
    when jar > 0
    jar -= 1

action Bake (unfair):
    when jar == 0
    jar = 1

expect "it gets empty": eventually jar == 0
```

| Option            | What it says                                                                                          |
| ----------------- | ----------------------------------------------------------------------------------------------------- |
| none              | If it stays possible, it happens some day.                                                            |
| `(unfair)`        | It may happen, but nobody promises it. Use this for people, and for anything that can stay away.      |
| `(strongly fair)` | It happens some day, even if it is possible only now and then, as long as that comes again and again. |
| `(progress)`      | This is the useful work. Qedo then reports a run that goes round for ever without it.                 |

You can write two of them with a comma: `(unfair, progress)`. `(progress)` adds a check of its own. The other two matter only for that check, and for rules about what must happen in the end. [Fairness](../properties.md#fairness-what-liveness-assumes) and [Livelock](../properties.md#livelock) have the details.

**Watch out:** the promise is for the action, not for each value of a parameter or a [`pick`](#pick). `Eat(who: Names)` happens some day, but it may be Ana every time. If every kid must get a turn, use [an actor](actors.md): `actor Kid in Names`. Each copy has a promise of its own. If they can take the chance away from each other, as with one jar that is filled again and again, also write `(strongly fair)`. If nobody fills the jar, one kid can still eat everything. To forbid that, use a `when`. A step that changes nothing keeps the promise too, unless you write [`fair: Eat`](../properties.md#fair-lines) on a line of its own.

## All statements {#statements-in-an-action-handler-or-process-step}

You can use these in an action, in a step of a process and when a message arrives.

| I want to…                                    | Write                     |
| --------------------------------------------- | ------------------------- |
| [change a variable](#assign)                  | `jar -= 1`                |
| [allow the step only sometimes](#when)        | `when jar > 0`            |
| [let Qedo try every choice](#pick)            | `pick f from Flavour`     |
| [remember something for a moment](#let)       | `let left = jar - 1`      |
| [do one thing or another](#if)                | `if jar == 0:`            |
| [do something for each kind of value](#match) | `match light:`            |
| [do something for each one in a group](#for)  | `for n in Names:`         |
| [say what must be true here](#assert)         | `assert jar > 0, "empty"` |
| [say that nobody may ever get here](#fail)    | `fail "no such order"`    |

These have pages of their own. Most of them work only in certain places:

| Statement                      | Where, or what it does                                     | Read more                                                      |
| ------------------------------ | ---------------------------------------------------------- | -------------------------------------------------------------- |
| `then`, `loop`                 | in a process                                               | [Processes](actors.md#processes)                               |
| `stop`                         | ends a process. In an action, it skips the lines below it. | [Stop early](actors.md#stop)                                   |
| `send`, `broadcast`, `receive` | with a channel                                             | [Sending and receiving](../messaging.md#sending-and-receiving) |
| `spawn`                        | with a pool of actors                                      | [Actors that come and go](actors.md#pool)                      |
| `start retry for 2`            | with a timer, in an actor                                  | [Discrete time](../messaging.md#discrete-time)                 |

The lines run from top to bottom. Each one sees what the lines above it did:

```qedo
var jar: 0..3 = 3
var note: 0..3 = 3

action Eat:
    when jar > 0
    jar -= 1
    note = jar

done when jar == 0

expect "the note is right": always note == jar
```

`note` gets the new number, not the old one.

## Change a variable: `=`, `+=`, `-=` {#assign}

`=` stores a new value. `+=` and `-=` add to a number or take away from it.

```qedo
const Names = {ana, ben}
type Cookie = { size: 1..3, bites: 0..3 }

var jar: 0..9 = 3
var eaten: map Names to 0..3 = {ana: 0, ben: 0}
var mine: Cookie = Cookie { size: 2, bites: 0 }

actor Kid count 2:
    var happy: bool = false

action Party:
    when jar == 3
    jar += 2
    eaten[ana] = 1
    mine.bites += 1
    Kid[1].happy = true

done when jar == 5
```

On the left stands what you want to change: a variable, one key of a map, one place of a list, one field of a record, or a variable of a copy.

**Watch out:** `+=` and `-=` are for numbers. For a set, write `tried = with(tried, lemon)`. There is no `*=` and no `++`.

## Allow it only sometimes: `when` {#when}

If the condition after `when` is false, the step can’t happen. None of its lines change anything.

```qedo
var jar: 0..3 = 3
var open: bool = true

action Eat:
    when open
    when jar > 0
    jar -= 1

done when jar == 0
```

Two `when` lines mean that both must be true, just like `when open and jar > 0`.

All `when` lines come before the first change. If you write one below, Qedo says `` `when` must come before any change in a step ``. Write them at the top: an `assert` or a calculation above them that goes wrong is still an error, even if the step can’t happen.

**Watch out:** `when` and `if` are different. With `when jar > 0`, the action **can’t happen** if the jar is empty. With `if jar > 0:`, it **does happen**, but skips the lines below the `if`.

## Try every choice: `pick` {#pick}

`pick f from Flavour` takes one value and calls it `f`. Which one? Every one: Qedo goes on once with each of them. Use it for what somebody decides, or for what you can’t know.

```qedo
type Flavour = chocolate | lemon

var jar: map Flavour to 0..2 = {chocolate: 1, lemon: 2}
var last: Flavour or none = none

action Eat:
    pick f from Flavour
    when jar[f] > 0
    jar[f] -= 1
    last = f

done when all f in Flavour: jar[f] == 0

expect "somebody can like lemon best": possible last == lemon and jar[chocolate] == 1
```

You can pick from a set, a list, a range, a type that you named and that has a small number of values, an actor, or a set that you build: `pick f from {f for f in Flavour if jar[f] > 0}`.

The name `f` lasts until the end of the step. If the `pick` stands in an indented part, such as below an `if`, the name ends with that part. You can’t change it.

**Watch out:** if there is nothing to pick from, the step can’t happen. And `pick` is not luck: Qedo doesn’t throw a die, it looks at all the sides.

### Some choices more often: `weighted` {#weighted}

A normal check tries every choice, so no choice comes more often than another. Only [random stories](../checking.md#simulate) throw a die. It has one side for each step that can happen next, and all sides are equally likely. With `weighted`, you make some sides heavier:

```qedo
type Snack = cookie | carrot

var jar: 0..30 = 30
var last: Snack or none = none

action Eat:
    when jar > 0 and last != carrot
    pick snack from Snack weighted {cookie: 9, carrot: 1}
    last = snack
    jar -= 1

done when jar == 0 or last == carrot

expect "thirty cookies": possible jar == 0 and last == cookie

check:
    engine simulate
    runs 1000
    seed 1
```

```text
Incomplete: a simulation follows only some runs. Each failure shown is real; a pass is not a proof.
```

Here Qedo takes `cookie` nine times as often as `carrot`. So a few of the 1000 stories have thirty cookies in a row. Without the weights, nearly no story would come so far.

- A weight is a whole number from 1. A value without a weight has the weight 1.
- The weights stand in a [map](types.md#map), which can also be a `const`. They are the same in every step, so they can’t use a variable.
- **Watch out:** the weights say which choice `Eat` makes, not how often `Eat` happens. And a normal check takes no notice of them: it still tries every choice.

## Remember for a moment: `let` {#let}

`let` gives a name to a value, only until the end of the step. It is not part of the state.

```qedo
var spot: (0..3, 0..3) = (0, 2)

action Jump:
    let (row, column) = spot
    let next = row + 1
    when next <= column
    spot = (next, column)

done when spot == (2, 2)
```

The first `let` takes [a tuple](types.md#tuple) apart and gives each part a name. The second one names a calculation.

It keeps the old value. After `let before = jar` and `jar -= 1`, `before` is still what the jar had at first.

**Watch out:** a name that you make in an indented part, such as below an `if`, ends with that part. So choose the value in one line: `let n = 1 if jar > 0 else 2`.

## One thing or another: `if`, `elif`, `else` {#if}

```qedo
var jar: 0..5 = 5
var mood: 0..2 = 2

action Eat:
    when jar > 0
    jar -= 1
    if jar > 3:
        mood = 2
    elif jar > 0:
        mood = 1
    else:
        mood = 0

done when jar == 0

expect "sad at the end": always (jar == 0 implies mood == 0)
```

Qedo goes from the top and takes the first part whose condition is true. `elif` is short for “else, if”. `else` is for everything that is left. You can leave out both.

If one line is enough, it can stand beside the condition: `if jar == 0: mood = 0`. This also works after `elif`, `else`, `case`, `for` and `loop`, but not after `action` or `process`.

To choose between two values, there is [a shorter way](expressions.md#if-else): `mood = 1 if jar > 0 else 0`.

## One part for each kind of value: `match` {#match}

`match` compares a value with several patterns, from the top, and takes the first one that fits. It is good for [choices](types.md#enum) and for [choices with details](types.md#union).

```qedo
type Msg = Order(cookies: 1..3, gift: bool) | Refill | Bye

var msg: Msg = Order(cookies: 2, gift: true)
var jar: 0..3 = 3
var presents: 0..1 = 0

action Read:
    match msg:
        case Order(gift: true, cookies: n):
            when jar >= n
            jar -= n
            presents = 1
            msg = Refill
        case Order(cookies: n):
            when jar >= n
            jar -= n
            msg = Refill
        case Refill:
            jar = 3
            msg = Bye
        case _:
            jar = 0

done when jar == 0
```

What can stand after `case`:

| Pattern                                  | Fits                                                                                 |
| ---------------------------------------- | ------------------------------------------------------------------------------------ |
| `Refill`                                 | this choice                                                                          |
| `Order(gift: true)`                      | an order that is a gift. You can leave out the other fields.                         |
| `Order(cookies: n)`                      | every order. `n` is a new name for the number of cookies, to use in the lines below. |
| `0`, `true` or a constant such as `Size` | exactly this value                                                                   |
| `none`                                   | nothing, for a type with [`or none`](types.md#optional)                              |
| `n`                                      | everything. `n` is a new name for the value.                                         |
| `_`                                      | everything, if you don’t need the value                                              |

If no pattern fits, the step still happens, and `match` does nothing.

**Watch out:** a word that is neither a choice nor a constant is a new name, and it fits everything. After a typo such as `case Refil:`, the cases below it are never used.

## Something for each: `for` {#for}

`for` does the lines below it once for each thing in a set, a list, a range or the keys of a map:

```qedo
const Names = {ana, ben}
var jar: 0..4 = 4
var eaten: map Names to 0..2 = {ana: 0, ben: 0}

action ShareOut:
    when jar >= 2
    for n in Names:
        eaten[n] += 1
        jar -= 1

done when jar == 0
```

All of it is still one step: Ana and Ben get their cookies at the same moment. A list goes from its first to its last place, a set of numbers from the smallest to the largest, and names in the order in which you first wrote them.

With two names, `for` takes a pair apart:

```qedo
const Friends = [(1, 2), (2, 3)]
var letters: map 1..3 to 0..3 = {1: 0, 2: 0, 3: 0}

action WriteToFriends:
    when letters[2] == 0
    for a, b in Friends:
        letters[b] += 1

done when letters[2] > 0
```

**Watch out:** `for` takes the pair apart, like `let (a, b) = …`. After `all`, `some`, `sum` and in `{… for a, b in …}`, two names mean [every pair of two things](expressions.md#several-names).

To pick only one of them, use [`pick`](#pick).

## This must be true here: `assert` {#assert}

`assert` is a rule in the middle of a step. If its condition is false, Qedo reports an error with your message and shows how it came to that.

```qedo
var jar: 0..3 = 1

action Eat:
    assert jar > 0, "somebody grabs into an empty jar"
    jar -= 1
```

```text
Eat tried a step and hit an error: somebody grabs into an empty jar
```

You can leave out the message. Then Qedo names the line.

**Watch out:** `when` prevents a step, `assert` complains about it. Use `when jar > 0` if nobody reaches into an empty jar. Use `assert` if it should never come to that, and you want to be told if it does.

## Nobody may get here: `fail` {#fail}

`fail` is an error as soon as a step reaches it. Use it for a case that should be impossible:

```qedo
type Flavour = chocolate | lemon | broccoli

var order: Flavour = any

action Bake:
    match order:
        case chocolate:
            order = lemon
        case lemon:
            order = chocolate
        case _:
            fail "nobody bakes that"
```

```text
Bake tried a step and hit an error: nobody bakes that
```

## What counts as an error {#errors}

Some mistakes stop a step in the middle. Qedo then shows the way there under `no runtime errors`. You don’t have to write a rule for them:

- a variable would get a value [outside its type](types.md#range)
- `assert` is false, or a step reaches `fail`
- a list has no such place, a map has no such key, or a message has no such field
- `first`, `last`, `rest`, `min` or `max` of something empty
- a division by zero
- `choose` finds nothing that fits
- a value is of the wrong kind, such as `+= 1` on a set. Qedo notices some of these only when it gets there.

## Next {#next}

So far, nobody in particular does these things. [Actors and processes](actors.md) say who does them, and what each one does after another.
