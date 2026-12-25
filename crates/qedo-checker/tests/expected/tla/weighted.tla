-------------------- MODULE weighted --------------------
\* Weighted choices
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES n, rested
vars == <<n, rested>>

TypeOK ==
    /\ n \in 0..60
    /\ rested \in BOOLEAN

Init ==
    /\ n = 0
    /\ rested = FALSE

Go ==
    /\ n < 60 /\ ~rested
    /\ \E next_up \in {"work", "rest"}:
         /\ n' = n + 1
         /\ rested' = (next_up = "rest")

Next ==
    \/ Go

\* The run may stop here, so this is no deadlock.
Ended == rested \/ n = 60
Terminating == Ended = TRUE /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* gets far
\* Possible if TLC finds this violated.
gets_far == TypeOK => ~(n = 40)
========================================================

---- weighted.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- weighted_gets_far.cfg: gets far
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT gets_far
