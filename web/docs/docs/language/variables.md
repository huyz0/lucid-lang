---
slug: /language/variables
sidebar_label: Variables and constants
---

# Variables and constants

A model has things that change and things that stay the same. A **variable** can change: how many cookies are in the jar, who has the spoon. A **constant** stays the same: how many cookies fit in the jar.

All the variables together, at one moment, are the **state** of the model. Every step leads from one state to the next. The states that a run can begin with are the **initial states**.

New to words such as `action` and `when`? See [Words in the examples](types.md#words). It also says how to try an example.

## Which line do I need? {#variables-constants-initial-states}

| I want to say…                                | Write                           |
| --------------------------------------------- | ------------------------------- |
| [it starts like this, and can change](#var)   | `var jar: 0..3 = 3`             |
| [it never changes](#const)                    | `const Size = 3`                |
| [it could start with any value](#any)         | `var jar: 0..3 = any`           |
| [it could start with one of these](#any-of)   | `var jar: 0..3 = any of {1, 3}` |
| [but not with these values together](#assume) | `assume jar > spoons`           |
| [everybody has their own](#actor-variables)   | a `var` inside the actor        |
| [try the check with several sizes](#sweep)    | `Size in 1..4` below `check:`   |

## Something that changes: `var` {#var}

A `var` line has a name, a type after the colon, and the first value after `=`:

```qedo
var jar: 0..3 = 3

action Eat:
    when jar > 0
    jar -= 1

done when jar == 0
```

Only a step can change a variable, and a step changes only what it names. Everything else stays as it was.

All three parts are required. Without a first value, Qedo doesn’t know where to begin, and says `` `jar` has no initial value ``. If you don’t want to choose one, use [`any`](#any).

The first value can be a calculation with constants, but not with other variables:

```qedo
const Size = 3
var jar: 0..Size = Size
var plates: 0..6 = 2 * Size
```

**Watch out:** the first value has to fit the type. Otherwise the check stops before the first step:

```qedo
var jar: 0..3 = 5
```

```text
Model error: the initial value of `jar` is 5, outside its type 0..3
```

[Types and values](types.md) shows every type that a variable can have.

## Something that stays the same: `const` {#const}

A `const` gives a name to a value. Use it for sizes, limits and names, so that you have to change them in one place only.

```qedo
const Size = 3
const Names = {ana, ben}
const Price = {small: 1, large: 2}

type Cup = small | large

var jar: 0..Size = Size
var first: Names = ana
```

| Write          | You get |
| -------------- | ------- |
| `Size * 2`     | `6`     |
| `len(Names)`   | `2`     |
| `Price[large]` | `2`     |

A constant has no type of its own. Qedo sees from the value what it is. New names in a set, such as `ana` and `ben`, become [values of their own](types.md#constant-set).

One constant can use another, as in `const Double = Size * 2`. A step can’t change a constant. If you try, Qedo says `` `Size` is not a variable, so it cannot be assigned ``.

People often write constants with a capital letter, but Qedo doesn’t mind.

## It could start with any value: `any` {#any}

Sometimes you don’t know how things begin, or you want a rule to be true for every beginning. `any` makes Qedo start once with each value of the type:

```qedo
var jar: 0..3 = any
var open: bool = any

action Eat:
    when open and jar > 0
    jar -= 1

done when not open or jar == 0

expect "never too many": always jar <= 3
```

There are 4 values for `jar` and 2 for `open`, so there are 8 beginnings. A rule about what must be true has to hold from each of them. For a rule with [`possible`](../generated/properties.md#reachability), one beginning that gets there is enough.

`any` works for every type that has a small, fixed number of values: also for sets, maps and records.

**Watch out:** `any` is not a random value. Qedo does not choose one, it tries them all. And it doesn’t work with `int`, because that would never end.

## It could start with one of these: `any of` {#any-of}

If only some of the values make sense as a beginning, list them in a set:

```qedo
var jar: 0..6 = any of {3, 6}

action Eat:
    when jar > 0
    jar -= 1

done when jar == 0

expect "starts full": jar == 3 or jar == 6
```

The cookies come in boxes of 3, so the jar starts with 3 or with 6. Later it can have any number from 0 to 6. A rule without a word such as `always` is about the beginnings only, so this one holds.

You can also give a range, as in `any of 1..3`.

## Only these beginnings: `assume` {#assume}

With `any` on two variables, Qedo tries every pair, also pairs that make no sense. `assume` says what must be true at the start. Qedo leaves out every other beginning.

```qedo
var cookies: 0..3 = any
var kids: 1..3 = any

assume cookies >= kids

action GiveOne:
    when cookies > 0 and kids > 0
    cookies -= 1

done when cookies == 0

expect "enough for everybody": cookies >= kids
```

Without the `assume` line, Qedo would also start with 0 cookies and 3 kids, and the rule would fail.

`assume` is about the start only. It doesn’t stop a later step from making it false. Here `cookies` goes down to 0. For something that must be true all the time, write a rule with [`always`](../generated/properties.md#safety-invariants-and-steps).

**Watch out:** if no beginning is left, there is nothing to check, and Qedo says so:

```qedo
var cookies: 0..3 = 1
assume cookies > 2
```

```text
Model error: no initial state satisfies the `assume` conditions, so there is nothing to check
```

## One for each copy: a `var` in an actor {#actor-variables}

An [actor](types.md#actor) is somebody who takes steps. `actor Kid count 2` makes two of them, `Kid[1]` and `Kid[2]`, and each one is called a **copy**. A `var` inside an actor belongs to one copy, so every copy has its own. Here both of them start with 0:

```qedo
var jar: 0..4 = 4

actor Kid count 2:
    var eaten: 0..2 = 0
    action Eat:
        when jar > 0 and eaten < 2
        jar -= 1
        eaten += 1

done when jar == 0
```

Inside the actor, `eaten` is the variable of the copy that takes the step. Outside, say whose you mean:

| Write                   | You get |
| ----------------------- | ------- |
| `Kid[1].eaten`          | `0`     |
| `sum k in Kid: k.eaten` | `0`     |

The copies can also start differently. `me` is the copy itself, and `me.id` is its number:

```qedo
const Start = {1: 0, 2: 3}

actor Kid count 2:
    var age: 1..2 = me.id
    var coins: 0..3 = Start[me.id]
```

| Write          | You get |
| -------------- | ------- |
| `Kid[2].age`   | `2`     |
| `Kid[2].coins` | `3`     |

With `= any`, Qedo tries every value for every copy.

If a variable in an actor has the same name as one outside, the inner one wins inside the actor.

## Try several sizes {#sweep}

You can check a model with more than one value of a constant. Name the values in the `check:` block:

```qedo
model "Any small jar"

const Size = 2
var jar: 0..Size = Size

action Eat:
    when jar > 0
    jar -= 1

done when jar == 0

expect "it can get empty": possible jar == 0

check:
    Size in 1..3
```

Qedo checks the model three times, with `Size` 1, 2 and 3, and prints the results of each. It uses these values instead of the one in the `const` line. [The check block](../generated/checking.md#the-check-block) has more about this.

This differs from `any`: a constant keeps its value during a whole check, and it can be used in types and for the number of copies.

You can use such a constant in `assume` too. It then leaves out sizes that don’t fit together, as in `assume Kids <= Size`.

## Next {#next}

[Actions and statements](actions.md) change the variables. [Expressions](expressions.md) are the calculations that you can write after `=`.
