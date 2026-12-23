-------------------- MODULE loop_passes_choice --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(s) == {s[i]: i \in DOMAIN s}

VARIABLES more, F_w, F_pc, G_w, G_pc, n, H_pc, c, loop, i, G_loop, G_i, H_loop, H_i, H_loop_2, H_i_2, last, was_F_w, was_G_w
vars == <<more, F_w, F_pc, G_w, G_pc, n, H_pc, c, loop, i, G_loop, G_i, H_loop, H_i, H_loop_2, H_i_2, last, was_F_w, was_G_w>>

TypeOK ==
    /\ more \in SUBSET (0..1)
    /\ F_w \in 0..1
    /\ G_w \in 0..1
    /\ n \in 0..2
    /\ Len(c) <= 1 /\ c \in Seq({"Ping", "Pong"})

Init ==
    /\ more = {}
    /\ F_w = 0
    /\ F_pc = "start"
    /\ G_w = 0
    /\ G_pc = "start"
    /\ n = 0
    /\ H_pc = "start"
    /\ c = <<>>
    /\ loop = none
    /\ i = none
    /\ G_loop = none
    /\ G_i = none
    /\ H_loop = none
    /\ H_i = none
    /\ H_loop_2 = none
    /\ H_i_2 = none
    /\ last = [events |-> <<>>]
    /\ was_F_w = F_w
    /\ was_G_w = G_w

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]
    /\ was_F_w' = F_w
    /\ was_G_w' = G_w

Send ==
    /\ Len(c) < 1
    /\ c' = Append(c, "Ping")
    /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, n, H_pc, loop, i, G_loop, G_i, H_loop, H_i, H_loop_2, H_i_2>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Send"], [kind |-> "send", actor |-> none, id |-> none, channel |-> "c", msg |-> "Ping"]>>, FALSE)

F_start ==
    /\ F_pc = "start"
    /\ F_w' = 1 - F_w
    /\ F_pc' = "on_"
    /\ loop' = none
    /\ i' = none
    /\ UNCHANGED <<more, G_w, G_pc, n, H_pc, c, G_loop, G_i, H_loop, H_i, H_loop_2, H_i_2>>
    /\ Record(<<[kind |-> "step", actor |-> "F", id |-> 1, name |-> "start"]>>, FALSE)

F_on_ ==
    /\ F_pc = "on_"
    /\ \E v \in {0, 1}:
         /\ IF 0 \in more
            THEN /\ F_pc' = "again_"
                 /\ loop' = SelectSeq(<<1>>, LAMBDA x: x \in more)
                 /\ i' = 0
                 /\ UNCHANGED <<more, F_w, G_w, G_pc, n, H_pc, c, G_loop, G_i, H_loop, H_i, H_loop_2, H_i_2>>
                 /\ Record(<<[kind |-> "step", actor |-> "F", id |-> 1, name |-> "on_"]>>, FALSE)
            ELSE /\ IF 1 \in more
                    THEN /\ F_pc' = "again_"
                         /\ loop' = SelectSeq(<<>>, LAMBDA x: x \in more)
                         /\ i' = 1
                         /\ UNCHANGED <<more, F_w, G_w, G_pc, n, H_pc, c, G_loop, G_i, H_loop, H_i, H_loop_2, H_i_2>>
                         /\ Record(<<[kind |-> "step", actor |-> "F", id |-> 1, name |-> "on_"]>>, FALSE)
                    ELSE /\ F_pc' = "start"
                         /\ loop' = none
                         /\ i' = none
                         /\ UNCHANGED <<more, F_w, G_w, G_pc, n, H_pc, c, G_loop, G_i, H_loop, H_i, H_loop_2, H_i_2>>
                         /\ Record(<<[kind |-> "step", actor |-> "F", id |-> 1, name |-> "on_"]>>, FALSE)

F_again_ ==
    /\ F_pc = "again_"
    /\ IF loop = <<>>
       THEN /\ F_w' = 1 - F_w
            /\ F_pc' = "on_"
            /\ loop' = none
            /\ i' = none
            /\ UNCHANGED <<more, G_w, G_pc, n, H_pc, c, G_loop, G_i, H_loop, H_i, H_loop_2, H_i_2>>
            /\ Record(<<[kind |-> "step", actor |-> "F", id |-> 1, name |-> "again_"]>>, FALSE)
       ELSE /\ F_pc' = "again_"
            /\ loop' = Tail(loop)
            /\ i' = Head(loop)
            /\ UNCHANGED <<more, F_w, G_w, G_pc, n, H_pc, c, G_loop, G_i, H_loop, H_i, H_loop_2, H_i_2>>
            /\ Record(<<[kind |-> "step", actor |-> "F", id |-> 1, name |-> "again_"]>>, FALSE)

