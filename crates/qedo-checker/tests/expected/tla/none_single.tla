-------------------- MODULE none_single --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES o, k, y, pc, q
vars == <<o, k, y, pc, q>>

TypeOK ==
    /\ o \in {1} \cup {none}
    /\ k \in 0..1
    /\ y \in 0..1
    /\ Len(q) <= 1 /\ q \in Seq({"Ask", "Tell"})

Init ==
    /\ o = none
    /\ k = 0
    /\ y = 0
    /\ pc = "start"
    /\ q = <<>>

Take ==
    /\ k' = 1
    /\ UNCHANGED <<o, y, pc, q>>

Read ==
    /\ k = 1
    /\ k' = (IF o # none THEN y ELSE Assert(FALSE, "there is no copy here"))
    /\ UNCHANGED <<o, y, pc, q>>

One_start ==
    /\ pc = "start"
    /\ y' = 0
    /\ pc' = "b"
    /\ UNCHANGED <<o, k, q>>

One_b ==
    /\ pc = "b"
    /\ y' = 1
    /\ pc' = "Done"
    /\ UNCHANGED <<o, k, q>>

One_process ==
    \/ One_start
    \/ One_b

Next ==
    \/ Take
    \/ Read
    \/ One_process

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars
===========================================================

---- none_single.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
