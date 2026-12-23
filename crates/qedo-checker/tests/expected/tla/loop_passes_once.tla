-------------------- MODULE loop_passes_once --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Min(S) == CHOOSE m \in S: \A n \in S: m <= n
Elems(s) == {s[i]: i \in DOMAIN s}

VARIABLES n, seen, got, few, Range_pc, Taken_pc, Before_pc, x, Inside_pc, c, d, loop, i, Before_loop, Before_i, Inside_loop, Inside_i, last, was_n, was_seen, was_got
vars == <<n, seen, got, few, Range_pc, Taken_pc, Before_pc, x, Inside_pc, c, d, loop, i, Before_loop, Before_i, Inside_loop, Inside_i, last, was_n, was_seen, was_got>>

TypeOK ==
    /\ n \in 0..2
    /\ seen \in 0..2
    /\ got \in 0..1
    /\ few \in SUBSET (0..1)
    /\ x \in 0..3
    /\ Len(c) <= 1 /\ c \in Seq([type: {"Get"}, n: 0..1] \cup [type: {"Put"}])
    /\ Len(d) <= 1 /\ d \in Seq([type: {"Get"}, n: 0..1] \cup [type: {"Put"}])

Init ==
    /\ n = 0
    /\ seen = 0
    /\ got = 0
    /\ few = {}
    /\ Range_pc = "start"
    /\ Taken_pc = "b"
    /\ Before_pc = "start"
    /\ x = 0
    /\ Inside_pc = "start"
    /\ c = <<>>
    /\ d = <<>>
    /\ loop = none
    /\ i = none
    /\ Before_loop = none
    /\ Before_i = none
    /\ Inside_loop = none
    /\ Inside_i = none
    /\ last = [events |-> <<>>]
    /\ was_n = n
    /\ was_seen = seen
    /\ was_got = got

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]
    /\ was_n' = n
    /\ was_seen' = seen
    /\ was_got' = got

Send ==
    /\ \E m \in {[type |-> "Get", n |-> 0], [type |-> "Get", n |-> 1], [type |-> "Put"]}:
         /\ Len(c) < 1
         /\ c' = Append(c, m)
         /\ UNCHANGED <<n, seen, got, few, Range_pc, Taken_pc, Before_pc, x, Inside_pc, d, loop, i, Before_loop, Before_i, Inside_loop, Inside_i>>
         /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Send"], [kind |-> "send", actor |-> none, id |-> none, channel |-> "c", msg |-> m]>>, FALSE)

Send2 ==
    /\ \E m \in {[type |-> "Get", n |-> 1], [type |-> "Put"]}:
         /\ Len(d) < 1
         /\ d' = Append(d, m)
         /\ UNCHANGED <<n, seen, got, few, Range_pc, Taken_pc, Before_pc, x, Inside_pc, c, loop, i, Before_loop, Before_i, Inside_loop, Inside_i>>
         /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Send2"], [kind |-> "send", actor |-> none, id |-> none, channel |-> "d", msg |-> m]>>, FALSE)

Range_start ==
    /\ Range_pc = "start"
    /\ n' = 0 + 1
    /\ Range_pc' = "a"
    /\ loop' = <<1>>
    /\ i' = 0
    /\ UNCHANGED <<seen, got, few, Taken_pc, Before_pc, x, Inside_pc, c, d, Before_loop, Before_i, Inside_loop, Inside_i>>
    /\ Record(<<[kind |-> "step", actor |-> "Range", id |-> 1, name |-> "start"]>>, FALSE)

Range_a ==
    /\ Range_pc = "a"
    /\ IF loop = <<>>
       THEN /\ n' = 0 + 1
            /\ Range_pc' = "a"
            /\ loop' = <<1>>
            /\ i' = 0
            /\ UNCHANGED <<seen, got, few, Taken_pc, Before_pc, x, Inside_pc, c, d, Before_loop, Before_i, Inside_loop, Inside_i>>
            /\ Record(<<[kind |-> "step", actor |-> "Range", id |-> 1, name |-> "a"]>>, FALSE)
       ELSE /\ n' = Head(loop) + 1
            /\ Range_pc' = "a"
            /\ loop' = Tail(loop)
            /\ i' = Head(loop)
            /\ UNCHANGED <<seen, got, few, Taken_pc, Before_pc, x, Inside_pc, c, d, Before_loop, Before_i, Inside_loop, Inside_i>>
            /\ Record(<<[kind |-> "step", actor |-> "Range", id |-> 1, name |-> "a"]>>, FALSE)

