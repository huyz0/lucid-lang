-------------------- MODULE loop_passes --------------------
\* Passes of a loop
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i
vars == <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>

TypeOK ==
    /\ light \in {"red", "green", "blue"}
    /\ seen \in SUBSET (0..2)
    /\ Inner_n \in 0..1
    /\ OneCase_n \in 0..2

Init ==
    /\ light = "red"
    /\ seen = {}
    /\ NoCase_pc = "start"
    /\ Inner_n = 0
    /\ Inner_pc = "start"
    /\ OneCase_n = 0
    /\ OneCase_pc = "start"
    /\ Before_pc = "second"
    /\ Empty_pc = "start"
    /\ Never_pc = "start"
    /\ Around_pc = "start"
    /\ Between_pc = "start"
    /\ AfterFor_pc = "start"
    /\ loop = none
    /\ i = none
    /\ Never_loop = none
    /\ Never_i = none
    /\ Around_loop = none
    /\ Around_i = none
    /\ AfterFor_loop = none
    /\ AfterFor_i = none

Go ==
    /\ light' = "green"
    /\ seen' = {0, 2}
    /\ UNCHANGED <<NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>

NoCase_start ==
    /\ NoCase_pc = "start"
    /\ IF light = "green"
       THEN /\ light' = "blue"
            /\ NoCase_pc' = "turned"
            /\ UNCHANGED <<seen, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>
       ELSE /\ NoCase_pc' = "start"
            /\ UNCHANGED <<light, seen, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>

NoCase_turned ==
    /\ NoCase_pc = "turned"
    /\ NoCase_pc' = "start"
    /\ UNCHANGED <<light, seen, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>

NoCase_process ==
    \/ NoCase_start
    \/ NoCase_turned

Inner_start ==
    /\ Inner_pc = "start"
    /\ IF light = "red"
       THEN /\ IF light = "green"
               THEN /\ Inner_pc' = "never_here"
                    /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>
               ELSE /\ Inner_pc' = "start"
                    /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>
       ELSE /\ Inner_n' = 1
            /\ Inner_pc' = "other"
            /\ UNCHANGED <<light, seen, NoCase_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>

Inner_other ==
    /\ Inner_pc = "other"
    /\ Inner_pc' = "start"
    /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>

Inner_never_here ==
    /\ Inner_pc = "never_here"
    /\ Inner_pc' = "start"
    /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>

Inner_process ==
    \/ Inner_start
    \/ Inner_other
    \/ Inner_never_here

OneCase_start ==
    /\ OneCase_pc = "start"
    /\ IF OneCase_n = 0
       THEN /\ OneCase_n' = 1
            /\ OneCase_pc' = "start"
            /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>
       ELSE /\ IF TRUE
               THEN /\ OneCase_n' = 2
                    /\ OneCase_pc' = "two"
                    /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>
               ELSE /\ OneCase_pc' = "start"
                    /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>

OneCase_two ==
    /\ OneCase_pc = "two"
    /\ OneCase_pc' = "start"
    /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>

OneCase_process ==
    \/ OneCase_start
    \/ OneCase_two

Before_second ==
    /\ Before_pc = "second"
    /\ Before_pc' = "first"
    /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Empty_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>

Before_first ==
    /\ Before_pc = "first"
    /\ IF light = "green"
       THEN /\ Before_pc' = "second"
            /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Empty_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>
       ELSE /\ Before_pc' = "first"
            /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Empty_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>

Before_process ==
    \/ Before_second
    \/ Before_first

Empty_start ==
    /\ Empty_pc = "start"
    /\ IF 0 \in seen
       THEN /\ LET new_loop == SelectSeq(<<1, 2>>, LAMBDA x: x \in seen)
               IN  /\ Empty_pc' = "each"
                   /\ loop' = new_loop
                   /\ i' = 0
                   /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>
       ELSE /\ IF 1 \in seen
               THEN /\ LET new_loop_1 == SelectSeq(<<2>>, LAMBDA x: x \in seen)
                       IN  /\ Empty_pc' = "each"
                           /\ loop' = new_loop_1
                           /\ i' = 1
                           /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>
               ELSE /\ IF 2 \in seen
                       THEN /\ LET new_loop_2 == SelectSeq(<<>>, LAMBDA x: x \in seen)
                               IN  /\ Empty_pc' = "each"
                                   /\ loop' = new_loop_2
                                   /\ i' = 2
                                   /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>
                       ELSE /\ Empty_pc' = "start"
                            /\ loop' = none
                            /\ i' = none
                            /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>

