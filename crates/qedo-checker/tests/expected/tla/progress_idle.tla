-------------------- MODULE progress_idle --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x, pc
vars == <<x, pc>>

TypeOK ==
    /\ x \in 0..1

Init ==
    /\ x = 0
    /\ pc = "start"

Idle ==
    /\ x' = 0
    /\ UNCHANGED pc

W_start ==
    /\ pc = "start"
    /\ pc' = "work"
    /\ UNCHANGED x

W_work ==
    /\ pc = "work"
    /\ x' = 1
    /\ pc' = "rest"

W_rest ==
    /\ pc = "rest"
    /\ x' = 0
    /\ pc' = "start"

W_process ==
    \/ W_start
    \/ W_work
    \/ W_rest

Next ==
    \/ Idle
    \/ W_process

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Idle /\ ~ENABLED (Idle /\ UNCHANGED vars))
    /\ WF_vars(W_process)

Spec == Init /\ [][Next \/ Terminating]_vars /\ Fairness

ProgressStep ==
    \/ W_work

\* progress: no cycle without a progress step
progress_no_cycle_without_a_progress_step == []<><<ProgressStep>>_vars \/ <>[](~ENABLED Next)
=============================================================

---- progress_idle.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY progress_no_cycle_without_a_progress_step
