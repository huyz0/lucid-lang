---
slug: /properties
sidebar_label: Rules
---

# Rules

A **rule** says what you want to be true, such as “the jar is never empty”. You write it with `expect`. Qedo looks at everything that can happen in the model, and tells you if the rule can be broken, and how.

Another word for a rule is **property**.

## What a rule looks like {#expect}

```qedo
model "Cookie jar"

var jar: 0..2 = 2

action Eat:
    when jar > 0
    jar -= 1

action Bake:
    when jar == 0
    jar = 2

expect "no cookie too many": always jar <= 2
expect "never empty": never jar == 0
```

After `expect` comes a name in quotes, then a colon, then the rule. Give each rule a name of its own, because Qedo prints the name with the answer:

```text
✓ "no cookie too many" holds
✗ "never empty" fails after 2 steps:
  0. initial state: jar = 2
  1. Eat: jar = 1
  2. Eat: jar = 0
```

✓ means that the rule holds, whatever happens. ✗ means that it can be broken. The lines below ✗ are one story in which it breaks: line 0 is the start, and each line after it is one step.

The examples on this page use this cookie jar if they show no other model.

## Which rule do I need? {#overview}

| I want to say…                                             | Rule                                          |
| ---------------------------------------------------------- | --------------------------------------------- |
| [this is true all the time](#always)                       | `always jar <= 2`                             |
| [this never happens](#never)                               | `never jar == 0`                              |
| [this is true at the start](#start)                        | `jar == 2`                                    |
| [a step changes things only in this way](#was)             | `always (jar == 2 or jar == was jar - 1)`     |
| [this step leads to that](#last-step)                      | `always (last step is Bake implies jar == 2)` |
| [no step changes this amount](#conserved)                  | `conserved jar`                               |
| [this can happen](#possible)                               | `possible jar == 0`                           |
| [there is always a way back](#always-possible)             | `always possible jar == 2`                    |
| [this happens some day](#eventually)                       | `eventually jar == 0`                         |
| [this happens again and again](#always-eventually)         | `always eventually jar == 2`                  |
| [from some day on, it stays so](#eventually-always)        | `eventually always jar == 0`                  |
| [after this, that must come](#leads-to)                    | `jar == 0 leads to jar == 2`                  |
| [this stays true until that happens](#until)               | `jar > 0 until jar == 0`                      |
| [this is true after the next step](#next-step)             | `next jar == 1`                               |
| [the same for each of them](#for-each)                     | `for each n in 0..2: possible jar == n`       |
| [this never comes later than that](events.md#then)         | `never (Bake then Bake)`                      |
| [this never comes right after that](events.md#immediately) | `never (Bake then immediately Bake)`          |
| [nobody gets stuck](#deadlock-and-termination)             | nothing, Qedo always looks for this           |

This table shows how to write them. Not all of these rules hold for our jar.

You don’t need a rule for a number that gets too big, or for a cookie taken out of an empty list. Qedo [finds such errors](language/actions.md#errors) without one.

## All the time, never, and from step to step {#safety-invariants-and-steps}

These rules say that something bad never happens. Such rules are called **safety** rules. To break one, a short story is enough: it ends where the bad thing happens.

### True all the time: `always` {#always}

`always` looks at every state that the model can get into, also the first one. A **state** is everything that the model remembers at one moment.

| Rule                                     | Result  | In words                                     |
| ---------------------------------------- | ------- | -------------------------------------------- |
| `always jar <= 2`                        | ✓ holds | there are never more than two                |
| `always jar > 0`                         | ✗ fails | after two bites, it is empty                 |
| `always (jar == 0 implies enabled Bake)` | ✓ holds | whenever the jar is empty, somebody can bake |

`P implies Q` is short for “if `P`, then `Q`”. If `P` is false, [it asks for nothing](language/expressions.md#implies). A rule that is always true has the name **invariant**.

**Watch out:** `always` is about everything behind it. `always jar > 0 or jar == 0` means `always (jar > 0 or jar == 0)`. If a rule has two parts, write parentheses, so that nobody has to guess.

### True in no state: `never` {#never}

`never` is the opposite of `always`. `never jar == 1` is the same as `always not jar == 1`.

| Rule             | Result  | In words                    |
| ---------------- | ------- | --------------------------- |
| `never jar > 2`  | ✓ holds | nobody puts too many in     |
| `never jar == 1` | ✗ fails | one is left after the first |

After `never`, you can also write a short story that must not happen: `never (Eat then Bake)`. [Events](events.md#never) explains that.

### True at the start: a condition alone {#start}

Without a word such as `always`, the rule is only about the start:

| Rule       | Result  | In words                |
| ---------- | ------- | ----------------------- |
| `jar == 2` | ✓ holds | it is full at the start |
| `jar == 0` | ✗ fails | it is not empty then    |

**Watch out:** this is seldom what you want. `expect "full": jar == 2` holds, although the jar gets empty later. If you mean every moment, write `always`.

### Before and after a step: `was` {#was}

`was jar` is the number that `jar` had before the last step. With it, a rule can say how things may change:

| Rule                                          | Result  | In words                                 |
| --------------------------------------------- | ------- | ---------------------------------------- |
| `always jar >= was jar - 1`                   | ✓ holds | nobody takes two at once                 |
| `always jar <= was jar`                       | ✗ fails | it gets more when somebody bakes         |
| `always (jar > was jar implies was jar == 0)` | ✓ holds | it gets more only if it was empty before |

At the start there is no step before. There, `was jar` is the same as `jar`. You can also use `was jar` in an action. It is then the number from before the action changed anything.

### Which step was it? `last step is` {#last-step}

`last step is Bake` is true if the step that led to this state was `Bake`:

| Rule                                              | Result  | In words                             |
| ------------------------------------------------- | ------- | ------------------------------------ |
| `always (last step is Bake implies jar == 2)`     | ✓ holds | after baking, the jar is full        |
| `always (last step is Eat implies jar > 0)`       | ✗ fails | the last cookie leaves an empty jar  |
| `always (last step is Bake implies was jar == 0)` | ✓ holds | nobody bakes while there are cookies |

At the start, no step was the last one, so `last step is …` is false there. [Events](events.md#events) shows what else can stand after `last step is`, such as a message.

### Can it happen now? `enabled` {#enabled}

`enabled Eat` is true if the action can happen at this moment. Its `when` is true, and nothing else holds it up, such as a full [channel](messaging.md#max).

| Rule                                   | Result  | In words                              |
| -------------------------------------- | ------- | ------------------------------------- |
| `never (enabled Eat and jar == 0)`     | ✓ holds | nobody can eat from an empty jar      |
| `always (enabled Eat or enabled Bake)` | ✓ holds | there is always something to do       |
| `always enabled Eat`                   | ✗ fails | there are moments when nobody can eat |

You can also ask about [a step of a process or a message](events.md#message-events). A message stands in parentheses: `enabled (Kid[1] sends _)`, where `_` is any message.

An action can’t ask `last step is` or `enabled`. They are only for rules.

### An amount that stays the same: `conserved` {#conserved}

`conserved` says that no step changes an amount. It is good for money, and for everything that must not get lost or come from nowhere:

```qedo
model "Share cookies"

var mine: 0..3 = 3
var yours: 0..3 = 0

action Give:
    when mine > 0 and yours < 3
    mine -= 1
    yours += 1

action Drop:
    when mine > 0
    mine -= 1

done when mine == 0

expect "no cookie gets lost": conserved mine + yours
```

```text
✗ "no cookie gets lost" fails after 1 step:
  0. initial state: mine = 3, yours = 0
  1. Drop: mine = 2
  this step changes the value from 3 to 2
```

`done when` says where it is [fine to stop](#deadlock-and-termination). `Give` is fine: one goes away here and comes back there. `Drop` breaks the rule. The amount doesn’t have to be the same for every start, but it can’t change on the way.

## What can happen {#reachability}

### There is a way to it: `possible` {#possible}

`possible` asks if there is any story that leads there. If there is, the rule holds, and Qedo prints the shortest one:

```qedo
model "Cookie jar"

var jar: 0..2 = 2

action Eat:
    when jar > 0
    jar -= 1

action Bake:
    when jar == 0
    jar = 2

expect "it can get empty": possible jar == 0
```

```text
✓ "it can get empty" holds; it is reached in 2 steps:
  0. initial state: jar = 2
  1. Eat: jar = 1
  2. Eat: jar = 0
```

Such a story, which shows that something can happen, is called a **witness**.

Write one `possible` for every good thing in your model. If nobody can ever eat, then “no cookie gets lost” holds too, but the model is of no use. `possible` shows you that something goes on.

| Rule                                          | Result  | In words                             |
| --------------------------------------------- | ------- | ------------------------------------ |
| `possible jar == 1`                           | ✓ holds | there is a moment with one cookie    |
| `possible jar == 2 and enabled Bake`          | ✗ fails | nobody can bake when the jar is full |
| `(possible jar == 0) and (possible jar == 1)` | ✗ error | two rules in one                     |

If it fails, there is no story to show, because none gets there. Qedo prints `no reachable state satisfies it`. A state is **reachable** if some story leads to it.

If the rule has several parts joined by `and`, Qedo can often say which of them is in the way:

```qedo
model "Two cookies"

var jar: 0..2 = 2
var lid: bool = false

action Eat:
    when jar > 0 and not lid
    jar -= 1

done when jar == 0

expect "empty and closed": possible jar == 0 and lid
```

```text
✗ "empty and closed" fails: no reachable state satisfies it: `lid` (line 12) is never true
```

The jar gets empty, but nobody ever closes the lid. If the parts come true, only never together, Qedo says how far it gets: ``some state satisfies `jar == 1` (line 12), but none of those satisfies `jar == 0` (line 12)``.

**Watch out:** a rule with `possible` stands alone. You can’t join two of them with `and`, so write two rules. Only [`always possible`](#always-possible) and [`for each …: possible`](#for-each) go together.

### There is always a way back: `always possible` {#always-possible}

`always possible jar == 2` says: wherever we are, there is still a way to a full jar. Use it for things that must be able to recover.

```qedo
model "No more baking"

var jar: 0..2 = 2

action Eat:
    when jar > 0
    jar -= 1

done when jar == 0

expect "it can get full": possible jar == 2
expect "it can get full again": always possible jar == 2
```

```text
✓ "it can get full" holds; it is reached in 0 steps:
  0. initial state: jar = 2
✗ "it can get full again" fails after 1 step:
  0. initial state: jar = 2
  1. Eat: jar = 1
  from here, the condition can never become true again
```

The first rule holds, because the jar is full at the start. The second one fails: after the first bite, nobody can fill it again.

## What must happen in the end {#temporal-liveness-over-fair-runs}

These rules say that something good happens some day. They are called **liveness** rules. “Some day” has no limit: it can be after one step or after a thousand.

Such a rule needs a promise. Without one, everybody could sit down and do nothing for ever. The promise is called [fairness](#fairness-what-liveness-assumes): an action that stays possible happens some day.

### Some day: `eventually` {#eventually}

| Rule                                    | Result  | In words                                      |
| --------------------------------------- | ------- | --------------------------------------------- |
| `eventually jar == 0`                   | ✓ holds | whatever happens, the jar gets empty some day |
| `eventually (last step is Bake)`        | ✓ holds | somebody bakes some day                       |
| `eventually (jar > 0 and enabled Bake)` | ✗ fails | that moment never comes                       |

Once is enough. It also counts if it is true at the start.

**Watch out:** `possible` and `eventually` are different. `possible` means that **one** story gets there. `eventually` means that **every** story does.

### Again and again: `always eventually` {#always-eventually}

| Rule                         | Result  | In words                                     |
| ---------------------------- | ------- | -------------------------------------------- |
| `always eventually jar == 2` | ✓ holds | wherever we are, a full jar is still to come |

After each full jar, there is another one. The rule would also hold if the jar got full some day and then stayed full for ever.

### From some day on: `eventually always` {#eventually-always}

| Rule                         | Result  | In words                                   |
| ---------------------------- | ------- | ------------------------------------------ |
| `eventually always jar == 0` | ✗ fails | the jar gets empty, but it doesn’t stay so |

If nobody bakes, it does stay empty:

```qedo
model "No more baking"

var jar: 0..2 = 2

action Eat:
    when jar > 0
    jar -= 1

done when jar == 0
```

| Rule                         | Result  | In words                                |
| ---------------------------- | ------- | --------------------------------------- |
| `eventually always jar == 0` | ✓ holds | some day it is empty, and then for ever |
| `always eventually jar == 2` | ✗ fails | after the last cookie, it is never full |

Use it for things that settle down: “in the end, all copies are the same and stay the same”.

### After this, that must come: `leads to` {#leads-to}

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

action Bake:
    when jar == 0
    jar = 2
```

| Rule                                        | Result  | In words                                          |
| ------------------------------------------- | ------- | ------------------------------------------------- |
| `hungry leads to not hungry`                | ✓ holds | each time she is hungry, she gets something later |
| `jar == 0 leads to jar == 2`                | ✓ holds | each time it is empty, it is full again later     |
| `jar == 1 leads to enabled Bake and hungry` | ✗ fails | she may bake at once, before she is hungry        |

This is the rule for every question and answer: a request leads to a reply, a waiting order leads to a finished one. “Later” can also be the same moment. And it has to be true every time, not only once.

`P leads to Q` is a short way to write `always (P implies eventually Q)`.

### This, until that: `until` {#until}

`P until Q` says two things. `P` stays true up to the moment when `Q` is true, and that moment does come.

| Rule                      | Result  | In words                                    |
| ------------------------- | ------- | ------------------------------------------- |
| `jar > 0 until jar == 0`  | ✓ holds | there is a cookie until there is none       |
| `jar == 2 until jar == 0` | ✗ fails | on the way, there is a moment with only one |

It is about the way from the start to the first such moment. What comes later doesn’t matter.

### After the next step: `next` {#next-step}

`next P` says that `P` is true after the next step, whichever step that is. If nothing more happens, all variables stay as they are, and `P` has to be true for them.

| Rule                                      | Result  | In words                                  |
| ----------------------------------------- | ------- | ----------------------------------------- |
| `next jar == 1`                           | ✓ holds | after the first step, there is one cookie |
| `always (jar == 0 implies next jar == 2)` | ✓ holds | an empty jar is full one step later       |
| `always next jar < 2`                     | ✗ fails | `Bake` makes it full                      |

**Watch out:** if you add another action to the model, it can be the next step too, and the rule breaks. It also breaks if the next step [may stay away](#fairness-what-liveness-assumes). Most of the time, `leads to` says better what you mean.

### Put them together {#combine}

You can join these rules with `and`, `or`, `not` and `implies`, and put one into another:

| Rule                                                     | Result  | In words                                          |
| -------------------------------------------------------- | ------- | ------------------------------------------------- |
| `(eventually jar == 0) and (always eventually jar == 2)` | ✓ holds | both of them                                      |
| `always (jar == 0 implies next eventually jar == 0)`     | ✓ holds | in this model, the jar gets empty again and again |
| `(conserved jar) and (always jar <= 2)`                  | ✗ error | `conserved` stands alone                          |
| `(never (Eat then Bake)) or (jar == 2)`                  | ✗ error | a story stands alone too                          |

`possible`, `conserved` and a story such as `never (Eat then Bake)` can’t be joined like that. Write a rule for each.

## The same rule for each one: `for each` {#for-each}

`for each` makes one rule for each thing in a group. The group can be a set, a list, a range, the keys of a map, a type that you named or an actor. It must be the same all the time, so it can’t be a variable.

Here are two kids. `actor Kid count 2` makes [two copies](language/actors.md#copies), `Kid[1]` and `Kid[2]`, and both can eat:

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

| Rule                                                                      | Result  | In words                            |
| ------------------------------------------------------------------------- | ------- | ----------------------------------- |
| `for each n in 0..2: possible jar == n`                                   | ✓ holds | each number of cookies can be there |
| `for each k in Kid: possible last step is k.Eat`                          | ✓ holds | each kid can eat                    |
| `for each k in Kid: always eventually last step is k.Eat`                 | ✗ fails | one kid may take them all           |
| `for each a, b in Kid where a != b: never (a.Eat then immediately b.Eat)` | ✗ fails | one kid can eat right after another |

If it fails, Qedo names the one for which it does, such as `(for k = Kid[1])`.

`for each` stands at the beginning of the rule. For things from two groups, write two of them: `for each k in Kid: for each n in 0..1: …`.

**Watch out:** `all` and `for each` are different. `always all k in Kid: …` is one condition about all kids at the same moment. `for each k in Kid: always …` is a rule for the first kid and a rule for the second one. Around words such as `possible` and `eventually`, only `for each` works.

## Who must do something? Fairness {#fairness-what-liveness-assumes}

Can Ana be sure of a new cookie? Grandma, who bakes them, could sit down and never bake again. Qedo assumes that she doesn’t. This assumption is called **fairness**:

> An action that stays possible happens some day.

That is right for a program that runs. It is wrong for a person who can go away. Then write `(unfair)` before the colon, `action Bake (unfair):` or `process (unfair):`:

```qedo
model "Grandma may rest"

var jar: 0..1 = 1

action Eat:
    when jar > 0
    jar -= 1

action Bake (unfair):
    when jar == 0
    jar = 1

expect "there are new cookies": jar == 0 leads to jar == 1
```

```text
✗ "there are new cookies" fails after 2 steps (a run that repeats forever):
  0. initial state: jar = 1
  1. Eat: jar = 0
  2. nothing more happens (the run stays here) (back to step 1; repeats forever)
    Bake could happen while this repeats, but it is `(unfair)`, so nothing forces it
```

“Nothing more happens” means that Grandma stays away. Nothing else is possible, so everything stays like this for ever. Without `(unfair)`, the rule holds.

### How to read a story without an end {#lasso}

Qedo calls a story a **run**. A rule such as `eventually` can’t break at one moment, because the good thing could still come. It breaks if the story goes on for ever without it. A model has only a certain number of states, so such a story comes back to a state where it was before, and goes round. Qedo shows the way to it, and marks where it goes round with `back to step …; repeats forever`.

This is also called a **lasso**: first a line, then a loop. A story that stops counts as one that goes on for ever too. It stays in its last state, as in the example with Grandma.

```qedo
model "Out to play"

type Place = kitchen | garden | school

var ana: Place = kitchen

action GoOut:
    when ana == kitchen
    ana = garden

action ComeIn:
    when ana == garden
    ana = kitchen

action TakeTheBus:
    when ana == kitchen
    ana = school

done when ana == school

expect "she gets to school": eventually ana == school
```

```text
✗ "she gets to school" fails after 4 steps (a run that repeats forever):
  0. initial state: ana = kitchen
  1. GoOut: ana = garden
  2. ComeIn: ana = kitchen
  3. GoOut: ana = garden
  4. ComeIn (back to step 0; repeats forever)
    TakeTheBus could happen while this repeats, but only now and then, so nothing forces it; `(strongly fair)` would force it
```

In step 4, Ana is back in the kitchen, as in line 0. So she goes out, comes in, goes out, comes in, and so on for ever.

The last line names what the story leaves out: she could take the bus each time when she is in the kitchen, but she never does. There is such a line for each action, process and `on` that is possible somewhere in the part that repeats and never happens there, because no [promise](#fairness-what-liveness-assumes) helps. It need not be what your rule is missing. After three names, Qedo only says how many more there are.

There is none for a crash, a restart, a message that gets lost, comes twice or is [ignored by an actor](messaging.md#ignore), or time that passes, or for a step that can only [hit an error](checking.md#result-words) there. If `check:` has an [`ignore`](checking.md#ignore), there are no such lines.

### Now and then is not enough: `(strongly fair)` {#strongly-fair}

Why doesn’t the promise help Ana in the last story? The bus is possible in the kitchen, but not in the garden. So it doesn’t **stay** possible, and nothing is promised. With `(strongly fair)`, it is enough that something is possible again and again:

```qedo
model "Ana takes the bus"

type Place = kitchen | garden | school

var ana: Place = kitchen

action GoOut:
    when ana == kitchen
    ana = garden

action ComeIn:
    when ana == garden
    ana = kitchen

action TakeTheBus (strongly fair):
    when ana == kitchen
    ana = school

done when ana == school

expect "she gets to school": eventually ana == school
```

Now the rule holds:

```text
✓ "she gets to school" holds
    relies on fairness: TakeTheBus happens some day if it is possible again and again, and ComeIn happens some day if it stays possible
```

You need this when somebody else can take the chance away, such as another kid who takes the only spoon first. **Watch out:** use it only if it is true in the real world. A strong promise makes a rule hold, but it doesn’t make your program do it.

### Only real changes count: `fair` {#fair-lines}

A promise for an action is kept by any step of it, also by one that changes nothing. Kai tidies up here, and may put a toy that is in the box into the box again:

```qedo
model "Tidy up"

type Toy = ball | doll | car

var box: set of Toy = {}

action PutAway(toy: Toy):
    box = box | {toy}

expect "all toys are away": eventually len(box) == 3
```

```text
✗ "all toys are away" fails after 3 steps (a run that repeats forever):
  0. initial state: box = {}
  1. PutAway: box = {ball}
  2. PutAway: box = {ball, doll}
  3. PutAway (back to step 2; repeats forever)
```

A line of its own with `fair:` asks for more:

```qedo
model "Tidy up"

type Toy = ball | doll | car

var box: set of Toy = {}

action PutAway(toy: Toy):
    box = box | {toy}

fair: PutAway

expect "all toys are away": eventually len(box) == 3
```

> If an action could change something all the time, it does change something some day.

Now the car must go into the box too, and the rule holds.

The line can also name several actions, and then **one** of them is enough:

| Line                                       | What it says                                                                    |
| ------------------------------------------ | ------------------------------------------------------------------------------- |
| `fair: Take or Give`                       | If one of the two could change something all the time, one of them does some day |
| `strongly fair: Take or Give`              | The same, if one of them could do so again and again                            |
| `fair for each p in Kid: p.Take or p.Give` | One promise for each kid                                                        |
| `fair: Kid.Take`                           | One promise for all kids together                                               |

For an action of an actor, the line has to name the actor: `Kid.Take`, `Kid[1].Take`, or `p.Take` after `for each p in Kid`. For some of the kids, add `where`, as in `for each p in Kid where p in hungry`.

These lines say all that is promised about an action that they name. So `fair: Take or Give` no longer promises that `Take` happens, and no `(unfair)` or `(strongly fair)` may stand at the action. An action can be in several lines. Only actions can be in them, not a process or an `on`, and not the actions of an actor that [`may pause`](messaging.md#pause).

What [`ignore`](checking.md#ignore) names and what a [monitor](events.md#monitors) remembers don’t count as a change. The simpler model of [`refines … (progress)`](generated/refinement.md) can’t have such a line yet.

If you know TLA+: `fair: A or B` is `WF_vars(A \/ B)`, and `strongly fair` is `SF_vars`.

### To whom the promise goes {#fair-units}

Each of these has a promise of its own:

- each action, and in an actor, each action of each copy
- the process of each copy
- each `on` for messages, in each copy

A **copy** is [one of several alike](language/actors.md#copies), such as `Kid[1]`. A value of a parameter, of a `pick` or in a message has no promise. `Eat(who: Names)` happens some day, but it may be Ana every time.

A [`fair` line](#fair-lines) is one promise for all actions in it.

If such a rule fails, look at the lines with `could happen while this repeats`. If the real one would do it, change the option.

### Which promises a rule needs: `relies on fairness` {#relies}

If a rule holds only because of promises, a line below it names them, as in the [last example](#strongly-fair). **Ask whether each of them is true in the real world.** In that example, the bus must really take Ana some day, and she must not stay in the garden for ever. `GoOut` is not in the line: the rule holds even if she never goes out.

Qedo finds these by taking promises away, one after the other, as long as the rule still holds. So all that are named are needed together with the others. Sometimes a different set would do as well, and Qedo names only one. A [`fair` line](#fair-lines) is named with its place, as `a change by Take or Give (line 12)`. Copies are named once, as in `Kid.Eat`, and after three names Qedo only says how many more there are.

The line never names that time goes on, or that [ignored messages](messaging.md#ignore) go away, even if the rule needs it. Nobody wrote these as a step, so they have no name.

There is no such line

- if the rule needs no promise, or only those without a name
- if Qedo didn’t [look at everything](checking.md#incomplete), something [hit an error](checking.md#result-words), or `check:` has an [`ignore`](checking.md#ignore)
- if finding out could take long. That is so if the model is large, or has many steps or many such rules, if there are more than 500 of them, counting each value of a [`for each`](#for-each), or if a condition with `was` or `last step is` could take long: it also uses `enabled`, `fold` or a function such as `powerset`, goes through a set other than a constant one such as `1..N`, has many `def`s inside each other, or is about very many values.

## Busy, but nothing gets done: livelock {#livelock}

Two people meet in a narrow hall. Both step to the left, both step to the right, and so on. Everybody moves, and nobody gets on. This is a **livelock**.

Mark the useful work with `(progress)`, and Qedo looks for stories that go round without it:

```qedo
model "Light on, light off"

var lamp: bool = false
var pages: 0..3 = 0

action Switch:
    lamp = not lamp

action Read (progress):
    when lamp and pages < 3
    pages += 1
```

```text
✗ "progress: no cycle without a progress step" fails after 3 steps (a run that repeats forever):
  0. initial state: lamp = false, pages = 0
  1. Switch: lamp = true
  2. Switch: lamp = false
  3. Switch (back to step 1; repeats forever)
    Read could happen while this repeats, but only now and then, so nothing forces it; `(strongly fair)` would force it
```

You don’t write a rule for it. In a process, `then store (progress)` marks a step.

A story that stops is not a livelock. If it stops because nobody can do anything, that is a deadlock, which comes next. If somebody could go on but is `(unfair)` and stays away, neither of the two checks tells you. For that, write a rule with `leads to` or `eventually`.

## Everybody is stuck: deadlock {#deadlock-and-termination}

A **deadlock** is a moment when no step is possible, although it is not a good ending. Qedo always looks for it:

```qedo
model "Who opens the door?"

var ana_waits: bool = false
var ben_waits: bool = false

action AnaKnocks:
    when not ana_waits and not ben_waits
    ana_waits = true

action BenKnocks:
    when not ben_waits and not ana_waits
    ben_waits = true
```

```text
✗ no deadlock fails after 1 step:
  0. initial state: ana_waits = false, ben_waits = false
  1. AnaKnocks: ana_waits = true
  no step is possible here, and this is not a finished state
    AnaKnocks waits for `not ana_waits` (line 7), but ana_waits = true since step 1 (AnaKnocks)
    BenKnocks waits for `not ana_waits` (line 11), but ana_waits = true since step 1 (AnaKnocks)
```

### Who waits for what? {#waits}

Below the story, there is a line for each action, handler and process that could still do something. It says:

- **Where it stops:** the condition that is false, with its line in the file. With several conditions joined by `and`, you see the first one that is false.
- **What is there instead:** each value that Qedo read to find out, which step set it, and who took that step. Of many values you see three. If a step has several choices, you see only what is the same for all of them. If a message is there but does not fit, you see what the step takes, but not the value of a variable written in it, as in `Data(n: Bob.want)`. Here, both wait because of `ana_waits`, which Ana set in step 1.

A line can also say that a queue is empty or full, which message lies on top, that there is no free copy of a [`pool`](language/actors.md#pool), or that somebody has crashed. If there are many lines, Qedo shows ten and counts the rest.

One more line can show a circle: `In a circle, each waits on something about the next: Ana, Bob, then Ana again`. “Something about Bob” is a value that names Bob, such as `holder = Bob`, a variable of Bob’s, the place where Bob is, Bob’s full queue, or an entry for Bob in a map, such as `locked[Bob] = true`, if Bob set it. An example is in [Don’t get stuck](cases/stuck.mdx).

You only see a circle if it is clear: every value in the lines of Ana must be about Bob, and so on around the circle. If a line of Ana’s also shows whether she herself is ready, how much money is left, or an empty queue, there is no line about a circle. There can still be one, so read the lines.

Sometimes a line ends with `by then, in the same step`. A step happens as a whole, so what it sends or changes itself also counts. If a step sends two letters into a queue with room for one, the second letter never fits, although the queue is empty in the story. Put a `then` between the two.

The line doesn’t promise that all is well once the value changes. Another condition can come right after this one.

### A good ending: `done when` {#done-when}

If the story may end, tell Qedo what a good ending is, with `done when`:

```qedo
var jar: 0..2 = 2

action Eat:
    when jar > 0
    jar -= 1

done when jar == 0
```

- `done when jar == 0` says that it is fine to stop when the jar is empty. It doesn’t stop anything: if a step is still possible, it can happen.
- If a model has [processes](language/actors.md#processes), it is also a good ending when all of them are done. You don’t have to write that.
- A usual reason for a deadlock is a message that nobody takes. [Messages](messaging.md#sending-and-receiving) says what to do.
- With `deadlock off`, Qedo doesn’t look for deadlocks at all. Use it only if stopping is always fine. It stands in the settings at the end of the file, like this:

```qedo
var jar: 0..2 = 2

action Eat:
    when jar > 0
    jar -= 1

check:
    deadlock off
```

**Watch out:** an action with `(unfair)` counts as possible here. It is only a deadlock if nobody **can** do anything.

## Does the rule say anything? {#vacuity}

A rule can hold because it is never put to the test. “If there are five cookies, Ana sings” is never wrong if there are never five. Qedo tells you:

```qedo
var jar: 0..2 = 2

action Eat:
    when jar > 0
    jar -= 1

done when jar == 0

def full = jar == 3

expect "a full jar gets empty": full leads to jar == 0
```

```text
✓ "a full jar gets empty" holds
```

```text
Note: "a full jar gets empty" holds only because its condition, the part before `implies` or `leads to`, is never true in the states explored.
```

`def full` gives a condition [a name](language/expressions.md#helpers). It has a mistake: the jar is full with 2 cookies, not 3. So the rule talks about a moment that never comes.

Qedo prints this note for `P leads to Q`, for `always (P implies Q)`, and for a `for each` with nothing to go through. It doesn’t see it in every rule, for example not if `P` asks about a step with `was` or `last step is`. So for each `P`, also write `possible P`.

## Rules about events, and helpers that watch {#event-patterns}

A rule can also be about the order in which things happen: `never (Bake then immediately Bake)`. The page [Events, scenarios and monitors](events.md) explains it.

### Monitors {#monitors}

A [monitor](events.md#monitors) is a helper that watches what happens and takes notes, for rules that need a memory.

## All of them in one model {#example}

This traffic light uses most of what this page and [the next one](events.md) explain. It holds.

```qedo
model "Traffic light"

type Colour = red | yellow | green
var light: Colour = red
var cars: 0..2 = 0
var passed: 0..3 = 0

action Arrive (unfair):                  # traffic may stop coming
    when cars < 2 and light != green
    cars += 1

action Go:
    when light == red
    light = green

action Slow:
    when light == green and cars == 0    # stays green until the queue clears
    light = yellow

action Stop:
    when light == yellow
    light = red

action Pass:
    when light == green and cars > 0
    cars -= 1
    passed = min(passed + 1, 3)

expect "no skipping yellow": never (was light == green and light == red)
expect "green comes after red": always (light == red implies next light in {red, green})
expect "the light keeps cycling": always eventually light == green
expect "waiting cars pass": cars > 0 leads to cars == 0
expect "red until green": light == red until light == green
expect "cars only leave on green": always (last step is Pass implies light == green)
expect "a car can pass": possible passed > 0
expect "the road can always clear": always possible cars == 0
expect "no pass on yellow": never (Slow then, without Go, Pass)
scenario "two cars on one green": Go then Pass then immediately Pass
scenario "pass on red" (impossible): Stop then immediately Pass

monitor "arrivals are served":
    var waiting: bool = false
    on Arrive:
        waiting = true
    on [cars == 0]:
        waiting = false
    on Pass:
        assert light == green, "passed without green"
    pending when waiting
```

## If you know TLA+ {#tla}

| Qedo                  | TLA+            |
| --------------------- | --------------- |
| `always P`            | `[]P`           |
| `eventually P`        | `<>P`           |
| `always eventually P` | `[]<>P`         |
| `eventually always P` | `<>[]P`         |
| `P leads to Q`        | `P ~> Q`        |
| `for each x in S: P`  | `\A x \in S: P` |

`P until Q` and `next P` have no short form in TLA+. In other logics they are `P U Q` and `X P`.

## Next {#next}

[Events, scenarios and monitors](events.md) are for rules about the order of things. [Checking models](checking.md) says what Qedo does with your rules, and how to read its answers.
