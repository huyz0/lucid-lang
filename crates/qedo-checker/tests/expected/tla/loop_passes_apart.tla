-------------------- MODULE loop_passes_apart --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Min(S) == CHOOSE m \in S: \A n \in S: m <= n
Elems(s) == {s[i]: i \in DOMAIN s}

VARIABLES op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, C_pc, D_pc, y, E_pc, loop, i, C_loop, C_i, D_loop, D_i, E_loop, E_i, E_loop_2, E_i_2, last
vars == <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, C_pc, D_pc, y, E_pc, loop, i, C_loop, C_i, D_loop, D_i, E_loop, E_i, E_loop_2, E_i_2, last>>

TypeOK ==
    /\ op \in {"up", "down"}
    /\ lock_a \in BOOLEAN
    /\ lock_b \in BOOLEAN
    /\ more \in SUBSET (0..1)
    /\ x \in 0..1
    /\ A_uses \in 0..2
    /\ B_uses \in 0..2
    /\ y \in 0..1

Init ==
    /\ op = "up"
    /\ lock_a = FALSE
    /\ lock_b = FALSE
    /\ more = {}
    /\ x = 0
    /\ A_uses = 0
    /\ A_pc = "start"
    /\ B_uses = 0
    /\ B_pc = "again_"
    /\ C_pc = "start"
    /\ D_pc = "start"
    /\ y = 0
    /\ E_pc = "start"
    /\ loop = none
    /\ i = none
    /\ C_loop = none
    /\ C_i = none
    /\ D_loop = none
    /\ D_i = none
    /\ E_loop = none
    /\ E_i = none
    /\ E_loop_2 = none
    /\ E_i_2 = none
    /\ last = [events |-> <<>>]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]

Turn ==
    /\ op' = (IF op = "up" THEN "down" ELSE "up")
    /\ UNCHANGED <<lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, C_pc, D_pc, y, E_pc, loop, i, C_loop, C_i, D_loop, D_i, E_loop, E_i, E_loop_2, E_i_2>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Turn"]>>, FALSE)

A_start ==
    /\ A_pc = "start"
    /\ ~lock_a
    /\ lock_a' = TRUE
    /\ A_pc' = "critical"
    /\ loop' = none
    /\ i' = none
    /\ UNCHANGED <<op, lock_b, more, x, A_uses, B_uses, B_pc, C_pc, D_pc, y, E_pc, C_loop, C_i, D_loop, D_i, E_loop, E_i, E_loop_2, E_i_2>>
    /\ Record(<<[kind |-> "step", actor |-> "A", id |-> 1, name |-> "start"]>>, FALSE)

A_critical ==
    /\ A_pc = "critical"
    /\ IF 0 \in more
       THEN /\ lock_a' = FALSE
            /\ A_uses' = Min({A_uses + 1, 2})
            /\ A_pc' = "again_"
            /\ loop' = SelectSeq(<<1>>, LAMBDA x_1: x_1 \in more)
            /\ i' = 0
            /\ UNCHANGED <<op, lock_b, more, x, B_uses, B_pc, C_pc, D_pc, y, E_pc, C_loop, C_i, D_loop, D_i, E_loop, E_i, E_loop_2, E_i_2>>
            /\ Record(<<[kind |-> "step", actor |-> "A", id |-> 1, name |-> "critical"]>>, FALSE)
       ELSE /\ IF 1 \in more
               THEN /\ lock_a' = FALSE
                    /\ A_uses' = Min({A_uses + 1, 2})
                    /\ A_pc' = "again_"
                    /\ loop' = SelectSeq(<<>>, LAMBDA x_1: x_1 \in more)
                    /\ i' = 1
                    /\ UNCHANGED <<op, lock_b, more, x, B_uses, B_pc, C_pc, D_pc, y, E_pc, C_loop, C_i, D_loop, D_i, E_loop, E_i, E_loop_2, E_i_2>>
                    /\ Record(<<[kind |-> "step", actor |-> "A", id |-> 1, name |-> "critical"]>>, FALSE)
               ELSE /\ lock_a' = FALSE
                    /\ A_uses' = Min({A_uses + 1, 2})
                    /\ A_pc' = "start"
                    /\ loop' = none
                    /\ i' = none
                    /\ UNCHANGED <<op, lock_b, more, x, B_uses, B_pc, C_pc, D_pc, y, E_pc, C_loop, C_i, D_loop, D_i, E_loop, E_i, E_loop_2, E_i_2>>
                    /\ Record(<<[kind |-> "step", actor |-> "A", id |-> 1, name |-> "critical"]>>, FALSE)

