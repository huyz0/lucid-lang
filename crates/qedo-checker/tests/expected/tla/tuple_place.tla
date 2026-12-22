-------------------- MODULE tuple_place --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES p, i
vars == <<p, i>>

TypeOK ==
    /\ p \in (0..1) \X (0..1)
    /\ i \in 0..2

Init ==
    /\ p = <<0, 0>>
    /\ i = 0

A ==
    /\ Assert(i + 1 \in DOMAIN p, "p has no such place")
    /\ p' = [p EXCEPT ![i + 1] = 1]
    /\ i' = (i + 1) % 3

Next ==
    \/ A

Spec == Init /\ [][Next]_vars
===========================================================

---- tuple_place.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
