-------------------- MODULE loop_passes_ways --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(s) == {s[i]: i \in DOMAIN s}

VARIABLES op, more, E_y, E_pc, F_y, F_pc, loop, i, E_loop, E_i, F_loop, F_i, F_loop_2, F_i_2, last
vars == <<op, more, E_y, E_pc, F_y, F_pc, loop, i, E_loop, E_i, F_loop, F_i, F_loop_2, F_i_2, last>>

TypeOK ==
    /\ op \in {"up", "down"}
    /\ more \in SUBSET (0..1)
    /\ E_y \in 0..1
    /\ F_y \in 0..1

Init ==
    /\ op = "up"
    /\ more = {}
    /\ E_y = 0
    /\ E_pc = "start"
    /\ F_y = 0
    /\ F_pc = "start"
    /\ loop = none
    /\ i = none
    /\ E_loop = none
    /\ E_i = none
    /\ F_loop = none
    /\ F_i = none
    /\ F_loop_2 = none
    /\ F_i_2 = none
    /\ last = [events |-> <<>>]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]

Turn ==
    /\ op' = (IF op = "up" THEN "down" ELSE "up")
    /\ UNCHANGED <<more, E_y, E_pc, F_y, F_pc, loop, i, E_loop, E_i, F_loop, F_i, F_loop_2, F_i_2>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Turn"]>>, FALSE)

E_start ==
    /\ E_pc = "start"
    /\ E_y = 0
    /\ E_pc' = "on_"
    /\ loop' = none
    /\ i' = none
    /\ E_loop' = none
    /\ E_i' = none
    /\ UNCHANGED <<op, more, E_y, F_y, F_pc, F_loop, F_i, F_loop_2, F_i_2>>
    /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "start"]>>, FALSE)

E_on_ ==
    /\ E_pc = "on_"
    /\ IF op = "down"
       THEN /\ IF 0 \in more
               THEN /\ E_y' = 1
                    /\ E_pc' = "again_"
                    /\ loop' = SelectSeq(<<1>>, LAMBDA x: x \in more)
                    /\ i' = 0
                    /\ E_loop' = none
                    /\ E_i' = none
                    /\ UNCHANGED <<op, more, F_y, F_pc, F_loop, F_i, F_loop_2, F_i_2>>
                    /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "on_"]>>, FALSE)
               ELSE /\ IF 1 \in more
                       THEN /\ E_y' = 1
                            /\ E_pc' = "again_"
                            /\ loop' = SelectSeq(<<>>, LAMBDA x: x \in more)
                            /\ i' = 1
                            /\ E_loop' = none
                            /\ E_i' = none
                            /\ UNCHANGED <<op, more, F_y, F_pc, F_loop, F_i, F_loop_2, F_i_2>>
                            /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "on_"]>>, FALSE)
                       ELSE /\ E_y' = 1
                            /\ E_pc' = "start"
                            /\ loop' = none
                            /\ i' = none
                            /\ E_loop' = none
                            /\ E_i' = none
                            /\ UNCHANGED <<op, more, F_y, F_pc, F_loop, F_i, F_loop_2, F_i_2>>
                            /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "on_"]>>, FALSE)
       ELSE /\ IF 0 \in more
               THEN /\ E_pc' = "again_ 2"
                    /\ loop' = none
                    /\ i' = none
                    /\ E_loop' = SelectSeq(<<1>>, LAMBDA x: x \in more)
                    /\ E_i' = 0
                    /\ UNCHANGED <<op, more, E_y, F_y, F_pc, F_loop, F_i, F_loop_2, F_i_2>>
                    /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "on_"]>>, FALSE)
               ELSE /\ IF 1 \in more
                       THEN /\ E_pc' = "again_ 2"
                            /\ loop' = none
                            /\ i' = none
                            /\ E_loop' = SelectSeq(<<>>, LAMBDA x: x \in more)
                            /\ E_i' = 1
                            /\ UNCHANGED <<op, more, E_y, F_y, F_pc, F_loop, F_i, F_loop_2, F_i_2>>
                            /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "on_"]>>, FALSE)
                       ELSE /\ E_y = 0
                            /\ E_pc' = "on_"
                            /\ loop' = none
                            /\ i' = none
                            /\ E_loop' = none
                            /\ E_i' = none
                            /\ UNCHANGED <<op, more, E_y, F_y, F_pc, F_loop, F_i, F_loop_2, F_i_2>>
                            /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "on_"]>>, FALSE)

