# Export to TLA+

`qedo export --tla` writes a model for the tools of TLA+, such as TLC:

```sh
qedo export --tla lock.qed --out tla
cd tla && java -cp tla2tools.jar tlc2.TLC -config lock_2.cfg lock_2.tla
```

Use it to get a second opinion from another checker, or to carry on in TLA+
when a model needs something that Qedo does not have.

## What you get

| File | Holds |
| --- | --- |
| `lock.tla` | the model as a TLA+ module |
| `lock.cfg` | what TLC must check: every rule that has to hold |
| `lock_<rule>.cfg` | one for each `possible` rule and scenario |

A model with a sweep, such as `N in 1..3`, gives one module for each
combination: `lock_1.tla`, `lock_2.tla` and so on. Comments at the top say
which one it is.

A `possible` rule turns into an invariant that says it never happens. TLC has
to report that invariant as violated, and the run it prints shows how to get
there. For a `scenario … (impossible)`, TLC has to find nothing.

Here is a step of [`examples/lock.qed`](../examples/lock.qed) and what it
turns into:

```qedo
process:
    loop:
        when holder == none
        holder = me
        then critical
        holder = none
```

```text
Worker_start(self) ==
    /\ pc[self] = "start"
    /\ holder = none
    /\ holder' = self
    /\ pc' = [pc EXCEPT ![self] = "critical"]

Worker_critical(self) ==
    /\ pc[self] = "critical"
    /\ holder' = none
    /\ pc' = [pc EXCEPT ![self] = "start"]
```

## How things are written

| Qedo | TLA+ |
| --- | --- |
| variable of an actor | a function from its copies to values |
| copies of `actor A count N` | the numbers `1..N` |
| copies of `actor A in S` | the values of `S` |
| names of an enum | strings |
| message `Data(n: 1)` | the record `[type \|-> "Data", n \|-> 1]` |
| `none` | the model value `none` |
| list | a sequence, so the first place is 1 |
| channel | a sequence, or a bag with `reorder` |
| place in a `process` | the variable `pc` |
| fair and strongly fair steps | `WF` and `SF` in `Fairness` |
| `fair: Take or Give` | `WF_model(Take \/ Give)`, where `model` holds the variables without those of monitors, those that `ignore` names and the extra ones |
| `was`, `last step is`, patterns | extra variables that remember the last step |
| `enabled Client.start` | the condition `Can_Client_start(self)` |
| `enabled (Server sends 2)` | `Sends_Server_Poll(Fits)`, with a test for the message |
| leaving a type | `TypeOK`, or an `Assert` inside the step |
| `explore only where`, `ignore` | `CONSTRAINT`, `VIEW` |
| `int in a..b` | `IF … ELSE UNCHANGED vars`: a step that leaves the range leads nowhere |
| unfair steps | `FairStep` holds the others: a run may stop where none of them is possible |

In a rule such as `eventually C`, TLC gives a wrong answer if it sees that `C`
is the same in every state. The module has `C /\ vars = vars` there, unless `C`
plainly depends on a variable.

TLC counts more states than Qedo when a module has the extra variables, and
when Qedo treats copies of an actor as one (`symmetry auto`) or skips orders of
steps (`skip orders on`).

With a `VIEW`, TLC may miss a run that breaks a rule such as `eventually` or
`leads to`. The module says so where it matters: remove `VIEW` from the
configuration to be sure.

TLA+ has an `ENABLED` of its own, but it answers another question. For it a step
that leaves a type is possible, and one that an `Assert` stops is an error. A
step past the bound for `int` changes nothing in the module, so everything that
follows in it would not count. So each step that a rule asks about is written a
second time, as a condition on one state. `Was_Can_…` is the same for the state
before the last step, and `Next_Can_…` for the one after the step being taken.

## What is left out

