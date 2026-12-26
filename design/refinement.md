# Refinement

A detailed model follows a simpler one if it starts like the simpler model,
and each of its steps is a step of the simpler model or changes nothing there.
Then every `always` rule of the simpler model holds in the detailed one too.

[`examples/bank.qed`](../examples/bank.qed) moves money in one step.
[`examples/two_step.qed`](../examples/two_step.qed) sends it first and
delivers it later, and says how to see one as the other:

```qedo
refines "bank.qed" where bob means bob + on_the_way
```

```text
$ qedo check two_step.qed
  ✓ "starts like bank.qed" holds
  ✓ "each step is a step of bank.qed" holds
  ✓ "money is conserved (bank.qed)" holds
```

`Send` is the transfer of the simpler model, since `bob + on_the_way` grows.
`Deliver` changes nothing there. If `Send` took 10 and put 20 on the way, the
second rule would fail and show the run.

[`qedo induct`](induction.md) proves the same two rules for every size.

## Meanings

`means` gives each variable of the simpler model as an expression over the
detailed model. A variable without one is the variable or `def` of the same
name. A longer list goes on lines of its own:

```qedo
refines "bank.qed" where:
    alice means accounts[ana]
    bob means accounts[ben]
```

The path is relative to the model file. A model can refine several others.
A path like `patterns/lock` names a [built-in model](patterns.md).

- A constant can have a meaning too. Without one, it has the value of that name
  in the detailed model, if there is one.
- A constant, and the copies of an actor, must have a meaning that never
  changes. A meaning describes one state, so it cannot use `was`,
  `last step is` or `enabled`.
- An actor that both declare has the copies of the detailed model. If only the
  simpler model declares it, its copies are the numbers or values it counts.
  `Client means Server` says that the servers are its copies, and
  `Client means {Server[1], Server[2]}` that these two are. Their ids are those
  of the detailed model too, whatever the simpler model counts. If they are of
  another kind there, such as names in place of numbers, an action or process
  that uses `.id` is an error, and a rule that does so is left out. For
  `actor Helper in Client`, `Helper means Client` works: the id of a helper is
  the client that it means.
- A constant may mean a value of another kind. `Owners = 1..2` can mean a set of
  names or `Worker`, the copies of an actor. The copies of an actor can be of
  another kind too: a copy of `actor Client in Ids` equals its member of `Ids`,
  and a copy of `actor Client count 2` does not. Then a rule fails where the
  simpler model compares values of different kinds, such as a number `me.id`
  with `Boss` where `Boss` means `Server[1]`: it did not mean a comparison that
  can never be true. So does one that puts such values in one set, or in the
  keys of one map, which counts equal ones once. A comparison that mixes kinds
  in the simpler model itself, such as `Limit != unlimited` for a number
  `Limit`, or a value that can be a client or a server, stays as it is. Only one
  of copies in a collection with ids, such as `busy == {me}` for `busy: set of
  Ids`, is refused then. So is one where a value may be a copy or its id, such
  as `me if n == 1 else me.id`, or where it is not clear what a value is. A
  variable that can have ids and other values cannot mean copies in place of
  the ids. A set, or the keys of a map, with both a copy and its id fails too.
- `check` can try values of several kinds for a constant. The rules are the same
  for all of them, so if one is of another kind than in the simpler model, a
  comparison with `{}` or `none` can fail for the others too.
- If the copies of an actor are plain values in the detailed model, a comparison
  that this would change is refused, and a rule with one is left out. An example
  is `holder == me` for `actor Client count 2` and `holder: 0..2`: it is never
  true in the simpler model, but could be with `Client means 1..2`. Compare with
  `me.id`.
- Names are in the order in which the detailed model first writes them. If that
  is another order than in the simpler model, `first`, `last`, `choose` and
  `fold` may give another value than they do in the simpler model alone.
- Only two values that are compared directly are equal like that, or the values in
  a collection that a variable is given: `busy = {me}` is a step `busy = {me.id}`.
  A set is not looked through for the member of `Ids` that a copy equals. If the simpler
  model has `busy: set of Ids` and the detailed one a `set of Client`, a rule
  fails where the simpler model looks for `me.id` in it or adds it. The meaning
  `busy means {c.id for c in busy}` has the members instead.