A_again_ ==
    /\ A_pc = "again_"
    /\ IF loop = <<>>
       THEN /\ ~lock_a
            /\ lock_a' = TRUE
            /\ A_pc' = "critical"
            /\ loop' = none
            /\ i' = none
            /\ UNCHANGED <<op, lock_b, more, x, A_uses, B_uses, B_pc, C_pc, D_pc, y, E_pc, C_loop, C_i, D_loop, D_i, E_loop, E_i, E_loop_2, E_i_2>>
            /\ Record(<<[kind |-> "step", actor |-> "A", id |-> 1, name |-> "again_"]>>, FALSE)
       ELSE /\ A_pc' = "again_"
            /\ loop' = Tail(loop)
            /\ i' = Head(loop)
            /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, B_uses, B_pc, C_pc, D_pc, y, E_pc, C_loop, C_i, D_loop, D_i, E_loop, E_i, E_loop_2, E_i_2>>
            /\ Record(<<[kind |-> "step", actor |-> "A", id |-> 1, name |-> "again_"]>>, FALSE)

A_process ==
    \/ A_start
    \/ A_critical
    \/ A_again_

B_again_ ==
    /\ B_pc = "again_"
    /\ ~lock_b
    /\ lock_b' = TRUE
    /\ B_pc' = "critical"
    /\ UNCHANGED <<op, lock_a, more, x, A_uses, A_pc, B_uses, C_pc, D_pc, y, E_pc, loop, i, C_loop, C_i, D_loop, D_i, E_loop, E_i, E_loop_2, E_i_2>>
    /\ Record(<<[kind |-> "step", actor |-> "B", id |-> 1, name |-> "again_"]>>, FALSE)

B_critical ==
    /\ B_pc = "critical"
    /\ IF op = "down"
       THEN /\ lock_b' = FALSE
            /\ B_uses' = Min({B_uses + 1, 2})
            /\ B_pc' = "again_"
            /\ UNCHANGED <<op, lock_a, more, x, A_uses, A_pc, C_pc, D_pc, y, E_pc, loop, i, C_loop, C_i, D_loop, D_i, E_loop, E_i, E_loop_2, E_i_2>>
            /\ Record(<<[kind |-> "step", actor |-> "B", id |-> 1, name |-> "critical"]>>, FALSE)
       ELSE /\ lock_b' = FALSE
            /\ B_uses' = Min({B_uses + 1, 2})
            /\ B_pc' = "again_"
            /\ UNCHANGED <<op, lock_a, more, x, A_uses, A_pc, C_pc, D_pc, y, E_pc, loop, i, C_loop, C_i, D_loop, D_i, E_loop, E_i, E_loop_2, E_i_2>>
            /\ Record(<<[kind |-> "step", actor |-> "B", id |-> 1, name |-> "critical"]>>, FALSE)

B_process ==
    \/ B_again_
    \/ B_critical

C_start ==
    /\ C_pc = "start"
    /\ x = 0
    /\ C_pc' = "on_"
    /\ C_loop' = none
    /\ C_i' = none
    /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, D_pc, y, E_pc, loop, i, D_loop, D_i, E_loop, E_i, E_loop_2, E_i_2>>
    /\ Record(<<[kind |-> "step", actor |-> "C", id |-> 1, name |-> "start"]>>, FALSE)

