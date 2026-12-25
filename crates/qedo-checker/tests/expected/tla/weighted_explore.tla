-------------------- MODULE weighted_explore --------------------
\* Weighted choices, checked completely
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

\* never rests
never_rests == ~rested
================================================================

---- weighted_explore.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT never_rests
