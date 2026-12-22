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
    /\ x' = x - 1
    /\ UNCHANGED y

Up ==
    /\ y < 3
    /\ y' = y + 1
    /\ UNCHANGED x

Next ==
    \/ Down
    \/ Up

\* The run may stop here, so this is no deadlock.
Ended == x = -3 /\ y = 3
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* `int` is only explored from -3 to 3.
InBounds ==
    /\ x \in -3..3
    /\ y \in -3..3
IntBound == InBounds'

\* both ends
\* Possible if TLC finds this violated.
both_ends == InBounds => ~(x = -3 /\ y = 3)
==========================================================

---- int_bounds.cfg
SPECIFICATION Spec
CONSTANT none = none
ACTION_CONSTRAINT IntBound
INVARIANT TypeOK

---- int_bounds_both_ends.cfg: both ends
SPECIFICATION Spec
CONSTANT none = none
ACTION_CONSTRAINT IntBound
INVARIANT both_ends
