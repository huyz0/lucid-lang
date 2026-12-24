-------------------- MODULE every_case_of_a_name --------------------
\* Every case of a name
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

P == 1..2

VARIABLES x, v, seen, Q_pc, T_pc, c, loop, t, n
vars == <<x, v, seen, Q_pc, T_pc, c, loop, t, n>>

got(p) == seen = p

TypeOK ==
    /\ x \in 0..5
    /\ v \in [P -> 0..1]
    /\ seen \in 0..3
    /\ Len(c) <= 2 /\ c \in Seq([type: {"Hi"}, from: P, n: 0..3])

Init ==
    /\ x = 0
    /\ v = [self \in P |-> 0]
    /\ seen = 0
    /\ Q_pc = "start"
    /\ T_pc = "start"
    /\ c = <<>>
    /\ loop = none
    /\ t = none
    /\ n = none

S ==
    /\ Len(c) < 2
    /\ c' = Append(c, [type |-> "Hi", from |-> 1, n |-> 2])
    /\ UNCHANGED <<x, v, seen, Q_pc, T_pc, loop, t, n>>

On_Hi ==
    /\ c # <<>>
    /\ LET msg == Head(c)
       IN  /\ msg.type = "Hi"
           /\ seen' = msg.n
           /\ c' = Tail(c)
           /\ UNCHANGED <<x, v, Q_pc, T_pc, loop, t, n>>

Q_start ==
    /\ Q_pc = "start"
    /\ \E t_1 \in {"red", "blue"}:
         /\ IF t_1 = "red"
            THEN /\ x' = 1
                 /\ Q_pc' = "start"
                 /\ UNCHANGED <<v, seen, T_pc, c, loop, t, n>>
            ELSE /\ IF t_1 = "blue"
                    THEN /\ x' = 2
                         /\ Q_pc' = "start"
                         /\ UNCHANGED <<v, seen, T_pc, c, loop, t, n>>
                    ELSE /\ FALSE

Q_process ==
    \/ Q_start

T_start ==
    /\ T_pc = "start"
    /\ IF <<"red", 1>>[1] = "red"
       THEN /\ x' = <<"red", 1>>[2]
            /\ T_pc' = "line 37"
            /\ loop' = <<<<"blue", 2>>>>
            /\ t' = <<"red", 1>>[1]
            /\ n' = <<"red", 1>>[2]
            /\ UNCHANGED <<v, seen, Q_pc, c>>
       ELSE /\ IF <<"red", 1>>[1] = "blue"
               THEN /\ x' = <<"red", 1>>[2] + 2
                    /\ T_pc' = "line 37"
                    /\ loop' = <<<<"blue", 2>>>>
                    /\ t' = <<"red", 1>>[1]
                    /\ n' = <<"red", 1>>[2]
                    /\ UNCHANGED <<v, seen, Q_pc, c>>
               ELSE /\ x < 5
                    /\ IF <<"blue", 2>>[1] = "red"
                       THEN /\ x' = <<"blue", 2>>[2]
                            /\ T_pc' = "line 37"
                            /\ loop' = <<>>
                            /\ t' = <<"blue", 2>>[1]
                            /\ n' = <<"blue", 2>>[2]
                            /\ UNCHANGED <<v, seen, Q_pc, c>>
                       ELSE /\ IF <<"blue", 2>>[1] = "blue"
                               THEN /\ x' = <<"blue", 2>>[2] + 2
                                    /\ T_pc' = "line 37"
                                    /\ loop' = <<>>
                                    /\ t' = <<"blue", 2>>[1]
                                    /\ n' = <<"blue", 2>>[2]
                                    /\ UNCHANGED <<v, seen, Q_pc, c>>
                               ELSE /\ x < 5
                                    /\ x' = 5
                                    /\ T_pc' = "Done"
                                    /\ loop' = none
                                    /\ t' = none
                                    /\ n' = none
                                    /\ UNCHANGED <<v, seen, Q_pc, c>>

T_line_37 ==
    /\ T_pc = "line 37"
    /\ x < 5
    /\ IF loop = <<>>
       THEN /\ x' = 5
            /\ T_pc' = "Done"
            /\ loop' = none
            /\ t' = none
            /\ n' = none
            /\ UNCHANGED <<v, seen, Q_pc, c>>
       ELSE /\ IF Head(loop)[1] = "red"
               THEN /\ x' = Head(loop)[2]
                    /\ T_pc' = "line 37"
                    /\ loop' = Tail(loop)
                    /\ t' = Head(loop)[1]
                    /\ n' = Head(loop)[2]
                    /\ UNCHANGED <<v, seen, Q_pc, c>>
               ELSE /\ IF Head(loop)[1] = "blue"
                       THEN /\ x' = Head(loop)[2] + 2
                            /\ T_pc' = "line 37"
                            /\ loop' = Tail(loop)
                            /\ t' = Head(loop)[1]
                            /\ n' = Head(loop)[2]
                            /\ UNCHANGED <<v, seen, Q_pc, c>>
                       ELSE /\ x < 5
                            /\ x' = 5
                            /\ T_pc' = "Done"
                            /\ loop' = none
                            /\ t' = none
                            /\ n' = none
                            /\ UNCHANGED <<v, seen, Q_pc, c>>

T_process ==
    \/ T_start
    \/ T_line_37

Next ==
    \/ S
    \/ On_Hi
    \/ Q_process
    \/ T_process

Spec == Init /\ [][Next]_vars

\* z
z == x # 4

\* g
\* Possible if TLC finds this violated.
g == TypeOK => ~got(2)
====================================================================

---- every_case_of_a_name.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT z

---- every_case_of_a_name_g.cfg: g
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT g
