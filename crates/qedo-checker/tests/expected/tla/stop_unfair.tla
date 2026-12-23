-------------------- MODULE stop_unfair --------------------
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

Up ==
    /\ x' = (x + 1) % 3
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Up"]>>, FALSE)

Mark ==
    /\ x = 2
    /\ x' = 0
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Mark"]>>, TRUE)

Next ==
    \/ Up
    \/ Mark

\* A run may stop where none of these is possible.
FairStep ==
    FALSE

\* A run that has stopped where more was possible is no deadlock.
Stopped == last.ended /\ ENABLED Next /\ UNCHANGED vars

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED FairStep
    /\ last' = [progress |-> TRUE, ended |-> TRUE]
    /\ UNCHANGED <<x>>

Fairness ==
    /\ (WF_vars(Finish) \/ []<><<Next>>_vars \/ []<>(ENABLED (Up /\ UNCHANGED vars)) \/ []<>(ENABLED (Mark /\ UNCHANGED vars)))

Spec == Init /\ [][(~last.ended /\ Next) \/ Stopped \/ Finish]_vars /\ Fairness

\* gets there
gets_there == <>(x = 2)

\* moves on
moves_on == [](x = 0 ~> x = 1)

\* progress: no cycle without a progress step
progress_no_cycle_without_a_progress_step == [](<>last.progress)
===========================================================

---- stop_unfair.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY gets_there
PROPERTY moves_on
PROPERTY progress_no_cycle_without_a_progress_step
