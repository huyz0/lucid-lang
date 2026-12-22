-------------------- MODULE steps --------------------
\* Steps
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x, pc
vars == <<x, pc>>

TypeOK ==
    /\ x \in 0..3

Init ==
    /\ x = 0
    /\ pc = "start"

P_start ==
    /\ pc = "start"
    /\ x' = 1
    /\ pc' = "line 10"

P_line_10 ==
    /\ pc = "line 10"
    /\ x = 1
    /\ x' = 2
    /\ pc' = "line 13"

P_line_13 ==
    /\ pc = "line 13"
    /\ IF x = 2
       THEN /\ pc' = "Done"
            /\ UNCHANGED x
       ELSE /\ x' = 3
            /\ pc' = "Done"

P_process ==
    \/ P_start
    \/ P_line_10
    \/ P_line_13

Next ==
    \/ P_process

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* line names
\* Possible if TLC finds this violated.
line_names == TypeOK => ~(pc = "Done")

\* never three
never_three == x # 3
=====================================================

---- steps.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT never_three

---- steps_line_names.cfg: line names
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT line_names