Range_process ==
    \/ Range_start
    \/ Range_a

Taken_b ==
    /\ Taken_pc = "b"
    /\ c # <<>>
    /\ LET msg == Head(c)
       IN  /\ IF msg.type = "Get"
              THEN /\ got' = 1 - got
                   /\ Taken_pc' = "b"
                   /\ c' = Tail(c)
                   /\ UNCHANGED <<n, seen, few, Range_pc, Before_pc, x, Inside_pc, d, loop, i, Before_loop, Before_i, Inside_loop, Inside_i>>
                   /\ Record(<<[kind |-> "step", actor |-> "Taken", id |-> 1, name |-> "b"], [kind |-> "receive", actor |-> "Taken", id |-> 1, channel |-> "c", msg |-> msg]>>, FALSE)
              ELSE /\ IF msg.type = "Put"
                      THEN /\ got' = 1 - got
                           /\ Taken_pc' = "b"
                           /\ c' = Tail(c)
                           /\ UNCHANGED <<n, seen, few, Range_pc, Before_pc, x, Inside_pc, d, loop, i, Before_loop, Before_i, Inside_loop, Inside_i>>
                           /\ Record(<<[kind |-> "step", actor |-> "Taken", id |-> 1, name |-> "b"], [kind |-> "receive", actor |-> "Taken", id |-> 1, channel |-> "c", msg |-> msg]>>, FALSE)
                      ELSE /\ got' = 1 - got
                           /\ Taken_pc' = "b"
                           /\ c' = Tail(c)
                           /\ UNCHANGED <<n, seen, few, Range_pc, Before_pc, x, Inside_pc, d, loop, i, Before_loop, Before_i, Inside_loop, Inside_i>>
                           /\ Record(<<[kind |-> "step", actor |-> "Taken", id |-> 1, name |-> "b"], [kind |-> "receive", actor |-> "Taken", id |-> 1, channel |-> "c", msg |-> msg]>>, FALSE)

Taken_process ==
    \/ Taken_b

Before_start ==
    /\ Before_pc = "start"
    /\ d # <<>>
    /\ LET msg == Head(d)
       IN  /\ msg.type = "Get"
           /\ IF 0 \in few
              THEN /\ seen' = Min({Min({seen + 1, 2}) + 1, 2})
                   /\ Before_pc' = "e"
                   /\ d' = Tail(d)
                   /\ Before_loop' = SelectSeq(<<1>>, LAMBDA x_1: x_1 \in few)
                   /\ Before_i' = 0
                   /\ UNCHANGED <<n, got, few, Range_pc, Taken_pc, x, Inside_pc, c, loop, i, Inside_loop, Inside_i>>
                   /\ Record(<<[kind |-> "step", actor |-> "Before", id |-> 1, name |-> "start"], [kind |-> "receive", actor |-> "Before", id |-> 1, channel |-> "d", msg |-> msg]>>, FALSE)
              ELSE /\ IF 1 \in few
                      THEN /\ seen' = Min({Min({seen + 1, 2}) + 1, 2})
                           /\ Before_pc' = "e"
                           /\ d' = Tail(d)
                           /\ Before_loop' = SelectSeq(<<>>, LAMBDA x_1: x_1 \in few)
                           /\ Before_i' = 1
                           /\ UNCHANGED <<n, got, few, Range_pc, Taken_pc, x, Inside_pc, c, loop, i, Inside_loop, Inside_i>>
                           /\ Record(<<[kind |-> "step", actor |-> "Before", id |-> 1, name |-> "start"], [kind |-> "receive", actor |-> "Before", id |-> 1, channel |-> "d", msg |-> msg]>>, FALSE)
                      ELSE /\ seen' = Min({Min({seen + 1, 2}) + 1, 2})
                           /\ Before_pc' = "line 38"
                           /\ d' = Tail(d)
                           /\ Before_loop' = none
                           /\ Before_i' = none
                           /\ UNCHANGED <<n, got, few, Range_pc, Taken_pc, x, Inside_pc, c, loop, i, Inside_loop, Inside_i>>
                           /\ Record(<<[kind |-> "step", actor |-> "Before", id |-> 1, name |-> "start"], [kind |-> "receive", actor |-> "Before", id |-> 1, channel |-> "d", msg |-> msg]>>, FALSE)