C_on_ ==
    /\ C_pc = "on_"
    /\ IF 0 \in more
       THEN /\ x' = (IF op = "down" THEN 1 ELSE x)
            /\ C_pc' = "again_"
            /\ C_loop' = SelectSeq(<<1>>, LAMBDA x_1: x_1 \in more)
            /\ C_i' = 0
            /\ UNCHANGED <<op, lock_a, lock_b, more, A_uses, A_pc, B_uses, B_pc, D_pc, y, E_pc, loop, i, D_loop, D_i, E_loop, E_i, E_loop_2, E_i_2>>
            /\ Record(<<[kind |-> "step", actor |-> "C", id |-> 1, name |-> "on_"]>>, FALSE)
       ELSE /\ IF 1 \in more
               THEN /\ x' = (IF op = "down" THEN 1 ELSE x)
                    /\ C_pc' = "again_"
                    /\ C_loop' = SelectSeq(<<>>, LAMBDA x_1: x_1 \in more)
                    /\ C_i' = 1
                    /\ UNCHANGED <<op, lock_a, lock_b, more, A_uses, A_pc, B_uses, B_pc, D_pc, y, E_pc, loop, i, D_loop, D_i, E_loop, E_i, E_loop_2, E_i_2>>
                    /\ Record(<<[kind |-> "step", actor |-> "C", id |-> 1, name |-> "on_"]>>, FALSE)
               ELSE /\ x' = (IF op = "down" THEN 1 ELSE x)
                    /\ C_pc' = "start"
                    /\ C_loop' = none
                    /\ C_i' = none
                    /\ UNCHANGED <<op, lock_a, lock_b, more, A_uses, A_pc, B_uses, B_pc, D_pc, y, E_pc, loop, i, D_loop, D_i, E_loop, E_i, E_loop_2, E_i_2>>
                    /\ Record(<<[kind |-> "step", actor |-> "C", id |-> 1, name |-> "on_"]>>, FALSE)

C_again_ ==
    /\ C_pc = "again_"
    /\ IF C_loop = <<>>
       THEN /\ x = 0
            /\ C_pc' = "on_"
            /\ C_loop' = none
            /\ C_i' = none
            /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, D_pc, y, E_pc, loop, i, D_loop, D_i, E_loop, E_i, E_loop_2, E_i_2>>
            /\ Record(<<[kind |-> "step", actor |-> "C", id |-> 1, name |-> "again_"]>>, FALSE)
       ELSE /\ C_pc' = "again_"
            /\ C_loop' = Tail(C_loop)
            /\ C_i' = Head(C_loop)
            /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, D_pc, y, E_pc, loop, i, D_loop, D_i, E_loop, E_i, E_loop_2, E_i_2>>
            /\ Record(<<[kind |-> "step", actor |-> "C", id |-> 1, name |-> "again_"]>>, FALSE)

C_process ==
    \/ C_start
    \/ C_on_
    \/ C_again_

D_start ==
    /\ D_pc = "start"
    /\ x = 0
    /\ D_pc' = "on_"
    /\ D_loop' = none
    /\ D_i' = none
    /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, C_pc, y, E_pc, loop, i, C_loop, C_i, E_loop, E_i, E_loop_2, E_i_2>>
    /\ Record(<<[kind |-> "step", actor |-> "D", id |-> 1, name |-> "start"]>>, FALSE)

D_on_ ==
    /\ D_pc = "on_"
    /\ IF 0 \in more
       THEN /\ x' = (IF 1 \in more THEN 1 ELSE IF 0 \in more THEN 1 ELSE x)
            /\ D_pc' = "again_"
            /\ D_loop' = SelectSeq(<<1>>, LAMBDA x_1: x_1 \in more)
            /\ D_i' = 0
            /\ UNCHANGED <<op, lock_a, lock_b, more, A_uses, A_pc, B_uses, B_pc, C_pc, y, E_pc, loop, i, C_loop, C_i, E_loop, E_i, E_loop_2, E_i_2>>
            /\ Record(<<[kind |-> "step", actor |-> "D", id |-> 1, name |-> "on_"]>>, FALSE)
       ELSE /\ IF 1 \in more
               THEN /\ x' = (IF 1 \in more THEN 1 ELSE IF 0 \in more THEN 1 ELSE x)
                    /\ D_pc' = "again_"
                    /\ D_loop' = SelectSeq(<<>>, LAMBDA x_1: x_1 \in more)
                    /\ D_i' = 1
                    /\ UNCHANGED <<op, lock_a, lock_b, more, A_uses, A_pc, B_uses, B_pc, C_pc, y, E_pc, loop, i, C_loop, C_i, E_loop, E_i, E_loop_2, E_i_2>>
                    /\ Record(<<[kind |-> "step", actor |-> "D", id |-> 1, name |-> "on_"]>>, FALSE)
               ELSE /\ x' = (IF 1 \in more THEN 1 ELSE IF 0 \in more THEN 1 ELSE x)
                    /\ D_pc' = "start"
                    /\ D_loop' = none
                    /\ D_i' = none
                    /\ UNCHANGED <<op, lock_a, lock_b, more, A_uses, A_pc, B_uses, B_pc, C_pc, y, E_pc, loop, i, C_loop, C_i, E_loop, E_i, E_loop_2, E_i_2>>
                    /\ Record(<<[kind |-> "step", actor |-> "D", id |-> 1, name |-> "on_"]>>, FALSE)

