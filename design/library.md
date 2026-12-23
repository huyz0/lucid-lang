# Library

Some definitions are the same in many models. Qedo has them built in, as
[modules](modules.md):

```text
use "library/quorums" as Q with Nodes = Server

actor Server count 5:
    var voted: bool = false

def elected = Q.is_majority({s for s in Server if s.voted})
```

`with` says what the constants of the module are in your model. `qedo library`
lists the parts, and `qedo library quorums` prints one.

## Quorums

`Nodes` is the set of nodes.

| Definition | Meaning |
|---|---|
| `is_majority(group)` | More than half of the nodes are in the group |
| `majorities` | All such groups |
| `all_meet(groups)` | Any two of the groups share a node |

Any two majorities share a node. For a protocol with other groups, check
`all_meet` of those. `majorities` looks at every group, so it takes at most 16
nodes.

## Clocks

For a clock that is one number (a Lamport clock), `after(mine, received)` is
the number that comes after both.

For a clock with a number for each process (a vector clock), `Procs` is the set
of processes, `Max` the largest number, and `Clock` the type:

| Definition | Meaning |
|---|---|
| `zero` | The clock at the start |
| `tick(c, p)` | `c` after a step of `p` |
| `merge(a, b)` | What is known after hearing of both |
| `at_most(a, b)` | Everything that `a` knows, `b` knows too |
| `before(a, b)` | `a` happened before `b` |
| `concurrent(a, b)` | Neither happened before the other |

## Graphs

`Nodes` is the set of nodes, and a graph is a set of pairs, `(from, to)`:

```text
use "library/graphs" as G with Nodes = 1..4

var waits_for: set of (1..4, 1..4) = {}
expect "no deadlock": always not G.has_cycle(waits_for)
```

| Definition | Meaning |
|---|---|
| `targets(edges, n)`, `sources(edges, n)` | The nodes one edge after `n`, or before it |
| `both_ways(edges)` | The graph with each edge in both directions |
| `within(edges, n, steps)` | The nodes that at most `steps` edges lead to, with `n` |
| `all_from(edges, n)` | The nodes that any path leads to, with `n` |
| `distance(edges, a, b)` | The fewest edges from `a` to `b`, or `none` |
| `has_cycle(edges)` | Some node has a path back to itself |
| `connected(edges)` | There is a path between any two nodes, if edges work both ways |
| `is_tree(edges, root)` | Every node has exactly one path from the root |