Before_line_38 ==
    /\ Before_pc = "line 38"
    /\ IF 0 \in few
       THEN /\ seen' = Min({seen + 1, 2})
            /\ Before_pc' = "e"
            /\ Before_loop' = SelectSeq(<<1>>, LAMBDA x_1: x_1 \in few)
            /\ Before_i' = 0
            /\ UNCHANGED <<n, got, few, Range_pc, Taken_pc, x, Inside_pc, c, d, loop, i, Inside_loop, Inside_i>>
            /\ Record(<<[kind |-> "step", actor |-> "Before", id |-> 1, name |-> "line 38"]>>, FALSE)
       ELSE /\ IF 1 \in few
               THEN /\ seen' = Min({seen + 1, 2})
                    /\ Before_pc' = "e"
                    /\ Before_loop' = SelectSeq(<<>>, LAMBDA x_1: x_1 \in few)
                    /\ Before_i' = 1
                    /\ UNCHANGED <<n, got, few, Range_pc, Taken_pc, x, Inside_pc, c, d, loop, i, Inside_loop, Inside_i>>
                    /\ Record(<<[kind |-> "step", actor |-> "Before", id |-> 1, name |-> "line 38"]>>, FALSE)
               ELSE /\ seen' = Min({seen + 1, 2})
                    /\ Before_pc' = "line 38"
                    /\ Before_loop' = none
                    /\ Before_i' = none
                    /\ UNCHANGED <<n, got, few, Range_pc, Taken_pc, x, Inside_pc, c, d, loop, i, Inside_loop, Inside_i>>
                    /\ Record(<<[kind |-> "step", actor |-> "Before", id |-> 1, name |-> "line 38"]>>, FALSE)

Before_e ==
    /\ Before_pc = "e"
    /\ IF Before_loop = <<>>
       THEN /\ IF 0 \in few
               THEN /\ seen' = Min({seen + 1, 2})
                    /\ Before_pc' = "e"
                    /\ Before_loop' = SelectSeq(<<1>>, LAMBDA x_1: x_1 \in few)
                    /\ Before_i' = 0
                    /\ UNCHANGED <<n, got, few, Range_pc, Taken_pc, x, Inside_pc, c, d, loop, i, Inside_loop, Inside_i>>
                    /\ Record(<<[kind |-> "step", actor |-> "Before", id |-> 1, name |-> "e"]>>, FALSE)
               ELSE /\ IF 1 \in few
                       THEN /\ seen' = Min({seen + 1, 2})
                            /\ Before_pc' = "e"
                            /\ Before_loop' = SelectSeq(<<>>, LAMBDA x_1: x_1 \in few)
                            /\ Before_i' = 1
                            /\ UNCHANGED <<n, got, few, Range_pc, Taken_pc, x, Inside_pc, c, d, loop, i, Inside_loop, Inside_i>>
                            /\ Record(<<[kind |-> "step", actor |-> "Before", id |-> 1, name |-> "e"]>>, FALSE)
                       ELSE /\ seen' = Min({seen + 1, 2})
                            /\ Before_pc' = "line 38"
                            /\ Before_loop' = none
                            /\ Before_i' = none
                            /\ UNCHANGED <<n, got, few, Range_pc, Taken_pc, x, Inside_pc, c, d, loop, i, Inside_loop, Inside_i>>
                            /\ Record(<<[kind |-> "step", actor |-> "Before", id |-> 1, name |-> "e"]>>, FALSE)
       ELSE /\ Before_pc' = "e"
            /\ Before_loop' = Tail(Before_loop)
            /\ Before_i' = Head(Before_loop)
            /\ UNCHANGED <<n, seen, got, few, Range_pc, Taken_pc, x, Inside_pc, c, d, loop, i, Inside_loop, Inside_i>>
            /\ Record(<<[kind |-> "step", actor |-> "Before", id |-> 1, name |-> "e"]>>, FALSE)

Before_process ==
    \/ Before_start
    \/ Before_line_38
    \/ Before_e

