-------------------- MODULE kept_message --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

VARIABLES v, pc, loop, x
vars == <<v, pc, loop, x>>

TypeOK ==
    /\ v \in 0..9

Init ==
    /\ v = 0
    /\ pc = "start"
    /\ loop = none
    /\ x = none

P_start ==
    /\ pc = "start"
    /\ v' = 0
    /\ pc' = "mid"
    /\ loop' = <<[type |-> "D", n |-> 2]>>
    /\ x' = [type |-> "Ping"]

P_mid ==
    /\ pc = "mid"
    /\ IF loop = <<>>
       THEN /\ v' = (IF x # [type |-> "Ping"] THEN x.n ELSE 1)
            /\ pc' = "Done"
            /\ loop' = none
            /\ x' = none
       ELSE /\ v' = 0
            /\ pc' = "mid"
            /\ loop' = Tail(loop)
            /\ x' = Head(loop)

P_process ==
    \/ P_start
    \/ P_mid

Next ==
    \/ P_process

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* a
a == ~(v = 2)
============================================================

---- kept_message.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT a
