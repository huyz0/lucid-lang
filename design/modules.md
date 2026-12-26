# Modules

A module is a model file that another model uses. `use` puts everything that
the file declares into your model, with a name in front:

```text
use "lock.qed" as Alice with Owner = Transfer
use "lock.qed" as Bob with Owner = Transfer
```

[`lock.qed`](../examples/modules/lock.qed) declares `held` and `free`. The
model now has two separate locks, with `Alice.held` and `Alice.free` for the
one, and `Bob.held` and `Bob.free` for the other.
[`transfer.qed`](../examples/modules/transfer.qed) uses them to protect two
accounts:

```text
$ qedo check transfer.qed
  ✓ "no money is lost" holds
  ✓ "both transfers finish" holds
  ✓ "nobody takes it from its owner (Alice)" holds
  ✓ "nobody takes it from its owner (Bob)" holds
```

The path is relative to the file that has the `use`, and a module can use other
modules. A path like `patterns/lock` names a [built-in model](patterns.md), and one like `library/quorums`
a part of the [library](library.md).
There is no difference between a module and a model, so check each module alone
first.

## What becomes part of your model

| In the module | In your model |
|---|---|
| `const`, `type`, `var`, `def`, `channel` | The same, under the new name |
| `action`, `actor` | They take steps in your model too |
| `expect`, `monitor` | They must hold in your model too, with the module's name in parentheses |
| `fair:` | Promises the same in your model |
| `assume` | Limits your model too |
| `expect … possible`, `scenario`, `done when`, `check`, `view` | Left out, since they are about the module alone |

Your model can read and change a variable of a module. That can break a rule
that holds in the module alone, so its rules are checked again.

## What you can give a module

`with` replaces a declaration of the module:

```text
use "queue.qed" as Jobs with Size = N + 1, Item = 1..3, waiting = backlog
```

- A constant gets any constant expression.
- A type gets the name of a type, or a range.
- A variable, channel or actor gets the name of one in your model. The module
  then uses yours. In the bank above, both locks have transfers as owners, and
  the steps of `Owner` in `lock.qed` are left out.

## Taking the place of an actor

With `is`, an actor of your model gets the variables, steps and message
handlers of an actor in the module, and takes its place:

```text
use "lock.qed" as Lock

actor Client count 3 is Lock.Owner:
    var visits: 0..2 = 0
```

Each `Client` now takes and releases the lock as `Owner` does, and the module's
`held` holds a `Client`. Without `count`, `in` or `pool`, the actor has as many
copies as the one in the module. Only one actor can take each place.

The two actors become one, so they cannot both declare the same variable,
definition, action or step. Your actor also cannot use a name of your model that
the other one declares for itself. Qedo reports both, since one of the two would
silently get a new meaning. The same goes for an `ignore` when the two receive
from different channels.

## Mistakes in a module

A problem in a module is shown where your model names it, with its own file and
line:

```text
error: lock.qed, line 5: `Lock.helt` is not defined
 --> 3:5
  |
3 | use "lock.qed" as Lock
  |     ^^^^^^^^^^
```

If a name that you give is also a variable of an actor in the module, Qedo asks
for another name instead of guessing which one is meant.

A definition of yours cannot replace a built-in function in a module. If a module
calls `min` and your model declares its own `min`, Qedo asks for another name.

## Limits

- The simpler model of [`refines`](refinement.md) cannot have a `use`.
- A module can have a `refines` itself. It is checked as if the whole model said
  it, with `with` and `is` as meanings: `with held = taken` is `held means
  taken`. So another range for a type can break it, and what `refines` does not
  support there is refused.
- `qedo prove`, which compares a model with code, refuses a model with modules.
- `qedo bind` and `qedo instrument` need the variables in the main model. Give
  them to the module using `with`.

## How it works

`qedo_core::modules` replaces each `use` by the declarations before anything
else sees the model. The checker and `qedo induct` need no special case. The
tests check that each model in this repository has the same states, steps and
results when another file uses it.
