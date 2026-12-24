-------------------- MODULE recursive_walk --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES next, n
vars == <<next, n>>

RECURSIVE walk(_, _)
RECURSIVE chain(_)
walk(k, x) == IF k = 0 THEN x ELSE walk(k - 1, next[x])
chain(x) == IF next[x] = x THEN <<x>> ELSE <<x>> \o chain(next[x])

TypeOK ==
    /\ next \in [{"a", "b", "c", "d"} -> {"a", "b", "c", "d"}]
    /\ n \in 0..3

Init ==
    /\ next = ("d" :> "d") @@ ("c" :> "d") @@ ("b" :> "c") @@ ("a" :> "b")
    /\ n = 0

Cut ==
    /\ \E x \in {"a", "b", "c", "d"}:
         /\ next' = [next EXCEPT ![x] = x]
         /\ UNCHANGED n

Next ==
    \/ Cut

Spec == Init /\ [][Next]_vars

\* p
\* Possible if TLC finds this violated.
p == TypeOK => ~(walk(3, "a") = "a")

\* q
q == Len(chain("a")) \in 1..4

\* r
r == chain("a")[1] = "a" /\ chain("a")[Len(chain("a"))] = walk(3, "a")
==============================================================

---- recursive_walk.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT q
INVARIANT r

---- recursive_walk_p.cfg: p
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT p