- The simpler model's records, unions and named values must be the same in the
  detailed model, with the same names. The types of their fields can go by other
  names, if these stand for the same, but the ends of a range need the same
  text: `0..len(Client)` differs from `0..2` and from `0..len(Server)`. A name
  for another type, such as
  `type Small = 0..3`, may differ if no record or union uses it. A constant that
  one of these uses needs the same name in both, and no other meaning. An actor
  that one uses can have another name: with `Client means Server`,
  `{who: Client}` is the same as `{who: Server}`.

## Actors and processes

The simpler model can have actors with variables and a process. For several
copies, the meaning is a map with exactly the copies as its keys.

[`examples/critical.qed`](../examples/critical.qed) says what a lock is for, and
[`examples/ticket_lock.qed`](../examples/ticket_lock.qed) is a lock that does it:

```text
refines "critical.qed" (progress) where:
    inside means sum c in Client where c is at critical: c.id
    Client is at waiting means map c in Client: c is at waiting or c is at queued
```

- `Client.money means …` is the variable `money` of each client. Without it,
  the detailed model has a `Client` with that variable.
- `Client is at waiting means …` says when a client is at that step. Without
  it, the detailed model has a `Client` with a step of that name.
- `Client is done means …` says when the process has ended. If it has no
  meaning and the detailed actor has no process, it never ends.
- If two steps fit, the client is at the first. If none fits, it is nowhere,
  and the step that led there breaks the rule.

Each step of the simpler process needs a name of its own, so write `then` with
a name. If a step has two names, give a meaning to one of them.

## Progress

Refinement says what the detailed model may do, not that it does anything. A
detailed model that never moves refines every model that starts the same way.

`(progress)` after the file asks for more: what must happen in the simpler
model happens here too. Each fair action and process of the simpler model gives
one more rule:

```text
$ qedo check ticket_lock.qed
  ✓ "starts like critical.qed" holds
  ✓ "each step is a step of critical.qed" holds
  ✓ "Client happens as in critical.qed" holds
  ✓ "one at a time (critical.qed)" holds
```

The third rule says that a client which can take a step of the simpler model
takes one at some point. It fails if the lock can leave a client out. With
`(strongly fair)` in the simpler model, being able to again and again is enough.
An `(unfair)` action, or an actor that `may pause`, gives no rule. A simpler
model with a `fair` line is refused.

The rules of the simpler model about what happens later, such as `eventually`
and `leads to`, then appear too, except those with
`next`, `was`, `last step is` or `enabled`.

## What it covers

The simpler model can have variables, definitions, assumptions, actions and
processes, with or without copies. A step can have parameters over a range,
`bool`, an actor, a set or an enum. It can use every statement except `for`,
`stop` in an action, and changes to one item of a list, to one field of a value
that can be `none`, or to a part of a value from a constant set. A `case` for a variant with fields needs one of these types
for each field.

Check the simpler model on its own first. A step that is an error there may
count as one of its steps here. The weights of a `pick` there have no meaning
here, so a mistake in them shows only in that check.

It cannot have channels, timers, pools, `use` or its own `refines`, and an actor
that may crash cannot have variables or a process. If a loop ends in a `match`
where each case ends the step, one case must take everything, or the value must
be a variable whose type is not a constant. Only then is it clear if a pass
needs a step of its own at the end. The command names the line that it cannot
translate.

The `always` and `never` rules of the simpler model appear as rules of the
detailed one, with the file in parentheses. They follow from the other two, and
`qedo induct` uses them, so the detailed model needs fewer rules of its own.
A rule with `was` allows steps that change nothing in the simpler model.
Rules about what is possible are left out, and those with `last step is` or
`enabled`.

## How it works

`qedo_core::refine` replaces `refines` with ordinary rules, so the checker
and the prover need no special case. An action becomes a condition on the
states before and after a step:

```text
action Pay(n: 1..5):          some n in 1..5:
    when n <= money               n <= was (alice + bob) and
    money -= n                    alice + bob == was (alice + bob) - n
```

An action with several paths gives one such condition for each path. The step
that a process is at becomes one more variable, a number for each copy. With
`(progress)`, the rule for an action is `always eventually (not possible or
taken)`, where both come from the same conditions. The tests check that every
model in this repository that these rules cover refines itself, with progress.
