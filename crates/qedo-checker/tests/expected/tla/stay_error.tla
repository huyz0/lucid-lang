-------------------- MODULE stay_error --------------------
\* A step that fails
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x, y
vars == <<x, y>>

TypeOK ==
    /\ x \in 0..3
    /\ y \in BOOLEAN

Init ==
    /\ x = 0
    /\ y = FALSE

Up ==
    /\ ~y
    /\ x' = x + 1
    /\ UNCHANGED y

Other ==
    /\ ~y
    /\ y' = TRUE
    /\ UNCHANGED x

Next ==
    \/ Up
    \/ Other

\* A run may stop where none of these is possible.
FairStep ==
    \/ Up

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Up /\ ~ENABLED (Up /\ UNCHANGED vars))

Spec == Init /\ [][Next]_vars /\ Fairness

\* something happens in the end
something_happens_in_the_end == <>y
==========================================================

---- stay_error.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
PROPERTY something_happens_in_the_end
