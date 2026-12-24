-------------------- MODULE stay_int --------------------
\* A step outside the int range
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x, y, beat
vars == <<x, y, beat>>

TypeOK ==
    /\ x \in Int
    /\ y \in Int
    /\ beat \in BOOLEAN

Init ==
    /\ x = 0
    /\ y = 0
    /\ beat = FALSE

Up ==
    /\ x < 5
    /\ IF (x + 1) \in 0..3
       THEN /\ x' = x + 1
            /\ UNCHANGED <<y, beat>>
       ELSE UNCHANGED vars

Other ==
    /\ y = 0
    /\ x' = 0
    /\ UNCHANGED <<y, beat>>

Beat ==
    /\ y = 1
    /\ beat' = (~beat)
    /\ UNCHANGED <<x, y>>

Pick ==
    /\ x = 0 /\ y = 0
    /\ y' = 1
    /\ UNCHANGED <<x, beat>>

Last ==
    /\ x = 3 /\ y = 1
    /\ y' = 2
    /\ UNCHANGED <<x, beat>>

Next ==
    \/ Up
    \/ Other
    \/ Beat
    \/ Pick
    \/ Last

\* A run may stop where none of these is possible.
FairStep ==
    \/ Up
    \/ Pick

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Up /\ ~ENABLED (Up /\ UNCHANGED vars))
    /\ WF_vars(Pick /\ ~ENABLED (Pick /\ UNCHANGED vars))

Spec == Init /\ [][Next]_vars /\ Fairness

\* x goes on
x_goes_on == x = 3 ~> (x = 0 \/ x = 5)
========================================================

---- stay_int.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
PROPERTY x_goes_on
