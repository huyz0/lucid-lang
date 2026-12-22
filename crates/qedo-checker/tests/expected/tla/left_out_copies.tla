-------------------- MODULE left_out_copies --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

A == {"ana", "ben"}

VARIABLES n, v
vars == <<n, v>>

either(x, y, c) == IF c THEN x ELSE y
either_2(x, y, c) == IF c THEN x ELSE y

TypeOK ==
    /\ n \in {"ana", "ben"}
    /\ v \in [A -> 0..1]

Init ==
    /\ n = "ana"
    /\ v = [self \in A |-> 0]

S ==
    /\ n' = (IF n = "ana" THEN "ben" ELSE "ana")
    /\ UNCHANGED v

T(self) ==
    /\ v' = [v EXCEPT ![self] = 1 - v[self]]
    /\ UNCHANGED n

Next ==
    \/ S
    \/ \E self \in A: T(self)

Spec == Init /\ [][Next]_vars

\* names
names == either(n, n, n = "ana") = n

\* copies
\* Possible if TLC finds this violated.
copies == TypeOK => ~(v[either_2("ana", "ben", n = "ana")] = 1)
===============================================================

---- left_out_copies.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT names

---- left_out_copies_copies.cfg: copies
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT copies
