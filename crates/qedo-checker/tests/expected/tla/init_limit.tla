-------------------- MODULE init_limit --------------------
\* Too many initial states
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES a
vars == <<a>>

TypeOK ==
    /\ a \in 0..3

Init ==
    /\ a \in 0..3

Next ==
    FALSE

Spec == Init /\ [][Next]_vars
==========================================================

---- init_limit.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
