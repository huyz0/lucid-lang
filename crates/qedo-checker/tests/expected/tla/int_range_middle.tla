-------------------- MODULE int_range_middle --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES row, pc
vars == <<row, pc>>

TypeOK ==
    /\ Len(row) <= 2 /\ row \in Seq(Int)

Init ==
    /\ row = <<0>>
    /\ pc = "start"

Worker_start ==
    /\ pc = "start"
    /\ Assert(Len((row \o <<9>>)) <= 2 /\ (row \o <<9>>) \in Seq(Int), "row would leave its type")
    /\ (Len((row \o <<9>>)) <= 2 /\ (row \o <<9>>) \in Seq(0..3))
    /\ row' = <<1>>
    /\ pc' = "more"

Worker_more ==
    /\ pc = "more"
    /\ row' = <<row[1] + 1>>
    /\ pc' = "start"

Worker_process ==
    \/ Worker_start
    \/ Worker_more

Next ==
    \/ Worker_process

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* `int` is only explored from 0 to 3.
InBounds ==
    /\ Len(row) <= 2 /\ row \in Seq(0..3)
IntBound == InBounds'
================================================================

---- int_range_middle.cfg
SPECIFICATION Spec
CONSTANT none = none
ACTION_CONSTRAINT IntBound
INVARIANT TypeOK
