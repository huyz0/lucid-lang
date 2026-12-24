-------------------- MODULE late_pick --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x, some_of
vars == <<x, some_of>>

TypeOK ==
    /\ x \in 0..2
    /\ some_of \in SUBSET (0..2)

Init ==
    /\ x = 0
    /\ some_of = {}

A ==
    /\ Assert((x + 3) \in 0..2, "x would leave its type")
    /\ \E k \in some_of:
         /\ x' = k
         /\ UNCHANGED some_of

Next ==
    \/ A

Spec == Init /\ [][Next]_vars
=========================================================

---- late_pick.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
