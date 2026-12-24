-------------------- MODULE name_config --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES v
vars == <<v>>

TypeOK ==
    /\ v \in 0..3

Init ==
    /\ v = 0

A ==
    /\ v' = (v + 1) % 4

Next ==
    \/ A

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(A /\ ~ENABLED (A /\ UNCHANGED vars))

Spec == Init /\ [][Next]_vars /\ Fairness

\* VIEW
VIEW_ == v < 4

\* NEXT
NEXT_ == [](<>(v = 0))

\* INIT
\* Possible if TLC finds this violated.
INIT_ == TypeOK => ~(v = 0)
===========================================================

---- name_config.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT VIEW_
PROPERTY NEXT_

---- name_config_INIT_.cfg: INIT
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT INIT_
