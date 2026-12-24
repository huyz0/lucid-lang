-------------------- MODULE step_labels_progress --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

VARIABLES lit, pc, last
vars == <<lit, pc, last>>

TypeOK ==
    /\ lit \in BOOLEAN

Init ==
    /\ lit = FALSE
    /\ pc = "start"
    /\ last = [progress |-> FALSE, ended |-> FALSE]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [progress |-> progress, ended |-> FALSE]

E_start ==
    /\ pc = "start"
    /\ IF ~lit
       THEN /\ lit' = (~lit)
            /\ pc' = "even"
            /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "start"]>>, TRUE)
       ELSE /\ lit' = (~lit)
            /\ pc' = "odd"
            /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "start"]>>, TRUE)

E_odd ==
    /\ pc = "odd"
    /\ IF ~lit
       THEN /\ lit' = (~lit)
            /\ pc' = "even"
            /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "odd"]>>, TRUE)
       ELSE /\ lit' = (~lit)
            /\ pc' = "odd"
            /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "odd"]>>, TRUE)

E_even ==
    /\ pc = "even"
    /\ IF ~lit
       THEN /\ lit' = (~lit)
            /\ pc' = "even"
            /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "even"]>>, TRUE)
       ELSE /\ lit' = (~lit)
            /\ pc' = "odd"
            /\ Record(<<[kind |-> "step", actor |-> "E", id |-> 1, name |-> "even"]>>, TRUE)

E_process ==
    \/ E_start
    \/ E_odd
    \/ E_even

Next ==
    \/ E_process

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED Next
    /\ last' = [progress |-> TRUE, ended |-> TRUE]
    /\ UNCHANGED <<lit, pc>>

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(E_process /\ ~ENABLED (E_process /\ UNCHANGED vars))
    /\ WF_vars(Finish)

Spec == Init /\ [][Next \/ Terminating \/ Finish]_vars /\ Fairness

\* progress: no cycle without a progress step
progress_no_cycle_without_a_progress_step == [](<>last.progress)
====================================================================

---- step_labels_progress.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY progress_no_cycle_without_a_progress_step
