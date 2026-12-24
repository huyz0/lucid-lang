-------------------- MODULE limits --------------------
\* Limits
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES a, b
vars == <<a, b>>

TypeOK ==
    /\ a \in 0..3
    /\ b \in 0..3

Init ==
    /\ a \in 0..3
    /\ b = 0

Up ==
    /\ b < 3
    /\ b' = b + 1
    /\ UNCHANGED a

Next ==
    \/ Up

\* The run may stop here, so this is no deadlock.
Ended == b = 3
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* small
small == b <= 3
======================================================

---- limits.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT small
