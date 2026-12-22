-------------------- MODULE deadlock --------------------
\* Deadlock
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x, y
vars == <<x, y>>

TypeOK ==
    /\ x \in 0..2
    /\ y \in 0..2

Init ==
    /\ x = 0
    /\ y = 0

IncX ==
    /\ x < 2
    /\ x' = x + 1
    /\ UNCHANGED y

IncY ==
    /\ x = 1 /\ y < 2
    /\ y' = y + 1
    /\ UNCHANGED x

Next ==
    \/ IncX
    \/ IncY

\* The run may stop here, so this is no deadlock.
Ended == y = 2
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars
========================================================

---- deadlock.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
