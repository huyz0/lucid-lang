-------------------- MODULE waiting_circle --------------------
\* Waiting in a circle
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Phil == 1..3

VARIABLES fork, pc
vars == <<fork, pc>>

TypeOK ==
    /\ fork \in [1..3 -> Phil \cup {none}]

Init ==
    /\ fork = [x \in 1..3 |-> none]
    /\ pc = [self \in Phil |-> "start"]

Phil_start(self) ==
    /\ pc[self] = "start"
    /\ fork[self] = none
    /\ fork' = [fork EXCEPT ![self] = self]
    /\ pc' = [pc EXCEPT ![self] = "second"]

Phil_second(self) ==
    /\ pc[self] = "second"
    /\ fork[(self % 3) + 1] = none
    /\ pc' = [pc EXCEPT ![self] = "Done"]
    /\ UNCHANGED fork

Phil_process(self) ==
    \/ Phil_start(self)
    \/ Phil_second(self)

Next ==
    \/ \E self \in Phil: Phil_process(self)

\* The run may stop here, so this is no deadlock.
Ended == \A c \in Phil: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars
==============================================================

---- waiting_circle.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
