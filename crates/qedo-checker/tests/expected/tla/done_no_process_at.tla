-------------------- MODULE done_no_process_at --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

A == 1..2

VARIABLES i, up
vars == <<i, up>>

TypeOK ==
    /\ i \in 1..3
    /\ up \in [A -> BOOLEAN]

Init ==
    /\ i = 1
    /\ up = [self \in A |-> FALSE]

Next_2 ==
    /\ i < 3 /\ ~((IF i \in A THEN i ELSE Assert(FALSE, "there is no such copy of A")) \in {})
    /\ i' = i + 1
    /\ UNCHANGED up

After ==
    /\ i = 3 /\ ~((IF i \in A THEN i ELSE Assert(FALSE, "there is no such copy of A")) \in {})
    /\ i' = 1
    /\ UNCHANGED up

Go(self) ==
    /\ up' = [up EXCEPT ![self] = TRUE]
    /\ UNCHANGED i

Next ==
    \/ Next_2
    \/ After
    \/ \E self \in A: Go(self)

Spec == Init /\ [][Next]_vars

\* me
me == \A a \in A: ~FALSE
==================================================================

---- done_no_process_at.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT me