E_again__2 ==
    /\ E_pc = "again_ 2"
    /\ IF E_loop = <<>>
       THEN /\ E_y = 0
            /\ E_pc' = "on_"
            /\ loop' = none
            /\ i' = none
            /\ E_loop' = none
            /\ E_i' = none
            /\ UNCHANGED <<op, more, E_y, F_y, F_pc, F_loop, F_i, F_loop_2, F_i_2>>
            /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "again_"]>>, FALSE)
       ELSE /\ E_pc' = "again_ 2"
            /\ loop' = none
            /\ i' = none
            /\ E_loop' = Tail(E_loop)
            /\ E_i' = Head(E_loop)
            /\ UNCHANGED <<op, more, E_y, F_y, F_pc, F_loop, F_i, F_loop_2, F_i_2>>
            /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "again_"]>>, FALSE)

E_again_ ==
    /\ E_pc = "again_"
    /\ IF loop = <<>>
       THEN /\ E_y = 0
            /\ E_pc' = "on_"
            /\ loop' = none
            /\ i' = none
            /\ E_loop' = none
            /\ E_i' = none
            /\ UNCHANGED <<op, more, E_y, F_y, F_pc, F_loop, F_i, F_loop_2, F_i_2>>
            /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "again_"]>>, FALSE)
       ELSE /\ E_pc' = "again_"
            /\ loop' = Tail(loop)
            /\ i' = Head(loop)
            /\ E_loop' = none
            /\ E_i' = none
            /\ UNCHANGED <<op, more, E_y, F_y, F_pc, F_loop, F_i, F_loop_2, F_i_2>>
            /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "again_"]>>, FALSE)

E_process ==
    \/ E_start
    \/ E_on_
    \/ E_again__2
    \/ E_again_

F_start ==
    /\ F_pc = "start"
    /\ F_y = 0
    /\ F_pc' = "on_"
    /\ F_loop' = none
    /\ F_i' = none
    /\ F_loop_2' = none
    /\ F_i_2' = none
    /\ UNCHANGED <<op, more, E_y, E_pc, F_y, loop, i, E_loop, E_i>>
    /\ Record(<<[kind |-> "step", actor |-> "F", id |-> 1, name |-> "start"]>>, FALSE)

F_on_ ==
    /\ F_pc = "on_"
    /\ IF op = "down"
       THEN /\ F_y' = 1
            /\ F_pc' = "start"
            /\ F_loop' = none
            /\ F_i' = none
            /\ F_loop_2' = none
            /\ F_i_2' = none
            /\ UNCHANGED <<op, more, E_y, E_pc, loop, i, E_loop, E_i>>
            /\ Record(<<[kind |-> "step", actor |-> "F", id |-> 1, name |-> "on_"]>>, FALSE)
       ELSE /\ F_y = 0
            /\ F_pc' = "on_"
            /\ F_loop' = none
            /\ F_i' = none
            /\ F_loop_2' = none
            /\ F_i_2' = none
            /\ UNCHANGED <<op, more, E_y, E_pc, F_y, loop, i, E_loop, E_i>>
            /\ Record(<<[kind |-> "step", actor |-> "F", id |-> 1, name |-> "on_"]>>, FALSE)

F_process ==
    \/ F_start
    \/ F_on_

Next ==
    \/ Turn
    \/ E_process
    \/ F_process

Spec == Init /\ [][Next]_vars

\* e is on
e_is_on == E_y = 1 => E_pc = "start"

\* e goes on
e_goes_on == ((\E e \in Elems(last.events): e.kind = "step" /\ e.actor = "E" /\ e.id = 1 /\ e.name = "on_") /\ op = "up") => E_pc = "on_"

\* f goes on
f_goes_on == ((\E e \in Elems(last.events): e.kind = "step" /\ e.actor = "F" /\ e.id = 1 /\ e.name = "on_") /\ op = "up") => F_pc = "on_"
================================================================

---- loop_passes_ways.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT e_is_on
INVARIANT e_goes_on
INVARIANT f_goes_on
