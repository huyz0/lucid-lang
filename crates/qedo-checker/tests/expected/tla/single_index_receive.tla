-------------------- MODULE single_index_receive --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

One == {1}

VARIABLES k, One_y, Other_y, pc, q
vars == <<k, One_y, Other_y, pc, q>>

TypeOK ==
    /\ k \in 0..2
    /\ One_y \in 0..1
    /\ Other_y \in 0..1
    /\ Len(q) <= 1 /\ q \in Seq(0..1)

Init ==
    /\ k = 1
    /\ One_y = 0
    /\ Other_y = 0
    /\ pc = "start"
    /\ q = <<>>

Pick ==
    /\ \E v \in 1..2:
         /\ k' = v
         /\ UNCHANGED <<One_y, Other_y, pc, q>>

Send ==
    /\ Len(q) < 1
    /\ q' = Append(q, 1)
    /\ UNCHANGED <<k, One_y, Other_y, pc>>

Other_start ==
    /\ pc = "start"
    /\ Assert((IF k \in One THEN k ELSE Assert(FALSE, "there is no such copy of One")) # none, "there is no copy here")
    /\ q # <<>>
    /\ LET msg == Head(q)
       IN  /\ msg = 1
           /\ Other_y' = 1
           /\ pc' = "start"
           /\ q' = Tail(q)
           /\ UNCHANGED <<k, One_y>>

Other_process ==
    \/ Other_start

Next ==
    \/ Pick
    \/ Send
    \/ Other_process

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars
====================================================================

---- single_index_receive.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
