-------------------- MODULE enabled_init --------------------
\* Too early
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x, early
vars == <<x, early>>

Can_Go ==
    TRUE
ready == Can_Go

TypeOK ==
    /\ x \in 0..1
    /\ early \in BOOLEAN

Init ==
    /\ x = 0
    /\ early = ready

Go ==
    /\ x' = 1
    /\ UNCHANGED early

Next ==
    \/ Go

Spec == Init /\ [][Next]_vars
============================================================

---- enabled_init.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
