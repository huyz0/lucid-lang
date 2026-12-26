---
slug: /language
sidebar_label: The language on one page
---

# The language on one page

This page shows every part of a model once, with a link to the full list. If you have never written a model, start with [Your first file](learn/first-file.mdx).

## A file has parts {#files}

A model is one text file that ends in `.qed`. This one uses the parts that you need most:

```qedo title="cookie-jar.qed"
# 1. A name
model "Cookie jar"

# 2. Things that never change
const Size = 3

# 3. Things that can change
var jar: 0..Size = Size

# 4. Who is there, and what can happen
actor Kid count 2:
    var eaten: 0..Size = 0
    action Take:
        when jar > 0
        jar -= 1
        eaten += 1

# 5. A good ending
done when jar == 0

# 6. What must be true
expect "no cookie goes missing": always jar + (sum k in Kid: k.eaten) == Size

# 7. What to try
check:
    Size in 1..4
```

- Indent with 4 spaces, not with tabs. What is indented belongs to the line above it.
- A `#` starts a comment. Qedo skips the rest of the line.
- One file holds one model.
- The parts can stand in any order, and you can leave out those that you don’t need.

These are all the parts that a file can have:

| You want to say…                | Write                           | All about it                                                           |
| ------------------------------- | ------------------------------- | ---------------------------------------------------------------------- |
| what the model is called        | `model`                         | [The first line](learn/first-file.mdx)                                 |
| what never changes              | `const`                         | [Variables and constants](language/variables.md)                       |
| which beginnings to try         | `assume`                        | [Variables and constants](language/variables.md)                       |
| what kinds of values there are  | `type`                          | [Types and values](language/types.md)                                  |
| what it remembers               | `var`                           | [Variables and constants](language/variables.md)                       |
| a name for a calculation        | `def`                           | [Helpers](language/expressions.md#helpers)                             |
| what can happen                 | `action`                        | [Actions and statements](language/actions.md)                          |
| who does it                     | `actor`                         | [Actors and processes](language/actors.md)                             |
| how they send messages          | `channel`                       | [Messages, faults and time](messaging.md)                    |
| what must be true               | `expect`, `scenario`, `monitor` | [Rules](properties.md) and [events, scenarios and monitors](events.md) |
| what must not wait forever      | `fair`, `strongly fair`         | [Only real changes count](properties.md#fair-lines)                    |
| where it may end                | `done when`                     | [Deadlock](properties.md#deadlock-and-termination)                     |
| what to try                     | `check`                         | [The check block](checking.md#the-check-block)               |
| how to draw it                  | `view`                          | [Views and colours](views.md)                                |
| that it uses another file       | `use`                           | [Modules](language/modules.md#modules)                                 |
| that it follows a simpler model | `refines`                       | [Refinement](generated/refinement.md)                                  |
| where the real code is          | `@location`, `@bind` and others | [Annotations](generated/native-annotations.md)                         |

## Types: what values are there? {#types-and-values}

Every variable has a type. It lists the values that the variable can have.

```qedo
var jar: 0..10 = 10
var open: bool = false
type Mood = happy | sad
var ana: Mood = happy
```

There are also sets, lists, maps, records, messages with fields, and “a value or `none`”. [All types](language/types.md)

## Variables and constants {#variables-constants-initial-states}

A `var` starts with a value and can change. A `const` stays the same. `any` makes Qedo try every first value:

```qedo
const Size = 3
var jar: 0..Size = Size
type Weather = sunny | rainy
var weather: Weather = any
```

[All ways to start](language/variables.md)

## Calculate and compare {#operators-tightest-first}

`+`, `-`, `*`, `==`, `<`, `and`, `or` and `not` do what you expect. You can also ask about many things at once:

```qedo
all k in Kid: k.eaten > 0
some k in Kid: k.eaten == 0
sum k in Kid: k.eaten
```

[All operators](language/expressions.md#operators-tightest-first)

### Functions that are built in {#built-ins}

Such as `len`, `min`, `max` and `append`. [All functions](language/functions.md)

### Your own names {#helpers}

`def` gives a calculation a name, so that you write it only once:

```qedo
def total = sum k in Kid: k.eaten
```

[More about helpers](language/expressions.md#helpers)

## Actions: what can happen? {#actions}

An action is one step. It can happen whenever its `when` is true, and nobody can get in between.

```qedo
action Refill:
    when jar == 0
    jar = Size
```

[All about actions](language/actions.md)

### What you can write in one {#statements-in-an-action-handler-or-process-step}

| Write         | To                                  |
| ------------- | ----------------------------------- |
| `jar -= 1`    | change a variable                   |
| `when c`      | allow the step only if `c` is true  |
| `if`, `match` | do one thing or another             |
| `for`         | do something for each value         |
| `pick`        | let Qedo try every choice           |
| `assert`      | say what must be true at this place |

[All statements](language/actions.md#statements-in-an-action-handler-or-process-step)

## Actors: who does it? {#actors}

An actor is somebody or something that takes steps. There can be many copies, and each has its own variables. `me` is the one that takes the step.

```qedo
const Names = {ana, ben}
actor Kid in Names:
    var eaten: 0..3 = 0
```

[All about actors](language/actors.md)

### Processes: one thing after another {#processes}

A `process` is a list of steps. `then` ends a step, and before the next one somebody else can do something.

```qedo
actor Kid count 2:
    var seen: 0..3 = 0
    process:
        seen = jar
        then take
        jar = seen - 1
```

[All about processes](language/actors.md#processes)

## Use another file {#modules}

`use "lock.qed" as Lock` brings the parts of another model into yours. [Modules](language/modules.md#modules)

## Words you can’t use as names {#reserved-words}

Words such as `action` and `when` already mean something. [The list](language/modules.md#reserved-words)

## What doesn’t work yet {#not-supported-yet}

Some parts of the language are planned, but the checker can’t run them. [The list](language/modules.md#not-supported-yet)

## See it all at once {#example}

[One model with nearly everything](generated/language/tour.md) is good to copy from. [Examples](generated/examples.md) has models of real problems. And [the glossary](glossary.md) explains the words.
