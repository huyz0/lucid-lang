-------------------- MODULE unreachable --------------------
\* Unreachable
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x
vars == <<x>>

TypeOK ==
    /\ x \in 0..2

Init ==
    /\ x = 0

Up ==
    /\ x < 1
    /\ x' = x + 1

Next ==
    \/ Up

\* The run may stop here, so this is no deadlock.
Ended == x = 1
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* two is possible
\* Possible if TLC finds this violated.
two_is_possible == TypeOK => ~(x = 2)
===========================================================

---- unreachable.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- unreachable_two_is_possible.cfg: two is possible
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT two_is_possible
