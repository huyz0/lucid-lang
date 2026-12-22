-------------------- MODULE name_progress --------------------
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

ProgressStep_2 ==
    /\ x = 0
    /\ x' = x + 1

Back ==
    /\ x = 1
    /\ x' = x - 1

Next ==
    \/ ProgressStep_2
    \/ Back

Fairness ==
    /\ WF_vars(ProgressStep_2)
    /\ WF_vars(Back)

Spec == Init /\ [][Next]_vars /\ Fairness

ProgressStep ==
    \/ ProgressStep_2

\* progress: no cycle without a progress step
progress_no_cycle_without_a_progress_step == []<><<ProgressStep>>_vars \/ <>[](~ENABLED Next)
=============================================================

---- name_progress.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY progress_no_cycle_without_a_progress_step
