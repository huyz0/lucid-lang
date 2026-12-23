# Proofs for every size

`qedo check` visits every state of a model of one size, such as three
workers. `qedo induct` proves rules for every size at once:

```sh
qedo induct lock.qed
```

It needs [Z3](https://github.com/Z3Prover/z3) on `PATH`. A constant that the
`check:` block sweeps stands for any whole number that the `assume` lines
allow. A constant without a sweep keeps its value.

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

## Results

| Line | Meaning |
|---|---|
| `PROVED` | True in every state that any run can reach, for every size. |
| `BROKEN` | False in the initial state that is shown. |
| `NOT PROVED` | A step from the state that is shown breaks the rule. That state follows the proved rules but may never occur. Use `qedo check` to look for a run that breaks the rule, or add a rule that excludes the state. |
| `UNKNOWN` | No answer in time, or a possible failure without an example at a small size. The line says which. Try `--timeout-ms` or `--max-size`. |
| `not covered` | The proof leaves the rule out, with the reason. |

Two results come without a rule. `no step fails` covers values outside their
type, failed assertions, division by zero, missing keys and similar errors.
`a step is always possible` is the deadlock check. `deadlock off` turns it off.

Examples come from sizes of 0 to 3. `--max-size` changes that limit. The exit
code is 0 when every covered rule is proved, 1 when an initial state breaks a
rule, and 2 otherwise.

## What it covers

The proof reads rules of the form `always`, `never`, `for each … always` and
`conserved`, with `was` for the state before a step, rules about the initial
state only, and [`refines`](refinement.md). It covers variables of
every type, actions, processes with steps, crashes and restarts. Counts and
sums can go over any number of copies.

It does not cover:

- rules about what is possible or what happens later, and event patterns
- channels, pools and timers
- `for` in a step over a set of any size, or over one such as `{x, 1}` where
  the state says which item comes first, if the items are records or have no
  bounds, as in `{x + 1, 1}`
- a count or sum of any size that depends on the name of a quantifier
- `explore only where`, `max depth` and the bound of `int`, which it ignores.
  A proof holds without them, so it covers more states than `qedo check`.

The command names the line for anything else that it cannot translate.

## What to trust

A proof relies on the translation of the model to formulas and on Z3. The tests
compare both with the model checker: whatever is proved must also hold in every
state the checker visits. `--smt-out <dir>` writes each question to a file for
another solver or a review.
