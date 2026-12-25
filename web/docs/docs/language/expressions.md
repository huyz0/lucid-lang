---
slug: /language/expressions
sidebar_label: Expressions
---

# Expressions

An **expression** is anything that has a value: `3`, `jar + 1`, `jar > 0 and open`. You write one after `=`, after `when`, in a rule, and wherever a value is needed. Working one out never changes anything.

New to words such as `action` and `when`? See [Words in the examples](types.md#words). It also says how to try an example.

This page shows everything that you can calculate. In the tables, **Write** is the expression and **You get** is its value.

## What do I need? {#overview}

| I want to…                                   | Write, for example                   |
| -------------------------------------------- | ------------------------------------ |
| [calculate](#numbers)                        | `jar + 1`                            |
| [compare](#compare)                          | `jar >= 2`                           |
| [join conditions](#logic)                    | `open and jar > 0`                   |
| [say “if this, then that”](#implies)         | `open implies jar > 0`               |
| [choose between two values](#if-else)        | `1 if open else 0`                   |
| [look inside a value](#inside)               | `eaten[ana]`, `cookie.size`          |
| [work with sets](#sets)                      | `tried \| {lemon}`                   |
| [ask about all of them, or some](#all-some)  | `all k in Kid: k.eaten > 0`          |
| [count or add up](#count-sum)                | `sum k in Kid: k.eaten`              |
| [find one](#choose)                          | `choose n in 1..9: n > 4`            |
| [build a set, list or map](#comprehensions)  | `{n * 2 for n in 1..3}`              |
| [go through values and keep a result](#fold) | `fold t from 1 for i in 1..4: t * i` |
| [use a function](functions.md)               | `len(tried)`, `min(a, b)`            |
| [give a calculation a name](#helpers)        | `def total = jar + bowl`             |

Conditions about time, such as `always`, work only [in rules](../generated/properties.md).

## Numbers {#numbers}

Qedo has whole numbers only.

| Write      | You get                   | In words                                  |
| ---------- | ------------------------- | ----------------------------------------- |
| `2 + 3`    | `5`                       | plus                                      |
| `2 - 3`    | `-1`                      | minus                                     |
| `2 * 3`    | `6`                       | times                                     |
| `7 / 2`    | `3`                       | divided by, without the rest              |
| `7 mod 2`  | `1`                       | the rest: 7 is 3 times 2, and 1 is left   |
| `-(2 + 3)` | `-5`                      | the same number on the other side of zero |
| `7 / 0`    | error: `division by zero` | nobody can do that                        |

`mod` is good for things that go round, such as the hours of a clock. `(hour + 1) mod 12` goes from 11 back to 0:

```qedo
var hour: 0..11 = 0

action Tick:
    hour = (hour + 1) mod 12
```

**Watch out:** with numbers below zero, `/` cuts towards zero, but `mod` is never below zero:

| Write      | You get |
| ---------- | ------- |
| `-7 / 2`   | `-3`    |
| `-7 mod 4` | `1`     |

A step in between can be larger than the type of a variable. Only the value that you store must fit.

## Compare {#compare}

A comparison is `true` or `false`.

| Write    | You get | In words           |
| -------- | ------- | ------------------ |
| `2 == 2` | `true`  | is the same as     |
| `2 != 2` | `false` | is not the same as |
| `1 < 2`  | `true`  | is less than       |
| `2 <= 2` | `true`  | is at most         |
| `1 > 2`  | `false` | is more than       |
| `2 >= 2` | `true`  | is at least        |

`==` and `!=` work for all values, for example two sets or two copies of an actor. `<` and the others need numbers, or [tuples](types.md#tuple) of numbers.

**Watch out:** one `=` stores a value, two ask a question. Write `jar = 2` to change the jar, and `jar == 2` to ask about it.

And don’t write two comparisons in a row, as in `1 < jar < 3`. Write `1 < jar and jar < 3`, or `jar == 2`.

If the two sides are different kinds of values, such as a number and a flavour, they can never be the same, and Qedo reports a mistake. But it doesn’t warn you about a number that is out of reach: `jar == 9` is just `false`, even if the jar never holds more than 3.

## Join conditions: `and`, `or`, `not` {#logic}

These three words make one condition out of others.

```qedo
var open: bool = true
var jar: 0..3 = 0
```

| Write                    | You get | In words                               |
| ------------------------ | ------- | -------------------------------------- |
| `open and jar > 0`       | `false` | both must be true                      |
| `open or jar > 0`        | `true`  | one is enough, and both are fine too   |
| `not open`               | `false` | the opposite                           |
| `not (open and jar > 0)` | `true`  | the opposite of everything in brackets |

Qedo stops as soon as the answer is clear. So you can first ask whether something is there, and then use it: in `len(orders) > 0 and orders[0] == lemon`, the right side is looked at only if the list has something in it.

**Watch out:** `and` is stronger than `or`, just as `*` is stronger than `+`. If you use both, add parentheses:

| Write                       | You get |
| --------------------------- | ------- |
| `true or false and false`   | `true`  |
| `(true or false) and false` | `false` |

## If this, then that: `implies` {#implies}

`A implies B` means: whenever A is true, B is true too. It says nothing about the times when A is false, so then the whole thing is `true`.

| Write                 | You get | In words                                         |
| --------------------- | ------- | ------------------------------------------------ |
| `true implies true`   | `true`  | it rains, and I have my umbrella                 |
| `true implies false`  | `false` | it rains, and I have none: the promise is broken |
| `false implies false` | `true`  | no rain, so the promise says nothing             |
| `false implies true`  | `true`  | no rain, but I have it anyway                    |

It is made for rules. “When somebody eats, the lid is open”:

```qedo
var open: bool = false
var eating: bool = false

action Start:
    when not eating
    open = true
    eating = true

action Finish:
    when eating
    eating = false
    open = false

expect "nobody eats through the lid": always (eating implies open)
```

**Watch out:** a rule with `implies` also holds if the left side is never true. Add a rule with [`possible`](../generated/properties.md#reachability) to see that it can be.

## One value or another: `if … else` {#if-else}

`A if C else B` is A when C is true, and B when it is not:

```qedo
var jar: 0..3 = 2
```

| Write                       | You get |
| --------------------------- | ------- |
| `1 if jar > 0 else 0`       | `1`     |
| `(1 if jar > 5 else 0) + 5` | `5`     |

There is always an `else`, because the expression needs a value in both cases. To _do_ one thing or another, use [the statement `if`](actions.md#if).

## Look inside a value {#inside}

Square brackets take one thing out of a map, a list or a tuple. A dot takes a field of a record or a message, or a variable of an actor.

```qedo
type Flavour = chocolate | lemon
type Cookie = { flavour: Flavour, bites: 0..3 }

var stock: map Flavour to 0..3 = {chocolate: 3, lemon: 1}
var orders: list of Flavour max 3 = [lemon, chocolate]
var mine: Cookie = Cookie { flavour: lemon, bites: 2 }
actor Kid count 2:
    var eaten: 0..3 = 0
```

| Write          | You get | In words                                      |
| -------------- | ------- | --------------------------------------------- |
| `stock[lemon]` | `1`     | the value for this key                        |
| `orders[0]`    | `lemon` | the first one, because counting starts with 0 |
| `mine.bites`   | `2`     | a field                                       |
| `Kid[2].eaten` | `0`     | a variable of the second kid                  |
| `Kid[2].id`    | `2`     | the number of that kid                        |

You can go deeper: `shelves[2][lemon]` first takes shelf 2, and then the lemon cookies on it.

## Sets {#sets}

With two [sets](types.md#set) you can ask what is in both, in one of them, or only in the first.

```qedo
type Flavour = chocolate | vanilla | lemon

var ana: set of Flavour = {lemon, vanilla}
var ben: set of Flavour = {lemon, chocolate}
```

| Write                   | You get                       | In words                                 |
| ----------------------- | ----------------------------- | ---------------------------------------- |
| `lemon in ana`          | `true`                        | is it one of them?                       |
| `chocolate not in ana`  | `true`                        | is it none of them?                      |
| `ana \| ben`            | `{chocolate, vanilla, lemon}` | in one or the other: everything together |
| `ana & ben`             | `{lemon}`                     | in both                                  |
| `ana - ben`             | `{vanilla}`                   | in the first, but not in the second      |
| `{lemon} subset of ana` | `true`                        | are all of these in the other one?       |

`in` and `not in` also work with a list, with a range and with the keys of a map.

**Watch out:** `|`, `&` and `-` need a set on both sides. To add one thing, write `ana | {chocolate}` or `with(ana, chocolate)`. And put a range in parentheses:

| Write          | You get                        |
| -------------- | ------------------------------ |
| `(1..3) - {2}` | `{1, 3}`                       |
| `1..3 - {2}`   | error: `expected a set, got 3` |

## All of them, or some: `all` and `some` {#all-some}

`all` goes through a group and asks whether something is true for every one. `some` asks whether it is true for at least one. Read `:` as “it is true that”.

```qedo
const Names = {ana, ben, cleo}
var eaten: map Names to 0..3 = {ana: 2, ben: 1, cleo: 0}
```

| Write                            | You get | In words                   |
| -------------------------------- | ------- | -------------------------- |
| `all n in Names: eaten[n] <= 2`  | `true`  | nobody had more than 2     |
| `all n in Names: eaten[n] > 0`   | `false` | did everybody have one? No |
| `some n in Names: eaten[n] > 0`  | `true`  | did anybody have one? Yes  |
| `some n in Names: eaten[n] == 3` | `false` | nobody had 3               |

You choose the name, here `n`. It stands for one of them after the other.

The group can be a set, a range, a list, the keys of a map, a type that you named and that has a small number of values, or an actor: `all k in Kid: k.eaten > 0`. For yes and no, write `{true, false}`.

**Watch out:** if the group is empty, `all` is `true` and `some` is `false`. Nobody is there who could break it, and nobody who could do it.

### Several names at once {#several-names}

With two names, Qedo tries every pair, also two times the same one. With `where` you leave out the pairs that you don’t want:

```qedo
const Names = {ana, ben, cleo}
var eaten: map Names to 0..3 = {ana: 2, ben: 1, cleo: 0}
```

| Write                                                  | You get | In words                        |
| ------------------------------------------------------ | ------- | ------------------------------- |
| `all a, b in Names where a != b: eaten[a] != eaten[b]` | `true`  | no two kids had the same number |
| `all a, b in Names: eaten[a] != eaten[b]`              | `false` | Ana had the same number as Ana  |

The rule that only one can hold something is usually written like this: `all a, b in Kid where a != b: not (a.holds and b.holds)`.

### Parentheses {#quantifier-parentheses}

Everything after the `:` belongs to `all`, up to the end. So it needs parentheses whenever it is only a part of something larger, whether the rest stands before it or after it:

| Write                                | You get                                                                   |
| ------------------------------------ | ------------------------------------------------------------------------- |
| `(all n in 1..3: n > 0) and 2 > 1`   | `true`                                                                    |
| `2 > 1 and (some n in 1..3: n == 2)` | `true`                                                                    |
| `2 > 1 and some n in 1..3: n == 2`   | error: `this needs parentheses because it is part of a larger expression` |

The same is true for `some`, `count`, `sum`, `choose` and `fold`.

## Count or add up: `count` and `sum` {#count-sum}

`count` says for how many something is true. `sum` works out a number for each and adds them up.

```qedo
const Names = {ana, ben, cleo}
var eaten: map Names to 0..3 = {ana: 2, ben: 1, cleo: 0}
```

| Write                                     | You get | In words                                 |
| ----------------------------------------- | ------- | ---------------------------------------- |
| `count n in Names: eaten[n] > 0`          | `2`     | how many kids had a cookie?              |
| `sum n in Names: eaten[n]`                | `3`     | how many cookies did they have together? |
| `sum n in Names where n != ana: eaten[n]` | `1`     | without Ana’s                            |
| `(sum n in Names: eaten[n]) + 1`          | `4`     | one more than all of them                |
| `sum n in {}: n`                          | `0`     | there is nothing to add up               |

**Watch out:** a set has each value once. To add up numbers that can be the same, go through the kids, not through a set of their numbers:

| Write                   | You get |
| ----------------------- | ------- |
| `sum n in {2, 2, 1}: n` | `3`     |
| `sum n in [2, 2, 1]: n` | `5`     |

## Find one: `choose` {#choose}

`choose` gives the first one that fits. In a set, small numbers come first, and the choices of a type come in the order in which you wrote them.

| Write                               | You get                                  | In words                               |
| ----------------------------------- | ---------------------------------------- | -------------------------------------- |
| `choose n in 1..9: n > 4`           | `5`                                      | the first number that is larger than 4 |
| `choose n in 1..9: n not in {1, 2}` | `3`                                      | the first number that is free          |
| `choose n in 1..3: n > 4`           | error: `choose found no value that fits` | none of them is                        |

```qedo
var taken: set of 1..3 = {}

action TakeSeat:
    when len(taken) < 3
    taken = with(taken, choose n in 1..3: n not in taken)

done when len(taken) == 3
```

**Watch out:** `choose` always gives the same answer. If anybody could take any free seat, use [`pick`](actions.md#pick), because then Qedo tries all of them.

## Build a set, list or map {#comprehensions}

You can make a new group from another one. Read it from the word `for`: “go through these, keep the ones that fit, and take this for each”.

| Write                               | You get                            | In words                             |
| ----------------------------------- | ---------------------------------- | ------------------------------------ |
| `{n * 2 for n in 1..3}`             | `{2, 4, 6}`                        | a set: the double of each            |
| `[n * 2 for n in [3, 1, 3]]`        | `[6, 2, 6]`                        | a list, in the same order            |
| `{n for n in 1..6 if n mod 2 == 0}` | `{2, 4, 6}`                        | only the even ones                   |
| `{n: 0 for n in 1..2}`              | `{1: 0, 2: 0}`                     | a map: 0 for each key                |
| `map n in 1..2: 0`                  | `{1: 0, 2: 0}`                     | the same map, written in another way |
| `{(a, b) for a, b in 1..2}`         | `{(1, 1), (1, 2), (2, 1), (2, 2)}` | every pair                           |

In an action, this is how you change several values of a map at once:

```qedo
const Names = {ana, ben}
var hungry: map Names to bool = {ana: false, ben: false}

action LunchTime:
    when all n in Names: not hungry[n]
    hungry = {n: true for n in Names}

action Eat(who: Names):
    when hungry[who]
    hungry[who] = false
```

**Watch out:** inside `{ }` and `[ ]` the filter is called `if`. After `all`, `some`, `count`, `sum`, `choose`, `fold` and `map … in`, it is called `where`. The statements [`pick`](actions.md#pick) and [`for`](actions.md#for) have no filter of their own, so build the smaller set first: `pick n from {n for n in 1..6 if n > 2}`. And if you know Python: `for a, b in …` makes pairs. It does not take a pair apart.

## Go through and keep a result: `fold` {#fold}

`fold` is for calculations that need the result so far. Most models never need it, because `sum`, `count`, `min` and `max` do the usual work.

`fold t from 1 for i in 1..4: t * i` starts with `t = 1`. Then it goes through 1, 2, 3 and 4 and gives `t` a new value each time: 1, 2, 6 and 24.

| Write                                             | You get | In words            |
| ------------------------------------------------- | ------- | ------------------- |
| `fold t from 1 for i in 1..4: t * i`              | `24`    | 1 × 2 × 3 × 4       |
| `fold t from 0 for d in [1, 2, 3]: t * 10 + d`    | `123`   | put digits together |
| `fold t from 0 for i in 1..4 where i != 2: t + i` | `8`     | without the 2       |

## Give a calculation a name: `def` {#helpers}

If you need a calculation more than once, or if a name says more than a formula, use `def`. Such a name is called a **helper**.

```qedo
const Size = 3
const Names = {ana, ben}

var jar: 0..Size = Size
var eaten: map Names to 0..Size = {ana: 0, ben: 0}

def all_eaten = sum n in Names: eaten[n]
def is_full(n: Names) = eaten[n] == 2

action Eat(who: Names):
    when jar > 0 and not is_full(who)
    jar -= 1
    eaten[who] += 1

done when jar == 0

expect "no cookie goes missing": always jar + all_eaten == Size
```

| Write          | You get |
| -------------- | ------- |
| `all_eaten`    | `0`     |
| `is_full(ana)` | `false` |

- `all_eaten` is worked out again each time, so it always fits the state of the moment.
- `is_full(n: Names)` has a **parameter**: a value that you give it when you use it. Write its type after the colon.
- The type is a note for the reader. Qedo doesn’t stop you if you give the helper a number outside of it.
- A helper only calculates. It can’t change a variable.

A `def` inside an actor can use the variables of the copy and `me`:

```qedo
actor Kid count 2:
    var eaten: 0..2 = 0
    def full = eaten == 2
    action Eat:
        when not full
        eaten += 1

done when all k in Kid: k.eaten == 2
```

**Watch out:** you can use such a helper only inside its actor. `Kid[1].full` in a rule is an error. For rules, write one outside: `def is_full(k: Kid) = k.eaten == 2`. And a `const` or a type can’t use a `def`.

## What goes first? {#operators-tightest-first}

When there are no parentheses, Qedo works from the top of this list to the bottom. In lines 1 to 9, things on the same line go from left to right. Only comparisons can’t stand in a row. `implies` and `… if … else …` go from right to left, so use parentheses if you have two of them.

| Order | What                                                                              | For example                         |
| ----- | --------------------------------------------------------------------------------- | ----------------------------------- |
| 1     | dot, square brackets, functions, `was`                                            | `mine.bites`, `len(ana)`, `was jar` |
| 2     | minus before a number                                                             | `-jar`                              |
| 3     | `*`, `/`, `mod`, and `&` for sets                                                 | `2 * jar`                           |
| 4     | `+`, `-`, and `\|`, `-` for sets                                                  | `jar + 1`                           |
| 5     | `..`                                                                              | `1..Size + 1`                       |
| 6     | `==`, `!=`, `<`, `<=`, `>`, `>=`, `in`, `not in`, `subset of`, `is at`, `is done` | `jar > 0`                           |
| 7     | `not`                                                                             | `not open`                          |
| 8     | `and`                                                                             | `open and jar > 0`                  |
| 9     | `or`                                                                              | `open or jar > 0`                   |
| 10    | `implies`                                                                         | `eating implies open`               |
| 11    | `… if … else …`                                                                   | `1 if open else 0`                  |
| 12    | words about time, [only in rules](../generated/properties.md)                     | `always jar > 0`                    |

| Write                  | You get  | Because                                  |
| ---------------------- | -------- | ---------------------------------------- |
| `2 + 3 * 4`            | `14`     | `*` goes before `+`                      |
| `8 - 3 - 2`            | `3`      | from left to right                       |
| `not 1 == 2`           | `true`   | `==` goes before `not`                   |
| `{1, 2} \| {2} & {3}`  | `{1, 2}` | `&` goes before `\|`                     |
| `1 + 2 == 3 and 2 > 1` | `true`   | first `+`, then `==` and `>`, then `and` |

If you have to think about it, add parentheses. The next reader has to think too.

`was` is explained in [Properties](../generated/properties.md#safety-invariants-and-steps), and `is at` and `is done` in [Actors and processes](actors.md#places).

## Built-in functions {#built-ins}

`len`, `min`, `append` and the others have [a page of their own](functions.md).