F_process ==
    \/ F_start
    \/ F_on_
    \/ F_again_

G_start ==
    /\ G_pc = "start"
    /\ G_w' = 1 - G_w
    /\ G_pc' = "on_"
    /\ G_loop' = none
    /\ G_i' = none
    /\ UNCHANGED <<more, F_w, F_pc, n, H_pc, c, loop, i, H_loop, H_i, H_loop_2, H_i_2>>
    /\ Record(<<[kind |-> "step", actor |-> "G", id |-> 1, name |-> "start"]>>, FALSE)

G_on_ ==
    /\ G_pc = "on_"
    /\ c # <<>>
    /\ LET msg == Head(c)
       IN  /\ msg = "Ping"
           /\ IF 0 \in more
              THEN /\ G_pc' = "again_"
                   /\ c' = Tail(c)
                   /\ G_loop' = SelectSeq(<<1>>, LAMBDA x: x \in more)
                   /\ G_i' = 0
                   /\ UNCHANGED <<more, F_w, F_pc, G_w, n, H_pc, loop, i, H_loop, H_i, H_loop_2, H_i_2>>
                   /\ Record(<<[kind |-> "step", actor |-> "G", id |-> 1, name |-> "on_"], [kind |-> "receive", actor |-> "G", id |-> 1, channel |-> "c", msg |-> msg]>>, FALSE)
              ELSE /\ IF 1 \in more
                      THEN /\ G_pc' = "again_"
                           /\ c' = Tail(c)
                           /\ G_loop' = SelectSeq(<<>>, LAMBDA x: x \in more)
                           /\ G_i' = 1
                           /\ UNCHANGED <<more, F_w, F_pc, G_w, n, H_pc, loop, i, H_loop, H_i, H_loop_2, H_i_2>>
                           /\ Record(<<[kind |-> "step", actor |-> "G", id |-> 1, name |-> "on_"], [kind |-> "receive", actor |-> "G", id |-> 1, channel |-> "c", msg |-> msg]>>, FALSE)
                      ELSE /\ G_pc' = "start"
                           /\ c' = Tail(c)
                           /\ G_loop' = none
                           /\ G_i' = none
                           /\ UNCHANGED <<more, F_w, F_pc, G_w, n, H_pc, loop, i, H_loop, H_i, H_loop_2, H_i_2>>
                           /\ Record(<<[kind |-> "step", actor |-> "G", id |-> 1, name |-> "on_"], [kind |-> "receive", actor |-> "G", id |-> 1, channel |-> "c", msg |-> msg]>>, FALSE)

G_again_ ==
    /\ G_pc = "again_"
    /\ IF G_loop = <<>>
       THEN /\ G_w' = 1 - G_w
            /\ G_pc' = "on_"
            /\ G_loop' = none
            /\ G_i' = none
            /\ UNCHANGED <<more, F_w, F_pc, n, H_pc, c, loop, i, H_loop, H_i, H_loop_2, H_i_2>>
            /\ Record(<<[kind |-> "step", actor |-> "G", id |-> 1, name |-> "again_"]>>, FALSE)
       ELSE /\ G_pc' = "again_"
            /\ G_loop' = Tail(G_loop)
            /\ G_i' = Head(G_loop)
            /\ UNCHANGED <<more, F_w, F_pc, G_w, n, H_pc, c, loop, i, H_loop, H_i, H_loop_2, H_i_2>>
            /\ Record(<<[kind |-> "step", actor |-> "G", id |-> 1, name |-> "again_"]>>, FALSE)

G_process ==
    \/ G_start
    \/ G_on_
    \/ G_again_

H_start ==
    /\ H_pc = "start"
    /\ IF 0 \in more
       THEN /\ n' = 1
            /\ H_pc' = "again_"
            /\ H_loop' = SelectSeq(<<1>>, LAMBDA x: x \in more)
            /\ H_i' = 0
            /\ H_loop_2' = none
            /\ H_i_2' = none
            /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, c, loop, i, G_loop, G_i>>
            /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "start"]>>, FALSE)
       ELSE /\ IF 1 \in more
               THEN /\ n' = 1
                    /\ H_pc' = "again_"
                    /\ H_loop' = SelectSeq(<<>>, LAMBDA x: x \in more)
                    /\ H_i' = 1
                    /\ H_loop_2' = none
                    /\ H_i_2' = none
                    /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, c, loop, i, G_loop, G_i>>
                    /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "start"]>>, FALSE)
               ELSE /\ IF 0 \in more
                       THEN /\ n' = 1
                            /\ H_pc' = "again_ 2"
                            /\ H_loop' = none
                            /\ H_i' = none
                            /\ H_loop_2' = SelectSeq(<<1>>, LAMBDA x: x \in more)
                            /\ H_i_2' = 0
                            /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, c, loop, i, G_loop, G_i>>
                            /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "start"]>>, FALSE)
                       ELSE /\ IF 1 \in more
                               THEN /\ n' = 1
                                    /\ H_pc' = "again_ 2"
                                    /\ H_loop' = none
                                    /\ H_i' = none
                                    /\ H_loop_2' = SelectSeq(<<>>, LAMBDA x: x \in more)
                                    /\ H_i_2' = 1
                                    /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, c, loop, i, G_loop, G_i>>
                                    /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "start"]>>, FALSE)
                               ELSE /\ n' = 1
                                    /\ H_pc' = "line 31"
                                    /\ H_loop' = none
                                    /\ H_i' = none
                                    /\ H_loop_2' = none
                                    /\ H_i_2' = none
                                    /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, c, loop, i, G_loop, G_i>>
                                    /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "start"]>>, FALSE)

