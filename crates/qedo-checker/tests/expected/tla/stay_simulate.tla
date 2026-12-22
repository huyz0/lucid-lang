-------------------- MODULE stay_simulate --------------------
\* Simulated steps outside the int range
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x, y, out
vars == <<x, y, out>>

TypeOK ==
    /\ x \in Int
    /\ y \in 0..9
    /\ out \in BOOLEAN

Init ==
    /\ x = 3
    /\ y = 0
    /\ out = FALSE

Up ==
    /\ ~out
    /\ IF (x + 1) \in 0..3
       THEN /\ x' = x + 1
            /\ UNCHANGED <<y, out>>
       ELSE UNCHANGED vars

Y ==
    /\ \E k \in 0..9:
         /\ ~out
         /\ y' = k
         /\ UNCHANGED <<x, out>>

Out ==
    /\ ~out
    /\ out' = TRUE
    /\ UNCHANGED <<x, y>>

Next ==
    \/ Up
    \/ Y
    \/ Out

\* A run may stop where none of these is possible.
FairStep ==
    \/ Up

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Up /\ ~ENABLED (Up /\ UNCHANGED vars))

Spec == Init /\ [][Next]_vars /\ Fairness

\* it ends
it_ends == <>out
=============================================================

---- stay_simulate.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
PROPERTY it_ends
