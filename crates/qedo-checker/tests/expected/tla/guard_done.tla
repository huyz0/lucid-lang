-------------------- MODULE guard_done --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES row
vars == <<row>>

TypeOK ==
    /\ Len(row) <= 2 /\ row \in Seq(0..2)

Init ==
    /\ row = <<1>>

A ==
    /\ row # <<>>
    /\ row' = Tail(row)

Next ==
    \/ A

\* The run may stop here, so this is no deadlock.
Ended == Len(row) = 0 \/ row[1] = 2
Terminating == Ended = TRUE /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars
==========================================================

---- guard_done.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