TLA+ has no way to say `always possible`, `next` or `until`. The command names
these rules and leaves them out. It does the same with rules that use a name
from `last step is` outside of it, as in `last step is A receives Hi(n: k)
implies x == k`. A model with a step that has no translation is refused, with
the line (and the file, for a part of the model that comes from another one) or
the name of the variable. That happens for a variable whose type is a constant
set that mixes different kinds of values, as in `{0, true}`, and for a monitor
that changes a variable of a copy, which is an error in Qedo. It also happens
when a loop inside one step goes through a collection that changes and may hold
more than 32 values (which counts for ranges up to a `sum`, and for most
collections that a definition builds by using itself), when a step has too many
different paths, when a monitor makes a choice, or when a step of it asks what
is `enabled`. It also happens for a map with several names (unless the keys are
just these names, as in `{(a, b): 0 for a, b in S}`), for a map with lists as
keys, a map made from a list or a list made from pairs, for a change to `t[i]`
in a tuple with different types where `i` is no constant, and where values other
than numbers and names are put in order, as in `values(m)` for a map whose keys
are records or `choose` in a set of records, lists or sets, unless the set is
always the same and has at most 12 values. A definition that uses itself is
refused where the export cannot tell what kind of value it gives back, as in
`def f(x: 0..2) = {f(y) for y in s[x]}`, and so is a `fold` whose result is of a
new kind each time, as in `fold t from {} for x in s: {t}`. A definition that
uses itself is also refused where a step needs it for the state it leads to, or
a rule for the one before (`was`). TLA+ writes a copy of `actor A count N` like
a number and one of `actor A in S` like its element of `S`, so a model or rule
that depends on the difference is refused or left out as well. So is one that
mixes values of different kinds, by comparing a set with a list or keeping `{}`
in a list of maps, counting with a copy, or putting either where a number
belongs, or by using something else where only one kind fits, as in `keys(s)` of
a set, `rest(t)` of a tuple or `let (a, b) = l` for a list. Qedo reports most of
these as errors when it gets there.

Some differences remain, because TLC works in another way:

- A `fold` or `sum` over about 100 elements needs more memory for calls than
  Java gives by default, and so do shorter ones that use the results of each
  other, or a loop inside one step with more than about 20 rounds that build on
  each other. TLC then stops with a `StackOverflowError`. Start it with
  `java -Xss64m`.
- The rounds of a loop inside one step are written out one by one. With some
  hundred rounds that each have a `when`, the module takes megabytes, and TLC
  may need too long for it.
- TLC computes a value only when it needs it. Qedo reports that `let z = 3 / y`
  divides by zero even if nothing uses `z`, or if a later `when` stops the
  step. The same goes for a value that the step replaces later on, and for the
  other items in `[6 / y for y in l][0]`. TLC says nothing there.
- In `some i in S: 1 / i == 1`, Qedo ignores a value that goes wrong if another
  one decides the result, and so does `all`. TLC stops at the first that goes
  wrong.
- A record or message that is built but neither stored nor sent, as in
  `when m != Data(n: x + 1)`, may hold an `int` outside of `int in`. TLC goes
  on where Qedo ends the search.
- A step that goes wrong does not count for `enabled`, whatever it is that goes
  wrong. TLC stops with an error where a value of the step does not exist, as in
  `1 / x` or `first(l)`. Qedo reports that step as well, unless the search does
  not get to it: past `int in` or outside of `explore only where`. If TLC does
  not need the value, and it stands in a definition, in one branch of a value or
  behind `for`, `all` or `some`, TLC does not notice and takes the step for
  possible.
- With `ignore x`, a rule that needs `x` before the last step, as `was x` or
  `was enabled` do, makes TLC keep states apart that Qedo takes for one.
- TLC looks at the patterns of all rules in every step. If one goes wrong, as in
  `never ([3 / x == 1] then A)` where `x` is 0, it stops there. Qedo has no
  answer to that rule only.
- Where the search ends at a bound such as `int in`, Qedo does not follow the
  runs that leave the explored part, and says that its answer is incomplete.
  For TLC such a run stops there, so a rule like `eventually n == 5` fails.
- Qedo ends the search with an error where a definition calls itself several
  hundred times in a row. TLC goes on for longer.
- Inside a set or list, Qedo takes `{}` and an empty map such as
  `{k: 1 for k in K if false}` for two different values. For TLC they are equal.
- TLC has no numbers above 2,147,483,647 and stops with an error at one.
- TLC looks at `done when` in every state, Qedo only where no step is
  possible. A condition that has no value in some state stops TLC there.
- TLC reads only plain letters, so others in the message of an `assert` turn
  into `?`.

`max depth`, `max states` and `engine simulate` are options of TLC's command
line, so they are not in the files.

## How it is tested

[`export_check.py`](../crates/qedo-checker/tests/tlc/export_check.py) exports
a model, runs TLC and Qedo, and compares the verdict on every rule, deadlocks,
errors inside steps and the number of states. Continuous integration runs it on
the example models, and every night on 10,000 new random ones. It can also write
[random models](../crates/qedo-checker/tests/tlc/random_models.py) that mix
most of the language:

```sh
python3 crates/qedo-checker/tests/tlc/export_check.py tla2tools.jar target/release/qedo --random 1 1000
```
