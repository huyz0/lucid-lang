-------------------- MODULE stay_around --------------------
\* Going round without a step
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x, off
vars == <<x, off>>

TypeOK ==
    /\ x \in Int
    /\ off \in BOOLEAN

Init ==
    /\ x = 3
    /\ off = FALSE

Idle ==
    /\ x = 3
    /\ x' = 3
    /\ UNCHANGED off

Up ==
    /\ x = 3 /\ ~off
    /\ IF (x + 1) \in 0..3
       THEN /\ x' = x + 1
            /\ UNCHANGED off
       ELSE UNCHANGED vars

Switch ==
    /\ x = 3 /\ ~off
    /\ off' = TRUE
    /\ UNCHANGED x

Reset ==
    /\ off
    /\ off' = FALSE
    /\ UNCHANGED x

Leave ==
    /\ off
    /\ x' = 0
    /\ off' = FALSE

Down ==
    /\ x = 0
    /\ IF (x - 1) \in 0..3
       THEN /\ x' = x - 1
            /\ UNCHANGED off
       ELSE UNCHANGED vars

Back ==
    /\ x = 0
    /\ x' = 3
    /\ UNCHANGED off

Next ==
    \/ Idle
    \/ Up
    \/ Switch
    \/ Reset
    \/ Leave
    \/ Down
    \/ Back

\* A run may stop where none of these is possible.
FairStep ==
    \/ Up
    \/ Reset

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Up /\ ~ENABLED (Up /\ UNCHANGED vars))
    /\ WF_vars(Reset /\ ~ENABLED (Reset /\ UNCHANGED vars))

Spec == Init /\ [][Next]_vars /\ Fairness

\* the switch is used on the way round
the_switch_is_used_on_the_way_round == <>(x = 0)

\* a run may stay at 0
a_run_may_stay_at_0 == x = 0 ~> x = 3
===========================================================

---- stay_around.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
PROPERTY the_switch_is_used_on_the_way_round
PROPERTY a_run_may_stay_at_0
