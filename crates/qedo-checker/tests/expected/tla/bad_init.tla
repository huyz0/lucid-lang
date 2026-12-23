-------------------- MODULE bad_init --------------------
\* Bad initial value
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x
vars == <<x>>

TypeOK ==
    /\ x \in 0..3

Init ==
    /\ x = 5

Next ==
    FALSE

Spec == Init /\ [][Next]_vars
========================================================

---- bad_init.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
