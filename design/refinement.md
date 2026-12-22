# Refinement

A detailed model follows a simpler one if it starts like the simpler model,
and each of its steps is a step of the simpler model or changes nothing there.
Then every `always` rule of the simpler model holds in the detailed one too.

[`examples/bank.lucid`](../examples/bank.lucid) moves money in one step.
[`examples/two_step.lucid`](../examples/two_step.lucid) sends it first and
delivers it later, and says how to see one as the other:

```lucid
refines "bank.lucid" where bob means bob + on_the_way
```

```text
$ lucid check two_step.lucid
  ✓ "starts like bank.lucid" holds
  ✓ "each step is a step of bank.lucid" holds
  ✓ "money is conserved (bank.lucid)" holds
```

`Send` is the transfer of the simpler model, since `bob + on_the_way` grows.
`Deliver` changes nothing there. If `Send` took 10 and put 20 on the way, the
second rule would fail and show the run.

[`lucid induct`](induction.md) proves the same two rules for every size.

## Meanings

`means` gives each variable of the simpler model as an expression over the
detailed model. A variable without one is the variable or `def` of the same
name. A longer list goes on lines of its own:

```lucid
refines "bank.lucid" where:
    alice means accounts[ana]
    bob means accounts[ben]
```

The path is relative to the model file. A model can refine several others.
A path like `patterns/lock` names a [built-in model](patterns.md).

- A constant can have a meaning too. Without one, a constant that both models
  declare has the value of the detailed model.
- An actor that both declare has the copies of the detailed model. If only the
  simpler model declares it, its copies are the numbers or values it counts.
- The simpler model's records, unions and named values must be declared in the
  detailed model with the same text.

## What it covers

The simpler model can have variables, definitions, assumptions, and actions
with or without an actor. Actions can use every statement for one step except
`for`, and parameters over a range, `bool`, an actor, a set or an enum.

It cannot have channels, processes, pools, `use`, its own `refines` or
variables inside an actor. Use a map from the copies instead. The command names
the line that it cannot translate.

Refinement says what the detailed model may do, not that it does anything. A
detailed model that never moves refines every model that starts the same way.
State rules about progress in the detailed model.

The `always` and `never` rules of the simpler model appear as rules of the
detailed one, with the file in parentheses. They follow from the other two, and
`lucid induct` uses them, so the detailed model needs fewer rules of its own.
Rules about what is possible or happens later are left out.

## How it works

`lucid_core::refine` replaces `refines` with ordinary rules, so the checker
and the prover need no special case. An action becomes a condition on the
states before and after a step:

```text
action Pay(n: 1..5):          some n in 1..5:
    when n <= money               n <= was (alice + bob) and
    money -= n                    alice + bob == was (alice + bob) - n
```

An action with several paths gives one such condition for each path. The tests
check that every model in this repository refines itself.
