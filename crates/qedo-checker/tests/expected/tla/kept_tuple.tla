-------------------- MODULE kept_tuple --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

\* Division that rounds towards zero.
Quot(n, d) ==
    LET q == (IF n < 0 THEN -n ELSE n) \div (IF d < 0 THEN -d ELSE d)
    IN  IF (n < 0) = (d < 0) THEN q ELSE -q

VARIABLES t, v, pc, loop, i, P_loop, y
vars == <<t, v, pc, loop, i, P_loop, y>>

TypeOK ==
    /\ t \in (SUBSET (1..3)) \X (SUBSET (-3..-1))
    /\ v \in -9..9

Init ==
    /\ t = <<{2}, {-2}>>
    /\ v = 0
    /\ pc = "start"
    /\ loop = none
    /\ i = none
    /\ P_loop = none
    /\ y = none

P_start ==
    /\ pc = "start"
    /\ IF 1 \in t[1]
       THEN /\ LET new_P_loop == SelectSeq(<<2, 3>>, LAMBDA x: x \in t[1])
               IN  /\ v' = 0
                   /\ pc' = "mid"
                   /\ loop' = <<1>>
                   /\ i' = 0
                   /\ P_loop' = new_P_loop
                   /\ y' = 1
                   /\ UNCHANGED t
       ELSE /\ IF 2 \in t[1]
               THEN /\ LET new_P_loop_1 == SelectSeq(<<3>>, LAMBDA x: x \in t[1])
                       IN  /\ v' = 0
                           /\ pc' = "mid"
                           /\ loop' = <<1>>
                           /\ i' = 0
                           /\ P_loop' = new_P_loop_1
                           /\ y' = 2
                           /\ UNCHANGED t
               ELSE /\ IF 3 \in t[1]
                       THEN /\ LET new_P_loop_2 == SelectSeq(<<>>, LAMBDA x: x \in t[1])
                               IN  /\ v' = 0
                                   /\ pc' = "mid"
                                   /\ loop' = <<1>>
                                   /\ i' = 0
                                   /\ P_loop' = new_P_loop_2
                                   /\ y' = 3
                                   /\ UNCHANGED t
                       ELSE /\ IF -3 \in t[2]
                               THEN /\ LET new_P_loop_3 == SelectSeq(<<-2, -1>>, LAMBDA x: x \in t[2])
                                       IN  /\ v' = 0
                                           /\ pc' = "mid"
                                           /\ loop' = <<>>
                                           /\ i' = 1
                                           /\ P_loop' = new_P_loop_3
                                           /\ y' = -3
                                           /\ UNCHANGED t
                               ELSE /\ IF -2 \in t[2]
                                       THEN /\ LET new_P_loop_4 == SelectSeq(<<-1>>, LAMBDA x: x \in t[2])
                                               IN  /\ v' = 0
                                                   /\ pc' = "mid"
                                                   /\ loop' = <<>>
                                                   /\ i' = 1
                                                   /\ P_loop' = new_P_loop_4
                                                   /\ y' = -2
                                                   /\ UNCHANGED t
                                       ELSE /\ IF -1 \in t[2]
                                               THEN /\ LET new_P_loop_5 == SelectSeq(<<>>, LAMBDA x: x \in t[2])
                                                       IN  /\ v' = 0
                                                           /\ pc' = "mid"
                                                           /\ loop' = <<>>
                                                           /\ i' = 1
                                                           /\ P_loop' = new_P_loop_5
                                                           /\ y' = -1
                                                           /\ UNCHANGED t
                                               ELSE /\ pc' = "Done"
                                                    /\ loop' = none
                                                    /\ i' = none
                                                    /\ P_loop' = none
                                                    /\ y' = none
                                                    /\ UNCHANGED <<t, v>>

