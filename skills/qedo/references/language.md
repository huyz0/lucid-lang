# Qedo language reference

Everything a model can contain except properties ([properties.md](properties.md)), messages, faults and timers ([messaging.md](messaging.md)) and drawing rules ([views.md](views.md)). The model at the end uses most of it and passes `qedo check`.

## Files

One model per `.qed` file. 4-space indentation (tabs rejected), `#` comments. Top-level items in any order, and they may refer to each other: `model "Name"`, `const`, `type`, `var`, `def`, `action`, `actor`, `channel`, `monitor`, `expect`, `scenario`, `done when`, `fair`, `assume`, `use`, `refines`, `view`, `check`.

| Item | Read about it in |
| --- | --- |
| `const`, `type`, `var`, `def`, `assume`, `action`, `actor` | this page |
| `expect`, `scenario`, `monitor`, `done when`, `fair` | [properties.md](properties.md) |
| `channel` | [messaging.md](messaging.md) |
| `check` | [checking.md](checking.md#the-check-block) |
| `view` | [views.md](views.md) |
| `refines` | [Refinement](https://github.com/huyz0/qedo/blob/main/design/refinement.md) |
| `@location`, `@bind`, `@field` and other annotations | [Native annotations](https://github.com/huyz0/qedo/blob/main/design/native-annotations.md) |

## Types and values

| Type | Values | Notes |
| --- | --- | --- |
| `bool` | `true`, `false` | |
| `0..10`, `-5..5`, `0..N` | whole numbers in the range | bounds may use constants; prefer these to `int` |
| `int` | whole numbers | bounded by `check: int in a..b` (default in checking.md) |
| `type Colour = red \| green` | `red` | enum, nominal |
| `type Msg = Data(n: 0..3) \| Ping` | `Data(n: 2)`, `Ping` | union; a variant without fields has no `()` |
| `type Acct = { owner: Names, money: 0..9 }` | `Acct { owner: ana, money: 5 }` | record, structural; `r.money` |
| `type Small = 0..3` | those of the type | another name for a type |
| `(T, U)` | `(ana, 3)` | tuple; `t[0]`, `let (a, b) = t` |
| `set of T` | `{}`, `{1, 2}` | each value once, no order |
| `list of T max N` | `[]`, `[a, b]` | at most N long; `l[0]` is the first item |
| `map K to V` | `{a: 0, b: 3}`, `map k in K: e`, `{k: 0 for k in K}` | total: every key of K has a value |
| `T or none` | `none` or a T | optional |
| an actor name, `A` | `A[1]`, `Clerk[ana]`, `me` | a reference to one copy |

A long enum or union may go over several lines. Each line after the first starts with `|`:

```
type Msg = Request(from: Client)
    | Reply(n: 0..3)
    | Ping
```

`const Names = {ana, ben}` creates the names as new values. A `{}` literal is an empty set or map, from context. Recursive types are rejected.

## Variables, constants, initial states

| Form | Meaning |
| --- | --- |
| `const N = 3` | constant; may be swept in `check:` |
| `var x: 0..3 = 0` | one initial value (required) |
| `var x: Colour = any` | one initial state per value of the type (finite types only) |
| `var x: 0..3 = any of {1, 2}` | one initial state per listed value |
| `assume P` | drop initial states (and swept constants) where P is false |

## Operators, tightest first

1. `x.f`, `x[i]`, `f(x)`, `was x`
2. unary `-`
3. `*`, `/` (integer, truncating), `mod`; sets: `&` intersection
4. `+`, `-`; sets: `|` union, `-` difference; then `..`, so write `(1..3) - {2}`
5. `==`, `!=`, `<`, `<=`, `>`, `>=`, `in`, `not in`, `subset of`, `is at`, `is done` (no chaining)
6. `not`
7. `and`
8. `or`
9. `implies`
10. `a if cond else b`
11. temporal operators, only in `expect` ([properties.md](properties.md))

Quantifiers, which must be parenthesised inside a larger expression: `all x in S: P`, `some x in S: P`, `count x in S: P`, `sum x in S: e`. Several names take every combination: `all a, b in S: …`. A filter goes after `where`: `all a, b in S where a != b: …`. `for each` does the same for a whole property ([properties.md](properties.md)).

`choose x in S: P` is the first value that fits, in the order of the values, and an error if none does: `choose n in Nodes: n not in taken`. It always gives the same answer; `pick` tries them all.

`fold t from e for x in S: b` goes through S in order and gives `t` the value of `b` each time: `fold t from 1 for i in 1..n: t * i` is a factorial. It takes several names and `where` too. Both need parentheses inside a larger expression.

Comprehensions look like Python: `{f(x) for x in S if P}`, `[x * 2 for x in l]`, `{k: 0 for k in Names}`. With several names they also take every combination, so `for a, b in S` does not take a pair apart as in Python.

## Built-ins

| Function | Result |
| --- | --- |
| `len(c)` | size of a set, list or map |
| `min(a, b)`, `max(a, b)`, `min(S)`, `max(S)` | smallest, largest |
| `abs(x)` | absolute value |
| `first(l)`, `last(l)` | first or last list item; smallest or largest set element (error if empty) |
| `rest(l)` | list without its first item |
| `append(l, x)` | list with x added (error past `max`) |
| `with(s, x)`, `without(s, x)` | set with x added or removed |
| `keys(m)`, `values(m)` | set of keys; list of values in key order |
| `range(a, b)` | list `[a, …, b-1]` (half-open) |
| `powerset(S)` | set of all subsets |
| `closure(R)`, `reachable(R, a, b)` | transitive closure of a relation `set of (T, T)`; can b be reached from a |

## Statements (in an action, handler or process step)

| Statement | Meaning |
| --- | --- |
| `x = e`, `x += e`, `x -= e`, `m[k] = e`, `r.f = e`, `A[1].x = e` | assignment |
| `let x = e`, `let (a, b) = t` | local name for the rest of the step |
| `when c` | guard: if false, this branch is not a step (in a process: wait). Only before changes |
| `pick v from S` | branch on every value of S (no step if S is empty). `pick v from S weighted {a: 9, b: 1}` makes `engine simulate` take `a` nine times as often as `b`; every other check treats it as plain `pick`. Weights are whole numbers from 1 that do not depend on the state, and a value without one counts as 1 |
| `if c:` / `elif c:` / `else:` | branching |
| `match e:` then `case red:`, `case Data(n: k):`, `case _:` | match on enum or union; a plain name in a pattern binds |
| `for x in S:` | loop over a finite set or list; `for a, b in S:` takes each pair in S apart |
| `loop:` | repeat forever (processes only); each pass ends a step, as if the body ended with `then` where it does not |
| `then`, `then label`, `then label (progress)` | end the step (processes only) |
| `stop` | end the process |
| `fail "msg"` | reaching this is a violation |
| `assert P, "msg"` | violation if P is false |
| `send`, `broadcast`, `receive`, `spawn`, `start t for k` | messaging.md, and pools under [Actors](#actors) |

A body of one statement may stay on the line: `if x == 3: x = 0`. This works after `if`, `elif`, `else`, `case`, `for` and `loop`.

Statements run in order; each sees earlier assignments of the same step. Runtime errors (leaving a range, bad index, `first` of an empty list, division by zero, overflowing a list `max`, `fail`, a false `assert`) end the run with a counterexample under "no runtime errors". In `some` and `all`, an error for one value does not count if another value decides the result.

## Actions

`action Name:` is one atomic step. `action Earn(who: Names):` is shorthand for `pick who from Names` at the top. Options after the header: `(unfair)`, `(strongly fair)`, `(progress)`; several are comma-separated.

## Actors

| Form | Copies | Refer to it |
| --- | --- | --- |
| `actor Server:` | one | `Server`, `Server.x` |
| `actor P count N:` | `P[1]` … `P[N]` | `P[i].x`; `me.id` is 1..N |
| `actor Clerk in Names:` | one per name | `Clerk[ana]`; `me.id` is the name |
| `actor Worker pool N:` | up to N, start not alive | `spawn Worker(task: 3)` brings one alive with those variable values; disabled when the pool is full |

Inside an actor: `var` (one per copy), `def`, `action`, one `process`, message handlers, `timer`, `ignore Msg`. `me` is the copy taking the step; a bare name means this copy's variable before a global one. All copies of all actors interleave.

A pool copy returns to the pool when its process ends or runs `stop`. A copy that is not alive counts as `is done`, so count real work with a variable.

## Processes

```
process:                 # options: (unfair), (strongly fair)
    a = x                # first step, named `start`
    then read            # ends the step; the next is `read`
    when ready           # at a step's start: wait until true
    b = y
```

- `P[1] is at read` and `P[1] is done` are readable anywhere. Unlabelled steps are named by line (`line 12`).
- `if`, `match` and `for` may contain `then`; `for` with a `then` inside unrolls.
- `let`/`pick` values do not survive a `then` (error: "`k` was set in an earlier step").
- `then a` names the step that follows. Where different names lead to the same step, as when both branches of an `if` end with one, the process is at the name that it came by.
- An actor may have a process, actions and handlers together; only one process.

## Helpers

`def total = a + b`, `def free(f: 1..N) = holder[f] == none`. Pure expressions. A `def` inside an actor may read the copy's variables and `me`, and is used only inside that actor.

## Modules

```
use "lock.qed" as Lock with N = 3, Owner = Client   # path relative to this file
use "lock.qed" as Other
actor Server count 2 is Other.Owner                 # gets its variables and steps

when Lock.free                                      # every name of a module has a prefix
Lock.held = me
```

- A module is an ordinary model file. All it declares joins the model as `Lock.name`, including its actions and actors, which take steps, and its `fair` lines. Its `expect` rules are checked too, as `name (Lock)`. Its `possible` rules, scenarios, `done when`, `check` and `view` are left out.
- `with` gives a constant a value, a type another type or a range, and a variable, channel or actor one of this model. An actor given this way replaces the module's actor and its steps.
- `actor A is Lock.Owner` takes the place of the module's actor and keeps its variables, steps and handlers. It has as many copies unless it says otherwise.
- Always write `as`. Patterns work too: `use "patterns/lock" as Lock`.

`use "library/quorums" as Q with Nodes = Server` gives you definitions that many models need. `qedo library` lists the parts, and `qedo library graphs` prints one:

| Part | Constants | Definitions |
| --- | --- | --- |
| `library/quorums` | `Nodes` | `is_majority(group)`, `majorities`, `all_meet(groups)` |
| `library/clocks` | `Procs`, `Max` | `after(mine, received)` for one number; `zero`, `tick(c, p)`, `merge(a, b)`, `at_most(a, b)`, `before(a, b)`, `concurrent(a, b)` for the type `Clock`, with a number for each process |
| `library/graphs` | `Nodes` | `targets(edges, n)`, `sources(edges, n)`, `both_ways(edges)`, `within(edges, n, steps)`, `all_from(edges, n)`, `distance(edges, a, b)`, `has_cycle(edges)`, `connected(edges)`, `is_tree(edges, root)` |

## Reserved words

These words cannot be names, except for fields (`Request(from: c)` is fine):

```
action actor all always and any as assert assume broadcast case channel check
conserved const def elif else enabled eventually expect fail false for from if
implies in is let list loop map match mod model monitor never none not of on or
pick possible process receive scenario send set some spawn stop then true type
until use var view was when where
```

Words such as `count`, `max`, `next`, `start`, `timer` and `group` have a meaning in some places only, and can be names. In a file with a `def next(…)`, `next(x)` calls it and `next (x == 1)`, with a space, is about the next step.

## Not supported yet

The specification describes more than the checker can run. The checker gives an error for `sync` channels, `defer`, `urgent`, `state` blocks and `pause when`. `memory approximate` and every `strategy` but `random` only add a note.

## Example

```qedo
model "Language tour"

const N = 2
const Names = {ana, ben}                 # a set of new names (an enum)
type Colour = red | green
type Job = Small | Big(size: 1..3)       # union: variants may have fields
type Account = { owner: Names, money: 0..3 }

var colour: Colour = any                 # one initial state per value
var k: 0..3 = any of {1, 2}
var acct: Account = Account { owner: ana, money: 0 }
var seen: set of Names = {}
var log: list of 0..3 max 2 = []
var score: map Names to 0..2 = {ana: 0, ben: 0}
var pair: (0..3, bool) = (0, false)
var job: Job or none = none
var finished: 0..3 = 0
var edges: set of (Names, Names) = {(ana, ben)}

assume k != 2 or colour == red           # drops some initial states

def total = sum n in Names: score[n]
def rich(n: Names) = score[n] == 2

action Earn(who: Names):                 # a parameter = pick over its type
    when not rich(who)
    score[who] += 1
    seen = with(seen, who)

action Spend:
    pick who from {n for n in Names if score[n] > 0}
    let (x, flag) = pair
    score[who] -= 1
    pair = (min(x + 1, 3), not flag)
    if len(log) < 2:
        log = append(log, x)
    else:
        log = rest(log)

action Assign:
    when job == none
    pick s from 1..3
    job = Big(size: s) if s > 1 else Small

action Work:
    when job != none
    match job:
        case Big(size: s):
            acct.money = (acct.money + s) mod 4
            job = none
        case Small:
            job = none
        case _:
            fail "no job"

actor Clerk in Names:                    # copies Clerk[ana], Clerk[ben]
    var served: 0..2 = 0
    def busy = served == 2
    action Serve:
        when not busy and me in seen
        served += 1

actor Helper pool 1:                     # starts not alive
    var task: 0..3 = 0
    process:
        assert task > 0, "spawned with a task"
        then finish
        finished += 1
        stop                             # back to the pool (so does reaching the end)

action Hire:
    when (all h in Helper: h is done) and k > 0
    spawn Helper(task: k)
    k = 0

expect "totals add up": always total == score[ana] + score[ben]
expect "clerks serve visitors": always (all c in Clerk: c.served > 0 implies c.id in seen)
expect "names stay known": always (all e in edges: reachable(edges, e[0], e[1]))
expect "both can get rich": possible (all n in Names: rich(n))
expect "a helper finishes": possible finished == 1

check:
    deadlock off
```
