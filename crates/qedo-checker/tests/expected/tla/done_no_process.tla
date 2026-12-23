-------------------- MODULE done_no_process --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

A == 1..2

VARIABLES friend
vars == <<friend>>

TypeOK ==
    /\ friend \in [A -> A \cup {none}]

Init ==
    /\ friend = [self \in A |-> self]

Go(self) ==
    /\ friend' = [friend EXCEPT ![self] = none]

Next ==
    \/ \E self \in A: Go(self)

Spec == Init /\ [][Next]_vars

\* someone
someone == ~(IF friend[1] # none THEN FALSE ELSE Assert(FALSE, "there is no copy here"))
===============================================================

---- done_no_process.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT someone