Empty_each ==
    /\ Empty_pc = "each"
    /\ IF loop = <<>>
       THEN /\ Empty_pc' = "start"
            /\ loop' = none
            /\ i' = none
            /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>
       ELSE /\ Empty_pc' = "each"
            /\ loop' = Tail(loop)
            /\ i' = Head(loop)
            /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Never_pc, Around_pc, Between_pc, AfterFor_pc, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>

Empty_process ==
    \/ Empty_start
    \/ Empty_each

Never_start ==
    /\ Never_pc = "start"
    /\ IF light = "green"
       THEN /\ Never_pc' = "one"
            /\ Never_loop' = <<1>>
            /\ Never_i' = 0
            /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>
       ELSE /\ IF light = "green"
               THEN /\ Never_pc' = "one"
                    /\ Never_loop' = <<>>
                    /\ Never_i' = 1
                    /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>
               ELSE /\ Never_pc' = "start"
                    /\ Never_loop' = none
                    /\ Never_i' = none
                    /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>

Never_one ==
    /\ Never_pc = "one"
    /\ IF Never_loop = <<>>
       THEN /\ Never_pc' = "start"
            /\ Never_loop' = none
            /\ Never_i' = none
            /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>
       ELSE /\ IF light = "green"
               THEN /\ Never_pc' = "one"
                    /\ Never_loop' = Tail(Never_loop)
                    /\ Never_i' = Head(Never_loop)
                    /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>
               ELSE /\ Never_pc' = "start"
                    /\ Never_loop' = none
                    /\ Never_i' = none
                    /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Around_pc, Between_pc, AfterFor_pc, loop, i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>

Never_process ==
    \/ Never_start
    \/ Never_one

Around_start ==
    /\ Around_pc = "start"
    /\ Around_pc' = "a"
    /\ Around_loop' = none
    /\ Around_i' = none
    /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, AfterFor_loop, AfterFor_i>>

Around_a ==
    /\ Around_pc = "a"
    /\ IF light = "red"
       THEN /\ IF 0 \in seen
               THEN /\ LET new_Around_loop == SelectSeq(<<1, 2>>, LAMBDA x: x \in seen)
                       IN  /\ Around_pc' = "b"
                           /\ Around_loop' = new_Around_loop
                           /\ Around_i' = 0
                           /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, AfterFor_loop, AfterFor_i>>
               ELSE /\ IF 1 \in seen
                       THEN /\ LET new_Around_loop_1 == SelectSeq(<<2>>, LAMBDA x: x \in seen)
                               IN  /\ Around_pc' = "b"
                                   /\ Around_loop' = new_Around_loop_1
                                   /\ Around_i' = 1
                                   /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, AfterFor_loop, AfterFor_i>>
                       ELSE /\ IF 2 \in seen
                               THEN /\ LET new_Around_loop_2 == SelectSeq(<<>>, LAMBDA x: x \in seen)
                                       IN  /\ Around_pc' = "b"
                                           /\ Around_loop' = new_Around_loop_2
                                           /\ Around_i' = 2
                                           /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, AfterFor_loop, AfterFor_i>>
                               ELSE /\ Around_pc' = "start"
                                    /\ Around_loop' = none
                                    /\ Around_i' = none
                                    /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, AfterFor_loop, AfterFor_i>>
       ELSE /\ Around_pc' = "start"
            /\ Around_loop' = none
            /\ Around_i' = none
            /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, AfterFor_loop, AfterFor_i>>

Around_b ==
    /\ Around_pc = "b"
    /\ IF Around_loop = <<>>
       THEN /\ Around_pc' = "start"
            /\ Around_loop' = none
            /\ Around_i' = none
            /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, AfterFor_loop, AfterFor_i>>
       ELSE /\ Around_pc' = "b"
            /\ Around_loop' = Tail(Around_loop)
            /\ Around_i' = Head(Around_loop)
            /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Between_pc, AfterFor_pc, loop, i, Never_loop, Never_i, AfterFor_loop, AfterFor_i>>

Around_process ==
    \/ Around_start
    \/ Around_a
    \/ Around_b

