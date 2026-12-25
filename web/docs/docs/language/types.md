---
slug: /language/types
sidebar_label: Types and values
---

# Types and values

A **value** is one thing that a model can remember, such as `3`, `true` or `lemon`. A **type** says which values are allowed.

You write the type of a variable after its name and a colon. In `var jar: 0..3 = 3`, the type is `0..3`, so `jar` can be 0, 1, 2 or 3. It starts with the value 3.

Types do two jobs:

- **They catch mistakes.** If a step would put 4 into this `jar`, Qedo stops there and shows how it came to that.
- **They keep the work small.** Qedo looks at every value that can really occur. With small types, it can look at all of them.

## Words in the examples {#words}

The examples on this page are small pieces of a model. If you have never written one, start with [Your first file](../learn/first-file.mdx). These are the words that you meet here:

| Word                     | What it does                                                                                                                                        |
| ------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| `var`                    | something that the model remembers, with its type and its first value                                                                               |
| `const`                  | a name for a value that never changes                                                                                                               |
| `action`                 | something that can happen, in one step                                                                                                              |
| `action Eat(who: Names)` | the action can happen with each of the names. Qedo tries all of them.                                                                               |
| `when`                   | the action can only happen if this is true                                                                                                          |
| `=`                      | puts a new value into a variable: `jar = 2`                                                                                                         |
| `+=` and `-=`            | add to a number or take away from it: `jar -= 1` makes it one less                                                                                  |
| `==` and `!=`            | ask whether two values are the same, or not the same                                                                                                |
| `pick f from …`          | takes one of several values and calls it `f`. Qedo tries each of them.                                                                              |
| `done when`              | says what a good ending looks like. If nothing more can happen anywhere else, Qedo reports a [deadlock](../properties.md#deadlock-and-termination). |
| `expect "a name":`       | a rule. Like this, it is only about the start. With `always` before the condition, it must be [true all the time](../properties.md).                |
| `possible`               | the rule holds if there is a way to such a moment                                                                                                   |
| `eventually`             | the rule holds if such a moment always comes, sooner or later                                                                                       |
| `P implies Q`            | if `P` is true, `Q` must be true as well                                                                                                            |
| `actor Kid count 2`      | two kids who take steps, `Kid[1]` and `Kid[2]`                                                                                                      |
| `0..3`                   | the whole numbers from 0 to 3                                                                                                                       |
| `check:`                 | settings for the check                                                                                                                              |

To try an example, write `model "Try it"` above it. If it has no action, Qedo reports a deadlock, because nothing can happen. That says nothing about the type.

## Which type do I need? {#types-and-values}

| I want to remember…                                | Type                                | A value                  |
| -------------------------------------------------- | ----------------------------------- | ------------------------ |
| [yes or no](#bool)                                 | `bool`                              | `true`                   |
| [a small number](#range)                           | `0..10`                             | `3`                      |
| [a number, and I don’t know how large](#int)       | `int`                               | `3`                      |
| [one of a few choices](#enum)                      | `type Flavour = lemon \| vanilla`   | `lemon`                  |
| [one of a few choices, some with details](#union)  | `type Msg = Order(n: 1..3) \| Bye`  | `Order(n: 2)`            |
| [things that belong together, with names](#record) | `type Cookie = { size: 1..3 }`      | `Cookie { size: 2 }`     |
| [things that belong together, in short](#tuple)    | `(Flavour, 0..3)`                   | `(lemon, 3)`             |
| [some of them, in no order](#set)                  | `set of Flavour`                    | `{lemon, vanilla}`       |
| [some of them, in order](#list)                    | `list of Flavour max 3`             | `[lemon, lemon]`         |
| [something about each of them](#map)               | `map Flavour to 0..3`               | `{lemon: 1, vanilla: 0}` |
| [something that can also be missing](#optional)    | `Flavour or none`                   | `none`                   |
| [who it is](#actor)                                | the name of an actor, such as `Kid` | `Kid[1]`                 |

Qedo has no text and no numbers with a decimal point. [What you can’t write](#not-types) says what to use instead.

## Yes or no: `bool` {#bool}

A `bool` is `true` or `false`. Use it for something that is so or not so: a lid is open, a lamp is on, a payment has arrived.

```qedo
var open: bool = false

action OpenLid:
    when not open
    open = true

action CloseLid:
    when open
    open = false
```

A `bool` is a condition by itself. You write `when open`, not `when open == true`. The opposite is `not open`.

Every comparison gives a `bool` too:

| Write            | You get |
| ---------------- | ------- |
| `2 > 1`          | `true`  |
| `2 == 1`         | `false` |
| `not (2 == 1)`   | `true`  |
| `true and false` | `false` |
| `true or false`  | `true`  |

To let Qedo try both, write `pick b from {true, false}`.

**Watch out:** `true` is not the number 1. To count, use a number.

## A number in a range: `0..10` {#range}

`0..10` is every whole number from 0 to 10, with both ends. Use it for almost every number: cookies in a jar, tries that are left, people in a queue.

```qedo
var jar: 0..3 = 3

action Eat:
    when jar > 0
    jar -= 1

action Bake:
    jar += 1
```

The jar is full, but `Bake` has no `when` line that forbids one more. Qedo says so:

```text
Bake tried a step and hit an error: `jar` would become 4; its type is 0..3
```

This is a real mistake in the model, not a number that is cut off. Add `when jar < 3` to `Bake`, so that it stops at the largest number. If 4 cookies are fine, use `0..4` and `when jar < 4`.

The ends can be below zero, and they can use constants:

```qedo
const Size = 3
var jar: 0..Size = Size
var degrees: -5..5 = -2
```

A range is also a set of numbers, so you can ask about it:

| Write              | You get | In words                                                  |
| ------------------ | ------- | --------------------------------------------------------- |
| `2 in 1..3`        | `true`  | is 2 one of them?                                         |
| `4 in 1..3`        | `false` | is 4 one of them?                                         |
| `len(1..3)`        | `3`     | how many are there?                                       |
| `sum n in 1..3: n` | `6`     | go through them, call each one `n`, and add up: 1 + 2 + 3 |

**Watch out:** make the range as small as you can. A mistake with 1000 cookies often shows with 3 cookies too, and Qedo finds it much faster.

## Any whole number: `int` {#int}

`int` is a whole number without a range of its own. Use it while you don’t know yet how large a number gets.

Qedo can’t try numbers without end. So it follows an `int` from -8 to 8 only, and tells you if there was more to see:

```qedo
var total: int = 0

action Add:
    total += 1
```

```text
Incomplete: exploration stopped at the `int` range. Results cover only the explored part; a pass is not a proof.
```

That differs from a range such as `0..8`. Leaving a range is a mistake. Leaving the bounds of `int` only means that Qedo did not look further on this path.

That can hide a broken rule. Anything that goes wrong after this step stays unseen, even if it has nothing to do with the number. So when you see `Incomplete`, make the bounds larger or make the model stop earlier.

You can choose the bounds in the `check:` block:

```qedo
var total: int = 0

action Add:
    when total < 20
    total += 1

done when total == 20

check:
    int in 0..20
```

**Watch out:** the first value must be inside these bounds, so `var total: int = 9` needs a line such as `int in 0..20`. If you know the largest number, use a range instead.

## One of a few choices: an enum {#enum}

`type` makes a new type. Put `|`, which means “or”, between the choices. Such a type is also called an **enum**.

```qedo
type Flavour = chocolate | vanilla | lemon

var best: Flavour = lemon

action ChangeMind:
    pick f from Flavour
    when f != best
    best = f
```

The choices are new words that you make up. They stand for themselves: `lemon` is not a number and not text.

Compare them with `==` and `!=`. To do something different for each choice, use `match`:

```qedo
type Light = red | yellow | green
var light: Light = red

action Change:
    match light:
        case red:
            light = green
        case green:
            light = yellow
        case yellow:
            light = red
```

Each `case` names one of the choices. Mind the spelling: a word that is not a choice, such as `case rde:`, is not an error. It counts as a new name that fits every value, so the cases below it are never used.

The name of the type is also the set of all its choices:

```qedo
type Flavour = chocolate | vanilla | lemon
var best: Flavour = lemon
```

| Write                      | You get                                            |
| -------------------------- | -------------------------------------------------- |
| `best == lemon`            | `true`                                             |
| `best in {lemon, vanilla}` | `true`                                             |
| `len(Flavour)`             | `3`                                                |
| `best < vanilla`           | error: `cannot compare lemon with vanilla by size` |

If the list gets long, continue it on the next lines. Each of them starts with `|`:

```qedo
type Flavour = chocolate
    | vanilla
    | lemon
```

**Watch out:** a word can belong to one type only. A second type with a choice `lemon` is an error: `` `lemon` is declared more than once ``.

## Choices with details: a union {#union}

Some choices need more than a name. An order says how many cookies, but a goodbye says nothing more. Put the details in parentheses after the choice, each with a name and a type. Such a type is called a **union**, and its details are **fields**. Most models use one for their messages.

```qedo
type Msg = Order(cookies: 1..3) | Bye

var last: Msg = Order(cookies: 2)
```

| Write                       | You get |
| --------------------------- | ------- |
| `last == Order(cookies: 2)` | `true`  |
| `last == Order(cookies: 3)` | `false` |
| `last == Bye`               | `false` |
| `last.cookies`              | `2`     |

A choice without details has no parentheses: write `Bye`, not `Bye()`.

Only an order has `cookies`. If you don’t know which choice it is, ask with `match`. A new name in the pattern, here `n`, takes the value of the field:

```qedo
type Msg = Order(cookies: 1..3) | Bye

var last: Msg = Order(cookies: 2)
var baked: 0..3 = 0

action Read:
    match last:
        case Order(cookies: n):
            baked = n
            last = Bye
        case Bye:
            baked = 0
            last = Order(cookies: 1)
```

**Watch out:** reading a field that isn’t there is an error:

```qedo
type Msg = Order(cookies: 1..3) | Bye
var last: Msg = Bye
expect "a big order": last.cookies == 3
```

```text
Bye has no field `cookies`
```

You also can’t change one field of such a value. Put in a new value instead: `last = Order(cookies: 3)`.

## Things that belong together: a record {#record}

A **record** keeps several values under one name. Every value of the type has all the fields.

```qedo
type Flavour = chocolate | lemon
type Cookie = { flavour: Flavour, bites: 0..3 }

var mine: Cookie = Cookie { flavour: lemon, bites: 3 }

action Bite:
    when mine.bites > 0
    mine.bites -= 1

done when mine.bites == 0
```

- To write a value, start with the name of the type and give every field.
- To read a field, write a dot and its name: `mine.bites`.
- To change one field, assign to it. The others stay as they are.

The order of the fields doesn’t matter:

```qedo
type Flavour = chocolate | lemon
type Cookie = { flavour: Flavour, bites: 0..3 }
var mine: Cookie = Cookie { flavour: lemon, bites: 3 }
```

| Write                                         | You get |
| --------------------------------------------- | ------- |
| `mine.flavour`                                | `lemon` |
| `mine == Cookie { bites: 3, flavour: lemon }` | `true`  |

**Watch out:** without the name of the type, `{ flavour: lemon, bites: 3 }` means [a map](#map), so Qedo complains that `flavour` is not defined. And a record type needs a name: write `type Cookie = { … }` first, then `var mine: Cookie`.

## Things that belong together, in short: a tuple {#tuple}

A **tuple** also keeps several values together, but they have places instead of names. The first place is number 0. Use it for a small pair, such as a row and a column. If you have to think about what place 2 was, use [a record](#record).

```qedo
var spot: (0..3, 0..3) = (1, 2)
```

| Write                   | You get                                                                                  |
| ----------------------- | ---------------------------------------------------------------------------------------- |
| `spot[0]`               | `1`                                                                                      |
| `spot[1]`               | `2`                                                                                      |
| `spot == (1, 2)`        | `true`                                                                                   |
| `spot == (2, 1)`        | `false`                                                                                  |
| `(1, 2) < (1, 3)`       | `true`                                                                                   |
| `(1, true) < (2, true)` | error: `tuples are compared by their numbers; (1, true) and (2, true) hold other values` |

With `<`, place 0 counts first. If those are the same, place 1 decides. This works only if all the parts are numbers.

`let` takes a tuple apart and gives each part a name. You can also change one place:

```qedo
var spot: (0..3, 0..3) = (1, 2)

action Swap:
    let (row, column) = spot
    when row < column
    spot = (column, row)

action GoLeft:
    when spot[1] != 0
    spot[1] = 0

done when spot[0] == 0 or spot[1] == 0
```

**Watch out:** `spot[2]` is an error here, because the places are 0 and 1.

## Some of them, in no order: a set {#set}

A **set** is a bag of different things. Each thing is in it once or not at all, and there is no first or last. Use it for who is waiting, which flavours somebody tried, or which messages have arrived.

```qedo
type Flavour = chocolate | vanilla | lemon

var tried: set of Flavour = {}

action Taste:
    pick f from Flavour
    when f not in tried
    tried = with(tried, f)

done when len(tried) == 3
```

`{}` is the empty set. `with(tried, f)` is the same set with `f` in it, and `without(tried, f)` is the set without it.

```qedo
type Flavour = chocolate | vanilla | lemon
var tried: set of Flavour = {lemon, vanilla}
```

| Write                                | You get                       | In words                                       |
| ------------------------------------ | ----------------------------- | ---------------------------------------------- |
| `lemon in tried`                     | `true`                        | is it in there?                                |
| `chocolate not in tried`             | `true`                        | is it not in there?                            |
| `len(tried)`                         | `2`                           | how many are there?                            |
| `tried == {vanilla, lemon}`          | `true`                        | the order makes no difference                  |
| `{lemon, lemon}`                     | `{lemon}`                     | twice is the same as once                      |
| `with(tried, chocolate)`             | `Flavour`                     | now all of them are in                         |
| `without(tried, lemon)`              | `{vanilla}`                   | take one out                                   |
| `tried \| {chocolate}`               | `{chocolate, vanilla, lemon}` | what is in one or the other                    |
| `tried & {lemon, chocolate}`         | `{lemon}`                     | what is in both                                |
| `tried - {lemon}`                    | `{vanilla}`                   | what is only in the first                      |
| `{lemon} subset of tried`            | `true`                        | are all of these in there?                     |
| `{f for f in Flavour if f != lemon}` | `{chocolate, vanilla}`        | every flavour `f`, but only if it is not lemon |

**Watch out:** `+=` works with numbers only. Write `tried = with(tried, lemon)`.

## Some of them, in order: a list {#list}

A **list** has a first thing, a second thing and so on, and the same thing can be in it twice. Use it for a queue, or for what happened one after another.

`max` is required. It says how long the list may get.

```qedo
type Flavour = chocolate | lemon

var orders: list of Flavour max 2 = []

action Ask:
    pick f from Flavour
    when len(orders) < 2
    orders = append(orders, f)

action Bake:
    when len(orders) > 0
    orders = rest(orders)
```

Here `Ask` adds an order at the end, and `Bake` takes away the first one. So whoever comes first is served first.

```qedo
type Flavour = chocolate | lemon
var orders: list of Flavour max 3 = [lemon, chocolate]
```

| Write                               | You get                                           | In words                                           |
| ----------------------------------- | ------------------------------------------------- | -------------------------------------------------- |
| `orders[0]`                         | `lemon`                                           | the first one has number 0                         |
| `orders[1]`                         | `chocolate`                                       | the second one has number 1                        |
| `first(orders)`                     | `lemon`                                           | the first one                                      |
| `last(orders)`                      | `chocolate`                                       | the last one                                       |
| `rest(orders)`                      | `[chocolate]`                                     | all but the first                                  |
| `append(orders, lemon)`             | `[lemon, chocolate, lemon]`                       | one more at the end                                |
| `orders + [lemon]`                  | `[lemon, chocolate, lemon]`                       | two lists after each other                         |
| `[f for f in orders if f != lemon]` | `[chocolate]`                                     | every `f` in the list, but only if it is not lemon |
| `len(orders)`                       | `2`                                               | how many are there?                                |
| `lemon in orders`                   | `true`                                            | is it in there?                                    |
| `orders == [chocolate, lemon]`      | `false`                                           | here the order matters                             |
| `orders[2]`                         | error: `position 2 is outside a list of length 2` | there is no third one                              |

You can change one place, as in `orders[0] = chocolate`, if the list has it.

**Watch out:** a list that grows past its `max` is an error, just like a number that leaves its range. That is why `Ask` says `when len(orders) < 2`.

## Something about each of them: a map {#map}

A **map** remembers one value for each thing in a group. The things are the **keys**. Here the keys are the flavours, and the map remembers how many cookies there are of each:

```qedo
type Flavour = chocolate | lemon

var jar: map Flavour to 0..3 = {chocolate: 3, lemon: 1}

action Eat:
    pick f from Flavour
    when jar[f] > 0
    jar[f] -= 1

done when all f in Flavour: jar[f] == 0
```

`jar[lemon]` reads the value of one key, and `jar[lemon] = 2` changes it.

A map always has a value for **every** key. If you forget one, Qedo refuses to start:

```qedo
type Flavour = chocolate | lemon
var jar: map Flavour to 0..3 = {chocolate: 3}
```

```text
Model error: the initial value of `jar` is {chocolate: 3}, outside its type map {chocolate, lemon} to 0..3
```

If all keys start with the same value, you don’t have to list them. Both of these say “for each flavour `f`, the value is 3”:

```qedo
type Flavour = chocolate | lemon
var jar: map Flavour to 0..3 = map f in Flavour: 3
var other: map Flavour to 0..3 = {f: 3 for f in Flavour}
```

What you can ask about a map:

```qedo
type Flavour = chocolate | lemon
var jar: map Flavour to 0..3 = {chocolate: 3, lemon: 1}
```

| Write                          | You get              | In words                         |
| ------------------------------ | -------------------- | -------------------------------- |
| `jar[lemon]`                   | `1`                  | the value of one key             |
| `keys(jar)`                    | `{chocolate, lemon}` | all the keys                     |
| `values(jar)`                  | `[3, 1]`             | all the values, in order of keys |
| `len(jar)`                     | `2`                  | how many keys?                   |
| `sum f in Flavour: jar[f]`     | `4`                  | all cookies together             |
| `all f in Flavour: jar[f] > 0` | `true`               | is there one of each?            |

**Watch out:** `for`, `all`, `in` and the like go through the **keys** of a map, not through its values. The keys can’t be `int`, because Qedo has to list them all.

## Maybe nothing: `or none` {#optional}

`none` means that there is no value. A variable can only be `none` if its type says so, with `or none`. Use it for something that may be missing: who holds the last cookie, or what was eaten last.

```qedo
type Flavour = chocolate | lemon

var eaten: Flavour or none = none

action Eat:
    when eaten == none
    pick f from Flavour
    eaten = f

action Forget:
    when eaten != none
    eaten = none
```

Check that there is a value before you calculate with it. `match` does both in one go. Here `n` is the number if there is one:

```qedo
var table: 1..3 or none = none

action Move:
    match table:
        case none:
            table = 1
        case n:
            when n < 3
            table = n + 1

done when table == 3
```

**Watch out:** `none` is not 0 and not `false`. You can compare it with `==`, but you can’t calculate with it:

```qedo
var table: 1..3 or none = none
```

| Write           | You get                              |
| --------------- | ------------------------------------ |
| `table == none` | `true`                               |
| `table == 1`    | `false`                              |
| `table + 1`     | error: `expected a number, got none` |

## Who it is: a copy of an actor {#actor}

An **actor** is somebody who takes steps. `actor Kid count 2` makes two of them, `Kid[1]` and `Kid[2]`. Each one is a **copy** of `Kid`, with variables of its own.

The name of an actor is a type too, and its values are the copies. Use it to remember **who**: who holds the lock, who asked first, whose turn it is.

```qedo
actor Kid count 2:
    action GrabSpoon:
        when spoon == none
        spoon = me
    action PutBack:
        when spoon == me
        spoon = none

var spoon: Kid or none = none
```

Inside an actor, `me` is the copy that takes the step. So `spoon = me` means “I have the spoon now”.

From a copy you get to its variables with a dot. `id` is its number:

```qedo
actor Kid count 2:
    var eaten: 0..3 = 0

var turn: Kid = Kid[1]
```

| Write            | You get            | In words                       |
| ---------------- | ------------------ | ------------------------------ |
| `turn == Kid[1]` | `true`             | is it the first kid’s turn?    |
| `turn.eaten`     | `0`                | a variable of that kid         |
| `turn.id`        | `1`                | the number of that kid         |
| `Kid`            | `{Kid[1], Kid[2]}` | without a number: all the kids |
| `len(Kid)`       | `2`                | how many kids are there?       |

If the copies have names, as in `actor Kid in Names`, then `id` is the name, and you write `Kid[ana]`. An actor with nothing but a name, such as `actor Grandma:`, is only one. Then its name alone is the value, without a number. [Actors and processes](actors.md) has more.

**Watch out:** the number is not the kid. `turn == 1` is an error here. Write `turn == Kid[1]` or `turn.id == 1`.

## Another name for a type {#alias}

If you use a type often, give it a name with `type`. Then you change it in one place.

```qedo
type Amount = 0..3

var jar: Amount = 3
var bowl: Amount = 0
```

It is the same type as before, with a shorter name. You can also give a name to a longer one, such as `type Shelf = map 1..3 to Amount`. A type from [a module](modules.md#modules) has the name of the module in front, as in `Lock.Owners`.

## Names that you list in a constant {#constant-set}

A constant that is a set can be a type as well. This is the usual way to give the copies of an actor names:

```qedo
const Names = {ana, ben}

actor Kid in Names:
    var eaten: 0..3 = 0

var winner: Names or none = none
```

`ana` and `ben` are new words here, just like the choices of [a type](#enum). They can also be some of the choices of a type that you have, as in `const Sour = {lemon}`, but you can’t mix old and new words in one set.

It also works with numbers, if only some of them are allowed:

```qedo
const Coins = {1, 5, 10}
var coin: Coins = 5
```

**Watch out:** give the set a name first. `var coin: {1, 5, 10} = 5` is an error.

## Types inside types {#nested}

You can build types from other types, as deep as you need:

```qedo
type Flavour = chocolate | lemon

# for each shelf, the set of flavours on it
var shelves: map 1..2 to set of Flavour = {1: {lemon}, 2: {}}

# rows and columns of a board; an empty field is none
type Mark = x | o
var board: map 1..2 to map 1..2 to Mark or none = map r in 1..2: map c in 1..2: none

action Draw:
    pick row from 1..2
    pick column from 1..2
    when board[row][column] == none
    board[row][column] = x

done when all r, c in 1..2: board[r][c] != none
```

Read them from left to right: `board` is a map from rows to a map from columns to a mark or `none`.

`or none` belongs to the type just before it. So `set of Flavour or none` is a set that can have `none` in it. If the whole set may be missing, use parentheses. With a list, it depends on the place:

| Type                            | A value         | In words                          |
| ------------------------------- | --------------- | --------------------------------- |
| `set of Flavour or none`        | `{none, lemon}` | a thing in the set can be `none`  |
| `(set of Flavour) or none`      | `none`          | the whole set can be missing      |
| `list of Flavour or none max 2` | `[none, lemon]` | a thing in the list can be `none` |
| `list of Flavour max 2 or none` | `none`          | the whole list can be missing     |

## How many values is that? {#size}

Each type has a number of values, and a larger type can mean more work for Qedo. This is how fast the number grows:

```qedo
type Flavour = chocolate | vanilla | lemon
type Pair = (bool, 0..3)
type Bag = set of Flavour
type Queue = list of Flavour max 2
type Jar = map Flavour to 0..3
type Maybe = Flavour or none
```

| Write          | You get | Why                                          |
| -------------- | ------- | -------------------------------------------- |
| `len(Flavour)` | `3`     | one for each choice                          |
| `len(Maybe)`   | `4`     | the three flavours and `none`                |
| `len(Pair)`    | `8`     | 2 times 4                                    |
| `len(Bag)`     | `8`     | each flavour is in or out: 2 × 2 × 2         |
| `len(Queue)`   | `13`    | 1 empty list, 3 with one flavour, 9 with two |
| `len(Jar)`     | `64`    | 4 for each flavour: 4 × 4 × 4                |

Qedo only visits the values that your model can reach, which are often far fewer. If a check is slow, [Checking models](../checking.md#keeping-the-state-space-small) helps you to make the model smaller.

## What you can’t write {#not-types}

| You may look for                            | Use instead                                                                                                                          |
| ------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| text, such as `"lemon"`                     | [a choice](#enum): `lemon`. Quotes are only for names of models, rules and files, and for what Qedo prints after `assert` or `fail`. |
| `1.5`                                       | whole numbers in a smaller unit, such as cents or half cookies                                                                       |
| a date or a time                            | a small number that counts days or ticks, or [a timer](../messaging.md#discrete-time)                                                |
| a list without `max`                        | a small `max`; two or three are often enough                                                                                         |
| a type that contains itself, such as a tree | a map from each thing to its parent, for example `map Folder to Folder or none`                                                      |

The tree looks like this:

```qedo
type Folder = home | photos | summer

var parent: map Folder to Folder or none = {home: none, photos: home, summer: photos}
```

| Write            | You get  |
| ---------------- | -------- |
| `parent[summer]` | `photos` |
| `parent[home]`   | `none`   |

## Next {#next}

[Variables and constants](variables.md) shows every way to start. [Expressions](expressions.md) lists everything that you can calculate with these values.
