-------------------- MODULE module_small --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Owner == {1}

VARIABLES n, pc
vars == <<n, pc>>

there(k) == k = 1

TypeOK ==
    /\ n \in 0..1

Init ==
    /\ n = 0
    /\ pc = [self \in Owner |-> "start"]

Owner_start(self) ==
    /\ pc[self] = "start"
    /\ n' = 1 - n
    /\ pc' = [pc EXCEPT ![self] = "half"]

Owner_half(self) ==
    /\ pc[self] = "half"
    /\ there(n)
    /\ n' = 0
    /\ pc' = [pc EXCEPT ![self] = "Done"]

Owner_process(self) ==
    \/ Owner_start(self)
    \/ Owner_half(self)

Next ==
    \/ \E self \in Owner: Owner_process(self)

\* The run may stop here, so this is no deadlock.
Ended == \A c \in Owner: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* low
low == n <= 1
============================================================

---- module_small.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT low
