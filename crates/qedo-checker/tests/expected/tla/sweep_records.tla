-------------------- MODULE sweep_records --------------------
\* 
\* Written by `qedo export --tla`.
\* With C = { first: A[{ row: 0, col: 1 }], lo: 0, hi: 3 }.
\* With D = { first: A[{ row: 0, col: 0 }], lo: 0, hi: 4 }.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

A == {[row |-> 0, col |-> 0], [row |-> 0, col |-> 1]}

VARIABLES x, y
vars == <<x, y>>

TypeOK ==
    /\ x \in 0..3
    /\ y \in [A -> 0..4]

Init ==
    /\ x = 0
    /\ y = [self \in A |-> 0]

F(self) ==
    /\ self = [first |-> [row |-> 0, col |-> 1], lo |-> 0, hi |-> 3].first /\ x < [first |-> [row |-> 0, col |-> 1], lo |-> 0, hi |-> 3].hi
    /\ x' = x + 1
    /\ y' = [y EXCEPT ![self] = (x + 1) - [first |-> [row |-> 0, col |-> 0], lo |-> 0, hi |-> 4].lo]

Next ==
    \/ \E self \in A: F(self)

Spec == Init /\ [][Next]_vars

\* x
\* Possible if TLC finds this violated.
x_2 == TypeOK => ~(x = 3)

\* y
y_2 == \A a \in A: y[a] > 0 => a = [row |-> 0, col |-> 1]
=============================================================

---- sweep_records.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT y_2

---- sweep_records_x_2.cfg: x
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT x_2
