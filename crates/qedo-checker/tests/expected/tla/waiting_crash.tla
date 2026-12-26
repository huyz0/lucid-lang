-------------------- MODULE waiting_crash --------------------
\* Crash
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Kid == 1..2

VARIABLES spoon, pc, crashed
vars == <<spoon, pc, crashed>>

TypeOK ==
    /\ spoon \in Kid \cup {none}
    /\ crashed \in [Kid -> BOOLEAN]

Init ==
    /\ spoon = none
    /\ pc = [self \in Kid |-> "start"]
    /\ crashed = [self \in Kid |-> FALSE]

Kid_start(self) ==
    /\ ~crashed[self]
    /\ pc[self] = "start"
    /\ spoon = none
    /\ spoon' = self
    /\ pc' = [pc EXCEPT ![self] = "eat"]
    /\ UNCHANGED crashed

Kid_eat(self) ==
    /\ ~crashed[self]
    /\ pc[self] = "eat"
    /\ spoon' = none
    /\ pc' = [pc EXCEPT ![self] = "start"]
    /\ UNCHANGED crashed

Kid_process(self) ==
    \/ Kid_start(self)
    \/ Kid_eat(self)

Crash(self) ==
    /\ ~crashed[self]
    /\ crashed' = [crashed EXCEPT ![self] = TRUE]
    /\ UNCHANGED <<spoon, pc>>

Next ==
    \/ \E self \in Kid: Kid_process(self)
    \/ \E self \in Kid: Crash(self)

\* The run may stop here, so this is no deadlock.
Ended == \A c \in Kid: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars
=============================================================

---- waiting_crash.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
