-------------------- MODULE int_left_error --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES y, x
vars == <<y, x>>

TypeOK ==
    /\ y \in Int
    /\ x \in 0..2

Init ==
    /\ y = 0
    /\ x = 0

A ==
    /\ Assert((x + 3) \in 0..2, "x would leave its type")
    /\ Assert(9 \in Int, "y would leave its type")
    /\ IF 9 \in 0..3
       THEN /\ y' = 0
            /\ x' = x + 3
       ELSE UNCHANGED vars

Next ==
    \/ A

Spec == Init /\ [][Next]_vars
==============================================================

---- int_left_error.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
