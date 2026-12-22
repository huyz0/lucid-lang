-------------------- MODULE restarts --------------------
\* Restarts
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Node == 1..2

VARIABLES v, pc, crashed, loop, k
vars == <<v, pc, crashed, loop, k>>

TypeOK ==
    /\ v \in [Node -> 0..3]
    /\ crashed \in [Node -> BOOLEAN]

Init ==
    /\ v = [self \in Node |-> self]
    /\ pc = [self \in Node |-> "start"]
    /\ crashed = [self \in Node |-> FALSE]
    /\ loop = [self \in Node |-> none]
    /\ k = [self \in Node |-> none]

Node_start(self) ==
    /\ ~crashed[self]
    /\ pc[self] = "start"
    /\ v' = [v EXCEPT ![self] = 3]
    /\ pc' = [pc EXCEPT ![self] = "next"]
    /\ loop' = [loop EXCEPT ![self] = <<1>>]
    /\ k' = [k EXCEPT ![self] = 3]
    /\ UNCHANGED crashed

Node_next(self) ==
    /\ ~crashed[self]
    /\ pc[self] = "next"
    /\ IF loop[self] = <<>>
       THEN /\ pc' = [pc EXCEPT ![self] = "Done"]
            /\ loop' = [loop EXCEPT ![self] = none]
            /\ k' = [k EXCEPT ![self] = none]
            /\ UNCHANGED <<v, crashed>>
       ELSE /\ v' = [v EXCEPT ![self] = Head(loop[self])]
            /\ pc' = [pc EXCEPT ![self] = "next"]
            /\ loop' = [loop EXCEPT ![self] = Tail(loop[self])]
            /\ k' = [k EXCEPT ![self] = Head(loop[self])]
            /\ UNCHANGED crashed

Node_process(self) ==
    \/ Node_start(self)
    \/ Node_next(self)

Crash(self) ==
    /\ ~crashed[self]
    /\ crashed' = [crashed EXCEPT ![self] = TRUE]
    /\ UNCHANGED <<v, pc, loop, k>>

Restart(self) ==
    /\ crashed[self]
    /\ v' = [v EXCEPT ![self] = self]
    /\ pc' = [pc EXCEPT ![self] = "start"]
    /\ crashed' = [crashed EXCEPT ![self] = FALSE]
    /\ loop' = [loop EXCEPT ![self] = none]
    /\ k' = [k EXCEPT ![self] = none]

Next ==
    \/ \E self \in Node: Node_process(self)
    \/ \E self \in Node: Crash(self)
    \/ \E self \in Node: Restart(self)

\* The run may stop here, so this is no deadlock.
Ended == \A c \in Node: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* copies keep their own values
\* Possible if TLC finds this violated.
copies_keep_their_own_values == TypeOK => ~(v[1] = 1 /\ v[2] = 3)
========================================================

---- restarts.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- restarts_copies_keep_their_own_values.cfg: copies keep their own values
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT copies_keep_their_own_values
