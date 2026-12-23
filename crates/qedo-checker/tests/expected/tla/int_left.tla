-------------------- MODULE int_left --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES y, x
vars == <<y, x>>

TypeOK ==
    /\ y \in Int
    /\ x \in 0..1

Init ==
    /\ y = 0
    /\ x = 0

A ==
    /\ IF (y + 9) \in 0..3
       THEN /\ y' = 0
            /\ x' = 1
       ELSE UNCHANGED vars

Next ==
    \/ A

Spec == Init /\ [][Next]_vars

\* x
x_2 == ~(x = 1)
========================================================

---- int_left.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT x_2
