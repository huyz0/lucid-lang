-------------------- MODULE waiting_turn --------------------
\* Phil
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Phil == 1..3

VARIABLES holder, pc
vars == <<holder, pc>>

free(f) == holder[f] = none
right(p) == (p % 3) + 1

TypeOK ==
    /\ holder \in [1..3 -> Phil \cup {none}]

Init ==
    /\ holder = [x \in 1..3 |-> none]
    /\ pc = [self \in Phil |-> "start"]

Phil_start(self) ==
    /\ pc[self] = "start"
    /\ free(self)
    /\ holder' = [holder EXCEPT ![self] = self]
    /\ pc' = [pc EXCEPT ![self] = "take_second"]

Phil_take_second(self) ==
    /\ pc[self] = "take_second"
    /\ free(right(self))
    /\ holder' = [holder EXCEPT ![right(self)] = self]
    /\ pc' = [pc EXCEPT ![self] = "eat"]

Phil_eat(self) ==
    /\ pc[self] = "eat"
    /\ holder' = [holder EXCEPT ![self] = none, ![right(self)] = none]
    /\ pc' = [pc EXCEPT ![self] = "start"]

Phil_process(self) ==
    \/ Phil_start(self)
    \/ Phil_take_second(self)
    \/ Phil_eat(self)

Next ==
    \/ \E self \in Phil: Phil_process(self)

\* The run may stop here, so this is no deadlock.
Ended == \A c \in Phil: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars
============================================================

---- waiting_turn.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
