-------------------- MODULE possible_end --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x
vars == <<x>>

TypeOK ==
    /\ x \in 0..3

Init ==
    /\ x = 0

A ==
    /\ x = 0
    /\ x' = 1

B ==
    /\ x = 0
    /\ x' = 2

C ==
    /\ x = 2
    /\ x' = 3

Next ==
    \/ A
    \/ B
    \/ C

Spec == Init /\ [][Next]_vars

\* goal
\* Possible if TLC finds this violated.
goal == TypeOK => ~(x = 3)
============================================================

---- possible_end.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- possible_end_goal.cfg: goal
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT goal
