-------------------- MODULE late_receive --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x, pc, net
vars == <<x, pc, net>>

TypeOK ==
    /\ x \in 0..2
    /\ Len(net) <= 1 /\ net \in Seq(0..2)

Init ==
    /\ x = 0
    /\ pc = "start"
    /\ net = <<>>

A_start ==
    /\ pc = "start"
    /\ Assert((x + 3) \in 0..2, "x would leave its type")
    /\ net # <<>>
    /\ LET msg == Head(net)
       IN  /\ x' = msg
           /\ pc' = "Done"
           /\ net' = Tail(net)

A_process ==
    \/ A_start

Next ==
    \/ A_process

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars
============================================================

---- late_receive.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