P_mid ==
    /\ pc = "mid"
    /\ IF P_loop = <<>>
       THEN /\ IF loop = <<>>
               THEN /\ v' = Quot(7, y)
                    /\ pc' = "Done"
                    /\ loop' = none
                    /\ i' = none
                    /\ P_loop' = none
                    /\ y' = none
                    /\ UNCHANGED t
               ELSE /\ IF -3 \in t[Head(loop) + 1]
                       THEN /\ LET new_P_loop_6 == SelectSeq(<<-2, -1, 0, 1, 2, 3>>, LAMBDA x: x \in t[Head(loop) + 1])
                               IN  /\ v' = 0
                                   /\ pc' = "mid"
                                   /\ loop' = Tail(loop)
                                   /\ i' = Head(loop)
                                   /\ P_loop' = new_P_loop_6
                                   /\ y' = -3
                                   /\ UNCHANGED t
                       ELSE /\ IF -2 \in t[Head(loop) + 1]
                               THEN /\ LET new_P_loop_7 == SelectSeq(<<-1, 0, 1, 2, 3>>, LAMBDA x: x \in t[Head(loop) + 1])
                                       IN  /\ v' = 0
                                           /\ pc' = "mid"
                                           /\ loop' = Tail(loop)
                                           /\ i' = Head(loop)
                                           /\ P_loop' = new_P_loop_7
                                           /\ y' = -2
                                           /\ UNCHANGED t
                               ELSE /\ IF -1 \in t[Head(loop) + 1]
                                       THEN /\ LET new_P_loop_8 == SelectSeq(<<0, 1, 2, 3>>, LAMBDA x: x \in t[Head(loop) + 1])
                                               IN  /\ v' = 0
                                                   /\ pc' = "mid"
                                                   /\ loop' = Tail(loop)
                                                   /\ i' = Head(loop)
                                                   /\ P_loop' = new_P_loop_8
                                                   /\ y' = -1
                                                   /\ UNCHANGED t
                                       ELSE /\ IF 0 \in t[Head(loop) + 1]
                                               THEN /\ LET new_P_loop_9 == SelectSeq(<<1, 2, 3>>, LAMBDA x: x \in t[Head(loop) + 1])
                                                       IN  /\ v' = 0
                                                           /\ pc' = "mid"
                                                           /\ loop' = Tail(loop)
                                                           /\ i' = Head(loop)
                                                           /\ P_loop' = new_P_loop_9
                                                           /\ y' = 0
                                                           /\ UNCHANGED t
                                               ELSE /\ IF 1 \in t[Head(loop) + 1]
                                                       THEN /\ LET new_P_loop_10 == SelectSeq(<<2, 3>>, LAMBDA x: x \in t[Head(loop) + 1])
                                                               IN  /\ v' = 0
                                                                   /\ pc' = "mid"
                                                                   /\ loop' = Tail(loop)
                                                                   /\ i' = Head(loop)
                                                                   /\ P_loop' = new_P_loop_10
                                                                   /\ y' = 1
                                                                   /\ UNCHANGED t
                                                       ELSE /\ IF 2 \in t[Head(loop) + 1]
                                                               THEN /\ LET new_P_loop_11 == SelectSeq(<<3>>, LAMBDA x: x \in t[Head(loop) + 1])
                                                                       IN  /\ v' = 0
                                                                           /\ pc' = "mid"
                                                                           /\ loop' = Tail(loop)
                                                                           /\ i' = Head(loop)
                                                                           /\ P_loop' = new_P_loop_11
                                                                           /\ y' = 2
                                                                           /\ UNCHANGED t
                                                               ELSE /\ IF 3 \in t[Head(loop) + 1]
                                                                       THEN /\ LET new_P_loop_12 == SelectSeq(<<>>, LAMBDA x: x \in t[Head(loop) + 1])
                                                                               IN  /\ v' = 0
                                                                                   /\ pc' = "mid"
                                                                                   /\ loop' = Tail(loop)
                                                                                   /\ i' = Head(loop)
                                                                                   /\ P_loop' = new_P_loop_12
                                                                                   /\ y' = 3
                                                                                   /\ UNCHANGED t
                                                                       ELSE /\ v' = Quot(7, y)
                                                                            /\ pc' = "Done"
                                                                            /\ loop' = none
                                                                            /\ i' = none
                                                                            /\ P_loop' = none
                                                                            /\ y' = none
                                                                            /\ UNCHANGED t
       ELSE /\ v' = 0
            /\ pc' = "mid"
            /\ loop' = loop
            /\ i' = i
            /\ P_loop' = Tail(P_loop)
            /\ y' = Head(P_loop)
            /\ UNCHANGED t

P_process ==
    \/ P_start
    \/ P_mid

Next ==
    \/ P_process

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* rounds toward zero
rounds_toward_zero == ~(v = -4)

\* seven by minus two
\* Possible if TLC finds this violated.
seven_by_minus_two == TypeOK => ~(v = -3)
==========================================================

---- kept_tuple.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT rounds_toward_zero

---- kept_tuple_seven_by_minus_two.cfg: seven by minus two
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT seven_by_minus_two
