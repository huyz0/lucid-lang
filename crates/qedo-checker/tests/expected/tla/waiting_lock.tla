-------------------- MODULE waiting_lock --------------------
\* Waiting for a lock
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES held
vars == <<held>>

TypeOK ==
    /\ held \in 0..1

Init ==
    /\ held = 0

Take ==
    /\ held < 1
    /\ held' = held + 1

Next ==
    \/ Take

Spec == Init /\ [][Next]_vars
============================================================

---- waiting_lock.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
