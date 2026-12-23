-------------------- MODULE progress_twin --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

VARIABLES x, last
vars == <<x, last>>

TypeOK ==
    /\ x \in 0..2

Init ==
    /\ x = 0
    /\ last = [progress |-> FALSE, ended |-> FALSE]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [progress |-> progress, ended |-> FALSE]

A ==
    /\ x = 0
    /\ x' = x + 1
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "A"]>>, TRUE)

A2 ==
    /\ x = 0
    /\ x' = x + 1
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "A2"]>>, FALSE)

B ==
    /\ x = 1
    /\ x' = x - 1
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "B"]>>, FALSE)

Next ==
    \/ A
    \/ A2
    \/ B

\* A run may stop where none of these is possible.
FairStep ==
    \/ A2
    \/ B

\* A run that has stopped where more was possible is no deadlock.
Stopped == last.ended /\ ENABLED Next /\ UNCHANGED vars

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED FairStep
    /\ last' = [progress |-> TRUE, ended |-> TRUE]
    /\ UNCHANGED <<x>>

Fairness ==
    /\ WF_vars(A2)
    /\ WF_vars(B)
    /\ (WF_vars(Finish) \/ []<><<Next>>_vars)

Spec == Init /\ [][(~last.ended /\ Next) \/ Stopped \/ Finish]_vars /\ Fairness

\* progress: no cycle without a progress step
progress_no_cycle_without_a_progress_step == [](<>last.progress)
=============================================================

---- progress_twin.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY progress_no_cycle_without_a_progress_step
