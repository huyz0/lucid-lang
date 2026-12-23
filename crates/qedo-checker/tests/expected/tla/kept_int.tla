-------------------- MODULE kept_int --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES v, pc, loop, x
vars == <<v, pc, loop, x>>

TypeOK ==
    /\ v \in Int

Init ==
    /\ v = 0
    /\ pc = "start"
    /\ loop = none
    /\ x = none

P_start ==
    /\ pc = "start"
    /\ v' = 0
    /\ pc' = "mid"
    /\ loop' = <<9>>
    /\ x' = 1

P_mid ==
    /\ pc = "mid"
    /\ IF x \in -4..4
       THEN /\ IF loop = <<>>
               THEN /\ v' = x
                    /\ pc' = "Done"
                    /\ loop' = none
                    /\ x' = none
               ELSE /\ v' = 0
                    /\ pc' = "mid"
                    /\ loop' = Tail(loop)
                    /\ x' = Head(loop)
       ELSE UNCHANGED vars

P_process ==
    \/ P_start
    \/ P_mid

Next ==
    \/ P_process

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars
========================================================

---- kept_int.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