Between_start ==
    /\ Between_pc = "start"
    /\ IF light = "green"
       THEN /\ Between_pc' = "a"
            /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>
       ELSE /\ IF light = "green"
               THEN /\ Between_pc' = "b"
                    /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>
               ELSE /\ Between_pc' = "start"
                    /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>

Between_b ==
    /\ Between_pc = "b"
    /\ Between_pc' = "start"
    /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>

Between_a ==
    /\ Between_pc = "a"
    /\ IF light = "green"
       THEN /\ Between_pc' = "b"
            /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>
       ELSE /\ Between_pc' = "start"
            /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, AfterFor_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i, AfterFor_loop, AfterFor_i>>

Between_process ==
    \/ Between_start
    \/ Between_b
    \/ Between_a

AfterFor_start ==
    /\ AfterFor_pc = "start"
    /\ IF 0 \in seen
       THEN /\ LET new_AfterFor_loop == SelectSeq(<<1, 2>>, LAMBDA x: x \in seen)
               IN  /\ AfterFor_pc' = "a"
                   /\ AfterFor_loop' = new_AfterFor_loop
                   /\ AfterFor_i' = 0
                   /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i>>
       ELSE /\ IF 1 \in seen
               THEN /\ LET new_AfterFor_loop_1 == SelectSeq(<<2>>, LAMBDA x: x \in seen)
                       IN  /\ AfterFor_pc' = "a"
                           /\ AfterFor_loop' = new_AfterFor_loop_1
                           /\ AfterFor_i' = 1
                           /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i>>
               ELSE /\ IF 2 \in seen
                       THEN /\ LET new_AfterFor_loop_2 == SelectSeq(<<>>, LAMBDA x: x \in seen)
                               IN  /\ AfterFor_pc' = "a"
                                   /\ AfterFor_loop' = new_AfterFor_loop_2
                                   /\ AfterFor_i' = 2
                                   /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i>>
                       ELSE /\ IF light = "green"
                               THEN /\ AfterFor_pc' = "b"
                                    /\ AfterFor_loop' = none
                                    /\ AfterFor_i' = none
                                    /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i>>
                               ELSE /\ AfterFor_pc' = "start"
                                    /\ AfterFor_loop' = none
                                    /\ AfterFor_i' = none
                                    /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i>>

AfterFor_b ==
    /\ AfterFor_pc = "b"
    /\ AfterFor_pc' = "start"
    /\ AfterFor_loop' = none
    /\ AfterFor_i' = none
    /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i>>

AfterFor_a ==
    /\ AfterFor_pc = "a"
    /\ IF AfterFor_loop = <<>>
       THEN /\ IF light = "green"
               THEN /\ AfterFor_pc' = "b"
                    /\ AfterFor_loop' = none
                    /\ AfterFor_i' = none
                    /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i>>
               ELSE /\ AfterFor_pc' = "start"
                    /\ AfterFor_loop' = none
                    /\ AfterFor_i' = none
                    /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i>>
       ELSE /\ AfterFor_pc' = "a"
            /\ AfterFor_loop' = Tail(AfterFor_loop)
            /\ AfterFor_i' = Head(AfterFor_loop)
            /\ UNCHANGED <<light, seen, NoCase_pc, Inner_n, Inner_pc, OneCase_n, OneCase_pc, Before_pc, Empty_pc, Never_pc, Around_pc, Between_pc, loop, i, Never_loop, Never_i, Around_loop, Around_i>>

AfterFor_process ==
    \/ AfterFor_start
    \/ AfterFor_b
    \/ AfterFor_a

Next ==
    \/ Go
    \/ NoCase_process
    \/ Inner_process
    \/ OneCase_process
    \/ Before_process
    \/ Empty_process
    \/ Never_process
    \/ Around_process
    \/ Between_process
    \/ AfterFor_process

\* The run may stop here, so this is no deadlock.
Ended == NoCase_pc = "Done" /\ Inner_pc = "Done" /\ OneCase_pc = "Done" /\ Before_pc = "Done" /\ Empty_pc = "Done" /\ Never_pc = "Done" /\ Around_pc = "Done" /\ Between_pc = "Done" /\ AfterFor_pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* blue
\* Possible if TLC finds this violated.
blue == TypeOK => ~(light = "blue")
===========================================================

---- loop_passes.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- loop_passes_blue.cfg: blue
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT blue
