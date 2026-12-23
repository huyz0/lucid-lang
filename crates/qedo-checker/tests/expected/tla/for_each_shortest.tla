-------------------- MODULE for_each_shortest --------------------
\* Shortest instance
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x
vars == <<x>>

TypeOK ==
    /\ x \in 0..3

Init ==
    /\ x = 0

Up ==
    /\ x < 3
    /\ x' = x + 1

Next ==
    \/ Up

\* The run may stop here, so this is no deadlock.
Ended == x = 3
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* below
below ==
    /\ x < 2
    /\ x < 3

\* a later failure wins
a_later_failure_wins ==
    /\ x + 0 < 4
    /\ x + 3 < 4

\* a later, shorter failure wins
a_later_shorter_failure_wins ==
    /\ x + 1 < 4
    /\ x + 2 < 4
=================================================================

---- for_each_shortest.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT below
INVARIANT a_later_failure_wins
INVARIANT a_later_shorter_failure_wins
