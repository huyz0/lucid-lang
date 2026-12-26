# Qedo properties

Every property is `expect "unique name": formula`. The checker also always checks "no runtime errors" and "no deadlock". The model at the end uses most forms and passes.

## Safety (invariants and steps)

| Form | Passes when |
| --- | --- |
| `always P` | P holds in every reachable state |
| `never P` | `always not P` |
| `always (x <= was x)` | `was x` is x before the latest step (equals x in an initial state): step rules |
| `always (last step is Pass implies …)` | `last step is E`: the step that produced this state was event E |
| `always (enabled A implies …)` | `enabled A`: a step A can happen in this state, such as `enabled Client[1].start` or `enabled (Server sends _)`. Only in properties and the definitions they use |
| `P` alone | P holds in every initial state. It says nothing about later states, so you probably want `always P` |
| `conserved e` | no step changes the value of e (sums of resources, tokens) |

## Reachability

| Form | Passes when |
| --- | --- |
| `possible P` | some reachable state has P; the witness run is printed. Top level of `expect` only. Add one for each goal so passes are not vacuous |
| `always possible P` | from every reachable state, P can still be reached ("can always recover"). A failure shows a path to a state with no way back |

## Temporal (liveness), over fair runs

| Qedo | Meaning | TLA+ |
| --- | --- | --- |
| `eventually P` | every run reaches P | `<>P` |
| `always eventually P` | P again and again | `[]<>P` |
| `eventually always P` | P forever from some point | `<>[]P` |
| `P leads to Q` | whenever P, then Q now or later | `P ~> Q` |
| `P until Q` | P holds until Q, and Q happens | `P U Q` |
| `next P` | P after the next step | `X P` |
| `for each x in S: F` | F for every x; `for each p, q in A where p != q: F` | `\A` |

Operators nest freely: `always (P implies eventually Q)`. A failure is a lasso: a path, then a loop marked "repeats forever". A run that ends, because no step is possible or no possible step is fair, repeats its last state forever. After `for each …:` the formula may continue on the next line, indented.

## Fairness (what liveness assumes)

- Default: every fairness unit is weakly fair: if it stays enabled, it eventually steps. A unit is one action of one copy, one process of one copy, or one message handler of one copy. Parameters and `pick` values are not units.
- `(unfair)` on an action or process: it may never run (use for the environment: users, arrivals, timeouts you do not want to rely on). Where only unfair steps are possible, a run may stay in that state forever, shown as "nothing more happens". This is not a deadlock.
- `(strongly fair)`: if it is enabled again and again, it eventually runs. Needed when a competitor can keep disabling it (a lock taken by others).
- `fair: Take or Give`, on a line of its own at the top level: some step of these actions that changes the state happens if one stays possible (TLA+'s `WF_vars(Take \/ Give)`). `strongly fair: …` for `SF`. `fair for each p in Phil: p.Take or p.Give` is one promise per copy, `fair: Phil.Take` one for all copies together. The line must name the actor: `Phil.Take`, `Phil[1].Take`, or `p.Take` with `for each p in Phil` (add `where p in hungry` for some of them). It replaces the promise that the action has by itself, so no `(unfair)` or `(strongly fair)` at the action. Actions only: not processes, handlers or actors that `may pause`. Use it when a step may change nothing, as `box = box | {toy}`: the default promise is kept by repeating that step.
- If a liveness property fails, lines below the lasso name the units that are possible in the loop but never run, and why nothing forces them: ``Bake could happen while this repeats, but it is `(unfair)`, so nothing forces it``. Check whether the right unit is fair.
- If a liveness property holds only thanks to fairness, a line below it names a minimal set of assumptions: `relies on fairness: Take happens some day if it is possible again and again, and Bake happens some day if it stays possible` (strong, then weak). A [`fair` line](#fairness-what-liveness-assumes) is named with its place, as `a change by Take or Give (line 12)`. Ask whether each one is true in reality, and tell the user. It never names that time passes or that an actor ignores a message, even if needed. No line: nothing with a name is needed, the check was incomplete, something hit a runtime error, `check:` has an `ignore`, or finding out would take too long (a large model, many units or many such rules, more than 500 temporal rules counting each `for each` value, or one condition that mixes `was` or `last step is` with `enabled`, `fold`, `powerset`, deeply nested `def`s, many values, or a quantifier over a set other than a constant one such as `1..N`). So a missing line does not prove that no fairness is needed. In JSON it is `relies` in the result.

## Livelock

Mark useful work `(progress)` on an action, or `then label (progress)` on a process step. The checker adds "progress: no cycle without a progress step", failing on a fair cycle that never makes progress. A run where nothing more happens is not a livelock, so it counts as progress.

## Deadlock and termination

A state with no possible step fails "no deadlock" unless every process is done or `done when P` holds (top level, e.g. `done when Sender.next == 3`). `check:` with `deadlock off` disables it. A FIFO channel whose head message no handler accepts is a common cause (messaging.md). Below the run, a line for each action, handler and process says where it stops and which values it looks at, with the step that set them: ``Phil[1] at take_second waits for `free(right(me))` (line 12), but holder[2] = Phil[2] since step 2 (Phil[2])``. It does not say that the step is possible once that value changes. A last line `In a circle, each waits on something about the next: …` names copies whose lines are all about the next copy; without it, there can still be a circle.

## Event patterns

Events: an action (`Pass`, `ATM[1].Pay`, `a.Pay` for a quantified copy), a process step (`Transfer[2].write`), a message (`Client[1] sends Request`, `Server receives Request(from: c)`), or a condition in brackets (`[x == 0]`).

| Pattern | Matches |
| --- | --- |
| `A then B` | A, later B (anything in between) |
| `A then immediately B` | B is the very next step |
| `A then, without C, B` | no C in between |

An event names an action without its parameters: write `Pay`, not `Pay(n: 2)`. To ask about a value, add a condition in brackets.

The events of a pattern happen in different steps, so a name in one event, as `k` in `A receives Hi(n: k)`, has no value in the next. To ask for the same value twice, write a rule for each one: `for each k in 0..3: never (A receives Hi(n: k) then A receives Hi(n: k))`. Where a message carries a copy of an actor, go through the copies: `for each p in A: never (A receives Hi(from: p))`.

`expect "…": never (pattern)` fails if some run contains it. Scenarios are tests:

- `scenario "name": pattern` passes if some run contains it and prints that run.
- `scenario "name" (impossible): pattern` passes if no run contains it.

## Monitors

A monitor watches events, keeps its own variables, never changes the model:

```
monitor "every request is answered":
    var open: set of Client = {}
    on Server receives Request(from: c):    # runs in the same step as the event
        open = open | {c}
    on Client[c] receives Reply:            # c is bound to the copy's id
        open = open - {Client[c]}
    on [x == 2 and was x == 1]:             # a condition; runs at most once a step
        open = {}
    assert len(open) <= 1, "too many open"  # safety, checked in every state
    pending when open != {}                 # liveness: must not stay true forever
```

Results appear as "NAME: message" for an assert and "NAME (not pending forever)" for `pending when`.

## Vacuity

A note says when `A leads to B` or `always (A implies B)` holds only because A is never true, or when a `for each` has no values. The note only looks at those two forms (not inside `all x in S: …`, nor at conditions that use `was` or `last step is`), so still add a `possible` property for each goal.

## Example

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
