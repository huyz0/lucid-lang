-------------------- MODULE loop_steps --------------------
\* Steps of a loop
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES light, InBranch_n, InBranch_seen_n, InBranch_pc, InFor_n, InFor_seen_n, InFor_pc, Ends_n, Ends_pc, loop, i
vars == <<light, InBranch_n, InBranch_seen_n, InBranch_pc, InFor_n, InFor_seen_n, InFor_pc, Ends_n, Ends_pc, loop, i>>

TypeOK ==
    /\ light \in {"red", "green"}
    /\ InBranch_n \in 0..3
    /\ InBranch_seen_n \in 0..3
    /\ InFor_n \in 0..3
    /\ InFor_seen_n \in 0..3
    /\ Ends_n \in 0..3

Init ==
    /\ light = "red"
    /\ InBranch_n = 0
    /\ InBranch_seen_n = 0
    /\ InBranch_pc = "start"
    /\ InFor_n = 0
    /\ InFor_seen_n = 0
    /\ InFor_pc = "start"
    /\ Ends_n = 0
    /\ Ends_pc = "start"
    /\ loop = none
    /\ i = none

Go ==
    /\ light' = "green"
    /\ UNCHANGED <<InBranch_n, InBranch_seen_n, InBranch_pc, InFor_n, InFor_seen_n, InFor_pc, Ends_n, Ends_pc, loop, i>>

InBranch_start ==
    /\ InBranch_pc = "start"
    /\ InBranch_seen_n' = InBranch_n
    /\ InBranch_pc' = "a"
    /\ UNCHANGED <<light, InBranch_n, InFor_n, InFor_seen_n, InFor_pc, Ends_n, Ends_pc, loop, i>>

InBranch_a ==
    /\ InBranch_pc = "a"
    /\ IF InBranch_n < 3
       THEN /\ IF light = "green"
               THEN /\ InBranch_n' = InBranch_n + 1
                    /\ InBranch_pc' = "b"
                    /\ UNCHANGED <<light, InBranch_seen_n, InFor_n, InFor_seen_n, InFor_pc, Ends_n, Ends_pc, loop, i>>
               ELSE /\ InBranch_n' = InBranch_n + 1
                    /\ InBranch_pc' = "start"
                    /\ UNCHANGED <<light, InBranch_seen_n, InFor_n, InFor_seen_n, InFor_pc, Ends_n, Ends_pc, loop, i>>
       ELSE /\ InBranch_pc' = "start"
            /\ UNCHANGED <<light, InBranch_n, InBranch_seen_n, InFor_n, InFor_seen_n, InFor_pc, Ends_n, Ends_pc, loop, i>>

InBranch_b ==
    /\ InBranch_pc = "b"
    /\ InBranch_pc' = "start"
    /\ UNCHANGED <<light, InBranch_n, InBranch_seen_n, InFor_n, InFor_seen_n, InFor_pc, Ends_n, Ends_pc, loop, i>>

InBranch_process ==
    \/ InBranch_start
    \/ InBranch_a
    \/ InBranch_b

InFor_start ==
    /\ InFor_pc = "start"
    /\ InFor_seen_n' = InFor_n
    /\ InFor_pc' = "a"
    /\ loop' = none
    /\ i' = none
    /\ UNCHANGED <<light, InBranch_n, InBranch_seen_n, InBranch_pc, InFor_n, Ends_n, Ends_pc>>

InFor_a ==
    /\ InFor_pc = "a"
    /\ IF light = "green"
       THEN /\ InFor_n' = 1
            /\ InFor_pc' = "b"
            /\ loop' = <<>>
            /\ i' = 1
            /\ UNCHANGED <<light, InBranch_n, InBranch_seen_n, InBranch_pc, InFor_seen_n, Ends_n, Ends_pc>>
       ELSE /\ InFor_n' = 1
            /\ InFor_pc' = "start"
            /\ loop' = none
            /\ i' = none
            /\ UNCHANGED <<light, InBranch_n, InBranch_seen_n, InBranch_pc, InFor_seen_n, Ends_n, Ends_pc>>

InFor_b ==
    /\ InFor_pc = "b"
    /\ InFor_pc' = "start"
    /\ loop' = none
    /\ i' = none
    /\ UNCHANGED <<light, InBranch_n, InBranch_seen_n, InBranch_pc, InFor_n, InFor_seen_n, Ends_n, Ends_pc>>

InFor_process ==
    \/ InFor_start
    \/ InFor_a
    \/ InFor_b

Ends_start ==
    /\ Ends_pc = "start"
    /\ IF Ends_n < 2
       THEN /\ Ends_n' = Ends_n + 1
            /\ Ends_pc' = "counted"
            /\ UNCHANGED <<light, InBranch_n, InBranch_seen_n, InBranch_pc, InFor_n, InFor_seen_n, InFor_pc, loop, i>>
       ELSE /\ IF Ends_n = 3
               THEN /\ Assert(FALSE, "never here")
               ELSE /\ Ends_pc' = "Done"
                    /\ UNCHANGED <<light, InBranch_n, InBranch_seen_n, InBranch_pc, InFor_n, InFor_seen_n, InFor_pc, Ends_n, loop, i>>

Ends_counted ==
    /\ Ends_pc = "counted"
    /\ Ends_pc' = "start"
    /\ UNCHANGED <<light, InBranch_n, InBranch_seen_n, InBranch_pc, InFor_n, InFor_seen_n, InFor_pc, Ends_n, loop, i>>

Ends_process ==
    \/ Ends_start
    \/ Ends_counted

Next ==
    \/ Go
    \/ InBranch_process
    \/ InFor_process
    \/ Ends_process

\* The run may stop here, so this is no deadlock.
Ended == InBranch_pc = "Done" /\ InFor_pc = "Done" /\ Ends_pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* a step after the change
\* Possible if TLC finds this violated.
a_step_after_the_change == TypeOK => ~(InBranch_n = 1 /\ InBranch_seen_n = 0)

\* a step after the for
\* Possible if TLC finds this violated.
a_step_after_the_for == TypeOK => ~(InFor_n = 1 /\ InFor_seen_n = 0)
==========================================================

---- loop_steps.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- loop_steps_a_step_after_the_change.cfg: a step after the change
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a_step_after_the_change

---- loop_steps_a_step_after_the_for.cfg: a step after the for
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a_step_after_the_for
