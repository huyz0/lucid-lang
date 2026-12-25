-------------------- MODULE ignore_and_runs --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES noted, a, b
vars == <<noted, a, b>>

TypeOK ==
    /\ noted \in 0..2
    /\ a \in BOOLEAN
    /\ b \in BOOLEAN

Init ==
    /\ noted = 0
    /\ a = FALSE
    /\ b = FALSE

First_2 ==
    /\ noted' = 1
    /\ a' = TRUE
    /\ UNCHANGED b

Second ==
    /\ noted' = 2
    /\ b' = TRUE
    /\ UNCHANGED a

Next ==
    \/ First_2
    \/ Second

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(First_2 /\ ~ENABLED (First_2 /\ UNCHANGED vars))
    /\ WF_vars(Second /\ ~ENABLED (Second /\ UNCHANGED vars))

Spec == Init /\ [][Next]_vars /\ Fairness

\* All except what `ignore` names. With it, TLC may miss a run that breaks a
\* rule with ~> or <>. To be sure, remove VIEW from the configuration.
View == <<a, b>>

\* both wait
both_wait == (~a) ~> (~a /\ ~b)
===============================================================

---- ignore_and_runs.cfg
SPECIFICATION Spec
CONSTANT none = none
VIEW View
INVARIANT TypeOK
PROPERTY both_wait