H_line_31 ==
    /\ H_pc = "line 31"
    /\ IF 0 \in more
       THEN /\ H_pc' = "again_"
            /\ H_loop' = SelectSeq(<<1>>, LAMBDA x: x \in more)
            /\ H_i' = 0
            /\ H_loop_2' = none
            /\ H_i_2' = none
            /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, n, c, loop, i, G_loop, G_i>>
            /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "line 31"]>>, FALSE)
       ELSE /\ IF 1 \in more
               THEN /\ H_pc' = "again_"
                    /\ H_loop' = SelectSeq(<<>>, LAMBDA x: x \in more)
                    /\ H_i' = 1
                    /\ H_loop_2' = none
                    /\ H_i_2' = none
                    /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, n, c, loop, i, G_loop, G_i>>
                    /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "line 31"]>>, FALSE)
               ELSE /\ IF 0 \in more
                       THEN /\ H_pc' = "again_ 2"
                            /\ H_loop' = none
                            /\ H_i' = none
                            /\ H_loop_2' = SelectSeq(<<1>>, LAMBDA x: x \in more)
                            /\ H_i_2' = 0
                            /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, n, c, loop, i, G_loop, G_i>>
                            /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "line 31"]>>, FALSE)
                       ELSE /\ IF 1 \in more
                               THEN /\ H_pc' = "again_ 2"
                                    /\ H_loop' = none
                                    /\ H_i' = none
                                    /\ H_loop_2' = SelectSeq(<<>>, LAMBDA x: x \in more)
                                    /\ H_i_2' = 1
                                    /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, n, c, loop, i, G_loop, G_i>>
                                    /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "line 31"]>>, FALSE)
                               ELSE /\ H_pc' = "line 31"
                                    /\ H_loop' = none
                                    /\ H_i' = none
                                    /\ H_loop_2' = none
                                    /\ H_i_2' = none
                                    /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, n, c, loop, i, G_loop, G_i>>
                                    /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "line 31"]>>, FALSE)

H_again__2 ==
    /\ H_pc = "again_ 2"
    /\ IF H_loop_2 = <<>>
       THEN /\ IF 0 \in more
               THEN /\ H_pc' = "again_"
                    /\ H_loop' = SelectSeq(<<1>>, LAMBDA x: x \in more)
                    /\ H_i' = 0
                    /\ H_loop_2' = none
                    /\ H_i_2' = none
                    /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, n, c, loop, i, G_loop, G_i>>
                    /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "again_"]>>, FALSE)
               ELSE /\ IF 1 \in more
                       THEN /\ H_pc' = "again_"
                            /\ H_loop' = SelectSeq(<<>>, LAMBDA x: x \in more)
                            /\ H_i' = 1
                            /\ H_loop_2' = none
                            /\ H_i_2' = none
                            /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, n, c, loop, i, G_loop, G_i>>
                            /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "again_"]>>, FALSE)
                       ELSE /\ IF 0 \in more
                               THEN /\ H_pc' = "again_ 2"
                                    /\ H_loop' = none
                                    /\ H_i' = none
                                    /\ H_loop_2' = SelectSeq(<<1>>, LAMBDA x: x \in more)
                                    /\ H_i_2' = 0
                                    /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, n, c, loop, i, G_loop, G_i>>
                                    /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "again_"]>>, FALSE)
                               ELSE /\ IF 1 \in more
                                       THEN /\ H_pc' = "again_ 2"
                                            /\ H_loop' = none
                                            /\ H_i' = none
                                            /\ H_loop_2' = SelectSeq(<<>>, LAMBDA x: x \in more)
                                            /\ H_i_2' = 1
                                            /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, n, c, loop, i, G_loop, G_i>>
                                            /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "again_"]>>, FALSE)
                                       ELSE /\ H_pc' = "line 31"
                                            /\ H_loop' = none
                                            /\ H_i' = none
                                            /\ H_loop_2' = none
                                            /\ H_i_2' = none
                                            /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, n, c, loop, i, G_loop, G_i>>
                                            /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "again_"]>>, FALSE)
       ELSE /\ H_pc' = "again_ 2"
            /\ H_loop' = none
            /\ H_i' = none
            /\ H_loop_2' = Tail(H_loop_2)
            /\ H_i_2' = Head(H_loop_2)
            /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, n, c, loop, i, G_loop, G_i>>
            /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "again_"]>>, FALSE)

