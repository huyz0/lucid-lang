-------------------- MODULE goal_case --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x
vars == <<x>>

TypeOK ==
    /\ x \in 0..2

Init ==
    /\ x = 0

A ==
    /\ x' = (x + 1) % 3

Next ==
    \/ A

Spec == Init /\ [][Next]_vars

\* Full
\* Possible if TLC finds this violated.
Full == TypeOK => ~(x = 2)

\* full
\* Possible if TLC finds this violated.
full_2 == TypeOK => ~(x = 1)

\* FULL
FULL_3 == x <= 2
=========================================================

---- goal_case.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT FULL_3

---- goal_case_Full.cfg: Full
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT Full

---- goal_case_full_2.cfg: full
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT full_2
