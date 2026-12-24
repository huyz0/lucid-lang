-------------------- MODULE init_at_limit --------------------
\* Initial states at the limit
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES a
vars == <<a>>

TypeOK ==
    /\ a \in 0..1

Init ==
    /\ a \in 0..1

Next ==
    FALSE

Spec == Init /\ [][Next]_vars
=============================================================

---- init_at_limit.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