H_again_ ==
    /\ H_pc = "again_"
    /\ IF H_loop = <<>>
       THEN /\ IF 0 \in more
               THEN /\ H_pc' = "again_ 2"
                    /\ H_loop' = none
                    /\ H_i' = none
                    /\ H_loop_2' = SelectSeq(<<1>>, LAMBDA x: x \in more)
                    /\ H_i_2' = 0
                    /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, n, c, loop, i, G_loop, G_i>>
                    /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "again_"]>>, FALSE)
               ELSE /\ IF 1 \in more
                       THEN /\ H_pc' = "again_ 2"
                            /\ H_loop' = none
                            /\ H_i' = none
                            /\ H_loop_2' = SelectSeq(<<>>, LAMBDA x: x \in more)
                            /\ H_i_2' = 1
                            /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, n, c, loop, i, G_loop, G_i>>
                            /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "again_"]>>, FALSE)
                       ELSE /\ IF 0 \in more
                               THEN /\ H_pc' = "again_"
                                    /\ H_loop' = SelectSeq(<<1>>, LAMBDA x: x \in more)
                                    /\ H_i' = 0
                                    /\ H_loop_2' = none
                                    /\ H_i_2' = none
                                    /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, n, c, loop, i, G_loop, G_i>>
                                    /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "again_"]>>, FALSE)
                               ELSE /\ IF 1 \in more
                                       THEN /\ H_pc' = "again_"
                                            /\ H_loop' = SelectSeq(<<>>, LAMBDA x: x \in more)
                                            /\ H_i' = 1
                                            /\ H_loop_2' = none
                                            /\ H_i_2' = none
                                            /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, n, c, loop, i, G_loop, G_i>>
                                            /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "again_"]>>, FALSE)
                                       ELSE /\ IF 0 \in more
                                               THEN /\ H_pc' = "again_ 2"
                                                    /\ H_loop' = none
                                                    /\ H_i' = none
                                                    /\ H_loop_2' = SelectSeq(<<1>>, LAMBDA x: x \in more)
                                                    /\ H_i_2' = 0
                                                    /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, n, c, loop, i, G_loop, G_i>>
                                                    /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "again_"]>>, FALSE)
                                               ELSE /\ IF 1 \in more
                                                       THEN /\ H_pc' = "again_ 2"
                                                            /\ H_loop' = none
                                                            /\ H_i' = none
                                                            /\ H_loop_2' = SelectSeq(<<>>, LAMBDA x: x \in more)
                                                            /\ H_i_2' = 1
                                                            /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, n, c, loop, i, G_loop, G_i>>
                                                            /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "again_"]>>, FALSE)
                                                       ELSE /\ H_pc' = "line 31"
                                                            /\ H_loop' = none
                                                            /\ H_i' = none
                                                            /\ H_loop_2' = none
                                                            /\ H_i_2' = none
                                                            /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, n, c, loop, i, G_loop, G_i>>
                                                            /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "again_"]>>, FALSE)
       ELSE /\ H_pc' = "again_"
            /\ H_loop' = Tail(H_loop)
            /\ H_i' = Head(H_loop)
            /\ H_loop_2' = none
            /\ H_i_2' = none
            /\ UNCHANGED <<more, F_w, F_pc, G_w, G_pc, n, c, loop, i, G_loop, G_i>>
            /\ Record(<<[kind |-> "step", actor |-> "H", id |-> 1, name |-> "again_"]>>, FALSE)

H_process ==
    \/ H_start
    \/ H_line_31
    \/ H_again__2
    \/ H_again_

Next ==
    \/ Send
    \/ F_process
    \/ G_process
    \/ H_process

\* The run may stop here, so this is no deadlock.
Ended == F_pc = "Done" /\ G_pc = "Done" /\ H_pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* choice
choice == (\E e \in Elems(last.events): e.kind = "step" /\ e.actor = "F" /\ e.id = 1 /\ e.name = "on_") => F_w = was_F_w

\* message
message == (\E e \in Elems(last.events): e.kind = "step" /\ e.actor = "G" /\ e.id = 1 /\ e.name = "on_") => G_w = was_G_w

\* the start has a name
the_start_has_a_name == n = 0
==================================================================

---- loop_passes_choice.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT choice
INVARIANT message
INVARIANT the_start_has_a_name
