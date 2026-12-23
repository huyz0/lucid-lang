-------------------- MODULE skipping_orders --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES a, b
vars == <<a, b>>

TypeOK ==
    /\ a \in 0..3
    /\ b \in 0..3

Init ==
    /\ a = 0
    /\ b = 0

A ==
    /\ a < 3
    /\ a' = a + 1
    /\ UNCHANGED b

B ==
    /\ b < 3
    /\ b' = b + 1
    /\ UNCHANGED a

Next ==
    \/ A
    \/ B

Spec == Init /\ [][Next]_vars

\* e
\* Possible if TLC finds this violated.
e == TypeOK => ~(a = 3)
===============================================================

---- skipping_orders.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK

---- skipping_orders_e.cfg: e
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT e
