-------------------- MODULE int_bounds --------------------
\* Int bounds
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x, y
vars == <<x, y>>

TypeOK ==
    /\ x \in Int
    /\ y \in Int

Init ==
    /\ x = -2
    /\ y = 2

Down ==
    /\ x > -3
    /\ IF (x - 1) \in -3..3
       THEN /\ x' = x - 1
            /\ UNCHANGED y
       ELSE UNCHANGED vars

Up ==
    /\ y < 3
    /\ IF (y + 1) \in -3..3
       THEN /\ y' = y + 1
            /\ UNCHANGED x
       ELSE UNCHANGED vars

Next ==
    \/ Down
    \/ Up

\* The run may stop here, so this is no deadlock.
Ended == x = -3 /\ y = 3
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* both ends
\* Possible if TLC finds this violated.
both_ends == TypeOK => ~(x = -3 /\ y = 3)
==========================================================

---- int_bounds.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- int_bounds_both_ends.cfg: both ends
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT both_ends
