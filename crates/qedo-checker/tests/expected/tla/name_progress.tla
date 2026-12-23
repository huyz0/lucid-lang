-------------------- MODULE name_progress --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

VARIABLES x, last
vars == <<x, last>>

TypeOK ==
    /\ x \in 0..1

Init ==
    /\ x = 0
    /\ last = [progress |-> FALSE, ended |-> FALSE]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [progress |-> progress, ended |-> FALSE]

ProgressStep_2 ==
    /\ x = 0
    /\ x' = x + 1
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "ProgressStep"]>>, TRUE)

Back ==
    /\ x = 1
    /\ x' = x - 1
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Back"]>>, FALSE)

Next ==
    \/ ProgressStep_2
    \/ Back

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED Next
    /\ last' = [progress |-> TRUE, ended |-> TRUE]
    /\ UNCHANGED <<x>>

Fairness ==
    /\ WF_vars(ProgressStep_2)
    /\ WF_vars(Back)
    /\ WF_vars(Finish)

Spec == Init /\ [][Next \/ Finish]_vars /\ Fairness

\* progress: no cycle without a progress step
progress_no_cycle_without_a_progress_step == [](<>last.progress)
=============================================================

---- name_progress.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY progress_no_cycle_without_a_progress_step
