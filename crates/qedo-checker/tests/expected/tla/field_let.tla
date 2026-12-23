-------------------- MODULE field_let --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES v
vars == <<v>>

TypeOK ==
    /\ v \in 0..2

Init ==
    /\ v = 0

A1 ==
    /\ v' = (v + 1) % 3

A4 ==
    /\ LET x == [n |-> (IF (v + 1) \in 0..2 THEN v + 1 ELSE Assert(FALSE, "n would leave its type"))]
       IN  /\ v' = x.n - 1

Next ==
    \/ A1
    \/ A4

Spec == Init /\ [][Next]_vars
=========================================================

---- field_let.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
