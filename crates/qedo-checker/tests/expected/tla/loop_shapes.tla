-------------------- MODULE loop_shapes --------------------
\* Loop shapes
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x, y, z, A_pc, B_pc, C_pc
vars == <<x, y, z, A_pc, B_pc, C_pc>>

TypeOK ==
    /\ x \in 0..2
    /\ y \in 0..2
    /\ z \in 0..2

Init ==
    /\ x = 0
    /\ y = 0
    /\ z = 0
    /\ A_pc = "extra"
    /\ B_pc = "start"
    /\ C_pc = "start"

A_extra ==
    /\ A_pc = "extra"
    /\ x < 2
    /\ Assert((x + 1) \in 0..2, "x would leave its type")
    /\ x' = x + 1
    /\ A_pc' = "mid"
    /\ UNCHANGED <<y, z, B_pc, C_pc>>

A_mid ==
    /\ A_pc = "mid"
    /\ IF x = 1
       THEN /\ A_pc' = "extra"
            /\ UNCHANGED <<x, y, z, B_pc, C_pc>>
       ELSE /\ x < 2
            /\ Assert((x + 1) \in 0..2, "x would leave its type")
            /\ x' = x + 1
            /\ A_pc' = "mid"
            /\ UNCHANGED <<y, z, B_pc, C_pc>>

A_process ==
    \/ A_extra
    \/ A_mid

B_start ==
    /\ B_pc = "start"
    /\ y < 2
    /\ IF y + 1 = 1
       THEN /\ Assert((y + 1) \in 0..2, "y would leave its type")
            /\ y' = y + 1
            /\ B_pc' = "one"
            /\ UNCHANGED <<x, z, A_pc, C_pc>>
       ELSE /\ Assert((y + 1) \in 0..2, "y would leave its type")
            /\ y' = y + 1
            /\ B_pc' = "start"
            /\ UNCHANGED <<x, z, A_pc, C_pc>>

B_one ==
    /\ B_pc = "one"
    /\ B_pc' = "start"
    /\ UNCHANGED <<x, y, z, A_pc, C_pc>>

B_process ==
    \/ B_start
    \/ B_one

C_start ==
    /\ C_pc = "start"
    /\ z < 2
    /\ IF z + 1 = 1
       THEN /\ Assert((z + 1) \in 0..2, "z would leave its type")
            /\ z' = z + 1
            /\ C_pc' = "start"
            /\ UNCHANGED <<x, y, A_pc, B_pc>>
       ELSE /\ Assert((z + 1) \in 0..2, "z would leave its type")
            /\ z' = z + 1
            /\ C_pc' = "two"
            /\ UNCHANGED <<x, y, A_pc, B_pc>>

C_two ==
    /\ C_pc = "two"
    /\ C_pc' = "start"
    /\ UNCHANGED <<x, y, z, A_pc, B_pc>>

C_process ==
    \/ C_start
    \/ C_two

Next ==
    \/ A_process
    \/ B_process
    \/ C_process

\* The run may stop here, so this is no deadlock.
Ended == (x = 2 /\ y = 2 /\ z = 2) \/ (A_pc = "Done" /\ B_pc = "Done" /\ C_pc = "Done")
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars
===========================================================

---- loop_shapes.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
