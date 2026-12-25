-------------------- MODULE waiting_parts --------------------
\* Waiting for parts
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

\* Division that rounds towards zero.
Quot(n, d) ==
    LET q == (IF n < 0 THEN -n ELSE n) \div (IF d < 0 THEN -d ELSE d)
    IN  IF (n < 0) = (d < 0) THEN q ELSE -q
Kid == 1..2

VARIABLES a, b, table, Last_pc, Lazy_pc, nap, mine
vars == <<a, b, table, Last_pc, Lazy_pc, nap, mine>>

twice(k) == k + b
nested == twice(a) + a

TypeOK ==
    /\ a \in 0..3
    /\ b \in 0..3
    /\ table \in [0..3 -> [n: 0..9, on: BOOLEAN]]
    /\ nap \in [Kid -> (0..1) \cup {none}]
    /\ mine \in [Kid -> [n: 0..9, on: BOOLEAN]]

Init ==
    /\ a = 1
    /\ b = 2
    /\ table = [x \in 0..3 |-> [n |-> x, on |-> FALSE]]
    /\ Last_pc = "start"
    /\ Lazy_pc = "start"
    /\ nap = [self \in Kid |-> none]
    /\ mine = [self \in Kid |-> [n |-> 0, on |-> FALSE]]

Part ==
    /\ table[a].on
    /\ UNCHANGED <<a, b, table, Last_pc, Lazy_pc, nap, mine>>

PartOfTwo ==
    /\ \E k \in {2}:
         /\ table[k].n = a
         /\ UNCHANGED <<a, b, table, Last_pc, Lazy_pc, nap, mine>>

Nested ==
    /\ nested = 9
    /\ UNCHANGED <<a, b, table, Last_pc, Lazy_pc, nap, mine>>

Parts ==
    /\ (a = 1 /\ b = 1 /\ (a = 2 \/ b = 3) /\ Quot(1, b - 2) = 1 /\ a = 3) = TRUE
    /\ UNCHANGED <<a, b, table, Last_pc, Lazy_pc, nap, mine>>

Last_start ==
    /\ Last_pc = "start"
    /\ (\A k \in Kid: FALSE)
    /\ Last_pc' = "Done"
    /\ UNCHANGED <<a, b, table, Lazy_pc, nap, mine>>

Last_process ==
    \/ Last_start

Lazy_start ==
    /\ Lazy_pc = "start"
    /\ Last_pc = "Done"
    /\ Lazy_pc' = "Done"
    /\ UNCHANGED <<a, b, table, Last_pc, nap, mine>>

Lazy_process ==
    \/ Lazy_start

Sleep(self) ==
    /\ nap[self] = none
    /\ nap' = [nap EXCEPT ![self] = 1]
    /\ UNCHANGED <<a, b, table, Last_pc, Lazy_pc, mine>>

Wake(self) ==
    /\ nap[self] = 0 /\ mine[self].on
    /\ UNCHANGED <<a, b, table, Last_pc, Lazy_pc, nap, mine>>

Other(self) ==
    /\ mine[3 - self].on
    /\ UNCHANGED <<a, b, table, Last_pc, Lazy_pc, nap, mine>>

Number(self) ==
    /\ self = 3
    /\ UNCHANGED <<a, b, table, Last_pc, Lazy_pc, nap, mine>>

Tick ==
    /\ (\E c \in Kid: (nap[c] # none /\ nap[c] > 0))
    /\ nap' = [c \in Kid |-> IF (nap[c] # none /\ nap[c] > 0) THEN nap[c] - 1 ELSE nap[c]]
    /\ UNCHANGED <<a, b, table, Last_pc, Lazy_pc, mine>>

Next ==
    \/ Part
    \/ PartOfTwo
    \/ Nested
    \/ Parts
    \/ Last_process
    \/ Lazy_process
    \/ \E self \in Kid: Sleep(self)
    \/ \E self \in Kid: Wake(self)
    \/ \E self \in Kid: Other(self)
    \/ \E self \in Kid: Number(self)
    \/ Tick

\* The run may stop here, so this is no deadlock.
Ended == Last_pc = "Done" /\ Lazy_pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars
=============================================================

---- waiting_parts.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
