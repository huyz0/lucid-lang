-------------------- MODULE crossing --------------------
\* Crossing
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES light, walking
vars == <<light, walking>>

TypeOK ==
    /\ light \in {"red", "yellow", "green"}
    /\ walking \in BOOLEAN

Init ==
    /\ light = "red"
    /\ walking = FALSE

Go ==
    /\ light = "red"
    /\ light' = "green"
    /\ UNCHANGED walking

Slow ==
    /\ light = "green"
    /\ light' = "yellow"
    /\ UNCHANGED walking

Stop ==
    /\ light = "yellow"
    /\ light' = "red"
    /\ UNCHANGED walking

StartWalking ==
    /\ light = "red" /\ ~walking
    /\ walking' = TRUE
    /\ UNCHANGED light

FinishWalking ==
    /\ walking
    /\ walking' = FALSE
    /\ UNCHANGED light

Next ==
    \/ Go
    \/ Slow
    \/ Stop
    \/ StartWalking
    \/ FinishWalking

Spec == Init /\ [][Next]_vars

\* cars and people never move together
cars_and_people_never_move_together == ~(light = "green" /\ walking)

\* people can walk
\* Possible if TLC finds this violated.
people_can_walk == TypeOK => ~walking
========================================================

---- crossing.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT cars_and_people_never_move_together

---- crossing_people_can_walk.cfg: people can walk
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT people_can_walk