D_again_ ==
    /\ D_pc = "again_"
    /\ IF D_loop = <<>>
       THEN /\ x = 0
            /\ D_pc' = "on_"
            /\ D_loop' = none
            /\ D_i' = none
            /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, C_pc, y, E_pc, loop, i, C_loop, C_i, E_loop, E_i, E_loop_2, E_i_2>>
            /\ Record(<<[kind |-> "step", actor |-> "D", id |-> 1, name |-> "again_"]>>, FALSE)
       ELSE /\ D_pc' = "again_"
            /\ D_loop' = Tail(D_loop)
            /\ D_i' = Head(D_loop)
            /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, C_pc, y, E_pc, loop, i, C_loop, C_i, E_loop, E_i, E_loop_2, E_i_2>>
            /\ Record(<<[kind |-> "step", actor |-> "D", id |-> 1, name |-> "again_"]>>, FALSE)

D_process ==
    \/ D_start
    \/ D_on_
    \/ D_again_

E_start ==
    /\ E_pc = "start"
    /\ y = 0
    /\ E_pc' = "on_"
    /\ E_loop' = none
    /\ E_i' = none
    /\ E_loop_2' = none
    /\ E_i_2' = none
    /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, C_pc, D_pc, y, loop, i, C_loop, C_i, D_loop, D_i>>
    /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "start"]>>, FALSE)

E_on_ ==
    /\ E_pc = "on_"
    /\ IF op = "down"
       THEN /\ IF 0 \in more
               THEN /\ y' = 1
                    /\ E_pc' = "again_"
                    /\ E_loop' = SelectSeq(<<1>>, LAMBDA x_1: x_1 \in more)
                    /\ E_i' = 0
                    /\ E_loop_2' = none
                    /\ E_i_2' = none
                    /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, C_pc, D_pc, loop, i, C_loop, C_i, D_loop, D_i>>
                    /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "on_"]>>, FALSE)
               ELSE /\ IF 1 \in more
                       THEN /\ y' = 1
                            /\ E_pc' = "again_"
                            /\ E_loop' = SelectSeq(<<>>, LAMBDA x_1: x_1 \in more)
                            /\ E_i' = 1
                            /\ E_loop_2' = none
                            /\ E_i_2' = none
                            /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, C_pc, D_pc, loop, i, C_loop, C_i, D_loop, D_i>>
                            /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "on_"]>>, FALSE)
                       ELSE /\ y' = 1
                            /\ E_pc' = "start"
                            /\ E_loop' = none
                            /\ E_i' = none
                            /\ E_loop_2' = none
                            /\ E_i_2' = none
                            /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, C_pc, D_pc, loop, i, C_loop, C_i, D_loop, D_i>>
                            /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "on_"]>>, FALSE)
       ELSE /\ IF 0 \in more
               THEN /\ E_pc' = "again_ 2"
                    /\ E_loop' = none
                    /\ E_i' = none
                    /\ E_loop_2' = SelectSeq(<<1>>, LAMBDA x_1: x_1 \in more)
                    /\ E_i_2' = 0
                    /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, C_pc, D_pc, y, loop, i, C_loop, C_i, D_loop, D_i>>
                    /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "on_"]>>, FALSE)
               ELSE /\ IF 1 \in more
                       THEN /\ E_pc' = "again_ 2"
                            /\ E_loop' = none
                            /\ E_i' = none
                            /\ E_loop_2' = SelectSeq(<<>>, LAMBDA x_1: x_1 \in more)
                            /\ E_i_2' = 1
                            /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, C_pc, D_pc, y, loop, i, C_loop, C_i, D_loop, D_i>>
                            /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "on_"]>>, FALSE)
                       ELSE /\ y = 0
                            /\ E_pc' = "on_"
                            /\ E_loop' = none
                            /\ E_i' = none
                            /\ E_loop_2' = none
                            /\ E_i_2' = none
                            /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, C_pc, D_pc, y, loop, i, C_loop, C_i, D_loop, D_i>>
                            /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "on_"]>>, FALSE)

