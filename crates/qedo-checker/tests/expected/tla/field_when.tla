-------------------- MODULE field_when --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

VARIABLES x, m, done
vars == <<x, m, done>>

TypeOK ==
    /\ x \in 0..2
    /\ m \in [type: {"Ping"}] \cup [type: {"Data"}, n: 0..2]
    /\ done \in BOOLEAN

Init ==
    /\ x = 0
    /\ m = [type |-> "Ping"]
    /\ done = FALSE

A ==
    /\ x' = (x + 1) % 3
    /\ UNCHANGED <<m, done>>

B ==
    /\ m # [type |-> "Data", n |-> (IF (x + 1) \in 0..2 THEN x + 1 ELSE Assert(FALSE, "n would leave its type"))]
    /\ done' = TRUE
    /\ UNCHANGED <<x, m>>

Next ==
    \/ A
    \/ B

Spec == Init /\ [][Next]_vars
==========================================================

---- field_when.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
