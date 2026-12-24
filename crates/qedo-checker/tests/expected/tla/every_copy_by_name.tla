-------------------- MODULE every_copy_by_name --------------------
\* A case for every copy
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

A == {"red", "blue"}
D == {[type |-> "W"], [type |-> "V", k |-> 0], [type |-> "V", k |-> 1]}

VARIABLES who, x, y, other, d, w, P_pc, z, Q_pc, got, T_pc
vars == <<who, x, y, other, d, w, P_pc, z, Q_pc, got, T_pc>>

TypeOK ==
    /\ who \in A
    /\ x \in 0..5
    /\ y \in 0..5
    /\ other \in {"red", "blue"}
    /\ d \in D
    /\ w \in {[type |-> "W"], [type |-> "V", k |-> 0]}
    /\ z \in 0..2
    /\ got \in 0..5

Init ==
    /\ who = "red"
    /\ x = 0
    /\ y = 0
    /\ other = "red"
    /\ d = [type |-> "W"]
    /\ w = [type |-> "V", k |-> 0]
    /\ P_pc = "start"
    /\ z = 0
    /\ Q_pc = "start"
    /\ got = 0
    /\ T_pc = "start"

P_start ==
    /\ P_pc = "start"
    /\ IF who = "red"
       THEN /\ x' = 1
            /\ y' = 1
            /\ P_pc' = "line 19"
            /\ UNCHANGED <<who, other, d, w, z, Q_pc, got, T_pc>>
       ELSE /\ IF who = "blue"
               THEN /\ x' = 2
                    /\ y' = 1
                    /\ P_pc' = "line 19"
                    /\ UNCHANGED <<who, other, d, w, z, Q_pc, got, T_pc>>
               ELSE /\ x < 5
                    /\ x' = 3
                    /\ y' = 1
                    /\ P_pc' = "Done"
                    /\ UNCHANGED <<who, other, d, w, z, Q_pc, got, T_pc>>

P_line_19 ==
    /\ P_pc = "line 19"
    /\ x < 5
    /\ x' = 3
    /\ P_pc' = "Done"
    /\ UNCHANGED <<who, y, other, d, w, z, Q_pc, got, T_pc>>

P_process ==
    \/ P_start
    \/ P_line_19

Q_start ==
    /\ Q_pc = "start"
    /\ IF other = "red"
       THEN /\ z' = 1
            /\ Q_pc' = "start"
            /\ UNCHANGED <<who, x, y, other, d, w, P_pc, got, T_pc>>
       ELSE /\ IF other = "blue"
               THEN /\ z' = 2
                    /\ Q_pc' = "start"
                    /\ UNCHANGED <<who, x, y, other, d, w, P_pc, got, T_pc>>
               ELSE /\ FALSE

Q_process ==
    \/ Q_start

T_start ==
    /\ T_pc = "start"
    /\ IF d.type = "W"
       THEN /\ got' = 1
            /\ T_pc' = "line 50"
            /\ UNCHANGED <<who, x, y, other, d, w, P_pc, z, Q_pc>>
       ELSE /\ IF d.type = "V"
               THEN /\ got' = 2
                    /\ T_pc' = "line 50"
                    /\ UNCHANGED <<who, x, y, other, d, w, P_pc, z, Q_pc>>
               ELSE /\ 5 < 5
                    /\ IF w.type = "W"
                       THEN /\ got' = 1
                            /\ T_pc' = "line 59"
                            /\ UNCHANGED <<who, x, y, other, d, w, P_pc, z, Q_pc>>
                       ELSE /\ IF w.type = "V"
                               THEN /\ got' = 4
                                    /\ T_pc' = "line 59"
                                    /\ UNCHANGED <<who, x, y, other, d, w, P_pc, z, Q_pc>>
                               ELSE /\ 3 = 4
                                    /\ got' = 0
                                    /\ T_pc' = "Done"
                                    /\ UNCHANGED <<who, x, y, other, d, w, P_pc, z, Q_pc>>

T_line_59 ==
    /\ T_pc = "line 59"
    /\ got = 4
    /\ got' = 0
    /\ T_pc' = "Done"
    /\ UNCHANGED <<who, x, y, other, d, w, P_pc, z, Q_pc>>

T_line_50 ==
    /\ T_pc = "line 50"
    /\ got < 5
    /\ IF w.type = "W"
       THEN /\ got' = 1
            /\ T_pc' = "line 59"
            /\ UNCHANGED <<who, x, y, other, d, w, P_pc, z, Q_pc>>
       ELSE /\ IF w.type = "V"
               THEN /\ got' = 4
                    /\ T_pc' = "line 59"
                    /\ UNCHANGED <<who, x, y, other, d, w, P_pc, z, Q_pc>>
               ELSE /\ 3 = 4
                    /\ got' = 0
                    /\ T_pc' = "Done"
                    /\ UNCHANGED <<who, x, y, other, d, w, P_pc, z, Q_pc>>

T_process ==
    \/ T_start
    \/ T_line_59
    \/ T_line_50

Next ==
    \/ P_process
    \/ Q_process
    \/ T_process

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
