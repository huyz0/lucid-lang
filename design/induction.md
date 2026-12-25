# Proofs for every size

`qedo check` visits every state of a model of one size, such as three
workers. `qedo induct` proves rules for every size at once:

```sh
qedo induct lock.qed
```

It needs [Z3](https://github.com/Z3Prover/z3) on `PATH`. A constant that the
`check:` block sweeps stands for any whole number that the `assume` lines
allow. A constant without a sweep keeps its value. Without an `assume`, that
includes 0, where a constant such as `1..N` has no members and often no step is
possible. Add `assume N >= 1` to leave it out.

```qedo
model "Lock"

const N = 3
var holder: Worker or none = none

actor Worker count N:
    process:
        loop:
            when holder == none
            holder = me
            then critical
            holder = none

check:
    N in 1..3

expect "one at a time": for each p, q in Worker where p != q:
    never (p is at critical and q is at critical)
```

## How it works

A proof by induction has two parts. The rules hold in every initial state, and
a step from any state that follows the rules leads to a state that follows
them. Then no run can break them, however long it is.

The model above has a correct lock, but the command does not prove it:

```text
lock.qed, for every N
NOT PROVED one at a time
    with N = 2
    before: holder = none, Worker[1] is at critical, Worker[2] is at start
    step:   Worker[2].start
    after:  holder = Worker[2], Worker[2] is at critical
```

The output ends with a [summary](#the-summary) that says how sure the result is
and what to try next.

A worker in the critical step without the lock never occurs, but no rule says
so. Add that rule, and the command proves both for any number of workers:

```qedo
expect "the holder works": always (all p in Worker: (p is at critical) == (holder == p))
```

```text
lock.qed, for every N
PROVED one at a time
PROVED the holder works
PROVED no step fails
PROVED a step is always possible
```

The rules support each other, so their order does not matter. A rule that
fails is left out, and the others are checked again without it.

### Messages

A state that never occurs can also have messages that nobody sends. Rules can
look into a channel, so they can exclude such a state:

```qedo
model "Requests"

const N = 3
type Msg = Ask(from: Client) | Done
channel net: Msg max N
channel back per Client: Msg max 1

actor Client count N:
    var served: bool = false
    process:
        send Ask(from: me) on net
        then wait
        receive Done from back[me]
        served = true

actor Server:
    on Ask(from: c) from net:
        send Done on back[c]

check:
    N in 1..3
    deadlock off

expect "nobody is served too early": for each c in Client:
    never (c.served and c is at start)
expect "clients only ask": always (all m in net: m != Done)
expect "the server only answers": always (all c in Client: all m in back[c]: m == Done)
```

Here `net` is the list of messages that wait, the next one first. A channel
with one queue for each copy needs the copy, as in `back[c]`.

## Results

| Line | Meaning |
|---|---|
| `PROVED` | True in every state that any run can reach, for every size. |
| `BROKEN` | False in the initial state that is shown, or has an error there. With `--suggest` it can also be false in a state that a run gets to, and the line says so. The checker confirms each of these, also where a value is `(not shown)`. That takes long if the checker needs long for one state, for example for an `assume` about many copies. It looks at that state only, so `qedo check` can still stop before it, at an error in `assume` for another state or at too many initial states. |
| `NOT PROVED` | A step from the state that is shown breaks the rule. That state follows the proved rules but may never occur. Use `qedo check` to look for a run that breaks the rule, or add a rule that excludes the state. [`--suggest`](#helper-rules) looks for one. |
| `UNKNOWN` | No answer in time, or a possible failure without an example at a small size. The line says which. Try `--timeout-ms` or `--max-size`. The line can also say that the checker does not confirm the example. Either the checker refuses that size or stops at an error in an initial value there, such as a number outside of `int`, or values that are not shown leave too many states to try or are too large to list. Then run `qedo check`, at a smaller size if needed. |
| `not covered` | The proof leaves the rule out, with the reason. |

### The summary

The last lines say what was checked, how sure the result is, and which command
to try next:

```text
Summary
  The question for every N: is each rule true at the start, and still true after any step?
  Proved: `no step fails`, for runs of any length.
  Not sure: 1 rule and `a step is always possible`. There is no proof, but also no run that the checker confirms.
Next steps
  - `qedo check lock.qed` tries the model for N in 1..3 and shows a run that goes wrong, if it finds one. It has not seen every state if it says `Incomplete`. For more sizes, make the range under `check:` larger.
  - The state that is shown under `NOT PROVED` may never occur in a run. If so, add a rule that excludes it, and run this command again.
  - `qedo induct --suggest lock.qed` looks for rules that a proof may need.
  - If only a size that does not matter has the problem, such as 0, exclude that size with an `assume` right after the constants.
```

`Not sure` counts `NOT PROVED` and `UNKNOWN`. Neither says that a rule is wrong.
When there is no proof for every size, a check of a range of sizes is often
enough. The rules of the model are counted, and the two results that come
without a rule are named.

### Other lines

Two results come without a rule. `no step fails` covers values outside their
type, failed assertions, division by zero, missing keys and similar errors.
Rules are proved for runs without such an error, so look at this line too.
`a step is always possible` is the deadlock check. `deadlock off` turns it off.

Examples come from sizes of 0 to 3 and from the eight smallest others up to 12
that `check:` names and `assume` allows, among the hundred smallest. A rule that
runs into the time limit at one of these eight is not tried at the next, and the
rest are left out once choosing them and writing the questions have taken that
long together. The solver is never asked for an example or a start with a
question of more than 16 MB, because it has no time limit while it reads. With `--max-size`,
examples come from sizes up to that number only. The exit code is 0 when every
covered rule is proved, 1 when an initial state breaks a rule, and 2 otherwise.

## Helper rules

A true rule can still be `NOT PROVED`, because the proof lacks a rule that
excludes states which never occur. `--suggest` looks for such helper rules:

```sh
qedo induct --suggest lock.qed
```

It first asks for the usual proof, with less time for each question and at most
half of all the time. If a rule about single states has none, it visits states
that occur, changes them at random, and builds rules that exclude those from
which a step breaks something. The solver then has to prove these rules too,
together with those of the model. Its examples lead to more rules. If the first
proof had no answer for a rule and something is still not proved, the usual
proof is asked for once more, with the time that is left. At the end the
command prints each helper rule that is proved as a line for the model:

```text
Helper rules, each of them proved:
expect "helper 1": always (all a in Worker: not (holder == none and a is at critical))
```

Add these lines to the model. Then `qedo induct` proves the rules without a new
search, and you see what your design depends on. If a rule still has no proof,
run `--suggest` again: it goes on from the rules that it found before.

The proofs are as good as any other: they come from the solver, for every value
of the constants that `check:` sweeps. The search itself is a guess, so it can
miss:

- It stops after 10 minutes. `--time-limit 30m` changes that. If the time is up,
  the summary says so. That says nothing against a rule.
- It knows the kinds of conditions that the model itself uses, and others that
  follow from the types. If a proof needs something else, such as a sum, it finds
  nothing.
- It looks for help for rules about single states. It does not look for help
  for `conserved` rules, rules with `was`, `no step fails` or `a step is always
  possible`. They can still profit from what it finds.

If the search comes to a state that occurs and breaks a rule, the rule is
`BROKEN`. `qedo check` looks for a run that shows it. The search goes on for the
other rules.

When there is no proof, a check of a range of sizes is often enough. The summary
names the command. `--timeout-ms` is the time for one question, 20 seconds
unless you change it. The exit codes are those of a proof, and 1 also when the
search finds a rule to be broken. `--suggest` does not go together with
`--steps` or `--max-size`.

## Runs that break a rule

`NOT PROVED` can come from a state that never occurs. `--steps` looks for a real
mistake instead, a run from the start that breaks a rule:

```sh
qedo induct --steps 8 transfer.qed
```

It looks at every run of at most 8 steps, at each size that `check:` names, and
shows a shortest one that breaks a rule. A line says so if there can be a
shorter one, because the solver has no answer about it or the checker did not
confirm it. `qedo check` does the same and more. It is the better tool for most
models, because it goes through all states and also covers the other kinds of
rules. The search helps where numbers are large: it does not visit the states
one by one, so an amount between 1 and 100,000 is no harder for it than one
between 1 and 3. The number of different steps and the length of the run are
what make it slow.

| Line | Meaning |
|---|---|
| `BROKEN` | The rule is false in the last state of the run that is shown, or has an error there. The checker has repeated each step. |
| `HOLDS for 8 steps` | No run of at most 8 steps breaks the rule at any of the sizes. A longer one may. |
| `UNKNOWN` | The solver had no answer, the time was up, or the checker did not confirm the run. The line says up to which length no run breaks the rule. |
| `not covered` | The search leaves the rule out, with the reason. |

The search stops after 60 seconds. `--time-limit 10m` changes that, and
`--timeout-ms` is the time for one question. The exit code is 1 when a rule is
broken, 3 when every covered rule holds for that many steps, and 2 otherwise. It
is never 0, because longer runs are not covered. A summary at the end says the
same in words, with the commands to try next.

The limits of the checker still count when it repeats a run. `int` goes from -8
to 8 unless `check:` says more, and the result is `UNKNOWN` if only runs with a
number outside of that break a rule. It can also be `UNKNOWN` if the rule itself
makes a value with such a number. A `pick` from more than a million numbers is
an error.

The search covers rules about the states of a run and about its first state. It
does not yet cover `was`, `conserved`, `possible`, deadlocks and runtime errors
in steps. A run ends where a step has an error. Unlike the proof, the search
respects `explore only where`. It ignores `max depth`, since `--steps` says how
far to look.

## What it covers

The proof reads rules of the form `always`, `never`, `for each … always` and
`conserved`, with `was` for the state before a step, rules about the initial
state only, and [`refines`](refinement.md). It covers variables of
every type, actions, processes with steps, crashes and restarts, timers, and
channels with all their options. Counts and
sums can go over any number of copies.

It does not cover:

- rules about what is possible or what happens later, and event patterns
- pools, and timers with a type that starts above 0 or leaves out a number on
  the way down to it
- monitors, and with one in the model, `no step fails`
- `powerset` of a set without a known list of at most 16 possible members, such
  as a range with ends that are not numbers (`0..x`), or the copies of an actor
  with a swept count
- a list built from another value (`[i for i in s]`) with a length that depends
  on the state, or from a set without a known list of at most 64 possible
  members and their order
- `for` in a step over a set of any size, or over values in an order that depends
  on the state, such as `{x, y}` where both can be any `int`
- a count or sum of any size that depends on the name of a quantifier
- `explore only where`, `max depth` and the bound of `int`, which it ignores.
  Numbers have no largest value, so it does not report one that is too large for
  the checker.
  A proof holds without them, so it covers more states than `qedo check`.

The command names the line for anything else that it cannot translate.

## What to trust

A proof relies on the translation of the model to formulas and on Z3. The tests
compare both with the model checker: whatever is proved must also hold in every
state the checker visits. `--smt-out <dir>` writes each question to a file for
another solver or a review.
