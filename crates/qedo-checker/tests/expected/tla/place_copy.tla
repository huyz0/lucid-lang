-------------------- MODULE place_copy --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

P == 1..2

VARIABLES l, x
vars == <<l, x>>

TypeOK ==
    /\ Len(l) <= 1 /\ l \in Seq(P)
    /\ x \in [P -> 0..1]

Init ==
    /\ l = <<>>
    /\ x = [self \in P |-> 0]

A ==
    /\ l' = (IF l = <<>> THEN <<1>> ELSE <<>>)
    /\ UNCHANGED x

B ==
    /\ x' = (IF 1 <= Len(l) THEN [x EXCEPT ![l[1]] = 1 - x[l[1]]] ELSE x)
    /\ UNCHANGED l

C ==
    /\ (l # <<>> => Assert(1 \in DOMAIN l, "l has no such place"))
    /\ l' = (IF l # <<>> THEN [l EXCEPT ![1] = 2] ELSE l)
    /\ UNCHANGED x

Next ==
    \/ A
    \/ B
    \/ C

Spec == Init /\ [][Next]_vars
==========================================================

---- place_copy.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
