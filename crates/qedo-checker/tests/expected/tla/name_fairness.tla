-------------------- MODULE name_fairness --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x
vars == <<x>>

TypeOK ==
    /\ x \in 0..1

Init ==
    /\ x = 0

Fairness_2 ==
    /\ x' = 1 - x

Next ==
    \/ Fairness_2

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Fairness_2 /\ ~ENABLED (Fairness_2 /\ UNCHANGED vars))

Spec == Init /\ [][Next]_vars /\ Fairness

\* l
l == [](<>(x = 1))
=============================================================

---- name_fairness.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY l
