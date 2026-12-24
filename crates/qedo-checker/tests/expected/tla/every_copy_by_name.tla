-------------------- MODULE every_copy_by_name --------------------
\* A case for every copy
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

A == {"red", "blue"}

VARIABLES who, x, y, other, P_pc, z, Q_pc
vars == <<who, x, y, other, P_pc, z, Q_pc>>

TypeOK ==
    /\ who \in A
    /\ x \in 0..5
    /\ y \in 0..5
    /\ other \in {"red", "blue"}
    /\ z \in 0..2

Init ==
    /\ who = "red"
    /\ x = 0
    /\ y = 0
    /\ other = "red"
    /\ P_pc = "start"
    /\ z = 0
    /\ Q_pc = "start"

P_start ==
    /\ P_pc = "start"
    /\ IF who = "red"
       THEN /\ x' = 1
            /\ y' = 1
            /\ P_pc' = "line 19"
            /\ UNCHANGED <<who, other, z, Q_pc>>
       ELSE /\ IF who = "blue"
               THEN /\ x' = 2
                    /\ y' = 1
                    /\ P_pc' = "line 19"
                    /\ UNCHANGED <<who, other, z, Q_pc>>
               ELSE /\ x < 5
                    /\ x' = 3
                    /\ y' = 1
                    /\ P_pc' = "Done"
                    /\ UNCHANGED <<who, other, z, Q_pc>>

P_line_19 ==
    /\ P_pc = "line 19"
    /\ x < 5
    /\ x' = 3
    /\ P_pc' = "Done"
    /\ UNCHANGED <<who, y, other, z, Q_pc>>

P_process ==
    \/ P_start
    \/ P_line_19

Q_start ==
    /\ Q_pc = "start"
    /\ IF other = "red"
       THEN /\ z' = 1
            /\ Q_pc' = "start"
            /\ UNCHANGED <<who, x, y, other, P_pc>>
       ELSE /\ IF other = "blue"
               THEN /\ z' = 2
                    /\ Q_pc' = "start"
                    /\ UNCHANGED <<who, x, y, other, P_pc>>
               ELSE /\ FALSE

Q_process ==
    \/ Q_start

Next ==
    \/ P_process
    \/ Q_process

Spec == Init /\ [][Next]_vars

\* z
z_2 == x # 3
==================================================================

---- every_copy_by_name.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT z_2
