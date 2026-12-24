-------------------- MODULE field_rule --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

VARIABLES x, m
vars == <<x, m>>

TypeOK ==
    /\ x \in 0..2
    /\ m \in [type: {"Ping"}] \cup [type: {"Data"}, n: 0..2]

Init ==
    /\ x = 0
    /\ m = [type |-> "Ping"]

A ==
    /\ x' = (x + 1) % 3
    /\ UNCHANGED m

Next ==
    \/ A

Spec == Init /\ [][Next]_vars

\* r
r == m # [type |-> "Data", n |-> (IF (x + 1) \in 0..2 THEN x + 1 ELSE Assert(FALSE, "n would leave its type"))]
==========================================================

---- field_rule.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT r
