-------------------- MODULE progress_nowhere --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x, pc, loop, q
vars == <<x, pc, loop, q>>

TypeOK ==
    /\ x \in 0..1

Init ==
    /\ x = 0
    /\ pc = "start"
    /\ loop = none
    /\ q = none

A_start ==
    /\ pc = "start"
    /\ x' = 1 - x
    /\ pc' = "start"
    /\ loop' = none
    /\ q' = none

A_process ==
    \/ A_start

Next ==
    \/ A_process

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(A_process /\ ~ENABLED (A_process /\ UNCHANGED vars))

Spec == Init /\ [][Next \/ Terminating]_vars /\ Fairness

\* x
\* Possible if TLC finds this violated.
x_2 == TypeOK => ~(x = 1)

ProgressStep == FALSE

\* progress: no cycle without a progress step
progress_no_cycle_without_a_progress_step == []<><<ProgressStep>>_vars \/ <>[](~ENABLED Next)
================================================================

---- progress_nowhere.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY progress_no_cycle_without_a_progress_step

---- progress_nowhere_x_2.cfg: x
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT x_2
