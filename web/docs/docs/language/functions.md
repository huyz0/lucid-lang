---
slug: /language/functions
sidebar_label: Built-in functions
---

# Built-in functions

A **function** takes one or more values and gives you a new one. You write its name and then the values in parentheses: `len(tried)`. These functions are part of Qedo, so you can use them anywhere.

A function never changes the value that you give it. `append(orders, lemon)` is a new list, and `orders` stays as it was. To keep the new list, store it: `orders = append(orders, lemon)`.

New to words such as `action` and `when`? See [Words in the examples](types.md#words). It also says how to try an example.

## Which one do I need? {#overview}

| For                            | Functions                                                                                              |
| ------------------------------ | ------------------------------------------------------------------------------------------------------ |
| any group                      | [`len`](#len)                                                                                          |
| numbers, or a group of numbers | [`min` and `max`](#min-max), [`abs`](#abs)                                                             |
| lists                          | [`first`, `last` and `rest`](#first-last-rest), [`append`](#append), [`range`](#range)                 |
| sets                           | [`with` and `without`](#with-without), [`first` and `last`](#first-last-rest), [`powerset`](#powerset) |
| maps                           | [`keys` and `values`](#keys-values)                                                                    |
| arrows between things          | [`closure` and `reachable`](#closure-reachable)                                                        |

You can write [your own](expressions.md#helpers) with `def`, and there are more in [the library](../generated/library.md).

## How many are there? `len` {#len}

`len` counts what is in a set or a list, or the keys of a map.

```qedo
type Flavour = chocolate | lemon
var tried: set of Flavour = {lemon}
var orders: list of Flavour max 3 = [lemon, lemon]
var stock: map Flavour to 0..3 = {chocolate: 3, lemon: 0}
```

| Write          | You get | In words                                      |
| -------------- | ------- | --------------------------------------------- |
| `len(tried)`   | `1`     | one flavour                                   |
| `len(orders)`  | `2`     | two orders, although they are the same        |
| `len(stock)`   | `2`     | two keys, whatever their values are           |
| `len({})`      | `0`     | nothing                                       |
| `len(Flavour)` | `2`     | a type with choices counts as the set of them |

## The smallest and the largest: `min` and `max` {#min-max}

They take two numbers, or one group of numbers.

| Write            | You get                             | In words               |
| ---------------- | ----------------------------------- | ---------------------- |
| `min(3, 5)`      | `3`                                 | the smaller of the two |
| `max(3, 5)`      | `5`                                 | the larger of the two  |
| `min({3, 5, 4})` | `3`                                 | the smallest in a set  |
| `max([3, 5, 4])` | `5`                                 | the largest in a list  |
| `min({})`        | error: `min of an empty collection` | there is none          |

`min` is often used to stop at the end of a range. Here the counter goes to 3 and stays there:

```qedo
var rings: 0..3 = 0

action Ring:
    rings = min(rings + 1, 3)

expect "at most 3": always rings <= 3
```

**Watch out:** for three numbers, put them in a group: `max({a, b, c})`.

## How far from zero: `abs` {#abs}

`abs` takes away the minus sign. It is good for the difference between two numbers when you don’t care which one is larger.

| Write        | You get |
| ------------ | ------- |
| `abs(-3)`    | `3`     |
| `abs(3)`     | `3`     |
| `abs(2 - 5)` | `3`     |

## The ends of a list: `first`, `last` and `rest` {#first-last-rest}

`first` is the one at the front, `last` is the one at the end, and `rest` is the list without the first one.

| Write              | You get                         | In words          |
| ------------------ | ------------------------------- | ----------------- |
| `first([4, 7, 5])` | `4`                             | the front         |
| `last([4, 7, 5])`  | `5`                             | the end           |
| `rest([4, 7, 5])`  | `[7, 5]`                        | all but the front |
| `rest([4])`        | `[]`                            | nothing is left   |
| `first([])`        | error: `first of an empty list` | nobody is there   |

Together they serve a queue:

```qedo
const Names = {ana, ben}
var queue: list of Names max 2 = [ben, ana]
var served: Names or none = none

action Serve:
    when len(queue) > 0
    served = first(queue)
    queue = rest(queue)

done when queue == []
```

With a set, `first` is the smallest and `last` the largest: `first({7, 4})` is 4. A set has no front, so `rest` doesn’t work with one.

**Watch out:** all three are an error for an empty list. That is why `Serve` has a `when` line.

## One more at the end: `append` {#append}

`append` gives the list with one more thing at the end.

| Write               | You get     |
| ------------------- | ----------- |
| `append([4, 7], 5)` | `[4, 7, 5]` |
| `append([], 5)`     | `[5]`       |
| `[4] + [7, 5]`      | `[4, 7, 5]` |

To put two whole lists together, use `+`.

```qedo
var notes: list of 0..3 max 2 = []

action Write(n: 0..3):
    when len(notes) < 2
    notes = append(notes, n)

done when len(notes) == 2
```

**Watch out:** the list must have room. One more than its `max` is an error when you store it.

## In and out of a set: `with` and `without` {#with-without}

`with` gives the set with one more thing in it, and `without` gives it with one thing less.

| Write                | You get     | In words                         |
| -------------------- | ----------- | -------------------------------- |
| `with({1, 2}, 3)`    | `{1, 2, 3}` | 3 is in it now                   |
| `with({1, 2}, 2)`    | `{1, 2}`    | it was in it already             |
| `without({1, 2}, 2)` | `{1}`       | 2 is out                         |
| `without({1, 2}, 3)` | `{1, 2}`    | it wasn’t there, and that’s fine |

```qedo
const Names = {ana, ben}
var waiting: set of Names = {}

action Come(who: Names):
    when who not in waiting
    waiting = with(waiting, who)

action Leave(who: Names):
    when who in waiting
    waiting = without(waiting, who)
```

`waiting | {ana}` and `waiting - {ana}` do the same. Take the form that you find easier to read.

## The two sides of a map: `keys` and `values` {#keys-values}

A map has a value for each key. `keys` gives you all the keys, and `values` all the values.

```qedo
type Flavour = chocolate | vanilla | lemon
var stock: map Flavour to 0..3 = {chocolate: 3, vanilla: 1, lemon: 1}
```

| Write                       | You get                       | In words                                   |
| --------------------------- | ----------------------------- | ------------------------------------------ |
| `keys(stock)`               | `{chocolate, vanilla, lemon}` | a set of all the keys                      |
| `values(stock)`             | `[3, 1, 1]`                   | a list of all the values, in order of keys |
| `sum n in values(stock): n` | `5`                           | all the cookies                            |
| `max(values(stock))`        | `3`                           | the most of one flavour                    |

`values` gives a list, because two keys can have the same value, and a set would keep it only once.

## Numbers in a row: `range` {#range}

`range(a, b)` is a **list** from `a` up to the number before `b`. You need it mostly for the places of a list, because they start with 0:

```qedo
var line: list of 1..9 max 3 = [2, 5, 5]
```

| Write                                                  | You get     | In words                                     |
| ------------------------------------------------------ | ----------- | -------------------------------------------- |
| `range(1, 4)`                                          | `[1, 2, 3]` | 4 is not in it                               |
| `range(3, 3)`                                          | `[]`        | nothing in between                           |
| `range(0, len(line))`                                  | `[0, 1, 2]` | all the places of the list                   |
| `all i in range(1, len(line)): line[i - 1] <= line[i]` | `true`      | is no number smaller than the one before it? |

**Watch out:** `1..4` is something else. It is a **set**, and it has the 4 in it.

## Every possible choice: `powerset` {#powerset}

`powerset(S)` has all the sets that you can make from the things in `S`, from the empty one to all of them:

| Write                                        | You get                    |
| -------------------------------------------- | -------------------------- |
| `powerset({1, 2})`                           | `{{}, {1}, {2}, {1, 2}}`   |
| `{g for g in powerset(1..3) if len(g) == 2}` | `{{1, 2}, {1, 3}, {2, 3}}` |

Use it to let Qedo try every group. Here any two of three friends can go on a trip:

```qedo
const Names = {ana, ben, cleo}
var away: set of Names = {}

action Trip:
    when away == {}
    pick group from {g for g in powerset(Names) if len(g) == 2}
    away = group

action ComeHome:
    when away != {}
    away = {}
```

**Watch out:** one more thing in `S` makes twice as many sets. 10 things give 1024 sets, and with more than 16 things Qedo refuses.

## Follow the arrows: `closure` and `reachable` {#closure-reachable}

Draw some dots and arrows between them: roads between towns, or who told a secret to whom. In a model, that is a set of pairs. `(home, shop)` is an arrow from `home` to `shop`.

- `reachable(R, a, b)` asks: can I get from `a` to `b` if I follow the arrows?
- `closure(R)` has an arrow for every such way, so also for those with several arrows.

```qedo
type Place = home | shop | lake
var roads: set of (Place, Place) = {(home, shop), (shop, lake)}
```

| Write                          | You get                                      | In words                |
| ------------------------------ | -------------------------------------------- | ----------------------- |
| `reachable(roads, home, lake)` | `true`                                       | past the shop           |
| `reachable(roads, lake, home)` | `false`                                      | these are one-way roads |
| `closure(roads)`               | `{(home, shop), (home, lake), (shop, lake)}` | all the ways            |
| `reachable(roads, home, home)` | `false`                                      | no road leads back home |

The last row can surprise you. A place reaches itself only if there is a way round. So `some p in Place: reachable(roads, p, p)` asks whether you can go in a circle. That is a good question about tasks that wait for each other.

[The library](../generated/library.md) has more for arrows, such as the length of the shortest way.
