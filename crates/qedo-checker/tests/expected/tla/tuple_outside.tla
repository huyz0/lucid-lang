-------------------- MODULE tuple_outside --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES pair, x
vars == <<pair, x>>

TypeOK ==
    /\ pair \in (0..1) \X (0..1)
    /\ x \in 0..2

Init ==
    /\ pair = <<0, 0>>
    /\ x = 0

Up ==
    /\ x < 2
    /\ Assert(((x + 1) - 1) + 1 \in DOMAIN pair, "pair has no such place")
    /\ pair' = [pair EXCEPT ![((x + 1) - 1) + 1] = 1]
    /\ x' = x + 1

Past ==
    /\ x = 2
    /\ Assert(3 \in DOMAIN pair, "pair has no such place")
    /\ pair' = [pair EXCEPT ![3] = 1]
    /\ UNCHANGED x

Next ==
    \/ Up
    \/ Past

Spec == Init /\ [][Next]_vars
=============================================================

---- tuple_outside.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
