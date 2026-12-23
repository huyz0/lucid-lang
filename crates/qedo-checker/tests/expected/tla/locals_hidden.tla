-------------------- MODULE locals_hidden --------------------
\* Hidden locals
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

P == 1..2

VARIABLES after, seen, pc, q, loop, k
vars == <<after, seen, pc, q, loop, k>>

TypeOK ==
    /\ after \in 0..1
    /\ seen \in [P -> 0..2]
    /\ q \in 0..1

Init ==
    /\ after = 0
    /\ seen = [self \in P |-> 0]
    /\ pc = [self \in P |-> "start"]
    /\ q = 0
    /\ loop = [self \in P |-> none]
    /\ k = [self \in P |-> none]

Flip ==
    /\ after = 0
    /\ after' = 1
    /\ UNCHANGED <<seen, pc, q, loop, k>>

P_start(self) ==
    /\ pc[self] = "start"
    /\ pc' = [pc EXCEPT ![self] = "remember"]
    /\ loop' = [loop EXCEPT ![self] = <<2>>]
    /\ k' = [k EXCEPT ![self] = 1]
    /\ UNCHANGED <<after, seen, q>>

P_remember(self) ==
    /\ pc[self] = "remember"
    /\ IF loop[self] = <<>>
       THEN /\ seen' = [seen EXCEPT ![self] = k[self]]
            /\ pc' = [pc EXCEPT ![self] = "Done"]
            /\ loop' = [loop EXCEPT ![self] = none]
            /\ k' = [k EXCEPT ![self] = none]
            /\ UNCHANGED <<after, q>>
       ELSE /\ seen' = [seen EXCEPT ![self] = k[self]]
            /\ pc' = [pc EXCEPT ![self] = "remember"]
            /\ loop' = [loop EXCEPT ![self] = Tail(loop[self])]
            /\ k' = [k EXCEPT ![self] = Head(loop[self])]
            /\ UNCHANGED <<after, q>>

P_process(self) ==
    \/ P_start(self)
    \/ P_remember(self)

Set ==
    /\ q = 0
    /\ q' = 1
    /\ UNCHANGED <<after, seen, pc, loop, k>>

Next ==
    \/ Flip
    \/ \E self \in P: P_process(self)
    \/ Set

\* The run may stop here, so this is no deadlock.
Ended == \A c \in P: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* both remember
\* Possible if TLC finds this violated.
both_remember == TypeOK => ~((\A p \in P: seen[p] = 2) /\ after = 1 /\ q = 1)
=============================================================

---- locals_hidden.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- locals_hidden_both_remember.cfg: both remember
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT both_remember
