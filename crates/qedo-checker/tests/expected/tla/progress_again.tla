-------------------- MODULE progress_again --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

VARIABLES x, y, pc, loop, i, last
vars == <<x, y, pc, loop, i, last>>

TypeOK ==
    /\ x \in 0..2
    /\ y \in 0..1

Init ==
    /\ x = 0
    /\ y = 0
    /\ pc = "start"
    /\ loop = none
    /\ i = none
    /\ last = [progress |-> FALSE, ended |-> FALSE]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [progress |-> progress, ended |-> FALSE]

W_start ==
    /\ pc = "start"
    /\ pc' = "work"
    /\ loop' = <<2>>
    /\ i' = 1
    /\ UNCHANGED <<x, y>>
    /\ Record(<<[kind |-> "step", actor |-> "W", id |-> 1, name |-> "start"]>>, FALSE)

W_work ==
    /\ pc = "work"
    /\ IF loop = <<>>
       THEN /\ x' = x + 1
            /\ pc' = "rest"
            /\ loop' = none
            /\ i' = none
            /\ UNCHANGED y
            /\ Record(<<[kind |-> "step", actor |-> "W", id |-> 1, name |-> "work"]>>, TRUE)
       ELSE /\ x' = x + 1
            /\ pc' = "work"
            /\ loop' = Tail(loop)
            /\ i' = Head(loop)
            /\ UNCHANGED y
            /\ Record(<<[kind |-> "step", actor |-> "W", id |-> 1, name |-> "work"]>>, TRUE)

W_rest ==
    /\ pc = "rest"
    /\ x' = x - 2
    /\ y' = 1 - y
    /\ pc' = "start"
    /\ loop' = none
    /\ i' = none
    /\ Record(<<[kind |-> "step", actor |-> "W", id |-> 1, name |-> "rest"]>>, FALSE)

W_process ==
    \/ W_start
    \/ W_work
    \/ W_rest

Next ==
    \/ W_process

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED Next
    /\ last' = [progress |-> TRUE, ended |-> TRUE]
    /\ UNCHANGED <<x, y, pc, loop, i>>

Fairness ==
    /\ WF_vars(W_process)
    /\ WF_vars(Finish)

Spec == Init /\ [][Next \/ Terminating \/ Finish]_vars /\ Fairness

\* y
\* Possible if TLC finds this violated.
y_2 == TypeOK => ~(y = 1 /\ x = 1)

\* progress: no cycle without a progress step
progress_no_cycle_without_a_progress_step == [](<>last.progress)
==============================================================

---- progress_again.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY progress_no_cycle_without_a_progress_step

---- progress_again_y_2.cfg: y
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT y_2
