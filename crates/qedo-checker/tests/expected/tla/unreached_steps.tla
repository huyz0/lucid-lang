-------------------- MODULE unreached_steps --------------------
\* Steps that never happen, with names that others have
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x, W_pc, Sleeper_pc
vars == <<x, W_pc, Sleeper_pc>>

TypeOK ==
    /\ x \in 0..5

Init ==
    /\ x = 0
    /\ W_pc = "start"
    /\ Sleeper_pc = "start"

W_start ==
    /\ W_pc = "start"
    /\ x' = 1
    /\ W_pc' = "work"
    /\ UNCHANGED Sleeper_pc

W_work ==
    /\ W_pc = "work"
    /\ x' = 2
    /\ W_pc' = "rest"
    /\ UNCHANGED Sleeper_pc

W_rest ==
    /\ W_pc = "rest"
    /\ x = 5
    /\ x' = 3
    /\ W_pc' = "work 2"
    /\ UNCHANGED Sleeper_pc

W_work_2 ==
    /\ W_pc = "work 2"
    /\ x' = 4
    /\ W_pc' = "Done"
    /\ UNCHANGED Sleeper_pc

W_process ==
    \/ W_start
    \/ W_work
    \/ W_rest
    \/ W_work_2

Sleeper_start ==
    /\ Sleeper_pc = "start"
    /\ x = 3
    /\ x' = 1
    /\ Sleeper_pc' = "Done"
    /\ UNCHANGED W_pc

Sleeper_process ==
    \/ Sleeper_start

Tick ==
    /\ x = 2
    /\ x' = 0
    /\ UNCHANGED <<W_pc, Sleeper_pc>>

Next ==
    \/ W_process
    \/ Sleeper_process
    \/ Tick

\* The run may stop here, so this is no deadlock.
Ended == x = 0 \/ (W_pc = "Done" /\ Sleeper_pc = "Done")
Terminating == Ended = TRUE /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars
===============================================================

---- unreached_steps.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
