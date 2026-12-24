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
    /\ IF Len((row \o <<9>>)) <= 2 /\ (row \o <<9>>) \in Seq(0..3)
       THEN /\ row' = <<1>>
            /\ pc' = "more"
       ELSE UNCHANGED vars

Worker_more ==
    /\ pc = "more"
    /\ IF Len(<<row[1] + 1>>) <= 2 /\ <<row[1] + 1>> \in Seq(0..3)
       THEN /\ row' = <<row[1] + 1>>
            /\ pc' = "start"
       ELSE UNCHANGED vars

Worker_process ==
    \/ Worker_start
    \/ Worker_more

Next ==
    \/ Worker_process

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars
================================================================

---- int_range_middle.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