Inside_start ==
    /\ Inside_pc = "start"
    /\ IF (x + 1) % 4 = 2
       THEN /\ x' = (x + 1) % 4
            /\ Inside_pc' = "f"
            /\ Inside_loop' = none
            /\ Inside_i' = none
            /\ UNCHANGED <<n, seen, got, few, Range_pc, Taken_pc, Before_pc, c, d, loop, i, Before_loop, Before_i>>
            /\ Record(<<[kind |-> "step", actor |-> "Inside", id |-> 1, name |-> "start"]>>, FALSE)
       ELSE /\ IF 0 \in few
               THEN /\ x' = (x + 1) % 4
                    /\ Inside_pc' = "g"
                    /\ Inside_loop' = SelectSeq(<<1>>, LAMBDA x_1: x_1 \in few)
                    /\ Inside_i' = 0
                    /\ UNCHANGED <<n, seen, got, few, Range_pc, Taken_pc, Before_pc, c, d, loop, i, Before_loop, Before_i>>
                    /\ Record(<<[kind |-> "step", actor |-> "Inside", id |-> 1, name |-> "start"]>>, FALSE)
               ELSE /\ IF 1 \in few
                       THEN /\ x' = (x + 1) % 4
                            /\ Inside_pc' = "g"
                            /\ Inside_loop' = SelectSeq(<<>>, LAMBDA x_1: x_1 \in few)
                            /\ Inside_i' = 1
                            /\ UNCHANGED <<n, seen, got, few, Range_pc, Taken_pc, Before_pc, c, d, loop, i, Before_loop, Before_i>>
                            /\ Record(<<[kind |-> "step", actor |-> "Inside", id |-> 1, name |-> "start"]>>, FALSE)
                       ELSE /\ x' = (x + 1) % 4
                            /\ Inside_pc' = "start"
                            /\ Inside_loop' = none
                            /\ Inside_i' = none
                            /\ UNCHANGED <<n, seen, got, few, Range_pc, Taken_pc, Before_pc, c, d, loop, i, Before_loop, Before_i>>
                            /\ Record(<<[kind |-> "step", actor |-> "Inside", id |-> 1, name |-> "start"]>>, FALSE)

Inside_g ==
    /\ Inside_pc = "g"
    /\ IF Inside_loop = <<>>
       THEN /\ IF (x + 1) % 4 = 2
               THEN /\ x' = (x + 1) % 4
                    /\ Inside_pc' = "f"
                    /\ Inside_loop' = none
                    /\ Inside_i' = none
                    /\ UNCHANGED <<n, seen, got, few, Range_pc, Taken_pc, Before_pc, c, d, loop, i, Before_loop, Before_i>>
                    /\ Record(<<[kind |-> "step", actor |-> "Inside", id |-> 1, name |-> "g"]>>, FALSE)
               ELSE /\ IF 0 \in few
                       THEN /\ x' = (x + 1) % 4
                            /\ Inside_pc' = "g"
                            /\ Inside_loop' = SelectSeq(<<1>>, LAMBDA x_1: x_1 \in few)
                            /\ Inside_i' = 0
                            /\ UNCHANGED <<n, seen, got, few, Range_pc, Taken_pc, Before_pc, c, d, loop, i, Before_loop, Before_i>>
                            /\ Record(<<[kind |-> "step", actor |-> "Inside", id |-> 1, name |-> "g"]>>, FALSE)
                       ELSE /\ IF 1 \in few
                               THEN /\ x' = (x + 1) % 4
                                    /\ Inside_pc' = "g"
                                    /\ Inside_loop' = SelectSeq(<<>>, LAMBDA x_1: x_1 \in few)
                                    /\ Inside_i' = 1
                                    /\ UNCHANGED <<n, seen, got, few, Range_pc, Taken_pc, Before_pc, c, d, loop, i, Before_loop, Before_i>>
                                    /\ Record(<<[kind |-> "step", actor |-> "Inside", id |-> 1, name |-> "g"]>>, FALSE)
                               ELSE /\ x' = (x + 1) % 4
                                    /\ Inside_pc' = "start"
                                    /\ Inside_loop' = none
                                    /\ Inside_i' = none
                                    /\ UNCHANGED <<n, seen, got, few, Range_pc, Taken_pc, Before_pc, c, d, loop, i, Before_loop, Before_i>>
                                    /\ Record(<<[kind |-> "step", actor |-> "Inside", id |-> 1, name |-> "g"]>>, FALSE)
       ELSE /\ Inside_pc' = "g"
            /\ Inside_loop' = Tail(Inside_loop)
            /\ Inside_i' = Head(Inside_loop)
            /\ UNCHANGED <<n, seen, got, few, Range_pc, Taken_pc, Before_pc, x, c, d, loop, i, Before_loop, Before_i>>
            /\ Record(<<[kind |-> "step", actor |-> "Inside", id |-> 1, name |-> "g"]>>, FALSE)

