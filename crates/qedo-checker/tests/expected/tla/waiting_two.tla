-------------------- MODULE waiting_two --------------------
\* Two locks
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES a, b, P_pc, R_pc
vars == <<a, b, P_pc, R_pc>>

TypeOK ==
    /\ a \in BOOLEAN
    /\ b \in BOOLEAN

Init ==
    /\ a = FALSE
    /\ b = FALSE
    /\ P_pc = "start"
    /\ R_pc = "start"

P_start ==
    /\ P_pc = "start"
    /\ ~a
    /\ a' = TRUE
    /\ P_pc' = "more"
    /\ UNCHANGED <<b, R_pc>>

P_more ==
    /\ P_pc = "more"
    /\ ~b
    /\ b' = TRUE
    /\ P_pc' = "line 12"
    /\ UNCHANGED <<a, R_pc>>

P_line_12 ==
    /\ P_pc = "line 12"
    /\ a' = FALSE
    /\ b' = FALSE
    /\ P_pc' = "Done"
    /\ UNCHANGED R_pc

P_process ==
    \/ P_start
    \/ P_more
    \/ P_line_12

R_start ==
    /\ R_pc = "start"
    /\ ~b
    /\ b' = TRUE
    /\ R_pc' = "more"
    /\ UNCHANGED <<a, P_pc>>

R_more ==
    /\ R_pc = "more"
    /\ ~a
    /\ a' = TRUE
    /\ R_pc' = "line 22"
    /\ UNCHANGED <<b, P_pc>>

R_line_22 ==
    /\ R_pc = "line 22"
    /\ a' = FALSE
    /\ b' = FALSE
    /\ R_pc' = "Done"
    /\ UNCHANGED P_pc

R_process ==
    \/ R_start
    \/ R_more
    \/ R_line_22

Next ==
    \/ P_process
    \/ R_process

\* The run may stop here, so this is no deadlock.
Ended == P_pc = "Done" /\ R_pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars
===========================================================

---- waiting_two.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