E_again__2 ==
    /\ E_pc = "again_ 2"
    /\ IF E_loop_2 = <<>>
       THEN /\ y = 0
            /\ E_pc' = "on_"
            /\ E_loop' = none
            /\ E_i' = none
            /\ E_loop_2' = none
            /\ E_i_2' = none
            /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, C_pc, D_pc, y, loop, i, C_loop, C_i, D_loop, D_i>>
            /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "again_"]>>, FALSE)
       ELSE /\ E_pc' = "again_ 2"
            /\ E_loop' = none
            /\ E_i' = none
            /\ E_loop_2' = Tail(E_loop_2)
            /\ E_i_2' = Head(E_loop_2)
            /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, C_pc, D_pc, y, loop, i, C_loop, C_i, D_loop, D_i>>
            /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "again_"]>>, FALSE)

E_again_ ==
    /\ E_pc = "again_"
    /\ IF E_loop = <<>>
       THEN /\ y = 0
            /\ E_pc' = "on_"
            /\ E_loop' = none
            /\ E_i' = none
            /\ E_loop_2' = none
            /\ E_i_2' = none
            /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, C_pc, D_pc, y, loop, i, C_loop, C_i, D_loop, D_i>>
            /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "again_"]>>, FALSE)
       ELSE /\ E_pc' = "again_"
            /\ E_loop' = Tail(E_loop)
            /\ E_i' = Head(E_loop)
            /\ E_loop_2' = none
            /\ E_i_2' = none
            /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, C_pc, D_pc, y, loop, i, C_loop, C_i, D_loop, D_i>>
            /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "again_"]>>, FALSE)

E_process ==
    \/ E_start
    \/ E_on_
    \/ E_again__2
    \/ E_again_

Next ==
    \/ Turn
    \/ A_process
    \/ B_process
    \/ C_process
    \/ D_process
    \/ E_process

Spec == Init /\ [][Next]_vars

\* a is free
\* Possible if TLC finds this violated.
a_is_free == TypeOK => ~(A_uses = 1 /\ ~lock_a)

\* a is not kept
a_is_not_kept == A_uses >= 1 => lock_a

\* b is free
\* Possible if TLC finds this violated.
b_is_free == TypeOK => ~(B_uses = 1 /\ ~lock_b)

\* b is not kept
b_is_not_kept == B_uses >= 1 => lock_b

\* c is on
c_is_on == x = 1 => C_pc = "start"

\* c is off
\* Possible if TLC finds this violated.
c_is_off == TypeOK => ~(C_pc = "start" /\ op = "down")

\* d stops
\* Possible if TLC finds this violated.
d_stops == TypeOK => ~(D_pc = "start" /\ lock_a)

\* e is on
e_is_on == y = 1 => E_pc = "start"

\* e goes on
e_goes_on == ((\E e \in Elems(last.events): e.kind = "step" /\ e.actor = "E" /\ e.id = 1 /\ e.name = "on_") /\ op = "up") => E_pc = "on_"
=================================================================

---- loop_passes_apart.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT a_is_not_kept
INVARIANT b_is_not_kept
INVARIANT c_is_on
INVARIANT e_is_on
INVARIANT e_goes_on

---- loop_passes_apart_a_is_free.cfg: a is free
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a_is_free

---- loop_passes_apart_b_is_free.cfg: b is free
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT b_is_free

---- loop_passes_apart_c_is_off.cfg: c is off
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT c_is_off

---- loop_passes_apart_d_stops.cfg: d stops
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT d_stops