Inside_f ==
    /\ Inside_pc = "f"
    /\ IF 0 \in few
       THEN /\ Inside_pc' = "g"
            /\ Inside_loop' = SelectSeq(<<1>>, LAMBDA x_1: x_1 \in few)
            /\ Inside_i' = 0
            /\ UNCHANGED <<n, seen, got, few, Range_pc, Taken_pc, Before_pc, x, c, d, loop, i, Before_loop, Before_i>>
            /\ Record(<<[kind |-> "step", actor |-> "Inside", id |-> 1, name |-> "f"]>>, FALSE)
       ELSE /\ IF 1 \in few
               THEN /\ Inside_pc' = "g"
                    /\ Inside_loop' = SelectSeq(<<>>, LAMBDA x_1: x_1 \in few)
                    /\ Inside_i' = 1
                    /\ UNCHANGED <<n, seen, got, few, Range_pc, Taken_pc, Before_pc, x, c, d, loop, i, Before_loop, Before_i>>
                    /\ Record(<<[kind |-> "step", actor |-> "Inside", id |-> 1, name |-> "f"]>>, FALSE)
               ELSE /\ IF (x + 1) % 4 = 2
                       THEN /\ x' = (x + 1) % 4
                            /\ Inside_pc' = "f"
                            /\ Inside_loop' = none
                            /\ Inside_i' = none
                            /\ UNCHANGED <<n, seen, got, few, Range_pc, Taken_pc, Before_pc, c, d, loop, i, Before_loop, Before_i>>
                            /\ Record(<<[kind |-> "step", actor |-> "Inside", id |-> 1, name |-> "f"]>>, FALSE)
                       ELSE /\ IF 0 \in few
                               THEN /\ x' = (x + 1) % 4
                                    /\ Inside_pc' = "g"
                                    /\ Inside_loop' = SelectSeq(<<1>>, LAMBDA x_1: x_1 \in few)
                                    /\ Inside_i' = 0
                                    /\ UNCHANGED <<n, seen, got, few, Range_pc, Taken_pc, Before_pc, c, d, loop, i, Before_loop, Before_i>>
                                    /\ Record(<<[kind |-> "step", actor |-> "Inside", id |-> 1, name |-> "f"]>>, FALSE)
                               ELSE /\ IF 1 \in few
                                       THEN /\ x' = (x + 1) % 4
                                            /\ Inside_pc' = "g"
                                            /\ Inside_loop' = SelectSeq(<<>>, LAMBDA x_1: x_1 \in few)
                                            /\ Inside_i' = 1
                                            /\ UNCHANGED <<n, seen, got, few, Range_pc, Taken_pc, Before_pc, c, d, loop, i, Before_loop, Before_i>>
                                            /\ Record(<<[kind |-> "step", actor |-> "Inside", id |-> 1, name |-> "f"]>>, FALSE)
                                       ELSE /\ x' = (x + 1) % 4
                                            /\ Inside_pc' = "start"
                                            /\ Inside_loop' = none
                                            /\ Inside_i' = none
                                            /\ UNCHANGED <<n, seen, got, few, Range_pc, Taken_pc, Before_pc, c, d, loop, i, Before_loop, Before_i>>
                                            /\ Record(<<[kind |-> "step", actor |-> "Inside", id |-> 1, name |-> "f"]>>, FALSE)

Inside_process ==
    \/ Inside_start
    \/ Inside_g
    \/ Inside_f

Next ==
    \/ Send
    \/ Send2
    \/ Range_process
    \/ Taken_process
    \/ Before_process
    \/ Inside_process

\* The run may stop here, so this is no deadlock.
Ended == Range_pc = "Done" /\ Taken_pc = "Done" /\ Before_pc = "Done" /\ Inside_pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* no idle step
no_idle_step == (\E e \in Elems(last.events): e.kind = "step" /\ e.actor = "Range" /\ e.id = 1 /\ e.name = "a") => n # was_n

\* each takes one
each_takes_one == (\E e \in Elems(last.events): e.kind = "step" /\ e.actor = "Taken" /\ e.id = 1 /\ e.name = "b") => got # was_got

\* one more
one_more == seen - was_seen <= 2

\* first
first == Range_pc = "start" => n = 0
================================================================

---- loop_passes_once.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT no_idle_step
INVARIANT each_takes_one
INVARIANT one_more
INVARIANT first
