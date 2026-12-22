-------------------- MODULE fairness --------------------
\* Fairness
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES flag, a, b, c
vars == <<flag, a, b, c>>

TypeOK ==
    /\ flag \in BOOLEAN
    /\ a \in 0..1
    /\ b \in 0..1
    /\ c \in 0..1

Init ==
    /\ flag = FALSE
    /\ a = 0
    /\ b = 0
    /\ c = 0

Toggle ==
    /\ flag' = (~flag)
    /\ UNCHANGED <<a, b, c>>

WeakA ==
    /\ flag /\ a = 0
    /\ a' = 1
    /\ UNCHANGED <<flag, b, c>>

StrongB ==
    /\ flag /\ b = 0
    /\ b' = 1
    /\ UNCHANGED <<flag, a, c>>

LazyC ==
    /\ c = 0
    /\ c' = 1
    /\ UNCHANGED <<flag, a, b>>

Next ==
    \/ Toggle
    \/ WeakA
    \/ StrongB
    \/ LazyC

\* A run may stop where none of these is possible.
FairStep ==
    \/ Toggle
    \/ WeakA
    \/ StrongB

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Toggle /\ ~ENABLED (Toggle /\ UNCHANGED vars))
    /\ WF_vars(WeakA /\ ~ENABLED (WeakA /\ UNCHANGED vars))
    /\ (SF_vars(StrongB) \/ []<>(ENABLED (StrongB /\ UNCHANGED vars)))

Spec == Init /\ [][Next]_vars /\ Fairness

\* weak is not enough
weak_is_not_enough == <>(a = 1)

\* strong is enough
strong_is_enough == <>(b = 1)

\* unfair may never run
unfair_may_never_run == <>(c = 1)
========================================================

---- fairness.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
PROPERTY weak_is_not_enough
PROPERTY strong_is_enough
PROPERTY unfair_may_never_run
